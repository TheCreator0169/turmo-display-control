//! Readings from Windows itself: CPU load, memory, network (kernel32 / iphlpapi), GPU through
//! NVML (NVIDIA's own library, loaded if present) and the CPU temperature from the elevated
//! helper on 127.0.0.1:18234. Same keys and units as the Python psutil provider.
use crate::render::{Reading, Readings};
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

#[repr(C)] #[derive(Default, Clone, Copy)] struct FileTime { lo: u32, hi: u32 }
impl FileTime { fn ticks(self) -> u64 { (self.hi as u64) << 32 | self.lo as u64 } }
#[repr(C)] struct MemStatus { len: u32, load: u32, total: u64, avail: u64, tpage: u64, apage: u64, tvirt: u64, avirt: u64, ext: u64 }

unsafe extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(m: *mut MemStatus) -> i32;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(lib: *mut c_void, name: *const u8) -> *mut c_void;
}
unsafe extern "system" {
    fn GetActiveProcessorCount(group: u16) -> u32;
    fn GetLogicalProcessorInformationEx(relation: i32, buf: *mut u8, len: *mut u32) -> i32;
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(root: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    fn GetSystemPowerStatus(status: *mut [u8; 12]) -> i32;
    fn GetTickCount64() -> u64;
    fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const c_void, disposition: u32, flags: u32, template: *const c_void) -> isize;
    fn DeviceIoControl(h: isize, code: u32, input: *const c_void, inlen: u32, out: *mut c_void, outlen: u32, ret: *mut u32, overlapped: *const c_void) -> i32;
    fn CloseHandle(h: isize) -> i32;
}
#[link(name = "ntdll")]
unsafe extern "system" { fn NtQuerySystemInformation(class: u32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32; }
#[link(name = "advapi32")]
unsafe extern "system" { fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32; }
#[link(name = "powrprof")]
unsafe extern "system" { fn CallNtPowerInformation(level: i32, input: *const c_void, inlen: u32, out: *mut c_void, outlen: u32) -> i32; }
#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetBestInterface(dest: u32, index: *mut u32) -> u32;
    fn GetIfEntry2(row: *mut u8) -> u32;
}

struct Nvml {
    util: unsafe extern "C" fn(*mut c_void, *mut [u32; 2]) -> i32,
    temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    mem: unsafe extern "C" fn(*mut c_void, *mut [u64; 3]) -> i32,
    dev: *mut c_void,
    name: String,
    index: u32,
}

/// Names of the NVIDIA cards, in NVML order (empty without an NVIDIA driver).
pub fn gpu_names() -> Vec<String> {
    (0..8).map_while(|i| Nvml::open(i).filter(|n| n.index == i)).map(|n| tidy(&n.name, false)).collect()
}

impl Nvml {
    /// Card number `index`; the first one when that number does not exist.
    fn open(index: u32) -> Option<Nvml> {
        unsafe {
            let name: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
            let lib = LoadLibraryW(name.as_ptr());
            if lib.is_null() { return None; }
            let sym = |n: &[u8]| { let p = GetProcAddress(lib, n.as_ptr()); (!p.is_null()).then_some(p) };
            let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(sym(b"nvmlInit_v2\0")?);
            let by_index: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = std::mem::transmute(sym(b"nvmlDeviceGetHandleByIndex_v2\0")?);
            let util = std::mem::transmute(sym(b"nvmlDeviceGetUtilizationRates\0")?);
            let temp = std::mem::transmute(sym(b"nvmlDeviceGetTemperature\0")?);
            let mem = std::mem::transmute(sym(b"nvmlDeviceGetMemoryInfo\0")?);
            let get_name = sym(b"nvmlDeviceGetName\0").map(|p| std::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32>(p));
            if init() != 0 { return None; }
            let mut dev = std::ptr::null_mut();
            let mut index = index;
            if by_index(index, &mut dev) != 0 {
                index = 0;
                if by_index(0, &mut dev) != 0 { return None; }
            }
            let mut name = String::new();
            if let Some(f) = get_name {
                let mut buf = [0u8; 96];
                if f(dev, buf.as_mut_ptr(), 96) == 0 { name = String::from_utf8_lossy(&buf[..buf.iter().position(|&b| b == 0).unwrap_or(96)]).into_owned(); }
            }
            Some(Nvml { util, temp, mem, dev, name, index })
        }
    }
}

