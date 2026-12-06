//! Extra firmware tools: stock-image extraction, ME/TXE inspection, region
//! replacement, EC split, NVRAM reset, Windows OEM-key backup and identity
//! lookup. Everything is offline and read-only toward hardware.
//!
//! The routines are deliberately conservative: a tool that cannot explain what
//! it found returns nothing (or a warning) instead of guessing. All edits work
//! on a copy.

use std::path::Path;

use crate::firmware::{self, FirmwareImage};
use crate::repair::{Change, Outcome};

// ---------------------------------------------------------------------------
// Small binary helpers
// ---------------------------------------------------------------------------

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn rd_u64(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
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

fn printable(b: u8) -> bool {
    (0x20..=0x7E).contains(&b)
}

fn read_ascii(d: &[u8], at: usize, max: usize) -> String {
    let end = (at + max).min(d.len());
    let mut s = String::new();
    let mut i = at;
    while i < end {
        let b = d[i];
        if printable(b) {
            s.push(b as char);
            i += 1;
        } else {
            break;
        }
    }
    s
}

fn read_utf16_name(d: &[u8], at: usize, bytes: usize) -> String {
    let end = (at + bytes).min(d.len());
    let mut s = String::new();
    let mut i = at;
    while i + 1 < end {
        let cp = u16::from_le_bytes([d[i], d[i + 1]]);
        if cp == 0 {
            break;
        }
        match char::from_u32(cp as u32) {
            Some(c) if !c.is_control() => s.push(c),
            _ => return String::new(),
        }
        i += 2;
    }
    s
}

/// A block of bytes inside a package that looks like firmware or a container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    pub offset: usize,
    pub len: usize,
    pub kind: String,
    pub detail: String,
}

impl Blob {
    pub fn end(&self) -> usize {
        self.offset.saturating_add(self.len)
    }
}

// ---------------------------------------------------------------------------
// Stock-image extraction from update packages
// ---------------------------------------------------------------------------

const DESC_SIG: [u8; 4] = [0x5A, 0xA5, 0xF0, 0x0F];

fn descriptor_blob(data: &[u8], start: usize) -> Option<Blob> {
    if start + 0x40 > data.len() {
        return None;
    }
    let regions = firmware::region_map(&data[start..]);
    if regions.is_empty() {
        return None;
    }
    let end = regions.iter().map(|r| r.end).max().unwrap_or(0);
    if end < 0x1000 || start + end > data.len() {
        return None;
    }
    Some(Blob {
        offset: start,
        len: end,
        kind: "Intel descriptor image".to_string(),
        detail: format!(
            "{} mapped region(s), {}",
            regions.len(),
            firmware::format_size(end)
        ),
    })
}

fn fv_blob(data: &[u8], sig_at: usize) -> Option<Blob> {
    if sig_at < 0x28 {
        return None;
    }
    let start = sig_at - 0x28;
    let len = rd_u64(data, start + 0x20)? as usize;
    if len < 0x48 || start + len > data.len() {
        return None;
    }
    let header_len = rd_u16(data, start + 0x30)? as usize;
    if header_len < 0x38 || header_len > len {
        return None;
    }
    Some(Blob {
        offset: start,
        len,
        kind: "UEFI firmware volume".to_string(),
        detail: format!(
            "header {} B, total {}",
            header_len,
            firmware::format_size(len)
        ),
    })
}

/// Known UEFI capsule GUIDs (little-endian byte order as stored).
const CAPSULE_GUIDS: &[[u8; 16]] = &[
    // EFI_FIRMWARE_MANAGEMENT_CAPSULE_ID_GUID
    [
        0xED, 0xD5, 0xCB, 0x6D, 0x2D, 0xE8, 0x44, 0x4C, 0xBD, 0xA1, 0x71, 0x94, 0x19, 0x9A, 0xD9,
        0x2A,
    ],
    // Windows UX capsule
    [
        0x62, 0x81, 0x8C, 0x3B, 0x8C, 0x18, 0xA4, 0x46, 0xAE, 0xC9, 0xBE, 0x43, 0xBE, 0x22, 0x55,
        0xC0,
    ],
    // EFI_FMP_CAPSULE (used by several vendors)
    [
        0x46, 0x8C, 0xB6, 0x39, 0xFB, 0xF7, 0x1B, 0x44, 0xB6, 0xEC, 0x16, 0xB0, 0xF6, 0x98, 0x21,
        0xF3,
    ],
];

