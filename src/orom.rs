//! PCI option ROM (OROM) scanner.
//!
//! Looks for legacy expansion ROMs inside a BIOS region: the `55 AA`
//! signature, a PCIR data-structure pointer at ROM offset 0x18, and the
//! `PCIR` header (vendor/device IDs, class code, image length in
//! 512-byte units, and the ROM checksum byte rule: all bytes of the ROM
//! sum to zero modulo 256). Listing and extraction are read-only; a ROM
//! whose checksum fails is reported as such, never silently "fixed".

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OromInfo {
    pub offset: usize,
    pub pcir_offset: usize,
    pub vendor_id: u16,
    pub device_id: u16,
    /// Class code formatted `base:sub:prog-if` (e.g. `03:00:00` display VGA).
    pub class_code: String,
    /// Image length field (units of 512 bytes) from the PCIR header.
    pub image_len_units: u8,
    /// Total ROM size in bytes (units × 512).
    pub total_len: usize,
    /// True when every byte of the ROM sums to 0 mod 256.
    pub checksum_ok: bool,
}

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

/// Scan `data` (already restricted to the ranges the caller wants, or the
/// whole image) for option ROMs. Truncated candidates are skipped.
pub fn scan(data: &[u8]) -> Vec<OromInfo> {
    scan_ranges(data, &[(0, data.len())])
}

/// Scan only inside the given `(start, end)` ranges (typically the BIOS
/// region), so option ROMs inside packages or other regions are not
/// mixed in. Duplicate hits from overlapping ranges are removed.
pub fn scan_ranges(data: &[u8], ranges: &[(usize, usize)]) -> Vec<OromInfo> {
    let mut out: Vec<OromInfo> = Vec::new();
    for &(start, end) in ranges {
        let start = start.min(data.len());
        let end = end.min(data.len());
        if start >= end {
            continue;
        }
        let mut i = start;
        while i + 2 <= end {
            if data[i] == 0x55 && data[i + 1] == 0xAA {
                if let Some(info) = parse_at(data, i) {
                    if info.offset + info.total_len <= end
                        && !out.iter().any(|o: &OromInfo| o.offset == info.offset)
                    {
                        out.push(info);
                    }
                }
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    out.sort_by_key(|o| o.offset);
    out
}

fn parse_at(data: &[u8], at: usize) -> Option<OromInfo> {
    let pcir_rel = rd_u16(data, at + 0x18)? as usize;
    if pcir_rel < 0x1C {
        return None;
    }
    let pcir = at.checked_add(pcir_rel)?;
    if data.get(pcir..pcir + 4)? != b"PCIR" {
        return None;
    }
    let vendor_id = rd_u16(data, pcir + 4)?;
    let device_id = rd_u16(data, pcir + 6)?;
    // Class code bytes at PCIR+0x10..0x13 are prog-if, sub-class, base-class.
    let prog = *data.get(pcir + 0x10)?;
    let sub = *data.get(pcir + 0x11)?;
    let base = *data.get(pcir + 0x12)?;
    let units = *data.get(pcir + 0x13)?;
    if units == 0 {
        return None;
    }
    let total_len = units as usize * 512;
    let end = at.checked_add(total_len)?;
    if end > data.len() {
        return None;
    }
    let sum: u32 = data[at..end].iter().map(|b| *b as u32).sum();
    Some(OromInfo {
        offset: at,
        pcir_offset: pcir,
        vendor_id,
        device_id,
        class_code: format!("{base:02X}:{sub:02X}:{prog:02X}"),
        image_len_units: units,
        total_len,
        checksum_ok: sum % 256 == 0,
    })
}

/// Bytes of one ROM (bounds-checked; empty when out of range).
pub fn extract(data: &[u8], info: &OromInfo) -> Vec<u8> {
    let end = info.offset.saturating_add(info.total_len).min(data.len());
    if info.offset >= end {
        Vec::new()
    } else {
        data[info.offset..end].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_rom(at: usize, units: u8, checksum_total: u8) -> Vec<u8> {
        let total = units as usize * 512;
        let mut d = vec![0u8; at + total + 0x1000];
        d[at] = 0x55;
        d[at + 1] = 0xAA;
        let pcir = 0x40usize;
        d[at + 0x18..at + 0x1A].copy_from_slice(&(pcir as u16).to_le_bytes());
        let p = at + pcir;
        d[p..p + 4].copy_from_slice(b"PCIR");
        d[p + 4..p + 6].copy_from_slice(&0x8086u16.to_le_bytes()); // vendor
        d[p + 6..p + 8].copy_from_slice(&0x1234u16.to_le_bytes()); // device
        d[p + 0x10] = 0x00; // prog-if
        d[p + 0x11] = 0x00; // sub-class
        d[p + 0x12] = 0x03; // base class: display controller
        d[p + 0x13] = units;
        // Force the ROM sum to `checksum_total` (mod 256) via a filler byte.
        let sum: u32 = d[at..at + total].iter().map(|b| *b as u32).sum();
        let filler = (checksum_total as u32 + 256 - (sum % 256)) % 256;
        d[at + 0x30] = filler as u8;
        d
    }

    #[test]
    fn finds_synthetic_rom_and_validates_checksum() {
        let d = synthetic_rom(0x1000, 4, 0); // checksum should be valid
        let roms = scan(&d);
        assert_eq!(roms.len(), 1);
        let r = &roms[0];
        assert_eq!(r.offset, 0x1000);
        assert_eq!(r.pcir_offset, 0x1000 + 0x40);
        assert_eq!(r.vendor_id, 0x8086);
        assert_eq!(r.device_id, 0x1234);
        assert_eq!(r.class_code, "03:00:00");
        assert_eq!(r.total_len, 4 * 512);
        assert!(r.checksum_ok);
        assert_eq!(extract(&d, r).len(), 4 * 512);
    }

    #[test]
    fn bad_checksum_is_reported_honestly() {
        let d = synthetic_rom(0x800, 2, 7); // residue 7, not 0
        let roms = scan(&d);
        assert_eq!(roms.len(), 1);
        assert!(!roms[0].checksum_ok);
    }

    #[test]
    fn truncated_and_bogus_candidates_do_not_panic() {
        // Signature with no room for a PCIR pointer.
        assert!(scan(&[0x55, 0xAA]).is_empty());
        assert!(scan(&[]).is_empty());
        // PCIR pointer into nowhere.
        let mut d = vec![0u8; 0x400];
        d[0x100] = 0x55;
        d[0x101] = 0xAA;
        d[0x118..0x11A].copy_from_slice(&0xFFF0u16.to_le_bytes());
        assert!(scan(&d).is_empty());
        // ROM claiming more units than the buffer holds.
        let mut d = synthetic_rom(0x100, 0xFF, 0);
        d.truncate(0x100 + 512);
        assert!(scan(&d).is_empty());
        // Range restriction excludes a ROM outside the BIOS range.
        let d = synthetic_rom(0x1000, 2, 0);
        assert_eq!(scan_ranges(&d, &[(0, 0x800)]).len(), 0);
        assert_eq!(scan_ranges(&d, &[(0x800, 0x2000)]).len(), 1);
    }
}