pub struct Telemetry {
    cpu: Option<(u64, u64)>, // (busy, total) ticks at the last sample
    net: Option<(u64, u64, Instant)>, // (down, up) bytes, when
    disk_io: Option<(u64, u64, usize, Instant)>, // (read, written) bytes of all fixed drives, how many drives, when
    nvml: Option<Nvml>,
    helper_retry: Instant,
    temp: Option<(f64, Instant)>,
    cores: Vec<(u64, u64)>, // (idle, total) ticks per logical processor at the last sample
    physical: Vec<Vec<usize>>, // logical processors of each physical core
    drives: Vec<(Vec<u16>, String)>, // root path and name, system drive first
    drives_at: Option<Instant>,
    cpu_name: String,
}

fn put(out: &mut Readings, key: &str, value: f64, unit: &str, label: &str) {
    out.insert(key.to_string(), Reading { value: Some(value), unit: unit.to_string(), label: label.to_string(), text: None });
}

fn put_text(out: &mut Readings, key: &str, text: &str, label: &str) {
    out.insert(key.to_string(), Reading { value: None, unit: String::new(), label: label.to_string(), text: Some(text.to_string()) });
}

/// The storage bus of a drive (STORAGE_BUS_TYPE: 7 = USB, 17 = NVMe, 11 = SATA); `None` when Windows does not say.
fn bus_type(name: &str) -> Option<u32> {
    let path: Vec<u16> = format!("\\\\.\\{name}\0").encode_utf16().collect();
    let h = unsafe { CreateFileW(path.as_ptr(), 0, 3, std::ptr::null(), 3, 0, std::ptr::null()) };
    if h == -1 { return None; }
    let query = [0u32; 3]; // STORAGE_PROPERTY_QUERY: StorageDeviceProperty, PropertyStandardQuery
    let mut out = [0u32; 64]; // STORAGE_DEVICE_DESCRIPTOR: BusType at 28
    let mut got = 0u32;
    let ok = unsafe { DeviceIoControl(h, 0x002D_1400, query.as_ptr() as *const c_void, 12, out.as_mut_ptr() as *mut c_void, 256, &mut got, std::ptr::null()) } != 0;
    unsafe { CloseHandle(h) };
    (ok && got >= 32).then_some(out[7])
}

/// `battery.*` only where there is a battery (a desktop shows "No battery").
fn battery(out: &mut Readings) {
    let mut s = [0u8; 12]; // ACLineStatus, BatteryFlag, BatteryLifePercent, SystemStatusFlags, BatteryLifeTime (u32), BatteryFullLifeTime
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 || s[1] & 128 != 0 || s[1] == 255 || s[2] > 100 { return; }
    let (pct, plugged) = (s[2] as f64, s[0] == 1);
    put(out, "battery.load", pct, "%", "Battery");
    if s[0] != 255 {
        put(out, "battery.plugged", plugged as u8 as f64, "", "Plugged in");
        put_text(out, "battery.state", if !plugged { "On battery" } else if pct >= 99.5 { "Charged" } else { "Charging" }, "Battery");
    }
    let left = u32::from_le_bytes(s[4..8].try_into().unwrap());
    if left != u32::MAX { put(out, "battery.left", left as f64, "s", "Battery time left"); }
}

