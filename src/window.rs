//! Окно выбора. Всё рисуется вручную по фиксированным координатам 760x340.

use crate::store::{self, LEVELS};
use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind, ViewportCommand,
    WindowLevel, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(0x25, 0x23, 0x3f);
const CARD: Color32 = Color32::from_rgb(0x35, 0x32, 0x5a);
const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf1, 0xff);
const MUTED: Color32 = Color32::from_rgb(0x8e, 0x89, 0xb5);
const COLORS: [Color32; 5] = [
    Color32::from_rgb(0xff, 0x5d, 0x73),
    Color32::from_rgb(0xff, 0x9f, 0x45),
    Color32::from_rgb(0xff, 0xd1, 0x66),
    Color32::from_rgb(0x9b, 0xde, 0x5a),
    Color32::from_rgb(0x35, 0xd6, 0xa4),
];
/// Спрайт-ленты: FRAMES кадров 256x256 в ряд.
const CATS: [&[u8]; 5] = [
    include_bytes!("../assets/cat1.png"),
    include_bytes!("../assets/cat2.png"),
    include_bytes!("../assets/cat3.png"),
    include_bytes!("../assets/cat4.png"),
    include_bytes!("../assets/cat5.png"),
];
const FRAMES: usize = 8;

pub struct Shot {
    pub file: PathBuf,
    pub hover: Option<usize>,
}

pub fn run(dir: &Path, shot: Option<Shot>) -> ExitCode {
    let done = Arc::new(AtomicBool::new(false));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Энергокотики")
            .with_inner_size([760.0, 340.0])
            .with_decorations(false)
            .with_resizable(false)
            .with_minimize_button(false)
            .with_maximize_button(false)
            .with_taskbar(false)
            .with_always_on_top(),
        centered: true,
        ..Default::default()
    };
    let (app_dir, app_done) = (dir.to_path_buf(), done.clone());
    let result = eframe::run_native(
        "cat-energy",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, app_dir, app_done, shot)?))),
    );
    if let Err(e) = result {
        store::log_error(dir, &format!("окно не открылось: {e}"));
    }
    if done.load(Ordering::Relaxed) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

struct App {
    dir: PathBuf,
    cats: Vec<egui::TextureHandle>,
    done: Arc<AtomicBool>,
    error: Option<String>,
    started: Instant,
    raised: Instant,
    /// Режим `--screenshot`: настоящая мышь игнорируется.
    screenshot_mode: bool,
    shot: Option<PathBuf>,
    forced_hover: Option<usize>,
}

impl App {
    fn new(
        ctx: &egui::Context,
        dir: PathBuf,
        done: Arc<AtomicBool>,
        shot: Option<Shot>,
    ) -> Result<Self, image::ImageError> {
        let mut fonts = egui::FontDefinitions::default();
        let font = egui::FontData::from_static(include_bytes!("../assets/font.ttf"));
        fonts.font_data.insert("cat".into(), Arc::new(font));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "cat".into());
        ctx.set_fonts(fonts);

        let cats = CATS
            .iter()
            .map(|png| {
                let img = image::load_from_memory(png)?.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                Ok(ctx.load_texture("cat", color, egui::TextureOptions::LINEAR))
            })
            .collect::<Result<_, image::ImageError>>()?;

