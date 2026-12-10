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
    // ASUS CAP files carry a 2 KiB header before the capsule/descriptor
    // payload; when the descriptor starts exactly at 0x800, say so (the
    // blob above already starts at the payload, header stripped).
    let asus_note = if start == 0x800 {
        " · preceded by a 2 KiB header (ASUS CAP-style) — payload starts at 0x800, header not included"
    } else {
        ""
    };
    Some(Blob {
        offset: start,
        len: end,
        kind: "Intel descriptor image".to_string(),
        detail: format!(
            "{} mapped region(s), {}{}",
            regions.len(),
            firmware::format_size(end),
            asus_note
        ),
    })
}

fn fv_blob(data: &[u8], sig_at: usize) -> Option<Blob> {
    if sig_at < 0x28 {
        return None;
    }
    let start = sig_at - 0x28;
    let len = rd_u64(data, start + 0x20)? as usize;
    if len < 0x48 || len > data.len().saturating_sub(start) {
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
            "header {} B, total {}, GUID {} · {}",
            header,
            firmware::format_size(image),
            guid_text(&data[at..at + 16]),
            capsule_payload_note(data, at, header, image)
        ),
    })
}

/// Is this capsule a full flash image (with its own flash descriptor) or
/// a BIOS-region-only payload? Decided by validating the descriptor
/// inside the capsule payload (FLMAP/FLCOMP region sizes), not by the
/// capsule's total size — the classic over-long/under-long candidate bug.
fn capsule_payload_note(data: &[u8], at: usize, header: usize, image: usize) -> String {
    let start = at + header;
    let end = (at + image).min(data.len());
    if start >= end {
        return "empty payload".to_string();
    }
    let payload = &data[start..end];
    for sig in find_all(payload, &DESC_SIG) {
        if sig < 0x10 {
            continue;
        }
        let dstart = sig - 0x10;
        let regions = firmware::region_map(&payload[dstart..]);
        if regions.is_empty() {
            continue;
        }
        let total: usize = regions.iter().map(|r| r.end).max().unwrap_or(0);
        if total >= 0x1000 && dstart + total <= payload.len() {
            return format!(
                "full flash image inside (flash descriptor maps {} at payload+0x{dstart:X})",
                firmware::format_size(total)
            );
        }
    }
    if payload.len() >= 0x2C && &payload[0x28..0x2C] == b"_FVH" {
        return "BIOS-region-only payload (firmware volume at payload start, no flash descriptor — sized by the capsule header, not by chip size)"
            .to_string();
    }
    "payload layout not classified further (no validated flash descriptor or leading firmware volume found)"
        .to_string()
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

/// BIOS blob signature used by Dell HDR capsules / recovery images.
const DELL_BIOS_SIG: [u8; 4] = [0x02, 0x02, 0x70, 0x02];
/// ME blob signature used by Dell HDR capsules.
const DELL_ME_SIG: [u8; 4] = [0x20, 0x20, 0x80, 0x0F];
/// 7-Zip archive signature (HP SoftPaq self-extracting executables).
const SEVENZ_SIG: [u8; 6] = [b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C];

/// Absolute descriptor images found anywhere in `data`:
/// (image start, regions with absolute offsets).
fn descriptor_images(data: &[u8]) -> Vec<(usize, Vec<firmware::Region>)> {
    let mut out = Vec::new();
    for sig in find_all(data, &DESC_SIG) {
        if sig < 0x10 {
            continue;
        }
        let start = sig - 0x10;
        if start % 4 != 0 {
            continue;
        }
        let regions = firmware::region_map(&data[start..]);
        if regions.is_empty() {
            continue;
        }
        let abs: Vec<firmware::Region> = regions
            .into_iter()
            .map(|r| firmware::Region {
                index: r.index,
                name: r.name,
                start: start + r.start,
                end: start + r.end,
            })
            .collect();
        out.push((start, abs));
    }
    out
}

/// End offset bounding a blob at `start`: the end of the descriptor
/// region containing it when known.
fn descriptor_bound_end(data: &[u8], start: usize) -> Option<usize> {
    for (_img_start, regions) in descriptor_images(data) {
        for r in &regions {
            if start >= r.start && start < r.end {
                return Some(r.end);
            }
        }
    }
    None
}

/// Descriptor BIOS-region size to bound PFAT extraction with, when the
/// data carries a descriptor image at all.
fn bios_bound_for(data: &[u8]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (_s, regions) in descriptor_images(data) {
        if let Some(r) = regions.iter().find(|r| r.index == 1) {
            let sz = r.size();
            if best.is_none_or(|b| sz > b) {
                best = Some(sz);
            }
        }
    }
    best
}

fn dell_blob(data: &[u8], start: usize, kind: &str, label: &str) -> Option<Blob> {
    let mut bounds: Vec<usize> = vec![data.len()];
    if let Some(end) = descriptor_bound_end(data, start) {
        bounds.push(end);
    }
    for sig in [&DELL_BIOS_SIG[..], &DELL_ME_SIG[..]] {
        for at in find_all(data, sig) {
            if at > start {
                bounds.push(at);
            }
        }
    }
    let end = bounds.into_iter().filter(|b| *b > start).min()?;
    let len = end - start;
    if len < 0x1000 {
        return None;
    }
    Some(Blob {
        offset: start,
        len,
        kind: kind.to_string(),
        detail: format!(
            "{label} — starts with the Dell HDR signature, sized to {}",
            if descriptor_bound_end(data, start).is_some() {
                "the containing descriptor region"
            } else {
                "the next Dell blob"
            }
        ),
    })
}

/// HP BIOS family/version from an `XXX_MMmm.bin`-style file name found in
/// the data, e.g. `87A1_0115.bin` -> ("87A1", "0115").
pub fn hp_bios_info(data: &[u8]) -> Option<(String, String)> {
    for at in find_all(data, b".bin") {
        // Walk back over the file-name characters.
        let mut start = at;
        while start > 0 {
            let b = data[start - 1];
            if b.is_ascii_alphanumeric() || b == b'_' {
                start -= 1;
            } else {
                break;
            }
        }
        if at - start < 5 || at - start > 32 {
            continue;
        }
        let tok = std::str::from_utf8(&data[start..at]).ok()?;
        let Some((fam, ver)) = tok.split_once('_') else {
            continue;
        };
        if fam.len() >= 2
            && fam.len() <= 8
            && ver.len() >= 2
            && fam
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && ver.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Some((fam.to_string(), ver.to_string()));
        }
    }
    None
}

fn ami_ucp_blob(data: &[u8], at: usize) -> Option<Blob> {
    let mut bounds: Vec<usize> = vec![data.len()];
    if let Some(end) = descriptor_bound_end(data, at) {
        bounds.push(end);
    }
    for other in find_all(data, b"@AMI") {
        if other > at {
            bounds.push(other);
        }
    }
    let end = *bounds.iter().filter(|b| **b > at + 0x100).min()?;
    let len = end - at;
    if len < 0x1000 {
        return None;
    }
    // Only offer it when real firmware follows inside the bound.
    let slice = &data[at..end];
    let has_fw = slice.windows(4).any(|w| w == DESC_SIG)
        || slice.windows(4).any(|w| w == b"_FVH")
        || !find_all(slice, crate::pfat::PFAT_SIGNATURE).is_empty();
    if !has_fw {
        return None;
    }
    let mut detail = "AMI UCP payload (@AMI) in an update executable.".to_string();
    // The XXX_MMmm.bin name may sit in the payload header just before
    // the @AMI tag, so search a window around the payload.
    let win_start = at.saturating_sub(0x4000);
    if let Some((fam, ver)) = hp_bios_info(&data[win_start..end]) {
        detail.push_str(&format!(
            " HP BIOS family {fam}, version {ver} (from an XXX_MMmm-style name)."
        ));
    }
    Some(Blob {
        offset: at,
        len,
        kind: "AMI UCP payload (@AMI)".to_string(),
        detail,
    })
}

fn guid_be_hex(g: &[u8]) -> String {
    let mut s = String::new();
    for chunk in g.chunks_exact(4) {
        for b in chunk.iter().rev() {
            s.push_str(&format!("{b:02X}"));
        }
    }
    s
}

fn pfs_entry_version(types: &[u8], fields: &[u16]) -> String {
    let mut v = String::new();
    for (i, f) in fields.iter().enumerate() {
        let sep = if i + 1 < fields.len() { "." } else { "" };
        match types.get(i).copied() {
            Some(b'A') => v.push_str(&format!("{f:X}{sep}")),
            Some(b'N') => v.push_str(&format!("{f}{sep}")),
            Some(0) | Some(b' ') | None => {}
            Some(_) => v.push_str(&format!("{f:X}{sep}")),
        }
    }
    v.trim_matches('.').to_string()
}

