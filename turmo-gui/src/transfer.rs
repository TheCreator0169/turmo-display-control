//! Things that move in and out of TURMO as files: a settings backup, a theme pack (.zip with its pictures) and the
//! pictures of a theme (wallpaper, built-in backgrounds, picture boxes). No window code here, so it can be tested.
//! Trust nothing in an imported file: only known member names, only PNG pictures, limits on count and size.
use crate::i18n::tr;
use serde_json::Value;
use std::io::{Cursor, Read, Write};
use std::path::Path;

pub const MAX_FILES: usize = 50;
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_SIDE: u32 = 4096;
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The same words the Python app used for a file that cannot be read or written.
pub fn friendly_io(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        PermissionDenied => tr("Windows refused access: the file is in use or protected.").into(),
        NotFound => tr("The file or folder was not found.").into(),
        StorageFull => tr("The disk is full.").into(),
        _ => e.to_string(),
    }
}

/// The same words for an error that only exists as text (the Monitor's error stream, a Windows message).
/// An unknown message stays as it is.
pub fn friendly_text(raw: &str) -> String {
    let l = raw.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["access is denied", "os error 5)", "in use", "busy"]) { tr("The display port is busy. Close the other program that uses it, then try again.").into() }
    else if has(&["timed out", "os error 121", "did not answer"]) { tr("The display did not answer in time.").into() }
    else if has(&["no space left", "disk is full", "os error 112"]) { tr("The disk is full.").into() }
    else if has(&["cannot find the", "os error 2)", "os error 3)"]) { tr("The file or folder was not found.").into() }
    else { raw.trim().to_string() }
}

// ---- settings backup ----

const TEXT_KEYS: [&str; 6] = ["theme", "orientation", "port", "language", "app_theme", "app_mode"];
const NUMBER_KEYS: [&str; 2] = ["refresh_ms", "font_scale"];
const OTHER_KEYS: [&str; 10] = ["brightness", "color_correction", "color_gain", "units", "compact", "smooth_pages", "logging_enabled", "close_to_tray", "quick_panel", "widgets"];

/// Ok when `text` is a JSON object with at least one setting TURMO knows and none of the known ones has a wrong kind of value.
pub fn check_settings(text: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| tr("The file is not valid.").to_string())?;
    let Some(o) = v.as_object() else { return Err(tr("The file is not valid.").into()) };
    let known = |k: &String| TEXT_KEYS.contains(&k.as_str()) || NUMBER_KEYS.contains(&k.as_str()) || OTHER_KEYS.contains(&k.as_str());
    if !o.keys().any(known) { return Err(tr("The file is not valid.").into()); }
    for (k, val) in o {
        let ok = if k == "theme" { val.as_str().is_some_and(|s| !s.contains(['/', '\\', ':']) && !s.contains("..")) }
            else if TEXT_KEYS.contains(&k.as_str()) { val.is_string() }
            else if NUMBER_KEYS.contains(&k.as_str()) { val.as_f64().is_some_and(|f| f.is_finite() && f.abs() < 1e9) }
            else if k == "brightness" { val.as_f64().is_some_and(|f| f.is_finite() && f.abs() < 1e9) || val.as_str().is_some_and(|s| s.trim().parse::<i64>().is_ok()) }
            else if k == "units" || k == "color_gain" { val.is_object() || val.is_array() }
            else { true };
        if !ok { return Err(tr("The file is not valid.").into()); }
    }
    Ok(v)
}

pub fn export_settings(settings: &Path, dest: &Path) -> Result<(), String> {
    std::fs::copy(settings, dest).map(|_| ()).map_err(|e| friendly_io(&e))
}

