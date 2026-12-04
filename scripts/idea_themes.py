"""The v0.3.9.10 themes: thirteen ideas, each with its own picture (portrait mockups in design/v0.3.9.10/).

Every layout(w, h) returns (picture, widgets, extra pictures), portrait 320x480 or landscape 480x320.
generate_themes.py writes them through new_themes.write_all().
"""
import math

from PIL import Image, ImageDraw, ImageFont

from new_themes import (Art, S, bar, clock, colours, graph, metric, ring, text,  # noqa: F401
                        BOLD, SEMI, MED, COND, MONO, MONOB, NEW_THEMES)

TEMP = "{value:.0f}{unit}"
RATE = "{value:rate} {value:rate_unit}"


def image(id_, src, x, y, w, h, **kw):
    """A fixed picture; locked, so the editor leaves it where it is."""
    return dict(type="image", id=id_, x=x, y=y, w=w, h=h, src=src, locked=True, **kw)


def base(w, h):
    return [image("bg", "bg.png", 0, 0, w, h)]


def poly(art, pts, fill=None, outline=None, width=1, blur=0):
    im, d = art.layer()
    d.polygon([(x * S, y * S) for x, y in pts], fill=fill, outline=outline, width=max(1, round(width * S)))
    art.put(im, blur)


def words(art, x, y, value, size, color, anchor="ma", face="BarlowCondensed-SemiBold.ttf"):
    art.label(x, y, value, size, color, anchor, face)


def pixels(art, x, y, value, scale, color, center=False):
    """Blocky lettering: Pillow's bitmap font, enlarged without smoothing."""
    font = ImageFont.load_default_imagefont()
    box = font.getbbox(value)
    small = Image.new("L", (box[2], box[3]))
    ImageDraw.Draw(small).text((0, 0), value, font=font, fill=255)
    big = small.resize((box[2] * scale * S, box[3] * scale * S), Image.NEAREST)
    layer, _ = art.layer()
    layer.paste(Image.new("RGBA", big.size, color), (round((x - (box[2] * scale / 2 if center else 0)) * S), y * S),
                big)
    art.put(layer)


# 1. A creature that lives in the PC: its face follows the CPU -------------------

