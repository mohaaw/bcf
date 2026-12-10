//! GitHub-based update manager.
//!
//! Privacy first: the app makes **no network calls at all** unless the person
//! turns the startup check on (the default, see [`UpdateSettings`]) or presses
//! "Check for updates". The startup check is notify-only by default — it sends
//! one GET to the GitHub API and downloads nothing. Automatic downloading and
//! installing is a separate opt-in ([`UpdateSettings::auto_update`]), and even
//! then only the portable Windows exe and the Linux AppImage are ever replaced,
//! only after their SHA-256 matches the release's `SHA256SUMS.txt`. Setup
//! installers, MSI and DMG contents are never auto-run, and no step elevates
//! privileges.
//!
//! All network and disk-replacement work happens on a background thread in
//! `main.rs`; this module only provides the pure logic (settings, version
//! compare, asset selection, checksum parsing, release JSON parsing) plus the
//! blocking fetch/download/install helpers the background thread calls. Every
//! error from the automatic check is turned into a plain string for the
//! activity log — no panics, no popups when the person is offline.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/mohaaw/bcf/releases/latest";
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

const MAX_RELEASE_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_SUMS_BYTES: usize = 1024 * 1024;
const MAX_ASSET_BYTES: usize = 256 * 1024 * 1024;

/// One downloadable file attached to a GitHub release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

/// The parts of the latest GitHub release this app cares about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub html_url: String,
    pub assets: Vec<Asset>,
}

/// What the background thread reports back to the GUI through the channel.
#[derive(Clone, Debug)]
pub enum UpdateEvent {
    CheckComplete {
        manual: bool,
        outcome: Result<ReleaseInfo, String>,
    },
    InstallComplete {
        tag: String,
        outcome: Result<PathBuf, String>,
    },
}

/// The update-related choices, saved next to the appearance settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateSettings {
    /// Notify-only check at startup. Default `true` (see module docs).
    pub check_on_startup: bool,
    /// Download + install automatically (portable exe / AppImage only).
    pub auto_update: bool,
    /// Unix seconds of the last successful check; 0 = never.
    pub last_checked: u64,
    /// Version tag the person dismissed with "Later"; empty = none.
    pub dismissed: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_on_startup: true,
            auto_update: false,
            last_checked: 0,
            dismissed: String::new(),
        }
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn format_update_settings(s: &UpdateSettings) -> String {
    format!(
        "check_on_startup={}\nauto_update={}\nlast_checked={}\ndismissed={}\n",
        if s.check_on_startup { "true" } else { "false" },
        if s.auto_update { "true" } else { "false" },
        s.last_checked,
        s.dismissed.trim()
    )
}

pub fn parse_update_settings(text: &str) -> UpdateSettings {
    let mut s = UpdateSettings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "check_on_startup" => match value {
                "true" | "1" | "on" => s.check_on_startup = true,
                "false" | "0" | "off" => s.check_on_startup = false,
                _ => {}
            },
            "auto_update" => match value {
                "true" | "1" | "on" => s.auto_update = true,
                "false" | "0" | "off" => s.auto_update = false,
                _ => {}
            },
            // Garbage or overflowing values clamp back to "never checked"
            // rather than throttling the person forever.
            "last_checked" => {
                s.last_checked = value.parse::<u64>().unwrap_or(0);
            }
            "dismissed" => s.dismissed = value.to_string(),
            _ => {}
        }
    }
    s
}

/// Same config folder as `appearance.txt` (see `ui_kit::config_path`).
pub fn update_config_path() -> Option<PathBuf> {
    crate::ui_kit::config_path().map(|p| {
        p.parent()
            .map(|d| d.join("update.txt"))
            .unwrap_or_else(|| PathBuf::from("update.txt"))
    })
}

pub fn load_update_settings() -> UpdateSettings {
    update_config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse_update_settings(&s))
        .unwrap_or_default()
}

/// Best effort, like the appearance save: a read-only config folder must
/// never stop the app.
pub fn save_update_settings(s: &UpdateSettings) {
    let Some(path) = update_config_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, format_update_settings(s));
}

/// At most one automatic (successful) check per 24 hours, and only when the
/// startup check is enabled. A clock set backwards clamps to "not due".
pub fn should_auto_check(s: &UpdateSettings, now_unix: u64) -> bool {
    s.check_on_startup && now_unix.saturating_sub(s.last_checked) >= CHECK_INTERVAL_SECS
}

pub fn is_dismissed(s: &UpdateSettings, tag: &str) -> bool {
    !s.dismissed.trim().is_empty()
        && strip_version_prefix(s.dismissed.trim()) == strip_version_prefix(tag.trim())
}

/// The persistent banner shows for a newer version unless the automatic
/// check found a version the person already dismissed. A manual check
/// always reports its result, dismissed or not.
pub fn should_show_banner(s: &UpdateSettings, release: &ReleaseInfo, manual: bool) -> bool {
    manual || !is_dismissed(s, &release.tag)
}

// ---------------------------------------------------------------------------
// Version comparison (hand-written; no semver crate)
// ---------------------------------------------------------------------------

