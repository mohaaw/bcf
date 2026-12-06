//! Create / edit operations — the "Creator" side of BCF. These build a NEW
//! image from the one the user opened (or from scratch) and never touch
//! hardware. All of them return a `repair::Outcome` so the UI can review the
//! exact byte changes and save the result under a new name.

use crate::firmware::{self, FirmwareImage};
use crate::repair::{Change, Outcome};

fn outcome_unchanged(data: Vec<u8>, summary: impl Into<String>) -> Outcome {
    Outcome {
        data,
        summary: summary.into(),
        changes: Vec::new(),
        warnings: Vec::new(),
        changed: false,
    }
}

// ---------------------------------------------------------------------------
// Network (GbE) MAC address
// ---------------------------------------------------------------------------

/// Parse "AA:BB:CC:DD:EE:FF" (or with '-' / no separators) into six bytes.
pub fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let cleaned: String = text.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if cleaned.len() != 12 {
        return None;
    }
    let mut mac = [0u8; 6];
    for (i, b) in mac.iter_mut().enumerate() {
        *b = u8::from_str_radix(&cleaned[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(mac)
}

pub fn format_mac(mac: &[u8]) -> String {
    mac.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Write a new MAC address into the Gigabit Ethernet (GbE) region. The MAC sits
/// at the very start of that region (and is mirrored 0x10 bytes in on many parts).
pub fn set_mac(img: &FirmwareImage, mac: [u8; 6]) -> Outcome {
    let Some(gbe) = img.regions.iter().find(|r| r.index == 3) else {
        return outcome_unchanged(
            img.data.clone(),
            "This image has no Gigabit Ethernet (GbE) region, so there is no MAC address to change.",
        );
    };
    if gbe.start + 6 > img.data.len() {
        return outcome_unchanged(
            img.data.clone(),
            "The GbE region is too small to hold a MAC address.",
        );
    }
    let mut data = img.data.clone();
    let mut changes = Vec::new();
    // Primary copy at the region start, and the backup copy at +0x10 if present.
    for base in [gbe.start, gbe.start + 0x10] {
        if base + 6 <= data.len() && data[base..base + 6] != mac {
            data[base..base + 6].copy_from_slice(&mac);
            changes.push(Change {
                offset: base,
                length: 6,
                note: "Wrote MAC address".to_string(),
            });
        }
    }
    Outcome {
        changed: !changes.is_empty(),
        summary: if changes.is_empty() {
            "The MAC address already matched; nothing changed.".to_string()
        } else {
            format!("Set MAC address to {} in the GbE region.", format_mac(&mac))
        },
        data,
        changes,
        warnings: vec![
            "The GbE region also carries a checksum on some parts; test before writing."
                .to_string(),
        ],
    }
}

// ---------------------------------------------------------------------------
// Text / serial editing (same-length, in place)
// ---------------------------------------------------------------------------

/// Replace every occurrence of `find` with `replace`, in both plain ASCII and
/// UTF-16 form, keeping the image the same size. `replace` may be shorter (the
/// tail is padded with 0x00) but not longer than `find`.
pub fn replace_text(img: &FirmwareImage, find: &str, replace: &str) -> Outcome {
    if find.is_empty() {
        return outcome_unchanged(img.data.clone(), "Enter the text to find.");
    }
    if replace.len() > find.len() {
        return outcome_unchanged(
            img.data.clone(),
            "The new text is longer than the old text. In-place editing keeps the size fixed, so it must be the same length or shorter.",
        );
    }

    let mut data = img.data.clone();
    let mut changes = Vec::new();

    // ASCII
    {
        let f = find.as_bytes();
        let mut r = replace.as_bytes().to_vec();
        r.resize(f.len(), 0);
        replace_bytes(&mut data, f, &r, &mut changes, "text (ASCII)");
    }
    // UTF-16 little-endian
    {
        let f: Vec<u8> = find.bytes().flat_map(|b| [b, 0]).collect();
        let mut r: Vec<u8> = replace.bytes().flat_map(|b| [b, 0]).collect();
        r.resize(f.len(), 0);
        replace_bytes(&mut data, &f, &r, &mut changes, "text (UTF-16)");
    }

    Outcome {
        changed: !changes.is_empty(),
        summary: if changes.is_empty() {
            format!("\"{find}\" was not found; nothing changed.")
        } else {
            format!("Replaced {} occurrence(s) of \"{find}\" with \"{replace}\".", changes.len())
        },
        data,
        changes,
        warnings: vec!["Serial numbers and identity data belong to the machine's owner; only edit hardware you own.".to_string()],
    }
}

fn replace_bytes(data: &mut [u8], find: &[u8], repl: &[u8], changes: &mut Vec<Change>, note: &str) {
    if find.is_empty() || find.len() > data.len() {
        return;
    }
    let mut i = 0;
    while i + find.len() <= data.len() {
        if &data[i..i + find.len()] == find {
            data[i..i + repl.len()].copy_from_slice(repl);
            changes.push(Change {
                offset: i,
                length: find.len(),
                note: note.to_string(),
            });
            i += find.len();
        } else {
            i += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Region import (put an extracted / replacement region back in)
// ---------------------------------------------------------------------------

pub fn import_region(img: &FirmwareImage, region_index: u8, bytes: &[u8]) -> Outcome {
    let Some(region) = img.regions.iter().find(|r| r.index == region_index) else {
        return outcome_unchanged(
            img.data.clone(),
            "That region is not present in this image.",
        );
    };
    let mut data = img.data.clone();
    match firmware::merge_region(&mut data, region, bytes) {
        Ok(()) => Outcome {
            changed: true,
            summary: format!(
                "Imported {} bytes into the {} region.",
                bytes.len(),
                region.name
            ),
            changes: vec![Change {
                offset: region.start,
                length: region.size(),
                note: format!("Replaced {} region", region.name),
            }],
            warnings: vec!["Check the result against your backup before writing.".to_string()],
            data,
        },
        Err(e) => outcome_unchanged(img.data.clone(), e),
    }
}

// ---------------------------------------------------------------------------
// Resize / pad to a chip size
// ---------------------------------------------------------------------------

/// Grow the image to `target` bytes with 0xFF padding, or truncate it.
pub fn pad_to(img: &FirmwareImage, target: usize) -> Outcome {
    let cur = img.data.len();
    if target == 0 {
        return outcome_unchanged(img.data.clone(), "Choose a target size greater than zero.");
    }
    if target == cur {
        return outcome_unchanged(img.data.clone(), "The image is already that size.");
    }
    let mut data = img.data.clone();
    if target > cur {
        data.resize(target, 0xFF);
        Outcome {
            changed: true,
            summary: format!(
                "Padded from {} to {} with 0xFF.",
                firmware::format_size(cur),
                firmware::format_size(target)
            ),
            changes: vec![Change {
                offset: cur,
                length: target - cur,
                note: "Added 0xFF padding".to_string(),
            }],
            warnings: vec![
                "Padding is added at the end; make sure that matches where your chip expects it."
                    .to_string(),
            ],
            data,
        }
    } else {
        data.truncate(target);
        Outcome {
            changed: true,
            summary: format!(
                "Truncated from {} to {}.",
                firmware::format_size(cur),
                firmware::format_size(target)
            ),
            changes: vec![Change {
                offset: target,
                length: cur - target,
                note: "Removed trailing bytes".to_string(),
            }],
            warnings: vec!["Truncating removes data from the end. Keep your backup.".to_string()],
            data,
        }
    }
}

// ---------------------------------------------------------------------------
// Rebuild UEFI firmware-volume header checksums
// ---------------------------------------------------------------------------

/// Recompute the 16-bit header checksum of every firmware volume so the image
/// is valid again after an edit.
pub fn fix_fv_checksums(img: &FirmwareImage) -> Outcome {
    let mut data = img.data.clone();
    let mut changes = Vec::new();
    for v in &img.volumes {
        let pos = v.offset;
        let hs = v.header_size;
        if pos + hs > data.len() || hs < 0x34 || hs % 2 != 0 {
            continue;
        }
        // Zero the checksum field (offset 0x32) and sum all 16-bit words.
        data[pos + 0x32] = 0;
        data[pos + 0x33] = 0;
        let mut sum: u16 = 0;
        let mut i = 0;
        while i + 1 < hs {
            sum = sum.wrapping_add(u16::from_le_bytes([data[pos + i], data[pos + i + 1]]));
            i += 2;
        }
        let checksum = 0u16.wrapping_sub(sum);
        data[pos + 0x32..pos + 0x34].copy_from_slice(&checksum.to_le_bytes());
        if data[pos + 0x32..pos + 0x34] != img.data[pos + 0x32..pos + 0x34] {
            changes.push(Change {
                offset: pos + 0x32,
                length: 2,
                note: format!("Rebuilt header checksum for volume at 0x{pos:08X}"),
            });
        }
    }
    if img.volumes.is_empty() {
        return outcome_unchanged(
            img.data.clone(),
            "No firmware volumes were found to recompute.",
        );
    }
    Outcome {
        changed: !changes.is_empty(),
        summary: if changes.is_empty() {
            "All firmware-volume header checksums were already correct.".to_string()
        } else {
            format!(
                "Rebuilt {} firmware-volume header checksum(s).",
                changes.len()
            )
        },
        data,
        changes,
        warnings: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Extract a UEFI capsule's raw payload
// ---------------------------------------------------------------------------

/// Return just the firmware body of a capsule, dropping the update header.
pub fn capsule_payload(img: &FirmwareImage) -> Option<Vec<u8>> {
    let (start, len) = img.capsule?;
    let end = (start + len).min(img.data.len());
    if start >= end {
        return None;
    }
    Some(img.data[start..end].to_vec())
}

// ---------------------------------------------------------------------------
// Build a blank image
// ---------------------------------------------------------------------------

/// A fresh erased image of `size` bytes, all 0xFF (the state of a blank chip).
pub fn blank_image(size: usize) -> Vec<u8> {
    vec![0xFF; size]
}

/// Split a dual-chip dump into two equal halves.
pub fn split_halves(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if data.len() < 2 || data.len() % 2 != 0 {
        return None;
    }
    let mid = data.len() / 2;
    Some((data[..mid].to_vec(), data[mid..].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn analyze(data: Vec<u8>) -> FirmwareImage {
        firmware::analyze(Path::new("t.bin"), data)
    }

    #[test]
    fn mac_parses_in_several_forms() {
        assert_eq!(
            parse_mac("AA:BB:CC:DD:EE:FF"),
            Some([0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF])
        );
        assert_eq!(
            parse_mac("aabbccddeeff"),
            Some([0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF])
        );
        assert_eq!(
            parse_mac("00-11-22-33-44-55"),
            Some([0, 0x11, 0x22, 0x33, 0x44, 0x55])
        );
        assert_eq!(parse_mac("xyz"), None);
    }

    #[test]
    fn replace_text_is_in_place_and_same_length() {
        let mut data = vec![0u8; 256];
        data[10..15].copy_from_slice(b"ABCDE");
        let img = analyze(data);
        let out = replace_text(&img, "ABCDE", "VWXYZ");
        assert!(out.changed);
        assert_eq!(&out.data[10..15], b"VWXYZ");
        assert_eq!(out.data.len(), 256);
    }

    #[test]
    fn replace_text_refuses_longer_replacement() {
        let img = analyze(vec![0u8; 64]);
        let out = replace_text(&img, "AB", "ABCD");
        assert!(!out.changed);
    }

    #[test]
    fn pad_and_truncate_change_size() {
        let img = analyze(vec![0u8; 100]);
        let up = pad_to(&img, 200);
        assert_eq!(up.data.len(), 200);
        assert!(up.data[150] == 0xFF);
        let down = pad_to(&img, 50);
        assert_eq!(down.data.len(), 50);
    }

    #[test]
    fn blank_and_split_work() {
        let b = blank_image(16);
        assert!(b.iter().all(|x| *x == 0xFF));
        let (a, c) = split_halves(&b).unwrap();
        assert_eq!(a.len(), 8);
        assert_eq!(c.len(), 8);
        assert!(split_halves(&[1, 2, 3]).is_none());
    }
}
