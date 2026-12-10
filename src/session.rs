//! Workspace sessions, the unified undo/redo stack, and the pure batch
//! helpers behind the Tools tab (Sprint N).
//!
//! Sessions store *paths plus SHA-256 hashes*, never dump bytes: on
//! load the files are re-read and a changed or vanished file is warned
//! about instead of silently trusted. Undo snapshots are in-memory
//! copies of the working image taken before each edit operation, capped
//! by count and total bytes.

use crate::firmware::{self, FirmwareImage};
use crate::json::Json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Session file (JSON, user-chosen path)
// ---------------------------------------------------------------------------

pub const SESSION_VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SessionEntry {
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Session {
    pub image: Option<SessionEntry>,
    pub compare: Option<SessionEntry>,
    pub compare_third: Option<SessionEntry>,
    pub active_tab: String,
    pub notes: String,
}

fn entry_json(entry: &Option<SessionEntry>) -> Json {
    match entry {
        Some(e) => Json::obj(vec![
            ("path".into(), Json::text(e.path.clone())),
            ("sha256".into(), Json::text(e.sha256.clone())),
        ]),
        None => Json::null(),
    }
}

fn entry_from_json(value: Option<&Json>) -> Option<SessionEntry> {
    let obj = value?;
    let path = obj.get("path")?.as_str()?.to_string();
    let sha256 = obj
        .get("sha256")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    Some(SessionEntry { path, sha256 })
}

impl Session {
    pub fn to_json(&self) -> String {
        let root = Json::obj(vec![
            ("bcf_session".into(), Json::uint(SESSION_VERSION)),
            ("image".into(), entry_json(&self.image)),
            ("compare".into(), entry_json(&self.compare)),
            ("compare_third".into(), entry_json(&self.compare_third)),
            ("active_tab".into(), Json::text(self.active_tab.clone())),
            ("notes".into(), Json::text(self.notes.clone())),
        ]);
        crate::json::stringify(&root, true)
    }

    pub fn from_json(text: &str) -> Result<Session, String> {
        let root = crate::json::parse(text).map_err(|e| format!("not a BCF session file: {e}"))?;
        let version = root
            .get("bcf_session")
            .and_then(Json::as_u64)
            .ok_or_else(|| "not a BCF session file (missing bcf_session)".to_string())?;
        if version != SESSION_VERSION {
            return Err(format!(
                "this session file is version {version}, but this BCF understands version {SESSION_VERSION}"
            ));
        }
        Ok(Session {
            image: entry_from_json(root.get("image")),
            compare: entry_from_json(root.get("compare")),
            compare_third: entry_from_json(root.get("compare_third")),
            active_tab: root
                .get("active_tab")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            notes: root
                .get("notes")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
        })
    }

    /// Build a session from the currently open images.
    pub fn capture(
        image: Option<&FirmwareImage>,
        compare: Option<&FirmwareImage>,
        compare_third: Option<&FirmwareImage>,
        active_tab: &str,
        notes: &str,
    ) -> Session {
        let entry = |img: Option<&FirmwareImage>| {
            img.map(|i| SessionEntry {
                path: i.path.display().to_string(),
                sha256: i.checksums.sha256_hex(),
            })
        };
        Session {
            image: entry(image),
            compare: entry(compare),
            compare_third: entry(compare_third),
            active_tab: active_tab.to_string(),
            notes: notes.to_string(),
        }
    }

    /// Re-read every referenced file and report what changed or vanished.
    /// Returns human-readable warnings (empty = everything matches).
    pub fn verify_files(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        for (label, entry) in [
            ("main image", &self.image),
            ("comparison image", &self.compare),
            ("third comparison image", &self.compare_third),
        ] {
            let Some(entry) = entry else { continue };
            match std::fs::read(&entry.path) {
                Ok(bytes) => {
                    let now = crate::updater::sha256_hex(&bytes);
                    if !entry.sha256.is_empty() && now != entry.sha256 {
                        warnings.push(format!(
                            "The {label} '{}' changed since the session was saved (hash differs). BCF will open the current contents — check it is the file you expect.",
                            Path::new(&entry.path)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| entry.path.clone())
                        ));
                    }
                }
                Err(_) => {
                    warnings.push(format!(
                        "The {label} '{}' could not be read (missing or moved). It was skipped.",
                        Path::new(&entry.path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| entry.path.clone())
                    ));
                }
            }
        }
        warnings
    }

    /// Read back the bytes for one entry (used by Load after verify).
    pub fn read_entry(entry: &SessionEntry) -> Option<Vec<u8>> {
        std::fs::read(&entry.path).ok()
    }
}