/// Strip one leading `v`/`V` (`v1.3.0` -> `1.3.0`).
pub fn strip_version_prefix(version: &str) -> &str {
    let v = version.trim();
    if let Some(rest) = v.strip_prefix('v').or_else(|| v.strip_prefix('V')) {
        rest
    } else {
        v
    }
}

/// `1.3.0` -> `v1.3.0`; already-prefixed tags are returned unchanged.
pub fn display_version(tag: &str) -> String {
    let t = tag.trim();
    if t.starts_with('v') || t.starts_with('V') {
        t.to_string()
    } else {
        format!("v{t}")
    }
}

/// The version string used in release asset names: no `v`, and no build or
/// pre-release suffix after `-`/`+` (`v1.3.0-beta.1+build` -> `1.3.0`).
pub fn version_for_asset_name(tag: &str) -> String {
    let core = strip_version_prefix(tag);
    let end = core.find(['-', '+']).unwrap_or(core.len());
    core[..end].to_string()
}

fn version_components(version: &str) -> Vec<u64> {
    let core = strip_version_prefix(version);
    let end = core.find(['-', '+']).unwrap_or(core.len());
    core[..end]
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

/// Numeric component-wise compare; missing components count as 0 and any
/// suffix after `-`/`+` is ignored (per the feature spec, so `1.2.0-beta`
/// compares equal to `1.2.0`). A candidate is "newer" only if strictly
/// greater — see [`is_newer_than`].
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let ca = version_components(a);
    let cb = version_components(b);
    let n = ca.len().max(cb.len());
    for i in 0..n {
        let ord = ca
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&cb.get(i).copied().unwrap_or(0));
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

pub fn is_newer_than(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Ordering::Greater
}

// ---------------------------------------------------------------------------
// Platform asset selection (pure, unit-tested per OS)
// ---------------------------------------------------------------------------

/// The one asset automatic install may use on `os`, if any. Windows gets the
/// portable exe (never the setup installer, never the zip); Linux gets the
/// AppImage; macOS and everything else are notify-only.
pub fn asset_name_for_version(os: &str, version: &str) -> Option<String> {
    let v = version_for_asset_name(version);
    if v.is_empty() {
        return None;
    }
    match os {
        "windows" => Some(format!("bcf-{v}-windows-x64.exe")),
        "linux" => Some(format!("bcf-{v}-linux-x64.AppImage")),
        _ => None,
    }
}

pub fn select_asset<'a>(release: &'a ReleaseInfo, os: &str) -> Option<&'a Asset> {
    let wanted = asset_name_for_version(os, &release.tag)?;
    release.assets.iter().find(|a| a.name == wanted)
}

pub fn find_asset<'a>(release: &'a ReleaseInfo, name: &str) -> Option<&'a Asset> {
    release.assets.iter().find(|a| a.name == name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoInstallDecision {
    /// `auto_update` is on and this platform/install can be replaced safely.
    Start,
    /// `auto_update` is on, but this platform/install is notify-only.
    NotifyOnly,
    /// `auto_update` is off: never download anything.
    Disabled,
}

pub fn auto_install_decision(
    os: &str,
    appimage_present: bool,
    auto_update_enabled: bool,
) -> AutoInstallDecision {
    if !auto_update_enabled {
        return AutoInstallDecision::Disabled;
    }
    match os {
        "windows" => AutoInstallDecision::Start,
        "linux" => {
            if appimage_present {
                AutoInstallDecision::Start
            } else {
                // Not running as an AppImage: replacing some other file the
                // person manages themselves would be wrong. Notify only.
                AutoInstallDecision::NotifyOnly
            }
        }
        _ => AutoInstallDecision::NotifyOnly,
    }
}

pub fn appimage_present() -> bool {
    std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty())
}

/// Honest per-platform note shown in Settings and (where relevant) the banner.
pub fn auto_update_note_for(os: &str, appimage: bool) -> &'static str {
    match os {
        "windows" => {
            "Automatic updates download the portable exe, verify its checksum, \
             replace the running exe in place and restart. The setup installer \
             is never run automatically."
        }
        "linux" => {
            if appimage {
                "Automatic updates replace the running AppImage in place after \
                 checksum verification, then restart."
            } else {
                "This copy is not running as an AppImage, so updates are \
                 notify-only here. Use “View release” to download the new AppImage."
            }
        }
        "macos" => {
            "On macOS updates are notify-only: use “View release” to download \
             and install the new version yourself."
        }
        _ => "Automatic updates are not available on this platform; use “View release”.",
    }
}

pub fn auto_update_platform_note() -> &'static str {
    auto_update_note_for(std::env::consts::OS, appimage_present())
}

// ---------------------------------------------------------------------------
// SHA256SUMS.txt parsing and hashing
// ---------------------------------------------------------------------------

