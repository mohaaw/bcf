//! Repair operations — the free, open replacement for the original tool's paid
//! "fixer" features. Everything here works on a COPY of the bytes the user
//! opened and returns a new image plus a plain-language log. Nothing here ever
//! touches a chip or a running machine; the user writes the result with their
//! own programmer when they choose to.
//!
//! The two headline jobs:
//!   * Management Engine (ME) cleanup — request the ME to stay disabled, or wipe
//!     a corrupted ME region so clean firmware can be written over it.
//!   * Password clearing — find and blank the stored BIOS setup/supervisor
//!     password area so an owner locked out of their own machine can recover it.

use crate::firmware::{region_name, FirmwareImage};

/// A single change made to the image, for the activity log.
#[derive(Clone, Debug)]
pub struct Change {
    pub offset: usize,
    pub length: usize,
    pub note: String,
}

/// The result of a repair: the new bytes, a summary, the changes and warnings.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub data: Vec<u8>,
    pub summary: String,
    pub changes: Vec<Change>,
    pub warnings: Vec<String>,
    pub changed: bool,
}

impl Outcome {
    fn unchanged(data: Vec<u8>, summary: impl Into<String>) -> Self {
        Outcome {
            data,
            summary: summary.into(),
            changes: Vec::new(),
            warnings: Vec::new(),
            changed: false,
        }
    }

    pub fn bytes_changed(&self) -> usize {
        self.changes.iter().map(|c| c.length).sum()
    }
}

// ---------------------------------------------------------------------------
// Management Engine cleanup
// ---------------------------------------------------------------------------

/// How aggressively to treat the ME region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MeMode {
    /// Set the HAP / AltMeDisable request bit in the descriptor. Reversible,
    /// keeps the ME firmware intact, asks the ME to halt after bring-up.
    Disable,
    /// Blank the whole ME region with 0xFF. For a corrupted ME that must be
    /// replaced with a clean dump afterwards.
    Erase,
}

impl MeMode {
    pub fn label(self) -> &'static str {
        match self {
            MeMode::Disable => "Disable ME (set HAP request bit)",
            MeMode::Erase => "Erase ME region (blank for reflash)",
        }
    }
}

const DESC_SIG: u32 = 0x0FF0_A55A;

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

/// Offset of the PCH strap region inside an Intel flash descriptor, if present.
fn pch_strap_base(data: &[u8]) -> Option<usize> {
    if data.len() < 0x40 {
        return None;
    }
    let sig = rd_u32(data, 0x10)?;
    if sig != DESC_SIG && rd_u32(data, 0x14) != Some(DESC_SIG) {
        return None;
    }
    let flmap1 = rd_u32(data, 0x34)?;
    let fpsba = (((flmap1 >> 16) & 0xFF) << 4) as usize;
    if fpsba == 0 || fpsba + 4 > data.len() {
        return None;
    }
    Some(fpsba)
}

/// CSME-generation service guidance for this image (manifest-aware).
fn cse_guidance(img: &FirmwareImage) -> Vec<String> {
    let version = img.me_version.as_deref().unwrap_or("unknown version");
    let major = crate::cse::major_of(version);
    let protected = !img.protections.is_empty()
        || img
            .warnings
            .iter()
            .any(|w| w.contains("Protected platform"));
    crate::cse::service_guidance(major, version, protected)
}

/// The ME region bounds (start, end) from the descriptor, if mapped.
fn me_region(img: &FirmwareImage) -> Option<(usize, usize)> {
    img.regions
        .iter()
        .find(|r| r.index == 2)
        .map(|r| (r.start, r.end))
}

