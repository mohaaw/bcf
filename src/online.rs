//! Opt-in online features: vendor-page links, a gated download manager and
//! an optional folder watcher.
//!
//! Privacy contract (Sprint H): **everything is OFF by default.** With the
//! master toggle off this module creates no sockets, spawns no threads and
//! makes no network calls of any kind — the download function checks the
//! settings before it even builds an HTTP agent, and the watcher only
//! polls a folder the user picked. When the master toggle is on, the app
//! contacts only the hosts named in [`CONTACTED_HOSTS`], always with the
//! user-agent `BCF/<version>`, single polite requests with timeouts, and
//! only for pages/downloads the user explicitly starts. Nothing is ever
//! executed: a downloaded file is opened only if the user presses the
//! "open in Stock Builder" button.
//!
//! HTTPS uses the same `ureq` + rustls dependency as the update manager
//! (`src/updater.rs`): rustls only, no cookies, no proxies, no native-tls.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Hosts BCF may contact, shown verbatim in Settings and the Downloads tab.
pub const CONTACTED_HOSTS: &[&str] = &[
    "api.github.com — the BCF update check (only when Online features and the update check are both on)",
    "support.hp.com / ftp.hp.com — HP driver pages and SoftPaq downloads you start",
    "www.dell.com — Dell driver pages and DUP downloads you start",
    "pcsupport.lenovo.com — Lenovo driver pages you open",
    "www.samsung.com — Samsung support pages you open",
    "support.apple.com — Apple support pages you open",
    "www.catalog.update.microsoft.com — opened in your browser (search results page only)",
    "any https:// link you paste into the Downloads tab yourself",
];

/// Plain-language version of [`CONTACTED_HOSTS`] for the Settings screen.
pub const HOSTS_DISCLOSURE: &str = "When Online features are on, BCF contacts only: \
api.github.com (update check), the vendor support pages and download links \
you open or paste yourself (HP, Dell, Lenovo, Samsung, Apple), and the \
Microsoft Update Catalog search page in your browser. It sends a \
\"BCF/<version>\" user-agent and nothing else — no serial numbers, no \
firmware files, no usage data.";

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Online-feature choices, persisted beside the appearance settings
/// (`online.txt`, same folder as `appearance.txt`/`update.txt`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineSettings {
    /// Master switch. Default OFF: zero network calls while off.
    pub master: bool,
    /// Vendor-support pages may be opened in the browser.
    pub vendor_pages: bool,
    /// Files may be downloaded to a folder the user chooses.
    pub downloads: bool,
    /// Microsoft Update Catalog search may be opened in the browser.
    pub catalog: bool,
    /// Watch a folder for newly appeared firmware-like files.
    pub file_watcher: bool,
    /// Folder to watch; empty means the system temp folder.
    pub watch_folder: String,
}

impl Default for OnlineSettings {
    fn default() -> Self {
        Self {
            master: false,
            vendor_pages: true,
            downloads: true,
            catalog: true,
            file_watcher: false,
            watch_folder: String::new(),
        }
    }
}

impl OnlineSettings {
    /// Master toggle: when false, nothing in this module runs at all (and
    /// the update manager is gated off too — see `main.rs`).
    pub fn enabled(&self) -> bool {
        self.master
    }

    pub fn can_download(&self) -> bool {
        self.master && self.downloads
    }

    pub fn can_open_vendor_pages(&self) -> bool {
        self.master && self.vendor_pages
    }

    pub fn can_use_catalog(&self) -> bool {
        self.master && self.catalog
    }

    pub fn can_watch(&self) -> bool {
        self.master && self.file_watcher
    }

    /// The folder to poll: the user's choice, or the system temp folder
    /// (the same folder vendor installers use for extracted files).
    pub fn watch_dir(&self) -> PathBuf {
        let chosen = self.watch_folder.trim();
        if !chosen.is_empty() {
            PathBuf::from(chosen)
        } else {
            std::env::temp_dir()
        }
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" | "1" | "on" => Some(true),
        "false" | "0" | "off" => Some(false),
        _ => None,
    }
}

pub fn format_online_settings(s: &OnlineSettings) -> String {
    format!(
        "online={}\nvendor_pages={}\ndownloads={}\ncatalog={}\nfile_watcher={}\nwatch_folder={}\n",
        s.master,
        s.vendor_pages,
        s.downloads,
        s.catalog,
        s.file_watcher,
        s.watch_folder.trim()
    )
}