// ---------------------------------------------------------------------------
// Unified undo/redo (snapshot stack)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub label: String,
    pub path: PathBuf,
    pub data: Vec<u8>,
}

/// Snapshot-based edit stack: each mutating operation pushes the image
/// as it was *before* the edit. Capped at the last 8 snapshots or about
/// 512 MiB of retained bytes, whichever comes first.
pub struct EditStack {
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    max_count: usize,
    max_bytes: usize,
}

impl Default for EditStack {
    fn default() -> Self {
        Self::new()
    }
}

impl EditStack {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_count: 8,
            max_bytes: 512 * 1024 * 1024,
        }
    }

    fn total_bytes(stack: &[Snapshot]) -> usize {
        stack.iter().map(|s| s.data.len()).sum()
    }

    fn evict(stack: &mut Vec<Snapshot>, max_count: usize, max_bytes: usize) {
        while stack.len() > max_count || Self::total_bytes(stack) > max_bytes {
            if stack.is_empty() {
                break;
            }
            stack.remove(0);
        }
    }

    /// Record the pre-edit image. Any redo future is discarded.
    pub fn push(&mut self, label: impl Into<String>, path: PathBuf, data: Vec<u8>) {
        self.redo_stack.clear();
        self.undo_stack.push(Snapshot {
            label: label.into(),
            path,
            data,
        });
        Self::evict(&mut self.undo_stack, self.max_count, self.max_bytes);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|s| s.label.as_str())
    }

    /// Pop the last pre-edit snapshot; `current` becomes redoable under
    /// the same label (so "Redo: <op>" reads naturally).
    pub fn undo(&mut self, mut current: Snapshot) -> Option<Snapshot> {
        let prev = self.undo_stack.pop()?;
        current.label = prev.label.clone();
        self.redo_stack.push(current);
        Self::evict(&mut self.redo_stack, self.max_count, self.max_bytes);
        Some(prev)
    }

    /// Re-apply the last undone state; `current` becomes undoable again.
    pub fn redo(&mut self, mut current: Snapshot) -> Option<Snapshot> {
        let next = self.redo_stack.pop()?;
        current.label = next.label.clone();
        self.undo_stack.push(current);
        Self::evict(&mut self.undo_stack, self.max_count, self.max_bytes);
        Some(next)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn depth(&self) -> (usize, usize) {
        (self.undo_stack.len(), self.redo_stack.len())
    }
}

// ---------------------------------------------------------------------------
// Batch helpers (pure; the GUI runs them on a background thread)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct BatchRow {
    pub name: String,
    pub size: usize,
    pub sha256_prefix: String,
    pub platform: String,
    pub regions: usize,
    pub volumes: usize,
    pub warnings: usize,
    /// Bytes differing from the reference image (compare mode), if any.
    pub changed_vs_reference: Option<usize>,
}

pub fn batch_csv(rows: &[BatchRow]) -> String {
    fn cell(s: &str) -> String {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    let mut out = String::from(
        "name,size,sha256_prefix,platform,regions,volumes,warnings,changed_vs_reference\n",
    );
    for r in rows {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            cell(&r.name),
            r.size,
            cell(&r.sha256_prefix),
            cell(&r.platform),
            r.regions,
            r.volumes,
            r.warnings,
            r.changed_vs_reference
                .map(|n| n.to_string())
                .unwrap_or_default()
        ));
    }
    out
}

/// Firmware-like file extensions the batch scanner considers.
const BATCH_EXTENSIONS: [&str; 9] = [
    "bin", "rom", "fd", "cap", "exe", "dat", "img", "fw", "capsule",
];

pub fn is_batch_candidate(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => BATCH_EXTENSIONS
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known)),
        None => false,
    }
}

/// List candidate files in `dir` (non-recursive), sorted by name and
/// capped so a huge folder cannot stall the app.
pub fn list_batch_files(dir: &Path, cap: usize) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && is_batch_candidate(&path) {
            files.push(path);
        }
    }
    files.sort();
    files.truncate(cap);
    files
}

