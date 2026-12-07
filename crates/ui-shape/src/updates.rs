//! Looking for a newer ShapePilot on GitHub (Hilfe › Nach Updates suchen…, and at the start when
//! switched on): the newest release, its notes, and the file that fits this installation. The new
//! AppImage goes next to the old one; the Windows setup into Downloads; the portable ZIP and
//! anything else open the release page.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};

use craft_update::http::{Fetched, Http, Stop, Transfer};

use crate::filetypes::Install;

/// The newest (not pre-)release.
pub const API_LATEST: &str = "https://api.github.com/repos/NEA1971/ShapePilot/releases/latest";
/// The page with all releases.
pub const RELEASES_URL: &str = "https://github.com/NEA1971/ShapePilot/releases";
/// This version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often ShapePilot looks by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Daily,
    Start,
}

impl Mode {
    pub fn code(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Daily => "daily",
            Mode::Start => "start",
        }
    }
    pub fn from_code(s: &str) -> Mode {
        match s {
            "daily" => Mode::Daily,
            "start" => Mode::Start,
            _ => Mode::Off,
        }
    }
}

/// What happens to the old AppImage after an update.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OldFile {
    #[default]
    Ask,
    Trash,
    Keep,
}

impl OldFile {
    pub fn code(self) -> &'static str {
        match self {
            OldFile::Ask => "ask",
            OldFile::Trash => "trash",
            OldFile::Keep => "keep",
        }
    }
    pub fn from_code(s: &str) -> OldFile {
        match s {
            "trash" => OldFile::Trash,
            "keep" => OldFile::Keep,
            _ => OldFile::Ask,
        }
    }
}

/// A file of a release.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// SHA-256 (hex), from GitHub's digest or the release's SHA256SUMS.txt.
    pub sha256: String,
}

/// A release on GitHub.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub assets: Vec<Asset>,
}

/// Read GitHub's answer for a release.
pub fn parse_release(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = v.get("tag_name")?.as_str()?.trim_start_matches(['v', 'V']).to_string();
    let notes = v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let page = v.get("html_url").and_then(|b| b.as_str()).unwrap_or(RELEASES_URL).to_string();
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let digest = a.get("digest").and_then(|d| d.as_str()).unwrap_or("");
                    Some(Asset {
                        name: a.get("name")?.as_str()?.to_string(),
                        url: a.get("browser_download_url")?.as_str()?.to_string(),
                        size: a.get("size").and_then(serde_json::Value::as_u64).unwrap_or(0),
                        sha256: digest.strip_prefix("sha256:").unwrap_or("").to_ascii_lowercase(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Release { version, notes, page, assets })
}

/// "1.2.3" → (1, 2, 3, 0).
pub fn version_key(v: &str) -> [u64; 4] {
    let mut k = [0; 4];
    for (i, n) in v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).take(4).enumerate() {
        k[i] = n.parse().unwrap_or(0);
    }
    k
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    version_key(candidate) > version_key(current)
}

/// The end of the file name that fits an installation.
pub fn suffix_for(install: &Install) -> Option<&'static str> {
    match install {
        Install::AppImage(_) => Some("-linux-x86_64.AppImage"),
        Install::WinSetup => Some("-windows-x64-setup.exe"),
        Install::WinZip | Install::Other => None,
    }
}

/// The checksums in a SHA256SUMS.txt ("<hex>  <name>" per line).
pub fn parse_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let hash = it.next()?;
            let name = it.next()?.trim_start_matches('*');
            (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| (hash.to_ascii_lowercase(), name.to_string()))
        })
        .collect()
}

/// The release notes in one language: German first, then "---", then English.
pub fn notes_in(notes: &str, german: bool) -> String {
    match notes.split_once("\n---") {
        Some((de, en)) => (if german { de } else { en.trim_start_matches('-') }).trim().to_string(),
        None => notes.trim().to_string(),
    }
}

/// Days since 1970 (for "once a day").
pub fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

/// Where a downloaded file goes: next to the running AppImage, the setup into Downloads.
pub fn target(install: &Install, asset: &Asset) -> Option<PathBuf> {
    match install {
        Install::AppImage(p) => p.parent().map(|d| d.join(&asset.name)),
        Install::WinSetup => downloads().map(|d| d.join(&asset.name)),
        _ => None,
    }
}

fn downloads() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)?;
    let d = home.join("Downloads");
    Some(if d.is_dir() { d } else { home })
}

fn agent() -> Result<Http, String> {
    Http::new(&format!("ShapePilot/{VERSION}"))
}