/// Replaces `settings` by the file at `src` (checked first), keeping the old one as `settings.json.bak`; whole file or nothing.
pub fn import_settings(src: &Path, settings: &Path) -> Result<(), String> {
    let text = std::fs::read(src).map_err(|e| friendly_io(&e))?;
    let text = String::from_utf8(text).map_err(|_| tr("The file is not valid.").to_string())?;
    check_settings(&text)?;
    if settings.is_file() {
        let bak = settings.with_extension("json.bak");
        if bak.is_file() { let _ = std::fs::rename(&bak, settings.with_extension("json.bak1")); } // two generations: a second import keeps the first backup
        std::fs::copy(settings, bak).map_err(|e| friendly_io(&e))?;
    }
    let swap = settings.with_extension("json.new");
    std::fs::write(&swap, text).and_then(|_| std::fs::rename(&swap, settings)).map_err(|e| friendly_io(&e))
}

// ---- pictures ----

pub struct Picture { pub w: u32, pub h: u32, pub rgba: Vec<u8> }

/// Reads a PNG (any colour type) into RGBA, refusing a side over MAX_SIDE before the pixels are allocated.
pub fn decode_png(bytes: &[u8]) -> Result<Picture, String> {
    let bad = || tr("The file is not valid.").to_string();
    if bytes.len() < 8 || bytes[..8] != PNG_MAGIC { return Err(bad()); }
    let mut dec = png::Decoder::new(Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut rd = dec.read_info().map_err(|_| bad())?;
    let (w, h) = (rd.info().width, rd.info().height);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE { return Err(bad()); }
    let mut buf = vec![0; rd.output_buffer_size().ok_or_else(bad)?];
    let info = rd.next_frame(&mut buf).map_err(|_| bad())?;
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return Err(bad()),
    };
    Ok(Picture { w, h, rgba })
}

pub fn encode_png(p: &Picture) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, p.w, p.h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&p.rgba).map_err(|e| e.to_string())?;
    wr.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Bilinear copy of the source rectangle `(x, y, w, h)` (in source pixels, may be fractional) into a `dw` x `dh` picture.
