#!/usr/bin/env python3
"""Рисует 5 котиков и пишет assets/cat1.png..cat5.png (спрайт-лента 8 кадров по 256x256).
Нужно только при изменении рисунков: pip install cairosvg pillow. Приложению Python не нужен."""
import io, math, pathlib
import cairosvg
from PIL import Image

SIZE, FRAMES = 256, 8
INK, PINK, WHITE = "#1a1730", "#ff8fa3", "#ffffff"
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets"

def p(d, fill="none", sw=6, stroke=INK, extra=""):
    return f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round" {extra}/>'
def el(cx, cy, rx, ry, fill, sw=6, stroke=INK, extra=""):
    return f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" {extra}/>'
def dot(cx, cy, r, fill=INK):
    return el(cx, cy, r, r, fill, 0, "none")
def g(body, tr):
    return f'<g transform="{tr}">{body}</g>'

def head(fur, inner=PINK, ear_drop=0):
    """Голова с центром в (0,0), ширина ~150. ear_drop опускает уши (грусть)."""
    d = ear_drop
    s  = p(f"M-68,-14 L{-70-d},{-76+d*1.6} L-22,-52 Z", fur)
    s += p(f"M68,-14 L{70+d},{-76+d*1.6} L22,-52 Z", fur)
    s += p(f"M-56,-34 L{-60-d*.7},{-60+d*1.4} L-36,-48 Z", inner, 0)
    s += p(f"M56,-34 L{60+d*.7},{-60+d*1.4} L36,-48 Z", inner, 0)
    s += p("M0,-58 C48,-58 76,-30 76,6 C76,42 44,60 0,60 C-44,60 -76,42 -76,6 C-76,-30 -48,-58 0,-58 Z", fur)
    return s
def whiskers(droop=0):
    s = ""
    for side in (-1, 1):
        s += p(f"M{side*54},20 L{side*92},{12+droop}", sw=3.5)
        s += p(f"M{side*54},30 L{side*90},{34+droop*1.5}", sw=3.5)
    return s
def nose(y=14):
    return p(f"M-7,{y} L7,{y} L0,{y+8} Z", PINK, 3)

def cat1(t):  # критический: растёкся лужей, душа покидает тело
    fur, shade = "#9aa6cf", "#7f8bb5"
    breathe = math.sin(2*math.pi*t)*2
    s  = el(128, 232, 116, 13, "#000000", 0, "none", 'opacity="0.28"')
    s += p(f"M20,226 C14,200 60,{190-breathe} 112,{192-breathe} C170,{188-breathe} 236,200 238,222 C240,238 196,236 128,236 C60,238 24,240 20,226 Z", fur)
    s += p("M214,222 C252,214 250,186 232,188", sw=17) + p("M214,222 C252,214 250,186 232,188", sw=8, stroke=fur)
    h  = head(fur, "#c98a9e", ear_drop=14)
    for x in (-32, 32):  # глаза крестиком
        h += p(f"M{x-12},-12 L{x+12},8 M{x+12},-12 L{x-12},8", sw=7)
        h += p(f"M{x-16},16 Q{x},26 {x+16},16", sw=4, stroke=shade)
    h += p("M-22,32 Q0,22 22,32 Q14,46 0,44 Q-14,46 -22,32 Z", INK, 4)
    h += p("M2,38 C0,58 6,72 20,70 C32,68 28,52 18,38 Z", PINK, 4) + p("M11,44 L16,60", sw=2.5)
    h += nose() + whiskers(14)
    s += g(h, f"translate(104,{166+breathe}) rotate(-9) scale(0.92)")
    # душа-призрак
    y = 74 - 24*t; x = 196 + math.sin(2*math.pi*t)*9
    gh  = p("M-25,24 C-28,-6 -20,-28 0,-28 C20,-28 28,-6 25,24 L14,16 L5,27 L-5,16 L-15,27 Z", WHITE, 4)
    gh += p("M-19,-18 L-20,-36 L-7,-26 M19,-18 L20,-36 L7,-26", WHITE, 4)
    gh += p("M-15,-6 Q-9,-13 -3,-6 M3,-6 Q9,-13 15,-6", sw=3.5) + p("M-7,3 Q0,10 7,3", sw=3.5)
    gh += el(0, -46, 15, 5, "none", 4, "#ffd166")
    s += g(gh, f"translate({x:.1f},{y:.1f})").replace("<g ", f'<g opacity="{1-0.45*t:.2f}" ')
    # пустая батарейка мигает
    if t < 0.6:
        s += p("M22,26 h46 v24 h-46 Z", "none", 5, "#ff5d73") + p("M72,33 v10", sw=6, stroke="#ff5d73")
        s += p("M30,33 v10", sw=6, stroke="#ff5d73")
    return s

