"""Built-in backgrounds for the Theme Editor (v0.3.9.0): small dark pictures drawn here with PIL, so there is nothing
to bundle and no licence to carry. `make(name, w, h)` returns an RGB image of exactly w x h."""
from PIL import Image, ImageChops, ImageDraw, ImageFilter

NAMES = ("Midnight", "Aurora", "Grid", "Carbon", "Glow", "Dots")


def _gradient(w, h, top, bottom, diagonal=False):
    mask = Image.linear_gradient("L").resize((w, h))  # black at the top, white at the bottom
    if diagonal:
        side = Image.linear_gradient("L").rotate(90).resize((w, h))
        mask = ImageChops.add(mask, side, scale=2)
    return Image.composite(Image.new("RGB", (w, h), bottom), Image.new("RGB", (w, h), top), mask)


def _glow(base, centre, radius, colour, strength):
    layer = Image.new("RGB", base.size, colour)
    mask = Image.new("L", base.size, 0)
    x, y = centre
    ImageDraw.Draw(mask).ellipse((x - radius, y - radius, x + radius, y + radius), fill=int(255 * strength))
    mask = mask.filter(ImageFilter.GaussianBlur(radius / 2))
    return Image.composite(layer, base, mask)


def make(name, w, h):
    if name == "Midnight":
        return _gradient(w, h, (12, 20, 52), (2, 3, 10))
    if name == "Aurora":
        img = _gradient(w, h, (27, 11, 58), (5, 59, 70), diagonal=True)
        return _glow(img, (w * 0.75, h * 0.2), max(w, h) * 0.35, (34, 211, 238), 0.35)
    if name == "Glow":
        img = Image.new("RGB", (w, h), (5, 6, 13))
        return _glow(img, (w / 2, h * 0.3), max(w, h) * 0.45, (109, 40, 217), 0.55)
    img = Image.new("RGB", (w, h), (7, 11, 20) if name != "Carbon" else (11, 11, 14))
    draw = ImageDraw.Draw(img)
    if name == "Grid":
        for x in range(0, w, 20):
            draw.line((x, 0, x, h), fill=(18, 48, 74))
        for y in range(0, h, 20):
            draw.line((0, y, w, y), fill=(18, 48, 74))
    elif name == "Carbon":
        for k in range(-h, w, 6):
            draw.line((k, 0, k + h, h), fill=(21, 21, 27), width=2)
    elif name == "Dots":
        for x in range(8, w, 16):
            for y in range(8, h, 16):
                draw.ellipse((x - 1, y - 1, x + 1, y + 1), fill=(29, 42, 68))
    else:
        raise ValueError(f"unknown background {name!r}")
    return img