pub fn resample(src: &Picture, rect: (f32, f32, f32, f32), dw: u32, dh: u32) -> Picture {
    let (rx, ry, rw, rh) = rect;
    let mut rgba = Vec::with_capacity((dw * dh * 4) as usize);
    let at = |x: i64, y: i64, c: usize| src.rgba[((y.clamp(0, src.h as i64 - 1) as usize * src.w as usize) + x.clamp(0, src.w as i64 - 1) as usize) * 4 + c] as f32;
    for y in 0..dh {
        let sy = ry + (y as f32 + 0.5) * rh / dh as f32 - 0.5;
        let (y0, fy) = (sy.floor(), sy - sy.floor());
        for x in 0..dw {
            let sx = rx + (x as f32 + 0.5) * rw / dw as f32 - 0.5;
            let (x0, fx) = (sx.floor(), sx - sx.floor());
            for c in 0..4 {
                let (a, b) = (at(x0 as i64, y0 as i64, c), at(x0 as i64 + 1, y0 as i64, c));
                let (d, e) = (at(x0 as i64, y0 as i64 + 1, c), at(x0 as i64 + 1, y0 as i64 + 1, c));
                let v = (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (d * (1.0 - fx) + e * fx) * fy;
                rgba.push(v.round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    Picture { w: dw, h: dh, rgba }
}

/// Zoomed until it fills `tw` x `th` and cut in the middle, never stretched.
pub fn cover(src: &Picture, tw: u32, th: u32) -> Picture {
    let s = (tw as f32 / src.w as f32).max(th as f32 / src.h as f32);
    let (cw, ch) = (tw as f32 / s, th as f32 / s);
    resample(src, ((src.w as f32 - cw) / 2.0, (src.h as f32 - ch) / 2.0, cw, ch), tw, th)
}

/// At most `max` pixels on the longest side, whole picture kept.
pub fn shrink(src: Picture, max: u32) -> Picture {
    let long = src.w.max(src.h);
    if long <= max { return src; }
    let s = max as f32 / long as f32;
    let (w, h) = (((src.w as f32 * s).round() as u32).max(1), ((src.h as f32 * s).round() as u32).max(1));
    resample(&src, (0.0, 0.0, src.w as f32, src.h as f32), w, h)
}

/// FNV-1a over the pixels: the same picture gets the same file name, "pic-<hash>.png".
pub fn picture_name(p: &Picture) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in &p.rgba { h = (h ^ *b as u64).wrapping_mul(0x100000001b3); }
    format!("pic-{:010x}.png", h & 0xff_ffff_ffff)
}

/// Saves the picture as `<theme folder>/images/pic-<hash>.png` (a new PNG, no metadata) and returns "images/pic-<hash>.png".
pub fn store_picture(theme_dir: &Path, p: &Picture) -> Result<String, String> {
    let name = picture_name(p);
    let dir = theme_dir.join("images");
    std::fs::create_dir_all(&dir).map_err(|e| friendly_io(&e))?;
    std::fs::write(dir.join(&name), encode_png(p)?).map_err(|e| friendly_io(&e))?;
    Ok(format!("images/{name}"))
}

/// Deletes the `pic-*.png` files of `theme_dir/images` that no widget of `doc` uses any more (a picture that was replaced or
/// whose widget was deleted). Only files this editor made (`pic-` + hash); a picture that came with the theme is never touched.
pub fn prune_pictures(theme_dir: &Path, doc: &Value) {
    // every image src as written (even an odd name from a hand-edited theme), compared without case: Windows files are
    let used: Vec<String> = doc["widgets"].as_array().into_iter().flatten().filter(|w| w["type"] == "image").filter_map(|w| w["src"].as_str())
        .map(|s| s.strip_prefix("images/").unwrap_or(s).to_lowercase()).collect();
    let Ok(rd) = std::fs::read_dir(theme_dir.join("images")) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("pic-") && name.ends_with(".png") && !used.contains(&name.to_lowercase()) { let _ = std::fs::remove_file(e.path()); }
    }
}

/// A picture file chosen by the user: only PNG for now (the Monitor draws PNG).
pub fn read_picture_file(path: &Path) -> Result<Picture, String> {
    let meta = std::fs::metadata(path).map_err(|e| friendly_io(&e))?;
    if meta.len() > MAX_BYTES { return Err(tr("The file is not valid.").into()); }
    decode_png(&std::fs::read(path).map_err(|e| friendly_io(&e))?)
}

// ---- built-in backgrounds (the six of v0.3.9, drawn here: nothing to bundle) ----

pub const BACKGROUNDS: [&str; 6] = ["Midnight", "Aurora", "Grid", "Carbon", "Glow", "Dots"];

fn gradient(w: u32, h: u32, top: [f32; 3], bottom: [f32; 3], diagonal: bool) -> Vec<[f32; 3]> {
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let ty = y as f32 / (h - 1).max(1) as f32;
        for x in 0..w {
            let t = if diagonal { (ty + x as f32 / (w - 1).max(1) as f32) / 2.0 } else { ty };
            px.push([0, 1, 2].map(|c| top[c] + (bottom[c] - top[c]) * t));
        }
    }
    px
}

fn add_glow(px: &mut [[f32; 3]], w: u32, centre: (f32, f32), radius: f32, colour: [f32; 3], strength: f32) {
    let sigma = radius * 0.55; // a soft disc: the blurred ellipse of the Python version
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32 - centre.0, (i as u32 / w) as f32 - centre.1);
        let a = strength * 0.87 * (-(x * x + y * y) / (2.0 * sigma * sigma)).exp();
        for c in 0..3 { p[c] += (colour[c] - p[c]) * a; }
    }
}