fn physical_cores() -> Vec<Vec<usize>> {
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformationEx(0, std::ptr::null_mut(), &mut len) }; // RelationProcessorCore: asks for the size
    let mut buf = vec![0u8; len as usize];
    if len == 0 || unsafe { GetLogicalProcessorInformationEx(0, buf.as_mut_ptr(), &mut len) } == 0 { return Vec::new(); }
    let (mut at, mut cores) = (0usize, Vec::new());
    while at + 48 <= buf.len() {
        let size = u32::from_le_bytes(buf[at + 4..at + 8].try_into().unwrap()) as usize;
        let group = u16::from_le_bytes(buf[at + 40..at + 42].try_into().unwrap());
        let mask = u64::from_le_bytes(buf[at + 32..at + 40].try_into().unwrap());
        if group == 0 { cores.push((0..64).filter(|b| mask >> b & 1 == 1).collect()); } // shortcut: processor group 0 only (up to 64 threads)
        if size == 0 { break; }
        at += size;
    }
    cores
}

fn windows_cpu_name() -> String {
    let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    let (key, value) = (w(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), w("ProcessorNameString"));
    let mut buf = [0u16; 128];
    let mut len = (buf.len() * 2) as u32;
    let rc = unsafe { RegGetValueW(0x8000_0002u32 as i32 as isize, key.as_ptr(), value.as_ptr(), 2, std::ptr::null_mut(), buf.as_mut_ptr() as *mut c_void, &mut len) };
    if rc != 0 { return String::new(); }
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

fn tidy_cpu(raw: &str) -> String { tidy(raw, true) }

/// libre_panel's hwnames: marks, clock, "N-Core Processor", "12th Gen", "with Radeon Graphics", "CPU" and the maker go (a hand port, no regex crate).
fn tidy(raw: &str, cpu: bool) -> String {
    let mut s = raw.to_string();
    for m in ["(R)", "(TM)", "(C)", "(r)", "(tm)", "(c)", "\u{ae}", "\u{2122}", "\u{a9}"] { s = s.replace(m, ""); }
    let plain = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| " -,;:/".contains(c)).to_string();
    let mut named = plain(&s);
    if named.to_lowercase().starts_with("genuine ") { named = plain(&named[8..]); }
    let mut text = named.clone();
    if cpu {
        let toks: Vec<&str> = text.split_whitespace().collect();
        let mut keep: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            let (t, lower) = (toks[i], toks[i].to_lowercase());
            let next = toks.get(i + 1).map(|n| n.to_lowercase()).unwrap_or_default();
            let nn = toks.get(i + 2).map(|n| n.to_lowercase()).unwrap_or_default();
            let clock = |l: &str| { let l = l.trim_start_matches('@'); l.ends_with("ghz") || l.ends_with("mhz") && l.len() > 3 && l[..l.len() - 3].replace([',', '.'], "").chars().all(|c| c.is_ascii_digit()) };
            let clock = |l: &str| clock(l) && l.trim_start_matches('@').chars().next().is_some_and(|c| c.is_ascii_digit());
            if keep.is_empty() && lower == "advanced" && next == "micro" && nn == "devices" { i += 3; continue; }
            if (lower == "with" || lower == "w/") && (next == "radeon" || next == "vega" || (next == "amd" && (nn == "radeon" || nn == "vega"))) { break; }
            if lower == "@" || clock(&lower) || lower == "cpu" || lower == "processor" { i += 1; continue; }
            if lower.ends_with("-core") || lower.ends_with("-cores") { i += 1; continue; }
            if next == "gen" && i == 0 && lower.len() > 2 && lower[..lower.len() - 2].chars().all(|c| c.is_ascii_digit()) && ["st", "nd", "rd", "th"].contains(&&lower[lower.len() - 2..]) { i += 2; continue; }
            keep.push(t);
            i += 1;
        }
        text = keep.join(" ");
    }
    let text = plain(&text);
    let mut words = text.splitn(2, ' ');
    let (first, rest) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let text = if ["amd", "intel", "nvidia", "ati"].contains(&first.to_lowercase().trim_end_matches([',', '.']).to_string().as_str()) { plain(rest) } else { text };
    let generic = ["", "cpu", "gpu", "graphics", "processor", "adapter", "device"];
    if generic.contains(&text.to_lowercase().as_str()) || !text.chars().any(|c| c.is_alphabetic()) { named } else { text }
}

