//! Structured SMBIOS/DMI parser for the identity view.
//!
//! The SMBIOS entry point (anchor `_SM_` / `_DMI_`) points at a table of
//! structures: each starts with a type byte and a length byte, carries
//! formatted fields, then a sequence of NUL-terminated strings ended by
//! an extra NUL (a single NUL when the structure has no strings). This
//! parser follows the entry point when its table address lands inside
//! the opened file, and otherwise scans for the longest plausible chain
//! of structures — table addresses in a ROM dump are physical addresses
//! from a running machine, not file offsets, so the scan fallback is
//! what usually applies to chip dumps.
//!
//! Only types 0/1/2/3/4/17 field summaries are interpreted (vendor,
//! product, version, serial, UUID, memory size); every structure found
//! is still listed by type and strings.

#[derive(Clone, Debug)]
pub struct SmbiosStructure {
    /// File offset of the structure (parser fact for detailed views).
    #[allow(dead_code)]
    pub offset: usize,
    pub stype: u8,
    /// Formatted-area length (parser fact for detailed views).
    #[allow(dead_code)]
    pub length: usize,
    pub strings: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SmbiosInfo {
    /// File offset of the entry point when one was recognised.
    pub entry_offset: Option<usize>,
    /// File offset where the structure table was parsed from.
    pub table_offset: usize,
    pub version: Option<String>,
    pub structures: Vec<SmbiosStructure>,
}

impl SmbiosInfo {
    /// One summary line per structure, e.g.
    /// `Type 1 (System): Dell Inc. · XPS 15 · SN123 (UUID …)`.
    pub fn summaries(&self) -> Vec<String> {
        self.structures.iter().map(summary_of).collect()
    }

    pub fn count_type(&self, t: u8) -> usize {
        self.structures.iter().filter(|s| s.stype == t).count()
    }
}

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn cstr(d: &[u8], at: usize, max: usize) -> String {
    let end = (at + max).min(d.len());
    let mut s = String::new();
    let mut i = at;
    while i < end && d[i] != 0 {
        if (0x20..=0x7Eu8).contains(&d[i]) {
            s.push(d[i] as char);
        } else {
            s.push('?');
        }
        i += 1;
    }
    s
}

/// Strings after the formatted area: NUL-separated, double-NUL ends them.
fn parse_strings(d: &[u8], at: usize, limit: usize) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut i = at;
    if i < limit && d[i] == 0 {
        return (out, i + 1);
    }
    while i < limit {
        let start = i;
        while i < limit && d[i] != 0 {
            i += 1;
        }
        let s = cstr(d, start, i - start);
        if !s.is_empty() {
            out.push(s);
        }
        i += 1; // skip NUL
        if i < limit && d[i] == 0 {
            i += 1;
            break;
        }
        if out.len() >= 24 {
            break;
        }
    }
    (out, i)
}

/// Walk structures starting at `start`; returns them plus the end offset.
fn walk(data: &[u8], start: usize, max: usize) -> Vec<SmbiosStructure> {
    let mut out = Vec::new();
    let mut pos = start;
    let limit = max.min(data.len());
    while pos + 4 <= limit {
        let stype = data[pos];
        let length = data[pos + 1] as usize;
        if length < 4 || pos + length > limit {
            break;
        }
        if stype == 127 {
            // End-of-table marker: record and stop.
            out.push(SmbiosStructure {
                offset: pos,
                stype,
                length,
                strings: Vec::new(),
            });
            break;
        }
        let (strings, next) = parse_strings(data, pos + length, limit);
        out.push(SmbiosStructure {
            offset: pos,
            stype,
            length,
            strings,
        });
        if next <= pos {
            break;
        }
        pos = next;
        if out.len() >= 512 {
            break;
        }
    }
    out
}

fn summary_of(s: &SmbiosStructure) -> String {
    let label = match s.stype {
        0 => "BIOS info",
        1 => "System",
        2 => "Base board",
        3 => "Chassis",
        4 => "Processor",
        17 => "Memory device",
        127 => "End of table",
        t => return format!("Type {t}: {} string(s)", s.strings.len()),
    };
    let joined = s.strings.join(" · ");
    if joined.is_empty() {
        format!("Type {} ({label})", s.stype)
    } else {
        format!("Type {} ({label}): {joined}", s.stype)
    }
}