/// An opaque RGBA picture of exactly `w` x `h`; None for a name that is not in BACKGROUNDS.
pub fn background(name: &str, w: u32, h: u32) -> Option<Picture> {
    let big = w.max(h) as f32;
    let px: Vec<[f32; 3]> = match name {
        "Midnight" => gradient(w, h, [12.0, 20.0, 52.0], [2.0, 3.0, 10.0], false),
        "Aurora" => {
            let mut p = gradient(w, h, [27.0, 11.0, 58.0], [5.0, 59.0, 70.0], true);
            add_glow(&mut p, w, (w as f32 * 0.75, h as f32 * 0.2), big * 0.35, [34.0, 211.0, 238.0], 0.35);
            p
        }
        "Glow" => {
            let mut p = vec![[5.0, 6.0, 13.0]; (w * h) as usize];
            add_glow(&mut p, w, (w as f32 / 2.0, h as f32 * 0.3), big * 0.45, [109.0, 40.0, 217.0], 0.55);
            p
        }
        "Grid" | "Carbon" | "Dots" => {
            let base = if name == "Carbon" { [11.0, 11.0, 14.0] } else { [7.0, 11.0, 20.0] };
            let mut p = vec![base; (w * h) as usize];
            for y in 0..h {
                for x in 0..w {
                    let ink = match name {
                        "Grid" => (x % 20 == 0 || y % 20 == 0).then_some([18.0, 48.0, 74.0]),
                        "Carbon" => ((x + h - y) % 6 < 2).then_some([21.0, 21.0, 27.0]),
                        _ => { let (dx, dy) = ((x + 8) % 16, (y + 8) % 16); ((dx <= 1 || dx == 15) && (dy <= 1 || dy == 15)).then_some([29.0, 42.0, 68.0]) }
                    };
                    if let Some(c) = ink { p[(y * w + x) as usize] = c; }
                }
            }
            p
        }
        _ => return None,
    };
    Some(Picture { w, h, rgba: px.iter().flat_map(|p| [p[0].round() as u8, p[1].round() as u8, p[2].round() as u8, 255]).collect() })
}

// ---- theme pack ----

/// `images/<name>.png` or `<name>.png`: a plain name, no folders beyond images/, no "..".
pub fn is_picture_name(n: &str) -> bool {
    let plain = n.strip_prefix("images/").unwrap_or(n);
    let stem = plain.strip_suffix(".png").or_else(|| plain.strip_suffix(".PNG"));
    stem.is_some_and(|s| (1..=76).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && !s.starts_with('.'))
}

/// The pictures the widgets of a theme point at (`src`), as they are written in the theme.
pub fn used_pictures(widgets: &[Value]) -> Vec<String> {
    let mut v: Vec<String> = widgets.iter().filter(|w| w["type"] == "image").filter_map(|w| w["src"].as_str()).filter(|s| is_picture_name(s)).map(String::from).collect();
    v.sort();
    v.dedup();
    v
}

/// Writes `theme.json` (the document, widgets included) and the pictures of `folder` it uses. Returns how many pictures.
pub fn pack(zip_path: &Path, doc: &Value, folder: &Path) -> Result<usize, String> {
    let file = std::fs::File::create(zip_path).map_err(|e| friendly_io(&e))?;
    let mut z = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let io = |e: std::io::Error| friendly_io(&e);
    let zerr = |e: zip::result::ZipError| e.to_string();
    z.start_file("theme.json", opt).map_err(zerr)?;
    z.write_all(serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?.as_bytes()).map_err(io)?;
    let mut n = 0;
    for rel in used_pictures(doc["widgets"].as_array().map_or(&[], |v| v)) {
        let Ok(bytes) = std::fs::read(folder.join(&rel)) else { continue };
        z.start_file(rel, opt).map_err(zerr)?;
        z.write_all(&bytes).map_err(io)?;
        n += 1;
    }
    z.finish().map_err(zerr)?;
    Ok(n)
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let f = std::fs::File::open(path).map_err(|e| friendly_io(&e))?;
    zip::ZipArchive::new(f).map_err(|_| tr("The file is not valid.").to_string())
}

fn picture_members(z: &zip::ZipArchive<std::fs::File>) -> Vec<String> {
    z.file_names().filter_map(|n| n.ok()).filter(|n| is_picture_name(n)).map(|n| n.into_owned()).collect()
}