impl Telemetry {
    pub fn new() -> Telemetry {
        Telemetry { cpu: None, net: None, disk_io: None, nvml: Nvml::open(crate::settings::load_once().0.gpu_index), helper_retry: Instant::now(), temp: None, cores: Vec::new(),
            physical: physical_cores(), drives: Vec::new(), drives_at: None, cpu_name: tidy_cpu(&windows_cpu_name()) }
    }

    pub fn sample(&mut self) -> Readings {
        let mut out = Readings::new();
        let t = Instant::now();
        self.cpu_load(&mut out);
        self.cores(&mut out);
        self.memory(&mut out);
        self.drives(&mut out);
        self.disk_io(&mut out);
        battery(&mut out);
        put(&mut out, "sys.uptime", (unsafe { GetTickCount64() } / 1000) as f64, "s", "Uptime");
        self.names(&mut out);
        self.cpu_freq(&mut out);
        let a = t.elapsed();
        self.network(&mut out);
        let b = t.elapsed();
        self.gpu(&mut out);
        let c = t.elapsed();
        self.cpu_temp(&mut out);
        if std::env::var_os("TURMO_TIMING").is_some() { eprintln!("cpu+mem {a:?} net {b:?} gpu {c:?} temp {:?}", t.elapsed()); }
        out
    }

