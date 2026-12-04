"""The v0.3.9.12 themes: seven calm ones, seven creative ones (portrait mockups in design/v0.3.9.12/).

Every layout(w, h) returns (picture, widgets, extra pictures), portrait 320x480 or landscape 480x320.
`locked` widgets stay under the others when a copy is saved by the editor, and cannot be dragged.
"""
import math

from PIL import Image

from idea_themes import image, base, poly, words, ALL_THEMES as EARLIER
from new_themes import (Art, S, bar, clock, colours, graph, metric, text,
                        BOLD, SEMI, MED, COND, MONO, MONOB)

TEMP = "{value:.0f}{unit}"
PCT = "{value:.0f}%"
GB = "{value:.1f} GB"
RATE = "{value:rate} {value:rate_unit}"
LIGHT = "Barlow-Medium.ttf"
MONOF = "JetBrainsMono-Medium.ttf"


def date(id_, x, y, size, color, align="center", fmt="%A %d %B", font=MED):
    return clock(id_, x, y, size, fmt, color, font, align, tabular=False)


def moods(add, extra, key, x, y, w, h, sensor, draw):
    """Three pictures of one place, shown by the load."""
    for n, need in enumerate((f"{sensor}<35", f"{sensor}>=35,{sensor}<70", f"{sensor}>=70")):
        extra[f"{key}{n}.png"] = draw(n)
        add.append(image(f"{key}{n}", f"{key}{n}.png", x, y, w, h, needs=need))


def sprite(w, h, seed=0):
    """An Art with a transparent ground; finish it with cut()."""
    a = Art(w, h, "#000000", "#000000", seed=seed)
    a.im = Image.new("RGBA", a.im.size)
    return a


def cut(a):
    return a.im.resize((a.w, a.h), Image.LANCZOS)


# --- calm ones --------------------------------------------------------------------

def station(w, h):
    portrait = h > w
    ink, paper = "#16181b", "#eceae4"
    art = Art(w, h, paper, paper, seed=1)
    cx, cy = (160, 164) if portrait else (152, 160)
    art.dot(cx, cy, 136, "#fbfaf7", ink, 6)
    for i in range(60):
        a = math.radians(i * 6)
        inner = 104 if i % 5 == 0 else 118
        art.line([(cx + inner * math.cos(a), cy + inner * math.sin(a)),
                  (cx + 126 * math.cos(a), cy + 126 * math.sin(a))], ink, 8 if i % 5 == 0 else 2)
    left, right, top, step = (24, 296, 330, 46) if portrait else (306, 460, 56, 66)
    for n, label in enumerate(("processor", "graphics", "memory")):
        words(art, left, top + n * step, label, 17, ink, "la", LIGHT)
    add = base(w, h) + [dict(type="analog", id="face", x=cx - 130, y=cy - 130, w=260, h=260, color=ink,
                             color2="#d8261c", face=None, marks=None, seconds=False, locked=True)]
    for n, key in enumerate(("cpu", "gpu", "mem")):
        add += [metric(f"v{n}", right, top - 2 + n * step, f"{key}.load", 20, color=ink, font=SEMI, align="right"),
                bar(f"b{n}", left, top + 26 + n * step, right - left, 4, f"{key}.load", ink, background="#d3d0c7",
                    radius=0)]
    if portrait:
        add.append(date("date", 160, 462, 12, "#6d6a62"))
    else:
        add.append(date("date", 460, 276, 13, "#6d6a62", "right"))
    return art.done(), add, {}


def zen(w, h):
    portrait = h > w
    art = Art(w, h, "#ddd2bb", "#cfc2a7", seed=7)
    stones = ((96, 128, 62), (220, 240, 54), (104, 350, 48)) if portrait else ((92, 112, 62), (246, 200, 54),
                                                                              (386, 104, 48))
    for y in range(14, h, 11):  # raked lines, bending round the stones
        pts = []
        for x in range(0, w + 6, 6):
            dy = 0.0
            for cx, cy, r in stones:
                d = math.hypot(x - cx, (y - cy) * 1.2)
                if d < r + 34:
                    dy += (1 if y >= cy else -1) * (r + 34 - d) * 0.55
            pts.append((x, y + dy))
        art.line(pts, "#b3a483", 1.6)
    for (cx, cy, r), label in zip(stones, ("CPU", "GPU", "RAM")):
        art.dot(cx + 6, cy + 10, r, "#00000033")
        art.dot(cx, cy, r, "#4b4a46")
        art.dot(cx - r * 0.18, cy - r * 0.22, r * 0.68, "#5b5a55")
        words(art, cx, cy + 14, label, 13, "#c9c3b2")
    add = base(w, h)
    for n, ((cx, cy, r), key) in enumerate(zip(stones, ("cpu", "gpu", "mem"))):
        add.append(metric(f"v{n}", cx, cy - 22, f"{key}.load", 30, "{value:.0f}", "#f3efe4", COND, "center"))
    if portrait:
        add += [clock("clock", 296, 404, 40, color="#3b382f", font=COND, align="right"),
                date("date", 296, 452, 13, "#6b6553", "right"),
                metric("cpu-t", 296, 112, "cpu.temp", 17, TEMP, "#3b382f", SEMI, "right"),
                metric("gpu-t", 24, 232, "gpu.temp", 17, TEMP, "#3b382f", SEMI)]
    else:
        add += [clock("clock", 462, 232, 46, color="#3b382f", font=COND, align="right"),
                date("date", 462, 290, 13, "#6b6553", "right"),
                metric("cpu-t", 190, 70, "cpu.temp", 17, TEMP, "#3b382f", SEMI),
                metric("gpu-t", 130, 232, "gpu.temp", 17, TEMP, "#3b382f", SEMI)]
    return art.done(), add, {}