def cat2(t):  # низкий: клюёт носом в кружку кофе
    fur, shade = "#c7a58c", "#9d7c66"
    nod  = [0, 3, 8, 14, 20, 23, -9, -2][int(t*FRAMES)]
    lid  = [.62, .68, .76, .86, .97, 1, 0, .45][int(t*FRAMES)]  # 1 = закрыты
    s  = el(128, 238, 86, 11, "#000000", 0, "none", 'opacity="0.28"')
    s += p("M62,236 C50,176 76,140 128,140 C180,140 206,176 194,236 Z", fur)
    h  = head(fur, "#c98a9e", ear_drop=8)
    h += p("M-10,-56 C-14,-76 2,-80 4,-72 M2,-57 C8,-72 22,-72 20,-64", sw=4.5)  # вихры
    for i, x in enumerate((-32, 32)):
        h += el(x, -4, 17, 17, WHITE, 4) + dot(x, 3, 7)
        top, cut = -24, -23 + 38*lid
        h += p(f"M{x-20},{top} L{x+20},{top} L{x+20},{cut:.0f} Q{x},{cut+5:.0f} {x-20},{cut:.0f} Z", fur, 0)
        h += p(f"M{x-19},{cut:.0f} Q{x},{cut+5:.0f} {x+19},{cut:.0f}", sw=5)
        h += p(f"M{x-17},17 Q{x},30 {x+17},17", sw=5, stroke="#7a5a86")  # мешки
    h += nose(18) + p("M-16,38 Q-8,32 0,38 Q8,44 16,38", sw=4) + whiskers(9)
    s += g(h, f"translate(128,{108+nod}) rotate({nod*0.35:.1f})")
    # кружка
    s += p("M164,190 C194,188 192,222 160,220", sw=13) + p("M164,190 C194,188 192,222 160,220", sw=4, stroke="#ff9f45")
    s += p("M90,180 L166,180 L160,228 Q158,236 148,236 L108,236 Q98,236 96,228 Z", "#ff9f45")
    s += el(128, 180, 38, 8, "#6b3f2a", 5)
    s += f'<text x="128" y="218" font-family="DejaVu Sans" font-weight="bold" font-size="22" text-anchor="middle" fill="{INK}">SOS</text>'
    for x in (88, 168):
        s += el(x, 204, 17, 14, fur, 5) + p(f"M{x-5},213 v-7 M{x+5},213 v-7", sw=3)
    zz = int(t*3)+1
    for k in range(zz):
        x, y, a = 206+k*14, 66-k*18, 9+k*3
        s += p(f"M{x},{y} h{a} l{-a},{a} h{a}", sw=4.5, stroke="#d9d4ee")
    return s

