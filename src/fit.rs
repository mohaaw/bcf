//! Intel Firmware Interface Table (FIT) parser.
//!
//! The FIT is located by the FIT pointer at physical address
//! 0xFFFFFFC0 (4 GiB - 0x40), i.e. 0x40 bytes before the end of the BIOS
//! region in file terms. The table starts with a `_FIT_` header entry and
//! holds 16-byte entries: bytes 0..8 physical address, bytes 8..12 size
//! (24-bit, in 16-byte units; for the header entry the address field is
//! replaced by the `_FIT_` signature and the size field gives the whole
//! table size), bytes 12..14 version, byte 14 entry type (bits 6:0),
//! byte 15 checksum. Implemented from the Intel FIT specification's
//! public layout and entry-type table.
//!
//! The parser also reports flash-descriptor permission/protected-range
//! registers when they decode plausibly (best-effort: offsets follow the
//! FLMAP0/FLMAP1 base-register packing). Its purpose is the "what will
//! the hardware refuse?" question: Boot Guard key/boot-policy manifests
//! (types 0x0B/0x0C), a startup ACM (0x02), CSE secure boot (0x10) and
//! vendor-authorized-boot records (0x1A-0x1E) all mean edited images
//! can be rejected before any BIOS code runs.

use crate::firmware::Region;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitEntry {
    pub index: usize,
    pub etype: u8,
    pub name: &'static str,
    /// Physical address from the entry (0 for the header).
    pub address: u64,
    /// Size in bytes (entry byte 7 * 16), 0 when the entry has none.
    pub size_bytes: usize,
    /// File offset of the entry itself.
    pub offset: usize,
}

#[derive(Clone, Debug)]
pub struct FitTable {
    /// File offset of the FIT header entry.
    pub offset: usize,
    pub entries: Vec<FitEntry>,
    /// Human lines about descriptor protections, best-effort.
    pub descriptor_notes: Vec<String>,
}

pub fn entry_name(etype: u8) -> &'static str {
    match etype {
        0x00 => "FIT header",
        0x01 => "Microcode update",
        0x02 => "Startup ACM (Boot Guard)",
        0x03 => "Diagnostic ACM",
        0x04 => "Platform boot policy",
        0x05 => "Memory microcontroller firmware",
        0x06 => "FIT reset state",
        0x07 => "BIOS startup module",
        0x08 => "TPM policy record",
        0x09 => "BIOS policy record",
        0x0A => "TXT policy record",
        0x0B => "Key Manifest (Boot Guard KM)",
        0x0C => "Boot Policy Manifest (Boot Guard BPM)",
        0x0D => "FSP boot manifest",
        0x10 => "CSE secure boot",
        0x1A => "Vendor authorized boot provisioning",
        0x1B => "Vendor authorized boot key manifest",
        0x1C => "Vendor authorized boot image manifest",
        0x1D => "Vendor authorized boot image hash (deprecated)",
        0x1E => "VAB authorization code patch image manifest",
        0x2C => "SACM debug record",
        0x2D => "Feature policy delivery (TXT SX)",
        0x2F => "JMP$ debug policy",
        0x7F => "Unused entry",
        _ => "Reserved / platform-specific entry",
    }
}

/// Protection labels implied by the entries actually present.
pub fn entry_protections(entries: &[FitEntry]) -> Vec<String> {
    let mut out = Vec::new();
    let has = |t: u8| entries.iter().any(|e| e.etype == t);
    if has(0x02) {
        out.push("Boot Guard startup ACM".to_string());
    }
    if has(0x0B) {
        out.push("Boot Guard Key Manifest".to_string());
    }
    if has(0x0C) {
        out.push("Boot Guard Boot Policy Manifest".to_string());
    }
    if has(0x10) {
        out.push("CSE secure boot".to_string());
    }
    if (0x1A..=0x1E).any(has) {
        out.push("Vendor Authorized Boot (VAB)".to_string());
    }
    if has(0x08) || has(0x09) || has(0x0A) {
        out.push("TXT/TPM policy records".to_string());
    }
    out
}

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn rd_u64(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
}