pub fn clean_me(img: &FirmwareImage, mode: MeMode) -> Outcome {
    if img.descriptor.is_none() {
        return Outcome::unchanged(
            img.data.clone(),
            "No Intel flash descriptor, so there is no ME region to work on. AMD and Apple images store the service processor differently.",
        );
    }

    match mode {
        MeMode::Disable => {
            let mut data = img.data.clone();
            let Some(fpsba) = pch_strap_base(&data) else {
                return Outcome::unchanged(
                    img.data.clone(),
                    "The descriptor's PCH strap table could not be located, so the disable bit was not set.",
                );
            };
            // The HAP bit (Intel ME 11 and newer) is bit 16 of the first strap
            // word; AltMeDisable (ME 6-10) is bit 7 of the same word's low byte.
            let before = rd_u32(&data, fpsba).unwrap_or(0);
            let after = before | (1 << 16) | (1 << 7);
            let mut changes = Vec::new();
            if after != before {
                data[fpsba..fpsba + 4].copy_from_slice(&after.to_le_bytes());
                changes.push(Change {
                    offset: fpsba,
                    length: 4,
                    note: "Set HAP / AltMeDisable request bit in the PCH straps".to_string(),
                });
            }
            let mut warnings = vec![
                "This asks the ME to halt after start-up; it does not remove the ME firmware.".to_string(),
                "On machines with Intel Boot Guard a changed descriptor may be rejected. Keep your backup.".to_string(),
            ];
            warnings.extend(cse_guidance(img));
            if changes.is_empty() {
                warnings
                    .push("The request bit was already set; the image is unchanged.".to_string());
            }
            Outcome {
                changed: !changes.is_empty(),
                summary: if changes.is_empty() {
                    "ME disable bit was already set.".to_string()
                } else {
                    format!("ME disable (HAP) bit set at 0x{fpsba:08X}.")
                },
                data,
                changes,
                warnings,
            }
        }
        MeMode::Erase => {
            let Some((start, end)) = me_region(img) else {
                return Outcome::unchanged(
                    img.data.clone(),
                    "The descriptor does not map an ME region, so there is nothing to erase.",
                );
            };
            let mut data = img.data.clone();
            let end = end.min(data.len());
            if start >= end {
                return Outcome::unchanged(img.data.clone(), "The ME region is empty.");
            }
            let already_blank = data[start..end].iter().all(|b| *b == 0xFF);
            for b in &mut data[start..end] {
                *b = 0xFF;
            }
            let changes = if already_blank {
                Vec::new()
            } else {
                vec![Change {
                    offset: start,
                    length: end - start,
                    note: format!("Blanked the {} region to 0xFF", region_name(2)),
                }]
            };
            Outcome {
                changed: !changes.is_empty(),
                summary: if already_blank {
                    "The ME region was already blank.".to_string()
                } else {
                    format!(
                        "ME region blanked: 0x{start:08X}-0x{end:08X} ({}).",
                        crate::firmware::format_size(end - start)
                    )
                },
                data,
                changes,
                warnings: {
                    let mut w = cse_guidance(img);
                    w.push("A blank ME region will not boot on its own. Write a clean ME dump for this model afterwards, or use the disable option instead.".to_string());
                    w
                },
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Password clearing
// ---------------------------------------------------------------------------

/// Variable and setup names that commonly hold BIOS passwords, searched as both
/// plain ASCII and UTF-16 (the form EFI variables use).
const PASSWORD_MARKERS: &[&str] = &[
    "SystemSupervisorPw",
    "SystemUserPw",
    "AMITSESetup",
    "SecureBootSetup",
    "SetupPassword",
    "UserPassword",
    "AdminPassword",
    "SupervisorPassword",
    "PowerOnPassword",
    "SvpVariable",
    "HddPassword",
];

/// Where a password marker was found, for review before clearing.
#[derive(Clone, Debug)]
pub struct PasswordHit {
    pub offset: usize,
    pub marker: String,
    pub utf16: bool,
}

fn find_markers(data: &[u8]) -> Vec<PasswordHit> {
    let mut hits = Vec::new();
    for marker in PASSWORD_MARKERS {
        let ascii = marker.as_bytes();
        if ascii.len() >= 3 {
            let mut i = 0;
            while i + ascii.len() <= data.len() {
                if &data[i..i + ascii.len()] == ascii {
                    hits.push(PasswordHit {
                        offset: i,
                        marker: marker.to_string(),
                        utf16: false,
                    });
                    i += ascii.len();
                } else {
                    i += 1;
                }
            }
        }
        let utf16: Vec<u8> = marker.bytes().flat_map(|b| [b, 0]).collect();
        let mut i = 0;
        while i + utf16.len() <= data.len() {
            if data[i..i + utf16.len()] == utf16[..] {
                hits.push(PasswordHit {
                    offset: i,
                    marker: marker.to_string(),
                    utf16: true,
                });
                i += utf16.len();
            } else {
                i += 1;
            }
        }
    }
    hits.sort_by_key(|h| h.offset);
    hits
}

/// Look for stored-password markers without changing anything.
pub fn scan_passwords(img: &FirmwareImage) -> Vec<PasswordHit> {
    find_markers(&img.data)
}

/// Best-effort password clear: for every marker found, blank a short window of
/// bytes just after the name (where the stored value or hash usually sits).
/// This is heuristic and vendor-dependent; the log lists exactly what changed.
pub fn clear_passwords(img: &FirmwareImage) -> Outcome {
    // Structured path first: when a VSS store is present and holds a
    // variable with a password-like name, clear exactly that variable.
    let vss_names: Vec<String> = crate::vss::variables(img)
        .into_iter()
        .map(|e| e.name)
        .filter(|n| {
            let low = n.to_lowercase();
            low.contains("password")
                || low.contains("supervisor")
                || PASSWORD_MARKERS.iter().any(|m| m.eq_ignore_ascii_case(n))
        })
        .collect();
    if !vss_names.is_empty() {
        let mut out = crate::vss::clear_matching(img, &vss_names);
        if out.changed {
            out.summary.push_str(
                " Structured VSS clear used; the heuristic marker blanking was not needed.",
            );
            out.warnings.push(
                "If the password lives under a vendor-specific variable name, the heuristic marker clear remains the labelled best-effort fallback."
                    .to_string(),
            );
            return out;
        }
    }
    // Heuristic fallback (best-effort, clearly labelled as such).
    let hits = find_markers(&img.data);
    if hits.is_empty() {
        return Outcome::unchanged(
            img.data.clone(),
            "No known password variable names were found. The password may be stored under a vendor-specific name, hashed elsewhere, or outside this dump.",
        );
    }

    let mut data = img.data.clone();
    let mut changes = Vec::new();
    // Blank a modest window after each marker: enough to cover a stored hash or
    // short value, small enough to avoid wrecking neighbouring variables.
    const WINDOW: usize = 32;
    for hit in &hits {
        let name_len = if hit.utf16 {
            hit.marker.len() * 2
        } else {
            hit.marker.len()
        };
        let value_start = (hit.offset + name_len).min(data.len());
        let value_end = (value_start + WINDOW).min(data.len());
        if value_start >= value_end {
            continue;
        }
        let slice = &mut data[value_start..value_end];
        let already = slice.iter().all(|b| *b == 0x00 || *b == 0xFF);
        if already {
            continue;
        }
        for b in slice.iter_mut() {
            *b = 0x00;
        }
        changes.push(Change {
            offset: value_start,
            length: value_end - value_start,
            note: format!(
                "Cleared value after {}{}",
                hit.marker,
                if hit.utf16 { " (UTF-16)" } else { "" }
            ),
        });
    }

    let warnings = vec![
        "Password clearing is best-effort and differs by vendor. Compare against your backup and test before writing.".to_string(),
        "Some machines keep the password in a separate chip (an EEPROM near the keyboard controller) that this file does not contain.".to_string(),
    ];

    Outcome {
        changed: !changes.is_empty(),
        summary: format!(
            "{} password marker(s) found; {} value area(s) cleared.",
            hits.len(),
            changes.len()
        ),
        data,
        changes,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn analyze(data: Vec<u8>) -> FirmwareImage {
        crate::firmware::analyze(Path::new("t.bin"), data)
    }

    #[test]
    fn clean_me_needs_a_descriptor() {
        let img = analyze(vec![0u8; 4096]);
        let out = clean_me(&img, MeMode::Disable);
        assert!(!out.changed);
    }

    #[test]
    fn disable_me_sets_the_bit_on_a_descriptor() {
        // Minimal descriptor: signature at 0x10, a region table at 0x40, and
        // FLMAP1 pointing PCH straps to 0x100.
        let mut data = vec![0u8; 0x2000];
        data[0x10..0x14].copy_from_slice(&DESC_SIG.to_le_bytes());
        // FLMAP0: frba low byte 0x04 -> region table at 0x40.
        let flmap0: u32 = 0x04;
        data[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
        // FLMAP1: fpsba byte (bits 16-23) = 0x10 -> 0x10<<4 = 0x100.
        let flmap1: u32 = 0x10 << 16;
        data[0x34..0x38].copy_from_slice(&flmap1.to_le_bytes());
        let img = analyze(data);
        assert!(img.descriptor.is_some(), "descriptor should parse");
        let out = clean_me(&img, MeMode::Disable);
        assert!(out.changed, "{}", out.summary);
        let word = u32::from_le_bytes(out.data[0x100..0x104].try_into().unwrap());
        assert_ne!(word & (1 << 16), 0);
    }

    #[test]
    fn clear_passwords_blanks_values_after_markers() {
        let mut data = vec![0xAAu8; 0x1000];
        let marker = b"AdminPassword";
        data[0x200..0x200 + marker.len()].copy_from_slice(marker);
        let img = analyze(data);
        let hits = scan_passwords(&img);
        assert!(!hits.is_empty());
        let out = clear_passwords(&img);
        assert!(out.changed);
        // The value window just after the marker should now be zeroed.
        let vs = 0x200 + marker.len();
        assert!(out.data[vs..vs + 8].iter().all(|b| *b == 0x00));
    }

    #[test]
    fn clear_passwords_prefers_structured_vss_variable() {
        // Synthetic VSS2 store with an AdminPassword variable.
        let mut data = vec![0u8; 0x4000];
        let at = 0x1000usize;
        data[at..at + 16].copy_from_slice(&crate::vss::VSS2_STORE_GUID);
        data[at + 0x14] = 1;
        let name = "AdminPassword";
        let name_bytes: Vec<u8> = name
            .chars()
            .flat_map(|c| (c as u16).to_le_bytes())
            .collect();
        let value = [7u8, 7, 7, 7];
        let entry_len = 0x20 + name_bytes.len() + value.len();
        let aligned = (entry_len + 3) & !3;
        let size = 0x1C + aligned;
        data[at + 0x10..at + 0x14].copy_from_slice(&(size as u32).to_le_bytes());
        let e = at + 0x1C;
        data[e..e + 2].copy_from_slice(&0xAA55u16.to_le_bytes());
        data[e + 2] = 0x3F;
        data[e + 4..e + 8].copy_from_slice(&7u32.to_le_bytes());
        data[e + 8..e + 12].copy_from_slice(&(name_bytes.len() as u32).to_le_bytes());
        data[e + 12..e + 16].copy_from_slice(&(value.len() as u32).to_le_bytes());
        data[e + 0x20..e + 0x20 + name_bytes.len()].copy_from_slice(&name_bytes);
        data[e + 0x20 + name_bytes.len()..e + 0x20 + name_bytes.len() + value.len()]
            .copy_from_slice(&value);
        let img = analyze(data);
        let out = clear_passwords(&img);
        assert!(out.changed, "{}", out.summary);
        assert!(
            out.summary.contains("Structured VSS"),
            "summary: {}",
            out.summary
        );
        assert_eq!(out.data[e + 2], crate::vss::VARIABLE_DELETED);
    }

    #[test]
    fn me_disable_on_protected_image_carries_guidance() {
        let mut data = vec![0u8; 0x2000];
        data[0x10..0x14].copy_from_slice(&DESC_SIG.to_le_bytes());
        data[0x30..0x34].copy_from_slice(&0x04u32.to_le_bytes());
        data[0x34..0x38].copy_from_slice(&(0x10u32 << 16).to_le_bytes());
        let m = b"HP Sure Start";
        data[0x800..0x800 + m.len()].copy_from_slice(m);
        let img = analyze(data);
        let out = clean_me(&img, MeMode::Disable);
        assert!(
            out.warnings
                .iter()
                .any(|w| w.contains("Protected platform")),
            "warnings: {:?}",
            out.warnings
        );
    }

    #[test]
    fn clear_passwords_reports_nothing_when_clean() {
        let img = analyze(vec![0x11u8; 0x1000]);
        let out = clear_passwords(&img);
        assert!(!out.changed);
    }
}