pub fn sha256_hex(data: &[u8]) -> String {
    crate::firmware::sha256(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Parse `<hash> *<filename>` lines (also `<hash>  <filename>`). Handles
/// CRLF line endings (via `str::lines`), `*` binary markers, extra spaces,
/// and skips malformed lines instead of failing the whole file.
pub fn parse_sha256sums(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let Some(name) = parts.next() else { continue };
        // Filenames in our releases have no spaces, but join any remainder
        // so a stray space does not silently change the name.
        let mut filename = name.strip_prefix('*').unwrap_or(name).to_string();
        for extra in parts {
            filename.push(' ');
            filename.push_str(extra.strip_prefix('*').unwrap_or(extra));
        }
        out.push((hash.to_ascii_lowercase(), filename));
    }
    out
}

pub fn expected_sha256(sums_text: &str, filename: &str) -> Option<String> {
    parse_sha256sums(sums_text)
        .into_iter()
        .find(|(_, name)| name == filename)
        .map(|(hash, _)| hash)
}

// ---------------------------------------------------------------------------
// Signed checksums (minisign): when a public key is embedded below, the
// SHA256SUMS.txt is trusted only after its .minisig signature verifies
// (see docs/SIGNING.md). While the key is empty, the historical
// SHA-256-match-only behaviour is kept and Settings says so.
// ---------------------------------------------------------------------------

/// Embedded minisign public key: base64 of `"Ed" || key_id(8) ||
/// public_key(32)`, exactly the second line of a `minisign.pub` file.
/// Empty until the project owner generates a keypair and pastes the
/// public half here (the private half lives only in CI secrets).
pub const SIGNING_PUBLIC_KEY: &str = "";

/// The release signature file name attached next to SHA256SUMS.txt.
pub const SIGNATURE_FILE: &str = "SHA256SUMS.txt.minisig";

pub fn signing_configured() -> bool {
    !SIGNING_PUBLIC_KEY.trim().is_empty()
}

/// One honest line for Settings/About about the current trust state.
pub fn signing_status_note() -> &'static str {
    if signing_configured() {
        "Release checksums are signed (minisign/Ed25519): BCF verifies the signature over SHA256SUMS.txt before trusting any hash."
    } else {
        "No signing key is configured in this build: downloads are verified by SHA-256 match against SHA256SUMS.txt only (see docs/SIGNING.md)."
    }
}

#[cfg(test)]
const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[cfg(test)]
fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(B64_ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn base64_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                pad += 1;
            } else if pad > 0 {
                return None;
            } else {
                vals[i] = base64_value(c)?;
            }
        }
        if pad > 2 {
            return None;
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

struct Minisig {
    algorithm: [u8; 2],
    key_id: [u8; 8],
    signature: [u8; 64],
    trusted_comment: Vec<u8>,
    global_signature: [u8; 64],
}

/// Parse a `.minisig` file: comment lines plus two base64 bodies
/// (74-byte signature blob, 64-byte global signature). Tolerant of
/// CRLF, blank lines and a missing trusted comment (then only the main
/// signature is checked, matching minisign's own tolerance for legacy
/// files; files written by current minisign always carry the comment).
fn parse_minisig(text: &str) -> Option<Minisig> {
    let mut bodies: Vec<String> = Vec::new();
    let mut trusted: Vec<u8> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("trusted comment:") {
            trusted = rest.strip_prefix(' ').unwrap_or(rest).as_bytes().to_vec();
        } else if line.starts_with("untrusted comment:") || line.is_empty() {
            continue;
        } else {
            bodies.push(line.to_string());
        }
    }
    if bodies.len() != 2 {
        return None;
    }
    let raw = base64_decode(&bodies[0])?;
    let global = base64_decode(&bodies[1])?;
    if raw.len() != 74 || global.len() != 64 {
        return None;
    }
    let mut algorithm = [0u8; 2];
    algorithm.copy_from_slice(&raw[0..2]);
    let mut key_id = [0u8; 8];
    key_id.copy_from_slice(&raw[2..10]);
    let mut signature = [0u8; 64];
    signature.copy_from_slice(&raw[10..74]);
    let mut global_signature = [0u8; 64];
    global_signature.copy_from_slice(&global);
    Some(Minisig {
        algorithm,
        key_id,
        signature,
        trusted_comment: trusted,
        global_signature,
    })
}

