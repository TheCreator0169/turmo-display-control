//! "Start with Windows": HKCU Run value TURMO = "<this exe>" --startup. Same value as the Python GUI, so only one
//! copy starts at sign-in. Current user only: no admin rights, nothing outside HKCU.
use std::ffi::c_void;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const VALUE: &str = "TURMO";
const HKCU: isize = 0x8000_0001u32 as i32 as isize;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegCreateKeyExW(key: isize, sub: *const u16, res: u32, class: *const u16, opts: u32, sam: u32, sa: *const c_void, out: *mut isize, disp: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, res: u32, ty: u32, data: *const u8, len: u32) -> i32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    fn RegCloseKey(key: isize) -> i32;
    fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut u16, len: *mut u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// What this copy would register.
pub fn command() -> Option<String> {
    std::env::current_exe().ok().map(|p| format!("\"{}\" --startup", p.display()))
}

pub fn current() -> Option<String> { current_in(VALUE) }
pub fn set(on: bool) -> Result<(), String> {
    let cmd = if on { Some(command().ok_or("cannot find this program's path")?) } else { None };
    set_in(VALUE, cmd.as_deref())
}

fn current_in(name: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKCU, wide(RUN).as_ptr(), wide(name).as_ptr(), 0x2 /* REG_SZ */, std::ptr::null_mut(), buf.as_mut_ptr(), &mut len) };
    (r == 0).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

/// Some(cmd) writes the value, None removes it (removing a missing value is fine).
fn set_in(name: &str, cmd: Option<&str>) -> Result<(), String> { put(RUN, name, cmd) }

fn put(subkey: &str, name: &str, cmd: Option<&str>) -> Result<(), String> {
    unsafe {
        let mut key = 0isize;
        let r = RegCreateKeyExW(HKCU, wide(subkey).as_ptr(), 0, std::ptr::null(), 0, 0x2001F /* KEY_ALL_ACCESS */, std::ptr::null(), &mut key, std::ptr::null_mut());
        if r != 0 { return Err(format!("cannot open the registry key {subkey} (error {r})")); }
        let r = match cmd {
            Some(c) => { let w = wide(c); RegSetValueExW(key, wide(name).as_ptr(), 0, 1, w.as_ptr() as *const u8, (w.len() * 2) as u32) }
            None => match RegDeleteValueW(key, wide(name).as_ptr()) { 2 => 0, e => e }, // 2 = not found
        };
        RegCloseKey(key);
        if r == 0 { Ok(()) } else { Err(format!("registry write failed (error {r})")) }
    }
}

/// Windows labels the tray notifications with the exe name ("turmo-gui.exe") unless the process has an application id with a
/// display name. This names it for this process; the installer writes the same key (and removes it on uninstall).
pub const APP_ID: &str = "TURMO.DisplayControl";
pub fn register_app_name() {
    unsafe extern "system" { fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32; }
    let key = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
    let _ = put(&key, "DisplayName", Some("TURMO Display Control"));
    // the logo of the notification: the picture the installer puts beside the exe
    if let Some(logo) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("turmo-logo.png"))).filter(|p| p.is_file()) {
        let _ = put(&key, "IconUri", logo.to_str());
    }
    unsafe { SetCurrentProcessExplicitAppUserModelID(wide(APP_ID).as_ptr()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_remove_uses_only_the_given_value() {
        let name = format!("TURMO-test-{}", std::process::id());
        let before = current();
        assert_eq!(current_in(&name), None);
        set_in(&name, Some(r#""C:\a b\x.exe" --startup"#)).unwrap();
        assert_eq!(current_in(&name).as_deref(), Some(r#""C:\a b\x.exe" --startup"#));
        set_in(&name, None).unwrap();
        assert_eq!(current_in(&name), None);
        set_in(&name, None).unwrap(); // already gone: not an error
        assert_eq!(current(), before); // the real TURMO entry was never touched
    }

    #[test]
    fn command_quotes_the_path_and_adds_the_flag() {
        let c = command().unwrap();
        assert!(c.starts_with('"') && c.ends_with("\" --startup"));
    }
}
