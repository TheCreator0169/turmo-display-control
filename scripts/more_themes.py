"""The v0.3.9.13 themes: six terminal ones, three neon, three HUD, one light, one tech and three games.

Every layout(w, h) returns (picture, widgets), portrait 320x480 or landscape 480x320.
`locked` widgets stay under the others when a copy is saved by the editor, and cannot be dragged.
"""
import math

from calm_themes import ALL_THEMES as EARLIER
from idea_themes import base, poly, words, pixels
from new_themes import (Art, bar, clock, colours, graph, metric, ring,
                        BOLD, SEMI, COND, MONO, MONOB)

TEMP = "{value:.0f}{unit}"
PCT = "{value:.0f}%"
GB = "{value:.1f} GB"
MHZ = "{value:.0f} MHz"
RATE = "{value:rate} {value:rate_unit}"
M, MB, CB = "JetBrainsMono-Medium.ttf", "JetBrainsMono-Bold.ttf", "BarlowCondensed-SemiBold.ttf"


def art(w, h, top, bottom=None, seed=1):
    return Art(w, h, top, bottom or top, seed=seed)


def segs(id_, x, y, w, h, sensor, color, n, track, **kw):
    return bar(id_, x, y, w, h, sensor, color, segments=n, segment_gap=2, radius=0, background=track, **kw)


def scanlines(a, shade):
    for y in range(0, a.h, 3):
        a.rect(0, y, a.w, 1, fill=shade)


def net_pair(add, left, right, down_text, up_text, color, color2, size=12, font=MONO):
    """Download and upload as two metrics: `left` and `right` are (x, y); the second one is right aligned."""
    add += [metric("down", left[0], left[1], "net.down", size, down_text + RATE, color, font),
            metric("up", right[0], right[1], "net.up", size, up_text + RATE, color2, font, "right")]


# --- Terminal -----------------------------------------------------------------

def boot_log(w, h):
    portrait = h > w
    a, g, dim = art(w, h, "#030a04"), "#5dff8a", "#2c7a45"
    words(a, 12, 10, "TURMO BIOS", 15, g, "la", MB)
    words(a, 12, 32, "Power-On Self Test", 12, dim, "la", M)
    rows = (("processor load", "cpu.load", PCT), ("processor heat", "cpu.temp", TEMP),
            ("graphics load", "gpu.load", PCT), ("graphics heat", "gpu.temp", TEMP),
            ("memory in use", "mem.used", GB), ("video memory", "gpu.vram_used", GB),
            ("network in", "net.down", RATE), ("network out", "net.up", RATE))
    top, step, right = (66, 28, 308) if portrait else (66, 30, 276)
    add = base(w, h)
    for n, (label, key, fmt) in enumerate(rows):
        y = top + n * step
        words(a, 12, y, "[ OK ]", 12, g, "la", MB)
        words(a, 68, y, label, 12, dim, "la", M)
        add.append(metric(f"r{n}", right, y - 1, key, 13, fmt, g, MONOB, "right"))
    if portrait:
        words(a, 12, 300, "> cpu history", 12, dim, "la", M)
        words(a, 12, 412, "system ready.", 12, dim, "la", M)
        add += [graph("g", 12, 318, 296, 90, "cpu.load", g), clock("clock", 12, 428, 28, "%H:%M:%S", g, MONOB)]
        a.rect(158, 436, 12, 22, fill=g)
    else:
        words(a, 296, 66, "> cpu history", 12, dim, "la", M)
        words(a, 296, 238, "system ready.", 12, dim, "la", M)
        add += [graph("g", 296, 86, 172, 130, "cpu.load", g), clock("clock", 296, 262, 28, "%H:%M:%S", g, MONOB)]
        a.rect(442, 270, 12, 22, fill=g)
    scanlines(a, "#00000055")
    return a.done(), add


