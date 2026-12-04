"""The v0.3.9.8 themes: Storm Core, Silicon Lab, Core Matrix, Redline.

Each theme is a fixed picture (bg.png, drawn here: it is sent to the screen once) with the moving widgets on top.
generate_themes.py calls write_all(); the approved mockups are in design/v0.3.9.8/.
"""
import json
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]
FONTS = ROOT / "scripts" / "vendor" / "libre_panel" / "fonts"
S = 3  # the art is drawn 3 times larger, then reduced: smooth edges

BOLD, SEMI, MED = "builtin:Barlow-Bold", "builtin:Barlow-SemiBold", "builtin:Barlow-Medium"
COND = "builtin:BarlowCondensed-SemiBold"
MONO, MONOB = "builtin:JetBrainsMono-Medium", "builtin:JetBrainsMono-Bold"


class Art:
    """A background in theme pixels: every call takes 1x coordinates."""

    def __init__(self, w, h, top, bottom, seed):
        self.w, self.h = w, h
        self.rnd = random.Random(seed)  # same picture at every run
        column = Image.new("RGB", (1, 2))
        column.putpixel((0, 0), rgb(top))
        column.putpixel((0, 1), rgb(bottom))
        self.im = column.resize((w * S, h * S), Image.BILINEAR).convert("RGBA")

    def layer(self):
        im = Image.new("RGBA", self.im.size)
        return im, ImageDraw.Draw(im)

    def put(self, layer, blur=0):
        if blur:
            layer = layer.filter(ImageFilter.GaussianBlur(blur * S))
        self.im.alpha_composite(layer)

    def line(self, pts, color, width=1, glow=0):
        for blur in ((glow, 0) if glow else (0,)):
            im, d = self.layer()
            d.line([(x * S, y * S) for x, y in pts], fill=color, width=round(width * S * (3 if blur else 1)),
                   joint="curve")
            self.put(im, blur)

    def rect(self, x, y, w, h, fill=None, outline=None, radius=0, width=1):
        im, d = self.layer()
        d.rounded_rectangle([x * S, y * S, (x + w) * S - 1, (y + h) * S - 1], radius * S, fill=fill,
                            outline=outline, width=width * S)
        self.put(im)

    def dot(self, x, y, r, fill, outline=None, width=1):
        im, d = self.layer()
        d.ellipse([(x - r) * S, (y - r) * S, (x + r) * S, (y + r) * S], fill=fill, outline=outline, width=width * S)
        self.put(im)

    def arc(self, cx, cy, r, start, end, color, width, glow=0):
        for blur in ((glow, 0) if glow else (0,)):
            im, d = self.layer()
            d.arc([(cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S], start, end, fill=color, width=width * S)
            self.put(im, blur)

    def label(self, x, y, text, size, color, anchor="ma", font="Barlow-SemiBold.ttf"):
        im, d = self.layer()
        d.text((x * S, y * S), text, font=ImageFont.truetype(str(FONTS / font), size * S), fill=color, anchor=anchor)
        self.put(im)

    def done(self):
        return self.im.convert("RGB").resize((self.w, self.h), Image.LANCZOS)


def rgb(c):
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


# --- widgets -------------------------------------------------------------------

def metric(id_, x, y, sensor, size, fmt="{value:.0f}%", color="@text", font=BOLD, align="left", **kw):
    return dict(type="metric", id=id_, x=x, y=y, sensor=sensor, format=fmt, font_size=size, color=color,
                font=font, align=align, **kw)


def text(id_, x, y, value, size=9, color="@muted", align="left", font=SEMI, spacing=1.5):
    return dict(type="text", id=id_, x=x, y=y, text=value, font_size=size, color=color, align=align, font=font,
                letter_spacing=spacing)


def clock(id_, x, y, size, fmt="%H:%M", color="@text", font=BOLD, align="left", **kw):
    return dict(type="clock", id=id_, x=x, y=y, format=fmt, font_size=size, color=color, font=font, align=align, **kw)


def ring(id_, cx, cy, d, sensor, color, thickness, **kw):
    w = dict(type="gauge", id=id_, x=cx - d // 2, y=cy - d // 2, w=d, h=d, sensor=sensor, color=color,
             thickness=thickness, background="@track", ticks=0, smooth=True)
    w.update(kw)
    return w


def bar(id_, x, y, w, h, sensor, color, **kw):
    b = dict(type="bar", id=id_, x=x, y=y, w=w, h=h, sensor=sensor, color=color, background="@track", radius=2,
             smooth=True)
    b.update(kw)
    return b


def graph(id_, x, y, w, h, sensor, color, top=100):
    return dict(type="graph", id=id_, x=x, y=y, w=w, h=h, sensor=sensor, history=120, min=0, max=top, color=color,
                fill=True, fill_fade=True, smooth=True, line_width=1, grid=0, fill_alpha=0.25)


def net(x, y, gap, color_up, color_down, size=12, font=SEMI):
    """Upload and download, each with its label, `gap` pixels apart."""
    out = []
    for n, (key, label, color) in enumerate((("up", "UP", color_up), ("down", "DOWN", color_down))):
        left = x + n * gap
        out.append(text(f"net-{key}-label", left, y + 3, label, 8))
        out.append(metric(f"net-{key}", left + 32, y, f"net.{key}", size,
                          "{value:rate} {value:rate_unit}", color, font))
    return out


HOT = [{"above": 85, "color": "@crit"}]


# --- Storm Core ----------------------------------------------------------------

def bolt(art, a, b, spread, color, width, depth=5):
    """A jagged line from a to b (midpoint displacement) with a glow and two short branches."""
    pts = [a, b]
    for _ in range(depth):
        nxt = [pts[0]]
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            nx, ny = y0 - y1, x1 - x0
            k = art.rnd.uniform(-spread, spread)
            nxt += [((x0 + x1) / 2 + nx * k, (y0 + y1) / 2 + ny * k), (x1, y1)]
        pts = nxt
    art.line(pts, color + "cc", width, glow=3)
    art.line(pts, "#e8f6ffcc", max(width * 0.4, 0.5))
    for at in (len(pts) // 3, 2 * len(pts) // 3):
        x, y = pts[at]
        end = (x + art.rnd.uniform(-34, 34), y + art.rnd.uniform(10, 38))
        art.line([(x, y), ((x + end[0]) / 2 + art.rnd.uniform(-7, 7), (y + end[1]) / 2), end], color + "88", 0.7, glow=2)


def storm_art(w, h, cx, cy, r, cards):
    art = Art(w, h, "#0b1230", "#02040c", seed=8)
    clouds, d = art.layer()
    for _ in range(70):
        x, y, cr = art.rnd.uniform(0, w), art.rnd.uniform(-20, h * 0.45), art.rnd.uniform(18, 55)
        d.ellipse([(x - cr) * S, (y - cr * 0.5) * S, (x + cr) * S, (y + cr * 0.5) * S],
                  fill=(70, 96, 170, art.rnd.randint(14, 38)))
    art.put(clouds, 10)
    for ang in (205, 335, 150, 25):  # from the ring outwards
        a = (cx + r * math.cos(math.radians(ang)), cy + r * math.sin(math.radians(ang)))
        b = (cx + (r + 120) * math.cos(math.radians(ang)), cy + (r + 120) * math.sin(math.radians(ang)))
        bolt(art, a, b, 0.22, "#3aa8ff", 1.6)
    art.dot(cx, cy, r, "#050a1ce6")
    art.arc(cx, cy, r, 0, 360, "#3aa8ff", 2, glow=5)
    art.arc(cx, cy, r - 6, 0, 360, "#1b3a72", 1)
    for x, y, cw, ch in cards:
        art.rect(x, y, cw, ch, fill="#08102acc", outline="#2f6fd0aa", radius=8)
    return art.done()


def storm(w, h):
    portrait = h > w
    if portrait:
        cx, cy, r = 160, 196, 98
        cards = [(8, 308, 148, 108), (164, 308, 148, 108), (8, 424, 304, 48)]
    else:
        cx, cy, r = 240, 152, 98
        cards = [(8, 66, 118, 176), (354, 66, 118, 176), (8, 262, 464, 50)]
    add = [dict(type="image", id="bg", x=0, y=0, w=w, h=h, src="bg.png", locked=True),
           text("title", 12, 8, "STORM CORE", 13, "@text", font=BOLD, spacing=4),
           clock("clock", w - 12, 4, 28, align="right"),
           clock("date", 12, 28, 11, "%a %d %b", "@muted", MED, tabular=False),
           ring("cpu-ring", cx, cy, (r - 10) * 2, "cpu.load", "@accent", 9, color2="@violet", color_rules=HOT),
           text("cpu-label", cx, cy - 46, "CPU", 12, "@accent", "center", BOLD, 3),
           metric("cpu-load", cx, cy - 27, "cpu.load", 46, align="center"),
           metric("cpu-temp", cx, cy + 30, "cpu.temp", 18, "{value:.0f}{unit}", "@muted", SEMI, "center")]
    for key, label, card, color in (("gpu", "GPU", cards[0], "@violet"), ("mem", "RAM", cards[1], "@green")):
        x, y, cw, ch = card
        mid = x + cw // 2
        d = 70 if portrait else 92
        top = y + 22 + d // 2
        add += [text(f"{key}-label", mid, y + 7, label, 10, color, "center", BOLD, 3),
                ring(f"{key}-ring", mid, top, d, f"{key}.load", color, 6, color_rules=HOT),
                metric(f"{key}-load", mid, top - 11, f"{key}.load", 18, align="center")]
        if key == "gpu":
            add.append(metric("gpu-temp", mid, y + ch - (15 if portrait else 38), "gpu.temp", 12 if portrait else 22,
                              "{value:.0f}{unit}", align="center"))
        else:
            add.append(metric("mem-used", mid, y + ch - (15 if portrait else 38), "mem.used", 12 if portrait else 22,
                              "{value:.1f} GB", align="center"))
        if not portrait:
            add.append(text(f"{key}-sub", mid, y + ch - 14, "TEMPERATURE" if key == "gpu" else "USED", 8,
                            align="center"))
    x, y, cw, ch = cards[2]
    if portrait:
        add += net(x + 14, y + 16, 148, "@accent", "@green")
    else:
        add += net(x + 16, y + 18, 118, "@accent", "@green")
        add.append(graph("cpu-graph", x + 250, y + 8, 202, ch - 16, "cpu.load", "@accent"))
    return storm_art(w, h, cx, cy, r, cards), add


# --- Silicon Lab ---------------------------------------------------------------

def trace(art, x, y, dx, dy, length, color):
    """A PCB track: straight, a 45 degree bend, straight, a solder pad."""
    mid = (x + dx * length, y + dy * length)
    turn = art.rnd.choice((-1, 1))
    ex, ey = dx + (-dy) * turn, dy + dx * turn
    bend = (mid[0] + ex * 10, mid[1] + ey * 10)
    end = (bend[0] + dx * length * 0.6, bend[1] + dy * length * 0.6)
    art.line([(x, y), mid, bend, end], color, 1.2)
    art.dot(*end, 2.6, "#071a12", color)


def chip(art, x, y, w, h):
    for i in range(10, w - 6, 12):
        art.rect(x + i, y - 6, 5, 7, fill="#c9a24a")
        art.rect(x + i, y + h - 1, 5, 7, fill="#c9a24a")
    for i in range(10, h - 6, 12):
        art.rect(x - 6, y + i, 7, 5, fill="#c9a24a")
        art.rect(x + w - 1, y + i, 7, 5, fill="#c9a24a")
    art.rect(x, y, w, h, fill="#0d1114", outline="#3b4a46", radius=6)
    art.rect(x + 6, y + 6, w - 12, h - 12, outline="#1f2b28", radius=4)
    art.dot(x + 14, y + 14, 3, "#3b4a46")


def silicon_art(w, h, chips, panels):
    art = Art(w, h, "#082017", "#03100b", seed=21)
    for _ in range(90):
        dx, dy = art.rnd.choice(((1, 0), (-1, 0), (0, 1), (0, -1)))
        trace(art, art.rnd.randrange(0, w, 8), art.rnd.randrange(0, h, 8), dx, dy, art.rnd.randint(14, 60),
              art.rnd.choice(("#14573c", "#10462f", "#1b6b48")))
    for x, y, cw, ch in chips:
        for i in range(14, cw - 10, 18):
            art.line([(x + i, y - 20), (x + i, y - 4)], "#2fbf7a88", 1)
            art.line([(x + i, y + ch + 4), (x + i, y + ch + 20)], "#2fbf7a88", 1)
        chip(art, x, y, cw, ch)
    art.rect(0, 0, w, 44, fill="#04130de6")  # a calm band behind the title and the clock
    for x, y, cw, ch in panels:
        art.rect(x, y, cw, ch, fill="#04130dee", outline="#1f7a52", radius=4)
    return art.done()


def silicon(w, h):
    portrait = h > w
    if portrait:
        chips = [(34, 76, 114, 114), (172, 76, 114, 114)]
        panels = [(8, 220, 304, 82), (8, 310, 304, 100), (8, 418, 304, 54)]
    else:
        chips = [(26, 76, 128, 128), (184, 76, 128, 128)]
        panels = [(330, 60, 142, 164), (8, 236, 306, 76), (330, 236, 142, 76)]
    add = [dict(type="image", id="bg", x=0, y=0, w=w, h=h, src="bg.png", locked=True),
           text("title", 12, 8, "SILICON LAB", 13, "@accent", font=MONOB, spacing=2),
           clock("clock", w - 12, 5, 24, font=MONOB, align="right"),
           clock("date", 12, 28, 10, "%Y-%m-%d", "@muted", MONO, tabular=False)]
    for (x, y, cw, ch), key, label, color in zip(chips, ("cpu", "gpu"), ("CPU", "GPU"), ("@accent", "@violet")):
        mid = x + cw // 2
        add += [text(f"{key}-label", mid, y + 16, label, 11, color, "center", MONOB, 3),
                metric(f"{key}-load", mid, y + ch // 2 - 20, f"{key}.load", 32, font=MONOB, align="center",
                       color_rules=HOT),
                metric(f"{key}-temp", mid, y + ch // 2 + 22, f"{key}.temp", 15, "{value:.0f}{unit}", color, MONO,
                       "center")]
    # clocks and memory
    x, y, cw, ch = panels[0]
    rows = [("CPU CLK", "cpu.freq", "{value:.0f} MHz"), ("GPU CLK", "gpu.freq", "{value:.0f} MHz"),
            ("RAM", "mem.used", "{value:.1f} GB"), ("VRAM", "gpu.vram_used", "{value:.1f} GB")]  # CPU side, GPU side
    for n, (label, sensor, fmt) in enumerate(rows):
        if portrait:
            lx, ly = x + 12 + (n % 2) * 150, y + 10 + (n // 2) * 36
        else:
            lx, ly = x + 10, y + 8 + n * 39
        add += [text(f"row{n}-label", lx, ly, label, 8, font=MONO),
                metric(f"row{n}", lx, ly + 11, sensor, 16, fmt, font=MONOB)]
    # load history
    x, y, cw, ch = panels[1]
    add += [text("hist-label", x + 8, y + 5, "LOAD HISTORY  CPU / GPU", 8, font=MONO),
            graph("cpu-graph", x + 8, y + 18, (cw - 24) // 2, ch - 26, "cpu.load", "@accent"),
            graph("gpu-graph", x + 16 + (cw - 24) // 2, y + 18, (cw - 24) // 2, ch - 26, "gpu.load", "@violet")]
    x, y, cw, ch = panels[2]
    if portrait:
        add += net(x + 12, y + 18, 150, "@accent", "@violet", 11, MONO)
    else:
        for n, (key, label, color) in enumerate((("up", "UP", "@accent"), ("down", "DOWN", "@violet"))):
            add += [text(f"net-{key}-label", x + 8, y + 8 + n * 32, label, 8, font=MONO),
                    metric(f"net-{key}", x + 8, y + 19 + n * 32, f"net.{key}", 12,
                           "{value:rate} {value:rate_unit}", color, MONOB)]
    return silicon_art(w, h, chips, panels), add


# --- Core Matrix ---------------------------------------------------------------

def matrix_art(w, h, panels, scale):
    art = Art(w, h, "#0c0f16", "#05060a", seed=3)
    for x in range(0, w, 16):
        art.line([(x, 0), (x, h)], "#ffffff0d", 0.5)
    for y in range(0, h, 16):
        art.line([(0, y), (w, y)], "#ffffff0d", 0.5)
    for x, y, cw, ch in panels:
        art.rect(x, y, cw, ch, fill="#0f131ccc", outline="#2b3447")
        for px, py, dx, dy in ((x, y, 1, 1), (x + cw, y, -1, 1), (x, y + ch, 1, -1), (x + cw, y + ch, -1, -1)):
            art.line([(px + dx * 10, py), (px, py), (px, py + dy * 10)], "#ffb020", 1.5)
    x, y, cw, ch, top, bh, step = scale
    for pct in (0, 25, 50, 75, 100):
        ly = top + bh - bh * pct / 100
        art.line([(x + 26, ly), (x + cw - 6, ly)], "#ffffff1c", 0.5)
        art.label(x + 22, ly, str(pct), 7, "#6c7689", "rm")
    for n in range(16):
        art.label(x + 30 + n * step + (step - 4) / 2, top + bh + 3, f"{n + 1:02d}", 7, "#8b95a8")
    return art.done()


def core_matrix(w, h):
    portrait = h > w
    if portrait:
        panels = [(8, 44, 304, 190), (8, 242, 304, 62), (8, 312, 304, 96), (8, 416, 304, 56)]
        top, bh = 66, 148
    else:
        panels = [(8, 44, 314, 188), (330, 44, 142, 188), (8, 240, 314, 72), (330, 240, 142, 72)]
        top, bh = 66, 146
    x, y, cw, ch = panels[0]
    step = (cw - 36) // 16
    add = [dict(type="image", id="bg", x=0, y=0, w=w, h=h, src="bg.png", locked=True),
           text("title", 10, 8, "CORE MATRIX", 13, "@accent", font=BOLD, spacing=4),
           clock("clock", w - 10, 6, 24, align="right"),
           text("up-label", 10, 28, "UPTIME", 8),
           metric("uptime", 56, 25, "sys.uptime", 11, "{value:duration}", "@text", SEMI),
           text("cores-label", x + 8, y + 6, "THREADS", 9),
           metric("cpu-load", x + cw - 8, y + 3, "cpu.load", 15, align="right", color="@accent")]
    for n in range(16):
        add.append(bar(f"core{n + 1}", x + 30 + n * step, top, step - 4, bh, f"cpu.core.{n + 1}.load", "@violet",
                       color2="@accent", direction="up", segments=20, segment_gap=2, radius=0))
    scale = (x, y, cw, ch, top, bh, step)
    # CPU temperature and clock, GPU, RAM. In landscape they sit under the bars and the disks (which hardly move)
    # beside them: numbers beside the bars would join everything into one large zone to send.
    stats = [("CPU TEMP", "cpu.temp", "{value:.0f}{unit}"), ("CLOCK", "cpu.freq", "{value:.0f}"),
             ("GPU", "gpu.load", "{value:.0f}%"), ("GPU TEMP", "gpu.temp", "{value:.0f}{unit}"),
             ("RAM", "mem.load", "{value:.0f}%")]
    x, y, cw, ch = panels[1 if portrait else 2]
    for n, (label, sensor, fmt) in enumerate(stats):
        lx, ly = x + 10 + n * (59 if portrait else 61), y + (14 if portrait else 20)
        add += [text(f"stat{n}-label", lx, ly, label, 8),
                metric(f"stat{n}", lx, ly + 11, sensor, 17, fmt)]
    # disks
    x, y, cw, ch = panels[2 if portrait else 1]
    for n in range(3):
        if portrait:
            ly = y + 8 + n * 28
            add += [text(f"disk{n + 1}-label", x + 10, ly, f"DISK {n + 1}", 9),
                    bar(f"disk{n + 1}", x + 62, ly + 1, cw - 116, 9, f"disk.{n + 1}.load", "@green", segments=24),
                    metric(f"disk{n + 1}-pct", x + cw - 8, ly - 2, f"disk.{n + 1}.load", 12, align="right")]
        else:
            ly = y + 18 + n * 56
            add += [text(f"disk{n + 1}-label", x + 10, ly, f"DISK {n + 1}", 9),
                    metric(f"disk{n + 1}-pct", x + cw - 10, ly - 5, f"disk.{n + 1}.load", 18, align="right"),
                    bar(f"disk{n + 1}", x + 10, ly + 22, cw - 20, 10, f"disk.{n + 1}.load", "@green", segments=20)]
    x, y, cw, ch = panels[3]
    for n, (label, sensor, color) in enumerate((("READ", "disk.read", "@accent"), ("WRITE", "disk.write", "@violet"),
                                                ("UP", "net.up", "@green"), ("DOWN", "net.down", "@text"))):
        if portrait:
            lx, ly = x + 10 + (n % 2) * 150, y + 10 + (n // 2) * 22
            vx, vy = lx + 42, ly - 2
        else:
            lx, ly = x + 8, y + 6 + n * 16
            vx, vy = lx + 42, ly - 2
        add += [text(f"io{n}-label", lx, ly, label, 8),
                metric(f"io{n}", vx, vy, sensor, 11, "{value:rate} {value:rate_unit}", color, SEMI)]
    return matrix_art(w, h, panels, scale), add


# --- Redline -------------------------------------------------------------------

def carbon(art):
    """Carbon fibre: 8 px squares of two weaves."""
    im, d = art.layer()
    for gy in range(0, art.h, 8):
        for gx in range(0, art.w, 8):
            across = (gx // 8 + gy // 8) % 2
            for k in range(4):
                shade = (16, 25, 31, 19)[k]
                box = [gx, gy + k * 2, gx + 7, gy + k * 2 + 1] if across else [gx + k * 2, gy, gx + k * 2 + 1, gy + 7]
                d.rectangle([v * S for v in box], fill=(shade, shade, shade + 3, 255))
    art.put(im)


def redline_art(w, h, cx, cy, r, panels):
    art = Art(w, h, "#101014", "#101014", seed=1)
    carbon(art)
    art.dot(cx, cy, r, "#08080af2", "#4a4a52", 2)
    art.dot(cx, cy, r - 5, None, "#1d1d22", 1)
    art.arc(cx, cy, r - 8, 135 + 270 * 0.85, 405, "#ff1f3d", 4, glow=3)
    for i in range(0, 101, 2):  # the same 135..405 degrees as the gauge on top
        a = math.radians(135 + 270 * i / 100)
        long = i % 10 == 0
        inner = r - (20 if long else 15)
        color = "#ff1f3d" if i >= 85 else "#d8d8de" if long else "#6a6a74"
        art.line([(cx + math.cos(a) * inner, cy + math.sin(a) * inner),
                  (cx + math.cos(a) * (r - 10), cy + math.sin(a) * (r - 10))], color, 1.8 if long else 0.8)
        if long:
            art.label(cx + math.cos(a) * (r - 31), cy + math.sin(a) * (r - 31), str(i // 10), 12, color, "mm",
                      "BarlowCondensed-SemiBold.ttf")
    for x, y, cw, ch in panels:
        art.rect(x, y, cw, ch, fill="#09090bee", outline="#3a3a42", radius=6)
        art.rect(x, y + 8, 3, ch - 16, fill="#ff1f3d")
    return art.done()


def redline(w, h):
    portrait = h > w
    if portrait:
        cx, cy, r = 160, 188, 128
        panels = [(8, 330, 148, 76), (164, 330, 148, 76), (8, 414, 304, 58)]
        shift = (12, 40, 296, 14)
    else:
        cx, cy, r = 170, 184, 124
        panels = [(312, 62, 160, 74), (312, 144, 160, 74), (312, 226, 160, 86)]
        shift = (12, 34, 456, 16)
    sx, sy, sw, sh = shift
    add = [dict(type="image", id="bg", x=0, y=0, w=w, h=h, src="bg.png", locked=True),
           text("title", 12, 8, "REDLINE", 15, "@text", font=BOLD, spacing=6),
           clock("clock", w - 12, 4, 26, font=COND, align="right"),
           bar("shift", sx, sy, sw, sh, "gpu.load", "@green", color2="@crit", segments=20, segment_gap=3, radius=1),
           ring("tach", cx, cy, (r - 40) * 2, "cpu.load", "@accent", 8, cap="flat", color_rules=HOT),
           metric("cpu-load", cx, cy - 36, "cpu.load", 58, "{value:.0f}", font=COND, align="center"),
           text("cpu-label", cx, cy + 30, "CPU %", 11, "@muted", "center", spacing=3),
           metric("cpu-temp", cx, cy + (r - 40), "cpu.temp", 20, "{value:.0f}{unit}", font=COND, align="center")]
    for panel, key, label, sensor, fmt, sub in (
            (panels[0], "gpu", "GPU", "gpu.temp", "{value:.0f}{unit}", ("gpu.load", "{value:.0f}% LOAD")),
            (panels[1], "mem", "RAM", "mem.load", "{value:.0f}%", ("mem.used", "{value:.1f} GB"))):
        x, y, cw, ch = panel
        add += [text(f"{key}-label", x + 12, y + 8, label, 10, "@accent", spacing=3),
                metric(f"{key}-big", x + 12, y + 20, sensor, 30, fmt, font=COND),
                metric(f"{key}-sub", x + 12, y + ch - 19, sub[0], 11, sub[1], "@muted", SEMI)]
    x, y, cw, ch = panels[2]
    if portrait:
        add += [text("vram-label", x + 12, y + 9, "VRAM", 8),
                metric("vram", x + 50, y + 6, "gpu.vram_used", 12, "{value:.1f} GB", font=SEMI)]
        add += net(x + 12, y + 32, 148, "@green", "@text", 12, SEMI)
    else:
        add += [text("vram-label", x + 12, y + 10, "VRAM", 8),
                metric("vram", x + 52, y + 7, "gpu.vram_used", 13, "{value:.1f} GB", font=SEMI)]
        for n, (key, label, color) in enumerate((("up", "UP", "@green"), ("down", "DOWN", "@text"))):
            add += [text(f"net-{key}-label", x + 12, y + 36 + n * 22, label, 8),
                    metric(f"net-{key}", x + 52, y + 33 + n * 22, f"net.{key}", 13,
                           "{value:rate} {value:rate_unit}", color, SEMI)]
    return redline_art(w, h, cx, cy, r, panels), add


# --- the four themes -----------------------------------------------------------

def colours(**kw):
    p = dict(bg="#000000", bg2="#05060a", card="#10141c", edge="#2a3140", text="#f2f5fa", muted="#8d97aa",
             accent="#3aa8ff", violet="#8a6bff", green="#34e0a1", track="#18223c", line="#2a3140", crit="#ff3b5c")
    p.update(kw)
    return p


NEW_THEMES = [
    ("storm-core", "Storm Core", "Electric blue storm: a lit core ring with lightning around it.",
     colours(), storm),
    ("silicon-lab", "Silicon Lab", "A circuit board with CPU and GPU chips, clocks, VRAM and load history.",
     colours(accent="#35e08e", violet="#e0b84a", track="#0f2b1f", text="#e8fff3", muted="#6fae8f"), silicon),
    ("core-matrix", "Core Matrix", "One bar per CPU thread, with disks, disk and network speed and uptime.",
     colours(accent="#ffb020", violet="#3a6ea8", green="#34e0a1", track="#1a2030"), core_matrix),
    ("redline", "Redline", "Race cockpit: carbon fibre, a rev counter for the CPU and a shift light for the GPU.",
     colours(accent="#ff2f4a", green="#38e07b", crit="#ff1f3d", track="#232329", text="#ffffff"), redline),
]


def write(folder, slug, name, desc, pal, layout, w, h):
    art, widgets, *extra = layout(w, h)
    folder.mkdir(parents=True, exist_ok=True)
    art.save(folder / "bg.png")
    for file, picture in (extra[0] if extra else {}).items():  # pictures a widget shows only when its needs hold
        picture.save(folder / file)
    data = {"format": "libre-panel-theme/1", "name": name, "author": "TURMO-OpenSource", "license": "CC0-1.0",
            "description": desc,
            "display": {"model": "turing-3.5", "orientation": "portrait" if h > w else "landscape",
                        "width": w, "height": h},
            "palette": pal, "font": MED, "background": {"color": "@bg2", "image": None}, "refresh_ms": 1000,
            "animation": {"smoothing_ms": 450}, "grid": {"columns": 12, "rows": 8, "gap": 8, "margin": 10},
            "style": {"card": "flat", "radius": 10, "glow": 0.0, "backdrop": "flat", "display_font": BOLD,
                      "text_font": MED},
            "widgets": widgets}
    (folder / "theme.json").write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def write_all(themes_dir, themes=None):
    """themes/<slug> (480x320) and <slug>-320x480: theme.json and the fixed picture bg.png. Called by the generator."""
    made = []
    for slug, name, desc, pal, layout in themes or NEW_THEMES:
        for suffix, (w, h) in (("", (480, 320)), ("-320x480", (320, 480))):
            folder = Path(themes_dir) / (slug + suffix)
            write(folder, slug, name, desc, pal, layout, w, h)
            made.append(str(folder))
    return made
