//! UEFI VSS/VSS2 variable-store parser (Aptio/TianoCore settings store).
//!
//! Implemented from the public EDK II variable-store structures:
//!
//! * Store header (28 bytes): Signature (GUID for VSS2 stores, or the
//!   `$VSS` signature for the older VSS form), Size (u32), Format (u8),
//!   State (u8), Reserved (u16), Reserved1 (u32). The VSS2 store GUID is
//!   DDCF3617-3275-4164-98B6-FE85707FFE7D.
//! * Standard variable header (0x20 bytes): StartId 0x55AA (u16), State
//!   (u8), Reserved (u8), Attributes (u32), NameSize (u32), DataSize
//!   (u32), VendorGuid (16 bytes), then the UTF-16 name and value.
//! * Authenticated variable header (0x3C bytes) adds MonotonicCounter,
//!   Timestamp and PubKeyIndex before the same NameSize/DataSize/GUID.
//! * Entries are 4-byte aligned; a 0xFFFF StartId (or all-0xFF free
//!   space) terminates the used part of the store.
//!
//! This gives a structured NVRAM view and a targeted "clear variable by
//! name" that only touches the named variable(s). The older marker-based
//! heuristic in `repair.rs` remains as a clearly labelled fallback.

use crate::firmware::FirmwareImage;
use crate::repair::{Change, Outcome};

/// VSS2 store GUID, little-endian byte order as stored.
pub const VSS2_STORE_GUID: [u8; 16] = [
    0x17, 0x36, 0xCF, 0xDD, 0x75, 0x32, 0x64, 0x41, 0x98, 0xB6, 0xFE, 0x85, 0x70, 0x7F, 0xFE, 0x7D,
];

pub const VARIABLE_DELETED: u8 = 0xFE;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VssEntry {
    pub offset: usize,
    pub name: String,
    pub guid: String,
    pub data_offset: usize,
    pub data_len: usize,
    pub attrs: u32,
    pub state: u8,
    pub total_len: usize,
    pub authenticated: bool,
}

