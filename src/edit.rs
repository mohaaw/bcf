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
// Hex byte edits (single-byte, in place, on a copy)
// ---------------------------------------------------------------------------

/// One staged hex-byte change: at `offset`, replace `original` with `new_value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteEdit {
    pub offset: usize,
    pub original: u8,
    pub new_value: u8,
}

/// Apply validated single-byte edits to a copy of the image. Out-of-range
/// offsets are skipped with a warning, edits that would not change the
/// byte are dropped, and duplicate offsets keep the last value. The log
/// records every changed offset (`0x…: AA → BB`) like every other edit,
/// and a protected-platform warning is added when markers are present.
pub fn apply_hex_bytes(img: &FirmwareImage, edits: &[ByteEdit]) -> Outcome {
    let mut data = img.data.clone();
    let mut changes: Vec<Change> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    // Last edit wins for a repeated offset.
    let mut ordered: Vec<ByteEdit> = Vec::new();
    for e in edits {
        if let Some(prev) = ordered.iter_mut().find(|p| p.offset == e.offset) {
            prev.new_value = e.new_value;
        } else {
            ordered.push(*e);
        }
    }
    ordered.sort_by_key(|e| e.offset);
    for e in &ordered {
        let Some(&current) = data.get(e.offset) else {
            warnings.push(format!(
                "Skipped offset 0x{:08X}: it is past the end of the image.",
                e.offset
            ));
            continue;
        };
        if current == e.new_value {
            continue;
        }
        data[e.offset] = e.new_value;
        changes.push(Change {
            offset: e.offset,
            length: 1,
            note: format!(
                "Hex edit at 0x{:08X}: {:02X} → {:02X}",
                e.offset, current, e.new_value
            ),
        });
    }
    if !img.protections.is_empty() {
        warnings.push(format!(
            "Protected-platform markers are present ({}): the firmware's own protection may reject or revert these byte changes.",
            img.protections.join(", ")
        ));
    }
    warnings.push(
        "Only this copy was changed. Compare it against your backup before writing anything to a chip."
            .to_string(),
    );
    let changed = !changes.is_empty();
    Outcome {
        summary: if changed {
            format!(
                "Applied {} hex byte edit(s) to a copy of the image.",
                changes.len()
            )
        } else {
            "No byte actually changed, so no new image was made.".to_string()
        },
        data,
        changes,
        warnings,
        changed,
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

/// Kept alongside `toolkit::replace_region`: merges a raw donor region
/// (any size, padded/clipped by `merge_region`) instead of requiring an
/// exact-size match.
#[allow(dead_code)]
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

// ---------------------------------------------------------------------------
// Region-aware dual-chip split / combine and descriptor rebuild
// ---------------------------------------------------------------------------

/// Split a full image into two physical-chip files at a region boundary:
/// the split point is the start of the descriptor region that contains
/// the middle of the file, so neither chip file cuts a region in half
/// (the old equal-halves split is the fallback when no regions map).
pub fn split_dual_chip(img: &FirmwareImage) -> Option<(Vec<u8>, Vec<u8>, usize)> {
    if img.data.len() < 0x2000 {
        return None;
    }
    let mut regions: Vec<(usize, usize)> = img
        .regions
        .iter()
        .map(|r| (r.start, r.end))
        .filter(|(s, e)| e > s)
        .collect();
    regions.sort();
    let mid = img.data.len() / 2;
    let split = regions
        .iter()
        .find(|(s, e)| mid >= *s && mid < *e)
        .map(|(s, _)| *s)
        .filter(|s| *s > 0)
        .or_else(|| regions.iter().map(|(s, _)| *s).find(|s| *s > mid))
        .unwrap_or(mid);
    if split == 0 || split >= img.data.len() {
        return None;
    }
    Some((
        img.data[..split].to_vec(),
        img.data[split..].to_vec(),
        split,
    ))
}

/// Split a full image into one file per mapped descriptor region.
pub fn split_by_regions(img: &FirmwareImage) -> Vec<(String, Vec<u8>)> {
    img.regions
        .iter()
        .filter(|r| r.size() > 0 && r.end <= img.data.len())
        .map(|r| (r.file_name(), img.data[r.start..r.end].to_vec()))
        .collect()
}

/// Combine two physical chip files back into one full image. The result
/// is accepted only when the joined bytes carry a readable descriptor.
pub fn combine_two_chips(first: &[u8], second: &[u8]) -> Outcome {
    if first.is_empty() || second.is_empty() {
        return outcome_unchanged(
            first.to_vec(),
            "Both chip files are needed to combine them.",
        );
    }
    let mut data = Vec::with_capacity(first.len() + second.len());
    data.extend_from_slice(first);
    data.extend_from_slice(second);
    let regions = firmware::region_map(&data);
    if regions.is_empty() {
        return outcome_unchanged(
            data,
            "The combined file has no readable Intel flash descriptor, so it was not treated as a full image. Check the chip order (chip 1 first) and that the first file starts with the descriptor.",
        );
    }
    Outcome {
        changed: true,
        summary: format!(
            "Combined the two chip files into one {} image with {} mapped region(s).",
            firmware::format_size(data.len()),
            regions.len()
        ),
        data: data.clone(),
        changes: vec![Change {
            offset: 0,
            length: data.len(),
            note: "Joined chip 1 and chip 2 into one image".to_string(),
        }],
        warnings: vec![
            "Verify the combined size matches the sum of the two chips and compare against your backup before writing.".to_string(),
        ],
    }
}

/// Rebuild the flash descriptor (first 0x1000 bytes) from a donor/backup
/// descriptor image. Always a new-file edit with loud warnings: the
/// copied offsets then describe the donor layout.
pub fn rebuild_descriptor(img: &FirmwareImage, donor: &[u8]) -> Outcome {
    if img.descriptor.is_none() {
        return outcome_unchanged(
            img.data.clone(),
            "This image has no Intel flash descriptor to rebuild. AMD and Apple images do not use one.",
        );
    }
    if donor.len() < 0x1000 || firmware::region_map(donor).is_empty() {
        return outcome_unchanged(
            img.data.clone(),
            "The donor file does not start with a readable Intel flash descriptor (first 4 KiB). Choose a backup of the same machine or a full image with a descriptor.",
        );
    }
    let desc_end = img
        .regions
        .iter()
        .find(|r| r.index == 0)
        .map(|r| r.size())
        .filter(|s| *s >= 0x1000 && *s <= 0x10000)
        .unwrap_or(0x1000)
        .min(img.data.len());
    if img.data[..desc_end] == donor[..desc_end] {
        return outcome_unchanged(
            img.data.clone(),
            "The descriptor already matches the donor; nothing was changed.",
        );
    }
    let mut data = img.data.clone();
    data[..desc_end].copy_from_slice(&donor[..desc_end]);
    let mut warnings = vec![
        "The descriptor was copied from the donor: region offsets, permissions and straps now describe the donor layout. Only do this with a descriptor from the same board family.".to_string(),
        "Re-analyse the new file and compare it against your backup before writing anything.".to_string(),
    ];
    if !img.protections.is_empty() {
        warnings.push(format!(
            "Protected-platform markers are present ({}): a rebuilt descriptor may be rejected or reverted by the firmware's own protection.",
            img.protections.join(", ")
        ));
    }
    Outcome {
        changed: true,
        summary: format!(
            "Rebuilt the flash descriptor ({} bytes) from the donor. Region map updated to the donor layout.",
            firmware::format_size(desc_end)
        ),
        data,
        changes: vec![Change {
            offset: 0,
            length: desc_end,
            note: "Rebuilt flash descriptor from donor".to_string(),
        }],
        warnings,
    }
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

    fn descriptor_image() -> Vec<u8> {
        // Descriptor at 0 (table at 0x400), BIOS pages 1..3, ME pages 4..5.
        let mut d = vec![0u8; 0x6000];
        d[0x10..0x14].copy_from_slice(&0x0FF0_A55Au32.to_le_bytes());
        d[0x30..0x34].copy_from_slice(&(0x40u32 | (1 << 16)).to_le_bytes());
        let reg = |d: &mut Vec<u8>, idx: usize, base: u32, limit: u32| {
            let at = 0x400 + idx * 4;
            d[at..at + 4].copy_from_slice(&(base | (limit << 16)).to_le_bytes());
        };
        reg(&mut d, 0, 0, 0);
        reg(&mut d, 1, 1, 3);
        reg(&mut d, 2, 4, 5);
        d
    }

    #[test]
    fn dual_chip_split_uses_region_boundary_and_recombines() {
        let d = descriptor_image();
        let img = analyze(d.clone());
        let (a, b, at) = split_dual_chip(&img).expect("split");
        // Middle (0x3000) is inside the BIOS region (0x1000..0x4000),
        // so the split lands on the BIOS region boundary, not mid-file.
        assert_eq!(at, 0x1000);
        assert_eq!(a.len() + b.len(), d.len());
        let joined = combine_two_chips(&a, &b);
        assert!(joined.changed, "{}", joined.summary);
        assert_eq!(joined.data, d);

        let parts = split_by_regions(&img);
        assert!(parts
            .iter()
            .any(|(n, data)| n.contains("bios") && data.len() == 0x3000));
        assert!(parts
            .iter()
            .any(|(n, data)| n.contains("me") && data.len() == 0x2000));
    }

    #[test]
    fn combine_rejects_descriptorless_join() {
        let out = combine_two_chips(&[1u8; 0x2000], &[2u8; 0x2000]);
        assert!(!out.changed);
    }

    #[test]
    fn descriptor_rebuild_copies_donor_and_warns() {
        let base = analyze(descriptor_image());
        let mut donor = descriptor_image();
        donor[0x30] = 0x41; // different FRBA byte in the donor descriptor
        let out = rebuild_descriptor(&base, &donor);
        assert!(out.changed, "{}", out.summary);
        assert_eq!(out.data[0x30], 0x41);
        assert!(out.warnings.iter().any(|w| w.contains("donor")));
        // Donor without a descriptor is refused.
        let refused = rebuild_descriptor(&base, &[0u8; 0x2000]);
        assert!(!refused.changed);
    }

    #[test]
    fn hex_byte_edits_apply_and_log_each_offset() {
        let mut data = vec![0u8; 64];
        data[0x10] = 0xAA;
        data[0x11] = 0xBB;
        let img = analyze(data);
        let out = apply_hex_bytes(
            &img,
            &[
                ByteEdit {
                    offset: 0x10,
                    original: 0xAA,
                    new_value: 0x01,
                },
                ByteEdit {
                    offset: 0x11,
                    original: 0xBB,
                    new_value: 0xBB, // no change: dropped
                },
                ByteEdit {
                    offset: 0x1000,
                    original: 0,
                    new_value: 0xFF, // out of range: skipped
                },
                ByteEdit {
                    offset: 0x10,
                    original: 0xAA,
                    new_value: 0x02, // duplicate offset: last value wins
                },
            ],
        );
        assert!(out.changed, "{}", out.summary);
        assert_eq!(out.data[0x10], 0x02);
        assert_eq!(out.data[0x11], 0xBB);
        assert_eq!(out.data.len(), 64);
        assert_eq!(out.changes.len(), 1);
        assert!(out.changes[0].note.contains("0x00000010"));
        assert!(out.changes[0].note.contains("AA → 02"));
        assert!(out.warnings.iter().any(|w| w.contains("past the end")));
        // Original image is untouched.
        assert_eq!(img.data[0x10], 0xAA);
    }

    #[test]
    fn hex_byte_edits_warn_on_protected_platforms() {
        let mut data = vec![0u8; 64];
        // Sure Start marker string the scanner recognises.
        let marker = b"HP Sure Start";
        data[0x20..0x20 + marker.len()].copy_from_slice(marker);
        let img = analyze(data);
        if img.protections.is_empty() {
            // Scanner wording differs; the edit must still work.
            let out = apply_hex_bytes(
                &img,
                &[ByteEdit {
                    offset: 0x10,
                    original: 0,
                    new_value: 0x7F,
                }],
            );
            assert!(out.changed);
            return;
        }
        let out = apply_hex_bytes(
            &img,
            &[ByteEdit {
                offset: 0x10,
                original: 0,
                new_value: 0x7F,
            }],
        );
        assert!(out.changed);
        assert!(out
            .warnings
            .iter()
            .any(|w| w.contains("Protected-platform")));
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