/// Verify `message` (the exact SHA256SUMS.txt bytes) against a minisig
/// under the embedded-style public key blob. Supports the current "ED"
/// format (Ed25519 over BLAKE2b-512 of the message) and the legacy "Ed"
/// format (Ed25519 over the raw message), checks the key id, and checks
/// the trusted-comment global signature whenever one is present.
pub fn verify_minisig(
    public_key_b64: &str,
    message: &[u8],
    minisig_text: &str,
) -> Result<(), String> {
    let raw_pk = base64_decode(public_key_b64.trim())
        .ok_or_else(|| "the embedded signing key is not valid base64".to_string())?;
    if raw_pk.len() != 42 || &raw_pk[0..2] != b"Ed" {
        return Err("the embedded signing key has an unexpected shape".to_string());
    }
    let mut pk_bytes = [0u8; 32];
    pk_bytes.copy_from_slice(&raw_pk[10..42]);
    use ed25519_dalek::Verifier;
    let verifying_key = ed25519_dalek::VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|_| "the embedded signing key is not a valid Ed25519 key".to_string())?;

    let sig = parse_minisig(minisig_text)
        .ok_or_else(|| "the release signature file could not be understood".to_string())?;
    if sig.key_id != raw_pk[2..10] {
        return Err("the release signature was made by a different key".to_string());
    }
    let signed_message: Vec<u8> = if &sig.algorithm == b"ED" {
        use blake2::Digest;
        blake2::Blake2b512::digest(message).to_vec()
    } else if &sig.algorithm == b"Ed" {
        message.to_vec()
    } else {
        return Err("the release signature uses an unknown minisign algorithm".to_string());
    };
    let signature = ed25519_dalek::Signature::from_bytes(&sig.signature);
    verifying_key
        .verify(&signed_message, &signature)
        .map_err(|_| "the release signature does not match SHA256SUMS.txt".to_string())?;

    if !sig.trusted_comment.is_empty() {
        let mut global_message = sig.signature.to_vec();
        global_message.extend_from_slice(&sig.trusted_comment);
        let global = ed25519_dalek::Signature::from_bytes(&sig.global_signature);
        verifying_key
            .verify(&global_message, &global)
            .map_err(|_| "the release signature's trusted comment is forged".to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Minimal GitHub release JSON parsing (hand-written; no serde_json dep)
// ---------------------------------------------------------------------------

fn parse_json_string_at(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                match *bytes.get(i)? as char {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let hex = text.get(i + 1..i + 5)?;
                        let mut code = u32::from_str_radix(hex, 16).ok()?;
                        i += 4;
                        // Combine a surrogate pair when one follows.
                        if (0xD800..=0xDBFF).contains(&code)
                            && text.get(i + 1..i + 3) == Some("\\u")
                        {
                            if let Some(low_hex) = text.get(i + 3..i + 7) {
                                if let Ok(low) = u32::from_str_radix(low_hex, 16) {
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                        i += 6;
                                    }
                                }
                            }
                        }
                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                    }
                    _ => return None,
                }
                i += 1;
            }
            _ => {
                // Copy one UTF-8 char verbatim.
                let ch_len = utf8_len(bytes[i]);
                let end = (i + ch_len).min(bytes.len());
                out.push_str(text.get(i..end)?);
                i = end;
            }
        }
    }
    None
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >= 0xF0 {
        4
    } else if first >= 0xE0 {
        3
    } else if first >= 0xC0 {
        2
    } else {
        1
    }
}

fn extract_string_field(text: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\"");
    let at = text.find(&needle)?;
    let rest = &text[at + needle.len()..];
    let colon = rest.find(':')?;
    let after = &rest[colon + 1..];
    let value_at = after.find('"')?;
    let absolute = text.len() - after.len() + value_at;
    parse_json_string_at(text, absolute).map(|(s, _)| s)
}

/// The inside of the top-level `assets` array, respecting strings/escapes.
fn assets_array_slice(text: &str) -> Option<&str> {
    let key_at = text.find("\"assets\"")?;
    let rest = &text[key_at + "\"assets\"".len()..];
    let open_rel = rest.find('[')?;
    let open = text.len() - rest.len() + open_rel;
    let bytes = text.as_bytes();
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'[' => depth += 1,
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return text.get(open + 1..i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// Split the array contents into one substring per top-level `{...}` object.
fn split_json_objects(slice: &str) -> Vec<&str> {
    let bytes = slice.as_bytes();
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut start: Option<usize> = None;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start {
                        if let Some(obj) = slice.get(s..=i) {
                            out.push(obj);
                        }
                    }
                    start = None;
                }
            }
            _ => {}
        }
    }
    out
}

/// Parse the latest-release response. Returns `None` for malformed input
/// (missing/invalid `tag_name`) so callers can fail silently into the log.
pub fn parse_latest_release(text: &str) -> Option<ReleaseInfo> {
    let tag = extract_string_field(text, "tag_name")?;
    if tag.trim().is_empty() {
        return None;
    }
    let html_url = extract_string_field(text, "html_url").unwrap_or_default();
    let mut assets = Vec::new();
    if let Some(slice) = assets_array_slice(text) {
        for obj in split_json_objects(slice) {
            if let (Some(name), Some(url)) = (
                extract_string_field(obj, "name"),
                extract_string_field(obj, "browser_download_url"),
            ) {
                assets.push(Asset {
                    name,
                    browser_download_url: url,
                });
            }
        }
    }
    Some(ReleaseInfo {
        tag,
        html_url,
        assets,
    })
}

// ---------------------------------------------------------------------------
// Network (background thread only; never called from the GUI thread, and
// never called at all when the startup check is off and no manual check runs)
// ---------------------------------------------------------------------------

fn user_agent() -> String {
    format!("BCF/{}", env!("CARGO_PKG_VERSION"))
}

fn check_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(user_agent())
        .https_only(true)
        .build();
    ureq::Agent::new_with_config(config)
}

fn download_agent() -> ureq::Agent {
    // Downloads are tens of MB; the 15s total budget is for the small
    // release-JSON check. Connect stays at ~5s, total gets a download-sized
    // budget so a slow-but-working connection is not aborted mid-file —
    // the checksum is always verified before anything is installed.
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent(user_agent())
        .https_only(true)
        .build();
    ureq::Agent::new_with_config(config)
}

fn error_to_string(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(code) => format!("GitHub answered HTTP {code}"),
        other => other.to_string(),
    }
}

