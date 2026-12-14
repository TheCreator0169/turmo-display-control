//! The "Update" button of the About page (v3 `update_check.py`). Nothing runs by itself: one HTTPS request to GitHub's
//! public release list happens only when the button is pressed, and it sends nothing about the user or the PC. The
//! installer comes only from this project's release address and its SHA-256 must match the release's SHA256SUMS.txt
//! (this catches a corrupted download, not a hijacked account: code signing is what would). Downloads go through
//! Windows' own `curl.exe` (no HTTP library in the exe).
use super::*;

const REPO: &str = "TheCreator0169/turmo-display-control";
const DOWNLOAD_PREFIX: &str = "https://github.com/TheCreator0169/turmo-display-control/releases/download/";
const SUMS_NAME: &str = "SHA256SUMS.txt";
const NO_VERSION: &str = "The latest release could not be understood.";
const NO_CHECKSUM: &str = "The release has no checksum for its installer, so the download was not started.";
const MISMATCH: &str = "The download does not match its checksum and was deleted.";
pub const UPDATE_TEXT: &str = "TURMO {version} is available (you have {current}).\n\nThe installer is downloaded from GitHub, checked against its SHA-256 and started. Windows may warn, because the installer is not code-signed yet.";
pub const NO_INSTALLER_TEXT: &str = "TURMO {version} is available, but its release has no installer this app can check. Open {page} to download it.";

#[derive(Clone, Debug, PartialEq)]
pub struct Release { pub tag: String, pub page: String, pub setup: String, pub setup_url: String, pub sums_url: String, pub size: u64 }

impl Release { fn has_installer(&self) -> bool { !self.setup.is_empty() && !self.setup_url.is_empty() && !self.sums_url.is_empty() } }

#[derive(Clone, Debug, PartialEq, Default)]
pub enum State {
    #[default] Idle,
    Checking,
    Latest,
    Found(Release),
    Downloading(u32),
    /// (title, reason) shown in a dialog
    Failed(&'static str, String),
}

/// 'v4.1.0' -> [4, 1, 0, 0]; None when it is not a release tag.
pub fn version_tuple(tag: &str) -> Option<[u32; 4]> {
    let parts: Vec<&str> = tag.strip_prefix('v')?.split('.').collect();
    if !(3..=4).contains(&parts.len()) { return None; }
    let mut v = [0u32; 4];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) { return None; }
        v[i] = p.parse().ok()?;
    }
    Some(v)
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((version_tuple(latest), version_tuple(current)), (Some(l), Some(c)) if l > c)
}

fn is_setup_name(n: &str) -> bool {
    n.strip_prefix("TURMO-Setup-").and_then(|r| r.strip_suffix(".exe")).is_some_and(|tag| version_tuple(tag).is_some())
}

/// The highest release tag of GitHub's list (drafts skipped). A pre-release counts: the v4 line is published as one
/// until the user promotes it, and `releases/latest` would hide it. Err = an English key of the language table.
pub fn pick_release(list: &Value) -> Result<Release, &'static str> {
    let best = list.as_array().ok_or(NO_VERSION)?.iter()
        .filter(|r| r["draft"].as_bool() != Some(true))
        .filter_map(|r| Some((version_tuple(r["tag_name"].as_str()?)?, r)))
        .max_by_key(|(v, _)| *v).ok_or(NO_VERSION)?.1;
    let own = |a: &&Value| a["browser_download_url"].as_str().is_some_and(|u| u.starts_with(DOWNLOAD_PREFIX));
    let assets: Vec<&Value> = best["assets"].as_array().map(|a| a.iter().filter(own).collect()).unwrap_or_default();
    let setup = assets.iter().find(|a| a["name"].as_str().is_some_and(is_setup_name));
    let sums = assets.iter().find(|a| a["name"].as_str() == Some(SUMS_NAME));
    let text = |a: Option<&&Value>, k: &str| a.and_then(|a| a[k].as_str()).unwrap_or("").to_string();
    Ok(Release {
        tag: best["tag_name"].as_str().unwrap_or("").to_string(), page: best["html_url"].as_str().unwrap_or("").to_string(),
        setup: text(setup, "name"), setup_url: text(setup, "browser_download_url"), sums_url: text(sums, "browser_download_url"),
        size: setup.and_then(|a| a["size"].as_u64()).unwrap_or(0),
    })
}