fn capsule_blob(data: &[u8], at: usize) -> Option<Blob> {
    if at + 0x1C > data.len() {
        return None;
    }
    let known = CAPSULE_GUIDS
        .iter()
        .any(|g| data.get(at..at + 16) == Some(&g[..]));
    if !known {
        return None;
    }
    let header = rd_u32(data, at + 0x10)? as usize;
    let image = rd_u32(data, at + 0x18)? as usize;
    if header < 0x1C || image < header || at + image > data.len() {
        return None;
    }
    Some(Blob {
        offset: at,
        len: image,
        kind: "UEFI capsule".to_string(),
        detail: format!(
            "header {} B, total {}, GUID {}",
            header,
            firmware::format_size(image),
            guid_text(&data[at..at + 16])
        ),
    })
}

fn guid_text(g: &[u8]) -> String {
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

/// Find every firmware image and package container inside a file the user
/// opened. This is how a vendor `.exe` or update package is turned into a raw
/// image without running it.
pub fn find_blobs(data: &[u8]) -> Vec<Blob> {
    let mut out: Vec<Blob> = Vec::new();

    // Intel descriptor images (at any 4-byte aligned position).
    for sig in find_all(data, &DESC_SIG) {
        if sig < 0x10 {
            continue;
        }
        let start = sig - 0x10;
        if start % 4 != 0 {
            continue;
        }
        if let Some(b) = descriptor_blob(data, start) {
            out.push(b);
        }
    }

    // UEFI firmware volumes, including nested ones.
    for sig in find_all(data, b"_FVH") {
        if let Some(b) = fv_blob(data, sig) {
            out.push(b);
        }
    }

    // Capsules.
    for g in CAPSULE_GUIDS {
        for at in find_all(data, g) {
            if let Some(b) = capsule_blob(data, at) {
                out.push(b);
            }
        }
    }

    // A capsule with an unknown-but-plausible header, only when it wraps a
    // firmware volume. Keeps random data from being offered.
    if data.len() > 0x1C {
        for at in 0..data.len().saturating_sub(0x1C) {
            if at % 4 != 0
                || CAPSULE_GUIDS
                    .iter()
                    .any(|g| data.get(at..at + 16) == Some(&g[..]))
            {
                continue;
            }
            let header = rd_u32(data, at + 0x10).unwrap_or(0) as usize;
            let image = rd_u32(data, at + 0x18).unwrap_or(0) as usize;
            if header < 0x1C || header > 0x200 || image < 0x1000 || at + image > data.len() {
                continue;
            }
            let payload = &data[at + header..at + image];
            if payload.windows(4).any(|w| w == b"_FVH") {
                let known = CAPSULE_GUIDS
                    .iter()
                    .any(|g| data.get(at..at + 16) == Some(&g[..]));
                if !known {
                    out.push(Blob {
                        offset: at,
                        len: image,
                        kind: "UEFI capsule (vendor GUID)".to_string(),
                        detail: format!(
                            "header {} B, total {}",
                            header,
                            firmware::format_size(image)
                        ),
                    });
                }
            }
        }
    }

    // Containers that are not raw images but useful to recognise.
    if data.len() > 0x10 && &data[0..4] == b"MSCF" {
        let len = rd_u32(data, 8).unwrap_or(0) as usize;
        if len >= 0x24 && len <= data.len() {
            out.push(Blob {
                offset: 0,
                len,
                kind: "Windows cabinet (packed update)".to_string(),
                detail: "Cabinet package — use the tool's notes to unpack it first.".to_string(),
            });
        }
    }
    if data.len() > 0x100 && &data[0..2] == b"MZ" {
        out.push(Blob {
            offset: 0,
            len: data.len(),
            kind: "Windows executable (update utility)".to_string(),
            detail: "The executable itself; look for the firmware candidates below it.".to_string(),
        });
    }
    if data.len() > 4 && &data[0..4] == b"PK\x03\x04" {
        out.push(Blob {
            offset: 0,
            len: data.len(),
            kind: "ZIP archive".to_string(),
            detail: "Unpack it, then open the .bin/.rom inside.".to_string(),
        });
    }
    if data.len() > 4 && &data[0..4] == b"Rar!" {
        out.push(Blob {
            offset: 0,
            len: data.len(),
            kind: "RAR archive".to_string(),
            detail: "Unpack it, then open the .bin/.rom inside.".to_string(),
        });
    }

    // Drop exact duplicates and nested copies of a larger candidate, then sort.
    out.sort_by(|a, b| a.offset.cmp(&b.offset).then(b.len.cmp(&a.len)));
    let mut dedup: Vec<Blob> = Vec::new();
    for b in out {
        if b.len == 0 || b.end() > data.len() {
            continue;
        }
        if dedup.iter().any(|x| x.offset == b.offset && x.len == b.len) {
            continue;
        }
        dedup.push(b);
    }
    dedup
}

pub fn extract_blob(data: &[u8], blob: &Blob) -> Vec<u8> {
    let end = blob.end().min(data.len());
    if blob.offset >= end {
        Vec::new()
    } else {
        data[blob.offset..end].to_vec()
    }
}

// ---------------------------------------------------------------------------
// ME / TXE inspection
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct FptEntry {
    pub name: String,
    pub owner: String,
    pub offset: usize,
    pub len: usize,
}

#[derive(Clone, Debug)]
pub struct MeInfo {
    pub start: usize,
    pub end: usize,
    pub fpt_offset: Option<usize>,
    pub header_len: usize,
    pub checksum_ok: Option<bool>,
    pub version: Option<String>,
    pub sku: Option<String>,
    pub entries: Vec<FptEntry>,
}

fn version_after(slice: &[u8], marker: &[u8]) -> Option<String> {
    let at = find_all(slice, marker).into_iter().next()?;
    let mut i = at + marker.len();
    let end = (i + 80).min(slice.len());
    // Skip punctuation and spaces.
    while i < end && !slice[i].is_ascii_digit() {
        i += 1;
    }
    let v = read_ascii(slice, i, 32);
    let token: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if token.matches('.').count() >= 2 {
        Some(token)
    } else {
        None
    }
}

/// Pick the most plausible ME-style version (major.minor.hotfix.build) in a
/// region, used only when there is no "ME Version" label.
fn best_version(slice: &[u8]) -> Option<String> {
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < slice.len() {
        if !slice[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let s = read_ascii(slice, i, 24);
        let token: String = s
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if token.matches('.').count() >= 3 {
            let parts: Vec<&str> = token.split('.').collect();
            if parts.len() >= 4
                && parts[0].len() <= 2
                && parts[1].len() <= 2
                && parts[2].len() <= 4
                && parts[3].len() <= 4
            {
                if let Ok(major) = parts[0].parse::<u32>() {
                    if (5..=30).contains(&major) && !found.iter().any(|(_, t)| t == &token) {
                        found.push((i, token));
                    }
                }
            }
        }
        i += 1;
    }
    found.sort_by_key(|(o, _)| *o);
    found.first().map(|(_, t)| t.clone())
}

fn sku_hint(slice: &[u8]) -> Option<String> {
    for (needle, label) in [
        (&b"Consumer"[..], "Consumer"),
        (&b"Corporate"[..], "Corporate"),
        (&b"SLIM"[..], "Slim"),
        (&b"1.5MB"[..], "1.5 MB"),
        (&b"5MB"[..], "5 MB"),
    ] {
        if find_all(slice, needle).len() > 0 {
            return Some(label.to_string());
        }
    }
    None
}

/// Read the Flash Partition Table inside an ME/TXE region.
pub fn analyze_me(img: &FirmwareImage) -> Option<MeInfo> {
    let region = img.regions.iter().find(|r| r.index == 2);
    let (start, end) = match region {
        Some(r) => (r.start, r.end.min(img.data.len())),
        None => {
            // A standalone ME region file: find the FPT directly.
            let at = find_all(&img.data, b"$FPT").into_iter().next()?;
            (at.saturating_sub(0x10), img.data.len())
        }
    };
    if start >= end {
        return None;
    }
    let slice = &img.data[start..end];
    let fpt_rel = find_all(slice, b"$FPT").into_iter().next();
    let mut entries = Vec::new();
    let mut header_len = 0usize;
    let mut checksum_ok = None;
    if let Some(fpt) = fpt_rel {
        let num = rd_u32(slice, fpt + 4).unwrap_or(0).min(64) as usize;
        header_len = rd_u32(slice, fpt + 8).unwrap_or(0) as usize;
        if header_len > 0 && fpt + header_len <= slice.len() {
            let sum: u32 = slice[fpt..fpt + header_len].iter().map(|b| *b as u32).sum();
            checksum_ok = Some(sum % 256 == 0);
        }
        for i in 0..num {
            let at = fpt + 0x20 + i * 0x20;
            if at + 0x10 > slice.len() {
                break;
            }
            let name = read_ascii(slice, at, 4);
            let owner = read_ascii(slice, at + 4, 4);
            let off = rd_u32(slice, at + 8).unwrap_or(0) as usize;
            let len = rd_u32(slice, at + 12).unwrap_or(0) as usize;
            if name.is_empty() || len == 0 {
                continue;
            }
            if off.saturating_add(len) > slice.len() {
                continue;
            }
            entries.push(FptEntry {
                name,
                owner,
                offset: start + off,
                len,
            });
        }
    }

    let version = version_after(slice, b"ME Version")
        .or_else(|| version_after(slice, b"TXE Version"))
        .or_else(|| version_after(slice, b"Version"))
        .or_else(|| best_version(slice));
    let sku = sku_hint(slice);

    Some(MeInfo {
        start,
        end,
        fpt_offset: fpt_rel.map(|p| start + p),
        header_len,
        checksum_ok,
        version,
        sku,
        entries,
    })
}

// ---------------------------------------------------------------------------
// Region replacement (ME, BIOS, FD, EC, GbE)
// ---------------------------------------------------------------------------

/// Replace region `index` in `img` with bytes from a donor file. The donor may
/// be a raw region, a region extracted earlier, or a full image of the same
/// layout.
pub fn replace_region(img: &FirmwareImage, index: u8, donor: &[u8]) -> Outcome {
    let Some(target) = img.regions.iter().find(|r| r.index == index) else {
        return Outcome {
            data: img.data.clone(),
            summary: format!(
                "The image has no {} region to replace.",
                firmware::region_name(index)
            ),
            changes: Vec::new(),
            warnings: Vec::new(),
            changed: false,
        };
    };
    let want = target.size();
    let donor_name = firmware::region_name(index);

    let mut bytes: Option<Vec<u8>> = None;
    let mut source_note = String::new();
    if donor.len() == want {
        bytes = Some(donor.to_vec());
        source_note = "raw region".to_string();
    } else {
        if let Some(donor_region) = firmware::region_map(donor)
            .into_iter()
            .find(|r| r.index == index)
        {
            if donor_region.size() == want {
                bytes = Some(donor[donor_region.start..donor_region.end].to_vec());
                source_note = "matching region from the donor image".to_string();
            }
        }
        if bytes.is_none() && donor.len() < want && index == 1 {
            // A smaller BIOS image can be placed at the start of the region and
            // padded with erased-flash bytes; this is common for recovery.
            let mut v = donor.to_vec();
            v.resize(want, 0xFF);
            bytes = Some(v);
            source_note = "smaller BIOS image padded with 0xFF".to_string();
        }
    }

    let Some(bytes) = bytes else {
        return Outcome {
            data: img.data.clone(),
            summary: format!(
                "The donor is {} but the {} region needs {}. Use a donor of the same size or a full image with that region.",
                firmware::format_size(donor.len()),
                donor_name,
                firmware::format_size(want)
            ),
            changes: Vec::new(),
            warnings: vec!["Nothing was changed.".to_string()],
            changed: false,
        };
    };
    let mut data = img.data.clone();
    data[target.start..target.end].copy_from_slice(&bytes[..want]);
    Outcome {
        data,
        summary: format!(
            "Replaced the {} region ({} at 0x{:08X}) with {} from the donor.",
            donor_name,
            firmware::format_size(want),
            target.start,
            source_note
        ),
        changes: vec![Change {
            offset: target.start,
            length: want,
            note: format!("Replaced {} region", donor_name),
        }],
        warnings: vec![
            "Region replacement only works when the donor matches the chip layout. Keep your backup.".to_string(),
        ],
        changed: true,
    }
}

// ---------------------------------------------------------------------------
// EC / system-BIOS split
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct EcSplit {
    pub ec_start: usize,
    pub ec_end: usize,
    pub bios_start: usize,
    pub bios_end: usize,
    pub method: String,
}

/// Candidate ways to split a combined dump into embedded-controller firmware
/// (first part) and system BIOS (second part). A descriptor image is already
/// split, so no candidate is returned for it.
pub fn split_ec(img: &FirmwareImage) -> Vec<EcSplit> {
    if img.regions.iter().any(|r| r.index == 1) {
        return Vec::new();
    }
    let len = img.data.len();
    if len < 0x20000 {
        return Vec::new();
    }
    let mut boundaries: Vec<(usize, String)> = Vec::new();

    // A descriptor or firmware volume at a non-zero offset marks the BIOS start.
    for sig in find_all(&img.data, &DESC_SIG) {
        if sig >= 0x10 {
            let start = sig - 0x10;
            if start > 0 && start < len && firmware::region_map(&img.data[start..]).len() > 0 {
                boundaries.push((
                    start,
                    "Intel descriptor found later in the file".to_string(),
                ));
            }
        }
    }
    if let Some(first_fv) = img.volumes.iter().map(|v| v.offset).min() {
        if first_fv > 0 {
            boundaries.push((first_fv, "first UEFI firmware volume".to_string()));
        }
    }

    // Size-based splits commonly used by two-chip / combined dumps.
    let half = len / 2;
    if half * 2 == len && half >= 0x10000 {
        boundaries.push((half, "two equal halves".to_string()));
    }
    for mb in [1usize, 2, 4, 8, 16] {
        let at = mb * 1024 * 1024;
        if at > 0 && at < len && at >= 0x10000 {
            let suffix = &img.data[at..];
            let looks_like_bios =
                firmware::region_map(suffix).len() > 0 || suffix.windows(4).any(|w| w == b"_FVH");
            if looks_like_bios {
                boundaries.push((at, format!("BIOS starts at the {mb} MB boundary")));
            }
        }
    }

    boundaries.sort_by_key(|(b, _)| *b);
    let mut out = Vec::new();
    for (b, method) in boundaries {
        if b == 0 || b >= len {
            continue;
        }
        if out.iter().any(|s: &EcSplit| s.bios_start == b) {
            continue;
        }
        out.push(EcSplit {
            ec_start: 0,
            ec_end: b,
            bios_start: b,
            bios_end: len,
            method,
        });
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Signatures that commonly mark embedded-controller firmware, for a hint list.
pub fn ec_hints(img: &FirmwareImage) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (needle, label) in [
        (&b"ITE EC"[..], "ITE embedded controller"),
        (&b"IT8"[..], "ITE IT8xxx hint"),
        (&b"ENE "[..], "ENE embedded controller"),
        (&b"KB90"[..], "ENE KB90xx hint"),
        (&b"NUVOTON"[..], "Nuvoton embedded controller"),
        (&b"NPCE"[..], "Nuvoton NPCE hint"),
        (&b"SMSC"[..], "SMSC embedded controller"),
    ] {
        for at in find_all(&img.data, needle).into_iter().take(6) {
            out.push((at, format!("{label} near 0x{at:08X}")));
        }
    }
    // The 0x55AA boot marker used by several EC families.
    let mut i = 0;
    while i + 2 <= img.data.len() && out.len() < 40 {
        if img.data[i] == 0x55 && img.data[i + 1] == 0xAA && i % 2 == 0 {
            out.push((i, "0x55AA marker (EC boot block or table)".to_string()));
            i += 2;
        } else {
            i += 1;
        }
    }
    out.sort_by_key(|(o, _)| *o);
    out.truncate(40);
    out
}

// ---------------------------------------------------------------------------
// NVRAM variables
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NvarEntry {
    pub offset: usize,
    pub name: String,
    pub data_len: usize,
    pub total_len: usize,
    pub state: u8,
}

fn bios_ranges(img: &FirmwareImage) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = img
        .regions
        .iter()
        .filter(|r| r.index == 1 || r.index == 6)
        .map(|r| (r.start, r.end))
        .collect();
    if v.is_empty() {
        v.push((0, img.data.len()));
    }
    v
}

/// Find UEFI variable records (the `NVAR` layout) in the BIOS area.
pub fn find_nvar(img: &FirmwareImage) -> Vec<NvarEntry> {
    let mut out: Vec<NvarEntry> = Vec::new();
    for (start, end) in bios_ranges(img) {
        let end = end.min(img.data.len());
        if start >= end {
            continue;
        }
        let slice = &img.data[start..end];
        for rel in find_all(slice, &[0xAA, 0x55]) {
            let at = start + rel;
            if at + 0x20 > img.data.len() {
                break;
            }
            let state = img.data[at + 2];
            let attrs = rd_u32(&img.data, at + 4).unwrap_or(0);
            let name_size = rd_u32(&img.data, at + 8).unwrap_or(0) as usize;
            let data_size = rd_u32(&img.data, at + 12).unwrap_or(0) as usize;
            if attrs & 0x1 == 0 {
                continue;
            }
            if name_size < 2 || name_size > 0x400 || name_size % 2 != 0 || data_size > 0x400000 {
                continue;
            }
            let total = 0x20 + name_size + data_size;
            if total < 0x22 || at + total > img.data.len() {
                continue;
            }
            let name = read_utf16_name(&img.data, at + 0x20, name_size);
            if name.is_empty() {
                continue;
            }
            if out.iter().any(|e| e.offset == at) {
                continue;
            }
            out.push(NvarEntry {
                offset: at,
                name,
                data_len: data_size,
                total_len: total,
                state,
            });
            if out.len() >= 1000 {
                break;
            }
        }
    }
    out.sort_by_key(|e| e.offset);
    out.truncate(1000);
    out
}

/// Mark every found variable as deleted, so the firmware starts from defaults.
/// `wipe_data` also fills the value bytes with 0xFF.
pub fn clear_nvram(img: &FirmwareImage, wipe_data: bool) -> Outcome {
    let entries = find_nvar(img);
    if entries.is_empty() {
        return Outcome {
            data: img.data.clone(),
            summary: "No NVRAM variable records were found in the BIOS area.".to_string(),
            changes: Vec::new(),
            warnings: vec![
                "Some vendors keep settings in a separate store this scan cannot see.".to_string(),
            ],
            changed: false,
        };
    }
    let mut data = img.data.clone();
    let mut changes = Vec::new();
    for e in &entries {
        if e.offset + 0x20 + 0x20 > data.len() {
            continue;
        }
        data[e.offset + 2] = 0x00; // VARIABLE_HEADER.State: invalid/deleted
        if wipe_data {
            let name_bytes = rd_u32(&data, e.offset + 8).unwrap_or(0) as usize;
            let at = e.offset + 0x20 + name_bytes;
            let end = (at + e.data_len).min(data.len());
            if at < end {
                data[at..end].fill(0xFF);
            }
        }
        changes.push(Change {
            offset: e.offset,
            length: e.total_len,
            note: format!("Cleared variable \"{}\"", e.name),
        });
    }
    Outcome {
        data,
        summary: format!(
            "Cleared {} NVRAM variable(s){}. BIOS settings and any stored password should return to defaults.",
            changes.len(),
            if wipe_data { ", with their values erased" } else { "" }
        ),
        changes,
        warnings: vec![
            "This resets settings held in the visible store only. Some machines mirror settings in a second chip.".to_string(),
            "Keep your backup; a cleared store can make the machine ask for setup on the next boot.".to_string(),
        ],
        changed: true,
    }
}

// ---------------------------------------------------------------------------
// Windows OEM key (MSDM)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Msdm {
    pub offset: usize,
    pub length: usize,
    pub version: u8,
    pub raw_key: Vec<u8>,
    pub ascii_key: Option<String>,
    pub checksum_ok: bool,
}

/// A 25-character key written as five groups, if the image happens to store
/// it in readable form (some vendors also keep a text copy).
pub fn find_ascii_product_key(data: &[u8]) -> Option<String> {
    let mut i = 0;
    while i + 29 <= data.len() {
        let s = read_ascii(data, i, 29);
        if s.len() == 29 {
            let groups: Vec<&str> = s.split('-').collect();
            if groups.len() == 5
                && groups.iter().all(|g| g.len() == 5)
                && groups
                    .iter()
                    .all(|g| g.chars().all(|c| c.is_ascii_alphanumeric()))
            {
                return Some(s);
            }
        }
        i += 1;
    }
    None
}

/// Locate and validate the ACPI MSDM table (the OEM Windows key backup).
pub fn find_msdm(img: &FirmwareImage) -> Option<Msdm> {
    let at = find_all(&img.data, b"MSDM").into_iter().next()?;
    if at + 0x24 > img.data.len() {
        return None;
    }
    let length = rd_u32(&img.data, at + 4)? as usize;
    if length < 0x24 || length > 0x1000 || at + length > img.data.len() {
        return None;
    }
    let sum: u32 = img.data[at..at + length].iter().map(|b| *b as u32).sum();
    let checksum_ok = sum % 256 == 0;
    let data_at = at + 36;
    if data_at + 4 > at + length {
        return None;
    }
    let version = img.data[data_at];
    let raw_end = (data_at + 33).min(at + length);
    let raw_key = img.data[data_at + 4..raw_end].to_vec();
    let ascii_key = find_ascii_product_key(&img.data[data_at..at + length]);
    Some(Msdm {
        offset: at,
        length,
        version,
        raw_key,
        ascii_key,
        checksum_ok,
    })
}

pub fn msdm_bytes(img: &FirmwareImage, table: &Msdm) -> Vec<u8> {
    let end = (table.offset + table.length).min(img.data.len());
    if table.offset >= end {
        Vec::new()
    } else {
        img.data[table.offset..end].to_vec()
    }
}

/// A readable hexadecimal view of the raw key, grouped four bytes at a time.
pub fn hex_groups(bytes: &[u8]) -> String {
    bytes
        .chunks(4)
        .map(|c| c.iter().map(|b| format!("{b:02X}")).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------------------
// Identity / DMI strings
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub offset: usize,
    pub label: String,
    pub value: String,
}

const ID_LABELS: &[&str] = &[
    "System Serial Number",
    "Serial Number",
    "Base Board Serial Number",
    "Chassis Serial Number",
    "System Manufacturer",
    "Manufacturer",
    "Product Name",
    "Board Product",
    "Model",
    "Asset Tag",
    "System UUID",
    "UUID",
];

fn value_after(d: &[u8], at: usize) -> String {
    let mut i = at;
    let end = (at + 80).min(d.len());
    // Skip separators, spaces and NUL bytes.
    while i < end && (d[i] == 0 || d[i] == b':' || d[i] == b' ' || d[i] == b'=' || d[i] == b'\t') {
        i += 1;
    }
    // UTF-16 form: printable, NUL, printable, NUL...
    if i + 3 < d.len() && printable(d[i]) && d[i + 1] == 0 && printable(d[i + 2]) && d[i + 3] == 0 {
        let mut s = String::new();
        while i + 1 < d.len() && printable(d[i]) && d[i + 1] == 0 && s.len() < 64 {
            s.push(d[i] as char);
            i += 2;
        }
        return s;
    }
    read_ascii(d, i, 64)
}

/// Find common DMI/identity labels and the printable value that follows each.
pub fn find_identity(img: &FirmwareImage) -> Vec<Identity> {
    let mut out: Vec<Identity> = Vec::new();
    for &(start, end) in &bios_ranges(img) {
        let end = end.min(img.data.len());
        if start >= end {
            continue;
        }
        let slice = &img.data[start..end];
        for label in ID_LABELS {
            for rel in find_all(slice, label.as_bytes()) {
                let at = start + rel;
                if out.iter().any(|i| i.offset == at) {
                    continue;
                }
                let value = value_after(&img.data, at + label.len());
                if value.len() < 3 {
                    continue;
                }
                out.push(Identity {
                    offset: at,
                    label: label.to_string(),
                    value,
                });
                if out.len() >= 200 {
                    return out;
                }
            }
        }
    }
    out.sort_by_key(|i| i.offset);
    out
}

// ---------------------------------------------------------------------------
// Matching against an update's layout
// ---------------------------------------------------------------------------

/// Describe an arbitrary file in one line, for the stock builder header.
pub fn describe_file(path: &Path, data: &[u8]) -> String {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    format!("{name} — {}", firmware::format_size(data.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firmware_from(data: Vec<u8>) -> FirmwareImage {
        firmware::analyze(Path::new("test.bin"), data)
    }

    #[test]
    fn finds_descriptor_and_fv_blobs() {
        // Minimal descriptor: signature at 0x10, FLMAP0 at 0x30 with FRBA=0x40.
        let mut d = vec![0u8; 0x2000];
        d[0x10..0x14].copy_from_slice(&DESC_SIG);
        let flmap0: u32 = (0x40u32) | (1 << 16) | (1 << 8); // frba=0x40, fcba=0x100
        d[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
        // Region 1: BIOS, base 0x100, limit 0x1FF -> 0x100000..0x200000.
        d[0x44..0x48].copy_from_slice(&(0x100u32 | (0x1FFu32 << 16)).to_le_bytes());
        d[0x48..0x4C].copy_from_slice(&(0x100u32 | (0x1FFu32 << 16)).to_le_bytes());
        d.resize(0x200000, 0x00);
        let blobs = find_blobs(&d);
        assert!(blobs.iter().any(|b| b.kind.contains("Intel descriptor")));

        // A UEFI firmware volume header.
        let mut fv = vec![0u8; 0x1000];
        fv[0x28..0x2C].copy_from_slice(b"_FVH");
        let len = fv.len() as u64;
        fv[0x20..0x28].copy_from_slice(&len.to_le_bytes());
        fv[0x30..0x32].copy_from_slice(&0x38u16.to_le_bytes());
        let blobs = find_blobs(&fv);
        assert!(blobs.iter().any(|b| b.kind.contains("firmware volume")));
    }

    #[test]
    fn parses_fpt_and_version() {
        let mut d = vec![0u8; 0x4000];
        let fpt = 0x10;
        d[fpt..fpt + 4].copy_from_slice(b"$FPT");
        d[fpt + 4..fpt + 8].copy_from_slice(&1u32.to_le_bytes());
        d[fpt + 8..fpt + 12].copy_from_slice(&0x20u32.to_le_bytes());
        // One entry at fpt+0x20.
        d[fpt + 0x20..fpt + 0x24].copy_from_slice(b"FTPR");
        d[fpt + 0x24..fpt + 0x28].copy_from_slice(b"OPRM");
        d[fpt + 0x28..fpt + 0x2C].copy_from_slice(&0x100u32.to_le_bytes());
        d[fpt + 0x2C..fpt + 0x30].copy_from_slice(&0x1000u32.to_le_bytes());
        let marker = b"ME Version";
        let at = 0x1000;
        d[at..at + marker.len()].copy_from_slice(marker);
        d[at + marker.len() + 2..at + marker.len() + 14].copy_from_slice(b"11.8.50.3425");
        let img = firmware_from(d);
        let me = analyze_me(&img).expect("ME info");
        assert!(me.fpt_offset.is_some());
        assert_eq!(me.version.as_deref(), Some("11.8.50.3425"));
        assert_eq!(me.entries.len(), 1);
        assert_eq!(me.entries[0].name, "FTPR");
    }

    #[test]
    fn replace_region_accepts_a_full_donor() {
        // Build two images with the same descriptor and different BIOS bytes.
        let mut mk = |fill: u8| {
            let mut d = vec![0u8; 0x200000];
            d[0x10..0x14].copy_from_slice(&DESC_SIG);
            let flmap0: u32 = 0x40 | (1 << 16);
            d[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
            // Region table at FRBA (0x40 -> 0x400). Region 0 descriptor
            // 0..0xFF pages, region 1 BIOS 0x100..0x1FF pages.
            d[0x400..0x404].copy_from_slice(&(0u32 | (0xFFu32 << 16)).to_le_bytes());
            d[0x404..0x408].copy_from_slice(&(0x100u32 | (0x1FFu32 << 16)).to_le_bytes());
            d[0x100000..].fill(fill);
            d
        };
        let base = firmware_from(mk(0xAA));
        let donor = mk(0x55);
        let out = replace_region(&base, 1, &donor);
        assert!(out.changed);
        assert_eq!(out.data[0x100000], 0x55);
        assert_eq!(out.data[0x100000 + 0x1000], 0x55);
    }

    #[test]
    fn splits_a_combined_dump_at_the_bios_volume() {
        let mut d = vec![0u8; 0x400000];
        // BIOS firmware volume at 2 MB.
        let at = 0x200000;
        d[at + 0x28..at + 0x2C].copy_from_slice(b"_FVH");
        let len = (d.len() - at) as u64;
        d[at + 0x20..at + 0x28].copy_from_slice(&len.to_le_bytes());
        d[at + 0x30..at + 0x32].copy_from_slice(&0x38u16.to_le_bytes());
        let img = firmware_from(d);
        let splits = split_ec(&img);
        assert!(splits.iter().any(|s| s.bios_start == 0x200000));
    }

    #[test]
    fn finds_and_clears_nvar_variables() {
        let mut d = vec![0u8; 0x20000];
        let at = 0x1000;
        d[at..at + 2].copy_from_slice(&[0xAA, 0x55]);
        d[at + 2] = 0x3F;
        d[at + 4..at + 8].copy_from_slice(&1u32.to_le_bytes()); // NON_VOLATILE
        let name = "Setup";
        let name_bytes: Vec<u8> = name.bytes().flat_map(|b| [b, 0]).collect();
        d[at + 8..at + 12].copy_from_slice(&(name_bytes.len() as u32).to_le_bytes());
        d[at + 12..at + 16].copy_from_slice(&4u32.to_le_bytes());
        d[at + 0x20..at + 0x20 + name_bytes.len()].copy_from_slice(&name_bytes);
        let img = firmware_from(d);
        let entries = find_nvar(&img);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Setup");
        let out = clear_nvram(&img, true);
        assert!(out.changed);
        assert_eq!(out.data[at + 2], 0x00);
    }

    #[test]
    fn finds_msdm_table_and_ascii_key() {
        let mut d = vec![0u8; 0x10000];
        let at = 0x2000;
        d[at..at + 4].copy_from_slice(b"MSDM");
        let len = 0x24 + 33;
        d[at + 4..at + 8].copy_from_slice(&(len as u32).to_le_bytes());
        d[at + 36] = 1;
        d[at + 0x24 + 33 - 29..at + 0x24 + 33].copy_from_slice(b"ABCDE-FGHIJ-KLMNO-PQRST-UVWXY");
        let sum: u32 = d[at..at + (len as usize)].iter().map(|b| *b as u32).sum();
        let fix = (256 - (sum % 256)) % 256;
        d[at + 9] = fix as u8;
        let img = firmware_from(d);
        let m = find_msdm(&img).expect("msdm");
        assert!(m.checksum_ok);
        assert_eq!(m.version, 1);
        assert_eq!(
            m.ascii_key.as_deref(),
            Some("ABCDE-FGHIJ-KLMNO-PQRST-UVWXY")
        );
    }

    #[test]
    fn finds_identity_label_and_value() {
        let mut d = vec![0u8; 0x20000];
        let at = 0x1000;
        d[at..at + 20].copy_from_slice(b"System Serial Number");
        d[at + 20..at + 28].copy_from_slice(b"SN123456");
        let img = firmware_from(d);
        let ids = find_identity(&img);
        assert!(ids
            .iter()
            .any(|i| i.value == "SN123456" && i.label == "System Serial Number"));
    }

    #[test]
    fn reads_utf16_names() {
        let data = [b'A', 0, b'B', 0, 0, 0];
        assert_eq!(read_utf16_name(&data, 0, 6), "AB");
    }

    #[test]
    fn hex_groups_are_readable() {
        assert_eq!(hex_groups(&[1, 2, 3, 4, 5]), "01020304 05");
    }
}