fn http_get_bytes(agent: &ureq::Agent, url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let mut res = agent.get(url).call().map_err(error_to_string)?;
    res.body_mut()
        .with_config()
        .limit(limit as u64)
        .read_to_vec()
        .map_err(error_to_string)
}

fn http_get_text(agent: &ureq::Agent, url: &str, limit: usize) -> Result<String, String> {
    let mut res = agent.get(url).call().map_err(error_to_string)?;
    res.body_mut()
        .with_config()
        .limit(limit as u64)
        .read_to_string()
        .map_err(error_to_string)
}

/// Fetch and parse the latest release. The caller (background thread) turns
/// every error into a log line: offline, rate-limited and malformed JSON
/// must never pop up or crash the automatic check.
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let agent = check_agent();
    let text = http_get_text(&agent, LATEST_RELEASE_URL, MAX_RELEASE_JSON_BYTES)?;
    parse_latest_release(&text)
        .ok_or_else(|| "the release response could not be understood".to_string())
}

/// Download an asset and verify it against the release's `SHA256SUMS.txt`.
/// Any mismatch, missing entry or missing sums file is an error and the
/// caller installs nothing — unverified bytes never touch the app.
pub fn download_verified_asset(release: &ReleaseInfo, asset: &Asset) -> Result<Vec<u8>, String> {
    let sums_asset = find_asset(release, "SHA256SUMS.txt").ok_or_else(|| {
        "this release has no SHA256SUMS.txt, so the download cannot be verified".to_string()
    })?;
    let agent = download_agent();
    let sums_bytes = http_get_bytes(&agent, &sums_asset.browser_download_url, MAX_SUMS_BYTES)?;
    // When this build has an embedded signing key, the checksums file
    // itself must verify first — a hash list from anyone else is not
    // trusted. Without a configured key the SHA-256 match below is the
    // only check, exactly as before (Settings says which state we are in).
    if signing_configured() {
        let sig_asset = find_asset(release, SIGNATURE_FILE).ok_or_else(|| {
            "this release has no SHA256SUMS.txt.minisig, so the signed checksums cannot be verified and nothing was installed"
                .to_string()
        })?;
        let sig_bytes = http_get_bytes(&agent, &sig_asset.browser_download_url, MAX_SUMS_BYTES)?;
        verify_minisig(
            SIGNING_PUBLIC_KEY,
            &sums_bytes,
            &String::from_utf8_lossy(&sig_bytes),
        )?;
    }
    let sums_text = String::from_utf8_lossy(&sums_bytes);
    let expected = expected_sha256(&sums_text, &asset.name)
        .ok_or_else(|| format!("SHA256SUMS.txt has no entry for {}", asset.name))?;
    let bytes = http_get_bytes(&agent, &asset.browser_download_url, MAX_ASSET_BYTES)?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(format!(
            "checksum mismatch for {} (expected {expected}, got {actual}); nothing was installed",
            asset.name
        ));
    }
    Ok(bytes)
}

// ---------------------------------------------------------------------------
// Install steps (background thread; GUI only spawns + exits afterwards)
// ---------------------------------------------------------------------------

fn move_file(src: &Path, dst: &Path) -> Result<(), String> {
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            // Cross-device fallback (temp dir on another drive): copy, then
            // remove the source so no half-installed state is left behind.
            std::fs::copy(src, dst).map_err(|e| {
                format!("could not move the new file into place: {e} ({rename_err})")
            })?;
            let _ = std::fs::remove_file(src);
            Ok(())
        }
    }
}

/// Windows portable swap: rename the running exe aside, move the new exe
/// into place. On any failure the old exe is renamed back and an error is
/// returned — the person is never left without a working `bcf.exe`.
pub fn swap_windows_exe(
    current_exe: &Path,
    staged: &Path,
    current_version: &str,
) -> Result<PathBuf, String> {
    let file_name = current_exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bcf.exe".to_string());
    let old_path = current_exe.with_file_name(format!("{file_name}.old-{current_version}"));
    if old_path.exists() {
        std::fs::remove_file(&old_path)
            .map_err(|e| format!("could not clear the previous backup exe: {e}"))?;
    }
    std::fs::rename(current_exe, &old_path)
        .map_err(|e| format!("could not set the running exe aside: {e}"))?;
    match move_file(staged, current_exe) {
        Ok(()) => Ok(current_exe.to_path_buf()),
        Err(e) => {
            let _ = std::fs::rename(&old_path, current_exe);
            Err(format!("{e}; the previous version was restored"))
        }
    }
}

/// Linux AppImage swap: the staged file lives in the same directory as the
/// target, is made executable, then is atomically renamed over `$APPIMAGE`.
/// The running AppImage keeps its old inode; the path now points at the new
/// file in one step, with no half-written target at any moment.
pub fn replace_linux_appimage(staged: &Path, target: &Path) -> Result<PathBuf, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("could not make the new AppImage executable: {e}"))?;
    }
    match std::fs::rename(staged, target) {
        Ok(()) => Ok(target.to_path_buf()),
        Err(e) => {
            let _ = std::fs::remove_file(staged);
            Err(format!("could not replace the AppImage: {e}"))
        }
    }
}