fn read_member(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Vec<u8>, String> {
    let mut m = z.by_name(name).map_err(|_| tr("The file is not valid.").to_string())?;
    if m.size() > MAX_BYTES { return Err(tr("The file is not valid.").into()); }
    let mut buf = Vec::new();
    m.by_ref().take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|_| tr("The file is not valid.").to_string())?;
    if buf.len() as u64 > MAX_BYTES { return Err(tr("The file is not valid.").into()); }
    Ok(buf)
}

/// Reads a pack made by `pack`. Returns the theme document and how many pictures were kept; each picture is opened,
/// checked and saved again as a new PNG in `theme_dir/images`, and the widgets that use it are pointed at the new name.
/// A widget whose picture is missing or refused gets an empty `src`. `theme_dir` is None when the theme is not saved yet.
/// (theme, pictures imported, pictures that could not be imported).
pub fn unpack(zip_path: &Path, theme_dir: Option<&Path>) -> Result<(Value, usize, usize), String> {
    let mut z = open_zip(zip_path)?;
    let raw = read_member(&mut z, "theme.json")?;
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&raw);
    let mut doc: Value = serde_json::from_slice(raw).map_err(|_| tr("The file is not valid.").to_string())?;
    if !doc.is_object() || !doc["widgets"].is_array() { return Err(tr("The file is not valid.").into()); }
    // only the pictures that a widget the editor can change points at; those of locked widgets stay with the theme
    let editable: Vec<Value> = doc["widgets"].as_array().into_iter().flatten().filter(|w| w["locked"] != true).cloned().collect();
    let wanted = used_pictures(&editable);
    let names: Vec<String> = picture_members(&z).into_iter().filter(|n| wanted.contains(n)).take(MAX_FILES).collect();
    let mut mapping = std::collections::HashMap::new();
    if let Some(dir) = theme_dir {
        for name in names {
            let Ok(bytes) = read_member(&mut z, &name) else { continue };
            let Ok(pic) = decode_png(&bytes) else { continue };
            if let Ok(new) = store_picture(dir, &pic) { mapping.insert(name, new); }
        }
    } else if !names.is_empty() { return Err(tr("Save the theme first, then import a theme with pictures.").into()); }
    for w in doc["widgets"].as_array_mut().into_iter().flatten() {
        if w["type"] == "image" {
            let old = w["src"].as_str().unwrap_or("").to_string(); // a name that is not a plain picture name maps to nothing: ""
            w["src"] = Value::String(mapping.get(&old).cloned().unwrap_or_default());
        }
    }
    Ok((doc, mapping.len(), wanted.len().saturating_sub(mapping.len())))
}

/// A JSON theme (an exported file or a `theme.json`).
pub fn read_theme_json(path: &Path) -> Result<Value, String> {
    let meta = std::fs::metadata(path).map_err(|e| friendly_io(&e))?;
    if meta.len() > MAX_BYTES { return Err(tr("The file is not valid.").into()); }
    let text = std::fs::read_to_string(path).map_err(|e| friendly_io(&e))?;
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| tr("The file is not valid.").to_string())?;
    if !doc.is_object() || !doc["widgets"].is_array() { return Err(tr("The file is not valid.").into()); }
    Ok(doc)
}

/// A path in the temp folder that does not exist yet (for staging; the caller creates and removes it).
pub fn temp_dir_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("{tag}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())))
}

