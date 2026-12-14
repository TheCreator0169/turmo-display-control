//! TURMO CPU temperature helper (elevated), Rust port of cpu_temp_helper.py.
//! Serves one line of JSON on 127.0.0.1:18234 after a "GET\n". Read-only, loopback only, no auth.
//! The reading comes from the PawnIO driver (IntelMSR module, embedded), not from .NET / LibreHardwareMonitor.
#![windows_subsystem = "windows"] // started by Task Scheduler at sign-in: no console window; --selftest output works when redirected
use serde_json::json;
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{SocketAddrV4, TcpListener};
use std::os::windows::io::FromRawSocket;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HOST: [u8; 4] = [127, 0, 0, 1];
const INTEL_MSR: &[u8] = include_bytes!("../modules/IntelMSR.bin");

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetCurrentThread() -> *mut c_void;
    fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize;
}
#[link(name = "shell32")]
unsafe extern "system" { fn IsUserAnAdmin() -> i32; }
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut u16, len: *mut u32) -> i32;
}
#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAStartup(version: u16, data: *mut [u8; 512]) -> i32;
    fn socket(af: i32, ty: i32, proto: i32) -> usize;
    fn setsockopt(s: usize, level: i32, name: i32, val: *const u8, len: i32) -> i32;
    fn bind(s: usize, addr: *const u8, len: i32) -> i32;
    fn listen(s: usize, backlog: i32) -> i32;
    fn closesocket(s: usize) -> i32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn log(msg: &str) {
    eprintln!("{msg}");
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    if let Some(d) = dir && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("helper.log")) {
        let _ = writeln!(f, "{} {msg}", now_hms());
    }
}

fn now_hms() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) % 86400;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) // UTC; only for the log
}

fn now_ts() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }

fn elevated() -> bool { unsafe { IsUserAnAdmin() != 0 } }

/// %ProgramFiles% from HKLM (the user's environment is not trusted by an elevated program).
fn program_files() -> Option<String> {
    let mut buf = [0u16; 260];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(0x80000002u32 as isize, wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion").as_ptr(), wide("ProgramFilesDir").as_ptr(),
            0x2, std::ptr::null_mut(), buf.as_mut_ptr(), &mut len)
    };
    (r == 0).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

// ---------------------------------------------------------------- PawnIO

type OpenFn = unsafe extern "system" fn(*mut *mut c_void) -> i32;
type LoadFn = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
type ExecFn = unsafe extern "system" fn(*mut c_void, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type CloseFn = unsafe extern "system" fn(*mut c_void) -> i32;

struct Pawn { h: *mut c_void, exec: ExecFn, close: CloseFn }
unsafe impl Send for Pawn {}

impl Pawn {
    fn open(blob: &[u8]) -> Result<Pawn, String> {
        let dll = format!(r"{}\PawnIO\PawnIOLib.dll", program_files().ok_or("ProgramFilesDir missing")?);
        unsafe {
            let m = LoadLibraryExW(wide(&dll).as_ptr(), std::ptr::null_mut(), 0x900); // dll folder + System32 only
            if m.is_null() { return Err(format!("cannot load {dll}")); }
            let get = |n: &[u8]| { let p = GetProcAddress(m, n.as_ptr()); if p.is_null() { Err(format!("missing export {}", String::from_utf8_lossy(&n[..n.len() - 1]))) } else { Ok(p) } };
            let open: OpenFn = std::mem::transmute(get(b"pawnio_open\0")?);
            let load: LoadFn = std::mem::transmute(get(b"pawnio_load\0")?);
            let exec: ExecFn = std::mem::transmute(get(b"pawnio_execute\0")?);
            let close: CloseFn = std::mem::transmute(get(b"pawnio_close\0")?);
            let mut h = std::ptr::null_mut();
            let r = open(&mut h);
            if r < 0 { return Err(format!("pawnio_open failed: 0x{:08X}", r as u32)); }
            let r = load(h, blob.as_ptr(), blob.len());
            if r < 0 { close(h); return Err(format!("pawnio_load failed: 0x{:08X}", r as u32)); }
            Ok(Pawn { h, exec, close })
        }
    }
    fn call(&self, name: &str, input: &[u64]) -> Result<u64, i32> {
        let n = format!("{name}\0");
        let (mut out, mut got) = ([0u64; 1], 0usize);
        let r = unsafe { (self.exec)(self.h, n.as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), 1, &mut got) };
        if r < 0 { Err(r) } else { Ok(out[0]) }
    }
    fn msr(&self, reg: u32) -> Option<u64> { self.call("ioctl_read_msr", &[reg as u64]).ok() }
}
impl Drop for Pawn { fn drop(&mut self) { unsafe { (self.close)(self.h); } } }