def task_bars(w, h):
    portrait = h > w
    a, grey, cyan = art(w, h, "#0c0c0c"), "#8a8a8a", "#33d6d6"
    a.rect(0, 0, w, 28, fill="#1f7a3a")
    words(a, 10, 6, "TASK MONITOR", 13, "#ffffff", "la", MB)
    add = base(w, h) + [clock("clock", w - 10, 5, 14, color="#ffffff", font=MONOB, align="right")]
    top, step, end, count = (46, 36, 262, 33) if portrait else (40, 24, 418, 59)
    for n, (label, key, color) in enumerate((("CPU", "cpu.load", "#4be04b"), ("GPU", "gpu.load", "#e0c84b"),
                                             ("Mem", "mem.load", "#33d6d6"), ("VRm", "gpu.vram_load", "#d66bd6"),
                                             ("Dsk", "disk.load", "#e0644b"))):
        y = top + n * step
        words(a, 10, y, label, 15, cyan, "la", MB)
        words(a, 48, y, "[", 15, grey, "la", MB)
        words(a, end, y, "]", 15, grey, "la", MB)
        add += [segs(f"b{n}", 60, y + 3, end - 64, 15, key, color, count, "#00000000"),
                metric(f"v{n}", w - 10, y + 1, key, 13, PCT, "#ffffff", MONO, "right")]
    head = 234 if portrait else 166
    a.rect(0, head, w, 24, fill="#1f7a3a")
    items = (("cpu temperature", "cpu.temp", TEMP), ("cpu clock", "cpu.freq", MHZ),
             ("gpu temperature", "gpu.temp", TEMP), ("memory used", "mem.used", GB),
             ("video memory", "gpu.vram_used", GB), ("download", "net.down", RATE), ("upload", "net.up", RATE))
    for x, right in (((10, 310),) if portrait else ((10, 232), (250, 470))):
        words(a, x, head + 4, "READING", 12, "#000000", "la", MB)
        words(a, right, head + 4, "VALUE", 12, "#000000", "ra", MB)
    for n, (label, key, fmt) in enumerate(items):
        if portrait:
            x, right, y = 10, 310, 266 + n * 28
        else:
            x, right = ((10, 232), (250, 470))[n // 4]
            y = 198 + (n % 4) * 25
        if n % 2:
            a.rect(x - 10, y - 4, w if portrait else 240, 24, fill="#161616")
        words(a, x, y, label, 12, grey, "la", M)
        add.append(metric(f"s{n}", right, y - 1, key, 13, fmt, "#ffffff", MONOB, "right"))
    for n, (key, label) in enumerate((("F1", "Help"), ("F5", "Tree"), ("F9", "Kill"), ("F10", "Quit"))):
        x = 6 + n * (80 if portrait else 120)
        words(a, x, h - 16, key, 11, "#ffffff", "la", MB)
        a.rect(x + 24, h - 18, 48, 16, fill="#33d6d6")
        words(a, x + 28, h - 16, label, 11, "#000000", "la", MB)
    return a.done(), add


def amber_console(w, h):
    portrait = h > w
    a, c, dim = art(w, h, "#170d00", "#0c0600"), "#ffb000", "#9a6a00"
    words(a, w // 2, 12, "== SYSTEM STATUS ==", 15, c, "ma", MB)
    add = base(w, h) + [clock("clock", w // 2, 40 if portrait else 34, 44, color=c, font=MONOB, align="center")]
    for n, (label, key, sub, fmt) in enumerate((("PROCESSOR", "cpu.load", "cpu.temp", TEMP),
                                                ("GRAPHICS", "gpu.load", "gpu.temp", TEMP),
                                                ("MEMORY", "mem.load", "mem.used", GB))):
        x, y, bw, bh = (10, 116 + n * 108, 300, 96) if portrait else (10 + n * 157, 108, 146, 164)
        a.rect(x, y, bw, bh, outline=dim, width=1)
        a.rect(x + 10, y - 7, len(label) * 9 + 12, 14, fill="#140b00")
        words(a, x + 16, y - 8, label, 12, c, "la", MB)
        if portrait:
            add += [metric(f"v{n}", x + 12, y + 14, key, 46, PCT, c, MONOB),
                    metric(f"s{n}", x + 288, y + 28, sub, 18, fmt, dim, MONO, "right"),
                    segs(f"b{n}", x + 12, y + 74, 276, 12, key, c, 30, "#3a2600")]
        else:
            add += [metric(f"v{n}", x + 73, y + 22, key, 42, PCT, c, MONOB, "center"),
                    metric(f"s{n}", x + 73, y + 88, sub, 18, fmt, dim, MONO, "center"),
                    segs(f"b{n}", x + 10, y + 132, 126, 14, key, c, 14, "#3a2600")]
    net_pair(add, (12, h - 32), (w - 12, h - 32), "RX ", "TX ", c, c)
    scanlines(a, "#00000050")
    return a.done(), add


def punch_card(w, h):
    portrait = h > w
    a, ink = art(w, h, "#2b2b30"), "#3b2b1e"
    poly(a, [(10, 34), (38, 8), (w - 10, 8), (w - 10, h - 8), (10, h - 8)], fill="#ead9ac")
    words(a, w // 2, 18, "PROGRAM  CARD  80", 15, ink, "ma", MB)
    words(a, 26, 42, "JOB: TURMO", 13, ink, "la", M)
    add = base(w, h) + [clock("clock", w - 26, 40, 18, color=ink, font=MONOB, align="right")]
    for n, (label, key, sub, fmt) in enumerate((("CPU", "cpu.load", "cpu.temp", TEMP),
                                                ("GPU", "gpu.load", "gpu.temp", TEMP),
                                                ("RAM", "mem.load", "mem.used", GB))):
        if portrait:
            y = 74 + n * 126
            words(a, 26, y, label, 18, ink, "la", MB)
            add += [metric(f"v{n}", 130, y - 2, key, 22, PCT, ink, MONOB, "right"),
                    metric(f"s{n}", 294, y + 2, sub, 15, fmt, ink, MONO, "right")]
            px, top, gap, count = 24, y + 32, 24, 27
        else:
            y = 68 + n * 76
            words(a, 26, y, label, 16, ink, "la", MB)
            add += [metric(f"v{n}", 26, y + 20, key, 22, PCT, ink, MONOB),
                    metric(f"s{n}", 26, y + 48, sub, 13, fmt, ink, MONO)]
            px, top, gap, count = 118, y, 22, 34
        for row in range(3):  # columns of punches; the filled ones are the load
            yy = top + row * gap
            for i in range(count):
                words(a, px + 4 + i * 10, yy + 3, str(row), 10, "#b49d6c", "ma", M)
            add.append(segs(f"p{n}{row}", px, yy, count * 10, 18, key, "#2b2b30", count, "#00000000", smooth=False))
    words(a, w // 2, h - 28 if portrait else h - 24, "DO NOT FOLD, SPINDLE OR MUTILATE", 10, ink, "ma", M)
    return a.done(), add


def blue_files(w, h):
    portrait = h > w
    a, y_, white, cyan = art(w, h, "#0000a8"), "#ffff55", "#ffffff", "#55ffff"

    def box(x, y, bw, bh, title):
        a.rect(x, y, bw, bh, outline=cyan, width=1)
        a.rect(x + 3, y + 3, bw - 6, bh - 6, outline=cyan, width=1)
        a.rect(x + bw // 2 - len(title) * 4 - 6, y - 7, len(title) * 8 + 12, 15, fill="#0000a8")
        words(a, x + bw // 2, y - 8, title, 12, y_, "ma", MB)
    add = base(w, h)
    if portrait:
        cpu, gpu, mem, net = (8, 14, 304, 120), (8, 148, 304, 90), (8, 252, 146, 110), (166, 252, 146, 110)
    else:
        cpu, gpu, mem, net = (8, 14, 300, 150), (316, 14, 156, 150), (8, 180, 148, 102), (164, 180, 144, 102)
        box(316, 180, 156, 102, "CLOCK")
    box(*cpu, "PROCESSOR")
    box(*gpu, "GRAPHICS")
    box(*mem, "MEMORY")
    box(*net, "NETWORK")
    x, y, bw, bh = cpu
    add += [metric("cpu", x + 14, y + 16, "cpu.load", 36, PCT, white, MONOB),
            metric("cpu-t", x + bw - 14, y + 20, "cpu.temp", 18, TEMP, y_, MONOB, "right"),
            metric("cpu-f", x + bw - 14, y + 46, "cpu.freq", 13, MHZ, cyan, MONO, "right"),
            graph("g", x + 14, y + 70, bw - 28, bh - 80, "cpu.load", y_)]
    x, y, bw, bh = gpu
    if portrait:
        add += [metric("gpu", x + 14, y + 18, "gpu.load", 32, PCT, white, MONOB),
                metric("gpu-t", x + bw - 14, y + 20, "gpu.temp", 18, TEMP, y_, MONOB, "right"),
                segs("gpu-b", x + 14, y + 66, bw - 28, 12, "gpu.load", y_, 34, "#2a2ac0")]
    else:
        add += [metric("gpu", x + bw // 2, y + 22, "gpu.load", 36, PCT, white, MONOB, "center"),
                metric("gpu-t", x + bw // 2, y + 76, "gpu.temp", 18, TEMP, y_, MONOB, "center"),
                segs("gpu-b", x + 14, y + 120, bw - 28, 14, "gpu.load", y_, 16, "#2a2ac0")]
    x, y, bw, bh = mem
    add += [metric("mem", x + bw // 2, y + 18, "mem.load", 32, PCT, white, MONOB, "center"),
            metric("mem-u", x + bw // 2, y + 60, "mem.used", 13, GB, cyan, MONO, "center"),
            segs("mem-b", x + 14, y + bh - 22, bw - 28, 10, "mem.load", y_, 14, "#2a2ac0")]
    x, y, bw, bh = net
    add += [metric("down", x + bw // 2, y + 20, "net.down", 13, RATE, white, MONOB, "center"),
            metric("up", x + bw // 2, y + 62, "net.up", 13, RATE, white, MONOB, "center")]
    words(a, x + bw // 2, y + 40, "download", 10, cyan, "ma", M)
    words(a, x + bw // 2, y + 82, "upload", 10, cyan, "ma", M)
    if portrait:
        add.append(clock("clock", 160, 386, 40, color=white, font=MONOB, align="center"))
    else:
        add.append(clock("clock", 394, 212, 36, color=white, font=MONOB, align="center"))
    foot = 28 if portrait else 24
    a.rect(0, h - foot, w, foot, fill="#00a8a8")
    words(a, w // 2, h - foot + 6, "1 Help   2 Menu   3 View   0 Exit", 11, "#000000", "ma", MB)
    return a.done(), add


def teletext(w, h):
    portrait = h > w
    a = art(w, h, "#000000")
    white, yellow, cyan, green, red, blue = "#ffffff", "#ffff00", "#00ffff", "#00ff00", "#ff3030", "#2020ff"
    words(a, 10, 8, "P100", 14, white, "la", MB)
    words(a, 70, 8, "TURMOTEXT", 14, yellow, "la", MB)
    add = base(w, h) + [clock("clock", w - 10, 7, 14, "%H:%M:%S", yellow, MONOB, "right")]
    a.rect(0, 30 if not portrait else 34, w, 40 if not portrait else 52, fill=blue)
    pixels(a, w // 2, 36 if not portrait else 42, "SYSTEM NEWS", 3, yellow, center=True)
    for n, (label, key, sub, fmt, c) in enumerate((("PROCESSOR", "cpu.load", "cpu.temp", TEMP, green),
                                                   ("GRAPHICS", "gpu.load", "gpu.temp", TEMP, cyan),
                                                   ("MEMORY", "mem.load", "mem.used", GB, yellow))):
        y = 100 + n * 96 if portrait else 78 + n * 66
        strip = w if portrait else 180
        a.rect(0, y, strip, 24, fill=c)
        words(a, 10, y + 4, label, 14, "#000000", "la", MB)
        add += [metric(f"s{n}", strip - 8, y + 3, sub, 14, fmt, "#000000", MONOB, "right"),
                metric(f"v{n}", 10, y + (36 if portrait else 27), key, 34 if portrait else 28, PCT, white, MONOB)]
        if portrait:
            add.append(segs(f"b{n}", 124, y + 42, 186, 30, key, c, 14, "#222222"))
        else:
            add.append(segs(f"b{n}", 192, y + 4, 278, 52, key, c, 20, "#222222"))
    if portrait:
        words(a, 10, 396, "TRAFFIC", 14, cyan, "la", MB)
        add += [metric("down", 10, 420, "net.down", 15, "in  " + RATE, white, MONOB),
                metric("up", 10, 442, "net.up", 15, "out " + RATE, white, MONOB)]
    else:
        words(a, 10, 276, "TRAFFIC", 14, cyan, "la", MB)
        add += [metric("down", 192, 275, "net.down", 14, "in " + RATE, white, MONOB),
                metric("up", 470, 275, "net.up", 14, "out " + RATE, white, MONOB, "right")]
    for n, (label, c) in enumerate((("CPU", red), ("GPU", green), ("RAM", yellow), ("NET", cyan))):
        words(a, w // 8 + n * (w // 4), h - 18, label, 13, c, "ma", MB)
    return a.done(), add


# --- Neon ---------------------------------------------------------------------

def tube(a, pts, color, width=3):
    a.line(pts, color, width * 2, glow=7)
    a.line(pts, color, width)
    a.line(pts, "#ffffffcc", 1)


def neon_sign(w, h):
    portrait = h > w
    a = art(w, h, "#1a1014", "#0e0a10", seed=4)
    for row in range(h // 17 + 2):  # bricks
        y = row * 17
        for x in range(-40 + (row % 2) * 22, w, 44):
            shade = a.rnd.randint(-6, 8)
            a.rect(x + 1, y + 1, 42, 15, fill=(44 + shade, 26 + shade, 30 + shade, 255), radius=2)
    pink, blue, amber = "#ff3da6", "#35d8ff", "#ffc233"
    add = base(w, h)
    if portrait:
        tube(a, [(26, 22), (294, 22), (294, 98), (26, 98), (26, 22)], pink)
        add.append(clock("clock", 160, 26, 56, color="#ffe3f2", font=COND, align="center"))
    else:
        tube(a, [(18, 24), (158, 24), (158, 110), (18, 110), (18, 24)], pink)
        add.append(clock("clock", 88, 40, 46, color="#ffe3f2", font=COND, align="center"))
        a.rect(14, 134, 148, 76, fill="#0b0810e0", radius=12)
        add += [metric("down", 28, 144, "net.down", 17, "↓ " + RATE, blue, SEMI),
                metric("up", 28, 176, "net.up", 17, "↑ " + RATE, pink, SEMI),
                clock("date", 88, 240, 20, "%a %d %b", "#c9bfd0", SEMI, "center", tabular=False)]
    for n, (label, key, sub, fmt, c) in enumerate((("CPU", "cpu.load", "cpu.temp", TEMP, blue),
                                                   ("GPU", "gpu.load", "gpu.temp", TEMP, pink),
                                                   ("RAM", "mem.load", "mem.used", GB, amber))):
        x, y = (20, 118 + n * 116) if portrait else (180, 12 + n * 101)
        bh = 100 if portrait else 94
        a.rect(x, y, 280, bh, fill="#0b0810e0", radius=14)
        tube(a, [(x + 14, y + 12), (x + 14, y + bh - 12)], c)
        words(a, x + 32, y + 10, label, 34, c, "la", "Barlow-Bold.ttf")
        add += [metric(f"v{n}", x + 266, y + 8, key, 48, PCT, "#ffffff", COND, "right"),
                metric(f"s{n}", x + 32, y + 50, sub, 16, fmt, "#c9bfd0", SEMI),
                bar(f"b{n}", x + 32, y + bh - 20, 234, 8, key, c, radius=4, background="#2a2230")]
    return a.done(), add


def plasma_rings(w, h):
    portrait = h > w
    a = art(w, h, "#0a0220", "#04010c", seed=6)
    cyan, pink, lime = "#2ee6ff", "#ff39c0", "#b6ff3a"
    for r, c in ((132, cyan), (106, pink), (80, lime)):
        a.arc(160, 160, r + 11, 0, 360, c + "30", 1, glow=5)
    add = base(w, h) + [
        ring("cpu", 160, 160, 268, "cpu.load", cyan, 14, start_angle=135, end_angle=405),
        ring("gpu", 160, 160, 216, "gpu.load", pink, 14, start_angle=135, end_angle=405),
        ring("mem", 160, 160, 164, "mem.load", lime, 14, start_angle=135, end_angle=405),
        clock("clock", 160, 134, 40, color="#ffffff", font=COND, align="center"),
        clock("date", 160, 182, 12, "%a %d %b", "#9d8fc0", SEMI, "center", tabular=False)]
    for n, (label, key, sub, fmt, c) in enumerate((("CPU", "cpu.load", "cpu.temp", TEMP, cyan),
                                                   ("GPU", "gpu.load", "gpu.temp", TEMP, pink),
                                                   ("RAM", "mem.load", "mem.used", GB, lime))):
        if portrait:
            x = 56 + n * 104
            a.rect(x - 46, 312, 92, 108, fill="#140933", outline=c, radius=12, width=1)
            words(a, x, 322, label, 17, c)
            add += [metric(f"v{n}", x, 346, key, 32, PCT, "#ffffff", COND, "center"),
                    metric(f"s{n}", x, 390, sub, 13, fmt, "#9d8fc0", SEMI, "center")]
        else:
            y = 14 + n * 84
            a.rect(326, y, 142, 74, fill="#140933", outline=c, radius=12, width=1)
            words(a, 340, y + 10, label, 18, c, "la")
            add += [metric(f"v{n}", 456, y + 6, key, 34, PCT, "#ffffff", COND, "right"),
                    metric(f"s{n}", 340, y + 46, sub, 14, fmt, "#9d8fc0", SEMI)]
    if portrait:
        net_pair(add, (20, 442), (300, 442), "↓ ", "↑ ", cyan, pink, 15, SEMI)
    else:
        add += [metric("down", 326, 272, "net.down", 15, "↓ " + RATE, cyan, SEMI),
                metric("up", 326, 294, "net.up", 15, "↑ " + RATE, pink, SEMI)]
    return a.done(), add


def light_tubes(w, h):
    portrait = h > w
    a = art(w, h, "#06060f", "#12062a", seed=9)
    horizon = 372 if portrait else 250
    for n in range(-4, 18):  # floor lines in perspective
        x = -200 + n * 56
        a.line([(w / 2 + (x - w / 2) * 0.18, horizon), (x, h)], "#7a2cff66", 1)
    for off in (0, 12, 30, 56, 94):
        if horizon + off < h:
            a.line([(0, horizon + off), (w, horizon + off)], "#7a2cff66", 1)
    add = base(w, h) + [clock("clock", w // 2, 12 if portrait else 4, 46 if portrait else 40, color="#ffffff",
                              font=COND, align="center")]
    for n, (label, key, sub, fmt, c) in enumerate((("CPU", "cpu.load", "cpu.temp", TEMP, "#00f0ff"),
                                                   ("GPU", "gpu.load", "gpu.temp", TEMP, "#ff2bd6"),
                                                   ("RAM", "mem.load", "mem.used", GB, "#ffe53b"))):
        x, top, bh = (56 + n * 104, 76, 246) if portrait else (80 + n * 160, 60, 180)
        a.rect(x - 31, top, 62, bh, fill="#0d0a1e", outline=c, radius=31, width=2)
        a.arc(x, top + 31, 31, 180, 360, c, 3, glow=6)
        add.append(bar(f"t{n}", x - 21, top + 14, 42, bh - 28, key, c, direction="up", radius=21,
                       background="#1b1533", segments=18 if portrait else 13, segment_gap=3))
        if portrait:
            words(a, x, 378, label, 18, c)
            add += [metric(f"v{n}", x, 332, key, 30, PCT, "#ffffff", COND, "center"),
                    metric(f"s{n}", x, 400, sub, 14, fmt, "#c4b8e8", SEMI, "center")]
        else:
            words(a, x - 46, 288, label, 18, c, "la")
            add += [metric(f"v{n}", x, 246, key, 32, PCT, "#ffffff", COND, "center"),
                    metric(f"s{n}", x + 54, 290, sub, 14, fmt, "#c4b8e8", SEMI, "right")]
    if portrait:
        net_pair(add, (20, 448), (300, 448), "↓ ", "↑ ", "#00f0ff", "#ff2bd6", 15, SEMI)
    else:
        net_pair(add, (12, 18), (468, 18), "↓ ", "↑ ", "#00f0ff", "#ff2bd6", 14, SEMI)
    return a.done(), add


# --- HUD ----------------------------------------------------------------------

def visor(w, h):
    portrait = h > w
    a = art(w, h, "#04141a", "#02080b", seed=2)
    c, dim, warn = "#7ef6ff", "#2b6b74", "#ffb347"
    for x, y, dx, dy in ((10, 10, 1, 1), (w - 10, 10, -1, 1), (10, h - 10, 1, -1), (w - 10, h - 10, -1, -1)):
        a.line([(x, y + 26 * dy), (x, y), (x + 26 * dx, y)], c, 2)
    cx, cy = (160, 188) if portrait else (160, 166)
    a.arc(cx, cy, 118, 0, 360, dim, 1)
    for i in range(72):
        t = math.radians(i * 5)
        outer = 115 if i % 9 == 0 else 111
        a.line([(cx + 108 * math.cos(t), cy + 108 * math.sin(t)),
                (cx + outer * math.cos(t), cy + outer * math.sin(t))], dim, 1)
    for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
        a.line([(cx + dx * 140, cy + dy * 140), (cx + dx * 108, cy + dy * 108)], c, 1)
    words(a, cx, cy - 70, "PROCESSOR", 14, dim)
    words(a, 24, 22 if portrait else 18, "VISOR ONLINE", 14, c, "la")
    add = base(w, h) + [
        clock("clock", w - 24, 20 if portrait else 16, 18, color=c, font=MONOB, align="right"),
        ring("cpu", cx, cy, 196, "cpu.load", c, 6, start_angle=135, end_angle=405),
        metric("cpu-v", cx, cy - 40, "cpu.load", 66, "{value:.0f}", c, COND, "center"),
        metric("cpu-t", cx, cy + 38, "cpu.temp", 18, TEMP, warn, SEMI, "center")]
    for n, (label, key, sub, fmt) in enumerate((("GRAPHICS", "gpu.load", "gpu.temp", TEMP),
                                                ("MEMORY", "mem.load", "mem.used", GB))):
        x, y, bw = (20 + n * 148, 346, 132) if portrait else (326, 58 + n * 94, 134)
        a.line([(x, y), (x + bw, y)], c, 1)
        words(a, x, y + 6, label, 13, dim, "la")
        add += [metric(f"v{n}", x, y + 26, key, 32, PCT, c, COND),
                metric(f"s{n}", x + bw, y + 38, sub, 13, fmt, warn, SEMI, "right"),
                segs(f"b{n}", x, y + 70, bw, 6, key, c, 22, "#103038")]
    if portrait:
        net_pair(add, (20, 440), (300, 440), "RX ", "TX ", c, c, 13)
    else:
        add += [metric("down", 326, 254, "net.down", 13, "RX " + RATE, c, MONO),
                metric("up", 326, 278, "net.up", 13, "TX " + RATE, c, MONO)]
    return a.done(), add


def mech(w, h):
    portrait = h > w
    a = art(w, h, "#10140c", "#070904", seed=3)
    c, dim, amber = "#c8f25a", "#566b2a", "#ffb02e"
    for y in range(0, h, 24):
        a.line([(0, y), (w, y)], "#c8f25a12", 1)
    for x in range(0, w, 24):
        a.line([(x, 0), (x, h)], "#c8f25a12", 1)
    words(a, 14, 10, "MECH STATUS", 22, c, "la")
    dy = 0 if portrait else -34  # the figure sits a little higher in landscape
    for pts in ([(136, 60), (184, 60), (190, 96), (130, 96)], [(112, 104), (208, 104), (196, 214), (124, 214)],
                [(78, 108), (104, 108), (96, 220), (66, 220)], [(216, 108), (242, 108), (254, 220), (224, 220)],
                [(124, 222), (156, 222), (150, 348), (112, 348)], [(164, 222), (196, 222), (208, 348), (170, 348)]):
        poly(a, [(x, y + dy) for x, y in pts], fill="#1d2610", outline=c, width=2)
    a.rect(144, 72 + dy, 32, 10, fill=amber)
    for p, q in (((190, 78), (214, 78)), ((106, 150), (112, 150)), ((196, 290), (214, 290))):
        a.line([(p[0], p[1] + dy), (q[0], q[1] + dy)], dim, 1)
    words(a, 218, 48 + dy, "HEAD: GPU", 13, dim, "la")
    words(a, 14, 110 + dy, "CORE", 13, dim, "la")
    words(a, 14, 124 + dy, "CPU", 18, c, "la")
    words(a, 218, 264 + dy, "LEGS: RAM", 13, dim, "la")
    add = base(w, h) + [
        clock("clock", w - 14, 12, 18, color=c, font=MONOB, align="right"),
        metric("gpu", 218, 62 + dy, "gpu.load", 28, PCT, c, COND),
        metric("gpu-t", 274, 74 + dy, "gpu.temp", 14, TEMP, amber, SEMI),
        metric("cpu", 160, 132 + dy, "cpu.load", 34, PCT, c, COND, "center"),
        metric("cpu-t", 160, 176 + dy, "cpu.temp", 15, TEMP, amber, SEMI, "center"),
        metric("mem", 218, 280 + dy, "mem.load", 28, PCT, c, COND),
        metric("mem-u", 218, 316 + dy, "mem.used", 13, GB, amber, SEMI)]
    for n, (label, key) in enumerate((("CORE HEAT", "cpu.temp"), ("HEAD HEAT", "gpu.temp"), ("LOAD", "cpu.load"))):
        color = amber if n < 2 else c
        if portrait:
            y = 374 + n * 30
            words(a, 14, y - 2, label, 14, dim, "la")
            add.append(segs(f"h{n}", 108, y, 198, 14, key, color, 24, "#1d2610"))
        else:
            y = 60 + n * 58
            words(a, 330, y, label, 15, dim, "la")
            add.append(segs(f"h{n}", 330, y + 22, 136, 16, key, color, 17, "#1d2610"))
    if portrait:
        net_pair(add, (14, 458), (306, 458), "link in ", "out ", c, c)
    else:
        add += [metric("down", 330, 262, "net.down", 13, "link in " + RATE, c, MONO),
                metric("up", 330, 286, "net.up", 13, "out " + RATE, c, MONO)]
    return a.done(), add


def orbit(w, h):
    portrait = h > w
    a = art(w, h, "#050816", "#0a1230", seed=12)
    for _ in range(120 if portrait else 140):
        a.dot(a.rnd.uniform(0, w), a.rnd.uniform(0, h), a.rnd.uniform(0.3, 1.1), "#ffffff99")
    c, o, v = "#6fd3ff", "#ffb066", "#c9a0ff"
    cx, cy = (160, 178) if portrait else (156, 160)
    for r in (62, 96, 130):
        a.arc(cx, cy, r, 0, 360, "#ffffff22", 1)
    a.dot(cx, cy, 44, "#1d4e86")
    a.dot(cx - 10, cy - 12, 26, "#2b69ac")
    words(a, 14 if portrait else 316, 10, "ORBIT CONTROL", 20, c, "la")
    add = base(w, h) + [
        ring("cpu", cx, cy, 130, "cpu.load", c, 8, start_angle=-90, end_angle=270),
        ring("gpu", cx, cy, 198, "gpu.load", o, 8, start_angle=-90, end_angle=270),
        ring("mem", cx, cy, 266, "mem.load", v, 8, start_angle=-90, end_angle=270),
        clock("clock", cx, cy - 14, 24, color="#ffffff", font=MONOB, align="center")]
    if portrait:
        add.append(clock("date", 306, 12, 14, "%d %b", "#8fa0c8", SEMI, "right", tabular=False))
    else:
        add.append(clock("date", 316, 38, 14, "%A %d %B", "#8fa0c8", SEMI, tabular=False))
    for n, (label, key, sub, fmt, col) in enumerate((("CPU ORBIT", "cpu.load", "cpu.temp", TEMP, c),
                                                     ("GPU ORBIT", "gpu.load", "gpu.temp", TEMP, o),
                                                     ("RAM ORBIT", "mem.load", "mem.used", GB, v))):
        if portrait:
            y = 324 + n * 44
            a.dot(22, y + 18, 7, col)
            words(a, 40, y + 8, label, 17, col, "la")
            add += [metric(f"v{n}", 220, y + 2, key, 28, PCT, "#ffffff", COND, "right"),
                    metric(f"s{n}", 306, y + 10, sub, 14, fmt, "#8fa0c8", SEMI, "right")]
        else:
            y = 70 + n * 62
            a.dot(322, y + 12, 7, col)
            words(a, 336, y + 2, label, 17, col, "la")
            add += [metric(f"v{n}", 336, y + 22, key, 30, PCT, "#ffffff", COND),
                    metric(f"s{n}", 466, y + 32, sub, 14, fmt, "#8fa0c8", SEMI, "right")]
    if portrait:
        net_pair(add, (20, 456), (300, 456), "downlink ", "uplink ", c, o, 13)
    else:
        add += [metric("down", 316, 266, "net.down", 13, "downlink " + RATE, c, MONO),
                metric("up", 316, 290, "net.up", 13, "uplink " + RATE, o, MONO)]
    return a.done(), add


# --- Light, Tech ----------------------------------------------------------------

def herbarium(w, h):
    portrait = h > w
    a = art(w, h, "#f3eddd", "#ebe3cd", seed=14)
    ink, leaf, rust = "#33382a", "#6d8a4a", "#a4552f"
    a.rect(10, 10, w - 20, h - 20, outline="#8b8469", width=1)
    words(a, w // 2, 18, "Herbarium of this PC", 22, ink, "ma", CB)
    dy = 0 if portrait else -26

    def leaf_at(x, y, ang, size):
        pts = []
        for i in range(21):
            t = i / 20
            pts.append((t * size, math.sin(math.pi * t) * size * 0.32))
        pts += [(px, -py) for px, py in reversed(pts)]
        ca, sa = math.cos(ang), math.sin(ang)
        poly(a, [(x + px * ca - py * sa, y + px * sa + py * ca) for px, py in pts], fill=leaf + "dd", outline=ink)
        a.line([(x, y), (x + size * 0.9 * ca, y + size * 0.9 * sa)], "#33382a99", 1)
    a.line([(72, 330 + dy), (62, 250 + dy), (74, 170 + dy), (60, 74 + dy)], ink, 2)
    for x, y, ang, s in ((68, 292, -0.5, 46), (66, 262, -2.7, 40), (68, 214, -0.4, 52), (72, 180, -2.6, 44),
                         (70, 132, -0.7, 46), (66, 108, -2.4, 36), (60, 76, -1.6, 34)):
        leaf_at(x, y + dy, ang, s)
    add = base(w, h)
    x, end, top, step = (140, 296, 62, 96) if portrait else (134, 300, 54, 84)
    for n, (name, latin, key, sub, fmt) in enumerate((("Processor", "Computatrix velox", "cpu.load", "cpu.temp", TEMP),
                                                      ("Graphics", "Pictor lucidus", "gpu.load", "gpu.temp", TEMP),
                                                      ("Memory", "Memoria ampla", "mem.load", "mem.used", GB))):
        y = top + n * step
        words(a, x, y, name, 22, ink, "la", CB)
        words(a, x, y + 25, latin, 12, "#8b8469", "la", M)
        add += [metric(f"v{n}", x, y + 40, key, 32, PCT, rust, COND),
                metric(f"s{n}", end, y + 50, sub, 15, fmt, ink, SEMI, "right")]
        a.line([(x, y + step - 6), (end, y + step - 6)], "#8b846966", 1)
    cx, cy, cw = (30, 356, 260) if portrait else (320, 112, 138)
    a.rect(cx, cy, cw, 96, fill="#fbf7ea", outline="#8b8469", width=1)
    words(a, cx + cw // 2, cy + 6, "collected on", 13, "#8b8469", "ma", CB)
    add += [clock("date", cx + cw // 2, cy + 26, 18 if portrait else 15, "%d %B %Y", ink, SEMI, "center",
                  tabular=False),
            clock("clock", cx + cw // 2, cy + 54, 30, color=rust, font=COND, align="center")]
    return a.done(), add


def server_rack(w, h):
    portrait = h > w
    a = art(w, h, "#15171b", "#0c0d10", seed=5)
    for x in (8, w - 24):
        a.rect(x, 0, 16, h, fill="#2b2f37")
        for y in range(10, h, 22):
            a.rect(x + 5, y, 6, 10, fill="#0c0d10", radius=2)
    green, blue, amber = "#43f08c", "#4fb4ff", "#ffbd3d"
    add = base(w, h)

    def unit(x, y, bw, bh, label):
        a.rect(x, y, bw, bh, fill="#23272f", outline="#3b414d", radius=4, width=1)
        for sx in (x + 6, x + bw - 6):
            for sy in (y + 8, y + bh - 8):
                a.dot(sx, sy, 2.5, "#767e8c")
        words(a, x + 16, y + 5, label, 15, "#aab3c2", "la")
    if portrait:
        front, spots, netbox = (28, 8, 264, 64), [(28, 78 + n * 92, 264, 86) for n in range(3)], (28, 354, 264, 118)
    else:
        front, spots, netbox = (28, 8, 208, 100), [(28, 114, 208, 96), (28, 216, 208, 96), (244, 8, 208, 100)], (
            244, 114, 208, 198)
    unit(*front, "FRONT PANEL")
    x, y, bw, bh = front
    for i, color in enumerate((green, green, amber, blue)):
        a.dot(x + 22 + i * 16, y + bh - 20, 4, color)
    add.append(clock("clock", x + bw - 16, y + (12 if portrait else 40), 36, color=green, font=MONOB, align="right"))
    for n, ((label, key, sub, fmt, color), (x, y, bw, bh)) in enumerate(zip(
            (("1U  COMPUTE", "cpu.load", "cpu.temp", TEMP, green),
             ("2U  GRAPHICS", "gpu.load", "gpu.temp", TEMP, blue),
             ("3U  MEMORY", "mem.load", "mem.used", GB, amber)), spots)):
        unit(x, y, bw, bh, label)
        add += [segs(f"led{n}", x + 16, y + 30, bw - 32, 16, key, color, 24 if portrait else 18, "#11141a"),
                metric(f"v{n}", x + 16, y + 52, key, 26, PCT, "#ffffff", MONOB),
                metric(f"s{n}", x + bw - 16, y + 58, sub, 15, fmt, "#aab3c2", MONO, "right")]
    x, y, bw, bh = netbox
    unit(x, y, bw, bh, "4U  NETWORK")
    add.append(graph("g", x + 16, y + 24, bw - 32, 46 if portrait else 112, "cpu.load", green))
    if portrait:
        net_pair(add, (x + 16, y + 82), (x + bw - 16, y + 82), "in ", "out ", blue, amber, 13)
    else:
        add += [metric("down", x + 16, y + 146, "net.down", 15, "in  " + RATE, blue, MONO),
                metric("up", x + 16, y + 170, "net.up", 15, "out " + RATE, amber, MONO)]
    return a.done(), add


# --- Gaming ---------------------------------------------------------------------

def hero_sheet(w, h):
    portrait = h > w
    a = art(w, h, "#201a3a", "#120e24", seed=8)
    gold, cream = "#f5c451", "#f4ecd8"

    def frame(x, y, bw, bh):
        a.rect(x, y, bw, bh, fill="#2a2350", outline=gold, radius=6, width=2)
        a.rect(x + 4, y + 4, bw - 8, bh - 8, outline="#8a7440", radius=4, width=1)
    if portrait:
        head, stats, bag = (10, 10, 300, 110), (10, 130, 300, 168), (10, 308, 300, 162)
    else:
        head, stats, bag = (10, 10, 230, 118), (10, 136, 230, 174), (248, 10, 222, 300)
    frame(*head)
    # a small knight in pixels
    grid = ("....rr....", "...ssss...", "..ssssss..", "..sksksk..", "..ssssss..", "...ssss...", ".bbbggbbb.",
            "sbbbggbbbs", "s.bbbbbb.s", "..bbbbbb..", "..ll..ll..", "..ll..ll..")
    cols = {"r": "#e0453a", "s": "#c9ced8", "k": "#1b1b24", "b": "#3b63c9", "g": gold, "l": "#6b5a3a"}
    size, left = (7, 26) if portrait else (6, 20)
    for j, row in enumerate(grid):
        for i, ch in enumerate(row):
            if ch != ".":
                a.rect(left + i * size, 22 + j * size + (0 if portrait else 8), size, size, fill=cols[ch])
    tx = 114 if portrait else 90
    if portrait:
        pixels(a, tx, 24, "HERO: YOUR PC", 2, cream)
    else:
        words(a, tx, 20, "HERO: YOUR PC", 21, cream, "la")
    words(a, tx, 56 if portrait else 46, "class: workstation", 16, "#b9aee0", "la")
    add = base(w, h)
    if portrait:
        add += [metric("level", 114, 80, "cpu.load", 22, "level {value:.0f}", gold, COND),
                clock("clock", 292, 82, 20, color=cream, font=MONOB, align="right")]
    else:
        add += [metric("level", 90, 68, "cpu.load", 22, "level {value:.0f}", gold, COND),
                clock("clock", 90, 96, 20, color=cream, font=MONOB)]
    frame(*stats)
    x, y, bw, _ = stats
    for n, (label, key, sub, fmt, c) in enumerate((("HP  processor", "cpu.load", "cpu.temp", TEMP, "#e0453a"),
                                                   ("MP  graphics", "gpu.load", "gpu.temp", TEMP, "#3b8be0"),
                                                   ("XP  memory", "mem.load", "mem.used", GB, "#58c96a"))):
        yy = y + 10 + n * 52
        words(a, x + 14, yy, label, 17, cream, "la")
        add += [metric(f"s{n}", x + bw - 14, yy, sub, 15, fmt, "#b9aee0", SEMI, "right"),
                segs(f"b{n}", x + 14, yy + 24, bw - 76, 16, key, c, 20 if portrait else 14, "#161230"),
                metric(f"v{n}", x + bw - 14, yy + 23, key, 15, PCT, cream, MONOB, "right")]
    frame(*bag)
    x, y, bw, _ = bag
    words(a, x + 14, y + 8, "INVENTORY", 17, gold, "la")
    for n, (label, key, fmt, c) in enumerate((("potion of VRAM", "gpu.vram_used", GB, "#58c96a"),
                                              ("scroll of download", "net.down", RATE, "#3b8be0"),
                                              ("scroll of upload", "net.up", RATE, "#e0453a"),
                                              ("boots of speed", "cpu.freq", MHZ, gold))):
        yy = y + 38 + n * (28 if portrait else 62)
        a.rect(x + 14, yy + 3, 10, 10, fill=c)
        words(a, x + 32, yy, label, 16, cream, "la")
        if portrait:
            add.append(metric(f"i{n}", x + bw - 14, yy, key, 15, fmt, "#b9aee0", SEMI, "right"))
        else:
            add.append(metric(f"i{n}", x + 32, yy + 24, key, 20, fmt, "#b9aee0", SEMI))
    return a.done(), add


def block_stack(w, h):
    portrait = h > w
    a = art(w, h, "#0b0b14", seed=10)
    add = base(w, h)
    rows, top = (18, 44) if portrait else (11, 42)
    for n, (label, key, c) in enumerate((("CPU", "cpu.load", "#4fd1ff"), ("GPU", "gpu.load", "#c77dff"),
                                         ("RAM", "mem.load", "#7be05a"))):
        x = 12 + n * 68
        a.rect(x - 2, top - 2, 62, rows * 20 + 4, outline="#53536e", width=2)
        for j in range(rows):
            for i in range(3):
                a.rect(x + i * 20, top + j * 20, 18, 18, fill="#15151f")
        add.append(bar(f"w{n}", x, top, 58, rows * 20 - 2, key, c, direction="up", segments=rows, segment_gap=2,
                       radius=2, background="#00000000", smooth=False))
        foot = top + rows * 20
        words(a, x + 29, foot + 8, label, 18, c)
        add.append(metric(f"v{n}", x + 29, foot + 32 if portrait else foot + 29, key, 20 if portrait else 17, PCT,
                          "#ffffff", MONOB, "center"))
    words(a, 12, 8, "BLOCK STACK", 24, "#ffffff", "la")
    nx, ny = (220, 70) if portrait else (240, 62)
    words(a, nx + 44, ny - 22, "NEXT", 16, "#8b8ba8")
    a.rect(nx, ny, 88, 64, outline="#53536e", width=2)
    for i, j in ((0, 0), (1, 0), (2, 0), (1, 1)):
        a.rect(nx + 14 + i * 20, ny + 12 + j * 20, 18, 18, fill="#c77dff", radius=2)
    stats = (("CPU HEAT", "cpu.temp", TEMP), ("GPU HEAT", "gpu.temp", TEMP), ("MEMORY", "mem.used", GB))
    spots = [(264, 160 + n * 66) for n in range(3)] if portrait else [(284, 154), (404, 154), (284, 230)]
    for n, ((label, key, fmt), (x, y)) in enumerate(zip(stats, spots)):
        words(a, x, y, label, 16, "#8b8ba8")
        add.append(metric(f"s{n}", x, y + 22, key, 20 if n == 2 else 26, fmt, "#ffffff", MONOB, "center"))
    x, y = (264, 358) if portrait else (404, 230)
    words(a, x, y, "TIME", 16, "#8b8ba8")
    add.append(clock("clock", x, y + 22, 24, color="#ffc23d", font=MONOB, align="center"))
    if not portrait:
        add.append(clock("date", 404, 80, 18, "%a %d %b", "#8b8ba8", SEMI, "center", tabular=False))
    return a.done(), add


def boss_fight(w, h):
    portrait = h > w
    a = art(w, h, "#2a0f1c", "#0d0710", seed=17)
    gold, cream = "#ffcc4d", "#fff3e0"
    cx, cy, px = (160, 190, 13) if portrait else (122, 214, 12)
    a.dot(cx, cy, 8 * px + 6, "#4a1830")
    a.dot(cx, cy, 6 * px, "#641f38")
    grid = ("..h........h..", "..hh......hh..", "...hhbbbbhh...", "..bbbbbbbbbb..", ".bbwwbbbbwwbb.",
            ".bbwkbbbbkwbb.", ".bbbbbbbbbbbb.", ".bbtttttttbbb.", "..bbtbtbtbbb..", "...bbbbbbbb...",
            "..bb.bbbb.bb..", ".bb..b..b..bb.")
    cols = {"h": "#e9dcc0", "b": "#c0305a", "w": "#ffffff", "k": "#140a12", "t": "#f2e8d0"}
    for j, row in enumerate(grid):
        for i, ch in enumerate(row):
            if ch != ".":
                a.rect(cx - 7 * px + i * px, cy - 6 * px - 4 + j * px, px, px, fill=cols[ch])
    pixels(a, cx, 12, "THE PROCESSOR", 2, gold, center=True)
    words(a, cx, 40, "final boss", 15, "#c99bb0")
    left, bw = (20, 280) if portrait else (14, 216)
    add = base(w, h) + [segs("boss", left, 66, bw, 18, "cpu.load", "#ff3b5c", 40 if portrait else 31, "#3a1424"),
                        metric("boss-v", left, 90, "cpu.load", 18, "rage {value:.0f}%", cream, COND),
                        metric("boss-t", left + bw, 90, "cpu.temp", 18, TEMP, gold, COND, "right")]
    x, y, pw, ph = (10, 284, 300, 186) if portrait else (248, 10, 222, 300)
    a.rect(x, y, pw, ph, fill="#170c18", outline=gold, radius=8, width=2)
    for n, (label, key, sub, fmt, c) in enumerate((("MAGE  graphics", "gpu.load", "gpu.temp", TEMP, "#4fb4ff"),
                                                   ("TANK  memory", "mem.load", "mem.used", GB, "#6be07a"))):
        yy = y + 12 + n * (56 if portrait else 74)
        words(a, x + 14, yy, label, 17, cream, "la")
        add += [metric(f"s{n}", x + pw - 14, yy, sub, 16, fmt, "#c99bb0", SEMI, "right"),
                segs(f"b{n}", x + 14, yy + 26, pw - 76, 14, key, c, 28 if portrait else 18, "#2c1a30"),
                metric(f"v{n}", x + pw - 14, yy + 24, key, 15, PCT, cream, MONOB, "right")]
    if portrait:
        net_pair(add, (24, 414), (296, 414), "loot ", "sent ", gold, "#c99bb0", 14)
        add.append(clock("clock", 160, 436, 24, color=cream, font=MONOB, align="center"))
    else:
        add += [metric("down", 262, 182, "net.down", 15, "loot " + RATE, gold, MONO),
                metric("up", 262, 210, "net.up", 15, "sent " + RATE, "#c99bb0", MONO),
                clock("clock", 359, 252, 32, color=cream, font=MONOB, align="center")]
    return a.done(), add


def versus(w, h):
    portrait = h > w
    a = art(w, h, "#1b0f3b", "#3a1030", seed=21)
    gold, cream, red, blue = "#ffd23d", "#fff6e6", "#ff4a4a", "#43b4ff"
    mid, floor = w // 2, 330 if portrait else 226
    a.rect(0, floor, w, h - floor, fill="#120a1e")
    for i in range(-6, 7):  # the arena floor in perspective
        a.line([(mid + i * 20, floor), (mid + i * 70, h)], "#6a3f8a66", 1)

    def fighter(left, top, px, face, suit):
        grid = ("...hhh....", "...sks....", "...sss....", "..bbbb....", ".bbbbbbbss", ".s.bbbb...", "...gggg...",
                "...bbbb...", "..bb..bb..", "..bb..bb..", ".ll....ll.")
        cols = {"h": "#3a2418", "s": "#f0b98d", "k": "#14101c", "b": suit, "g": gold, "l": "#e8e8f0"}
        for j, row in enumerate(grid):
            for i, ch in enumerate(row if face > 0 else row[::-1]):
                if ch != ".":
                    a.rect(left + i * px, top + j * px, px, px, fill=cols[ch])
    px = 11 if portrait else 10
    top = floor - 11 * px
    fighter(24 if portrait else 66, top, px, 1, red)
    fighter(w - (24 if portrait else 66) - 10 * px, top, px, -1, blue)
    pixels(a, mid, top + 40, "VS", 4, gold, center=True)
    bw, by = (132, 40) if portrait else (196, 40)
    words(a, 14, 14, "P1  CPU", 19, red, "la")
    words(a, w - 14, 14, "GPU  P2", 19, blue, "ra")
    for x in (14, w - 14 - bw):
        a.rect(x - 3, by - 3, bw + 6, 24, fill="#0d0716", outline=gold, width=2)
    add = base(w, h) + [
        bar("p1", 14, by, bw, 18, "cpu.load", red, radius=0, background="#3a1424"),
        bar("p2", w - 14 - bw, by, bw, 18, "gpu.load", blue, radius=0, background="#12263a", direction="left"),
        metric("p1-v", 14, 68, "cpu.load", 30, PCT, cream, COND),
        metric("p2-v", w - 14, 68, "gpu.load", 30, PCT, cream, COND, "right"),
        metric("p1-t", 14, 104, "cpu.temp", 16, TEMP, gold, SEMI),
        metric("p2-t", w - 14, 104, "gpu.temp", 16, TEMP, gold, SEMI, "right"),
        clock("clock", mid, 66 if portrait else 12, 24 if portrait else 22, color=gold, font=MONOB, align="center")]
    gx, gy, gw = (14, floor + 40, 292) if portrait else (90, floor + 34, 300)
    words(a, gx, gy - 24, "SUPER  memory", 17, cream, "la")
    a.rect(gx - 3, gy - 3, gw + 6, 22, fill="#0d0716", outline=gold, width=2)
    add += [segs("super", gx, gy, gw, 16, "mem.load", gold, 20 if portrait else 24, "#2c2138"),
            metric("super-v", gx + gw, gy - 24, "mem.used", 16, GB, cream, SEMI, "right")]
    if portrait:
        net_pair(add, (14, 440), (306, 440), "hits in ", "out ", blue, red, 13)
    else:
        net_pair(add, (14, 292), (466, 292), "hits in ", "out ", blue, red, 13)
    return a.done(), add


def _theme(slug, name, desc, layout):
    return slug, name, desc, colours(), layout


MORE_THEMES = [
    _theme("boot-log", "Boot Log", "A start-up self-test that lists every reading as OK.", boot_log),
    _theme("task-bars", "Task Bars", "A text-mode task monitor with bracketed bars and a table.", task_bars),
    _theme("amber-console", "Amber Console", "An amber screen with three boxed readings and a big clock.",
           amber_console),
    _theme("punch-card", "Punch Card", "A punched card: the holes are the load of CPU, GPU and memory.", punch_card),
    _theme("blue-files", "Blue Screen Files", "A blue text-mode file manager with double-line windows.", blue_files),
    _theme("teletext", "Teletext", "A teletext page with coloured headers and block bars.", teletext),
    _theme("neon-sign", "Neon Sign", "Neon tubes on a brick wall.", neon_sign),
    _theme("plasma-rings", "Plasma Rings", "Three glowing rings for CPU, GPU and memory around the clock.",
           plasma_rings),
    _theme("light-tubes", "Light Tubes", "Three light tubes that fill up over a neon floor.", light_tubes),
    _theme("visor", "Visor", "A helmet display with the CPU in the middle of the sight.", visor),
    _theme("mech", "Mech", "A robot's status screen: head is GPU, core is CPU, legs are memory.", mech),
    _theme("orbit", "Orbit", "Three orbits around a planet for CPU, GPU and memory.", orbit),
    _theme("herbarium", "Herbarium", "A pressed-plant page with your readings as species notes.", herbarium),
    _theme("server-rack", "Server Rack", "A server rack: one unit each for CPU, GPU, memory and network.",
           server_rack),
    _theme("hero-sheet", "Hero Sheet", "A role-playing character sheet for your PC.", hero_sheet),
    _theme("block-stack", "Block Stack", "Three wells of blocks that stack up with the load.", block_stack),
    _theme("boss-fight", "Boss Fight", "The processor is the final boss; its bar is the CPU load.", boss_fight),
    _theme("versus", "Versus", "A fighting game: CPU against GPU, with memory as the super bar.", versus),
]

ALL_THEMES = EARLIER + MORE_THEMES  # every picture theme