    fn cpu_load(&mut self, out: &mut Readings) {
        let (mut i, mut k, mut u) = Default::default();
        if unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } == 0 { return; }
        let total = k.ticks() + u.ticks(); // kernel time includes idle
        let busy = total - i.ticks();
        if let Some((b0, t0)) = self.cpu.replace((busy, total)) {
            if total > t0 { put(out, "cpu.load", 100.0 * (busy - b0) as f64 / (total - t0) as f64, "%", "CPU load"); }
        }
    }

    /// `cpu.core.N.load` per logical processor (psutil's percpu) and `cpu.pcore.N.load`, the mean of a physical core's threads.
    fn cores(&mut self, out: &mut Readings) {
        let mut buf = [0u8; 48 * 256]; // SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION: idle, kernel (with idle), user, ... 48 bytes each
        let mut got = 0u32;
        if unsafe { NtQuerySystemInformation(8, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut got) } != 0 { return; }
        let now: Vec<(u64, u64)> = buf[..got as usize].chunks_exact(48).map(|c| {
            let q = |o: usize| u64::from_le_bytes(c[o..o + 8].try_into().unwrap());
            (q(0), q(8) + q(16))
        }).collect();
        let before = std::mem::replace(&mut self.cores, now.clone());
        if before.len() != now.len() { return; }
        let load: Vec<f64> = now.iter().zip(&before).map(|(n, b)| {
            let total = n.1.saturating_sub(b.1);
            if total == 0 { 0.0 } else { (100.0 * (1.0 - n.0.saturating_sub(b.0) as f64 / total as f64)).clamp(0.0, 100.0) }
        }).collect();
        for (i, l) in load.iter().enumerate() { put(out, &format!("cpu.core.{}.load", i + 1), *l, "%", &format!("Core {}", i + 1)); }
        for (i, threads) in self.physical.iter().enumerate() {
            let v: Vec<f64> = threads.iter().filter_map(|&t| load.get(t).copied()).collect();
            if !v.is_empty() { put(out, &format!("cpu.pcore.{}.load", i + 1), v.iter().sum::<f64>() / v.len() as f64, "%", &format!("Core {}", i + 1)); }
        }
    }

    /// `disk.N.name|load|used|free|total` for fixed drives, the system's first; the list is rebuilt every 30 s.
    fn drives(&mut self, out: &mut Readings) {
        if self.drives_at.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            self.drives_at = Some(Instant::now());
            let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
            let mask = unsafe { GetLogicalDrives() };
            let mut found: Vec<(Vec<u16>, String)> = (0..26u32).filter(|b| mask >> b & 1 == 1).filter_map(|b| {
                let name = format!("{}:", (b'A' + b as u8) as char);
                let root: Vec<u16> = format!("{name}\\\0").encode_utf16().collect();
                (unsafe { GetDriveTypeW(root.as_ptr()) } == 3).then_some((root, name)) // DRIVE_FIXED
            }).filter(|(_, name)| bus_type(name) != Some(7)).collect(); // an external USB disk also reports "fixed": only the PC's own drives count
            found.sort_by_key(|(_, n)| *n != system);
            self.drives = found;
        }
        let gib = (1u64 << 30) as f64;
        for (n, (root, name)) in self.drives.iter().enumerate() {
            let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
            if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } == 0 || total == 0 { continue; }
            let used = total.saturating_sub(free);
            let k = |f: &str| format!("disk.{}.{f}", n + 1);
            put_text(out, &k("name"), name, name);
            put(out, &k("load"), 100.0 * used as f64 / total as f64, "%", name);
            if n == 0 { put(out, "disk.load", 100.0 * used as f64 / total as f64, "%", name); } // the key v3 themes (task-bars) use
            put(out, &k("used"), used as f64 / gib, "GiB", name);
            put(out, &k("free"), free as f64 / gib, "GiB", name);
            put(out, &k("total"), total as f64 / gib, "GiB", name);
        }
    }

    /// `disk.read` / `disk.write` in bytes per second, all fixed drives together (IOCTL_DISK_PERFORMANCE on each volume).
    fn disk_io(&mut self, out: &mut Readings) {
        let (mut read, mut written, mut n) = (0u64, 0u64, 0usize);
        for (_, name) in &self.drives {
            let path: Vec<u16> = format!("\\\\.\\{name}\0").encode_utf16().collect();
            let h = unsafe { CreateFileW(path.as_ptr(), 0, 3, std::ptr::null(), 3, 0, std::ptr::null()) }; // no access rights: query only
            if h == -1 { continue; }
            let mut perf = [0u64; 11]; // DISK_PERFORMANCE, 88 bytes: BytesRead at 0, BytesWritten at 8
            let mut got = 0u32;
            if unsafe { DeviceIoControl(h, 0x0007_0020, std::ptr::null(), 0, perf.as_mut_ptr() as *mut c_void, 88, &mut got, std::ptr::null()) } != 0 {
                read += perf[0]; written += perf[1]; n += 1;
            }
            unsafe { CloseHandle(h) };
        }
        if n == 0 { self.disk_io = None; return; }
        let now = Instant::now();
        // a different number of drives would make the sums jump: start again
        if let Some((r0, w0, _, t0)) = self.disk_io.replace((read, written, n, now)).filter(|p| p.2 == n) {
            let dt = now.duration_since(t0).as_secs_f64().max(0.001);
            put(out, "disk.read", read.saturating_sub(r0) as f64 / dt, "B/s", "Disk read");
            put(out, "disk.write", written.saturating_sub(w0) as f64 / dt, "B/s", "Disk write");
        }
    }

    fn names(&self, out: &mut Readings) {
        if !self.cpu_name.is_empty() { put_text(out, "cpu.name", &self.cpu_name, "CPU"); }
        if let Some(n) = self.nvml.as_ref().filter(|n| !n.name.is_empty()) { put_text(out, "gpu.name", &tidy(&n.name, false), "GPU"); }
    }

    fn memory(&mut self, out: &mut Readings) {
        let mut m = MemStatus { len: std::mem::size_of::<MemStatus>() as u32, load: 0, total: 0, avail: 0, tpage: 0, apage: 0, tvirt: 0, avirt: 0, ext: 0 };
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 { return; }
        let gib = (1u64 << 30) as f64;
        put(out, "mem.load", m.load as f64, "%", "Memory usage");
        put(out, "mem.used", (m.total - m.avail) as f64 / gib, "GiB", "Memory used");
        put(out, "mem.total", m.total as f64 / gib, "GiB", "Memory total");
        put(out, "mem.free", m.avail as f64 / gib, "GiB", "Memory free");
    }

    /// MHz of the first logical processor, as psutil reports it (PROCESSOR_POWER_INFORMATION, level 11).
    fn cpu_freq(&mut self, out: &mut Readings) {
        let n = unsafe { GetActiveProcessorCount(0xFFFF) } as usize;
        if n == 0 { return; }
        let mut info = vec![[0u32; 6]; n]; // Number, MaxMhz, CurrentMhz, MhzLimit, MaxIdleState, CurrentIdleState
        let ok = unsafe { CallNtPowerInformation(11, std::ptr::null(), 0, info.as_mut_ptr() as *mut c_void, (n * 24) as u32) } == 0;
        if ok && info[0][2] > 0 { put(out, "cpu.freq", info[0][2] as f64, "MHz", "CPU frequency"); }
    }

    /// Bytes per second on the main adapter. MIB_IF_ROW2 is 1352 bytes: InOctets at 1208, OutOctets at 1280.
    fn network(&mut self, out: &mut Readings) {
        // the adapter that reaches the internet (listing every adapter took 0.3 to 1.5 s here)
        let mut index = 0u32;
        if unsafe { GetBestInterface(0x0808_0808, &mut index) } != 0 { return; }
        let mut row = [0u64; 1352 / 8]; // MIB_IF_ROW2, 8-aligned; InterfaceIndex at 8
        let base = row.as_mut_ptr() as *mut u8;
        let (down, up) = unsafe {
            (base.add(8) as *mut u32).write(index);
            if GetIfEntry2(base) != 0 { return; }
            ((base.add(1208) as *const u64).read(), (base.add(1280) as *const u64).read())
        };
        let now = Instant::now();
        if let Some((d0, u0, t0)) = self.net.replace((down, up, now)) {
            let dt = now.duration_since(t0).as_secs_f64().max(0.001);
            put(out, "net.down", down.saturating_sub(d0) as f64 / dt, "B/s", "Network download");
            put(out, "net.up", up.saturating_sub(u0) as f64 / dt, "B/s", "Network upload");
        }
    }

    fn gpu(&mut self, out: &mut Readings) {
        let Some(n) = &self.nvml else { return };
        unsafe {
            let mut u = [0u32; 2];
            if (n.util)(n.dev, &mut u) == 0 { put(out, "gpu.load", u[0] as f64, "%", "GPU load"); }
            let mut t = 0u32;
            if (n.temp)(n.dev, 0, &mut t) == 0 { put(out, "gpu.temp", t as f64, "\u{b0}C", "GPU temperature"); }
            let mut m = [0u64; 3]; // total, free, used
            if (n.mem)(n.dev, &mut m) == 0 {
                let gib = 1073741824.0;
                put(out, "gpu.vram_used", m[2] as f64 / gib, "GB", "VRAM used");
                put(out, "gpu.vram_total", m[0] as f64 / gib, "GB", "VRAM total");
                put(out, "gpu.vram_load", 100.0 * m[2] as f64 / m[0].max(1) as f64, "%", "GPU memory load");
            }
        }
    }

    /// From the helper; a silent helper costs the 1 s timeout, so it is asked again after 5 s only.
    fn cpu_temp(&mut self, out: &mut Readings) {
        if Instant::now() >= self.helper_retry {
            match helper_temp() {
                Some(t) => self.temp = Some((t, Instant::now())),
                None => self.helper_retry = Instant::now() + Duration::from_secs(5),
            }
        }
        // a miss keeps the last value for 15 s instead of blinking "--" on the screen
        if let Some((t, at)) = self.temp.filter(|(_, at)| at.elapsed() < Duration::from_secs(15)) { let _ = at; put(out, "cpu.temp", t, "\u{b0}C", "CPU temperature"); }
    }
}

