"""A theme to share as one file (v0.3.9.3): a .zip with theme.json and the pictures its widgets use (images/...).
`pack` writes it, `unpack` reads it back, trusting nothing in it: only images/<plain name> members of a known type are
read, each is opened as a picture and saved again as a new PNG (no metadata), with limits on count and size."""
import hashlib
import io
import json
import re
import zipfile
from pathlib import Path

from PIL import Image, ImageOps

MEMBER = re.compile(r"^images/[A-Za-z0-9._-]{1,80}\.(png|jpg|jpeg|webp|bmp)$", re.IGNORECASE)
MAX_FILES, MAX_BYTES, MAX_SIDE = 50, 20 * 1024 * 1024, 4096


def used_pictures(widgets):
    """The theme paths (images/x.png) the widgets point at."""
    return sorted({w["src"] for w in widgets if w.get("type") == "image" and str(w.get("src", "")).startswith("images/")})


def pack(zip_path, data, folder):
    """Write `data` (the theme document, widgets included) and the pictures of `folder` it uses. Returns how many."""
    folder = Path(folder).resolve()
    names = []
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("theme.json", json.dumps(data, indent=2))
        for rel in used_pictures(data.get("widgets", [])):
            src = (folder / rel).resolve()
            if MEMBER.match(rel) and src.is_relative_to(folder) and src.is_file():
                z.write(src, rel)
                names.append(rel)
    return len(names)


def unpack(zip_path, images_dir):
    """Read a .zip made by `pack`: returns (theme data, {old picture path: new picture path}); the pictures are saved
    into `images_dir`. A widget whose picture is missing or refused gets an empty src. Raises ValueError for a file that
    is not a theme."""
    images_dir = Path(images_dir)
    try:
        z = zipfile.ZipFile(zip_path)
    except zipfile.BadZipFile as e:
        raise ValueError("not a zip file") from e
    with z:
        if "theme.json" not in z.namelist():
            raise ValueError("it has no theme.json")
        info = z.getinfo("theme.json")
        if info.file_size > MAX_BYTES:
            raise ValueError("theme.json is too big")
        data = json.loads(z.read("theme.json").decode("utf-8-sig"))
        if not isinstance(data, dict) or not isinstance(data.get("widgets"), list):
            raise ValueError("it has no widget list")
        mapping = {}
        for member in [n for n in z.namelist() if MEMBER.match(n)][:MAX_FILES]:
            if z.getinfo(member).file_size > MAX_BYTES:
                continue
            try:
                with Image.open(io.BytesIO(z.read(member))) as pic:
                    if max(pic.size) > MAX_SIDE:
                        continue
                    pic = ImageOps.exif_transpose(pic).convert("RGBA")
            except (OSError, ValueError, Image.DecompressionBombError):
                continue  # not a picture: left out
            name = "pic-" + hashlib.sha1(pic.tobytes()).hexdigest()[:10] + ".png"
            images_dir.mkdir(parents=True, exist_ok=True)
            pic.save(images_dir / name)
            mapping[member] = f"images/{name}"
    for w in data["widgets"]:
        if isinstance(w, dict) and w.get("type") == "image" and str(w.get("src", "")).startswith("images/"):
            w["src"] = mapping.get(w["src"], "")
    return data, mapping