/// Convert a top-of-4 GiB physical address to a file offset inside the
/// BIOS region, when the address falls in that region's window.
fn phys_to_offset(phys: u64, bios_start: usize, bios_end: usize) -> Option<usize> {
    let size = bios_end.saturating_sub(bios_start);
    if size == 0 {
        return None;
    }
    let top: u64 = 0x1_0000_0000;
    let base = top - size as u64;
    if phys >= base && phys < top {
        Some(bios_start + (phys - base) as usize)
    } else {
        None
    }
}

/// Best-effort descriptor protected-range / permission readout.
/// Returns human-readable lines; empty when nothing plausible decoded.
pub fn descriptor_notes(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    if data.len() < 0x40 {
        return out;
    }
    let sig = rd_u32(data, 0x10).unwrap_or(0);
    if sig != 0x0FF0_A55A && rd_u32(data, 0x14).unwrap_or(0) != 0x0FF0_A55A {
        return out;
    }
    let flmap0 = rd_u32(data, 0x30).unwrap_or(0);
    let flmap1 = rd_u32(data, 0x34).unwrap_or(0);
    // FLMAP0 packs FRBA / NC / FCBA / FPBA in successive bytes; FLMAP1
    // packs FMBA / FPRBA / FPSBA the same way (the packing this codebase
    // already uses for the PCH strap base in repair.rs).
    let fpba = (((flmap0 >> 24) & 0xFF) << 4) as usize;
    if fpba > 0 && fpba + 8 <= data.len() {
        let mut any = false;
        for i in 0..4u32 {
            let v = rd_u32(data, fpba + (i as usize) * 4).unwrap_or(0);
            if v != 0 && v != 0xFFFF_FFFF {
                any = true;
            }
        }
        if any {
            out.push(
                "Flash descriptor region permissions are programmed (FPBA present): some regions are read/write limited by the descriptor."
                    .to_string(),
            );
        }
    }
    let fprba = (((flmap1 >> 8) & 0xFF) << 4) as usize;
    if fprba > 0 && fprba + 24 <= data.len() {
        let mut ranges = Vec::new();
        for i in 0..6usize {
            let v = rd_u32(data, fprba + i * 4).unwrap_or(0);
            let base_pg = (v & 0x7FFF) as usize;
            let limit_pg = ((v >> 16) & 0x7FFF) as usize;
            if limit_pg >= base_pg
                && base_pg > 0
                && (limit_pg + 1).saturating_mul(0x1000) <= data.len()
            {
                ranges.push(format!(
                    "PR{} 0x{:08X}-0x{:08X}",
                    i + 1,
                    base_pg * 0x1000,
                    (limit_pg + 1) * 0x1000
                ));
            }
        }
        if !ranges.is_empty() {
            out.push(format!(
                "Protected ranges: {}. Writes inside these are refused while the machine runs.",
                ranges.join(", ")
            ));
        }
    }
    out
}