def creature(mood):
    """24x20 pixel blob: sleeping, happy or overheating."""
    body = {"sleep": (120, 150, 255, 255), "happy": (92, 220, 130, 255), "hot": (255, 96, 70, 255)}[mood]
    dark = tuple(v // 2 for v in body[:3]) + (255,)
    im = Image.new("RGBA", (24, 20))
    d = ImageDraw.Draw(im)
    d.ellipse([3, 3, 20, 21], fill=body, outline=dark)
    d.rectangle([4, 17, 19, 18], fill=body)
    for x in (6, 15):
        d.rectangle([x, 19, x + 2, 19], fill=dark)
    ink, white = (15, 18, 30, 255), (255, 255, 255, 255)
    if mood == "sleep":
        d.line([7, 11, 10, 11], fill=ink)
        d.line([13, 11, 16, 11], fill=ink)
        d.line([11, 15, 12, 15], fill=ink)
        for x, y, n in ((18, 4, 3), (21, 0, 2)):
            d.line([x, y, x + n - 1, y], fill=white)
            d.line([x + n - 1, y, x, y + n - 1], fill=white)
            d.line([x, y + n - 1, x + n - 1, y + n - 1], fill=white)
    elif mood == "happy":
        for x in (7, 14):
            d.rectangle([x, 9, x + 2, 12], fill=ink)
            d.point((x, 9), fill=white)
        d.line([9, 15, 10, 16], fill=ink)
        d.line([11, 16, 12, 16], fill=ink)
        d.line([13, 16, 14, 15], fill=ink)
    else:
        for x, dx in ((7, 1), (14, -1)):
            d.line([x, 8 if dx > 0 else 10, x + 2, 10 if dx > 0 else 8], fill=ink)
            d.rectangle([x, 11, x + 2, 12], fill=ink)
        d.rectangle([9, 14, 14, 17], fill=ink)
        d.rectangle([10, 16, 13, 17], fill=(255, 190, 90, 255))
        for x, y in ((2, 8), (21, 6), (22, 12)):
            d.rectangle([x, y, x, y + 1], fill=(120, 210, 255, 255))
        for x in (7, 11, 15):  # flames on the head
            d.polygon([(x, 4), (x + 1, 0), (x + 3, 4)], fill=(255, 200, 40, 255))
    return im.resize((240, 200), Image.NEAREST)


def pet(w, h):
    portrait = h > w
    floor = 258 if portrait else 244
    stage = w if portrait else 268  # the creature's side of the screen
    cx, cy = (40, 58) if portrait else (14, 44)
    art = Art(w, h, "#1b1b3a", "#0d0d1f", seed=4)
    for _ in range(60):
        x, y = art.rnd.randrange(0, stage, 4), art.rnd.randrange(40, floor - 28, 4)
        art.rect(x, y, 2, 2, fill="#ffffff55")
    for x in range(0, stage, 16):  # the floor, in blocks
        wide = min(16, stage - x)
        art.rect(x, floor, wide, 8, fill="#4a3b2a" if (x // 16) % 2 else "#5a4833")
        art.rect(x, floor, wide, 3, fill="#6fbf4a")
    pixels(art, 12, 8, "PIXEL PET", 2, "#ffd84a")
    add = base(w, h) + [clock("clock", w - 12, 6, 24, font=MONOB, align="right")]
    extra = {f"{m}.png": creature(m) for m in ("sleep", "happy", "hot")}
    for mood, line, color in (("sleep", "zzz... all calm", "#8aa8ff"), ("happy", "working happily", "#5cdc82"),
                              ("hot", "TOO HOT! HELP!", "#ff6046")):
        say = Art(stage, 30, "#000000", "#000000", seed=0)
        pixels(say, stage // 2, 4, line, 2, color, center=True)
        cut = say.done().convert("RGBA")
        cut.putalpha(cut.convert("L").point(lambda v: 255 if v > 20 else 0))
        extra[f"say-{mood}.png"] = cut
    for mood, need in (("sleep", "cpu.load<20"), ("happy", "cpu.load>=20,cpu.load<75"), ("hot", "cpu.load>=75")):
        add.append(image(mood, f"{mood}.png", cx, cy, 240, 200, needs=need))
        add.append(image(f"say-{mood}", f"say-{mood}.png", 0, floor + (12 if portrait else 22), stage, 30,
                         needs=need))
    stats = (("HEAT", "cpu.temp", "#ff7a45", TEMP), ("POWER", "gpu.load", "#8a6bff", "{value:.0f}%"),
             ("BAG", "mem.load", "#34d3e0", "{value:.0f}%"))
    if portrait:
        art.rect(8, 300, 304, 172, fill="#0b0b16", outline="#e8e8f0", width=3)
        for n, (label, sensor, color, fmt) in enumerate(stats):
            pixels(art, 22, 316 + n * 38, label, 2, "#e8e8f0")
            add += [bar(f"b{n}", 96, 316 + n * 38, 152, 20, sensor, color, segments=10, segment_gap=3, radius=0),
                    metric(f"v{n}", 302, 316 + n * 38, sensor, 15, fmt, font=MONOB, align="right")]
        pixels(art, 22, 436, "CPU", 2, "#8b90b0")
        pixels(art, 176, 436, "GPU", 2, "#8b90b0")
        add += [metric("cpu", 70, 430, "cpu.load", 22, font=MONOB),
                metric("gpu", 224, 430, "gpu.temp", 22, TEMP, font=MONOB)]
    else:
        art.rect(276, 44, 196, 268, fill="#0b0b16", outline="#e8e8f0", width=3)
        for n, (label, sensor, color, fmt) in enumerate(stats):
            y = 58 + n * 58
            pixels(art, 290, y, label, 2, "#e8e8f0")
            add += [bar(f"b{n}", 290, y + 24, 168, 18, sensor, color, segments=10, segment_gap=3, radius=0),
                    metric(f"v{n}", 458, y - 1, sensor, 15, fmt, font=MONOB, align="right")]
        pixels(art, 290, 240, "CPU", 2, "#8b90b0")
        pixels(art, 290, 278, "GPU", 2, "#8b90b0")
        add += [metric("cpu", 458, 233, "cpu.load", 22, font=MONOB, align="right"),
                metric("gpu", 458, 271, "gpu.temp", 22, TEMP, font=MONOB, align="right")]
    return art.done(), add, extra


# 2. A newspaper whose headline changes with the load ----------------------------

def gazette(w, h):
    portrait = h > w
    ink = "#1d1a15"
    art = Art(w, h, "#efe8d8", "#e6ddc8", seed=12)
    for _ in range(2500):
        art.im.putpixel((art.rnd.randrange(w * S), art.rnd.randrange(h * S)), (150, 135, 110, 255))
    words(art, w // 2, 6, "THE DAILY SILICON", 38, ink)
    for y, wd in ((52, 3), (58, 1), (78, 1)):
        art.line([(10, y), (w - 10, y)], ink, wd)
    words(art, 12, 62, "CITY EDITION", 12, ink, "la")
    hw = 320 if portrait else 300  # the headline's width
    if portrait:
        top, rule, market = 190, 338, (12, 346, 306)
        cols, row = (12, 170), 376
    else:
        top, rule, market = 186, 186, (320, 86, 468)
        cols, row = (12, 160), 118
    art.line([(10, top), (hw - 10 if not portrait else 310, top)], ink, 1)
    for x, label in zip(cols, ("PROCESSOR", "GRAPHICS")):
        words(art, x, top + 6, label, 16, ink, "la")
    split = 160 if portrait else 150
    art.line([(split, top + 6), (split, top + (140 if portrait else 126))], ink, 1)
    for x in cols:  # grey "newsprint" lines
        for n in range(5 if portrait else 3):
            art.rect(x, top + (86 if portrait else 82) + n * 11, 128 if n < 4 else 80, 4, fill="#00000026")
    mx, my, right = market
    if portrait:
        art.line([(10, rule), (310, rule)], ink, 3)
    else:
        art.line([(308, 82), (308, 310)], ink, 2)
    words(art, mx, my, "MARKETS", 18, ink, "la")
    step = 24 if portrait else 36
    for n, name in enumerate(("MEMORY", "VIDEO MEM.", "DOWNLOAD", "UPLOAD")):
        words(art, mx + 2, row + n * step, name, 15, ink, "la")
        art.line([(mx + 2, row + 21 + n * step), (right, row + 21 + n * step)], "#00000040", 0.7)
    extra = {}
    for key, first, second, color in (("calm", "ALL QUIET ON", "THE CPU FRONT", ink),
                                      ("busy", "A BUSY DAY", "IN SILICON", ink),
                                      ("hot", "HEATWAVE!", "CPU AT FULL BLAST", "#a3160f")):
        a = Art(hw, 104, "#ebe3d0", "#ebe3d0", seed=0)
        words(a, hw // 2, 2, first, 46, color)
        words(a, hw // 2, 52, second, 40 if len(second) < 15 else 34, color)
        extra[f"{key}.png"] = a.done()
    add = base(w, h) + [clock("date", w - 12, 60, 13, "%A %d %B %Y", ink, SEMI, "right", tabular=False)]
    for key, need in (("calm", "cpu.load<35"), ("busy", "cpu.load>=35,cpu.load<75"), ("hot", "cpu.load>=75")):
        add.append(image(key, f"{key}.png", 0, 82, hw, 104, needs=need))
    for x, key in zip(cols, ("cpu", "gpu")):
        add += [metric(f"{key}-load", x, top + 24, f"{key}.load", 46 if portrait else 40, color=ink, font=COND),
                metric(f"{key}-temp", x + (100 if portrait else 88), top + 42, f"{key}.temp",
                       20 if portrait else 17, TEMP, ink, COND)]
    for n, (sensor, fmt) in enumerate((("mem.used", "{value:.1f} GB"), ("gpu.vram_used", "{value:.1f} GB"),
                                       ("net.down", RATE), ("net.up", RATE))):
        add.append(metric(f"m{n}", right, row - 2 + n * step, sensor, 17 if portrait else 15, fmt, ink, COND, "right"))
    if portrait:
        add.append(clock("clock", w - 12, 344, 22, "%H:%M", ink, COND, "right"))
    else:
        add.append(clock("clock", right, 266, 38, "%H:%M", ink, COND, "right"))
    return art.done(), add, extra


# 3. Night city: one tower per thread, its windows light up ----------------------

def city(w, h):
    portrait = h > w
    ground = 356 if portrait else 238
    moon = (262, 92) if portrait else (330, 40)
    art = Art(w, h, "#0a0a2a", "#3a1c4e", seed=9)
    for _ in range(110):
        art.dot(art.rnd.uniform(0, w), art.rnd.uniform(0, ground - 160), art.rnd.uniform(0.4, 1.1), "#ffffffaa")
    r = 26 if portrait else 20
    art.dot(*moon, r, "#fff2c4")
    art.dot(moon[0] - r * 0.4, moon[1] - r * 0.25, r - 2, "#15123a")
    x = 0
    while x < w:  # far buildings
        bw, bh = art.rnd.randint(18, 34), art.rnd.randint(60, 190 if portrait else 130)
        art.rect(x, ground - 16 - bh, bw - 2, bh, fill="#1b1440")
        x += bw
    heights = [150, 196, 120, 230, 170, 104, 214, 150, 186, 128, 240, 160, 110, 200, 140, 176]
    step = 19.7 if portrait else 29.6
    wide = 18 if portrait else 27
    add = base(w, h)
    for n, bh in enumerate(heights):
        if not portrait:
            bh = round(bh * 0.7)
        x = 3 + n * step
        top = ground - bh
        art.rect(x, top - 6, wide, bh + 6, fill="#070714", outline="#2d2a5a")
        if n % 3 == 0:
            art.line([(x + wide / 2, top - 22), (x + wide / 2, top - 6)], "#6a66a0", 1)
            art.dot(x + wide / 2, top - 23, 1.8, "#ff4466")
        add.append(bar(f"core{n + 1}", round(x) + 3, top, wide - 6, bh - 4, f"cpu.core.{n + 1}.load", "#ffb43a",
                       color2="#fff07a", direction="up", segments=(bh - 4) // 9, segment_gap=4, radius=0,
                       background="#1c1c38"))
    art.rect(0, ground, w, h - ground, fill="#05050d")
    art.line([(0, ground), (w, ground)], "#ff3fa4", 2, glow=4)
    top = ground + (16 if portrait else 10)
    pitch = 102 if portrait else 101
    colors = ("#ff3fa4", "#38e1ff", "#b7ff4a")
    for n, (label, color) in enumerate(zip(("CPU", "GPU", "RAM"), colors)):
        art.rect(8 + n * pitch, top, pitch - 6, 62, outline=color, radius=6)
        words(art, 56 + n * pitch, top + 4, label, 14, color)
    if portrait:
        for x in range(10, w, 40):
            art.rect(x, 462, 22, 3, fill="#6a6a8a")
    words(art, 12, 10 if portrait else 6, "CORE CITY", 22, "#ff8fd0", "la")
    add.append(clock("clock", 12, 36 if portrait else 30, 40 if portrait else 30, font=COND))
    mids = [56 + n * pitch for n in range(3)]
    for key, sensor, mid in (("cpu", "cpu.load", mids[0]), ("gpu", "gpu.load", mids[1]), ("ram", "mem.load", mids[2])):
        add.append(metric(key, mid, top + 20, sensor, 26, font=COND, align="center"))
    add += [metric("cpu-t", mids[0], top + 47, "cpu.temp", 12, TEMP, "@muted", SEMI, "center"),
            metric("gpu-t", mids[1], top + 47, "gpu.temp", 12, TEMP, "@muted", SEMI, "center"),
            metric("ram-u", mids[2], top + 47, "mem.used", 12, "{value:.1f} GB", "@muted", SEMI, "center")]
    if portrait:
        add += [metric("down", 10, 438, "net.down", 13, "↓ " + RATE, "#38e1ff", SEMI),
                metric("up", w - 10, 438, "net.up", 13, "↑ " + RATE, "#ff3fa4", SEMI, "right")]
    else:
        add += [metric("down", w - 10, top + 8, "net.down", 15, "↓ " + RATE, "#38e1ff", SEMI, "right"),
                metric("up", w - 10, top + 36, "net.up", 15, "↑ " + RATE, "#ff3fa4", SEMI, "right")]
    return art.done(), add, {}


# 4. Aircraft instruments: horizon, tapes, engine dials --------------------------

def flight(w, h):
    portrait = h > w
    art = Art(w, h, "#14161a", "#0b0c0f", seed=2)
    cx, cy = 160, 160 if portrait else 150
    ai = Art(w, h, "#000000", "#000000", seed=0)
    ai.rect(62, cy - 98, 196, 98, fill="#2f7fd8")
    ai.rect(62, cy, 196, 98, fill="#8a5a2b")
    ai.line([(62, cy), (258, cy)], "#ffffff", 2)
    for k in (-2, -1, 1, 2):
        half = 26 if k % 2 == 0 else 16
        ai.line([(cx - half, cy + k * 22), (cx + half, cy + k * 22)], "#ffffffcc", 1.2)
    mask = Image.new("L", art.im.size)
    ImageDraw.Draw(mask).rounded_rectangle([66 * S, (cy - 96) * S, 254 * S, (cy + 96) * S], 40 * S, fill=255)
    art.im.paste(ai.im, (0, 0), mask)
    art.line([(cx - 52, cy), (cx - 20, cy), (cx - 12, cy + 9)], "#ffd21f", 4)
    art.line([(cx + 52, cy), (cx + 20, cy), (cx + 12, cy + 9)], "#ffd21f", 4)
    art.dot(cx, cy, 3, "#ffd21f")
    low = cy + 90  # the lowest mark of a tape
    for x, label in ((8, "CPU"), (264, "GPU")):
        art.rect(x, cy - 98, 48, 198, fill="#05060a", outline="#4a505a", radius=4)
        words(art, x + 24, cy - 118, label, 15, "#9aa4b4")
        for i in range(11):
            ly = low - i * 18
            side = (x + 34, x + 44) if x < 160 else (x + 4, x + 14)
            art.line([(side[0], ly), (side[1], ly)], "#c9d0da", 1 if i % 5 else 2)
    dials = [(58, 352), (160, 352), (262, 352)] if portrait else [(362, 82), (362, 172), (362, 262)]
    r = 48 if portrait else 42
    for n, ((dx, dy), label) in enumerate(zip(dials, ("TEMP CPU", "TEMP GPU", "RAM"))):
        art.dot(dx, dy, r, "#05060a", "#4a505a", 2)
        art.arc(dx, dy, r - 5, 135 + 270 * 0.8, 405, "#ff3b3b", 3)
        for i in range(11):
            a = math.radians(135 + 27 * i)
            art.line([(dx + (r - 10) * math.cos(a), dy + (r - 10) * math.sin(a)),
                      (dx + (r - 4) * math.cos(a), dy + (r - 4) * math.sin(a))], "#c9d0da", 1.2)
        if portrait:
            words(art, dx, 404, label, 13, "#9aa4b4")
        else:
            words(art, dx + 50, dy - 8, label, 13, "#9aa4b4", "la")
    if portrait:
        art.rect(8, 424, 304, 48, fill="#05060a", outline="#4a505a", radius=4)
        info = ((20, "VRAM"), (118, "DOWN"), (222, "UP"))
        iy = 429
    else:
        art.rect(8, 274, 304, 40, fill="#05060a", outline="#4a505a", radius=4)
        info = ((20, "VRAM"), (118, "DOWN"), (222, "UP"))
        iy = 278
    for x, label in info:
        words(art, x, iy, label, 11, "#9aa4b4", "la")
    words(art, 12, 10 if portrait else 6, "FLIGHT DECK", 20, "#ffd21f", "la")
    tape = dict(direction="up", segments=31, segment_gap=2, radius=0,
                color_rules=[{"above": 85, "color": "#ff3b3b"}])
    add = base(w, h) + [
        clock("clock", w - 12 if portrait else 300, 8 if portrait else 4, 24, font=MONOB, align="right"),
        bar("cpu-tape", 12, cy - 92, 26, 186, "cpu.load", "#31d67b", **tape),
        bar("gpu-tape", 282, cy - 92, 26, 186, "gpu.load", "#38c8ff", **tape),
        metric("cpu", 32, cy + (104 if portrait else 102), "cpu.load", 20 if portrait else 17, font=MONOB,
               align="center", color="#31d67b"),
        metric("gpu", 288, cy + (104 if portrait else 102), "gpu.load", 20 if portrait else 17, font=MONOB,
               align="center", color="#38c8ff"),
        metric("freq", 160, cy + (112 if portrait else 104), "cpu.freq", 16, "{value:.0f} MHz", "#ffd21f", MONOB,
               "center")]
    for n, ((dx, dy), sensor, fmt) in enumerate(zip(dials, ("cpu.temp", "gpu.temp", "mem.load"),
                                                   (TEMP, TEMP, "{value:.0f}%"))):
        add += [ring(f"dial{n}", dx, dy, 68 if portrait else 58, sensor, "#ffffff", 5, cap="flat",
                     background="#232730"),
                metric(f"dial{n}-v", dx, dy - 12, sensor, 20 if portrait else 17, fmt, font=COND, align="center")]
    vy = 446 if portrait else 292
    add += [metric("vram", 20, vy, "gpu.vram_used", 15, "{value:.1f} GB", font=MONOB),
            metric("down", 118, vy, "net.down", 12, RATE, "#38c8ff", MONOB),
            metric("up", 222, vy, "net.up", 12, RATE, "#31d67b", MONOB)]
    return art.done(), add, {}


# 5. Sonar: three concentric arcs around a fixed sweep ---------------------------

def sonar(w, h):
    portrait = h > w
    cx, cy = (160, 196) if portrait else (160, 162)
    k = 1.0 if portrait else 0.97  # the scope's size
    art = Art(w, h, "#03140f", "#010705", seed=17)
    art.dot(cx, cy, 142 * k, "#04231a", "#1f8f66", 2)
    for deg in range(0, 70, 2):  # the sweep and its tail
        a = math.radians(-60 - deg)
        poly(art, [(cx, cy), (cx + 138 * k * math.cos(a), cy + 138 * k * math.sin(a)),
                   (cx + 138 * k * math.cos(a - 0.04), cy + 138 * k * math.sin(a - 0.04))],
             fill=(60, 255, 170, max(4, 90 - deg * 13 // 10)))
    for r in (35, 70, 105):
        art.arc(cx, cy, r * k, 0, 360, "#1f8f6688", 1)
    for deg in range(0, 360, 30):
        a = math.radians(deg)
        art.line([(cx, cy), (cx + 140 * k * math.cos(a), cy + 140 * k * math.sin(a))], "#1f8f6655", 0.7)
    for _ in range(9):
        a, r = art.rnd.uniform(0, 6.3), art.rnd.uniform(40, 125) * k
        art.dot(cx + r * math.cos(a), cy + r * math.sin(a), 3, "#b8ffdc")
    art.dot(cx, cy, 36, "#021009", "#35f0a0", 1)
    for i in range(0, 360, 6):
        a = math.radians(i)
        far = (154 if i % 30 == 0 else 150) * k
        art.line([(cx + 146 * k * math.cos(a), cy + 146 * k * math.sin(a)),
                  (cx + far * math.cos(a), cy + far * math.sin(a))], "#35f0a0", 1)
    if portrait:
        boxes = [(8, 360, 96, 68), (112, 360, 96, 68), (216, 360, 96, 68)]
        netbox = (8, 436, 304, 36)
    else:
        boxes = [(328, 70, 144, 60), (328, 136, 144, 60), (328, 202, 144, 60)]
        netbox = (328, 268, 144, 44)
    for (x, y, bw, bh), color, label in zip(boxes, ("#35f0a0", "#ffd24a", "#4ac8ff"),
                                            ("CPU OUTER", "GPU MIDDLE", "RAM INNER")):
        art.rect(x, y, bw, bh, fill="#03180f", outline=color, radius=3)
        words(art, x + bw // 2, y + (4 if portrait else 2), label, 12, color)
    art.rect(*netbox, outline="#1f8f66", radius=3)
    words(art, 12 if portrait else 328, 10 if portrait else 6, "DEEP SONAR", 20, "#35f0a0", "la")
    add = base(w, h) + [
        clock("clock", w - 12, 8 if portrait else 32, 24 if portrait else 28, font=MONOB, align="right",
              color="#b8ffdc"),
        ring("cpu-arc", cx, cy, round(244 * k) // 2 * 2, "cpu.load", "#35f0a0", 9, background="#0a3a2a"),
        ring("gpu-arc", cx, cy, round(190 * k) // 2 * 2, "gpu.load", "#ffd24a", 9, background="#3a300a"),
        ring("ram-arc", cx, cy, round(134 * k) // 2 * 2, "mem.load", "#4ac8ff", 9, background="#0a2c3a"),
        metric("centre", cx, cy - 13, "cpu.temp", 22, TEMP, "#b8ffdc", MONOB, "center")]
    for n, ((x, y, bw, bh), key, color, sub, fmt) in enumerate(zip(
            boxes, ("cpu", "gpu", "mem"), ("#35f0a0", "#ffd24a", "#4ac8ff"), ("cpu.freq", "gpu.temp", "mem.used"),
            ("{value:.0f} MHz", TEMP, "{value:.1f} GB"))):
        add += [metric(f"v{n}", x + bw // 2, y + (20 if portrait else 17), f"{key}.load", 24 if portrait else 22,
                       color=color, font=MONOB, align="center"),
                metric(f"s{n}", x + bw // 2, y + (49 if portrait else 44), sub, 11, fmt, "@muted", MONO, "center")]
    if portrait:
        add += [metric("down", 18, 445, "net.down", 13, "↓ " + RATE, "#b8ffdc", MONOB),
                metric("up", 302, 445, "net.up", 13, "↑ " + RATE, "#b8ffdc", MONOB, "right")]
    else:
        add += [metric("down", 338, 274, "net.down", 12, "↓ " + RATE, "#b8ffdc", MONOB),
                metric("up", 338, 292, "net.up", 12, "↑ " + RATE, "#b8ffdc", MONOB)]
    return art.done(), add, {}


# 6. Oscilloscope: the curves are the theme ---------------------------------------

def scope(w, h):
    portrait = h > w
    art = Art(w, h, "#1a1d1a", "#101210", seed=6)
    names = (("CH1  CPU", "#5dff6a"), ("CH2  GPU", "#ffe14a"), ("CH3  RAM", "#4ad8ff"))
    if portrait:
        screens = [(8, 46, 304, 118), (8, 172, 304, 118), (8, 298, 304, 118)]
        knobs = [(44 + n * 78, 446) for n in range(4)]
    else:
        screens = [(8, 42, 152, 214), (164, 42, 152, 214), (320, 42, 152, 214)]
        knobs = [(60 + n * 120, 283) for n in range(4)]
    for (x, y, sw, sh), (label, color) in zip(screens, names):
        art.rect(x, y, sw, sh, fill="#04100a", outline="#5b655b", radius=10, width=2)
        cell = (sw - 12) / (10 if portrait else 5)
        for i in range(1, 10 if portrait else 5):
            art.line([(x + 6 + i * cell, y + 6), (x + 6 + i * cell, y + sh - 6)], "#5dff6a22", 0.7)
        for i in range(1, 4 if portrait else 7):
            art.line([(x + 6, y + i * 29.5), (x + sw - 6, y + i * 29.5)], "#5dff6a22", 0.7)
        for i in range(0, sw - 8, 6):
            art.line([(x + 6 + i, y + sh // 2 - 2), (x + 6 + i, y + sh // 2 + 2)], "#5dff6a55", 0.7)
        words(art, x + 10, y + 7, label, 14, color, "la")
    for n, ((x, y), label) in enumerate(zip(knobs, ("VOLTS/DIV", "TIME/DIV", "TRIGGER", "FOCUS"))):
        r = 20 if portrait else 17
        art.dot(x, y, r, "#2b302b", "#7a857a", 2)
        a = math.radians((-140, -60, -100, -30)[n])
        art.line([(x, y), (x + (r - 3) * math.cos(a), y + (r - 3) * math.sin(a))], "#e8f0e8", 2.5)
        words(art, x, y + r + (0 if portrait else 1), label, 10, "#8d968d")
    words(art, 10, 10, "SCOPE 3000", 20, "#e8f0e8", "la")
    art.dot(112, 22, 4, "#5dff6a")
    add = base(w, h) + [clock("clock", w - 12, 8, 24, font=MONOB, align="right", color="#5dff6a")]
    for n, ((x, y, sw, sh), (_, color), (key, sub, fmt)) in enumerate(zip(
            screens, names, (("cpu", "cpu.temp", TEMP), ("gpu", "gpu.temp", TEMP), ("mem", "mem.used",
                                                                                   "{value:.1f} GB")))):
        if portrait:
            add += [graph(f"g{n}", x + 6, y + 26, sw - 12, 86, f"{key}.load", color),
                    metric(f"v{n}", x + sw - 10, y + 5, f"{key}.load", 18, color=color, font=MONOB, align="right"),
                    metric(f"s{n}", x + sw - 76, y + 8, sub, 13, fmt, color, MONO, "right")]
        else:
            add += [graph(f"g{n}", x + 6, y + 70, sw - 12, sh - 78, f"{key}.load", color),
                    metric(f"v{n}", x + 10, y + 28, f"{key}.load", 28, color=color, font=MONOB),
                    metric(f"s{n}", x + sw - 10, y + 40, sub, 12, fmt, color, MONO, "right")]
    return art.done(), add, {}


# 7. Water cooling loop: tanks that fill, pipes between them ----------------------

def loop(w, h):
    portrait = h > w
    art = Art(w, h, "#0e1118", "#06080d", seed=14)
    for y in range(40, h, 24):
        for x in range(8, w, 24):
            art.dot(x, y, 1.4, "#2a3040")

    def pipe(pts, color):
        art.line(pts, "#20242e", 14)
        art.line(pts, color, 7, glow=3)
        for x, y in pts:
            art.dot(x, y, 10, "#8b93a3", "#2a2f3a", 2)

    low = 306 if portrait else 262  # the tanks' bottom
    px, py = (160, 380) if portrait else (400, 128)  # the pump
    pipe([(56, 76), (56, 52), (160, 52), (160, 76)], "#27c4ff")
    pipe([(160, 76), (160, 52), (264, 52), (264, 76)], "#b04cff")
    if portrait:
        pipe([(56, 312), (56, 358), (110, 358)], "#27c4ff")
        pipe([(264, 312), (264, 358), (210, 358)], "#b04cff")
    else:
        pipe([(56, 268), (56, 296), (160, 296)], "#27c4ff")
        pipe([(160, 296), (264, 296), (264, 268)], "#b04cff")
        pipe([(264, 52), (400, 52), (400, 78)], "#b04cff")
    for x, label in ((22, "CPU"), (126, "RAM"), (230, "GPU")):
        art.rect(x - 4, 72, 76, 16, fill="#565d6b", radius=4)
        art.rect(x, 84, 68, low - 84, fill="#0a1220", outline="#9fb4d0", radius=12, width=2)
        art.rect(x - 4, low - 4, 76, 16, fill="#565d6b", radius=4)
        words(art, x + 34, low - 5, label, 15, "#ffffff")
    art.dot(px, py, 48, "#151a25", "#8b93a3", 3)
    for i in range(8):
        a = math.radians(i * 45 + 12)
        art.dot(px + 40 * math.cos(a), py + 40 * math.sin(a), 3, "#8b93a3")
    netbox = (8, 438, 304, 34) if portrait else (330, 204, 142, 72)
    art.rect(*netbox, fill="#0a1220", outline="#2a3347", radius=8)
    words(art, 12, 8, "LIQUID LOOP", 20, "#e8f4ff", "la")
    add = base(w, h) + [clock("clock", w - 12, 6, 24, align="right")]
    for n, (x, sensor, c1, c2, sub, fmt) in enumerate((
            (22, "cpu.load", "#0a5f9a", "#4ae0ff", "cpu.freq", "{value:.0f} MHz"),
            (126, "mem.load", "#0b6e4c", "#5cffb8", "mem.used", "{value:.1f} GB"),
            (230, "gpu.load", "#4c1a8a", "#d48aff", "gpu.temp", TEMP))):
        add += [bar(f"tank{n}", x + 6, 94, 56, low - 102, sensor, c1, color2=c2, direction="up", radius=8,
                    background="#101a2c"),
                metric(f"v{n}", x + 34, 100, sensor, 18, font=BOLD, align="center"),
                metric(f"s{n}", x + 34, low - 28, sub, 12, fmt, font=SEMI, align="center")]
    add += [ring("pump", px, py, 68, "cpu.temp", "#ff7a45", 6, color2="#ff2e55"),
            metric("pump-v", px, py - 12, "cpu.temp", 20, TEMP, font=BOLD, align="center")]
    if portrait:
        add += [metric("down", 18, 446, "net.down", 14, "↓ " + RATE, "#4ae0ff"),
                metric("up", 302, 446, "net.up", 14, "↑ " + RATE, "#d48aff", align="right")]
    else:
        add += [metric("down", 342, 216, "net.down", 15, "↓ " + RATE, "#4ae0ff"),
                metric("up", 342, 246, "net.up", 15, "↑ " + RATE, "#d48aff")]
    return art.done(), add, {}


# 8. Blueprint of the machine, with callouts --------------------------------------

def blueprint(w, h):
    portrait = h > w
    ink = "#dcebff"
    art = Art(w, h, "#12468f", "#0c3570", seed=5)
    for x in range(0, w, 10):
        art.line([(x, 0), (x, h)], "#ffffff12" if x % 50 else "#ffffff2e", 0.6)
    for y in range(0, h, 10):
        art.line([(0, y), (w, y)], "#ffffff12" if y % 50 else "#ffffff2e", 0.6)
    art.rect(6, 6, w - 12, h - 12, outline=ink, width=1)
    dx, dy = (0, 0) if portrait else (80, -52)  # where the case stands

    def box(x, y, bw, bh, **kw):
        art.rect(x + dx, y + dy, bw, bh, outline=ink, **kw)

    def at(pts):
        return [(x + dx, y + dy) for x, y in pts]

    box(86, 92, 148, 270, radius=4, width=2)  # the case, seen from the side
    box(96, 102, 128, 190)  # motherboard
    box(130, 122, 52, 52, width=2)  # cooler
    for r in (22, 14, 5):
        art.arc(156 + dx, 148 + dy, r, 0, 360, ink, 1)
    for i in range(4):
        box(190 + i * 8, 112, 5, 78)  # memory
    box(100, 204, 118, 36, width=2)  # graphics card
    for x in (130, 188):
        art.arc(x + dx, 222 + dy, 14, 0, 360, ink, 1)
        for a in range(0, 360, 60):
            art.line(at([(x, 222), (x + 13 * math.cos(math.radians(a)), 222 + 13 * math.sin(math.radians(a)))]),
                     ink, 0.8)
    for i in range(3):
        box(112, 304 + i * 17, 96, 12)  # drives
    for x in (92, 214):
        art.rect(x + dx, 362 + dy, 14, 8, fill=ink)
    # callouts: from the part to its figure
    if portrait:
        calls = ([(130, 148), (78, 124), (12, 124)], [(214, 130), (244, 104), (308, 104)],
                 [(100, 222), (78, 240), (12, 240)], [(208, 310), (244, 286), (308, 286)])
        names = ((12, 66, "la"), (308, 46, "ra"), (12, 244, "la"), (308, 290, "ra"))
    else:
        calls = ([(210, 96), (150, 62), (14, 62)], [(294, 78), (330, 62), (466, 62)],
                 [(180, 170), (150, 160), (14, 160)], [(288, 258), (330, 172), (466, 172)])
        names = ((14, 66, "la"), (466, 66, "ra"), (14, 164, "la"), (466, 176, "ra"))
    for pts in calls:
        art.line(pts, ink, 1)
        art.dot(*pts[0], 3, ink)
    for (x, y, anchor), label in zip(names, ("A  PROCESSOR", "B  MEMORY", "C  GRAPHICS", "D  DRIVES")):
        words(art, x, y, label, 13, "#9cc4ff", anchor)
    if portrait:
        art.line([(86, 378), (234, 378)], ink, 0.8)
        for x in (86, 234):
            art.line([(x, 372), (x, 384)], ink, 0.8)
        art.rect(12, 392, 296, 76, outline=ink)
        art.line([(12, 418), (308, 418)], ink, 0.8)
        art.line([(160, 418), (160, 468)], ink, 0.8)
        words(art, 18, 396, "DRAWING No 001 — YOUR MACHINE", 14, ink, "la")
        for x, label in ((18, "RECEIVING"), (166, "SENDING")):
            words(art, x, 422, label, 11, "#9cc4ff", "la")
    else:
        art.rect(12, 252, 140, 58, outline=ink)
        art.rect(328, 252, 140, 58, outline=ink)
        words(art, 18, 256, "RECEIVING", 11, "#9cc4ff", "la")
        words(art, 334, 256, "SENDING", 11, "#9cc4ff", "la")
    words(art, 14, 12 if portrait else 10, "BLUEPRINT", 24, ink, "la")
    add = base(w, h) + [clock("clock", w - 14, 12 if portrait else 10, 22, font=MONOB, align="right", color=ink)]
    if portrait:
        add += [metric("cpu", 12, 82, "cpu.load", 28, color=ink, font=MONOB),
                metric("cpu-t", 12, 130, "cpu.temp", 15, TEMP, "#ffd98a", MONOB),
                metric("ram", 308, 62, "mem.load", 28, color=ink, font=MONOB, align="right"),
                metric("ram-u", 308, 110, "mem.used", 13, "{value:.1f} GB", "#ffd98a", MONOB, "right"),
                metric("gpu", 12, 262, "gpu.load", 28, color=ink, font=MONOB),
                metric("gpu-t", 12, 296, "gpu.temp", 15, TEMP, "#ffd98a", MONOB)]
        add += [metric(f"disk{n}", 308, 286 + n * 22, f"disk.{n}.load", 18, color=ink, font=MONOB, align="right")
                for n in (1, 2, 3)]
        add += [metric("down", 18, 440, "net.down", 15, RATE, ink, MONOB),
                metric("up", 166, 440, "net.up", 15, RATE, ink, MONOB)]
    else:
        add += [metric("cpu", 14, 84, "cpu.load", 28, color=ink, font=MONOB),
                metric("cpu-t", 14, 122, "cpu.temp", 15, TEMP, "#ffd98a", MONOB),
                metric("ram", 466, 84, "mem.load", 28, color=ink, font=MONOB, align="right"),
                metric("ram-u", 466, 122, "mem.used", 13, "{value:.1f} GB", "#ffd98a", MONOB, "right"),
                metric("gpu", 14, 182, "gpu.load", 28, color=ink, font=MONOB),
                metric("gpu-t", 14, 220, "gpu.temp", 15, TEMP, "#ffd98a", MONOB)]
        add += [metric(f"disk{n}", 466, 174 + n * 20, f"disk.{n}.load", 16, color=ink, font=MONOB, align="right")
                for n in (1, 2, 3)]
        add += [metric("down", 18, 276, "net.down", 16, RATE, ink, MONOB),
                metric("up", 334, 276, "net.up", 16, RATE, ink, MONOB)]
    return art.done(), add, {}


# 9. Airport departures board with split flaps ------------------------------------

def departures(w, h):
    portrait = h > w
    head = 58 if portrait else 48
    art = Art(w, h, "#17181b", "#0c0d0f", seed=22)
    art.rect(0, 0, w, head, fill="#f2c417")
    dy = 0 if portrait else -5
    words(art, 54, 12 + dy, "DEPARTURES", 32, "#141414", "la")
    poly(art, [(x, y + dy) for x, y in ((14, 36), (40, 20), (36, 18), (24, 22), (18, 18), (15, 19), (19, 25),
                                        (10, 30))], fill="#141414")
    rows = [("CPU", "cpu.load"), ("GPU", "gpu.load"), ("RAM", "mem.load"), ("DSK", "disk.1.load"),
            ("D2", "disk.2.load")]
    for x, label in ((12, "FLIGHT"), (118, "LOAD"), (216, "REMARK")):
        words(art, x, head + 8, label, 12, "#8e929a", "la")
    first, pitch, tall = (86, 56, 40) if portrait else (72, 48, 40)

    def flaps(x, y, n, wd=24):
        for i in range(n):
            art.rect(x + i * (wd + 2), y, wd, tall, fill="#26282d", radius=3)
            art.rect(x + i * (wd + 2), y, wd, tall // 2, fill="#2d3036", radius=3)

    add = base(w, h) + [clock("clock", w - 12, 12 + dy, 30, "%H:%M", "#141414", MONOB, "right")]
    for n, (name, sensor) in enumerate(rows):
        y = first + n * pitch
        flaps(10, y, 3, 30)
        flaps(112, y, 3, 30)
        flaps(214, y, 4)
        for i, ch in enumerate(name[:3]):
            words(art, 25 + i * 32, y + 4, ch, 30, "#f4f4f0", face="JetBrainsMono-Bold.ttf")
        add.append(metric(f"v{n}", 205, y + 7, sensor, 24, "{value:.0f}%", "#f4f4f0", MONOB, "right"))
        for state, need, color in (("ON TIME", f"{sensor}<60", "#4be07a"),
                                   ("BUSY", f"{sensor}>=60,{sensor}<85", "#f2c417"),
                                   ("FULL", f"{sensor}>=85", "#ff5148")):
            add.append(dict(text(f"s{n}-{state}", 265, y + 12, state, 13, color, "center", MONOB, 1), needs=need))
    for n in range(5):
        art.line([(10, first + n * pitch + 20), (312, first + n * pitch + 20)], "#00000088", 1)
    fields = (("CPU TEMP", "cpu-t", "cpu.temp", TEMP, "#f2c417", 20), ("GPU TEMP", "gpu-t", "gpu.temp", TEMP,
              "#f2c417", 20), ("ARRIVALS", "down", "net.down", RATE, "#f4f4f0", 14),
              ("OUTBOUND", "up", "net.up", RATE, "#f4f4f0", 14))
    if portrait:
        art.rect(10, 374, 300, 98, fill="#1d1f23", outline="#34373d", radius=6)
        spots = ((22, 382), (168, 382), (22, 428), (168, 428))
    else:
        art.rect(328, 72, 142, 232, fill="#1d1f23", outline="#34373d", radius=6)
        spots = ((342, 82), (342, 138), (342, 194), (342, 250))
    for (x, y), (label, id_, sensor, fmt, color, size) in zip(spots, fields):
        words(art, x, y, label, 12, "#8e929a", "la")
        add.append(metric(id_, x, y + (16 if size > 14 else 18), sensor, size, fmt, color, MONOB))
    return art.done(), add, {}


# 10. Synthwave sunset --------------------------------------------------------------

def sunset(w, h):
    portrait = h > w
    horizon = 262 if portrait else 196
    mid = w // 2
    art = Art(w, h, "#14043a", "#ff5a8a", seed=30)
    art.rect(0, horizon, w, h - horizon, fill="#12032c")
    for _ in range(60):
        art.dot(art.rnd.uniform(0, w), art.rnd.uniform(0, horizon - 152 if portrait else 90), 0.8, "#ffffffcc")
    top = 134 if portrait else 104  # the sun's top
    sun = Image.new("RGB", (1, 2))
    sun.putpixel((0, 0), (255, 233, 90))
    sun.putpixel((0, 1), (255, 40, 130))
    grad = sun.resize(art.im.size)
    grad.paste(sun.resize((w * S, 144 * S), Image.BILINEAR), (0, top * S))
    mask = Image.new("L", art.im.size)
    d = ImageDraw.Draw(mask)
    d.ellipse([(mid - 72) * S, top * S, (mid + 72) * S, (top + 144) * S], fill=255)
    for i, y in enumerate((74, 88, 100, 110, 119)):
        d.rectangle([0, (top + y) * S, w * S, (top + y + 2 + i) * S], fill=0)
    d.rectangle([0, horizon * S, w * S, h * S], fill=0)
    art.im.paste(grad.convert("RGBA"), (0, 0), mask)
    right = w - 320  # the second mountain's shift
    for pts in ([(0, 262), (0, 214), (38, 186), (66, 226), (92, 208), (128, 262)],
                [(192 + right, 262), (230 + right, 214), (252 + right, 232), (286 + right, 180), (320 + right, 216),
                 (320 + right, 262)]):
        pts = [(x, y - 262 + horizon) for x, y in pts]
        poly(art, pts, fill="#23074a")
        art.line(pts[1:-1], "#38e1ff", 1.5, glow=3)
    art.line([(0, horizon), (w, horizon)], "#38e1ff", 2, glow=4)
    for i in range(1, 11):
        y = horizon + (h - horizon) * (i / 10) ** 2
        art.line([(0, y), (w, y)], "#ff3fd0aa", 1)
    for i in range(-8, 9):
        art.line([(mid + i * w // 32, horizon), (mid + i * w * 74 // 320, h)], "#ff3fd0aa", 1)
    panel = 300 if portrait else 214
    boxes = [8, 112, 216]
    for x in boxes:
        art.rect(x, panel, 96, 92, fill="#12032ce6", outline="#38e1ff", radius=4)
    for x, label in zip(boxes, ("CPU", "GPU", "RAM")):
        words(art, x + 48, panel + 4, label, 15, "#38e1ff")
    if portrait:
        art.rect(8, 428, 304, 44, fill="#12032ce6", outline="#ff3fd0", radius=4)
    else:
        art.rect(320, panel, 152, 92, fill="#12032ce6", outline="#ff3fd0", radius=4)
    add = base(w, h) + [
        clock("clock", mid, 18 if portrait else 2, 74 if portrait else 64, font=COND, align="center",
              color="#ffffff"),
        clock("date", mid, 106 if portrait else 80, 14, "%A %d %B", "#ffd1ea", SEMI, "center", tabular=False)]
    for x, key, sub, fmt in zip(boxes, ("cpu", "gpu", "mem"), ("cpu.temp", "gpu.temp", "mem.used"),
                                (TEMP, TEMP, "{value:.1f} GB")):
        add += [metric(f"{key}", x + 48, panel + 22, f"{key}.load", 32, color="#ffe95a", font=COND, align="center"),
                metric(f"{key}-s", x + 48, panel + 62, sub, 14, fmt, "#ff9ad5", SEMI, "center"),
                bar(f"{key}-b", x + 10, panel + 81, 76, 5, f"{key}.load", "#ff3fd0", color2="#38e1ff")]
    if portrait:
        add += [metric("down", 20, 440, "net.down", 15, "↓ " + RATE, "#38e1ff"),
                metric("up", 300, 440, "net.up", 15, "↑ " + RATE, "#ff9ad5", align="right")]
    else:
        add += [metric("down", 334, panel + 18, "net.down", 17, "↓ " + RATE, "#38e1ff"),
                metric("up", 334, panel + 54, "net.up", 17, "↑ " + RATE, "#ff9ad5")]
    return art.done(), add, {}


# 11. Honeycomb: one cell per thread -------------------------------------------------

def hexagon(cx, cy, r):
    return [(cx + r * math.cos(math.radians(60 * i)), cy + r * math.sin(math.radians(60 * i))) for i in range(6)]


def hive(w, h):
    portrait = h > w
    art = Art(w, h, "#1c1405", "#0a0702", seed=33)
    r = 38
    dy = 0 if portrait else -12
    cells = []
    for col, count in enumerate((3, 4, 3, 4, 3)):  # 17 cells: 16 threads and the queen
        x = 46 + col * 57
        top = 86 + dy + (33 if count == 3 else 0)
        cells += [(x, top + n * 66) for n in range(count)]
    queen = (160, 185 + dy)
    cells = sorted((c for c in cells if c != queen), key=lambda c: (c[1], c[0]))
    add = base(w, h)
    for n, (x, y) in enumerate(cells[:16]):
        poly(art, hexagon(x, y, r - 3), fill="#241a06", outline="#b9801a", width=2)
        words(art, x, y + 12, f"T{n + 1}", 11, "#a8884a")
        add += [bar(f"core{n + 1}", x - 20, y + 4, 40, 6, f"cpu.core.{n + 1}.load", "#ffb21f", color2="#ff4d1f",
                    background="#3a2c10"),
                metric(f"core{n + 1}-v", x, y - 20, f"cpu.core.{n + 1}.load", 17, "{value:.0f}", "#ffe6a8", COND,
                       "center")]
    poly(art, hexagon(*queen, r + 1), fill="#ffb21f", outline="#fff0c0", width=2)
    words(art, queen[0], queen[1] + 12, "CPU %", 12, "#241a06")
    add.append(metric("cpu", queen[0], queen[1] - 22, "cpu.load", 30, "{value:.0f}", "#241a06", COND, "center"))
    if portrait:
        boxes = [(8, 372, 96, 56), (112, 372, 96, 56), (216, 372, 96, 56)]
    else:
        boxes = [(320, 52, 152, 60), (320, 118, 152, 60), (320, 184, 152, 60)]
    for (x, y, bw, bh), label in zip(boxes, ("CPU TEMP", "GPU", "HONEY (RAM)")):
        art.rect(x, y, bw, bh, fill="#241a06", outline="#b9801a", radius=8)
        words(art, x + bw // 2, y + 4, label, 12, "#a8884a")
    words(art, 14 if portrait else 322, 444 if portrait else 258, "RAM", 13, "#a8884a", "la")
    words(art, 12, 8, "THE HIVE", 24, "#ffb21f", "la")
    add.append(clock("clock", w - 12, 8, 26, font=COND, align="right", color="#ffe6a8"))
    for (x, y, bw, bh), id_, sensor, fmt, size in zip(boxes, ("cpu-t", "gpu", "mem"),
                                                      ("cpu.temp", "gpu.load", "mem.used"),
                                                      (TEMP, "{value:.0f}%", "{value:.1f} GB"), (24, 24, 22)):
        add.append(metric(id_, x + bw // 2, y + 22, sensor, size, fmt, "#ffe6a8", COND, "center"))
    add.append(bar("mem-b", 52 if portrait else 322, 444 if portrait else 282, 256 if portrait else 148, 18,
                   "mem.load", "#ffb21f", color2="#ffd96a", segments=16 if portrait else 12, segment_gap=2,
                   background="#3a2c10"))
    return art.done(), add, {}


# 12. Swiss poster: one giant number ---------------------------------------------------

def poster(w, h):
    portrait = h > w
    red, ink, paper = "#e5342a", "#141414", "#f4f1ea"
    art = Art(w, h, paper, paper, seed=1)
    if portrait:
        art.rect(0, 0, w, 262, fill=red)
        art.dot(262, 52, 34, paper)
        art.dot(262, 52, 12, ink)
        words(art, 18, 18, "PROCESSOR LOAD", 22, paper, "la", "Barlow-Bold.ttf")
        words(art, 302, 196, "%", 34, paper, "ra", "Barlow-Bold.ttf")
        for y in (330, 400):
            art.line([(18, y), (302, y)], ink, 2)
        art.line([(160, 262), (160, 400)], ink, 2)
        c1, c2 = 18, 174
        grid = ((c1, 272, "graphics"), (c2, 272, "memory"), (c1, 340, "cpu heat"), (c2, 340, "gpu heat"))
        netrow, foot = 408, 450
    else:
        art.rect(0, 0, 248, h, fill=red)
        art.dot(42, 266, 24, paper)
        art.dot(42, 266, 9, ink)
        words(art, 18, 18, "PROCESSOR LOAD", 22, paper, "la", "Barlow-Bold.ttf")
        words(art, 232, 240, "%", 34, paper, "ra", "Barlow-Bold.ttf")
        for y in (78, 150, 222):
            art.line([(262, y), (466, y)], ink, 2)
        art.line([(364, 14), (364, 222)], ink, 2)
        c1, c2 = 262, 376
        grid = ((c1, 20, "graphics"), (c2, 20, "memory"), (c1, 88, "cpu heat"), (c2, 88, "gpu heat"))
        netrow, foot = 162, 270
    for x, y, label in grid:
        words(art, x, y, label, 16, ink, "la", "Barlow-Bold.ttf")
    for x, label in ((c1, "down"), (c2, "up")):
        words(art, x, netrow, label, 14, red, "la", "Barlow-Bold.ttf")
    add = base(w, h)
    if portrait:
        add += [metric("cpu", 12, 56, "cpu.load", 170, "{value:.0f}", paper, COND),
                bar("cpu-b", 18, 248, 284, 6, "cpu.load", paper, background="#b3261f", radius=0)]
    else:
        add += [metric("cpu", 12, 56, "cpu.load", 160, "{value:.0f}", paper, COND),
                bar("cpu-b", 18, 306, 214, 6, "cpu.load", paper, background="#b3261f", radius=0)]
    size = 34 if portrait else 30
    for (x, y, _), id_, sensor, fmt in zip(grid, ("gpu", "mem", "cpu-t", "gpu-t"),
                                           ("gpu.load", "mem.load", "cpu.temp", "gpu.temp"),
                                           ("{value:.0f}%", "{value:.0f}%", TEMP, TEMP)):
        add.append(metric(id_, x, y + 16, sensor, size, fmt, ink, BOLD))
    add += [metric("down", c1, netrow + 18, "net.down", 17 if portrait else 15, RATE, ink, BOLD),
            metric("up", c2, netrow + 18, "net.up", 17 if portrait else 15, RATE, ink, BOLD),
            clock("clock", c1, foot if portrait else 240, 18 if portrait else 40, "%H:%M", red, BOLD),
            clock("date", 302 if portrait else 466, foot if portrait else 294, 18, "%d.%m.%Y", ink, BOLD, "right",
                  tabular=False)]
    return art.done(), add, {}


# 13. Amber hi-fi amplifier: two half-dial meters ----------------------------------------

def hifi(w, h):
    portrait = h > w
    art = Art(w, h, "#8d8f92", "#5a5c60", seed=44)
    for y in range(h):
        shade = art.rnd.randint(0, 40)
        art.line([(0, y), (w, y)], (255, 255, 255, shade), 0.5)
    meters = [(14, 50, 292), (14, 202, 292)] if portrait else [(8, 46, 228), (244, 46, 228)]
    r = 90 if portrait else 84  # the dial
    for (x, y, mw), label in zip(meters, ("PROCESSOR", "GRAPHICS")):
        art.rect(x, y, mw, 142, fill="#1c1207", outline="#2a2a2e", radius=10, width=3)
        art.rect(x + 8, y + 8, mw - 16, 126, fill="#f4c46a", radius=6)
        cx, cy = x + mw // 2, y + 124
        art.arc(cx, cy, r, 200, 340, "#2a1a05", 2)
        art.arc(cx, cy, r, 312, 340, "#c01f10", 5)
        for i in range(0, 11):
            a = math.radians(200 + 14 * i)
            art.line([(cx + r * math.cos(a), cy + r * math.sin(a)),
                      (cx + (r + 7) * math.cos(a), cy + (r + 7) * math.sin(a))], "#2a1a05", 1.5)
            if i % 2 == 0:
                words(art, cx + (r + 16) * math.cos(a), cy + (r + 16) * math.sin(a) - 7, str(i * 10), 12, "#2a1a05")
        words(art, cx, y + 100, label, 14, "#2a1a05")
    if portrait:
        leds, led_w, rows = (14, 356, 292, 66), 222, 364
        knobs = [(x, 448) for x in (46, 122, 198, 274)]
    else:
        leds, led_w, rows = (8, 196, 464, 66), 394, 204
        knobs = [(x, 292) for x in (72, 184, 296, 408)]
    art.rect(*leds, fill="#101012", outline="#2a2a2e", radius=6, width=3)
    for n, label in enumerate(("RAM", "VRAM")):
        words(art, leds[0] + 10, rows + n * 28, label, 14, "#f4c46a", "la")
    for n, (x, y) in enumerate(knobs):
        art.dot(x, y, 22, "#2c2d30", "#d5d6d9", 3)
        a = math.radians((-120, -90, -40, -150)[n])
        art.line([(x, y), (x + 18 * math.cos(a), y + 18 * math.sin(a))], "#ffffff", 2.5)
    words(art, 16, 10, "AMPLI SILICON", 24, "#141416", "la", "Barlow-Bold.ttf")
    add = base(w, h) + [clock("clock", w - 16, 12, 24, "%H:%M", "#141416", MONOB, "right")]
    for (x, y, mw), key in zip(meters, ("cpu", "gpu")):
        mid = x + mw // 2
        add += [dict(ring(f"{key}-vu", mid, y + 124, 166 if portrait else 154, f"{key}.load", "#c01f10", 14, cap="flat",
                          background="#d9a948"), start_angle=200, end_angle=340),
                metric(f"{key}", mid, y + 62, f"{key}.load", 28, color="#2a1a05", font=MONOB, align="center"),
                metric(f"{key}-t", x + mw - 18, y + 110, f"{key}.temp", 15, TEMP, "#2a1a05", MONOB, "right")]
    for n, sensor in enumerate(("mem.load", "gpu.vram_load")):
        add.append(bar(f"led{n}", leds[0] + 58, rows + 2 + n * 28, led_w, 12, sensor, "#52e060", color2="#ff4a30",
                       segments=24 if portrait else 40, radius=0, background="#26262a"))
    return art.done(), add, {}


def _theme(slug, name, desc, layout, text_color, track):
    return slug, name, desc, colours(text=text_color, track=track), layout


IDEA_THEMES = [
    _theme("pixel-pet", "Pixel Pet", "A pixel creature that sleeps, smiles or catches fire with your CPU.",
           pet, "#ffffff", "#23233c"),
    _theme("daily-silicon", "The Daily Silicon", "A newspaper front page whose headline follows the CPU load.",
           gazette, "#1d1a15", "#d8ceb6"),
    _theme("core-city", "Core City", "A night city: one tower per CPU thread, its windows light up with the load.",
           city, "#f5f1ff", "#1c1c38"),
    _theme("flight-deck", "Flight Deck", "Aircraft cockpit: an artificial horizon, load tapes and temperature dials.",
           flight, "#f2f5fa", "#232730"),
    _theme("deep-sonar", "Deep Sonar", "A sonar screen: CPU, GPU and RAM as three rings around the sweep.",
           sonar, "#e6fff2", "#0a3a2a"),
    _theme("scope-3000", "Scope 3000", "An oscilloscope with the CPU, GPU and RAM curves on three channels.",
           scope, "#e8f0e8", "#1c241c"),
    _theme("liquid-loop", "Liquid Loop", "A water cooling loop: tanks that fill with the load and a pump dial.",
           loop, "#eef6ff", "#101a2c"),
    _theme("blueprint", "Blueprint", "The technical drawing of your PC, with a figure next to each part.",
           blueprint, "#dcebff", "#0c3570"),
    _theme("departures", "Departures", "An airport departures board: each part is on time, busy or full.",
           departures, "#f4f4f0", "#26282d"),
    _theme("sunset-drive", "Sunset Drive", "An eighties sunset over a neon grid, with a large clock.",
           sunset, "#ffffff", "#2a0f52"),
    _theme("the-hive", "The Hive", "A honeycomb: one cell per CPU thread around the total load.",
           hive, "#ffe6a8", "#3a2c10"),
    _theme("swiss-poster", "Swiss Poster", "A bold poster: the CPU load as one giant number.",
           poster, "#141414", "#d9d4c8"),
    _theme("amber-hifi", "Amber Hi-Fi", "A vintage amplifier: two amber meters and rows of lights for memory.",
           hifi, "#f4f1ea", "#26262a"),
]

ALL_THEMES = NEW_THEMES + IDEA_THEMES  # every picture theme