def hairline(w, h):
    portrait = h > w
    art = Art(w, h, "#000000", "#000000", seed=0)
    add = base(w, h) + [clock("clock", 24, 22, 20, color="#ffffff", font=MED),
                        date("date", w - 24, 24, 14, "#777777", "right", "%d %b")]
    for n, (label, sensor, sub, subfmt, color) in enumerate((
            ("CPU", "cpu.load", "cpu.temp", TEMP, "#ffffff"), ("GPU", "gpu.load", "gpu.temp", TEMP, "#c9f24d"),
            ("MEMORY", "mem.load", "mem.used", GB, "#ffffff"))):
        if portrait:
            x, y = 24, 76 + n * 128
            add += [text(f"l{n}", x, y, label, 11, "#777777", font=SEMI, spacing=5),
                    metric(f"v{n}", 20, y + 14, sensor, 80, "{value:.0f}", color, MED),
                    metric(f"s{n}", 296, y + 74, sub, 16, subfmt, "#777777", MED, "right"),
                    bar(f"b{n}", x, y + 112, 272, 2, sensor, color, background="#222222", radius=0)]
        else:
            x = 24 + n * 154
            add += [text(f"l{n}", x, 92, label, 11, "#777777", font=SEMI, spacing=5),
                    metric(f"v{n}", x - 4, 112, sensor, 86, "{value:.0f}", color, MED),
                    metric(f"s{n}", x, 230, sub, 17, subfmt, "#777777", MED),
                    bar(f"b{n}", x, 272, 124, 2, sensor, color, background="#222222", radius=0)]
    return art.done(), add, {}


def bauhaus(w, h):
    portrait = h > w
    red, blue, yellow, ink, paper = "#d93a2b", "#1f4fa3", "#f0b81f", "#151515", "#efe9dc"
    art = Art(w, h, paper, paper, seed=0)
    if portrait:
        cx, cy = 108, 130
        sx, sy = 170, 196
        tri = ((12, 420), (168, 420), (90, 262))
        art.line([(0, 442), (w, 442)], ink, 5)
        art.line([(214, 0), (214, 178)], ink, 5)
        art.dot(262, 130, 22, ink)
    else:
        cx, cy = 104, 130
        sx, sy = 204, 84
        tri = ((344, 222), (470, 222), (407, 40))
        art.line([(0, 244), (w, 244)], ink, 5)
        art.line([(204, 0), (204, 70)], ink, 5)
        art.dot(236, 40, 18, ink)
    art.dot(cx, cy, 92, red)
    art.rect(sx, sy, 138 if portrait else 128, 138, fill=blue)
    poly(art, tri, fill=yellow)
    gx = sx + (69 if portrait else 64)
    tx, base_y = tri[2][0], tri[0][1]
    words(art, cx, cy - 56, "CPU", 20, paper, "ma", "Barlow-Bold.ttf")
    words(art, gx, sy + 18, "GPU", 20, paper, "ma", "Barlow-Bold.ttf")
    words(art, tx, base_y - 90, "RAM", 18, ink, "ma", "Barlow-Bold.ttf")
    add = base(w, h) + [
        metric("cpu", cx, cy - 30, "cpu.load", 54, PCT, paper, BOLD, "center"),
        metric("cpu-t", cx, cy + 36, "cpu.temp", 18, TEMP, paper, SEMI, "center"),
        metric("gpu", gx, sy + 48, "gpu.load", 42, PCT, paper, BOLD, "center"),
        metric("gpu-t", gx, sy + 100, "gpu.temp", 16, TEMP, paper, SEMI, "center"),
        metric("mem", tx, base_y - 52, "mem.load", 32, PCT, ink, BOLD, "center")]
    if portrait:
        add += [clock("h", 302, 14, 44, "%H", ink, BOLD, "right"), clock("m", 302, 62, 44, "%M", red, BOLD, "right"),
                date("date", 14, 452, 15, ink, "left", "%A %d %B", SEMI),
                metric("down", 306, 360, "net.down", 15, "↓ " + RATE, ink, SEMI, "right"),
                metric("up", 306, 388, "net.up", 15, "↑ " + RATE, ink, SEMI, "right")]
    else:
        add += [clock("h", 14, 254, 48, "%H", ink, BOLD), clock("m", 80, 254, 48, "%M", red, BOLD),
                date("date", 160, 272, 17, ink, "left", "%A %d %B", SEMI),
                metric("down", 466, 260, "net.down", 15, "↓ " + RATE, ink, SEMI, "right"),
                metric("up", 466, 288, "net.up", 15, "↑ " + RATE, ink, SEMI, "right")]
    return art.done(), add, {}