/// Stage already-verified bytes and swap them into place for `os`. Split
/// from the download so the swap logic is unit-testable with synthetic files
/// and no network.
pub fn install_downloaded_bytes(
    bytes: &[u8],
    release: &ReleaseInfo,
    os: &str,
    current_exe: &Path,
    appimage: Option<&Path>,
) -> Result<PathBuf, String> {
    let version = version_for_asset_name(&release.tag);
    match os {
        "windows" => {
            let staged = std::env::temp_dir().join(format!("bcf-update-{version}.exe"));
            std::fs::write(&staged, bytes)
                .map_err(|e| format!("could not write the downloaded update: {e}"))?;
            match swap_windows_exe(current_exe, &staged, env!("CARGO_PKG_VERSION")) {
                Ok(path) => Ok(path),
                Err(e) => {
                    let _ = std::fs::remove_file(&staged);
                    Err(e)
                }
            }
        }
        "linux" => {
            let target = appimage.ok_or_else(|| {
                "this copy is not running as an AppImage, so it cannot update itself".to_string()
            })?;
            let dir = target
                .parent()
                .ok_or_else(|| "the AppImage path has no folder".to_string())?;
            let staged = dir.join(format!(".bcf-update-{version}.tmp"));
            std::fs::write(&staged, bytes)
                .map_err(|e| format!("could not write the downloaded update: {e}"))?;
            replace_linux_appimage(&staged, target)
        }
        _ => Err("automatic install is not available on this platform".to_string()),
    }
}