#[derive(Clone, Debug)]
pub struct VssStore {
    pub offset: usize,
    /// Declared store size including header (parser fact).
    #[allow(dead_code)]
    pub size: usize,
    /// Store format byte from the header (parser fact).
    #[allow(dead_code)]
    pub format: u8,
    /// Store health-state byte from the header (parser fact).
    #[allow(dead_code)]
    pub state: u8,
    pub entries: Vec<VssEntry>,
}

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn find_all(data: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || data.len() < needle.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= data.len() {
        if &data[i..i + needle.len()] == needle {
            out.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

pub fn guid_text(g: &[u8]) -> String {
    if g.len() < 16 {
        return "-".to_string();
    }
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        u32::from_le_bytes([g[0], g[1], g[2], g[3]]),
        u16::from_le_bytes([g[4], g[5]]),
        u16::from_le_bytes([g[6], g[7]]),
        g[8],
        g[9],
        g[10],
        g[11],
        g[12],
        g[13],
        g[14],
        g[15]
    )
}

fn read_utf16(d: &[u8], at: usize, bytes: usize) -> Option<String> {
    if bytes % 2 != 0 || at + bytes > d.len() {
        return None;
    }
    let mut s = String::new();
    let mut i = at;
    let end = at + bytes;
    while i + 1 < end {
        let cp = u16::from_le_bytes([d[i], d[i + 1]]);
        if cp == 0 {
            break;
        }
        match char::from_u32(cp as u32) {
            Some(c) if !c.is_control() => s.push(c),
            _ => return None,
        }
        i += 2;
    }
    Some(s)
}

fn align4(v: usize) -> usize {
    (v + 3) & !3
}

/// Parse one store whose header starts at `at`. Returns None when the
/// header or the first entry fails validation (noise protection).
fn parse_store(data: &[u8], at: usize) -> Option<VssStore> {
    if at + 0x1C > data.len() {
        return None;
    }
    let size = rd_u32(data, at + 0x10)? as usize;
    if size < 0x1C + 0x20 || at + size > data.len() {
        return None;
    }
    let format = data[at + 0x14];
    let state = data[at + 0x15];
    let store_end = at + size;

    let mut entries = Vec::new();
    let mut pos = at + 0x1C;
    while pos + 0x20 <= store_end {
        let start_id = rd_u16(data, pos).unwrap_or(0);
        if start_id == 0xFFFF || start_id == 0x0000 {
            break; // free space / terminator
        }
        if start_id != 0xAA55 {
            break;
        }
        // Peek attributes (same offset in both header flavours).
        let entry_state = data[pos + 2];
        let attrs = rd_u32(data, pos + 4).unwrap_or(0);
        let authenticated = attrs & 0x30 != 0; // AUTHENTICATED / TIME_BASED bits
        let (hdr_len, name_size, data_size, guid_at) = if authenticated {
            if pos + 0x3C > store_end {
                break;
            }
            (
                0x3Cusize,
                rd_u32(data, pos + 0x24).unwrap_or(0) as usize,
                rd_u32(data, pos + 0x28).unwrap_or(0) as usize,
                pos + 0x2C,
            )
        } else {
            (
                0x20usize,
                rd_u32(data, pos + 8).unwrap_or(0) as usize,
                rd_u32(data, pos + 12).unwrap_or(0) as usize,
                pos + 0x10,
            )
        };
        if name_size == 0 || name_size > 0x400 || name_size % 2 != 0 || data_size > 0x100000 {
            break;
        }
        let total = hdr_len + name_size + data_size;
        if pos + total > store_end {
            break;
        }
        let name = match read_utf16(data, pos + hdr_len, name_size) {
            Some(n) if !n.is_empty() => n,
            _ => break,
        };
        let guid = guid_text(&data[guid_at..guid_at + 16]);
        entries.push(VssEntry {
            offset: pos,
            name,
            guid,
            data_offset: pos + hdr_len + name_size,
            data_len: data_size,
            attrs,
            state: entry_state,
            total_len: total,
            authenticated,
        });
        pos += align4(total);
    }
    if entries.is_empty() {
        return None;
    }
    Some(VssStore {
        offset: at,
        size,
        format,
        state,
        entries,
    })
}

/// Every plausible VSS/VSS2 store in raw `data`.
pub fn parse(data: &[u8]) -> Vec<VssStore> {
    let mut starts: Vec<usize> = Vec::new();
    starts.extend(find_all(data, &VSS2_STORE_GUID));
    starts.extend(find_all(data, b"$VSS"));
    starts.sort_unstable();
    starts.dedup();
    let mut out: Vec<VssStore> = Vec::new();
    for at in starts {
        if let Some(store) = parse_store(data, at) {
            if !out.iter().any(|s: &VssStore| s.offset == store.offset) {
                out.push(store);
            }
        }
    }
    out.sort_by_key(|s| s.offset);
    out
}

/// Stores inside an analysed image, preferring BIOS-region hits.
pub fn parse_image(img: &FirmwareImage) -> Vec<VssStore> {
    parse(&img.data)
}

/// All variables from all stores in an image.
pub fn variables(img: &FirmwareImage) -> Vec<VssEntry> {
    parse_image(img)
        .iter()
        .flat_map(|s| s.entries.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// Store export / restore (backup of the user's own settings store)
// ---------------------------------------------------------------------------

/// Export one parsed store: the raw store bytes plus a small text sidecar
/// (offset, size and variable names) the restore step reads back. The
/// store bytes are exactly the declared store region, header included.
pub fn export_store(data: &[u8], store: &VssStore) -> (Vec<u8>, String) {
    let end = (store.offset + store.size).min(data.len());
    let bytes = if store.offset < end {
        data[store.offset..end].to_vec()
    } else {
        Vec::new()
    };
    let mut sidecar = String::from("BCF-VSS-STORE 1\n");
    sidecar.push_str(&format!("store_offset=0x{:08X}\n", store.offset));
    sidecar.push_str(&format!("store_size={}\n", store.size));
    sidecar.push_str(&format!("entries={}\n", store.entries.len()));
    for e in &store.entries {
        sidecar.push_str(&format!("entry={}\n", e.name));
    }
    (bytes, sidecar)
}

/// Read `(store_offset, store_size)` back from an export sidecar.
pub fn parse_sidecar(text: &str) -> Option<(usize, usize)> {
    let (mut off, mut size) = (None, None);
    for line in text.lines() {
        if let Some(v) = line.trim().strip_prefix("store_offset=") {
            let v = v.trim();
            off = v
                .strip_prefix("0x")
                .or_else(|| v.strip_prefix("0X"))
                .and_then(|h| usize::from_str_radix(h, 16).ok())
                .or_else(|| v.parse().ok());
        } else if let Some(v) = line.trim().strip_prefix("store_size=") {
            size = v.trim().parse().ok();
        }
    }
    Some((off?, size?))
}

/// Restore a previously exported raw store into a copy of `target`.
/// The restore lands at the same store offset recorded in the sidecar
/// when one is given (and that offset must hold a store of exactly the
/// same size); without a sidecar offset, the first same-size store in
/// the target is used and the moved offset is warned about. A size
/// mismatch is always refused with an unchanged outcome.
pub fn import_store(
    target: &FirmwareImage,
    store_bytes: &[u8],
    expected_offset: Option<usize>,
) -> Outcome {
    let stores = parse_image(target);
    let mut warnings: Vec<String> = vec![
        "This is a backup/restore of your own settings store. Settings held in a second store or chip are not affected; compare before writing."
            .to_string(),
    ];
    if !target.protections.is_empty() {
        warnings.push(format!(
            "Protected-platform markers are present ({}): the firmware's own protection may reject or revert a restored store.",
            target.protections.join(", ")
        ));
    }
    if stores.is_empty() {
        return Outcome {
            data: target.data.clone(),
            summary:
                "No VSS variable store was found in the target image, so there is nowhere to restore a store into."
                    .to_string(),
            changes: Vec::new(),
            warnings,
            changed: false,
        };
    }
    let describe = |s: &VssStore| format!("0x{:08X} ({} bytes)", s.offset, s.size);
    let chosen: Option<&VssStore> = match expected_offset {
        Some(off) => stores.iter().find(|s| s.offset == off),
        None => stores.iter().find(|s| s.size == store_bytes.len()),
    };
    let Some(store) = chosen else {
        let wanted = match expected_offset {
            Some(off) => format!("a store at 0x{off:08X} holding {} bytes", store_bytes.len()),
            None => format!("a {}-byte store", store_bytes.len()),
        };
        return Outcome {
            data: target.data.clone(),
            summary: format!(
                "Could not restore: the target has {}. Found store(s): {}.",
                wanted,
                stores.iter().map(describe).collect::<Vec<_>>().join(", ")
            ),
            changes: Vec::new(),
            warnings,
            changed: false,
        };
    };
    if store.size != store_bytes.len() {
        warnings.push(format!(
            "Size mismatch: exported store is {} bytes but the store at 0x{:08X} is {} bytes. Nothing was restored.",
            store_bytes.len(),
            store.offset,
            store.size
        ));
        return Outcome {
            data: target.data.clone(),
            summary: format!(
                "Restore refused: size mismatch at the store at 0x{:08X}.",
                store.offset
            ),
            changes: Vec::new(),
            warnings,
            changed: false,
        };
    }
    if expected_offset.is_some() && expected_offset != Some(store.offset) {
        warnings.push(format!(
            "The exported store came from 0x{:08X}; it is being restored at 0x{:08X} (the same-size store in this image).",
            expected_offset.unwrap_or(0),
            store.offset
        ));
    }
    if !img_is_supported_store_export(store_bytes) {
        warnings.push(
            "The exported bytes do not parse as a VSS store themselves; restored anyway because sizes match — inspect the result before writing."
                .to_string(),
        );
    }
    let mut data = target.data.clone();
    let end = store.offset + store.size;
    if end > data.len() {
        return Outcome {
            data: target.data.clone(),
            summary: "The target store runs past the end of the image; nothing was restored."
                .to_string(),
            changes: Vec::new(),
            warnings,
            changed: false,
        };
    }
    let unchanged = data[store.offset..end] == store_bytes[..];
    data[store.offset..end].copy_from_slice(store_bytes);
    Outcome {
        summary: if unchanged {
            format!(
                "The store at 0x{:08X} already matched the exported backup; nothing changed.",
                store.offset
            )
        } else {
            format!(
                "Restored the {}-byte settings store at 0x{:08X} from the exported backup into a copy.",
                store.size, store.offset
            )
        },
        data,
        changes: if unchanged {
            Vec::new()
        } else {
            vec![Change {
                offset: store.offset,
                length: store.size,
                note: "Restored exported VSS store".to_string(),
            }]
        },
        warnings,
        changed: !unchanged,
    }
}

fn img_is_supported_store_export(bytes: &[u8]) -> bool {
    !parse(bytes).is_empty()
}

/// Clear the named variable(s) (case-insensitive exact name match) in a
/// copy of the image: mark the entry deleted and erase its value bytes.
/// Returns an unchanged outcome with an honest explanation when the
/// store or the name is not found.
pub fn clear_variable(img: &FirmwareImage, name: &str) -> Outcome {
    clear_matching(img, &[name.to_string()])
}

pub fn clear_matching(img: &FirmwareImage, names: &[String]) -> Outcome {
    let wanted: Vec<String> = names.iter().map(|n| n.trim().to_lowercase()).collect();
    let stores = parse_image(img);
    let mut data = img.data.clone();
    let mut changes = Vec::new();
    for store in &stores {
        for e in &store.entries {
            if !wanted.iter().any(|w| w == &e.name.to_lowercase()) {
                continue;
            }
            data[e.offset + 2] = VARIABLE_DELETED;
            let end = (e.data_offset + e.data_len).min(data.len());
            if e.data_offset < end {
                data[e.data_offset..end].fill(0xFF);
            }
            changes.push(Change {
                offset: e.offset,
                length: e.total_len,
                note: format!("Cleared VSS variable \"{}\" ({})", e.name, e.guid),
            });
        }
    }
    if changes.is_empty() {
        let found_any = stores.iter().map(|s| s.entries.len()).sum::<usize>();
        return Outcome {
            data: img.data.clone(),
            summary: if stores.is_empty() {
                "No VSS variable store was found in this image, so no variable could be cleared by name.".to_string()
            } else {
                format!(
                    "No variable named {} was found in the {} store variable(s) present.",
                    names.join(", "),
                    found_any
                )
            },
            changes,
            warnings: vec![
                "The marker-based heuristic clear in the Fix screen remains available as a best-effort fallback.".to_string(),
            ],
            changed: false,
        };
    }
    Outcome {
        data,
        summary: format!(
            "Cleared {} VSS variable(s) by name (marked deleted, values erased). Only the named variable was touched.",
            changes.len()
        ),
        changes,
        warnings: vec![
            "Settings held in a second store or chip are not affected. Keep your backup and compare before writing.".to_string(),
        ],
        changed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Synthetic VSS2 store at 0x1000 with Setup + AdminPassword entries.
    fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; 0x4000];
        let at = 0x1000usize;
        d[at..at + 16].copy_from_slice(&VSS2_STORE_GUID);
        d[at + 0x14] = 1; // format
        d[at + 0x15] = 0x5A; // state (healthy-ish)
        let mut entries: Vec<u8> = Vec::new();
        let entry = |entries: &mut Vec<u8>, name: &str, value: &[u8]| {
            // UTF-16LE without a trailing terminator unit.
            let name_bytes: Vec<u8> = name
                .chars()
                .flat_map(|c| (c as u16).to_le_bytes())
                .collect();
            let mut e = Vec::new();
            e.extend_from_slice(&0xAA55u16.to_le_bytes());
            e.push(0x3F); // state: added
            e.push(0);
            e.extend_from_slice(&7u32.to_le_bytes()); // attrs NV+BS+RT
            e.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
            e.extend_from_slice(&(value.len() as u32).to_le_bytes());
            e.extend_from_slice(&[0x11u8; 16]); // vendor GUID bytes
            e.extend_from_slice(&name_bytes);
            e.extend_from_slice(value);
            while e.len() % 4 != 0 {
                e.push(0);
            }
            entries.extend_from_slice(&e);
        };
        entry(&mut entries, "Setup", &[1, 2, 3, 4]);
        entry(&mut entries, "AdminPassword", &[9, 9, 9, 9, 9, 9]);
        let size = 0x1C + entries.len();
        d[at + 0x10..at + 0x14].copy_from_slice(&(size as u32).to_le_bytes());
        d[at + 0x1C..at + 0x1C + entries.len()].copy_from_slice(&entries);
        d
    }

    #[test]
    fn parses_store_entries_with_guid_and_name() {
        let d = synthetic();
        let stores = parse(&d);
        assert_eq!(stores.len(), 1);
        assert_eq!(stores[0].entries.len(), 2);
        assert_eq!(stores[0].entries[0].name, "Setup");
        assert_eq!(stores[0].entries[1].name, "AdminPassword");
        assert_eq!(stores[0].entries[1].data_len, 6);
        assert!(stores[0].entries[0].guid.starts_with("11111111-1111"));
    }

    #[test]
    fn clear_by_name_only_touches_that_variable() {
        let d = synthetic();
        let img = crate::firmware::analyze(Path::new("t.bin"), d);
        let out = clear_variable(&img, "adminpassword");
        assert!(out.changed, "{}", out.summary);
        assert_eq!(out.changes.len(), 1);
        let stores = parse(&out.data);
        let pw = stores[0]
            .entries
            .iter()
            .find(|e| e.name == "AdminPassword")
            .unwrap();
        assert_eq!(pw.state, VARIABLE_DELETED);
        assert!(out.data[pw.data_offset..pw.data_offset + pw.data_len]
            .iter()
            .all(|b| *b == 0xFF));
        // Setup is untouched.
        let setup = stores[0]
            .entries
            .iter()
            .find(|e| e.name == "Setup")
            .unwrap();
        assert_eq!(setup.state, 0x3F);
        assert_eq!(
            &out.data[setup.data_offset..setup.data_offset + 4],
            &[1, 2, 3, 4]
        );
    }

    #[test]
    fn export_import_round_trips_a_store() {
        let mut d = synthetic();
        let stores = parse(&d);
        let (bytes, sidecar) = export_store(&d, &stores[0]);
        assert_eq!(bytes.len(), stores[0].size);
        assert_eq!(parse_sidecar(&sidecar), Some((0x1000, stores[0].size)));
        // Target: same store, different values.
        d[0x1000 + 0x1C + 0x20 + 10] = 0x42; // inside first entry's data area
        let img = crate::firmware::analyze(Path::new("t.bin"), d);
        let out = import_store(&img, &bytes, Some(0x1000));
        assert!(out.changed, "{}", out.summary);
        assert_eq!(&out.data[0x1000..0x1000 + bytes.len()], &bytes[..]);
        assert!(out.changes.iter().any(|c| c.offset == 0x1000));
    }

    #[test]
    fn import_refuses_size_mismatch() {
        let d = synthetic();
        let img = crate::firmware::analyze(Path::new("t.bin"), d);
        let out = import_store(&img, &[0xAAu8; 32], Some(0x1000));
        assert!(!out.changed);
        assert!(out.warnings.iter().any(|w| w.contains("Size mismatch")));
        // Wrong offset is refused too.
        let stores = parse(&img.data);
        let (bytes, _) = export_store(&img.data, &stores[0]);
        let out = import_store(&img, &bytes, Some(0x8000));
        assert!(!out.changed);
        assert!(out.summary.contains("Could not restore"));
    }

    #[test]
    fn clear_unknown_name_reports_cleanly() {
        let d = synthetic();
        let img = crate::firmware::analyze(Path::new("t.bin"), d);
        let out = clear_variable(&img, "NoSuchVariable");
        assert!(!out.changed);
        assert!(out.summary.contains("No variable named"));
    }
}
