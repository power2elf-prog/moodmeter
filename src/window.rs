//! Окно выбора. Рисуется процессором (tiny-skia) и выводится через softbuffer:
//! без GPU и GUI-фреймворка, поэтому процесс занимает мало памяти.
//! Все координаты — логические пиксели окна 760x340, масштаб экрана применяется при рисовании.

use crate::store::{self, LEVELS};
use std::error::Error;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tiny_skia::{
    Color, FillRule, FilterQuality, IntRect, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorIcon, Window, WindowButtons, WindowId, WindowLevel};

const W: f32 = 760.0;
const H: f32 = 340.0;
const CELL: f32 = 144.0;
/// Один кадр анимации.
const TICK: Duration = Duration::from_millis(125);

type Rgb = [u8; 3];
const BG: Rgb = [0x25, 0x23, 0x3f];
const CARD: Rgb = [0x35, 0x32, 0x5a];
const TEXT: Rgb = [0xf4, 0xf1, 0xff];
const MUTED: Rgb = [0x8e, 0x89, 0xb5];
const COLORS: [Rgb; 5] = [
    [0xff, 0x5d, 0x73],
    [0xff, 0x9f, 0x45],
    [0xff, 0xd1, 0x66],
    [0x9b, 0xde, 0x5a],
    [0x35, 0xd6, 0xa4],
];
/// Спрайт-ленты: FRAMES квадратных кадров в ряд.
const CATS: [&[u8]; 5] = [
    include_bytes!("../assets/cat1.png"),
    include_bytes!("../assets/cat2.png"),
    include_bytes!("../assets/cat3.png"),
    include_bytes!("../assets/cat4.png"),
    include_bytes!("../assets/cat5.png"),
];
const FRAMES: usize = 8;
const FONT: &[u8] = include_bytes!("../assets/font.ttf");

pub struct Shot {
    pub file: PathBuf,
    pub hover: Option<usize>,
}

pub fn run(dir: &Path, shot: Option<Shot>) -> ExitCode {
    let done = App::new(dir, shot).and_then(|mut app| {
        EventLoop::new()?.run_app(&mut app)?;
        Ok(app.done)
    });
    match done {
        // Успех только после выбора котика (или сделанного снимка).
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            store::log_error(dir, &format!("окно не открылось: {e}"));
            ExitCode::FAILURE
        }
    }
}

struct View {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

impl View {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        // Нет CloseRequested-обработчика, рамки и кнопок: закрыть окно нечем.
        let attributes = Window::default_attributes()
            .with_title("Энергокотики")
            .with_inner_size(LogicalSize::new(W, H))
            .with_decorations(false)
            .with_resizable(false)
            .with_enabled_buttons(WindowButtons::empty())
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(false);
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes.with_skip_taskbar(true)
        };
        let window = Rc::new(event_loop.create_window(attributes)?);
        if let Some(monitor) = window.primary_monitor() {
            let (screen, size, origin) = (monitor.size(), window.outer_size(), monitor.position());
            window.set_outer_position(PhysicalPosition::new(
                origin.x + (screen.width as i32 - size.width as i32) / 2,
                origin.y + (screen.height as i32 - size.height as i32) / 2,
            ));
        }
        let context = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&context, window.clone())?;
        window.set_visible(true);
        Ok(Self { window, surface })
    }
}

struct App {
    dir: PathBuf,
    /// 5 котиков по FRAMES кадров.
    cats: Vec<Vec<Pixmap>>,
    font: Face<'static>,
    view: Option<View>,
    hovered: Option<usize>,
    /// Котик, на котором нажали левую кнопку.
    pressed: Option<usize>,
    error: Option<String>,
    done: bool,
    shot: Option<PathBuf>,
    started: Instant,
    next_tick: Instant,
    raised: Instant,
}

impl App {
    fn new(dir: &Path, shot: Option<Shot>) -> Result<Self, Box<dyn Error>> {
        let (shot, hovered) = shot.map_or((None, None), |s| (Some(s.file), s.hover));
        let now = Instant::now();
        Ok(Self {
            dir: dir.to_path_buf(),
            cats: CATS
                .iter()
                .map(|png| frames(png))
                .collect::<Result<_, _>>()?,
            font: Face::parse(FONT, 0)?,
            view: None,
            hovered,
            pressed: None,
            error: None,
            done: false,
            shot,
            started: now,
            next_tick: now,
            raised: now,
        })
    }

    fn hover(&mut self, hovered: Option<usize>) {
        // В режиме снимка настоящая мышь не должна мешать.
        if self.shot.is_some() || self.hovered == hovered {
            return;
        }
        self.hovered = hovered;
        if let Some(view) = &self.view {
            view.window.set_cursor(match hovered {
                Some(_) => CursorIcon::Pointer,
                None => CursorIcon::Default,
            });
            view.window.request_redraw();
        }
    }