fn find_anchor(data: &[u8]) -> Option<usize> {
    for anchor in [&b"_SM_"[..], &b"_DMI_"[..]] {
        let mut i = 0;
        while i + 4 <= data.len() {
            if &data[i..i + 4] == anchor {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

/// Parse SMBIOS structures from a dump. Tries the entry point's table
/// address when it maps into this file, then falls back to scanning for
/// the longest plausible structure chain.
pub fn parse(data: &[u8]) -> Option<SmbiosInfo> {
    let anchor_at = find_anchor(data);
    let mut version = None;
    let mut candidate: Option<(usize, Vec<SmbiosStructure>)> = None;

    if let Some(at) = anchor_at {
        if at >= 0x0F {
            // 2.x entry point: `_DMI_` at +0x0F, table length +0x15,
            // table address +0x17, structure count +0x1B.
            if data.get(at..at + 4) == Some(&b"_SM_"[..]) && at + 0x1D <= data.len() {
                let major = data[at + 6];
                let minor = data[at + 7];
                version = Some(format!("SMBIOS {major}.{minor}"));
                let table_len = rd_u16(data, at + 0x15).unwrap_or(0) as usize;
                let table_addr = rd_u32(data, at + 0x17).unwrap_or(0) as usize;
                // Physical table addresses (0x000Fx000 legacy area) map
                // onto the same numeric offsets in many dumps.
                if table_len >= 4 && table_addr > 0 && table_addr < data.len() {
                    let structs = walk(data, table_addr, table_addr + table_len);
                    if structs.len() >= 2 {
                        candidate = Some((table_addr, structs));
                    }
                }
            }
        }
    }

    if candidate.is_none() {
        // Scan fallback: try BIOS-region start and then every plausible
        // chain head (a structure whose strings terminate cleanly and is
        // followed by another structure). Keep the longest chain.
        let mut best: Vec<SmbiosStructure> = Vec::new();
        let mut best_at = 0usize;
        let mut i = 0usize;
        while i + 4 <= data.len() {
            let stype = data[i];
            let length = data[i + 1] as usize;
            if (stype <= 42 || stype == 127) && length >= 4 && i + length <= data.len() {
                let structs = walk(data, i, i + 0x40000);
                if structs.len() > best.len() && structs.len() >= 2 {
                    best = structs;
                    best_at = i;
                }
                if !best.is_empty() {
                    i += length.max(1);
                    continue;
                }
            }
            i += 1;
        }
        if !best.is_empty() {
            candidate = Some((best_at, best));
        }
    }

    let (table_offset, structures) = candidate?;
    Some(SmbiosInfo {
        entry_offset: anchor_at,
        table_offset,
        version,
        structures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure_at(d: &mut Vec<u8>, at: usize, stype: u8, fields: &[u8], strings: &[&str]) {
        d[at] = stype;
        d[at + 1] = fields.len() as u8;
        d[at + 2..at + 2 + fields.len() - 2].copy_from_slice(&fields[2..]);
        let mut p = at + fields.len();
        for s in strings {
            d[p..p + s.len()].copy_from_slice(s.as_bytes());
            p += s.len();
            d[p] = 0;
            p += 1;
        }
        d[p] = 0;
    }

    #[test]
    fn walks_a_small_table_with_strings() {
        let mut d = vec![0u8; 0x10000];
        structure_at(&mut d, 0x1000, 0, &[0, 0x18, 1, 2, 3, 4], &["AMI", "1.2"]);
        let next = 0x1000 + 6 + 4 + 4 + 1; // fields + "AMI\0" + "1.2\0" + end\0
        structure_at(
            &mut d,
            next,
            1,
            &[0, 27, 1, 2, 3, 4, 5, 6, 7, 8],
            &["Dell Inc.", "XPS Sample", "SN123"],
        );
        let info = parse(&d).expect("smbios table");
        assert!(info.structures.len() >= 2);
        assert_eq!(info.structures[0].stype, 0);
        assert_eq!(
            info.structures[0].strings,
            vec!["AMI".to_string(), "1.2".to_string()]
        );
        assert!(info.summaries().iter().any(|s| s.contains("Dell Inc.")));
        assert_eq!(info.count_type(1), 1);
    }

    #[test]
    fn empty_data_has_no_table() {
        assert!(parse(&vec![0u8; 0x1000]).is_none());
    }
}