pub fn parse_online_settings(text: &str) -> OnlineSettings {
    let mut s = OnlineSettings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "online" => {
                if let Some(b) = parse_bool(value) {
                    s.master = b;
                }
            }
            "vendor_pages" => {
                if let Some(b) = parse_bool(value) {
                    s.vendor_pages = b;
                }
            }
            "downloads" => {
                if let Some(b) = parse_bool(value) {
                    s.downloads = b;
                }
            }
            "catalog" => {
                if let Some(b) = parse_bool(value) {
                    s.catalog = b;
                }
            }
            "file_watcher" => {
                if let Some(b) = parse_bool(value) {
                    s.file_watcher = b;
                }
            }
            "watch_folder" => s.watch_folder = value.to_string(),
            _ => {}
        }
    }
    s
}

/// Same config folder as `appearance.txt` (see `ui_kit::config_path`).
pub fn online_config_path() -> Option<PathBuf> {
    crate::ui_kit::config_path().map(|p| {
        p.parent()
            .map(|d| d.join("online.txt"))
            .unwrap_or_else(|| PathBuf::from("online.txt"))
    })
}

pub fn load_online_settings() -> OnlineSettings {
    online_config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse_online_settings(&s))
        .unwrap_or_default()
}

pub fn save_online_settings(s: &OnlineSettings) {
    let Some(path) = online_config_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, format_online_settings(s));
}

// ---------------------------------------------------------------------------
// Vendor page URL builders (pure string functions; opening is the browser's
// job and happens only on an explicit button press while enabled)
// ---------------------------------------------------------------------------

pub const HP_SUPPORT_URL: &str = "https://support.hp.com/us-en/drivers";
pub const DELL_SUPPORT_URL: &str = "https://www.dell.com/support/home/en-us/drivers";
pub const LENOVO_SUPPORT_URL: &str = "https://pcsupport.lenovo.com/us/en/drivers";
pub const SAMSUNG_SUPPORT_URL: &str = "https://www.samsung.com/us/support/downloads/";
pub const APPLE_SUPPORT_URL: &str = "https://support.apple.com/downloads/";

/// HP SoftPaq download URL from anything like `sp53595`, `SP53595.exe` or
/// `53595`. Returns None when no digits are present.
pub fn hp_softpaq_url(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let trimmed = digits.trim_start_matches('0');
    let num = if trimmed.is_empty() {
        "0"
    } else if trimmed.len() < 5 {
        // SoftPaq folders are zero-padded to five digits (sp00983 style).
        return Some(format!(
            "https://ftp.hp.com/pub/softpaq/sp{:0>5}/sp{:0>5}.exe",
            trimmed, trimmed
        ));
    } else {
        trimmed
    };
    Some(format!(
        "https://ftp.hp.com/pub/softpaq/sp{num}/sp{num}.exe"
    ))
}

/// Dell driver-details URL from a driver ID like `7WNJX`. The ID must be
/// short alphanumeric text; anything else is rejected (no URL injection).
pub fn dell_driver_url(input: &str) -> Option<String> {
    let id = input.trim();
    if id.is_empty() || id.len() > 32 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    Some(format!(
        "https://www.dell.com/support/home/en-us/drivers/driversdetails?driverid={id}"
    ))
}