    fn choose(&mut self, level: usize) {
        match store::save(&self.dir, level) {
            // Первая неудача: показать ошибку. Второй клик закроет в любом случае,
            // чтобы не запереть пользователя в окне.
            Err(e) if self.error.is_none() => {
                store::log_error(&self.dir, &format!("не удалось сохранить: {e}"));
                self.error = Some(e.to_string());
            }
            result => {
                if let Err(e) = result {
                    store::log_error(&self.dir, &format!("выбор {level} потерян: {e}"));
                }
                self.done = true;
            }
        }
    }

    /// Рисует кадр и выводит его в окно.
    fn draw(&mut self) -> Result<Option<Pixmap>, Box<dyn Error>> {
        let Some(view) = &self.view else {
            return Ok(None);
        };
        let size = view.window.inner_size();
        let scale = view.window.scale_factor() as f32;
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(None); // свёрнуто
        };
        let mut canvas = Pixmap::new(width.get(), height.get()).ok_or("слишком большое окно")?;
        self.render(&mut canvas, Transform::from_scale(scale, scale));

        let Some(view) = &mut self.view else {
            return Ok(None);
        };
        view.surface.resize(width, height)?;
        let mut buffer = view.surface.buffer_mut()?;
        for (target, pixel) in buffer.iter_mut().zip(canvas.pixels()) {
            // Фон непрозрачный, поэтому премультипликация ничего не меняет.
            let [r, g, b] = [pixel.red(), pixel.green(), pixel.blue()].map(u32::from);
            *target = r << 16 | g << 8 | b;
        }
        buffer.present()?;
        Ok(Some(canvas))
    }

    fn render(&self, canvas: &mut Pixmap, screen: Transform) {
        canvas.fill(Color::from_rgba8(BG[0], BG[1], BG[2], 255));
        let accent = self.hovered.map_or(MUTED, |i| COLORS[i]);
        let border = rounded(W / 2.0, H / 2.0, W - 3.0, H - 3.0, 0.0);
        if let Some(path) = border {
            let stroke = Stroke {
                width: 3.0,
                ..Stroke::default()
            };
            canvas.stroke_path(&path, &paint(accent, 255), &stroke, screen, None);
        }
        self.text(canvas, screen, "уровень вашей энергии:", 38.0, 30.0, TEXT);

        let fill = |shape: Option<tiny_skia::Path>, canvas: &mut Pixmap, color, alpha| {
            if let Some(path) = shape {
                let paint = paint(color, alpha);
                canvas.fill_path(&path, &paint, FillRule::Winding, screen, None);
            }
        };
        let tick = (self.started.elapsed().as_millis() / TICK.as_millis()) as usize;
        for (i, cat) in self.cats.iter().enumerate() {
            let x = W / 2.0 + CELL * (i as f32 - 2.0);
            let on = self.hovered == Some(i);
            if on {
                fill(rounded(x, 148.0, 142.0, 152.0, 18.0), canvas, CARD, 255);
            }
            let frame = &cat[(tick + i * 3) % FRAMES];
            let size = if on { 146.0 } else { 126.0 };
            let k = size / frame.width() as f32;
            let place = Transform::from_row(k, 0.0, 0.0, k, x - size / 2.0, 146.0 - size / 2.0);
            let smooth = PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..PixmapPaint::default()
            };
            canvas.draw_pixmap(
                0,
                0,
                frame.as_ref(),
                &smooth,
                place.post_concat(screen),
                None,
            );

            // Сегмент шкалы: заполняется до котика под мышкой.
            let lit = self.hovered.is_some_and(|h| i <= h);
            let bar = rounded(x, 241.0, CELL - 5.0, 18.0, 7.0);
            fill(bar, canvas, COLORS[i], if lit { 255 } else { 72 });
        }

        match (&self.error, self.hovered) {
            (Some(error), _) => {
                let title = "не сохранилось — кликните ещё раз";
                self.text(canvas, screen, title, 282.0, 22.0, COLORS[0]);
                self.text(canvas, screen, error, 312.0, 15.0, MUTED);
            }
            (None, Some(i)) => self.text(canvas, screen, LEVELS[i], 294.0, 40.0, COLORS[i]),
            (None, None) => self.text(canvas, screen, "наведите на котика", 294.0, 22.0, MUTED),
        }
    }

    /// Строка по центру окна; `y` — середина строчных букв.
    fn text(
        &self,
        canvas: &mut Pixmap,
        screen: Transform,
        text: &str,
        y: f32,
        size: f32,
        color: Rgb,
    ) {
        let face = &self.font;
        let k = size / f32::from(face.units_per_em());
        let advance = |id| f32::from(face.glyph_hor_advance(id).unwrap_or(0)) * k;
        let glyphs: Vec<GlyphId> = text
            .chars()
            .map(|c| face.glyph_index(c).unwrap_or(GlyphId(0)))
            .collect();
        let mut x = (W - glyphs.iter().map(|&id| advance(id)).sum::<f32>()) / 2.0;
        let baseline = y + f32::from(face.x_height().unwrap_or(500)) * k / 2.0;
        for id in glyphs {
            let mut outline = Outline(PathBuilder::new());
            face.outline_glyph(id, &mut outline);
            if let Some(path) = outline.0.finish() {
                // В шрифте ось Y смотрит вверх, поэтому -k.
                let place = Transform::from_row(k, 0.0, 0.0, -k, x, baseline).post_concat(screen);
                let paint = paint(color, 255);
                canvas.fill_path(&path, &paint, FillRule::Winding, place, None);
            }
            x += advance(id);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match View::new(event_loop) {
            Ok(view) => {
                view.window.request_redraw();
                self.view = Some(view);
            }
            Err(e) => {
                store::log_error(&self.dir, &format!("окно не создано: {e}"));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // CloseRequested намеренно не обрабатывается: Alt+F4 ничего не делает.
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(view) = &self.view {
                    let at = position.to_logical::<f32>(view.window.scale_factor());
                    self.hover(hit(at.x, at.y));
                }
            }
            WindowEvent::CursorLeft { .. } => self.hover(None),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => self.pressed = self.hovered,
                // Клик = нажали и отпустили на одном и том же котике.
                ElementState::Released => {
                    if let Some(level) = self.pressed.take()
                        && self.hovered == Some(level)
                    {
                        self.choose(level);
                        if self.done {
                            event_loop.exit();
                        } else if let Some(view) = &self.view {
                            view.window.request_redraw();
                        }
                    }
                }
            },
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(view) = &self.view {
                    view.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => match self.draw() {
                Ok(Some(canvas)) => {
                    let ready = self.started.elapsed() >= Duration::from_secs(2);
                    if let Some(file) = self.shot.as_ref().filter(|_| ready) {
                        self.done = canvas.save_png(file).is_ok();
                        event_loop.exit();
                    }
                }
                Ok(None) => {}
                // Выходим с ошибкой: планировщик откроет окно заново.
                Err(e) => {
                    store::log_error(&self.dir, &format!("ошибка отрисовки: {e}"));
                    event_loop.exit();
                }
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &self.view else {
            return;
        };
        let now = Instant::now();
        if now >= self.next_tick {
            self.next_tick = now + TICK;
            view.window.request_redraw();
            // Возвращаем окно наверх (Win+D и т.п.). Повтор того же уровня winit
            // пропускает, поэтому переключаем.
            if now.duration_since(self.raised) >= Duration::from_secs(2) {
                self.raised = now;
                if view.window.is_minimized() == Some(true) {
                    view.window.set_minimized(false);
                }
                view.window.set_window_level(WindowLevel::Normal);
                view.window.set_window_level(WindowLevel::AlwaysOnTop);
            }
            // Чтобы CI не завис, если снимок так и не получился.
            if self.shot.is_some() && self.started.elapsed() > Duration::from_secs(60) {
                event_loop.exit();
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
    }
}

/// Номер котика под точкой.
fn hit(x: f32, y: f32) -> Option<usize> {
    let column = ((x - (W / 2.0 - CELL * 2.5)) / CELL).floor();
    ((68.0..252.0).contains(&y) && (0.0..5.0).contains(&column)).then_some(column as usize)
}

/// Режет спрайт-ленту на кадры.
fn frames(png: &[u8]) -> Result<Vec<Pixmap>, Box<dyn Error>> {
    let strip = Pixmap::decode_png(png)?;
    let side = strip.height();
    (0..FRAMES as u32)
        .map(|n| {
            IntRect::from_xywh((n * side) as i32, 0, side, side)
                .and_then(|area| strip.as_ref().clone_rect(area))
                .ok_or_else(|| "спрайт неверного размера".into())
        })
        .collect()
}

fn paint(color: Rgb, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color[0], color[1], color[2], alpha);
    paint.anti_alias = true;
    paint
}

/// Прямоугольник по центру и размеру со скруглением `r`.
fn rounded(cx: f32, cy: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let (left, top, right, bottom) = (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
    let mut p = PathBuilder::new();
    p.move_to(left + r, top);
    p.line_to(right - r, top);
    p.quad_to(right, top, right, top + r);
    p.line_to(right, bottom - r);
    p.quad_to(right, bottom, right - r, bottom);
    p.line_to(left + r, bottom);
    p.quad_to(left, bottom, left, bottom - r);
    p.line_to(left, top + r);
    p.quad_to(left, top, left + r, top);
    p.close();
    p.finish()
}

/// Переносит контуры букв из шрифта в путь tiny-skia.
struct Outline(PathBuilder);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_finds_cat_under_cursor() {
        assert_eq!(hit(25.0, 150.0), Some(0));
        assert_eq!(hit(380.0, 150.0), Some(2));
        assert_eq!(hit(735.0, 150.0), Some(4));
        assert_eq!(hit(10.0, 150.0), None);
        assert_eq!(hit(380.0, 300.0), None);
    }

    #[test]
    fn sprites_and_font_load() {
        for png in CATS {
            assert_eq!(frames(png).unwrap().len(), FRAMES);
        }
        assert!(Face::parse(FONT, 0).unwrap().glyph_index('ё').is_some());
    }
}