fn row_for(path: &Path, data: &[u8], reference: Option<&[u8]>) -> BatchRow {
    let img = firmware::analyze(path, data.to_vec());
    BatchRow {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        size: img.size(),
        sha256_prefix: img.checksums.sha256_hex()[..16].to_string(),
        platform: img.platform.label().to_string(),
        regions: img.regions.len(),
        volumes: img.volumes.len(),
        warnings: img.warnings.len(),
        changed_vs_reference: reference.map(|r| firmware::compare(r, data).changed),
    }
}

/// Analyse every candidate file in `dir`. When `reference` is given,
/// each row also counts bytes differing from it. Stops early (returning
/// what it has) when `cancel` is set.
pub fn analyze_folder(dir: &Path, reference: Option<&[u8]>, cancel: &AtomicBool) -> Vec<BatchRow> {
    let mut rows = Vec::new();
    for path in list_batch_files(dir, 2000) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match std::fs::read(&path) {
            Ok(data) => rows.push(row_for(&path, &data, reference)),
            Err(_) => rows.push(BatchRow {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                size: 0,
                sha256_prefix: String::new(),
                platform: "unreadable".to_string(),
                regions: 0,
                volumes: 0,
                warnings: 1,
                changed_vs_reference: None,
            }),
        }
    }
    rows
}

/// Extract one descriptor region (by case-insensitive name or numeric
/// index) from image bytes, if present.
pub fn extract_region_by_name(path: &Path, data: &[u8], region: &str) -> Option<(String, Vec<u8>)> {
    let img = firmware::analyze(path, data.to_vec());
    let wanted = region.trim();
    let found = if let Ok(index) = wanted.parse::<u8>() {
        img.regions.iter().find(|r| r.index == index)
    } else {
        img.regions
            .iter()
            .find(|r| r.name.eq_ignore_ascii_case(wanted))
    }?;
    let name = format!(
        "{}_{}",
        sanitize_stem(&path.display().to_string()),
        found.file_name()
    );
    Some((name, firmware::extract_region(data, found).to_vec()))
}

/// Extract the first stock-builder blob whose kind contains `kind`
/// (case-insensitive), if any.
pub fn extract_blob_by_kind(data: &[u8], kind: &str) -> Option<Vec<u8>> {
    let needle = kind.trim().to_ascii_lowercase();
    let blobs = crate::toolkit::find_blobs(data);
    let blob = blobs
        .iter()
        .find(|b| b.kind.to_ascii_lowercase().contains(&needle))?;
    Some(crate::toolkit::extract_blob(data, blob))
}