def cat3(t):  # средний: буханка с лицом «ну такое»
    fur, stripe = "#f3dcae", "#d9b56f"
    sw_ = math.sin(2*math.pi*t)*16
    blink = int(t*FRAMES) == 5
    s  = el(128, 234, 100, 12, "#000000", 0, "none", 'opacity="0.28"')
    tail = f"M204,214 C244,212 {240+sw_:.0f},168 {222+sw_:.0f},150"
    s += p(tail, sw=26) + p(tail, sw=15, stroke=fur)
    s += p("M36,232 C28,166 66,136 128,136 C190,136 228,166 220,232 Q128,242 36,232 Z", fur)
    s += p("M52,176 q14,4 22,14 M46,198 q14,0 24,8 M204,176 q-14,4 -22,14 M210,198 q-14,0 -24,8", sw=7, stroke=stripe)
    h  = head(fur)
    h += p("M-14,-55 v18 M0,-57 v24 M14,-55 v18", sw=7, stroke=stripe)
    for x in (-32, 32):
        if blink:
            h += p(f"M{x-18},0 L{x+18},0", sw=6)
        else:
            h += p(f"M{x-18},-4 L{x+18},-4 C{x+17},22 {x-17},22 {x-18},-4 Z", WHITE, 5)
            h += p(f"M{x-7},-4 C{x-7},12 {x+7},12 {x+7},-4 Z", INK, 0)
            h += p(f"M{x-21},-5 L{x+21},-5", sw=7)
    h += nose(16) + p("M-15,37 L15,37", sw=5) + whiskers(3)
    s += g(h, "translate(128,118)")
    for x in (98, 158):
        s += el(x, 229, 20, 12, fur, 5) + p(f"M{x-6},238 v-7 M{x+6},238 v-7", sw=3)
    for k in range(int(t*4)):
        s += dot(196+k*17, 52-k*5, 6, "#d9d4ee")
    return s

def cat4(t):  # высокий: довольный, машет лапой
    fur, stripe = "#ffa552", "#e07a2a"
    bob = math.sin(4*math.pi*t)*3
    wave = math.sin(4*math.pi*t)*22
    s  = el(128, 238, 82, 11, "#000000", 0, "none", 'opacity="0.28"')
    tail = f"M78,220 C30,224 {24-wave*0.4:.0f},180 {42-wave*0.5:.0f},158"
    s += p(tail, sw=26) + p(tail, sw=15, stroke=fur)
    s += p("M68,236 C58,172 84,146 128,146 C172,146 198,172 188,236 Z", fur)
    s += el(128, 208, 30, 30, "#fff1dc", 0, "none")
    for x in (104, 146):
        s += el(x, 232, 19, 12, fur, 5) + p(f"M{x-6},241 v-7 M{x+6},241 v-7", sw=3)
    h  = head(fur)
    h += p("M-14,-55 v16 M0,-57 v22 M14,-55 v16", sw=7, stroke=stripe)
    h += el(-48, 22, 13, 9, PINK, 0, "none") + el(48, 22, 13, 9, PINK, 0, "none")
    for x in (-32, 32):
        h += p(f"M{x-17},4 Q{x},-24 {x+17},4", sw=8)
    h += nose(8) + p("M-30,24 Q-15,26 0,22 Q15,26 30,24 C28,50 14,56 0,56 C-14,56 -28,50 -30,24 Z", "#7a1f3d", 5)
    h += p("M-17,48 Q0,30 17,48 Q9,56 0,56 Q-9,56 -17,48 Z", PINK, 0) + whiskers(-6)
    s += g(h, f"translate(122,{102+bob:.1f}) rotate({wave*0.12:.1f})")
    arm  = p("M-13,6 C-16,-26 -18,-48 -12,-58 C-4,-72 22,-70 22,-52 C22,-36 14,-24 13,6", fur)
    arm += el(4, -52, 9, 8, PINK, 0, "none") + dot(-6, -62, 3.5, PINK) + dot(6, -66, 3.5, PINK) + dot(16, -60, 3.5, PINK)
    s += g(arm, f"translate(184,184) rotate({28+wave*0.8:.1f})")
    for k, (x, y) in enumerate(((34, 56), (222, 62), (40, 118))):
        r = 6 + 8*abs(math.sin(2*math.pi*(t + k/3)))
        s += p(f"M{x},{y-r} Q{x},{y} {x+r},{y} Q{x},{y} {x},{y+r} Q{x},{y} {x-r},{y} Q{x},{y} {x},{y-r} Z", "#fff2a8", 2, "#fff2a8")
    return s