fn helper_temp() -> Option<f64> {
    let addr: SocketAddr = "127.0.0.1:18234".parse().ok()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    s.write_all(b"GET\n").ok()?;
    let mut line = Vec::new();
    let mut chunk = [0u8; 4096];
    while !line.contains(&b'\n') {
        let n = s.read(&mut chunk).ok()?;
        if n == 0 { break; }
        line.extend_from_slice(&chunk[..n]);
    }
    let v: serde_json::Value = serde_json::from_slice(&line).ok()?;
    if let Some(ts) = v.get("ts").and_then(|t| t.as_f64()) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
        if now - ts > 5.0 { return None; } // helper hung or crashed
    }
    v.get("cpu_temp")?.as_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names_are_tidied_like_python() {
        assert_eq!(tidy_cpu("AMD Ryzen 5 7600 6-Core Processor"), "Ryzen 5 7600");
        assert_eq!(tidy_cpu("12th Gen Intel(R) Core(TM) i7-12700K"), "Core i7-12700K");
        assert_eq!(tidy_cpu("Intel(R) Core(TM) i7-8700 CPU @ 3.20GHz"), "Core i7-8700");
        assert_eq!(tidy_cpu("AMD Ryzen 7 5700G with Radeon Graphics"), "Ryzen 7 5700G");
        assert_eq!(tidy_cpu("Genuine Intel(R) CPU 0000"), "Intel CPU 0000");
        assert_eq!(tidy("NVIDIA GeForce RTX 4060", false), "GeForce RTX 4060");
    }
    #[test] fn real_sensors_are_there() {
        let mut t = Telemetry::new();
        t.sample();
        std::thread::sleep(Duration::from_millis(300));
        let r = t.sample();
        for k in ["cpu.core.1.load", "cpu.pcore.1.load", "disk.1.name", "disk.1.load", "disk.load", "disk.1.free", "sys.uptime", "cpu.name"] { assert!(r.contains_key(k), "{k} missing"); }
        assert_eq!(r["disk.1.name"].text.as_deref(), Some("C:"));
    }
    #[test] fn external_usb_disks_are_left_out() {
        let mut t = Telemetry::new();
        t.sample();
        assert!(!t.drives.is_empty());
        for (_, name) in &t.drives { assert_ne!(bus_type(name), Some(7), "{name} is on USB"); }
        assert_eq!(bus_type("C:").map(|b| b != 7), Some(true), "the system drive's bus is readable");
    }
    #[test] fn disk_speed_sees_a_write() {
        let mut t = Telemetry::new();
        t.sample();
        let file = std::env::temp_dir().join("turmo-disk-io-test.bin");
        let f = std::fs::File::create(&file).unwrap();
        std::io::Write::write_all(&mut &f, &vec![7u8; 32 << 20]).unwrap();
        f.sync_all().unwrap();
        let r = t.sample();
        drop(f);
        let _ = std::fs::remove_file(&file);
        let w = r["disk.write"].value.unwrap();
        assert!(w > 1_000_000.0, "disk.write {w} B/s after writing 32 MiB");
    }
    #[test] fn sample_has_the_basics() {
        let mut t = Telemetry::new();
        t.sample();
        std::thread::sleep(Duration::from_millis(300));
        let r = t.sample();
        for k in ["cpu.load", "mem.load", "mem.used", "net.down", "net.up", "cpu.freq", "disk.read", "disk.write"] { assert!(r.contains_key(k), "{k} missing"); }
        let m = r["mem.load"].value.unwrap();
        assert!((1.0..100.0).contains(&m), "{m}");
    }
}