def epaper(w, h):
    portrait = h > w
    ink, paper = "#1b1b19", "#dcdad2"
    art = Art(w, h, paper, paper, seed=3)
    for _ in range(1800):
        art.im.putpixel((art.rnd.randrange(w * S), art.rnd.randrange(h * S)), (120, 118, 110, 255))
    if portrait:
        for y in (150, 262, 374):
            for x in range(20, 301, 6):
                art.dot(x, y, 1.2, ink)
        rows = [(20, 164, 300), (20, 276, 300), (20, 388, 300)]
    else:
        for y in range(20, 301, 6):
            art.dot(232, y, 1.2, ink)
        for y in (108, 212):
            for x in range(250, 461, 6):
                art.dot(x, y, 1.2, ink)
        rows = [(250, 20, 462), (250, 124, 462), (250, 228, 462)]
    for (x, y, _), label in zip(rows, ("PROCESSOR", "GRAPHICS", "MEMORY")):
        words(art, x, y, label, 12, ink, "la", MONOF)
    add = base(w, h)
    if portrait:
        add += [clock("clock", 160, 22, 78, color=ink, font=MONOB, align="center"),
                date("date", 160, 116, 14, ink, "center", "%a %d %b %Y", MONO)]
    else:
        add += [clock("clock", 116, 96, 62, color=ink, font=MONOB, align="center"),
                date("date", 116, 186, 15, ink, "center", "%a %d %b %Y", MONO)]
    for (x, y, right), key, sub, fmt in zip(rows, ("cpu", "gpu", "mem"), ("cpu.temp", "gpu.temp", "mem.used"),
                                            (TEMP, TEMP, GB)):
        add += [metric(key, x - 2, y + 20, f"{key}.load", 44, color=ink, font=MONOB),
                metric(f"{key}-s", right, y + 24, sub, 15, fmt, ink, MONO, "right"),
                bar(f"{key}-b", right - 130, y + 54, 130, 12, f"{key}.load", ink, background="#bdbbb2", segments=13,
                    segment_gap=3, radius=0)]
    return art.done(), add, {}