/// The SHA-256 written for `name` in a SHA256SUMS.txt ('<hash> *<name>' or '<hash>  <name>').
pub fn parse_sums(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (h, n) = l.trim().split_once(char::is_whitespace)?;
        (n.trim().trim_start_matches('*') == name && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| h.to_ascii_lowercase())
    })
}

/// `curl.exe` (in Windows since 10 1803); Err = a sentence for the user.
fn curl(args: &[&str], secs: u32) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl.exe")
        .args(["-sS", "-L", "--max-time", &secs.to_string(), "-A", "TURMO-update-check", "-H", "Accept: application/vnd.github+json"]).args(args)
        .creation_flags(NO_WINDOW).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
    if out.status.success() { return Ok(out.stdout); }
    let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
    crate::guilog::line(&format!("update: curl {:?}: {why}", out.status.code()));
    Err(curl_reason(out.status.code(), why))
}

/// The sentence for a failed curl: its exit code tells a missing connection from a server that answered with an error.
fn curl_reason(code: Option<i32>, stderr: String) -> String {
    match code {
        Some(6 | 7) => "No internet connection.".into(),
        Some(28) => "The connection timed out.".into(),
        Some(22) => "GitHub did not give the file (the server answered with an error).".into(),
        _ if stderr.trim().is_empty() => "The download failed.".into(),
        _ => stderr,
    }
}

/// A leftover `turmo-update-*` folder: only one older than an hour goes (a download stops after 10 minutes), so a second
/// TURMO window that is downloading right now keeps its folder.
fn stale_download(name: &str, age: Duration) -> bool { name.starts_with("turmo-update-") && age > Duration::from_secs(3600) }

/// Removes the installer folders of earlier updates (12 MB each). One still in use is skipped.
fn clean_old_downloads() {
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in rd.flatten().filter(|e| e.path().is_dir()) {
        let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default();
        if stale_download(&e.file_name().to_string_lossy(), age) { let _ = std::fs::remove_dir_all(e.path()); }
    }
}

fn sha256_of(path: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("certutil").args(["-hashfile"]).arg(path).arg("SHA256").creation_flags(NO_WINDOW).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let hash: String = text.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect();
    (hash.len() == 64).then(|| hash.to_ascii_lowercase())
}

#[derive(Default)]
pub struct Ui { pub state: Arc<Mutex<State>> }

impl Ui {
    pub fn get(&self) -> State { self.state.lock().unwrap().clone() }
    pub fn set(&self, s: State) { *self.state.lock().unwrap() = s; }