def cat5(t):  # полный: турбо-кот, летает и орёт от счастья
    fur, stripe = "#ffd23f", "#f29b1d"
    jump = abs(math.sin(2*math.pi*t))*24
    spin = math.sin(2*math.pi*t)*9
    s  = el(128, 240, 76-jump, 10-jump*0.2, "#000000", 0, "none", 'opacity="0.28"')
    for k, (x, y, sc) in enumerate(((24, 44, 1), (214, 30, 1.1), (26, 150, .8), (226, 140, .9))):
        if (int(t*FRAMES) + k) % 2 == 0:
            s += g(p("M8,-4 L-10,24 L2,24 L-8,50 L22,14 L9,14 L20,-4 Z", "#fff2a8", 4), f"translate({x},{y}) scale({sc})")
    c = ""
    tail = f"M36,82 C86,104 {126+spin*2:.0f},74 {112+spin*3:.0f},36"
    c += p(tail, sw=28) + p(tail, sw=17, stroke=fur)
    for d in ("M-38,56 L-96,-30", "M38,56 L96,-30", "M-30,74 L-58,108", "M30,74 L58,108"):
        c += p(d, sw=34) + p(d, sw=23, stroke=fur)
    for x, y in ((-99, -35), (99, -35), (-60, 110), (60, 110)):
        c += el(x, y, 17, 16, fur, 5) + el(x, y+2, 7, 6, PINK, 0, "none")
    c += el(0, 52, 46, 40, fur)
    # взъерошенная шерсть за головой
    pts = []
    for i in range(32):
        a = i*math.pi/16; r = 1.0 if i % 2 else 1.19
        pts.append(f"{math.cos(a)*76*r:.0f},{math.sin(a)*58*r-4:.0f}")
    c += p("M" + " L".join(pts) + " Z", fur, 5)
    h  = head(fur)
    h += p("M-14,-55 v16 M0,-57 v22 M14,-55 v16", sw=7, stroke=stripe)
    for x in (-32, 32):
        h += el(x, -10, 27, 29, WHITE, 5) + el(x, -8, 18, 20, INK, 0, "none")
        j = 2 if int(t*FRAMES) % 2 else -2
        h += dot(x-6+j, -17, 8, WHITE) + dot(x+8, 1-j, 4, WHITE)
    h += nose(16) + p("M-42,26 Q0,34 42,26 C38,60 20,66 0,66 C-20,66 -38,60 -42,26 Z", "#7a1f3d", 5)
    h += p("M-31,30 L-24,43 L-17,32 M31,30 L24,43 L17,32", WHITE, 3)
    h += p("M-22,59 Q0,38 22,59 Q12,66 0,66 Q-12,66 -22,59 Z", PINK, 0) + whiskers(-12)
    c += h
    s += g(c, f"translate(128,{128-jump:.1f}) rotate({spin:.1f}) scale(0.86)")
    return s

def render(svg_body, size=SIZE):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">{svg_body}</svg>'
    png = cairosvg.svg2png(bytestring=svg.encode(), output_width=size, output_height=size)
    return Image.open(io.BytesIO(png)).convert("RGBA")

def main():
    OUT.mkdir(exist_ok=True)
    for n, fn in enumerate((cat1, cat2, cat3, cat4, cat5), 1):
        strip = Image.new("RGBA", (SIZE*FRAMES, SIZE))
        for i in range(FRAMES):
            strip.paste(render(fn(i/FRAMES)), (i*SIZE, 0))
        strip.save(OUT / f"cat{n}.png", optimize=True)

if __name__ == "__main__":
    main()