/// Collision-safe output file name inside `dir` for `wanted`.
pub fn collision_safe_name(dir: &Path, wanted: &str) -> PathBuf {
    let base = Path::new(wanted)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output.bin".to_string());
    let mut candidate = dir.join(&base);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(&base)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    let ext = Path::new(&base)
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 1u32;
    loop {
        candidate = dir.join(format!("{stem}-{n}{ext}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

fn sanitize_stem(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "image".to_string()
    } else {
        cleaned
    }
}

/// Batch-extract one region (or blob kind when `region` looks like a
/// blob kind is handled by the caller) from every candidate file in
/// `dir` into `out_dir`. Returns (written files, skipped count).
/// Collision-safe names; never overwrites an existing file.
pub fn batch_extract(
    dir: &Path,
    out_dir: &Path,
    region: &str,
    cancel: &AtomicBool,
) -> (Vec<PathBuf>, BTreeSet<String>) {
    let mut written = Vec::new();
    let mut skipped: BTreeSet<String> = BTreeSet::new();
    let _ = std::fs::create_dir_all(out_dir);
    for path in list_batch_files(dir, 2000) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Ok(data) = std::fs::read(&path) else {
            skipped.insert(name);
            continue;
        };
        let extracted = extract_region_by_name(&path, &data, region)
            .or_else(|| extract_blob_by_kind(&data, region).map(|b| (format!("{name}.blob"), b)));
        match extracted {
            Some((out_name, bytes)) => {
                let dest = collision_safe_name(out_dir, &out_name);
                if std::fs::write(&dest, &bytes).is_ok() {
                    written.push(dest);
                } else {
                    skipped.insert(name);
                }
            }
            None => {
                skipped.insert(name);
            }
        }
    }
    (written, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn session_json_round_trip() {
        let session = Session {
            image: Some(SessionEntry {
                path: "/tmp/a.bin".into(),
                sha256: "aa".repeat(32),
            }),
            compare: None,
            compare_third: Some(SessionEntry {
                path: "/tmp/c.bin".into(),
                sha256: "cc".repeat(32),
            }),
            active_tab: "Compare".into(),
            notes: "check ME region\nsecond line".into(),
        };
        let text = session.to_json();
        let back = Session::from_json(&text).expect("round trip");
        assert_eq!(back, session);
    }

    #[test]
    fn session_rejects_foreign_and_newer_files() {
        assert!(Session::from_json("{}").is_err());
        assert!(Session::from_json("not json").is_err());
        assert!(Session::from_json(r#"{"bcf_session":99}"#).is_err());
    }

    #[test]
    fn session_verify_detects_missing_and_changed() {
        let dir = std::env::temp_dir().join("bcf-session-test");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("img.bin");
        std::fs::write(&file, b"v1").unwrap();
        let session = Session {
            image: Some(SessionEntry {
                path: file.display().to_string(),
                sha256: crate::updater::sha256_hex(b"v1"),
            }),
            ..Default::default()
        };
        assert!(session.verify_files().is_empty());
        std::fs::write(&file, b"v2-changed").unwrap();
        let warnings = session.verify_files();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("changed"));
        let _ = std::fs::remove_file(&file);
        let warnings = session.verify_files();
        assert!(warnings[0].contains("could not be read"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn edit_stack_undo_redo_and_caps() {
        let mut stack = EditStack::new();
        assert!(!stack.can_undo());
        for i in 0..10u8 {
            stack.push(format!("op{i}"), PathBuf::from("x.bin"), vec![i; 16]);
        }
        // Cap: last 8 snapshots.
        assert_eq!(stack.depth(), (8, 0));
        let current = Snapshot {
            label: "current".into(),
            path: PathBuf::from("x.bin"),
            data: vec![99u8; 16],
        };
        let prev = stack.undo(current.clone()).expect("undo");
        assert_eq!(prev.data, vec![9u8; 16]);
        assert_eq!(prev.label, "op9");
        assert!(stack.can_redo());
        let _ = stack.undo(Snapshot {
            label: "op9-state".into(),
            path: PathBuf::from("x.bin"),
            data: vec![9u8; 16],
        });
        let next = stack.redo(prev.clone()).expect("redo");
        assert_eq!(next.data, vec![9u8; 16]);
        // A fresh push discards the redo future.
        stack.push("new op", PathBuf::from("x.bin"), vec![1u8; 4]);
        assert!(!stack.can_redo());
    }

    #[test]
    fn edit_stack_evicts_by_bytes() {
        let mut stack = EditStack {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_count: 100,
            max_bytes: 100,
        };
        for _ in 0..5 {
            stack.push("big", PathBuf::from("x.bin"), vec![0u8; 60]);
        }
        assert_eq!(stack.depth().0, 1, "360 bytes must evict down to the cap");
    }

    #[test]
    fn batch_csv_escapes_cells() {
        let rows = vec![BatchRow {
            name: "a,b\"c.bin".into(),
            size: 3,
            sha256_prefix: "abc".into(),
            platform: "Raw".into(),
            regions: 0,
            volumes: 0,
            warnings: 0,
            changed_vs_reference: Some(2),
        }];
        let csv = batch_csv(&rows);
        assert!(csv.contains("\"a,b\"\"c.bin\""));
        assert!(csv.ends_with(",2\n"));
    }

    #[test]
    fn collision_safe_names_never_overwrite() {
        let dir = std::env::temp_dir().join("bcf-collision-test");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("out.bin"), b"x").unwrap();
        std::fs::write(dir.join("out-1.bin"), b"x").unwrap();
        let safe = collision_safe_name(&dir, "some/other/out.bin");
        assert_eq!(safe.file_name().unwrap().to_string_lossy(), "out-2.bin");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn batch_folder_round_trip_on_synthetic_files() {
        let dir = std::env::temp_dir().join("bcf-batch-test");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("one.bin"), vec![0xFFu8; 4096]).unwrap();
        std::fs::write(dir.join("two.bin"), vec![0x55u8; 2048]).unwrap();
        std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();
        let cancel = AtomicBool::new(false);
        let rows = analyze_folder(&dir, Some(&vec![0xFFu8; 4096]), &cancel);
        assert_eq!(rows.len(), 2);
        let one = rows.iter().find(|r| r.name == "one.bin").unwrap();
        assert_eq!(one.changed_vs_reference, Some(0));
        let two = rows.iter().find(|r| r.name == "two.bin").unwrap();
        assert!(two.changed_vs_reference.unwrap() > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