// ---------------------------------------------------------------- CPU

fn cpuid(leaf: u32) -> core::arch::x86_64::CpuidResult { core::arch::x86_64::__cpuid(leaf) }

fn vendor() -> String {
    let r = cpuid(0);
    [r.ebx, r.edx, r.ecx].iter().flat_map(|v| v.to_le_bytes()).map(|b| b as char).collect()
}

/// Brand string cleaned like LibreHardwareMonitor ("Genuine Intel(R) CPU 0000 @ 3.10GHz" -> "Genuine Intel 0000").
fn cpu_name() -> String {
    let mut raw = Vec::new();
    for leaf in 0x8000_0002..=0x8000_0004u32 {
        let r = cpuid(leaf);
        for v in [r.eax, r.ebx, r.ecx, r.edx] { raw.extend(v.to_le_bytes()); }
    }
    let s = String::from_utf8_lossy(&raw).trim_matches('\0').to_string();
    let s = s.split('@').next().unwrap_or("");
    let s = ["(R)", "(r)", "(TM)", "(tm)", "CPU"].iter().fold(s.to_string(), |a, m| a.replace(m, ""));
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() { "Unknown CPU".into() } else { s }
}

struct Reading { temp: Option<f64>, sensor: Option<&'static str>, id: Option<&'static str>, selection: &'static str, count: usize }

fn none() -> Reading { Reading { temp: None, sensor: None, id: None, selection: "none", count: 0 } }

fn logical_cpus() -> usize { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(64) }

/// IA32_THERM_STATUS style value: valid flag (bit 31) and degrees below TjMax (bits 16-22).
fn below_tjmax(v: u64) -> Option<f64> { (v >> 31 & 1 == 1).then(|| (v >> 16 & 0x7F) as f64) }

/// Intel: "CPU Package" (MSR 0x1B1) when the CPU has a package sensor, else the hottest core (MSR 0x19C).
fn read_intel(p: &Pawn) -> Reading {
    let tj = p.msr(0x1A2).map(|v| (v >> 16 & 0xFF) as f64).filter(|t| *t > 0.0).unwrap_or(100.0);
    let (ptm, dts) = { let a = cpuid(6).eax; (a >> 6 & 1 == 1, a & 1 == 1) };
    let cores = if dts {
        (0..logical_cpus()).filter_map(|i| unsafe {
            let old = SetThreadAffinityMask(GetCurrentThread(), 1 << i);
            let v = p.msr(0x19C);
            if old != 0 { SetThreadAffinityMask(GetCurrentThread(), old); }
            v
        }).filter_map(below_tjmax).map(|d| tj - d).collect::<Vec<_>>()
    } else { Vec::new() };
    if ptm && let Some(d) = p.msr(0x1B1).and_then(below_tjmax) {
        return Reading { temp: Some(tj - d), sensor: Some("CPU Package"), id: Some("pawnio/intelmsr/package"), selection: "package", count: 1 + cores.len() };
    }
    match cores.iter().cloned().reduce(f64::max) {
        Some(t) => Reading { temp: Some(t), sensor: Some("Core Max"), id: Some("pawnio/intelmsr/core-max"), selection: "max", count: cores.len() },
        None => none(),
    }
}

// ---------------------------------------------------------------- server

#[derive(Clone, Default)]
struct Cache { temp: Option<f64>, name: String, count: usize, sensor: Option<&'static str>, id: Option<&'static str>, selection: &'static str, ts: f64 }

fn listener(port: u16) -> Result<TcpListener, String> {
    unsafe {
        let mut wsa = [0u8; 512];
        WSAStartup(0x0202, &mut wsa);
        let s = socket(2, 1, 6);
        if s == usize::MAX { return Err("socket() failed".into()); }
        let on: u32 = 1;
        setsockopt(s, 0xFFFF, !4u32 as i32 /* SO_EXCLUSIVEADDRUSE = ~SO_REUSEADDR */, &on as *const u32 as *const u8, 4);
        let mut sa = [0u8; 16]; // sockaddr_in
        sa[0] = 2;
        sa[2..4].copy_from_slice(&port.to_be_bytes());
        sa[4..8].copy_from_slice(&HOST);
        if bind(s, sa.as_ptr(), 16) != 0 || listen(s, 5) != 0 { closesocket(s); return Err(format!("port {port} already bound")); }
        Ok(TcpListener::from_raw_socket(s as u64))
    }
}

fn serve(port: u16) -> i32 {
    let is_admin = elevated();
    let name = cpu_name();
    let vendor = vendor();
    if vendor != "GenuineIntel" { log(&format!("CPU vendor {vendor}: only Intel is ported to the Rust helper")); return 1; }
    let pawn = match Pawn::open(INTEL_MSR) { Ok(p) => p, Err(e) => { log(&format!("PawnIO init failed: {e}")); return 1; } };
    log(&format!("startup: elevated={is_admin} pid={} cpu={name:?}", std::process::id()));
    let lst = match listener(port) { Ok(l) => l, Err(e) => { log(&e); return 1; } };
    let cache = Arc::new(Mutex::new(Cache { name: name.clone(), selection: "none", ..Default::default() }));
    let c2 = cache.clone();
    std::thread::spawn(move || {
        let mut last = (None, "");
        loop {
            let r = read_intel(&pawn);
            if (r.sensor, r.selection) != last {
                log(&format!("sensor selected: {:?} selection={} (of {} temperature sensors)", r.sensor.unwrap_or("none"), r.selection, r.count));
                last = (r.sensor, r.selection);
            }
            *c2.lock().unwrap() = Cache { temp: r.temp, name: name.clone(), count: r.count, sensor: r.sensor, id: r.id, selection: r.selection, ts: now_ts() };
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    log(&format!("serving on {}:{port} pid={}", SocketAddrV4::new(HOST.into(), port).ip(), std::process::id()));
    for conn in lst.incoming() {
        let Ok(mut c) = conn else { continue };
        let _ = c.set_read_timeout(Some(Duration::from_millis(200))); // a silent client must not stall the loop: a real one sends GET at once
        let mut buf = [0u8; 64];
        if let Ok(n) = c.read(&mut buf) && buf[..n].trim_ascii() == b"GET" {
            let k = cache.lock().unwrap().clone();
            let body = json!({"cpu_temp": k.temp, "cpu_name": k.name, "sensors": k.count, "sensor": k.sensor,
                "sensor_id": k.id, "selection": k.selection, "elevated": is_admin, "ts": k.ts});
            let _ = c.write_all(format!("{body}\n").as_bytes());
        }
    }
    0
}

fn selftest() -> i32 {
    let (name, is_admin) = (cpu_name(), elevated());
    let out = match Pawn::open(INTEL_MSR) {
        Ok(p) => {
            let r = read_intel(&p);
            json!({"ok": r.temp.is_some(), "elevated": is_admin, "cpu_name": name, "vendor": vendor(), "temp_sensors": r.count,
                "sample_temp": r.temp, "sensor": r.sensor, "selection": r.selection,
                "tjmax_msr": p.msr(0x1A2), "pkg_therm_msr": p.msr(0x1B1)})
        }
        Err(e) => json!({"ok": false, "elevated": is_admin, "cpu_name": name, "reason": e}),
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    if out["ok"] == true { 0 } else { 1 }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--selftest") { std::process::exit(selftest()); }
    let port = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(18234);
    std::process::exit(serve(port));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn thermal_value_decoding() {
        assert_eq!(below_tjmax(0x8000_0000 | 32 << 16), Some(32.0));
        assert_eq!(below_tjmax(32 << 16), None); // reading not valid
    }
    #[test] fn name_is_cleaned_like_lhm() { assert!(!cpu_name().contains("(R)") && !cpu_name().contains('@')); }
    #[test] fn listener_is_exclusive() {
        let a = listener(18299).expect("first bind");
        assert!(TcpListener::bind("127.0.0.1:18299").is_err());
        drop(a);
    }
}
