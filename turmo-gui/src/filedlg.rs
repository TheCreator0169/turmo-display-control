//! Windows "Open" and "Save as" boxes (comdlg32), straight Win32 like `tray.rs`: no crate. Both block until the box is
//! closed and return None on Cancel.
use std::path::PathBuf;

#[repr(C)]
struct OpenFileName {
    size: u32, owner: isize, instance: isize, filter: *const u16, custom_filter: *mut u16, max_custom: u32, filter_index: u32,
    file: *mut u16, max_file: u32, file_title: *mut u16, max_title: u32, initial_dir: *const u16, title: *const u16,
    flags: u32, file_offset: u16, file_ext: u16, def_ext: *const u16, cust_data: isize, hook: isize, template: *const u16,
    reserved: *mut u8, reserved2: u32, flags_ex: u32,
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetOpenFileNameW(o: *mut OpenFileName) -> i32;
    fn GetSaveFileNameW(o: *mut OpenFileName) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" { fn GetActiveWindow() -> isize; }

const OFN_OVERWRITEPROMPT: u32 = 0x2;
const OFN_NOCHANGEDIR: u32 = 0x8;
const OFN_HIDEREADONLY: u32 = 0x4;
const OFN_PATHMUSTEXIST: u32 = 0x800;
const OFN_FILEMUSTEXIST: u32 = 0x1000;
const OFN_EXPLORER: u32 = 0x80000;

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// "Name\0*.ext\0Name2\0*.ext2\0\0": the box's filter list; `("Theme files", "*.zip;*.json")`.
fn filter_list(filters: &[(&str, &str)]) -> Vec<u16> {
    let mut v = Vec::new();
    for (name, pattern) in filters { v.extend(name.encode_utf16()); v.push(0); v.extend(pattern.encode_utf16()); v.push(0); }
    v.push(0);
    v
}

fn run(save: bool, title: &str, filters: &[(&str, &str)], start_name: &str, def_ext: &str) -> Option<PathBuf> {
    let (title, filter, ext) = (wide(title), filter_list(filters), wide(def_ext));
    let mut buf = vec![0u16; 1024];
    for (i, c) in start_name.encode_utf16().take(buf.len() - 1).enumerate() { buf[i] = c; }
    let mut o = OpenFileName {
        size: size_of::<OpenFileName>() as u32, owner: unsafe { GetActiveWindow() }, instance: 0, filter: filter.as_ptr(),
        custom_filter: std::ptr::null_mut(), max_custom: 0, filter_index: 1, file: buf.as_mut_ptr(), max_file: buf.len() as u32,
        file_title: std::ptr::null_mut(), max_title: 0, initial_dir: std::ptr::null(), title: title.as_ptr(),
        flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        file_offset: 0, file_ext: 0, def_ext: if def_ext.is_empty() { std::ptr::null() } else { ext.as_ptr() }, cust_data: 0, hook: 0,
        template: std::ptr::null(), reserved: std::ptr::null_mut(), reserved2: 0, flags_ex: 0,
    };
    let ok = unsafe { if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } };
    if ok == 0 { return None; }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
}

pub fn open(title: &str, filters: &[(&str, &str)]) -> Option<PathBuf> { run(false, title, filters, "", "") }

/// `def_ext` ("json", no dot) is added when the user types a name without one.
pub fn save(title: &str, filters: &[(&str, &str)], start_name: &str, def_ext: &str) -> Option<PathBuf> { run(true, title, filters, start_name, def_ext) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_list_is_double_nul_terminated() {
        let v = filter_list(&[("A", "*.a"), ("B", "*.b;*.c")]);
        assert_eq!(String::from_utf16_lossy(&v), "A\0*.a\0B\0*.b;*.c\0\0");
    }

    #[test]
    fn struct_matches_the_win32_size() {
        // OPENFILENAMEW is 152 bytes on 64-bit Windows (136 on 32-bit): a wrong field order would change it
        assert_eq!(size_of::<OpenFileName>(), if cfg!(target_pointer_width = "64") { 152 } else { 136 });
    }
}