/// What a background job reports.
pub enum Msg {
    /// The newest release (or nothing newer).
    Checked(Result<Option<Release>, String>),
    /// A download finished: the file, or why not.
    Downloaded(Result<PathBuf, String>),
}

/// Look for the newest release (in the background).
pub fn start_check(ctx: &egui::Context) -> Receiver<Msg> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = check();
        let _ = tx.send(Msg::Checked(r));
        ctx.request_repaint();
    });
    rx
}

fn check() -> Result<Option<Release>, String> {
    let http = agent()?;
    match http.get_api(API_LATEST, None)? {
        Fetched::Body { text, .. } => {
            let mut r = parse_release(&text).ok_or("unreadable answer")?;
            // Checksums GitHub does not give come from SHA256SUMS.txt.
            if r.assets.iter().any(|a| a.sha256.len() != 64)
                && let Some(sums) = r.assets.iter().find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt")).map(|a| a.url.clone())
                && let Ok(Some(text)) = http.get_text(&sums)
            {
                let sums = parse_sums(&text);
                for a in &mut r.assets {
                    if a.sha256.len() != 64
                        && let Some((h, _)) = sums.iter().find(|(_, n)| *n == a.name)
                    {
                        a.sha256 = h.clone();
                    }
                }
            }
            Ok(Some(r))
        }
        // No release yet.
        Fetched::NotFound => Ok(None),
        Fetched::NotModified => Ok(None),
        Fetched::RateLimited { .. } => Err("GitHub: too many requests, later again".into()),
    }
}

/// A running download: progress for the window, and the stop switch.
pub struct Download {
    pub name: String,
    pub done: Arc<AtomicU64>,
    pub total: u64,
    pub stop: Arc<Stop>,
    pub rx: Receiver<Msg>,
}

/// Download `asset` to `dest` (in the background), checked against its checksum.
pub fn start_download(ctx: &egui::Context, asset: &Asset, dest: PathBuf) -> Download {
    let (tx, rx) = channel();
    let done = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(Stop::default());
    let (d2, s2, a, ctx) = (Arc::clone(&done), Arc::clone(&stop), asset.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = agent().and_then(|http| {
            let mut last = 0u64;
            http.download(&a.url, &dest, a.size, &a.sha256, &s2, &mut |t| {
                let (Transfer::Bytes { done, .. } | Transfer::Reconnecting { done, .. }) = t;
                d2.store(done, Ordering::Relaxed);
                if done.saturating_sub(last) > 256 * 1024 {
                    last = done;
                    ctx.request_repaint();
                }
            })
        });
        let r = r.and_then(|()| {
            make_runnable(&dest)?;
            Ok(dest)
        });
        let _ = tx.send(Msg::Downloaded(r));
        ctx.request_repaint();
    });
    Download { name: asset.name.clone(), done, total: asset.size, stop, rx }
}

/// An AppImage must be executable.
fn make_runnable(p: &Path) -> Result<(), String> {
    #[cfg(unix)]
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("AppImage")) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    #[cfg(not(unix))]
    let _ = p;
    Ok(())
}

/// Put a file into the system's wastebasket (gio); false when that did not work.
pub fn to_trash(p: &Path) -> bool {
    std::process::Command::new("gio")
        .arg("trash")
        .arg(p)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_and_versions() {
        let json = r#"{"tag_name":"v1.0.0","body":"Neu\n---\nNew","html_url":"https://x/1","assets":[
            {"name":"ShapePilot-1.0.0-linux-x86_64.AppImage","browser_download_url":"https://x/a","size":10,"digest":"sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
            {"name":"SHA256SUMS.txt","browser_download_url":"https://x/s","size":3}]}"#;
        let r = parse_release(json).unwrap_or_default();
        assert_eq!(r.version, "1.0.0");
        assert_eq!(r.assets.len(), 2);
        assert_eq!(r.assets[0].sha256, "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789");
        assert!(is_newer("1.0.0", "0.8.7") && !is_newer("0.8.7", "0.8.7") && is_newer("0.8.10", "0.8.9"));
        assert_eq!(notes_in(&r.notes, true), "Neu");
        assert_eq!(notes_in(&r.notes, false), "New");
        let sums = parse_sums("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789  ShapePilot.zip\nxx y\n");
        assert_eq!(sums, vec![("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".to_string(), "ShapePilot.zip".to_string())]);
        assert_eq!(suffix_for(&Install::WinSetup), Some("-windows-x64-setup.exe"));
        assert_eq!(Mode::from_code(Mode::Daily.code()), Mode::Daily);
        assert_eq!(OldFile::from_code("x"), OldFile::Ask);
    }
}