/// Parse the FIT inside the BIOS region (region index 1) when present,
/// otherwise at the end of the file.
pub fn parse(data: &[u8], regions: &[Region]) -> Option<FitTable> {
    let (bios_start, bios_end) = regions
        .iter()
        .find(|r| r.index == 1)
        .map(|r| (r.start, r.end.min(data.len())))
        .unwrap_or((0, data.len()));
    if bios_end.saturating_sub(bios_start) < 0x100 {
        return None;
    }

    // 1) Follow the FIT pointer at bios_end - 0x40.
    let mut fit_offset: Option<usize> = None;
    let ptr_at = bios_end.saturating_sub(0x40);
    if let Some(phys) = rd_u64(data, ptr_at) {
        if let Some(off) = phys_to_offset(phys, bios_start, bios_end) {
            if data.get(off..off + 8) == Some(&b"_FIT_   "[..]) {
                fit_offset = Some(off);
            }
        }
    }
    // 2) Fallback: scan the BIOS region for the `_FIT_` signature.
    if fit_offset.is_none() {
        let mut i = bios_start;
        while i + 8 <= bios_end {
            if &data[i..i + 8] == b"_FIT_   " && (i - bios_start) % 16 == 0 {
                fit_offset = Some(i);
                break;
            }
            i += 16;
        }
    }
    let offset = fit_offset?;

    let header_size_units = (rd_u32(data, offset + 8)? & 0x00FF_FFFF) as usize;
    let table_bytes = header_size_units.saturating_mul(16);
    if !(16..=0x10000).contains(&table_bytes) || offset + table_bytes > data.len() {
        return None;
    }
    let count = table_bytes / 16;
    let mut entries = Vec::new();
    for idx in 0..count {
        let at = offset + idx * 16;
        let address = rd_u64(data, at).unwrap_or(0);
        let size_bytes = ((rd_u32(data, at + 8).unwrap_or(0) & 0x00FF_FFFF) as usize) * 16;
        let _version = rd_u16(data, at + 12).unwrap_or(0);
        let etype = data.get(at + 14).copied().unwrap_or(0x7F) & 0x7F;
        if idx == 0 && etype != 0 {
            return None;
        }
        entries.push(FitEntry {
            index: idx,
            etype,
            name: entry_name(etype),
            address: if idx == 0 { 0 } else { address },
            size_bytes: if idx == 0 { table_bytes } else { size_bytes },
            offset: at,
        });
    }
    Some(FitTable {
        offset,
        entries,
        descriptor_notes: descriptor_notes(data),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firmware::Region;

    #[test]
    fn parses_fit_via_pointer_and_names_boot_guard() {
        // BIOS region 0x1000..0x51000 (0x50000 bytes) inside a 0x51000 file.
        let mut d = vec![0u8; 0x51000];
        let bios_start = 0x1000usize;
        let bios_end = 0x51000usize;
        let fit_at = 0x40000usize;
        // Header entry: "_FIT_   ", size field = 4 entries.
        d[fit_at..fit_at + 8].copy_from_slice(b"_FIT_   ");
        d[fit_at + 8..fit_at + 12].copy_from_slice(&4u32.to_le_bytes());
        d[fit_at + 12..fit_at + 14].copy_from_slice(&0x0100u16.to_le_bytes());
        // Entries: microcode, startup ACM, key manifest.
        let mk = |d: &mut Vec<u8>, idx: usize, addr: u64, et: u8, size_units: u32| {
            let at = fit_at + idx * 16;
            d[at..at + 8].copy_from_slice(&addr.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&size_units.to_le_bytes());
            d[at + 14] = et;
        };
        let base_phys = 0x1_0000_0000u64 - (bios_end - bios_start) as u64;
        mk(&mut d, 1, base_phys + 0x1000, 0x01, 0x10);
        mk(&mut d, 2, base_phys + 0x2000, 0x02, 0x08);
        mk(&mut d, 3, base_phys + 0x3000, 0x0B, 0x04);
        // FIT pointer at bios_end - 0x40.
        let phys = base_phys + (fit_at - bios_start) as u64;
        d[bios_end - 0x40..bios_end - 0x38].copy_from_slice(&phys.to_le_bytes());

        let regions = vec![Region {
            index: 1,
            name: "BIOS".to_string(),
            start: bios_start,
            end: bios_end,
        }];
        let fit = parse(&d, &regions).expect("FIT");
        assert_eq!(fit.offset, fit_at);
        assert_eq!(fit.entries.len(), 4);
        assert_eq!(fit.entries[1].name, "Microcode update");
        assert_eq!(fit.entries[2].etype, 0x02);
        assert_eq!(fit.entries[3].etype, 0x0B);
        let prots = entry_protections(&fit.entries);
        assert!(prots.iter().any(|p| p.contains("Boot Guard")));
    }

    #[test]
    fn parses_fit_by_signature_scan_without_pointer() {
        let mut d = vec![0u8; 0x20000];
        let fit_at = 0x10000usize;
        d[fit_at..fit_at + 8].copy_from_slice(b"_FIT_   ");
        d[fit_at + 8..fit_at + 12].copy_from_slice(&2u32.to_le_bytes());
        mk_entry(&mut d, fit_at, 1, 0x0C, 0xFFFF0000);
        let fit = parse(&d, &[]).expect("FIT by scan");
        assert_eq!(fit.entries[1].etype, 0x0C);
        assert!(entry_protections(&fit.entries)
            .iter()
            .any(|p| p.contains("Boot Policy Manifest")));
    }

    fn mk_entry(d: &mut Vec<u8>, fit_at: usize, idx: usize, et: u8, addr: u64) {
        let at = fit_at + idx * 16;
        d[at..at + 8].copy_from_slice(&addr.to_le_bytes());
        d[at + 14] = et;
    }

    #[test]
    fn no_fit_in_plain_data() {
        assert!(parse(&vec![0u8; 0x10000], &[]).is_none());
    }
}