/// Dell PFS (`PFS.HDR.`) containers: header is tag / version / payload
/// size (0x10 bytes); each entry is a revision-1 (0x48 B) or revision-2
/// (0x58 B) header — GUID, header version, version fields, then
/// DataSize / DataSigSize / DataMetSize / DataMetSigSize at +0x28 —
/// followed by data, signature and metadata blocks.
fn dell_pfs_blobs(data: &[u8]) -> Vec<Blob> {
    let mut out = Vec::new();
    for at in find_all(data, b"PFS.HDR.") {
        if at + 0x10 > data.len() {
            continue;
        }
        let version = rd_u32(data, at + 8).unwrap_or(0);
        let payload = rd_u32(data, at + 0x0C).unwrap_or(0) as usize;
        if payload == 0 || at + 0x10 + payload > data.len() {
            continue;
        }
        let total = 0x10 + payload;
        out.push(Blob {
            offset: at,
            len: total,
            kind: "Dell PFS container".to_string(),
            detail: format!(
                "PFS header version {version}, payload {}",
                firmware::format_size(payload)
            ),
        });
        let payload_end = at + total;
        let mut pos = at + 0x10;
        while pos + 0x58 <= payload_end {
            let entry_ver = rd_u32(data, pos + 0x10).unwrap_or(0);
            let entry_size = match entry_ver {
                1 => 0x48usize,
                2 => 0x58usize,
                _ => break,
            };
            if pos + entry_size > payload_end {
                break;
            }
            let data_size = rd_u32(data, pos + 0x28).unwrap_or(0) as usize;
            let sig_size = rd_u32(data, pos + 0x2C).unwrap_or(0) as usize;
            let met_size = rd_u32(data, pos + 0x30).unwrap_or(0) as usize;
            let msig_size = rd_u32(data, pos + 0x34).unwrap_or(0) as usize;
            let data_at = pos + entry_size;
            if data_size == 0 || data_at + data_size > payload_end {
                break;
            }
            let guid_hex = guid_be_hex(&data[pos..pos + 16]);
            let mut vtypes = [0u8; 4];
            let mut vfields = [0u16; 4];
            for i in 0..4 {
                vtypes[i] = data.get(pos + 0x14 + i).copied().unwrap_or(0);
                vfields[i] = rd_u16(data, pos + 0x18 + i * 2).unwrap_or(0);
            }
            let ver = pfs_entry_version(&vtypes, &vfields);
            let role = match guid_hex.as_str() {
                "E0717CE3A9BB25824B9F0DC8FD041960" | "B033CB16EC9B45A14055F80E4D583FD3" => {
                    " (PFS name-info entry — not firmware)"
                }
                "D086AFEE3ADBAEA94D5CED583C880BB7" => " (PFS signature-info entry — not firmware)",
                "900FAE60437F3AB14055F456AC9FDA84" => " (zlib-compressed sub-PFS volume)",
                _ => "",
            };
            let is_zlib = data.get(data_at).is_some_and(|b| *b == 0x78);
            out.push(Blob {
                offset: data_at,
                len: data_size,
                kind: "Dell PFS entry".to_string(),
                detail: format!(
                    "GUID {guid_hex}{} · version {} · {} · {}{}",
                    if ver.is_empty() { "-" } else { &ver },
                    firmware::format_size(data_size),
                    role,
                    if is_zlib {
                        "Entry starts with zlib (compressed). "
                    } else {
                        ""
                    },
                    if crate::pfat::contains_pfat(&data[data_at..data_at + data_size]) {
                        "Contains an AMI PFAT payload (listed above)."
                    } else {
                        ""
                    }
                ),
            });
            pos = data_at + data_size + sig_size + met_size + msig_size;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Microsoft cabinet (MS-CAB) parsing: stored, MSZIP and LZX folders
// decode offline (LZX via src/lzx.rs); Quantum folders are reported
// honestly instead of failing.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CabinetFile {
    pub name: String,
    pub data: Vec<u8>,
}

struct CabFileMeta {
    name: String,
    uncomp_size: usize,
    folder_offset: usize,
    folder: usize,
}

fn cabinet_summary(data: &[u8], at: usize) -> Option<(u16, usize, usize)> {
    let cab = data.get(at..)?;
    if cab.len() < 0x24 || &cab[0..4] != b"MSCF" {
        return None;
    }
    let folders = u16::from_le_bytes(cab.get(0x1A..0x1C)?.try_into().ok()?) as usize;
    let files = u16::from_le_bytes(cab.get(0x1C..0x1E)?.try_into().ok()?) as usize;
    let flags = u16::from_le_bytes(cab.get(0x1E..0x20)?.try_into().ok()?);
    let mut pos = 0x24usize;
    if flags & 0x4 != 0 {
        if cab.len() < pos + 4 {
            return None;
        }
        let hdr_reserve = u16::from_le_bytes(cab[pos..pos + 2].try_into().ok()?) as usize;
        pos += 4 + hdr_reserve;
    }
    let skip_strings = |pos: &mut usize, count: usize, cab: &[u8]| -> Option<()> {
        for _ in 0..count {
            while *pos < cab.len() && cab[*pos] != 0 {
                *pos += 1;
            }
            *pos += 1;
        }
        Some(())
    };
    if flags & 0x1 != 0 {
        skip_strings(&mut pos, 2, cab)?;
    }
    if flags & 0x2 != 0 {
        skip_strings(&mut pos, 2, cab)?;
    }
    if folders == 0 || pos + 8 > cab.len() {
        return None;
    }
    let comp = u16::from_le_bytes(cab.get(pos + 6..pos + 8)?.try_into().ok()?);
    Some((comp, folders, files))
}

/// Unpack the first MS-CAB cabinet in `data` (stored or MSZIP folders).
/// Folder streams are decoded block by block (`CK` MSZIP blocks carry raw
/// DEFLATE streams); each listed file is sliced out of its folder stream.
pub fn unpack_cabinet(data: &[u8]) -> Result<Vec<CabinetFile>, String> {
    let at = find_all(data, b"MSCF")
        .into_iter()
        .next()
        .ok_or_else(|| "No cabinet (MSCF) signature was found in this file.".to_string())?;
    unpack_cabinet_at(data, at)
}

pub fn unpack_cabinet_at(data: &[u8], at: usize) -> Result<Vec<CabinetFile>, String> {
    use std::io::Read;
    let cab = data
        .get(at..)
        .filter(|c| c.len() >= 0x24)
        .ok_or_else(|| "Cabinet header is truncated.".to_string())?;
    if &cab[0..4] != b"MSCF" {
        return Err("No cabinet (MSCF) signature at that offset.".to_string());
    }
    let coff_files = rd_u32(cab, 0x10).unwrap_or(0) as usize;
    let folder_count = u16::from_le_bytes(cab[0x1A..0x1C].try_into().unwrap()) as usize;
    let file_count = u16::from_le_bytes(cab[0x1C..0x1E].try_into().unwrap()) as usize;
    let flags = u16::from_le_bytes(cab[0x1E..0x20].try_into().unwrap());
    let mut pos = 0x24usize;
    let mut folder_reserve = 0usize;
    if flags & 0x4 != 0 {
        if cab.len() < pos + 4 {
            return Err("Cabinet reserve header is truncated.".to_string());
        }
        let hdr_reserve = u16::from_le_bytes(cab[pos..pos + 2].try_into().unwrap()) as usize;
        folder_reserve = cab[pos + 2] as usize;
        pos += 4 + hdr_reserve;
    }
    for _ in 0..((flags & 0x1 != 0) as usize + (flags & 0x2 != 0) as usize) * 2 {
        while pos < cab.len() && cab[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    let entry_len = 8 + folder_reserve;
    // Folder table normally sits just before the file table.
    let mut folder_at = pos;
    if folder_at + folder_count * entry_len > coff_files || coff_files > cab.len() {
        folder_at = coff_files.saturating_sub(folder_count * entry_len);
    }
    if folder_count == 0 || folder_at + folder_count * entry_len > cab.len() {
        return Err("Cabinet folder table is out of range.".to_string());
    }
    struct Folder {
        start: usize,
        blocks: usize,
        comp: u16,
    }
    let mut folders: Vec<Folder> = Vec::new();
    for i in 0..folder_count {
        let e = folder_at + i * entry_len;
        folders.push(Folder {
            start: rd_u32(cab, e).unwrap_or(0) as usize,
            blocks: u16::from_le_bytes(cab[e + 4..e + 6].try_into().unwrap()) as usize,
            comp: u16::from_le_bytes(cab[e + 6..e + 8].try_into().unwrap()),
        });
    }
    // File table at coff_files.
    let mut metas: Vec<CabFileMeta> = Vec::new();
    let mut fp = coff_files;
    for _ in 0..file_count {
        if fp + 16 > cab.len() {
            return Err("Cabinet file table is truncated.".to_string());
        }
        let uncomp = rd_u32(cab, fp).unwrap_or(0) as usize;
        let foff = rd_u32(cab, fp + 4).unwrap_or(0) as usize;
        let folder = u16::from_le_bytes(cab[fp + 8..fp + 10].try_into().unwrap()) as usize;
        let name_start = fp + 16;
        let mut ne = name_start;
        while ne < cab.len() && cab[ne] != 0 {
            ne += 1;
        }
        let name = String::from_utf8_lossy(&cab[name_start..ne]).into_owned();
        metas.push(CabFileMeta {
            name,
            uncomp_size: uncomp,
            folder_offset: foff,
            folder,
        });
        fp = ne + 1;
    }
    // Decode each folder stream.
    let mut streams: Vec<Vec<u8>> = Vec::new();
    for folder in &folders {
        let method = folder.comp & 0xF;
        if method == 3 {
            // LZX folder: the CFDATA payloads concatenate into one LZX
            // stream (src/lzx.rs, implemented from Microsoft's public LZX
            // specification). The window exponent is bits 8..13 of the
            // folder's typeCompress field.
            let window_bits = ((folder.comp >> 8) & 0x1F) as u32;
            let mut packed: Vec<u8> = Vec::new();
            let mut total_uncomp: usize = 0;
            let mut bp = folder.start;
            for _ in 0..folder.blocks {
                if bp + 8 > cab.len() {
                    return Err("Cabinet data block is truncated.".to_string());
                }
                let cb_data = u16::from_le_bytes(cab[bp + 4..bp + 6].try_into().unwrap()) as usize;
                let cb_uncomp =
                    u16::from_le_bytes(cab[bp + 6..bp + 8].try_into().unwrap()) as usize;
                let block_at = bp + 8;
                if block_at + cb_data > cab.len() {
                    return Err("Cabinet data block runs past the end of the file.".to_string());
                }
                total_uncomp = total_uncomp.saturating_add(cb_uncomp);
                if total_uncomp > 512 * 1024 * 1024 {
                    return Err(
                        "Cabinet expands beyond 512 MiB; refusing to unpack it.".to_string()
                    );
                }
                packed.extend_from_slice(&cab[block_at..block_at + cb_data]);
                bp = block_at + cb_data;
            }
            let stream = crate::lzx::decode(&packed, window_bits, total_uncomp)
                .map_err(|e| format!("LZX folder could not be decoded: {e}"))?;
            streams.push(stream);
            continue;
        }
        if method == 2 {
            return Err(
                "Quantum cabinet — needs a dedicated decoder. The files inside were not extracted."
                    .to_string(),
            );
        }
        if method > 3 {
            return Err(format!(
                "Cabinet uses an unrecognised compression type ({method})."
            ));
        }
        let mut stream: Vec<u8> = Vec::new();
        let mut bp = folder.start;
        for _ in 0..folder.blocks {
            if bp + 8 > cab.len() {
                return Err("Cabinet data block is truncated.".to_string());
            }
            let cb_data = u16::from_le_bytes(cab[bp + 4..bp + 6].try_into().unwrap()) as usize;
            let cb_uncomp = u16::from_le_bytes(cab[bp + 6..bp + 8].try_into().unwrap()) as usize;
            let block_at = bp + 8;
            if block_at + cb_data > cab.len() {
                return Err("Cabinet data block runs past the end of the file.".to_string());
            }
            if stream.len() + cb_uncomp > 512 * 1024 * 1024 {
                return Err("Cabinet expands beyond 512 MiB; refusing to unpack it.".to_string());
            }
            let payload = &cab[block_at..block_at + cb_data];
            if method == 1 {
                if payload.len() < 2 || &payload[0..2] != b"CK" {
                    return Err("MSZIP block does not start with the CK marker.".to_string());
                }
                let mut decoder = flate2::read::DeflateDecoder::new(&payload[2..]);
                let mut out = Vec::with_capacity(cb_uncomp);
                decoder
                    .read_to_end(&mut out)
                    .map_err(|e| format!("MSZIP block failed to decode ({e}). Blocks that reference the previous 32 KiB window across blocks are not supported."))?;
                if out.len() != cb_uncomp {
                    return Err(format!(
                        "MSZIP block decoded to {} bytes, expected {}. Blocks that reference the previous 32 KiB window across blocks are not supported.",
                        out.len(),
                        cb_uncomp
                    ));
                }
                stream.extend_from_slice(&out);
            } else {
                if cb_data != cb_uncomp {
                    return Err("Stored cabinet block size mismatch.".to_string());
                }
                stream.extend_from_slice(payload);
            }
            bp = block_at + cb_data;
        }
        streams.push(stream);
    }
    let mut files = Vec::new();
    for m in metas {
        let Some(stream) = streams.get(m.folder) else {
            continue;
        };
        let end = m.folder_offset.saturating_add(m.uncomp_size);
        if end > stream.len() {
            return Err(format!(
                "Cabinet file {} runs past its folder stream.",
                m.name
            ));
        }
        files.push(CabinetFile {
            name: m.name,
            data: stream[m.folder_offset..end].to_vec(),
        });
    }
    Ok(files)
}

// ---------------------------------------------------------------------------
// More vendor packages: Toshiba / Sony VAIO / Panasonic / Fujitsu (static)
// ---------------------------------------------------------------------------
//
// These families ship DOS/Windows update utilities whose inner layouts
// vary by model and are not fully documented, so detection is by vendor
// marker string plus firmware validation: a marker only becomes a sized
// candidate when a descriptor, firmware volume or capsule is present
// inside the bounded span (the inner candidates are then listed by the
// main scan below, which is the recursive payload scan). When no
// firmware validates inside, the container is still reported with an
// honest "unsupported sub-format" note instead of a guessed size.
// Nothing is ever executed.

fn slice_has_firmware(data: &[u8], start: usize, end: usize) -> bool {
    let end = end.min(data.len());
    if start >= end {
        return false;
    }
    let slice = &data[start..end];
    slice.windows(4).any(|w| w == DESC_SIG)
        || slice.windows(4).any(|w| w == b"_FVH")
        || CAPSULE_GUIDS
            .iter()
            .any(|g| slice.windows(16).any(|w| w == &g[..]))
}

/// Start of the update executable a marker belongs to: the nearest `MZ`
/// at or before the marker (within a small window), else the marker.
fn mz_start_before(data: &[u8], at: usize, window: usize) -> usize {
    let lo = at.saturating_sub(window);
    find_all(&data[lo..at.min(data.len())], b"MZ")
        .into_iter()
        .last()
        .map(|rel| lo + rel)
        .unwrap_or(at)
}

fn vendor_marker_blobs(data: &[u8], markers: &[&[u8]], kind: &str, blurb: &str) -> Vec<Blob> {
    let mut hits: Vec<usize> = Vec::new();
    for m in markers {
        hits.extend(find_all(data, m));
    }
    hits.sort_unstable();
    hits.dedup();
    let mut out = Vec::new();
    for &at in &hits {
        let start = mz_start_before(data, at, 0x4000);
        let mut bounds: Vec<usize> = vec![data.len()];
        if let Some(end) = descriptor_bound_end(data, at) {
            bounds.push(end);
        }
        for other in &hits {
            if *other > at {
                bounds.push(*other);
            }
        }
        let end = *bounds
            .iter()
            .filter(|b| **b > start)
            .min()
            .unwrap_or(&data.len());
        let len = end.saturating_sub(start);
        if len < 0x400 {
            continue;
        }
        let detail = if slice_has_firmware(data, start, end) {
            format!(
                "{blurb} Payload sized to the next marker or descriptor bound; inner descriptor/volume/capsule candidates inside it are listed separately. Nothing was executed."
            )
        } else if !find_all(&data[start..end], b"MSCF").is_empty() {
            format!(
                "{blurb} Container marker detected; no descriptor, firmware volume or capsule validated inside it, but a Microsoft cabinet was found in this span — unpack it from its cabinet candidate above (stored/MSZIP/LZX cabinets decode offline). The rest of the inner payload (other sub-format) is unsupported here. Nothing was executed."
            )
        } else {
            format!(
                "{blurb} Container marker detected, but no descriptor, firmware volume or capsule validated inside it — the inner payload is compressed or in another sub-format (unsupported here) and was not decoded. Nothing was executed."
            )
        };
        out.push(Blob {
            offset: start,
            len,
            kind: kind.to_string(),
            detail,
        });
    }
    out
}

/// Paired-marker package detection: a primary vendor marker with one of
/// the secondary markers nearby, sized to the next marker/descriptor
/// bound like `vendor_marker_blobs`. When `require_mz` is set the
/// package must start at an `MZ` executable header, which keeps plain
/// identity strings in a raw dump from being offered as packages.
fn paired_marker_blobs(
    data: &[u8],
    primary: &[u8],
    secondaries: &[&[u8]],
    kind: &str,
    blurb: &str,
    require_mz: bool,
) -> Vec<Blob> {
    let mut out = Vec::new();
    let hits = find_all(data, primary);
    for &at in &hits {
        let lo = at.saturating_sub(0x2000);
        let hi = (at + 0x2000).min(data.len());
        let window = &data[lo..hi];
        if !secondaries.iter().any(|s| !find_all(window, s).is_empty()) {
            continue;
        }
        let start = mz_start_before(data, at, 0x4000);
        if require_mz && data.get(start..start + 2) != Some(&b"MZ"[..]) {
            continue;
        }
        let mut end = data.len();
        if let Some(bound) = descriptor_bound_end(data, at) {
            end = end.min(bound);
        }
        if let Some(next) = hits.iter().find(|h| **h > at) {
            end = end.min(*next);
        }
        let len = end.saturating_sub(start);
        if len < 0x400 {
            continue;
        }
        let detail = if slice_has_firmware(data, start, end) {
            format!(
                "{blurb} Detected statically; inner firmware candidates are listed separately. Nothing was executed."
            )
        } else {
            format!(
                "{blurb} Detected statically, but no descriptor, firmware volume or capsule validated inside — the inner payload sub-format is unsupported here and was not decoded. Nothing was executed."
            )
        };
        out.push(Blob {
            offset: start,
            len,
            kind: kind.to_string(),
            detail,
        });
    }
    out
}

/// Sony VAIO Package Manager containers: a `VAIO` marker with
/// `Package Manager` in the same neighbourhood.
fn sony_vaio_blobs(data: &[u8]) -> Vec<Blob> {
    paired_marker_blobs(
        data,
        b"VAIO",
        &[b"Package Manager", b"VAIO Package Manager"],
        "Sony VAIO package (Package Manager container)",
        "Sony VAIO Package Manager container.",
        false,
    )
}

/// ASUS update packages: an `MZ` installer mentioning ASUS plus BIOS/CAP
/// nearby (the static payload scan above lists the firmware inside), or
/// the 2 KiB CAP header shape handled in `descriptor_blob`.
fn asus_blobs(data: &[u8]) -> Vec<Blob> {
    paired_marker_blobs(
        data,
        b"ASUS",
        &[b"BIOS", b"CAP", b"UEFI"],
        "ASUS update package (CAP / exe installer)",
        "ASUS BIOS update installer detected statically.",
        true,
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
            if !(0x1C..=0x200).contains(&header) || image < 0x1000 || at + image > data.len() {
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

    // Microsoft cabinets (MS-CAB): HP ROM.CAB and fwupd/LVFS `.cab`
    // downloads. Compression is read from the first folder header:
    // 0 stored, 1 MSZIP (raw DEFLATE in `CK` blocks), 3 LZX.
    for at in find_all(data, b"MSCF") {
        let len = rd_u32(data, at + 8).unwrap_or(0) as usize;
        if len < 0x24 || at + len > data.len() {
            continue;
        }
        let (comp, folders, files) = cabinet_summary(data, at).unwrap_or((1, 0, 0));
        let (kind, detail) = match comp & 0xF {
            0 => (
                "Stored cabinet (uncompressed)".to_string(),
                format!("{folders} folder(s), {files} file(s). Use the unpack button below to extract them."),
            ),
            1 => (
                "MSZIP cabinet (ROM.CAB style)".to_string(),
                format!("{folders} folder(s), {files} file(s), MSZIP compression. Use the unpack button below to extract them."),
            ),
            3 => (
                "LZX cabinet".to_string(),
                format!(
                    "{folders} folder(s), {files} file(s), LZX compression ({} byte window). Use the unpack button below to extract them. (Validated with synthetic LZX streams built for tests; no vendor cabinet was used.)",
                    1usize << ((comp >> 8) & 0x1F)
                ),
            ),
            2 => (
                "Quantum cabinet".to_string(),
                "Quantum cabinet — needs a dedicated decoder. The files inside were not extracted.".to_string(),
            ),
            _ => (
                "Windows cabinet (packed update)".to_string(),
                "Cabinet package with an unrecognised compression type.".to_string(),
            ),
        };
        out.push(Blob {
            offset: at,
            len,
            kind,
            detail,
        });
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

    // --- Vendor package chains (static only; nothing is ever executed) ---

    // Dell HDR blobs: BIOS starts 02 02 70 02, ME starts 20 20 80 0F.
    // Sizes are bounded by the containing descriptor region when the
    // capsule carries one, else by the next Dell signature.
    for sig in find_all(data, &DELL_BIOS_SIG) {
        if let Some(b) = dell_blob(data, sig, "Dell HDR BIOS region", "BIOS_BIOS.bin candidate") {
            out.push(b);
        }
    }
    for sig in find_all(data, &DELL_ME_SIG) {
        if let Some(b) = dell_blob(data, sig, "Dell HDR ME region", "ME candidate") {
            out.push(b);
        }
    }

    // AMI PFAT (BIOS Guard) containers and their components.
    for img in crate::pfat::parse_all(data, bios_bound_for(data)) {
        out.push(Blob {
            offset: img.offset,
            len: img.total_len,
            kind: "AMI PFAT (BIOS Guard) container".to_string(),
            detail: format!(
                "{} component(s). Merged components do not necessarily form a flashable image — pick the BIOS component itself.",
                img.components.len()
            ),
        });
        for c in &img.components {
            out.push(Blob {
                offset: c.offset,
                len: c.len,
                kind: if c.nested {
                    "AMI PFAT component (nested)".to_string()
                } else {
                    "AMI PFAT component".to_string()
                },
                detail: format!("{} · revision {}", c.name, c.revision)
                    + if c.bounded {
                        " · clipped to the descriptor BIOS-region size"
                    } else {
                        ""
                    },
            });
        }
        if let Some((off, len)) = img.trailing_oem {
            out.push(Blob {
                offset: off,
                len,
                kind: "AMI PFAT trailing OEM data".to_string(),
                detail:
                    "Data after the last PFAT component; usefulness depends on the vendor tool."
                        .to_string(),
            });
        }
    }

    // Dell PFS containers and entries.
    for b in dell_pfs_blobs(data) {
        out.push(b);
    }

    // HP SoftPaq: a 7z self-extracting executable wrapping Winflash /
    // BIOSUpdate payloads that carry AMI UCP (`@AMI`) modules.
    let sevenz = find_all(data, &SEVENZ_SIG);
    for at in &sevenz {
        out.push(Blob {
            offset: *at,
            len: data.len() - *at,
            kind: "HP SoftPaq (7z self-extracting archive)".to_string(),
            detail: "SoftPaq detected statically; inner executables and @AMI payloads are listed below. Nothing was executed.".to_string(),
        });
    }
    let outer_exe = data.len() > 2 && &data[0..2] == b"MZ";
    let inno = find_all(data, b"Inno Setup");
    // Nested update executables inside an outer installer (HP Winflash,
    // Lenovo Insyde iFlash / InnoSetup payloads, Dell DUP helpers).
    if outer_exe || !sevenz.is_empty() || !inno.is_empty() {
        let mzs = find_all(data, b"MZ");
        for (idx, at) in mzs.iter().enumerate() {
            if *at == 0 {
                continue;
            }
            let end = mzs.get(idx + 1).copied().unwrap_or(data.len());
            let len = end.saturating_sub(*at);
            if len < 0x400 {
                continue;
            }
            let window_end = (*at + 0x8000).min(data.len());
            let mut names: Vec<&str> = Vec::new();
            for probe in ["Winflash", "BIOSUpdate", "HPQFlash", "Insyde", "iFlash"] {
                if !find_all(&data[*at..window_end], probe.as_bytes()).is_empty() {
                    names.push(probe);
                }
            }
            out.push(Blob {
                offset: *at,
                len,
                kind: "Nested update executable".to_string(),
                detail: if names.is_empty() {
                    "Inner .exe payload inside the outer installer; firmware blobs inside it are listed too.".to_string()
                } else {
                    format!("Inner payload mentions: {}. Scan or save it, then open it as a package.", names.join(", "))
                },
            });
            if out.len() > 512 {
                break;
            }
        }
    }
    // AMI UCP payloads (`@AMI` tagged modules in HP/Lenovo updaters).
    for at in find_all(data, b"@AMI") {
        if let Some(b) = ami_ucp_blob(data, at) {
            out.push(b);
        }
    }
    // Installer wrapper markers (Lenovo InnoSetup / Insyde iFlash).
    for (needle, kind) in [
        (&b"Inno Setup"[..], "Inno Setup installer wrapper"),
        (&b"iFlash"[..], "Insyde iFlash wrapper"),
        (&b"iFdPacker"[..], "Insyde iFdPacker wrapper"),
    ] {
        for at in find_all(data, needle).into_iter().take(2) {
            out.push(Blob {
                offset: at,
                len: (data.len() - at).min(0x1000),
                kind: kind.to_string(),
                detail: "Wrapper detected statically. The nested executables and firmware blobs inside are listed above; nothing was executed.".to_string(),
            });
        }
    }

    // Toshiba COM-style update utilities, Sony VAIO Package Manager,
    // Panasonic and Fujitsu (SFX/UPC-style) packages: vendor-marker
    // detection with firmware-validated sizing (see helpers above). The
    // plain descriptor/FV/capsule scan at the top of this function is
    // the recursive payload scan for everything inside them.
    out.extend(vendor_marker_blobs(
        data,
        &[b"TOSHIBA", b"Toshiba"],
        "Toshiba update package (BIOS update utility)",
        "Toshiba marker in a DOS COM/EXE-style update utility.",
    ));
    out.extend(sony_vaio_blobs(data));
    out.extend(vendor_marker_blobs(
        data,
        &[b"Panasonic"],
        "Panasonic update package (SFX/UPC-style)",
        "Panasonic marker in an update package.",
    ));
    out.extend(vendor_marker_blobs(
        data,
        &[b"FUJITSU", b"Fujitsu"],
        "Fujitsu update package (SFX/UPC-style)",
        "Fujitsu marker in an update package.",
    ));

    // ASUS exe-installer packages (CAP files with a 2 KiB header are
    // handled above at the descriptor: blob starts at the payload).
    out.extend(asus_blobs(data));

    // Phoenix (TDK/SecureCore era) and Award (CBROM/MODBIN era) module
    // containers, Portwell EFI packages and Gigabyte desktop AMI
    // capsules: paired-marker detection with firmware validation, the
    // same honest pattern as the vendor markers above. Where the inner
    // layout is packed undocumented modules, the blob says so plainly.
    out.extend(paired_marker_blobs(
        data,
        b"Phoenix",
        &[b"TDK", b"SecureCore", b"PhoenixBIOS"],
        "Phoenix update package (TDK/SecureCore style)",
        "Phoenix marker pair in an update package; the TDK module packing is not decoded here.",
        true,
    ));
    out.extend(paired_marker_blobs(
        data,
        b"Award",
        &[b"CBROM", b"MODBIN", b"AWARD"],
        "Award update package (CBROM/MODBIN era)",
        "Award marker pair in an update package; Award module containers are not decoded here.",
        true,
    ));
    out.extend(paired_marker_blobs(
        data,
        b"Portwell",
        &[b"EFI", b"UEFI", b"BIOS"],
        "Portwell EFI update package",
        "Portwell marker in an EFI update package.",
        true,
    ));
    out.extend(paired_marker_blobs(
        data,
        b"GIGABYTE",
        &[b"AMI", b"UEFI", b"BIOS"],
        "Gigabyte desktop AMI capsule/package",
        "Gigabyte marker in a desktop AMI package.",
        true,
    ));
    out.extend(paired_marker_blobs(
        data,
        b"Gigabyte",
        &[b"AMI", b"UEFI", b"BIOS"],
        "Gigabyte desktop AMI capsule/package",
        "Gigabyte marker in a desktop AMI package.",
        true,
    ));

    // HP EVSA: signature located and bounded only. The EVSA layout is not
    // publicly documented well enough to parse safely, so no structure is
    // invented here — location plus a bound (next descriptor end or EOF)
    // is reported, explicitly not a claimed size.
    for at in find_all(data, b"EVSA") {
        let bound = descriptor_bound_end(data, at).unwrap_or(data.len());
        let len = bound.saturating_sub(at);
        if len == 0 {
            continue;
        }
        out.push(Blob {
            offset: at,
            len,
            kind: "HP EVSA region (detected, not parsed)".to_string(),
            detail: format!(
                "EVSA signature at 0x{at:08X}. The EVSA layout is undocumented, so only its location is reported; {} shown is the distance to the next descriptor bound or end of file, not a verified EVSA size. Nothing was decoded or executed.",
                firmware::format_size(len)
            ),
        });
    }

    // Apple IM4P payloads (split statically) and PBZX streams (decoded
    // when the chunk table validates; see apple.rs).
    for p in crate::apple::parse_im4p(data) {
        let type_label = if p.fourcc.is_empty() {
            "unknown type".to_string()
        } else {
            p.fourcc.clone()
        };
        out.push(Blob {
            offset: p.offset,
            len: p.total_len,
            kind: format!("Apple IM4P container ({type_label})"),
            detail: format!(
                "IM4P header at 0x{:08X}, total {}.{} Nothing was executed.",
                p.offset,
                firmware::format_size(p.total_len),
                if p.description.is_empty() {
                    String::new()
                } else {
                    format!(" Description: {}.", p.description)
                }
            ),
        });
        out.push(Blob {
            offset: p.payload_offset,
            len: p.payload_len,
            kind: format!("Apple IM4P payload ({type_label})"),
            detail:
                "Payload bytes after the 0x2C IM4P header — save this candidate or open it to inspect the firmware it carries."
                    .to_string(),
        });
    }
    for at in crate::apple::find_pbzx(data) {
        match crate::apple::decode_pbzx_at(data, at) {
            Ok(decoded) => out.push(Blob {
                offset: at,
                len: decoded.consumed,
                kind: "Apple PBZX decoded stream".to_string(),
                detail: format!(
                    "{} chunk(s) decoded to {} (usually a CPIO archive). Saving or opening this candidate gives the decoded bytes — see apple.rs for the supported chunk kinds. Nothing was executed.",
                    decoded.chunks.len(),
                    firmware::format_size(decoded.payload.len())
                ),
            }),
            Err(e) => out.push(Blob {
                offset: at,
                len: data.len() - at,
                kind: "Apple PBZX compressed stream".to_string(),
                detail: format!(
                    "PBZX chunked compression detected but this stream was not decoded: {e}. Decompress it with an Apple OTA/pbzx tool first, then scan the result."
                ),
            }),
        }
    }

    // Drop exact duplicates and nested copies of a larger candidate, then sort.
    out.sort_by(|a, b| a.offset.cmp(&b.offset).then(b.len.cmp(&a.len)));
    let mut dedup: Vec<Blob> = Vec::new();
    for b in out {
        if b.len == 0 || b.end() > data.len() {
            continue;
        }
        if dedup
            .iter()
            .any(|x| x.offset == b.offset && x.len == b.len && x.kind == b.kind)
        {
            continue;
        }
        dedup.push(b);
    }
    dedup
}

pub fn extract_blob(data: &[u8], blob: &Blob) -> Vec<u8> {
    // A decoded PBZX candidate extracts to its decoded payload, not to
    // the compressed bytes in the package.
    if blob.kind.contains("Apple PBZX decoded") {
        if let Ok(decoded) = crate::apple::decode_pbzx_at(data, blob.offset) {
            return decoded.payload;
        }
    }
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
    /// CSME manifest (`$MN2`) facts, when a manifest was decoded.
    pub cse_date: Option<String>,
    pub cse_platform: Option<String>,
    pub cse_generation: Option<String>,
    pub cse_svn: Option<u32>,
    pub manifest_offset: Option<usize>,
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
        if !find_all(slice, needle).is_empty() {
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

    // The CSME `$MN2` manifest is the primary version source when present:
    // it carries the exact major/minor/hotfix/build, build date and SVN,
    // and the long region token adds SKU + platform. Text heuristics are
    // only the fallback for ME regions without a manifest.
    let manifest = crate::cse::parse(slice, start);
    let version = manifest
        .as_ref()
        .map(|m| m.display_version())
        .or_else(|| version_after(slice, b"ME Version"))
        .or_else(|| version_after(slice, b"TXE Version"))
        .or_else(|| version_after(slice, b"Version"))
        .or_else(|| best_version(slice));
    let sku = manifest
        .as_ref()
        .and_then(|m| m.sku.clone())
        .or_else(|| sku_hint(slice));

    Some(MeInfo {
        start,
        end,
        fpt_offset: fpt_rel.map(|p| start + p),
        header_len,
        checksum_ok,
        version,
        sku,
        entries,
        cse_date: manifest.as_ref().and_then(|m| m.date.clone()),
        cse_platform: manifest.as_ref().and_then(|m| m.platform.clone()),
        cse_generation: manifest.as_ref().map(|m| m.generation()),
        cse_svn: manifest.as_ref().map(|m| m.svn),
        manifest_offset: manifest.as_ref().map(|m| m.offset),
    })
}

/// Bytes of one `$FPT` module (bounds-checked; empty when out of range).
/// Extraction is read-only: nothing is rebuilt or re-signed.
pub fn extract_fpt_entry(img: &FirmwareImage, entry: &FptEntry) -> Vec<u8> {
    let end = entry.offset.saturating_add(entry.len).min(img.data.len());
    if entry.offset >= end {
        Vec::new()
    } else {
        img.data[entry.offset..end].to_vec()
    }
}

/// A companion component found next to the ME/CSME firmware (Sprint J3):
/// PMC/GSC/PCHC-class `$FPT` partitions, plus the FIT CSE secure-boot
/// entry when present. Version text is shown only when a version-like
/// string actually parses inside the component; otherwise name and
/// offset are all that is claimed.
#[derive(Clone, Debug)]
pub struct CompanionComponent {
    pub name: String,
    pub offset: usize,
    pub len: usize,
    pub version: Option<String>,
    pub source: String,
}

pub fn companion_components(img: &FirmwareImage) -> Vec<CompanionComponent> {
    let mut out = Vec::new();
    if let Some(me) = analyze_me(img) {
        for e in &me.entries {
            let hay = format!("{} {}", e.name, e.owner).to_ascii_uppercase();
            if hay.contains("PMC") || hay.contains("GSC") || hay.contains("PCHC") {
                let end = (e.offset + e.len).min(img.data.len());
                let slice = if e.offset < end {
                    &img.data[e.offset..end]
                } else {
                    &[]
                };
                out.push(CompanionComponent {
                    name: format!("{} ({})", e.name, e.owner),
                    offset: e.offset,
                    len: e.len,
                    version: best_version(slice),
                    source: "$FPT partition".to_string(),
                });
            }
        }
    }
    if let Some(fit) = crate::fit::parse(&img.data, &img.regions) {
        for e in &fit.entries {
            if e.etype == 0x10 {
                out.push(CompanionComponent {
                    name: "CSE secure boot component".to_string(),
                    offset: e.offset,
                    len: e.size_bytes,
                    version: None,
                    source: "FIT entry".to_string(),
                });
            }
        }
    }
    out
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
            if start > 0 && start < len && !firmware::region_map(&img.data[start..]).is_empty() {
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
                !firmware::region_map(suffix).is_empty() || suffix.windows(4).any(|w| w == b"_FVH");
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

/// An embedded-controller firmware candidate found inside the BIOS area.
#[derive(Clone, Debug)]
pub struct EcCandidate {
    pub offset: usize,
    pub signature: String,
    /// Length to extract: the descriptor EC region size when one is
    /// mapped, otherwise up to the next mapped boundary (capped).
    pub len: usize,
    pub padded_to_region: bool,
}

/// EC extraction v2: KB9542 and ITE IT82xx/IT85xx signatures located
/// inside the BIOS region. When a descriptor EC region (index 7) exists,
/// candidates are sized — and 0xFF-padded on extraction — to that region.
pub fn ec_candidates_v2(img: &FirmwareImage) -> Vec<EcCandidate> {
    let ec_region = img.regions.iter().find(|r| r.index == 7);
    let bios = bios_ranges(img);
    let mut out: Vec<EcCandidate> = Vec::new();
    for (start, end) in &bios {
        let slice = &img.data[*start..(*end).min(img.data.len())];
        for sig in [
            "KB9542", "IT8227", "IT8587", "IT8586", "KB9022", "IT82", "IT85",
        ] {
            for rel in find_all(slice, sig.as_bytes()).into_iter().take(4) {
                let at = start + rel;
                if out.iter().any(|c: &EcCandidate| c.offset == at) {
                    continue;
                }
                let (len, padded) = match ec_region {
                    Some(r) if r.start <= at => (r.size(), true),
                    _ => {
                        let mut bound = img.data.len();
                        for r in &img.regions {
                            if r.start > at {
                                bound = bound.min(r.start);
                            }
                        }
                        for v in &img.volumes {
                            if v.offset > at {
                                bound = bound.min(v.offset);
                            }
                        }
                        ((bound - at).min(0x100000), false)
                    }
                };
                if len >= 0x1000 {
                    out.push(EcCandidate {
                        offset: at,
                        signature: sig.to_string(),
                        len,
                        padded_to_region: padded,
                    });
                }
            }
        }
    }
    out.sort_by_key(|c| c.offset);
    out.truncate(16);
    out
}

/// Extract an EC candidate, 0xFF-padding short reads to the EC region size.
pub fn ec_candidate_bytes(img: &FirmwareImage, cand: &EcCandidate) -> Vec<u8> {
    let end = (cand.offset + cand.len).min(img.data.len());
    let mut v = if cand.offset < end {
        img.data[cand.offset..end].to_vec()
    } else {
        Vec::new()
    };
    v.resize(cand.len, 0xFF);
    v
}

/// Signatures that commonly mark embedded-controller firmware, for a hint list.
pub fn ec_hints(img: &FirmwareImage) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (needle, label) in [
        (&b"ITE EC"[..], "ITE embedded controller"),
        (&b"IT8"[..], "ITE IT8xxx hint"),
        (&b"KB9542"[..], "ENE KB9542 embedded controller"),
        (&b"IT82"[..], "ITE IT82xx embedded controller"),
        (&b"IT85"[..], "ITE IT85xx embedded controller"),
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
            if !(2..=0x400).contains(&name_size) || name_size % 2 != 0 || data_size > 0x400000 {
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
    if !(0x24..=0x1000).contains(&length) || at + length > img.data.len() {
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

/// Offset of a readable 29-char product key inside `data`, if present
/// (five groups of five alphanumeric characters separated by `-`).
fn ascii_key_slot(data: &[u8]) -> Option<usize> {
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
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Write the user's OWN product key into the readable ASCII slot of an
/// MSDM table (Sprint L2). Rules, deliberately strict:
/// - the key must be five groups of five letters/digits (`XXXXX-...`);
/// - the image's MSDM table must already contain a readable text slot —
///   when only MSDM's raw binary key field exists, BCF explains that and
///   changes nothing, rather than guessing an encoding;
/// - the ACPI checksum byte is repaired after the write;
/// - the result is always a new byte vector (the opened file is never
///   modified). Only ever use a key that belongs to the machine owner.
pub fn set_msdm_ascii_key(img: &FirmwareImage, key: &str) -> Outcome {
    fn unchanged(data: Vec<u8>, summary: String) -> Outcome {
        Outcome {
            data,
            summary,
            changes: Vec::new(),
            warnings: Vec::new(),
            changed: false,
        }
    }
    let cleaned: String = key.trim().to_ascii_uppercase();
    let groups: Vec<&str> = cleaned.split('-').collect();
    let valid = cleaned.len() == 29
        && groups.len() == 5
        && groups.iter().all(|g| g.len() == 5)
        && groups
            .iter()
            .all(|g| g.chars().all(|c| c.is_ascii_alphanumeric()));
    if !valid {
        return unchanged(
            img.data.clone(),
            "That is not a product-key format BCF understands (five groups of five letters or digits, separated by '-'). Nothing was changed.".to_string(),
        );
    }
    let Some(table) = find_msdm(img) else {
        return unchanged(
            img.data.clone(),
            "No MSDM table was found in this image, so there is nowhere to write a key. Nothing was changed.".to_string(),
        );
    };
    let table_end = (table.offset + table.length).min(img.data.len());
    let slot = ascii_key_slot(&img.data[table.offset..table_end]);
    let Some(slot_rel) = slot else {
        return unchanged(
            img.data.clone(),
            "This MSDM table stores its key only as raw binary data — there is no readable text slot to write into. BCF won't guess the vendor encoding, so nothing was changed. (On this machine the key is normally restored by entering it in Windows Setup or the vendor service tool.)".to_string(),
        );
    };
    let slot_at = table.offset + slot_rel;
    let mut data = img.data.clone();
    data[slot_at..slot_at + 29].copy_from_slice(cleaned.as_bytes());
    // Repair the ACPI checksum byte (table offset +9) so the whole table
    // sums to zero modulo 256 again.
    data[table.offset + 9] = 0;
    let sum: u32 = data[table.offset..table_end]
        .iter()
        .map(|b| *b as u32)
        .sum();
    data[table.offset + 9] = ((256 - (sum % 256)) % 256) as u8;
    Outcome {
        summary: format!(
            "Wrote your key into the readable MSDM slot at 0x{slot_at:08X} and repaired the table checksum. Save this as a new file; the opened image was not modified."
        ),
        changes: vec![
            Change {
                offset: slot_at,
                length: 29,
                note: "MSDM readable key slot replaced (equal length)".to_string(),
            },
            Change {
                offset: table.offset + 9,
                length: 1,
                note: "MSDM ACPI checksum byte repaired".to_string(),
            },
        ],
        warnings: vec![
            "Only write keys you own. A key written here is only honoured if the machine's firmware/Windows setup reads MSDM at boot.".to_string(),
        ],
        data,
        changed: true,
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
// DMI transplant: copy identity fields source -> target (equal length)
// ---------------------------------------------------------------------------

/// The byte range of the embedded-controller firmware in an image, when
/// one can be detected: the descriptor EC region first, then an EC v2
/// candidate, then the EC side of a split candidate.
pub fn ec_region_range(img: &FirmwareImage) -> Option<(usize, usize)> {
    if let Some(r) = img.regions.iter().find(|r| r.index == 7) {
        return Some((r.start, r.end.min(img.data.len())));
    }
    if let Some(c) = ec_candidates_v2(img).into_iter().next() {
        let end = (c.offset + c.len).min(img.data.len());
        if c.offset < end {
            return Some((c.offset, end));
        }
    }
    if let Some(s) = split_ec(img).into_iter().next() {
        if s.ec_start < s.ec_end {
            return Some((s.ec_start, s.ec_end.min(img.data.len())));
        }
    }
    None
}

/// Offsets inside the target's EC region holding exactly `needle`
/// (the target's current value of a field) — the EC-side spots an
/// equal-length source value can be copied into.
pub fn ec_identity_hits(img: &FirmwareImage, needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    let Some((start, end)) = ec_region_range(img) else {
        return out;
    };
    let slice = &img.data[start..end.min(img.data.len())];
    for rel in find_all(slice, needle) {
        out.push(start + rel);
        if out.len() >= 8 {
            break;
        }
    }
    out
}

/// One row of the before/after table for a transplant.
#[derive(Clone, Debug)]
pub struct TransplantRow {
    pub label: String,
    pub field_id: String,
    pub source_value: String,
    pub target_before: String,
    pub target_after: String,
    /// Human status: copied, skipped (lengths differ), not found, …
    pub status: String,
    /// EC-side spots that were also copied (0 when the EC copy was not
    /// chosen or no EC spot held the target value).
    pub ec_copied: usize,
}

fn field_raw<'a>(data: &'a [u8], f: &crate::smbios::IdentityField) -> &'a [u8] {
    let end = (f.byte_offset + f.byte_len).min(data.len());
    if f.byte_offset < end {
        &data[f.byte_offset..end]
    } else {
        &[]
    }
}

/// Copy picked identity fields from a source dump into a *new* copy of
/// the target image. Only equal-length fields are copied (in place,
/// same size); a field whose source and target lengths differ is
/// skipped and reported. The opened source file is never modified —
/// the source is read-only input here. When `ec_picked` contains a
/// field id and the target EC region holds the target's current value,
/// the source value is written there too.
pub fn transplant_dmi(
    source: &[u8],
    target: &FirmwareImage,
    picked: &[String],
    ec_picked: &[String],
) -> (Outcome, Vec<TransplantRow>) {
    let source_fields = crate::smbios::parse(source)
        .map(|info| crate::smbios::identity_fields(source, &info))
        .unwrap_or_default();
    let target_fields = crate::smbios::parse(&target.data)
        .map(|info| crate::smbios::identity_fields(&target.data, &info))
        .unwrap_or_default();

    let mut data = target.data.clone();
    let mut changes: Vec<Change> = Vec::new();
    let mut rows: Vec<TransplantRow> = Vec::new();
    let mut copied = 0usize;
    let mut skipped = 0usize;

    for id in picked {
        let src = source_fields.iter().find(|f| &f.id == id);
        let tgt = target_fields.iter().find(|f| &f.id == id);
        let (Some(src), Some(tgt)) = (src, tgt) else {
            let label = src
                .map(|f| f.label.clone())
                .or_else(|| tgt.map(|f| f.label.clone()))
                .unwrap_or_else(|| id.clone());
            rows.push(TransplantRow {
                label,
                field_id: id.clone(),
                source_value: src.map(|f| f.value.clone()).unwrap_or_default(),
                target_before: tgt.map(|f| f.value.clone()).unwrap_or_default(),
                target_after: tgt.map(|f| f.value.clone()).unwrap_or_default(),
                status: if src.is_none() {
                    "Skipped — not found in the source dump".to_string()
                } else {
                    "Skipped — not found in this image".to_string()
                },
                ec_copied: 0,
            });
            skipped += 1;
            continue;
        };
        if src.byte_len != tgt.byte_len {
            rows.push(TransplantRow {
                label: tgt.label.clone(),
                field_id: id.clone(),
                source_value: src.value.clone(),
                target_before: tgt.value.clone(),
                target_after: tgt.value.clone(),
                status: format!(
                    "Skipped — lengths differ (source {} bytes, this image {} bytes); equal-length copies only",
                    src.byte_len, tgt.byte_len
                ),
                ec_copied: 0,
            });
            skipped += 1;
            continue;
        }
        let src_bytes = field_raw(source, src).to_vec();
        let tgt_bytes = field_raw(&target.data, tgt).to_vec();
        let end = tgt.byte_offset + tgt.byte_len;
        if src_bytes.len() != tgt.byte_len || end > data.len() {
            rows.push(TransplantRow {
                label: tgt.label.clone(),
                field_id: id.clone(),
                source_value: src.value.clone(),
                target_before: tgt.value.clone(),
                target_after: tgt.value.clone(),
                status: "Skipped — field runs past the end of the image".to_string(),
                ec_copied: 0,
            });
            skipped += 1;
            continue;
        }
        let mut ec_copied = 0usize;
        if src_bytes != tgt_bytes {
            data[tgt.byte_offset..end].copy_from_slice(&src_bytes);
            changes.push(Change {
                offset: tgt.byte_offset,
                length: tgt.byte_len,
                note: format!("Copied {} from the source dump", tgt.label),
            });
            copied += 1;
            // EC-side sync: same equal-length copy wherever the target
            // EC region holds the target's current value.
            if ec_picked.contains(id) {
                for hit in ec_identity_hits(target, &tgt_bytes) {
                    if hit + src_bytes.len() <= data.len() {
                        data[hit..hit + src_bytes.len()].copy_from_slice(&src_bytes);
                        changes.push(Change {
                            offset: hit,
                            length: src_bytes.len(),
                            note: format!("Copied {} into the EC-side copy as well", tgt.label),
                        });
                        ec_copied += 1;
                    }
                }
            }
        }
        rows.push(TransplantRow {
            label: tgt.label.clone(),
            field_id: id.clone(),
            source_value: src.value.clone(),
            target_before: tgt.value.clone(),
            target_after: src.value.clone(),
            status: if src_bytes == tgt_bytes {
                "Already the same — nothing to copy".to_string()
            } else if ec_copied > 0 {
                format!("Copied (+ {ec_copied} EC-side spot(s))")
            } else {
                "Copied".to_string()
            },
            ec_copied,
        });
    }

    let mut warnings: Vec<String> = vec![
        "Identity fields copied from another dump must belong to hardware you own or service. A transplanted serial/UUID that disagrees with the board's own markings can fail warranty or activation checks."
            .to_string(),
        "Only this new copy was changed; the source dump and the opened file are untouched. Compare before writing."
            .to_string(),
    ];
    if !target.protections.is_empty() {
        warnings.push(format!(
            "Protected-platform markers are present ({}): the firmware's own protection may reject or revert identity changes.",
            target.protections.join(", ")
        ));
    }
    let changed = !changes.is_empty();
    let outcome = Outcome {
        summary: if changed {
            format!(
                "Copied {copied} identity field(s) from the source dump into a new image; {skipped} skipped. The opened file was not modified."
            )
        } else {
            format!(
                "Nothing was copied ({skipped} field(s) skipped). See the table for why each field was skipped."
            )
        },
        data,
        changes,
        warnings,
        changed,
    };
    (outcome, rows)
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
        let mk = |fill: u8| {
            let mut d = vec![0u8; 0x200000];
            d[0x10..0x14].copy_from_slice(&DESC_SIG);
            let flmap0: u32 = 0x40 | (1 << 16);
            d[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
            // Region table at FRBA (0x40 -> 0x400). Region 0 descriptor
            // 0..0xFF pages, region 1 BIOS 0x100..0x1FF pages.
            d[0x400..0x404].copy_from_slice(&(0xFFu32 << 16).to_le_bytes());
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

    fn descriptor_image(size: usize, bios: (u32, u32), me: (u32, u32)) -> Vec<u8> {
        // Descriptor at 0, region table at 0x400 (FRBA byte 0x40 << 4).
        let mut d = vec![0u8; size];
        d[0x10..0x14].copy_from_slice(&DESC_SIG);
        let flmap0: u32 = 0x40 | (1 << 16);
        d[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
        let reg = |d: &mut Vec<u8>, idx: usize, base: u32, limit: u32| {
            let at = 0x400 + idx * 4;
            d[at..at + 4].copy_from_slice(&(base | (limit << 16)).to_le_bytes());
        };
        reg(&mut d, 0, 0, 0);
        reg(&mut d, 1, bios.0, bios.1);
        reg(&mut d, 2, me.0, me.1);
        d
    }

    #[test]
    fn dell_hdr_blobs_are_bounded_by_descriptor_regions() {
        // BIOS region pages 1..3 (0x1000..0x4000), ME pages 4..5 (0x4000..0x6000).
        let mut d = descriptor_image(0x6000, (1, 3), (4, 5));
        d[0x1000..0x1004].copy_from_slice(&DELL_BIOS_SIG);
        d[0x4000..0x4004].copy_from_slice(&DELL_ME_SIG);
        let blobs = find_blobs(&d);
        let bios = blobs
            .iter()
            .find(|b| b.kind.contains("Dell HDR BIOS"))
            .expect("bios blob");
        assert_eq!(bios.offset, 0x1000);
        assert_eq!(bios.len, 0x3000);
        let me = blobs
            .iter()
            .find(|b| b.kind.contains("Dell HDR ME"))
            .expect("me blob");
        assert_eq!(me.offset, 0x4000);
        assert_eq!(me.len, 0x2000);
    }

    #[test]
    fn hp_softpaq_chain_finds_nested_ami_payload() {
        let mut d = vec![0u8; 0x8000];
        d[0..2].copy_from_slice(b"MZ");
        d[0x100..0x106].copy_from_slice(&SEVENZ_SIG);
        let inner = 0x1000usize;
        d[inner..inner + 2].copy_from_slice(b"MZ");
        let ami = 0x1800usize;
        d[ami..ami + 4].copy_from_slice(b"@AMI");
        let name = b"Winflash BIOSUpdate 87A1_0115.bin";
        d[inner + 0x100..inner + 0x100 + name.len()].copy_from_slice(name);
        // A fake descriptor signature inside the @AMI bound validates it.
        d[ami + 0x200..ami + 0x204].copy_from_slice(&DESC_SIG);
        let blobs = find_blobs(&d);
        assert!(
            blobs.iter().any(|b| b.kind.contains("SoftPaq")),
            "softpaq blob missing: {:?}",
            blobs.iter().map(|b| &b.kind).collect::<Vec<_>>()
        );
        let ucp = blobs
            .iter()
            .find(|b| b.kind.contains("@AMI"))
            .expect("ucp blob");
        assert!(ucp.detail.contains("87A1"), "detail: {}", ucp.detail);
        assert!(ucp.detail.contains("0115"), "detail: {}", ucp.detail);
        assert_eq!(
            hp_bios_info(&d),
            Some(("87A1".to_string(), "0115".to_string()))
        );
    }

    fn build_cabinet(folder_type: u16, file_name: &str, file_data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        // One folder, one file, one data block.
        let mut block_payload: Vec<u8> = Vec::new();
        if folder_type == 1 {
            let mut enc =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(file_data).unwrap();
            block_payload.extend_from_slice(b"CK");
            block_payload.extend_from_slice(&enc.finish().unwrap());
        } else {
            block_payload.extend_from_slice(file_data);
        }
        let coff_files = 0x24u32 + 8; // header + one folder entry
        let mut d = Vec::new();
        d.extend_from_slice(b"MSCF");
        d.extend_from_slice(&[0u8; 4]); // reserved
        let total = coff_files + 16 + file_name.len() as u32 + 1 + 8 + block_payload.len() as u32;
        d.extend_from_slice(&total.to_le_bytes()); // cbCabinet
        d.extend_from_slice(&[0u8; 4]);
        d.extend_from_slice(&coff_files.to_le_bytes());
        d.extend_from_slice(&[0u8; 4]);
        d.push(3); // minor
        d.push(1); // major
        d.extend_from_slice(&1u16.to_le_bytes()); // cFolders
        d.extend_from_slice(&1u16.to_le_bytes()); // cFiles
        d.extend_from_slice(&0u16.to_le_bytes()); // flags
        d.extend_from_slice(&0u16.to_le_bytes()); // setID
        d.extend_from_slice(&0u16.to_le_bytes()); // iCabinet
        assert_eq!(d.len(), 0x24);
        // Folder entry.
        let data_start = coff_files + 16 + file_name.len() as u32 + 1;
        d.extend_from_slice(&data_start.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&folder_type.to_le_bytes());
        // File entry.
        d.extend_from_slice(&(file_data.len() as u32).to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes()); // folder offset
        d.extend_from_slice(&0u16.to_le_bytes()); // folder index
        d.extend_from_slice(&[0u8; 6]); // date/time/attrs
        d.extend_from_slice(file_name.as_bytes());
        d.push(0);
        assert_eq!(d.len(), data_start as usize);
        // CFDATA block.
        d.extend_from_slice(&0u32.to_le_bytes()); // checksum
        d.extend_from_slice(&(block_payload.len() as u16).to_le_bytes());
        d.extend_from_slice(&(file_data.len() as u16).to_le_bytes());
        d.extend_from_slice(&block_payload);
        d
    }

    /// Build a one-folder/one-file LZX cabinet whose single CFDATA block
    /// carries the synthetic stream from `lzx::test_support`.
    fn build_cabinet_lzx(file_name: &str, payload: &[u8]) -> Vec<u8> {
        let stream = crate::lzx::test_support::encode_literals(payload, 15, None);
        let coff_files = 0x24u32 + 8;
        let mut d = Vec::new();
        d.extend_from_slice(b"MSCF");
        d.extend_from_slice(&[0u8; 4]);
        let total = coff_files + 16 + file_name.len() as u32 + 1 + 8 + stream.len() as u32;
        d.extend_from_slice(&total.to_le_bytes());
        d.extend_from_slice(&[0u8; 4]);
        d.extend_from_slice(&coff_files.to_le_bytes());
        d.extend_from_slice(&[0u8; 4]);
        d.push(3);
        d.push(1);
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        let data_start = coff_files + 16 + file_name.len() as u32 + 1;
        d.extend_from_slice(&data_start.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&0x0F03u16.to_le_bytes()); // LZX, 32 KiB window
        d.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&[0u8; 6]);
        d.extend_from_slice(file_name.as_bytes());
        d.push(0);
        assert_eq!(d.len(), data_start as usize);
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&(stream.len() as u16).to_le_bytes());
        d.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        d.extend_from_slice(&stream);
        d
    }

    #[test]
    fn cabinet_mszip_and_lzx_round_trip_and_quantum_is_reported() {
        let payload = vec![0x5Au8; 0x5000];
        let cab = build_cabinet(1, "87A1_0115.bin", &payload);
        let files = unpack_cabinet(&cab).expect("unpack mszip");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "87A1_0115.bin");
        assert_eq!(files[0].data, payload);
        let blobs = find_blobs(&cab);
        assert!(blobs.iter().any(|b| b.kind.contains("MSZIP cabinet")));

        let lzx_payload: Vec<u8> = (0..3000u32).map(|i| (i * 53 % 256) as u8).collect();
        let lzx = build_cabinet_lzx("x.bin", &lzx_payload);
        let blobs = find_blobs(&lzx);
        assert!(blobs.iter().any(|b| b.kind.contains("LZX cabinet")));
        let files = unpack_cabinet(&lzx).expect("unpack lzx");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "x.bin");
        assert_eq!(files[0].data, lzx_payload);

        let quantum = build_cabinet(2, "q.bin", &[1, 2, 3]);
        let err = unpack_cabinet(&quantum).unwrap_err();
        assert!(err.contains("Quantum"), "err: {err}");
    }

    #[test]
    fn dell_pfs_entries_are_listed() {
        let mut payload = vec![0u8; 0x58 + 0x1000];
        // Entry GUID bytes (any), header version 2 at +0x10.
        payload[0x10..0x14].copy_from_slice(&2u32.to_le_bytes());
        payload[0x28..0x2C].copy_from_slice(&0x1000u32.to_le_bytes()); // DataSize
        payload[0x58..0x58 + 4].copy_from_slice(b"_FVH");
        let mut d = Vec::new();
        d.extend_from_slice(b"PFS.HDR.");
        d.extend_from_slice(&2u32.to_le_bytes());
        d.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        d.extend_from_slice(&payload);
        let blobs = find_blobs(&d);
        let entry = blobs
            .iter()
            .find(|b| b.kind.contains("Dell PFS entry"))
            .expect("pfs entry");
        assert_eq!(entry.offset, 0x10 + 0x58);
        assert_eq!(entry.len, 0x1000);
        assert!(blobs.iter().any(|b| b.kind.contains("Dell PFS container")));
    }

    #[test]
    fn vendor_marker_packages_are_detected_statically() {
        let mut d = vec![0u8; 0x12000];
        d[0..2].copy_from_slice(b"MZ");
        d[0x100..0x107].copy_from_slice(b"TOSHIBA");
        // A firmware volume signature inside the Toshiba span validates it.
        d[0x1000..0x1004].copy_from_slice(b"_FVH");
        d[0x4000..0x4000 + 20].copy_from_slice(b"VAIO Package Manager");
        d[0x8000..0x8009].copy_from_slice(b"Panasonic");
        d[0xC000..0xC007].copy_from_slice(b"FUJITSU");
        let blobs = find_blobs(&d);
        assert!(
            blobs
                .iter()
                .any(|b| b.kind.contains("Toshiba update package")),
            "kinds: {:?}",
            blobs.iter().map(|b| &b.kind).collect::<Vec<_>>()
        );
        assert!(blobs.iter().any(|b| b.kind.contains("Sony VAIO package")));
        assert!(blobs
            .iter()
            .any(|b| b.kind.contains("Panasonic update package")));
        let fujitsu = blobs
            .iter()
            .find(|b| b.kind.contains("Fujitsu update package"))
            .expect("fujitsu blob");
        // No firmware validates inside the Fujitsu span: honest note.
        assert!(fujitsu.detail.contains("unsupported"), "{}", fujitsu.detail);
    }

    #[test]
    fn apple_im4p_and_pbzx_blobs_are_reported() {
        let mut d = vec![0xAAu8; 0x4000];
        let at = 0x100usize;
        d[at..at + 4].copy_from_slice(b"IM4P");
        let total: u32 = 0x2C + 0x800;
        d[at + 4..at + 8].copy_from_slice(&total.to_be_bytes());
        d[at + 40..at + 44].copy_from_slice(b"ibec");
        d[0x2000..0x2004].copy_from_slice(b"PBZX");
        let blobs = find_blobs(&d);
        let payload = blobs
            .iter()
            .find(|b| b.kind.contains("Apple IM4P payload"))
            .expect("im4p payload blob");
        assert_eq!(payload.offset, at + 0x2C);
        assert_eq!(payload.len, 0x800);
        let pbzx = blobs
            .iter()
            .find(|b| b.kind.contains("PBZX"))
            .expect("pbzx blob");
        assert!(pbzx.detail.contains("not decoded"), "{}", pbzx.detail);
    }

    fn smbios_dump(serial: &str, product: &str, uuid_fill: u8) -> Vec<u8> {
        let mut d = vec![0u8; 0x10000];
        // Type 0 at 0x1000 (formatted 6 + strings AMI/1.2).
        let put_strs = |d: &mut Vec<u8>, mut p: usize, strs: &[&str]| {
            for s in strs {
                d[p..p + s.len()].copy_from_slice(s.as_bytes());
                p += s.len();
                d[p] = 0;
                p += 1;
            }
            d[p] = 0;
        };
        d[0x1000] = 0;
        d[0x1001] = 6;
        d[0x1004] = 1;
        d[0x1005] = 2;
        put_strs(&mut d, 0x1006, &["AMI", "1.2"]);
        // Type 1 right after type 0's strings, formatted length 0x1B.
        let t1 = 0x100Fusize;
        d[t1] = 1;
        d[t1 + 1] = 0x1B;
        d[t1 + 4] = 1; // manufacturer
        d[t1 + 5] = 2; // product
        d[t1 + 6] = 3; // version
        d[t1 + 7] = 4; // serial
        for i in 0..16 {
            d[t1 + 8 + i] = uuid_fill;
        }
        put_strs(&mut d, t1 + 0x1B, &["Dell Inc.", product, "Rev A", serial]);
        d
    }

    #[test]
    fn transplant_copies_equal_length_fields_and_skips_longer_ones() {
        let source = smbios_dump("SN-SRC1", "XPS 15", 0x22);
        let target_data = smbios_dump("SN-TGT1", "XPS", 0x11);
        let target = firmware_from(target_data);
        let picked = vec![
            "type1_serial#0".to_string(),
            "type1_uuid#0".to_string(),
            "type1_product#0".to_string(),
        ];
        let (out, rows) = transplant_dmi(&source, &target, &picked, &[]);
        assert!(out.changed, "{}", out.summary);
        let serial_row = rows.iter().find(|r| r.field_id.contains("serial")).unwrap();
        assert_eq!(serial_row.target_before, "SN-TGT1");
        assert_eq!(serial_row.target_after, "SN-SRC1");
        assert_eq!(serial_row.status, "Copied");
        // Copied bytes landed in the output; UUID too.
        let off = target
            .data
            .windows(8)
            .position(|w| w == b"SN-TGT1\0")
            .expect("target serial offset");
        assert_eq!(&out.data[off..off + 7], b"SN-SRC1");
        let prod_off = target
            .data
            .windows(4)
            .position(|w| w == b"XPS\0")
            .expect("target product offset");
        assert_eq!(&out.data[prod_off..prod_off + 4], b"XPS\0");
        let prod_row = rows
            .iter()
            .find(|r| r.field_id.contains("product"))
            .unwrap();
        assert!(
            prod_row.status.contains("lengths differ"),
            "{}",
            prod_row.status
        );
        let uuid_row = rows.iter().find(|r| r.field_id.contains("uuid")).unwrap();
        assert_eq!(uuid_row.status, "Copied");
        // Target image object itself is untouched.
        assert_eq!(&target.data[off..off + 7], b"SN-TGT1");
    }

    #[test]
    fn transplant_also_copies_into_ec_side_spots_when_chosen() {
        let source = smbios_dump("SN-SRC1", "XPS", 0x22);
        let mut target_data = smbios_dump("SN-TGT1", "XPS", 0x11);
        // EC-side copy of the target serial, after an EC v2 signature.
        target_data[0x8000..0x8006].copy_from_slice(b"KB9542");
        target_data[0x8100..0x8107].copy_from_slice(b"SN-TGT1");
        let target = firmware_from(target_data);
        let picked = vec!["type1_serial#0".to_string()];
        let (out, rows) =
            transplant_dmi(&source, &target, &picked, &["type1_serial#0".to_string()]);
        assert!(out.changed, "{}", out.summary);
        assert_eq!(&out.data[0x8100..0x8107], b"SN-SRC1");
        assert_eq!(rows[0].ec_copied, 1);
        assert!(rows[0].status.contains("EC-side"), "{}", rows[0].status);
        // Without choosing the EC copy, the EC spot keeps the old value.
        let (out2, rows2) = transplant_dmi(&source, &target, &picked, &[]);
        assert!(out2.changed);
        assert_eq!(&out2.data[0x8100..0x8107], b"SN-TGT1");
        assert_eq!(rows2[0].ec_copied, 0);
    }

    #[test]
    fn ec_v2_finds_kb9542_signature() {
        let mut d = vec![0u8; 0x20000];
        d[0x1000..0x1006].copy_from_slice(b"KB9542");
        let img = firmware_from(d);
        let cands = ec_candidates_v2(&img);
        assert!(cands
            .iter()
            .any(|c| c.offset == 0x1000 && c.signature == "KB9542"));
    }

    #[test]
    fn msdm_setter_writes_own_key_and_repairs_checksum() {
        let mut d = vec![0u8; 0x10000];
        let at = 0x2000usize;
        d[at..at + 4].copy_from_slice(b"MSDM");
        let len = 0x24 + 33;
        d[at + 4..at + 8].copy_from_slice(&(len as u32).to_le_bytes());
        d[at + 36] = 1;
        d[at + 0x24 + 33 - 29..at + 0x24 + 33].copy_from_slice(b"ABCDE-FGHIJ-KLMNO-PQRST-UVWXY");
        let sum: u32 = d[at..at + len].iter().map(|b| *b as u32).sum();
        d[at + 9] = ((256 - (sum % 256)) % 256) as u8;
        let img = firmware_from(d);
        // Bad format: rejected, nothing changes.
        let bad = set_msdm_ascii_key(&img, "not-a-key");
        assert!(!bad.changed);
        assert_eq!(bad.data, img.data);
        // Valid own key: equal-length write + repaired checksum.
        let out = set_msdm_ascii_key(&img, "12345-ABCDE-67890-FGHIJ-KLMNO");
        assert!(out.changed, "{}", out.summary);
        let out_img = firmware_from(out.data.clone());
        let m = find_msdm(&out_img).expect("msdm after write");
        assert!(m.checksum_ok);
        assert_eq!(
            m.ascii_key.as_deref(),
            Some("12345-ABCDE-67890-FGHIJ-KLMNO")
        );
        // Original image untouched.
        assert_ne!(img.data, out.data);
    }

    #[test]
    fn msdm_setter_refuses_raw_only_table() {
        // MSDM with only raw binary key bytes: no readable slot exists.
        let mut d = vec![0u8; 0x10000];
        let at = 0x2000usize;
        d[at..at + 4].copy_from_slice(b"MSDM");
        let len = 0x24 + 33;
        d[at + 4..at + 8].copy_from_slice(&(len as u32).to_le_bytes());
        d[at + 36] = 1;
        for b in &mut d[at + 40..at + 0x24 + 33] {
            *b = 0x37; // filler that is not a readable key
        }
        let img = firmware_from(d);
        let out = set_msdm_ascii_key(&img, "12345-ABCDE-67890-FGHIJ-KLMNO");
        assert!(!out.changed);
        assert!(out.summary.contains("raw binary"), "{}", out.summary);
        assert_eq!(out.data, img.data);
    }

    #[test]
    fn evsa_truncated_bytes_never_panic() {
        // Signature at EOF with almost nothing after it.
        let mut d = vec![0xAAu8; 0x200];
        d[0x1FC..0x200].copy_from_slice(b"EVSA");
        let blobs = find_blobs(&d);
        assert!(blobs.iter().any(|b| b.kind.contains("EVSA")));
        // Bare signature only.
        let blobs = find_blobs(b"EVSA");
        assert!(blobs.iter().any(|b| b.kind.contains("EVSA")));
        // Empty / tiny inputs.
        assert!(find_blobs(&[]).is_empty());
        assert!(find_blobs(b"E").is_empty());
        assert!(find_blobs(b"EV").is_empty());
    }

    #[test]
    fn phoenix_award_and_gigabyte_markers_detected_statically() {
        let mut d = vec![0u8; 0x30000];
        d[0..2].copy_from_slice(b"MZ");
        d[0x100..0x100 + 11].copy_from_slice(b"PhoenixBIOS");
        d[0x200..0x203].copy_from_slice(b"TDK");
        d[0x4000..0x4002].copy_from_slice(b"MZ");
        // Award marker at 0x4100 with CBROM nearby, inside its own MZ exe.
        d[0x4100..0x4105].copy_from_slice(b"Award");
        d[0x4200..0x4205].copy_from_slice(b"CBROM");
        d[0x8000..0x8002].copy_from_slice(b"MZ");
        d[0x8100..0x8100 + 8].copy_from_slice(b"GIGABYTE");
        d[0x8200..0x8203].copy_from_slice(b"AMI");
        let blobs = find_blobs(&d);
        let kinds: Vec<&str> = blobs.iter().map(|b| b.kind.as_str()).collect();
        assert!(kinds.iter().any(|k| k.contains("Phoenix")), "{kinds:?}");
        assert!(kinds.iter().any(|k| k.contains("Award")), "{kinds:?}");
        assert!(kinds.iter().any(|k| k.contains("Gigabyte")), "{kinds:?}");
        // The Phoenix span has no validated firmware inside, so its note
        // must be honest about the unsupported sub-format.
        let phoenix = blobs.iter().find(|b| b.kind.contains("Phoenix")).unwrap();
        assert!(phoenix.detail.contains("unsupported"), "{}", phoenix.detail);
    }

    #[test]
    fn pbzx_decoded_blob_extracts_decoded_bytes() {
        // Plain stored PBZX chunk wrapping a known payload.
        let body = b"decoded-payload-bytes";
        let mut d = vec![0xEEu8; 0x2000];
        let at = 0x400usize;
        d[at..at + 4].copy_from_slice(b"pbzx");
        let b = at + 12;
        d[b..b + 8].copy_from_slice(&(body.len() as u64).to_be_bytes());
        d[b + 8..b + 16].copy_from_slice(&(body.len() as u64).to_be_bytes());
        d[b + 16..b + 16 + body.len()].copy_from_slice(body);
        // Zero end-marker after the chunk (stream terminator).
        for byte in &mut d[b + 16 + body.len()..b + 16 + body.len() + 16] {
            *byte = 0;
        }
        let blobs = find_blobs(&d);
        let blob = blobs
            .iter()
            .find(|x| x.kind.contains("Apple PBZX decoded"))
            .expect("decoded pbzx blob");
        assert_eq!(extract_blob(&d, blob), body.to_vec());
    }
}