def sky(w, h):
    """Calm technology: the sky is the load. Blue when quiet, orange when busy, red when flat out."""
    portrait = h > w
    tall = 330 if portrait else 226

    def view(n):
        top, bottom, sun, hills = (((22, 52, 110), (132, 190, 232), (255, 255, 255), (28, 58, 92)),
                                   ((70, 50, 116), (255, 170, 110), (255, 226, 160), (66, 40, 82)),
                                   ((60, 8, 20), (240, 80, 50), (255, 190, 90), (40, 8, 16)))[n]
        a = Art(w, tall, "#%02x%02x%02x" % top, "#%02x%02x%02x" % bottom, seed=5)
        spot = ((258, 172), (160, 192), (160, 232)) if portrait else ((404, 70), (404, 116), (404, 152))
        a.dot(*spot[n], (30, 38, 44)[n], sun + (255,))
        for ground, shade in ((tall - 68, 1.35), (tall - 34, 1.0)):
            pts = [(0, tall)] + [(x, ground + 24 * math.sin(x / 47 + ground) + 10 * math.sin(x / 19))
                                 for x in range(0, w + 8, 8)] + [(w, tall)]
            poly(a, pts, fill=tuple(min(255, int(c * shade)) for c in hills) + (255,))
        return a.done()
    art = Art(w, h, "#0d1117", "#0d1117", seed=0)
    add, extra = base(w, h), {}
    moods(add, extra, "sky", 0, 0, w, tall, "cpu.load", view)
    add += [clock("clock", w // 2, 18 if portrait else 12, 62, color="#ffffff", font=MED, align="center"),
            date("date", w // 2, 94 if portrait else 88, 14, "#ffffff")]
    cols = (54, 160, 266) if portrait else (80, 240, 400)
    top = 356 if portrait else 232
    for x, label in zip(cols, ("cpu", "gpu", "memory")):
        words(art, x, top, label, 15, "#8b95a5", "ma", LIGHT)
    for x, key, sub, fmt in zip(cols, ("cpu", "gpu", "mem"), ("cpu.temp", "gpu.temp", "mem.used"), (TEMP, TEMP, GB)):
        add += [metric(key, x, top + (24 if portrait else 18), f"{key}.load", 34 if portrait else 30,
                       color="#ffffff", font=MED, align="center"),
                metric(f"{key}-s", x, top + (72 if portrait else 62), sub, 14, fmt, "#8b95a5", MED, "center")]
    return art.done(), add, extra


def waffle(w, h):
    portrait = h > w
    art = Art(w, h, "#0f1013", "#0f1013", seed=0)
    add = base(w, h) + [clock("clock", 20, 14, 28, color="#ffffff"),
                        date("date", w - 20, 22, 13, "#767b86", "right", "%a %d %b")]
    for n, (label, key, color, sub, fmt) in enumerate((("CPU", "cpu", "#ff6b4a", "cpu.temp", TEMP),
                                                        ("GPU", "gpu", "#4ad3ff", "gpu.temp", TEMP),
                                                        ("RAM", "mem", "#c9f24d", "mem.used", GB))):
        x, y = (20, 66 + n * 136) if portrait else (21 + n * 160, 62)
        for row in range(10):  # ten rows of ten dots: one dot is one percent, filled from the bottom
            add.append(bar(f"{key}{row}", x, y + (9 - row) * 12, 118, 10, f"{key}.load", color, segments=10,
                           segment_gap=2, radius=5, min=row * 10, max=(row + 1) * 10, background="#262931",
                           smooth=False, locked=True))
        if portrait:
            add += [text(f"{key}-l", 160, y + 2, label, 13, color, font=BOLD, spacing=4),
                    metric(f"{key}-v", 158, y + 22, f"{key}.load", 56, color="#ffffff", font=COND),
                    metric(f"{key}-s", 160, y + 92, sub, 17, fmt, "#767b86", SEMI)]
        else:
            add += [text(f"{key}-l", x, 194, label, 13, color, font=BOLD, spacing=4),
                    metric(f"{key}-v", x - 2, 214, f"{key}.load", 52, color="#ffffff", font=COND),
                    metric(f"{key}-s", x, 280, sub, 16, fmt, "#767b86", SEMI)]
    return art.done(), add, {}


# --- creative ones ------------------------------------------------------------------

def metro(w, h):
    portrait = h > w
    ink = "#1d2430"
    art = Art(w, h, "#f6f4ee", "#f6f4ee", seed=2)
    if portrait:
        art.line([(-10, 420), (90, 420), (150, 470), (330, 470)], "#a8d4ee", 16)  # the river
        ys, end, netrow = (92, 206, 320), 306, 388
    else:
        art.line([(-10, 298), (170, 298), (220, 316), (490, 316)], "#a8d4ee", 12)
        ys, end, netrow = (88, 160, 232), 462, 268
    art.rect(0, 0, w, 46, fill=ink)
    words(art, 14, 10, "SILICON METRO", 24, "#ffffff", "la")
    pitch = (end - 56) / 5
    add = base(w, h) + [clock("clock", w - 14, 10, 24, color="#ffffff", font=MONOB, align="right")]
    for (letter, label, key, color), y in zip((("A", "CPU", "cpu", "#e2352f"), ("B", "GPU", "gpu", "#1668c9"),
                                               ("C", "RAM", "mem", "#12985a")), ys):
        art.dot(30, y, 17, color)
        words(art, 30, y - 13, letter, 22, "#ffffff", "ma", "Barlow-Bold.ttf")
        words(art, 58, y - 34, label + " LINE", 15, ink, "la")
        for i in range(6):
            x = 56 + i * pitch
            art.dot(x, y, 7, "#f6f4ee", ink, 2)
            words(art, x, y + 12, str(i * 20), 11, "#7b7f88")
        for i in range(5):  # the track between two stations fills for its fifth of the load
            add.append(bar(f"{key}-line{i}", round(56 + i * pitch) + 8, y - 5, round(pitch) - 16, 10,
                           f"{key}.load", color, min=i * 20, max=(i + 1) * 20, background="#d9d5ca", radius=3))
        add.append(metric(f"{key}-v", end, y - 40, f"{key}.load", 24, color=color, font=BOLD, align="right"))
    # what each line says under it
    below, left = (24, 58) if portrait else (-33, 150)  # landscape has no room under a line: beside its name
    for (label, sensor, fmt, id_), y in zip((("next stop:", "cpu.temp", TEMP, "cpu-t"),
                                             ("next stop:", "gpu.temp", TEMP, "gpu-t"),
                                             ("passengers:", "mem.used", GB, "mem-u")), ys):
        words(art, left, y + below, label, 14, ink, "la", LIGHT)
        add.append(metric(id_, left + (76 if label == "passengers:" else 64), y + below, sensor, 14, fmt, ink, BOLD))
    add += [metric("down", 14, netrow, "net.down", 15, "inbound " + RATE, ink, SEMI),
            metric("up", w - 14, netrow, "net.up", 15, "outbound " + RATE, ink, SEMI, "right")]
    return art.done(), add, {}


def liftoff(w, h):
    portrait = h > w
    art = Art(w, h, "#050a1f", "#2a2358", seed=11)
    for _ in range(140):
        art.dot(art.rnd.uniform(0, w), art.rnd.uniform(0, h - 60), art.rnd.uniform(0.3, 1.2), "#ffffffbb")
    planet = (276, 60) if portrait else (196, 54)
    art.dot(*planet, 30, "#e9a15a")
    art.line([(planet[0] - 44, planet[1] + 14), (planet[0] + 44, planet[1] - 16)], "#f6d3a0", 3)
    art.rect(0, h - (44 if portrait else 22), w, 44, fill="#3b2f4a")
    zero, pitch = (420, 36) if portrait else (286, 26.5)
    for i in range(11):
        y = zero - i * pitch
        art.line([(16, y), (28 if i % 5 else 36, y)], "#8f9ad0", 1.5)
        if i % 2 == 0:
            words(art, 40, y - 9, str(i * 10), 13, "#8f9ad0", "la")

    def rocket(flame):
        a = sprite(70, 120)
        poly(a, [(35, 4), (52, 34), (52, 78), (18, 78), (18, 34)], fill="#f2f4f8")
        poly(a, [(35, 4), (52, 34), (18, 34)], fill="#e4483c")
        poly(a, [(18, 58), (4, 88), (18, 80)], fill="#e4483c")
        poly(a, [(52, 58), (66, 88), (52, 80)], fill="#e4483c")
        a.dot(35, 48, 9, "#58c8ff", "#33415c", 2)
        poly(a, [(23, 79), (47, 79), (35, 84 + flame)], fill="#ff9d2e")
        poly(a, [(29, 79), (41, 79), (35, 82 + flame * 0.55)], fill="#fff2a8")
        return cut(a)
    add, extra = base(w, h), {}
    spots = (318, 246, 174, 102, 30) if portrait else (186, 144, 102, 60, 12)
    for n, ((low, high), y) in enumerate(zip(((0, 20), (20, 40), (40, 60), (60, 80), (80, 101)), spots)):
        extra[f"rocket{n}.png"] = rocket(8 + n * 8)
        add.append(image(f"rocket{n}", f"rocket{n}.png", 74 if portrait else 88, y, 70, 120,
                         needs=f"cpu.load>={low},cpu.load<{high}"))
    labels = ("ALTITUDE  CPU", "BOOSTER  GPU", "PAYLOAD  RAM", "HULL HEAT")
    stats = (("cpu", "cpu.load", PCT, "#ffffff"), ("gpu", "gpu.load", PCT, "#ffffff"),
             ("mem", "mem.load", PCT, "#ffffff"), ("temp", "cpu.temp", TEMP, "#ffb36b"))
    spots = [(306, 130 + n * 70) for n in range(4)] if portrait else [(348, 74), (466, 74), (348, 164), (466, 164)]
    for (x, y), label, (id_, sensor, fmt, color) in zip(spots, labels, stats):
        words(art, x, y, label, 13, "#8f9ad0", "ra")
        add.append(metric(id_, x, y + 16, sensor, 40, fmt, color, COND, "right"))
    if portrait:
        add.append(clock("clock", 160, 442, 28, color="#ffffff", font=MONOB, align="center"))
    else:
        add.append(clock("clock", 466, 14, 28, color="#ffffff", font=MONOB, align="right"))
    return art.done(), add, extra


def receipt(w, h):
    portrait = h > w
    ink = "#262626"
    art = Art(w, h, "#3a3d44", "#26282e", seed=8)
    px, pw = (26, 268) if portrait else (14, 452)
    art.rect(px, 12, pw, h - 24, fill="#fbfaf5")
    for x in range(px, px + pw - 4, 12):
        wide = min(12, px + pw - x)
        poly(art, [(x, 12), (x + wide / 2, 19), (x + wide, 12)], fill="#3a3d44")
        poly(art, [(x, h - 12), (x + wide / 2, h - 19), (x + wide, h - 12)], fill="#26282e")
    items = (("CPU LOAD", "cpu.load", PCT), ("CPU TEMP", "cpu.temp", TEMP), ("GPU LOAD", "gpu.load", PCT),
             ("GPU TEMP", "gpu.temp", TEMP), ("MEMORY", "mem.used", GB), ("VIDEO MEM", "gpu.vram_used", GB),
             ("DOWNLOAD", "net.down", RATE))
    head = 160 if portrait else 138
    words(art, head, 28, "SILICON MARKET", 19, ink, "ma", "JetBrainsMono-Bold.ttf")
    words(art, head, 54, "- thank you for computing -", 11, ink, "ma", MONOF)
    add = base(w, h)
    if portrait:
        for y in (104, 296, 362):
            words(art, 160, y, "- " * 17, 12, ink, "ma", MONOF)
        left, right, top = 42, 278, 126
        add += [date("date", 42, 82, 12, ink, "left", "%d/%m/%Y", MONO),
                clock("clock", 278, 82, 12, "%H:%M", ink, MONO, "right")]
        words(art, 42, 322, "TOTAL RAM", 20, ink, "la", "JetBrainsMono-Bold.ttf")
        add.append(metric("total", 278, 320, "mem.load", 24, PCT, ink, MONOB, "right"))
        bars, code = (52, 268, 390), (160, 442)
    else:
        words(art, 138, 78, "- " * 17, 12, ink, "ma", MONOF)
        for y in range(30, 290, 10):
            art.line([(262, y), (262, y + 5)], ink, 1.5)
        left, right, top = 28, 248, 104
        add += [date("date", 284, 36, 14, ink, "left", "%d/%m/%Y", MONO),
                clock("clock", 448, 36, 14, "%H:%M", ink, MONO, "right")]
        words(art, 366, 88, "TOTAL RAM", 20, ink, "ma", "JetBrainsMono-Bold.ttf")
        add.append(metric("total", 366, 122, "mem.load", 48, PCT, ink, MONOB, "center"))
        bars, code = (294, 440, 204), (366, 262)
    for n, (label, sensor, fmt) in enumerate(items):
        y = top + n * 24 if portrait else top + n * 27
        words(art, left, y, label, 13, ink, "la", MONOF)
        add.append(metric(f"i{n}", right, y - 1, sensor, 13, fmt, ink, MONOB, "right"))
    x = bars[0]
    while x < bars[1]:  # bar code
        wd = art.rnd.choice((1, 1.5, 3, 4))
        art.rect(x, bars[2], wd, 48, fill=ink)
        x += wd + art.rnd.choice((2, 3))
    words(art, *code, "0 424242 133700", 11, ink, "ma", MONOF)
    return art.done(), add, {}


def cassette(w, h):
    portrait = h > w
    art = Art(w, h, "#e8dcc4", "#d7c7a6", seed=13)
    for n, c in enumerate(("#e4572e", "#f3a712", "#3f88c5")):
        art.rect(0, 14 + n * 10, w, 8, fill=c)
    dy = 0 if portrait else -6  # the cassette
    art.rect(14, 62 + dy, 292, 190, fill="#24232a", radius=14)
    art.rect(30, 76 + dy, 260, 130, fill="#f4efe2", radius=8)
    for n, c in enumerate(("#e4572e", "#f3a712", "#3f88c5")):
        art.rect(30, 168 + dy + n * 10, 260, 8, fill=c)
    words(art, 160, 80 + dy, "MIXTAPE  —  YOUR PC", 18, "#24232a")
    art.rect(74, 108 + dy, 172, 56, fill="#24232a", radius=28)
    for cx in (104, 216):
        art.dot(cx, 136 + dy, 22, "#f4efe2")
        for i in range(6):
            a = math.radians(i * 60 + 10)
            art.line([(cx + 8 * math.cos(a), 136 + dy + 8 * math.sin(a)),
                      (cx + 20 * math.cos(a), 136 + dy + 20 * math.sin(a))], "#24232a", 5)
        art.dot(cx, 136 + dy, 8, "#24232a")
    poly(art, [(70, 252 + dy), (86, 218 + dy), (234, 218 + dy), (250, 252 + dy)], fill="#17161c")
    for x in (108, 160, 212):
        art.dot(x, 236 + dy, 6, "#e8dcc4")
    if portrait:
        left, wide, top = 20, 280, 270
        foot = (14, 428, 292)
    else:
        left, wide, top = 320, 146, 66
        foot = (14, 262, 292)
    for n, label in enumerate(("L  CPU", "R  GPU", "TAPE  RAM")):
        words(art, left, top + n * (52 if portrait else 66), label, 15, "#24232a", "la")
    add = base(w, h) + [clock("clock", 160, 126 + dy, 21, color="#f4efe2", font=MONOB, align="center")]
    for n, (key, color) in enumerate((("cpu", "#e4572e"), ("gpu", "#3f88c5"), ("mem", "#f3a712"))):
        y = top + n * (52 if portrait else 66)
        add += [bar(f"{key}-vu", left, y + 22, wide, 18, f"{key}.load", color, segments=28 if portrait else 15,
                    segment_gap=3, radius=0, background="#c4b390"),
                metric(f"{key}-v", left + wide, y, f"{key}.load", 16, color="#24232a", font=BOLD, align="right")]
    x, y, bw = foot
    art.rect(x, y, bw, 40, fill="#24232a", radius=8)
    words(art, x + 14, y + 10, "SIDE A", 17, "#f4efe2", "la")
    words(art, x + 186, y + 10, "SIDE B", 17, "#f4efe2", "la")
    add += [metric("cpu-t", x + 64, y + 9, "cpu.temp", 17, TEMP, "#f4efe2", SEMI),
            metric("gpu-t", x + bw - 14, y + 9, "gpu.temp", 17, TEMP, "#f4efe2", SEMI, "right")]
    return art.done(), add, {}


def fishtank(w, h):
    portrait = h > w
    art = Art(w, h, "#0c1626", "#070d18", seed=15)
    tank = (14, 54, 292, 300) if portrait else (14, 46, 306, 262)
    x0, y0, tw, th = tank
    art.rect(*tank, fill="#10233c", outline="#9fd4ee", radius=10, width=3)

    def fish(a, x, y, s, color, face):
        poly(a, [(x - face * 14 * s, y), (x - face * 28 * s, y - 11 * s), (x - face * 28 * s, y + 11 * s)],
             fill=color)
        im, d = a.layer()
        d.ellipse([(x - 18 * s) * S, (y - 11 * s) * S, (x + 18 * s) * S, (y + 11 * s) * S], fill=color)
        a.put(im)
        a.dot(x + face * 9 * s, y - 3 * s, 3 * s, "#ffffff")
        a.dot(x + face * 10 * s, y - 3 * s, 1.5 * s, "#10141c")

    def school(n):
        a = sprite(280, 100 if not portrait else 112, seed=n)
        spots = (((70, 36), (190, 76)), ((50, 26), (150, 62), (222, 30), (96, 86)),
                 ((34, 18), (92, 48), (150, 16), (206, 62), (60, 84), (160, 86), (240, 24)))[n]
        for i, (x, y) in enumerate(spots):
            fish(a, x, y, 1.1 if n == 0 else 1.0, ("#ff8a3d", "#ffd23d", "#ff5d73")[i % 3], 1 if i % 2 else -1)
        return cut(a)
    for x in (40, 66, tw - 30, tw - 8):  # weeds
        foot = y0 + th - 4
        art.line([(x, foot), (x - 6, foot - 34), (x + 5, foot - 58), (x - 3, foot - 82)], "#2fa36b", 4)
    art.rect(x0 + 3, y0 + th - 18, tw - 6, 15, fill="#c9a96a", radius=4)
    words(art, 14, 14 if portrait else 10, "FISH TANK", 24, "#9fd4ee", "la")
    boxes = [(14, 368, 96, 70), (112, 368, 96, 70), (210, 368, 96, 70)] if portrait else [
        (332, 46, 134, 70), (332, 124, 134, 70), (332, 202, 134, 70)]
    for (x, y, bw, bh), label in zip(boxes, ("CPU", "GPU", "RAM")):
        art.rect(x, y, bw, bh, fill="#10233c", radius=10)
        words(art, x + bw // 2, y + 6, label, 14, "#9fd4ee")
    add = base(w, h) + [
        clock("clock", w - 14, 12 if portrait else 8, 26, color="#ffffff", font=MONOB, align="right"),
        bar("water", x0 + 6, y0 + 6, tw - 12, th - 24, "mem.load", "#1565a8", color2="#2a9bd6", direction="up",
            radius=4, background="#00000000", min=-80, locked=True)]  # never empty: the fish stay in the water
    extra = {}
    if portrait:
        moods(add, extra, "fish", 20, 220, 280, 112, "cpu.load", school)
    else:
        moods(add, extra, "fish", 27, 182, 280, 100, "cpu.load", school)
    for (x, y, bw, bh), key, sub, fmt in zip(boxes, ("cpu", "gpu", "mem"), ("cpu.temp", "gpu.temp", "mem.used"),
                                             (TEMP, TEMP, GB)):
        add += [metric(key, x + bw // 2, y + 22, f"{key}.load", 24, color="#ffffff", font=BOLD, align="center"),
                metric(f"{key}-s", x + bw // 2, y + 50, sub, 13, fmt, "#9fd4ee", SEMI, "center")]
    if portrait:
        add.append(date("date", 160, 450, 13, "#6f86a8"))
    else:
        add.append(date("date", 399, 286, 13, "#6f86a8"))
    return art.done(), add, extra


def elements(w, h):
    portrait = h > w
    art = Art(w, h, "#11141a", "#0a0c10", seed=0)
    words(art, 12, 10, "TABLE OF ELEMENTS", 21, "#ffffff", "la")
    tiles = (("1", "Cp", "processor", "cpu.load", PCT, "#e8704a"), ("2", "Gp", "graphics", "gpu.load", PCT, "#4aa8e8"),
             ("3", "Rm", "memory", "mem.load", PCT, "#8ac74a"),
             ("4", "Vr", "video mem", "gpu.vram_used", GB, "#4aa8e8"),
             ("5", "Th", "cpu heat", "cpu.temp", TEMP, "#e8b84a"), ("6", "Tg", "gpu heat", "gpu.temp", TEMP, "#e8b84a"),
             ("7", "Dn", "download", "net.down", RATE, "#b07ae8"), ("8", "Up", "upload", "net.up", RATE, "#b07ae8"))
    add = base(w, h) + [clock("clock", w - 12, 8, 24, color="#ffffff", font=MONOB, align="right")]
    for n, (number, symbol, name, sensor, fmt, color) in enumerate(tiles):
        if portrait:
            x, y, tw, th = 12 + (n % 2) * 152, 50 + (n // 2) * 106, 144, 98
        else:
            x, y, tw, th = 9 + (n % 4) * 117, 46 + (n // 4) * 134, 111, 126
        art.rect(x, y, tw, th, fill=color)
        words(art, x + 8, y + 4, number, 13, "#11141a", "la")
        words(art, x + 10, y + (14 if portrait else 34), symbol, 40, "#11141a", "la", "Barlow-Bold.ttf")
        words(art, x + tw - 8, y + 5, name, 13, "#11141a", "ra")
        add.append(metric(f"e{n}", x + tw - 8, y + th - 32, sensor, 17 if "rate" in fmt else 22, fmt, "#11141a", BOLD,
                          "right"))
    return art.done(), add, {}


def chalkboard(w, h):
    portrait = h > w
    art = Art(w, h, "#27463a", "#1f3a30", seed=19)
    for _ in range(2600):
        art.dot(art.rnd.uniform(0, w), art.rnd.uniform(0, h), art.rnd.uniform(0.3, 1.0), "#ffffff1c")
    chalk = "#eef2e8"

    def sketch(pts, color=chalk, width=2):
        for _ in range(2):
            art.line([(x + art.rnd.uniform(-1.4, 1.4), y + art.rnd.uniform(-1.4, 1.4)) for x, y in pts], color,
                     width * 0.7)

    def circle(cx, cy, r, color):
        sketch([(cx + r * math.cos(a / 20 * 6.4), cy + r * math.sin(a / 20 * 6.4)) for a in range(22)], color)
    words(art, w // 2, 12, "today's lesson: your PC", 24, chalk)
    sketch([(w // 2 - 120, 46), (w // 2 + 120, 46)])
    for cx, cy, label, color in ((86, 128, "CPU", "#ffd86b"), (234, 128, "GPU", "#8fd8ff")):
        circle(cx, cy, 62, color)
        words(art, cx, cy + 66, label, 20, color)
    words(art, 20, 224, "memory =", 18, chalk, "la")
    sketch([(20, 252), (300, 252), (300, 282), (20, 282), (20, 252)])
    if portrait:
        gx, gy = 20, 304  # the graph's axes
        words(art, 20, 392, "E = mc²", 17, "#ffffff88", "la")
        words(art, 300, 392, "grade:  A+", 17, "#ffffff88", "ra")
    else:
        gx, gy = 318, 66
        words(art, 318, 160, "E = mc²", 17, "#ffffff88", "la")
        words(art, 460, 160, "grade:  A+", 17, "#ffffff88", "ra")
    wide = 280 if portrait else 146
    sketch([(gx, gy + 74), (gx, gy)])
    sketch([(gx, gy + 74), (gx + wide, gy + 74)])
    words(art, gx + 8, gy - 4, "cpu over time", 14, chalk, "la")
    add = base(w, h) + [
        metric("cpu", 86, 104, "cpu.load", 38, color=chalk, font=COND, align="center"),
        metric("gpu", 234, 104, "gpu.load", 38, color=chalk, font=COND, align="center"),
        metric("cpu-t", 86, 148, "cpu.temp", 15, TEMP, "#ffd86b", SEMI, "center"),
        metric("gpu-t", 234, 148, "gpu.temp", 15, TEMP, "#8fd8ff", SEMI, "center"),
        metric("mem-u", 300, 222, "mem.used", 18, GB, chalk, SEMI, "right"),
        bar("mem", 24, 256, 272, 22, "mem.load", "#eef2e8aa", background="#00000000", radius=0, segments=34,
            segment_gap=4),
        graph("cpu-graph", gx + 4, gy + 14, wide - 8, 58, "cpu.load", "#ffd86b")]
    if portrait:
        add.append(clock("clock", 160, 424, 38, color=chalk, font=COND, align="center"))
    else:
        add.append(clock("clock", 392, 224, 52, color=chalk, font=COND, align="center"))
    return art.done(), add, {}


def _theme(slug, name, desc, layout):
    return slug, name, desc, colours(), layout


CALM_THEMES = [
    _theme("quiet-station", "Quiet Station", "A station clock with three thin lines for CPU, GPU and memory.", station),
    _theme("zen-garden", "Zen Garden", "Raked sand and three stones: CPU, GPU and memory.", zen),
    _theme("hairline", "Hairline", "Black, three large thin numbers and hairline bars.", hairline),
    _theme("bauhaus", "Bauhaus", "A circle, a square and a triangle in primary colours.", bauhaus),
    _theme("e-paper", "E-Paper", "An e-reader page: black ink, a big clock and simple rows.", epaper),
    _theme("quiet-sky", "Quiet Sky", "A landscape whose sky turns from blue to red with the CPU load.", sky),
    _theme("dot-grid", "Dot Grid", "Three grids of a hundred dots: one dot is one percent.", waffle),
    _theme("silicon-metro", "Silicon Metro", "A metro map: the CPU, GPU and memory lines fill station by station.",
           metro),
    _theme("liftoff", "Liftoff", "A rocket that climbs with the CPU load.", liftoff),
    _theme("receipt", "Receipt", "A shop receipt that lists your PC's readings.", receipt),
    _theme("mixtape", "Mixtape", "A cassette tape with level meters for CPU, GPU and memory.", cassette),
    _theme("fish-tank", "Fish Tank", "The water is the memory in use; more fish swim when the CPU works.", fishtank),
    _theme("elements", "Elements", "A periodic table where each element is a reading.", elements),
    _theme("chalkboard", "Chalkboard", "A chalk drawing of your PC on a green board.", chalkboard),
]

ALL_THEMES = EARLIER + CALM_THEMES  # every picture theme