    /// Ask GitHub for the newest release, off the UI thread.
    pub fn check(&self, ctx: &egui::Context) {
        if matches!(self.get(), State::Checking | State::Downloading(_)) { return; }
        self.set(State::Checking);
        let (st, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = curl(&[&format!("https://api.github.com/repos/{REPO}/releases?per_page=30")], 10).and_then(|b| {
                let v: Value = serde_json::from_slice(&b).map_err(|_| NO_VERSION.to_string())?;
                pick_release(&v).map_err(str::to_string)
            });
            *st.lock().unwrap() = match result {
                Err(e) => State::Failed("Could not check for updates", e),
                Ok(r) if !is_newer(&r.tag, crate::VERSION_TAG) => State::Latest,
                Ok(r) => State::Found(r),
            };
            ctx.request_repaint();
        });
    }

    /// Download the installer, check its SHA-256, start it and leave (the installer closes nothing by itself).
    pub fn install(&self, r: Release, ctx: &egui::Context) {
        self.set(State::Downloading(0));
        let (st, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let fail = |why: String| { *st.lock().unwrap() = State::Failed("Could not download the update", why); ctx.request_repaint(); };
            clean_old_downloads();
            let Some(expected) = curl(&[&r.sums_url], 15).ok().and_then(|b| parse_sums(&String::from_utf8_lossy(&b), &r.setup)) else { return fail(NO_CHECKSUM.into()) };
            // a new empty folder: the installer must not find another program's DLL next to it
            let dir = std::env::temp_dir().join(format!("turmo-update-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
            if let Err(e) = std::fs::create_dir_all(&dir) { return fail(e.to_string()); }
            let file = dir.join(&r.setup);
            let part = dir.join(format!("{}.part", r.setup));
            let child = std::process::Command::new("curl.exe")
                .args(["-sS", "-L", "--fail", "--max-time", "600", "-A", "TURMO-update-check", "-o"]).arg(&part).arg(&r.setup_url)
                .creation_flags(NO_WINDOW).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn();
            let mut child = match child { Ok(c) => c, Err(e) => return fail(e.to_string()) };
            let status = loop {
                match child.try_wait() {
                    Ok(Some(s)) => break s,
                    Ok(None) => {
                        let done = std::fs::metadata(&part).map_or(0, |m| m.len());
                        *st.lock().unwrap() = State::Downloading(if r.size > 0 { (done * 100 / r.size).min(100) as u32 } else { 0 });
                        ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    Err(e) => return fail(e.to_string()),
                }
            };
            if !status.success() {
                let mut why = String::new();
                if let Some(mut e) = child.stderr.take() { let _ = std::io::Read::read_to_string(&mut e, &mut why); }
                crate::guilog::line(&format!("update: download curl {:?}: {}", status.code(), why.trim()));
                let _ = std::fs::remove_dir_all(&dir);
                return fail(curl_reason(status.code(), why.trim().to_string()));
            }
            if sha256_of(&part).as_deref() != Some(expected.as_str()) { let _ = std::fs::remove_dir_all(&dir); return fail(MISMATCH.into()); }
            if let Err(e) = std::fs::rename(&part, &file) { let _ = std::fs::remove_dir_all(&dir); return fail(e.to_string()); }
            crate::guilog::line(&format!("update: {} downloaded and checked, starting it", r.tag));
            // `start` asks for administrator rights, as double-clicking does
            if let Err(e) = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(&file).creation_flags(NO_WINDOW).spawn() {
                *st.lock().unwrap() = State::Failed("Could not start the installer", e.to_string());
                ctx.request_repaint();
                return;
            }
            std::thread::sleep(Duration::from_millis(1500));
            tray::quit();
        });
    }
}

impl App {
    /// The dialogs of the update flow: the offer, the reasons for a failure. Called each frame by the About page.
    pub fn update_dialogs(&mut self, ctx: &egui::Context) {
        let mut next = None;
        match self.update.get() {
            State::Found(r) => {
                let (title, text) = if r.has_installer() {
                    (tr("Update available"), trf(UPDATE_TEXT, &[("version", &r.tag), ("current", crate::VERSION_TAG)]))
                } else {
                    (tr("Update available"), trf(NO_INSTALLER_TEXT, &[("version", &r.tag), ("page", &r.page)]))
                };
                let mut choice = 0; // 1 = close, 2 = install
                let m = egui::Modal::new(egui::Id::unique("confirm-update")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new(title).size(16.0).strong());
                    ui.add_space(6.0);
                    ui.label(text);
                    ui.add_space(12.0);
                    ui.columns(2, |b| {
                        if button(&mut b[0], true, if r.has_installer() { "Cancel" } else { "Close" }, "", false) { choice = 1; }
                        if r.has_installer() { if button(&mut b[1], true, "Download and install", "", true) { choice = 2; } }
                    });
                });
                if choice == 0 && m.should_close() { choice = 1; }
                match choice { 1 => next = Some(State::Idle), 2 => { self.update.install(r, ctx); } _ => {} }
            }
            State::Failed(title, why) => {
                let m = egui::Modal::new(egui::Id::unique("update-failed")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new(tr(title)).size(16.0).strong());
                    ui.add_space(6.0);
                    ui.label(tr(&why));
                    ui.add_space(12.0);
                    button(ui, true, "OK", "", true)
                });
                if m.inner || m.should_close() { next = Some(State::Idle); }
            }
            _ => {}
        }
        if let Some(s) = next { self.update.set(s); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, draft: bool, files: &[&str]) -> Value {
        let assets: Vec<Value> = files.iter().map(|n| json!({"name": n, "size": 7, "browser_download_url": format!("{DOWNLOAD_PREFIX}{tag}/{n}")})).collect();
        json!({"tag_name": tag, "draft": draft, "html_url": format!("https://github.com/x/{tag}"), "assets": assets})
    }

    #[test] fn this_build_follows_the_project_numbering() {
        assert_eq!(crate::VERSION_TAG, format!("v{}", crate::VERSION));
        assert!(crate::VERSION.starts_with(env!("CARGO_PKG_VERSION")), "Cargo.toml is the first three parts");
        assert!(is_newer(crate::VERSION_TAG, "v0.3.9.15") && !is_newer("v0.3.9.15", crate::VERSION_TAG) && !is_newer(crate::VERSION_TAG, crate::VERSION_TAG));
    }

    #[test] fn tags() {
        assert_eq!(version_tuple("v4.1.0"), Some([4, 1, 0, 0]));
        assert_eq!(version_tuple("v0.3.9.15"), Some([0, 3, 9, 15]));
        assert_eq!(version_tuple("4.1.0"), None);
        assert_eq!(version_tuple("v4.1"), None);
        assert_eq!(version_tuple("v4.1.x"), None);
        assert!(is_newer("v4.1.1", "v4.1.0") && !is_newer("v4.1.0", "v4.1.0") && !is_newer("v0.3.9.15", "v4.1.0"));
        assert!(is_newer("v4.10.0", "v4.9.0"), "numbers, not text");
    }

    #[test] fn the_highest_tag_wins_and_drafts_are_skipped() {
        let list = json!([rel("v0.3.9.15", false, &["TURMO-Setup-v0.3.9.15.exe", SUMS_NAME]), rel("v4.1.1", true, &[]), rel("v4.1.0", false, &["TURMO-Setup-v4.1.0.exe", SUMS_NAME])]);
        let r = pick_release(&list).unwrap();
        assert_eq!((r.tag.as_str(), r.setup.as_str(), r.size), ("v4.1.0", "TURMO-Setup-v4.1.0.exe", 7));
        assert!(r.has_installer());
    }

    #[test] fn a_release_without_a_checked_installer_is_flagged() {
        let r = pick_release(&json!([rel("v4.2.0", false, &["TURMO-Setup-v4.2.0.exe"])])).unwrap();
        assert!(!r.has_installer(), "no checksum file");
        let mut foreign = rel("v4.2.0", false, &["TURMO-Setup-v4.2.0.exe", SUMS_NAME]);
        foreign["assets"][0]["browser_download_url"] = json!("https://evil.example/TURMO-Setup-v4.2.0.exe");
        assert!(!pick_release(&json!([foreign])).unwrap().has_installer(), "only this project's address");
        assert!(!pick_release(&json!([rel("v4.2.0", false, &["evil.exe", SUMS_NAME])])).unwrap().has_installer());
        assert!(pick_release(&json!([])).is_err() && pick_release(&json!({"message": "rate limit"})).is_err());
    }

    #[test] fn curl_failures_get_their_own_sentence() {
        assert_eq!(curl_reason(Some(7), String::new()), "No internet connection.");
        assert_eq!(curl_reason(Some(28), String::new()), "The connection timed out.");
        assert!(curl_reason(Some(22), "curl: (22) The requested URL returned error: 404".into()).contains("server answered with an error"), "404 is not a lost connection");
        assert_eq!(curl_reason(Some(35), "ssl".into()), "ssl");
        assert_eq!(curl_reason(None, "  ".into()), "The download failed.");
    }

    #[test] fn only_an_old_update_folder_is_cleaned() {
        let (old, fresh) = (Duration::from_secs(7200), Duration::from_secs(60));
        assert!(stale_download("turmo-update-12-345", old));
        assert!(!stale_download("turmo-update-12-345", fresh), "another window may be downloading into it");
        assert!(!stale_download("other-folder", old));
    }

    #[test] fn checksum_lines() {
        let h = "a".repeat(64);
        assert_eq!(parse_sums(&format!("{h}  TURMO-Setup-v4.1.0.exe\n"), "TURMO-Setup-v4.1.0.exe"), Some(h.clone()));
        assert_eq!(parse_sums(&format!("{} *x.exe", h.to_uppercase()), "x.exe"), Some(h));
        assert_eq!(parse_sums("abc  x.exe", "x.exe"), None);
        assert_eq!(parse_sums(&format!("{}  y.exe", "b".repeat(64)), "x.exe"), None);
    }
}