#[cfg(test)]
pub fn temp_name(tag: &str) -> std::path::PathBuf { std::env::temp_dir().join(format!("turmo-test-{}-{}-{tag}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()))) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmp(tag: &str) -> std::path::PathBuf { let d = temp_name(tag); std::fs::create_dir_all(&d).unwrap(); d }
    fn pic(w: u32, h: u32, v: u8) -> Picture { Picture { w, h, rgba: (0..w * h).flat_map(|i| [v, (i % 251) as u8, 7, 255]).collect() } }

    #[test]
    fn prune_removes_only_our_unused_pictures() {
        let d = tmp("prune");
        let keep = store_picture(&d, &pic(3, 3, 1)).unwrap();
        let drop_ = store_picture(&d, &pic(3, 3, 2)).unwrap();
        std::fs::write(d.join("images").join("shipped.png"), b"x").unwrap(); // not ours: no pic- prefix
        prune_pictures(&d, &json!({"widgets": [{"type": "image", "src": keep}, {"type": "text", "src": drop_}]}));
        assert!(d.join(&keep).is_file() && !d.join(&drop_).exists() && d.join("images").join("shipped.png").is_file());
        // a hand-edited name with a capital letter still names the same Windows file: kept
        std::fs::write(d.join("images").join("pic-ab12.png"), b"x").unwrap();
        prune_pictures(&d, &json!({"widgets": [{"type": "image", "src": "images/PIC-ab12.png"}, {"type": "image", "src": keep}]}));
        assert!(d.join("images").join("pic-ab12.png").is_file());
        prune_pictures(&d.join("nowhere"), &json!({})); // no folder, no widgets: nothing happens
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn error_texts_are_put_in_plain_words() {
        for raw in ["Access is denied. (os error 5)", "The port is busy", "device in use"] { assert_eq!(friendly_text(raw), tr("The display port is busy. Close the other program that uses it, then try again."), "{raw}"); }
        assert_eq!(friendly_text("operation timed out"), tr("The display did not answer in time."));
        assert_eq!(friendly_text("There is not enough space: disk is full"), tr("The disk is full."));
        assert_eq!(friendly_text("The system cannot find the file specified. (os error 2)"), tr("The file or folder was not found."));
        assert_eq!(friendly_text(" something odd \n"), "something odd");
    }

    #[test]
    fn settings_check_accepts_real_files_and_refuses_the_rest() {
        assert!(check_settings(r#"{"theme":"x","refresh_ms":1000,"brightness":50}"#).is_ok());
        assert!(check_settings("\u{feff}{\"port\":\"COM4\"}").is_ok());
        assert!(check_settings("[1,2]").is_err());
        assert!(check_settings("{}").is_err());
        assert!(check_settings(r#"{"foo":1}"#).is_err());
        assert!(check_settings(r#"{"theme":5}"#).is_err());
        assert!(check_settings(r#"{"refresh_ms":"fast"}"#).is_err());
        assert!(check_settings("not json").is_err());
    }

    #[test]
    fn import_keeps_a_backup_and_never_touches_the_file_on_a_bad_input() {
        let d = tmp("imp");
        let (cur, new, bad) = (d.join("settings.json"), d.join("in.json"), d.join("bad.json"));
        std::fs::write(&cur, r#"{"theme":"old"}"#).unwrap();
        std::fs::write(&new, r#"{"theme":"new"}"#).unwrap();
        std::fs::write(&bad, "oops").unwrap();
        assert!(import_settings(&bad, &cur).is_err());
        assert_eq!(std::fs::read_to_string(&cur).unwrap(), r#"{"theme":"old"}"#);
        import_settings(&new, &cur).unwrap();
        assert_eq!(std::fs::read_to_string(&cur).unwrap(), r#"{"theme":"new"}"#);
        assert_eq!(std::fs::read_to_string(d.join("settings.json.bak")).unwrap(), r#"{"theme":"old"}"#);
        std::fs::write(&new, r#"{"theme":"newer"}"#).unwrap();
        import_settings(&new, &cur).unwrap(); // a second import must not lose the first backup
        assert_eq!(std::fs::read_to_string(d.join("settings.json.bak")).unwrap(), r#"{"theme":"new"}"#);
        assert_eq!(std::fs::read_to_string(d.join("settings.json.bak1")).unwrap(), r#"{"theme":"old"}"#);
        assert!(check_settings(r#"{"theme":"..\\x"}"#).is_err() && check_settings(r#"{"theme":"a/b"}"#).is_err() && check_settings(r#"{"theme":"C:x"}"#).is_err());
        let out = d.join("out.json");
        export_settings(&cur, &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), std::fs::read(&cur).unwrap());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn picture_names_refuse_paths() {
        assert!(is_picture_name("images/pic-1.png") && is_picture_name("bg.png"));
        for n in ["../x.png", "images/../x.png", "a/b.png", "images/a/b.png", ".png", ".hid.png", "x.jpg", "x.png/", "C:/x.png"] { assert!(!is_picture_name(n), "{n}"); }
    }

    #[test]
    fn png_round_trip_and_size_limit() {
        let p = pic(5, 3, 40);
        let back = decode_png(&encode_png(&p).unwrap()).unwrap();
        assert_eq!((back.w, back.h, back.rgba), (5, 3, p.rgba));
        assert!(decode_png(b"GIF89a...").is_err());
        assert!(decode_png(&encode_png(&pic(MAX_SIDE + 1, 1, 0)).unwrap()).is_err());
    }

    #[test]
    fn cover_fills_the_target_without_stretching() {
        let c = cover(&pic(200, 100, 10), 320, 480);
        assert_eq!((c.w, c.h, c.rgba.len()), (320, 480, 320 * 480 * 4));
        let s = shrink(pic(1000, 500, 1), 320);
        assert_eq!((s.w, s.h), (320, 160));
        assert_eq!(shrink(pic(10, 10, 1), 320).w, 10);
    }

    #[test]
    fn six_backgrounds_in_both_sizes_and_nothing_else() {
        for n in BACKGROUNDS { for (w, h) in [(320, 480), (480, 320)] {
            let b = background(n, w, h).unwrap();
            assert_eq!((b.w, b.h, b.rgba.len() as u32), (w, h, w * h * 4), "{n}");
            assert!(b.rgba.chunks(4).all(|p| p[3] == 255));
        } }
        assert!(background("Nope", 10, 10).is_none());
    }

    #[test]
    fn a_pack_round_trips_with_its_pictures_and_renames_them() {
        let d = tmp("pack");
        let src = d.join("src");
        std::fs::create_dir_all(src.join("images")).unwrap();
        std::fs::write(src.join("images/a.png"), encode_png(&pic(4, 4, 90)).unwrap()).unwrap();
        let doc = json!({"name":"t","widgets":[{"id":"w","type":"image","src":"images/a.png"},{"id":"m","type":"image","src":"images/missing.png"},{"id":"x","type":"text"}]});
        let z = d.join("t.zip");
        assert_eq!(pack(&z, &doc, &src).unwrap(), 1);
        assert!(unpack(&z, None).is_err()); // pictures need a folder
        let dest = d.join("dest");
        let (out, n, lost) = unpack(&z, Some(&dest)).unwrap();
        assert_eq!((n, lost), (1, 1)); // images/missing.png is not in the pack
        let new = out["widgets"][0]["src"].as_str().unwrap();
        assert!(new.starts_with("images/pic-") && dest.join(new).is_file());
        assert_eq!(out["widgets"][1]["src"], "");
        assert_eq!(out["widgets"][2]["type"], "text");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_pack_without_pictures_needs_no_folder_and_a_hostile_one_is_ignored() {
        let d = tmp("hostile");
        let z = d.join("h.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("theme.json", o).unwrap();
            w.write_all(br#"{"widgets":[{"type":"image","src":"images/../../evil.png"}]}"#).unwrap();
            w.start_file("../evil.png", o).unwrap();
            w.write_all(&encode_png(&pic(2, 2, 1)).unwrap()).unwrap();
            w.start_file("images/fake.png", o).unwrap();
            w.write_all(b"not a png").unwrap();
            w.finish().unwrap();
        }
        let dest = d.join("dest");
        let (out, n, _) = unpack(&z, Some(&dest)).unwrap();
        assert_eq!(n, 0);
        assert!(!d.join("evil.png").exists() && !dest.join("evil.png").exists());
        assert_eq!(out["widgets"][0]["src"], ""); // not a plain picture name: dropped, never opened
        let _ = std::fs::remove_dir_all(d);
    }
}