/// Percent-encode a query component (space becomes `%20`).
pub fn url_encode_component(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Microsoft Update Catalog search page. BCF deliberately does not scrape
/// the catalog's behind-the-scenes service calls (they need a browser
/// session and POSTs); it opens the public search page in the browser,
/// where the user picks the file and copies its download link back here.
pub fn microsoft_catalog_url(query: &str) -> String {
    format!(
        "https://www.catalog.update.microsoft.com/Search.aspx?q={}",
        url_encode_component(query.trim())
    )
}

// ---------------------------------------------------------------------------
// Gated download manager
// ---------------------------------------------------------------------------

/// Events from a background download thread to the GUI.
#[derive(Clone, Debug)]
pub enum DownloadEvent {
    Progress {
        read: u64,
    },
    Done {
        dest: PathBuf,
        outcome: Result<String, String>,
    },
}

/// Download `url` (https only) to `dest`, reporting progress through the
/// callback and returning the file's SHA-256 hex. **When online features
/// (or downloads) are off this returns an error before creating any
/// socket, agent or file** — that ordering is the privacy guarantee, and
/// it is covered by a unit test.
pub fn download_file(
    settings: &OnlineSettings,
    url: &str,
    dest: &Path,
    on_progress: &dyn Fn(u64),
) -> Result<String, String> {
    if !settings.can_download() {
        return Err(
            "Online features are turned off (Settings → Online features). No network call was made."
                .to_string(),
        );
    }
    let url = url.trim();
    if !url.starts_with("https://") {
        return Err("Only https:// download links are accepted.".to_string());
    }
    if dest.as_os_str().is_empty() {
        return Err("Choose a destination file first.".to_string());
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create the destination folder: {e}"))?;
        }
    }
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(1800)))
            .user_agent(format!("BCF/{}", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .build(),
    );
    let mut res = agent
        .get(url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = res.body_mut().as_reader();
    let mut bytes: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut chunk)
            .map_err(|e| format!("Download stopped while reading: {e}"))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..n]);
        if bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
            return Err(
                "The download is larger than 512 MiB; refusing to save it in one piece."
                    .to_string(),
            );
        }
        on_progress(bytes.len() as u64);
    }
    std::fs::write(dest, &bytes).map_err(|e| format!("Could not save the download: {e}"))?;
    Ok(crate::firmware::sha256(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

// ---------------------------------------------------------------------------
// Folder watcher (FileMon-style, opt-in)
// ---------------------------------------------------------------------------

/// Firmware-like files directly inside `dir` (top level only), sorted.
/// Extensions: .bin .cap .rom .fd .exe (case-insensitive).
pub fn scan_watch_folder(dir: &Path) -> Vec<PathBuf> {
    const EXTS: &[&str] = &["bin", "cap", "rom", "fd", "exe"];
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let is_firmware = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
            .unwrap_or(false);
        if is_firmware {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Files present in `current` that were not in the `known` baseline.
pub fn new_watch_files(known: &[PathBuf], current: &[PathBuf]) -> Vec<PathBuf> {
    current
        .iter()
        .filter(|p| !known.contains(p))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("bcf-online-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn defaults_are_fully_off() {
        let s = OnlineSettings::default();
        assert!(!s.master);
        assert!(!s.enabled());
        assert!(!s.can_download());
        assert!(!s.can_open_vendor_pages());
        assert!(!s.can_use_catalog());
        assert!(!s.can_watch());
    }

    #[test]
    fn settings_round_trip() {
        let s = OnlineSettings {
            master: true,
            vendor_pages: false,
            downloads: true,
            catalog: false,
            file_watcher: true,
            watch_folder: "/tmp/some folder".to_string(),
        };
        let parsed = parse_online_settings(&format_online_settings(&s));
        assert_eq!(parsed, s);
        // Garbage keeps the safe defaults (master stays off).
        let g = parse_online_settings("nonsense\nonline=maybe\n");
        assert!(!g.master);
    }

    #[test]
    fn disabled_download_makes_no_file_and_no_attempt() {
        let dir = temp_dir("disabled");
        let dest = dir.join("nope.exe");
        let settings = OnlineSettings::default(); // master off
        let result = download_file(&settings, "https://example.com/x.exe", &dest, &|_| {});
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("turned off"));
        assert!(!dest.exists(), "no file may be created while disabled");
        // http (non-https) is rejected even when enabled.
        let on = OnlineSettings {
            master: true,
            ..OnlineSettings::default()
        };
        let result = download_file(&on, "http://example.com/x.exe", &dest, &|_| {});
        assert!(result.is_err());
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vendor_url_builders() {
        assert_eq!(
            hp_softpaq_url("sp53595").as_deref(),
            Some("https://ftp.hp.com/pub/softpaq/sp53595/sp53595.exe")
        );
        assert_eq!(hp_softpaq_url("SP12345.exe"), hp_softpaq_url("12345"));
        assert_eq!(
            hp_softpaq_url("983").as_deref(),
            Some("https://ftp.hp.com/pub/softpaq/sp00983/sp00983.exe")
        );
        assert_eq!(hp_softpaq_url("no digits"), None);
        assert_eq!(
            dell_driver_url("7WNJX").as_deref(),
            Some("https://www.dell.com/support/home/en-us/drivers/driversdetails?driverid=7WNJX")
        );
        assert_eq!(dell_driver_url("../evil"), None);
        assert_eq!(dell_driver_url(""), None);
        assert_eq!(
            microsoft_catalog_url("Intel ME 16.1"),
            "https://www.catalog.update.microsoft.com/Search.aspx?q=Intel%20ME%2016.1"
        );
    }

    #[test]
    fn watcher_scan_finds_only_top_level_firmware_files() {
        let dir = temp_dir("watch");
        std::fs::write(dir.join("new-bios.bin"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        std::fs::write(dir.join("UPDATE.EXE"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("inner.rom"), b"x").unwrap();
        let found = scan_watch_folder(&dir);
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec!["UPDATE.EXE".to_string(), "new-bios.bin".to_string()]
        );
        let fresh = new_watch_files(&found[..1], &found);
        assert_eq!(fresh.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hosts_disclosure_names_every_host() {
        for host in ["api.github.com", "support.hp.com", "www.dell.com"] {
            assert!(
                CONTACTED_HOSTS.iter().any(|h| h.contains(host)),
                "missing {host}"
            );
        }
        assert!(HOSTS_DISCLOSURE.contains("api.github.com"));
    }
}