/// Full automatic install for the current platform: pick the platform asset,
/// download + verify it, then swap. The GUI spawns the returned path and
/// exits after showing the "updated — restarting" toast.
pub fn download_and_install(release: &ReleaseInfo) -> Result<PathBuf, String> {
    let os = std::env::consts::OS;
    let asset = select_asset(release, os)
        .cloned()
        .ok_or_else(|| "no automatic update file for this platform in this release".to_string())?;
    let bytes = download_verified_asset(release, &asset)?;
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("could not find the running program file: {e}"))?;
    let appimage = std::env::var_os("APPIMAGE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    install_downloaded_bytes(&bytes, release, os, &current_exe, appimage.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare_table() {
        // (candidate, current, expected newer?)
        let cases: [(&str, &str, bool); 12] = [
            ("1.2.0", "1.2.0", false),  // equal is not newer
            ("v1.2.0", "1.2.0", false), // v-prefix, equal
            ("1.2.0", "v1.2.0", false),
            ("1.1.9", "1.2.0", false), // older
            ("0.9.9", "1.2.0", false),
            ("1.2.1", "1.2.0", true),  // newer patch
            ("v1.3.0", "1.2.0", true), // newer minor, v-prefix
            ("2.0.0", "1.9.9", true),  // newer major
            ("1.2", "1.2.0", false),   // missing part = 0, equal
            ("1.2.1", "1.2", true),    // missing part = 0, newer
            ("1.2.0", "1.2", false),
            ("v1.10.0", "1.9.0", true), // numeric, not lexical
        ];
        for (cand, cur, newer) in cases {
            assert_eq!(
                is_newer_than(cand, cur),
                newer,
                "is_newer_than({cand:?}, {cur:?})"
            );
        }
        assert_eq!(compare_versions("1.2.0-beta.1", "1.2.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.2.0+build42", "1.2.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.2.0", "1.2.1"), Ordering::Less);
        assert_eq!(display_version("1.3.0"), "v1.3.0");
        assert_eq!(display_version("v1.3.0"), "v1.3.0");
        assert_eq!(version_for_asset_name("v1.3.0-beta+1"), "1.3.0");
    }

    fn fake_release() -> ReleaseInfo {
        let asset = |name: &str| Asset {
            name: name.to_string(),
            browser_download_url: format!("https://example.invalid/{name}"),
        };
        ReleaseInfo {
            tag: "v1.3.0".to_string(),
            html_url: "https://example.invalid/releases/v1.3.0".to_string(),
            assets: vec![
                asset("bcf-1.3.0-windows-x64-setup.exe"),
                asset("bcf-1.3.0-windows-x64.exe"),
                asset("bcf-1.3.0-windows-x64.zip"),
                asset("bcf-1.3.0-macos.dmg"),
                asset("bcf-1.3.0-macos-universal.zip"),
                asset("bcf-1.3.0-linux-x64.AppImage"),
                asset("bcf-1.3.0-linux-x64.tar.gz"),
                asset("SHA256SUMS.txt"),
            ],
        }
    }

    #[test]
    fn asset_selection_per_os() {
        let r = fake_release();
        assert_eq!(
            select_asset(&r, "windows").map(|a| a.name.as_str()),
            Some("bcf-1.3.0-windows-x64.exe") // portable only, never setup/zip
        );
        assert_eq!(
            select_asset(&r, "linux").map(|a| a.name.as_str()),
            Some("bcf-1.3.0-linux-x64.AppImage")
        );
        assert_eq!(select_asset(&r, "macos"), None); // notify-only on macOS
        assert_eq!(select_asset(&r, "freebsd"), None);
        let mut missing = fake_release();
        missing
            .assets
            .retain(|a| a.name != "bcf-1.3.0-windows-x64.exe");
        assert_eq!(select_asset(&missing, "windows"), None);
        assert_eq!(
            auto_install_decision("windows", false, true),
            AutoInstallDecision::Start
        );
        assert_eq!(
            auto_install_decision("linux", true, true),
            AutoInstallDecision::Start
        );
        assert_eq!(
            auto_install_decision("linux", false, true),
            AutoInstallDecision::NotifyOnly
        );
        assert_eq!(
            auto_install_decision("macos", false, true),
            AutoInstallDecision::NotifyOnly
        );
        assert_eq!(
            auto_install_decision("windows", false, false),
            AutoInstallDecision::Disabled
        );
    }

    #[test]
    fn sha256sums_parsing_incl_crlf() {
        let h1 = "a".repeat(64);
        let h2 = "0123456789abcdef".repeat(4);
        let text = format!(
            "{h1} *bcf-1.3.0-windows-x64.exe\r\n{h2}  bcf-1.3.0-linux-x64.AppImage\r\nnot a sums line\r\n\r\n{} *SHA256SUMS.txt\r\n",
            "f".repeat(64)
        );
        let parsed = parse_sha256sums(&text);
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            expected_sha256(&text, "bcf-1.3.0-windows-x64.exe").as_deref(),
            Some(h1.as_str())
        );
        assert_eq!(
            expected_sha256(&text, "bcf-1.3.0-linux-x64.AppImage").as_deref(),
            Some(h2.as_str())
        );
        assert_eq!(expected_sha256(&text, "nope.zip"), None);
        // Known vector through the shared firmware hash.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn update_settings_round_trip_and_clamps() {
        let s = UpdateSettings {
            check_on_startup: false,
            auto_update: true,
            last_checked: 1_700_000_000,
            dismissed: "v1.3.0".to_string(),
        };
        assert_eq!(parse_update_settings(&format_update_settings(&s)), s);
        let d = parse_update_settings("");
        assert_eq!(d, UpdateSettings::default());
        assert!(d.check_on_startup); // documented default: notify check on
        assert!(!d.auto_update);
        // Garbage values clamp instead of breaking the settings.
        let g = parse_update_settings(
            "check_on_startup=banana\nauto_update=yes\nlast_checked=99999999999999999999\ndismissed=\n",
        );
        assert!(g.check_on_startup);
        assert!(!g.auto_update);
        assert_eq!(g.last_checked, 0);
        let off = parse_update_settings("check_on_startup=false\nlast_checked=42\n");
        assert!(!off.check_on_startup);
        assert_eq!(off.last_checked, 42);
    }

    #[test]
    fn throttle_and_dismiss_logic() {
        let mut s = UpdateSettings {
            last_checked: 1_000_000,
            ..Default::default()
        };
        assert!(!should_auto_check(&s, 1_000_000));
        assert!(!should_auto_check(&s, 1_000_000 + CHECK_INTERVAL_SECS - 1));
        assert!(should_auto_check(&s, 1_000_000 + CHECK_INTERVAL_SECS));
        assert!(should_auto_check(&s, 1_000_000 + CHECK_INTERVAL_SECS + 60));
        // Clock moved backwards: not due, no panic, no negative wrap.
        assert!(!should_auto_check(&s, 500_000));
        // Startup check off = never due (and zero network calls).
        s.check_on_startup = false;
        assert!(!should_auto_check(&s, 9_999_999_999));

        let s2 = UpdateSettings {
            dismissed: "v1.3.0".to_string(),
            ..Default::default()
        };
        let r = fake_release();
        assert!(is_dismissed(&s2, "v1.3.0"));
        assert!(is_dismissed(&s2, "1.3.0")); // v-prefix-insensitive
        assert!(!is_dismissed(&s2, "v1.4.0"));
        assert!(!should_show_banner(&s2, &r, false)); // auto: suppressed
        assert!(should_show_banner(&s2, &r, true)); // manual: always reports
    }

    #[test]
    fn release_json_parsing_synthetic_and_malformed() {
        let json = r#"{
          "tag_name": "v1.3.0",
          "html_url": "https://github.com/mohaaw/bcf/releases/tag/v1.3.0",
          "assets": [
            {"name": "bcf-1.3.0-windows-x64.exe",
             "url": "https://api.github.com/x",
             "browser_download_url": "https://github.com/mohaaw/bcf/releases/download/v1.3.0/bcf-1.3.0-windows-x64.exe"},
            {"browser_download_url": "https://example.invalid/sums",
             "name": "SHA256SUMS.txt"}
          ]
        }"#;
        let r = parse_latest_release(json).expect("synthetic release parses");
        assert_eq!(r.tag, "v1.3.0");
        assert!(r.html_url.ends_with("/tag/v1.3.0"));
        assert_eq!(r.assets.len(), 2);
        assert_eq!(r.assets[0].name, "bcf-1.3.0-windows-x64.exe");
        assert!(r.assets[0].browser_download_url.contains("download"));
        assert_eq!(r.assets[1].name, "SHA256SUMS.txt");
        // Malformed / missing tag must be rejected, never guessed.
        assert_eq!(parse_latest_release("{}"), None);
        assert_eq!(parse_latest_release("not json at all"), None);
        assert_eq!(parse_latest_release(r#"{"tag_name": ""}"#), None);
        // No assets array is fine: tag + link still parse.
        let bare =
            parse_latest_release(r#"{"tag_name":"v2.0.0","html_url":"https://example.invalid/x"}"#)
                .expect("bare release parses");
        assert_eq!(bare.tag, "v2.0.0");
        assert!(bare.assets.is_empty());
    }

    fn temp_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "bcf-updater-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn windows_swap_replaces_and_keeps_backup() {
        let dir = temp_test_dir("winswap");
        let current = dir.join("bcf.exe");
        let staged = dir.join("bcf-update-1.3.0.exe");
        std::fs::write(&current, b"old-bytes").unwrap();
        std::fs::write(&staged, b"new-bytes").unwrap();
        let restarted = swap_windows_exe(&current, &staged, "1.2.0").unwrap();
        assert_eq!(restarted, current);
        assert_eq!(std::fs::read(&current).unwrap(), b"new-bytes");
        assert_eq!(
            std::fs::read(dir.join("bcf.exe.old-1.2.0")).unwrap(),
            b"old-bytes"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_swap_restores_old_exe_on_failure() {
        let dir = temp_test_dir("winrestore");
        let current = dir.join("bcf.exe");
        let staged = dir.join("missing-staged.exe");
        std::fs::write(&current, b"old-bytes").unwrap();
        assert!(swap_windows_exe(&current, &staged, "1.2.0").is_err());
        assert_eq!(std::fs::read(&current).unwrap(), b"old-bytes");
        assert!(!dir.join("bcf.exe.old-1.2.0").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn linux_replace_is_atomic_and_executable() {
        let dir = temp_test_dir("linuxreplace");
        let target = dir.join("bcf-1.2.0-linux-x64.AppImage");
        let staged = dir.join(".bcf-update-1.3.0.tmp");
        std::fs::write(&target, b"old-appimage").unwrap();
        std::fs::write(&staged, b"new-appimage").unwrap();
        let out = replace_linux_appimage(&staged, &target).unwrap();
        assert_eq!(out, target);
        assert_eq!(std::fs::read(&target).unwrap(), b"new-appimage");
        assert!(!staged.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&target).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_bytes_refuses_notify_only_platforms() {
        let r = fake_release();
        let exe = Path::new("bcf.exe");
        assert!(install_downloaded_bytes(b"x", &r, "macos", exe, None).is_err());
        assert!(install_downloaded_bytes(b"x", &r, "linux", exe, None).is_err());
    }

    #[test]
    fn minisig_verifies_with_throwaway_test_key() {
        use ed25519_dalek::Signer;
        // Throwaway deterministic test keypair — never a production key.
        let signing = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let key_id = [0xABu8; 8];
        let mut pk_blob = Vec::new();
        pk_blob.extend_from_slice(b"Ed");
        pk_blob.extend_from_slice(&key_id);
        pk_blob.extend_from_slice(&signing.verifying_key().to_bytes());
        let public_b64 = base64_encode(&pk_blob);

        let message = b"abc123 *bcf-1.3.0-windows-x64.exe\n";
        let trusted = "timestamp:1700000000\tBCF test signature";
        let make_minisig = |algorithm: &[u8; 2], signed: &[u8]| -> String {
            let signature = signing.sign(signed);
            let mut blob = Vec::new();
            blob.extend_from_slice(algorithm);
            blob.extend_from_slice(&key_id);
            blob.extend_from_slice(&signature.to_bytes());
            let mut global_msg = signature.to_bytes().to_vec();
            global_msg.extend_from_slice(trusted.as_bytes());
            let global = signing.sign(&global_msg);
            format!(
                "untrusted comment: signature from minisign secret key\n{}\ntrusted comment: {}\n{}\n",
                base64_encode(&blob),
                trusted,
                base64_encode(&global.to_bytes())
            )
        };

        // Current "ED" format: sign BLAKE2b-512(message).
        use blake2::Digest;
        let digest = blake2::Blake2b512::digest(message);
        let minisig = make_minisig(b"ED", &digest);
        assert!(verify_minisig(&public_b64, message, &minisig).is_ok());
        // Tampered message and wrong key are both rejected.
        assert!(verify_minisig(
            &public_b64,
            b"deadbeef *bcf-1.3.0-windows-x64.exe\n",
            &minisig
        )
        .is_err());
        let other = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
        let mut other_blob = Vec::new();
        other_blob.extend_from_slice(b"Ed");
        other_blob.extend_from_slice(&key_id);
        other_blob.extend_from_slice(&other.verifying_key().to_bytes());
        assert!(verify_minisig(&base64_encode(&other_blob), message, &minisig).is_err());
        // Legacy "Ed" format signs the raw message.
        let legacy = make_minisig(b"Ed", message);
        assert!(verify_minisig(&public_b64, message, &legacy).is_ok());
        // Truncated / forged-comment files are rejected.
        assert!(verify_minisig(&public_b64, message, "garbage\n").is_err());
        let forged = minisig.replace("timestamp:1700000000", "timestamp:1900000000");
        assert!(verify_minisig(&public_b64, message, &forged).is_err());
        // The shipped build has no key configured yet, and says so.
        assert!(!signing_configured());
        assert!(signing_status_note().contains("SHA-256 match"));
    }
}