        let screenshot_mode = shot.is_some();
        let (shot, forced_hover) = shot.map_or((None, None), |s| (Some(s.file), s.hover));
        Ok(Self {
            dir,
            cats,
            done,
            error: None,
            started: Instant::now(),
            raised: Instant::now(),
            screenshot_mode,
            shot,
            forced_hover,
        })
    }

    fn choose(&mut self, ctx: &egui::Context, level: usize) {
        match store::save(&self.dir, level) {
            // Первая неудача: показать ошибку. Второй клик закроет в любом случае,
            // чтобы не запереть пользователя в окне.
            Err(e) if self.error.is_none() => {
                store::log_error(&self.dir, &format!("не удалось сохранить: {e}"));
                self.error = Some(format!("не сохранилось: {e}\nкликните ещё раз"));
            }
            result => {
                if let Err(e) = result {
                    store::log_error(&self.dir, &format!("выбор {level} потерян: {e}"));
                }
                self.done.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Закрыть окно можно только выбором котика (Alt+F4 и т.п. отменяем).
        if ctx.input(|i| i.viewport().close_requested()) && !self.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        // Возвращаем окно наверх. Переключение уровня нужно: повтор того же winit игнорирует.
        if self.raised.elapsed() >= Duration::from_secs(2) {
            self.raised = Instant::now();
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        }
        ctx.request_repaint_after(Duration::from_millis(60));
        // Чтобы CI не завис, если снимок так и не пришёл.
        if self.screenshot_mode && self.started.elapsed() > Duration::from_secs(60) {
            std::process::exit(1);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let full = ui.max_rect();
        let (top, mid) = (full.top(), full.center().x);
        let cell = 144.0;
        let column = |i: usize| mid + cell * (i as f32 - 2.0);

        let mut hovered = self.forced_hover;
        let mut clicked = None;
        for i in 0..5 {
            let area = Rect::from_center_size(pos2(column(i), top + 160.0), vec2(cell, 184.0));
            // Sense::CLICK без фокуса: случайный Enter/пробел ничего не выберет.
            let response = ui
                .interact(area, ui.scope_id().with(i), Sense::CLICK)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.hovered() && !self.screenshot_mode {
                hovered = Some(i);
            }
            if response.clicked() {
                clicked = Some(i);
            }
        }

        let time = ui.input(|i| i.time);
        let painter = ui.painter();
        let font = |size| FontId::new(size, FontFamily::Proportional);
        let accent = hovered.map_or(MUTED, |i| COLORS[i]);
        painter.rect_filled(full, 0.0, BG);
        painter.rect_stroke(full, 0.0, Stroke::new(3.0, accent), StrokeKind::Inside);
        painter.text(
            pos2(mid, top + 38.0),
            Align2::CENTER_CENTER,
            "уровень вашей энергии:",
            font(30.0),
            TEXT,
        );

        for (i, cat) in self.cats.iter().enumerate() {
            let on = hovered == Some(i);
            if on {
                let card = Rect::from_center_size(pos2(column(i), top + 148.0), vec2(142.0, 152.0));
                painter.rect_filled(card, 18.0, CARD);
            }
            let frame = ((time * 8.0) as usize + i * 3) % FRAMES;
            let step = 1.0 / FRAMES as f32;
            let uv = Rect::from_min_max(
                pos2(frame as f32 * step, 0.0),
                pos2((frame + 1) as f32 * step, 1.0),
            );
            let size = if on { 146.0 } else { 126.0 };
            let place = Rect::from_center_size(pos2(column(i), top + 146.0), vec2(size, size));
            painter.image(cat.id(), place, uv, Color32::WHITE);

            // Сегмент шкалы: заполняется до котика под мышкой.
            let lit = hovered.is_some_and(|h| i <= h);
            let bar = Rect::from_center_size(pos2(column(i), top + 241.0), vec2(cell - 5.0, 18.0));
            let color = if lit {
                COLORS[i]
            } else {
                COLORS[i].gamma_multiply(0.28)
            };
            painter.rect_filled(bar, 7.0, color);
        }

        let (label, size, color) = match (&self.error, hovered) {
            (Some(error), _) => (error.as_str(), 15.0, COLORS[0]),
            (None, Some(i)) => (LEVELS[i], 40.0, COLORS[i]),
            (None, None) => ("наведите на котика", 22.0, MUTED),
        };
        let at = pos2(mid, top + 294.0);
        painter.text(at, Align2::CENTER_CENTER, label, font(size), color);

        if let Some(level) = clicked {
            self.choose(ui.ctx(), level);
        }

        if let Some(file) = self.shot.take_if(|_| self.started.elapsed().as_secs() >= 2) {
            ui.ctx().request_screenshot(move |img| {
                let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                let (w, h) = (img.width() as u32, img.height() as u32);
                let kind = image::ExtendedColorType::Rgba8;
                let ok = image::save_buffer(&file, &rgba, w, h, kind).is_ok();
                std::process::exit(if ok { 0 } else { 1 });
            });
        }
    }
}
