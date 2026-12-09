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
    /// File offset of each string in `strings` (parallel vector), so a
    /// string field can be rewritten in place by a same-length transplant.
    pub string_offsets: Vec<usize>,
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

/// One copyable identity field inside an SMBIOS table: a named string
/// slot (serial, SKU…) or the 16-byte system UUID. `byte_offset`/`byte_len`
/// describe the exact bytes in the file it was parsed from, which is what
/// the equal-length transplant rule checks before copying.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityField {
    /// Stable id used to match source and target, e.g. `type1_serial`.
    pub id: String,
    /// Plain-language label for the table shown to the person.
    pub label: String,
    pub stype: u8,
    /// Display value (the string itself, or the UUID in text form).
    pub value: String,
    pub byte_offset: usize,
    pub byte_len: usize,
    /// True for the formatted 16-byte UUID (not a string slot).
    pub is_uuid: bool,
    /// Index of the structure within its type (0 for the first), so a
    /// second memory device etc. does not collide with the first.
    pub ordinal: usize,
}

fn uuid_text(b: &[u8]) -> String {
    if b.len() < 16 {
        return "-".to_string();
    }
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        u16::from_le_bytes([b[4], b[5]]),
        u16::from_le_bytes([b[6], b[7]]),
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    )
}

/// String-indexed fields per structure type: (formatted-area offset of
/// the 1-based string-number byte, field slug, plain label), following
/// the public SMBIOS specification layouts for types 0/1/2/3.
fn string_field_specs(stype: u8) -> &'static [(usize, &'static str, &'static str)] {
    match stype {
        0 => &[
            (0x04, "vendor", "BIOS vendor"),
            (0x05, "version", "BIOS version"),
            (0x08, "release_date", "BIOS release date"),
        ],
        1 => &[
            (0x04, "manufacturer", "System manufacturer"),
            (0x05, "product", "System product (SKU family)"),
            (0x06, "version", "System version"),
            (0x07, "serial", "System serial number"),
        ],
        2 => &[
            (0x04, "manufacturer", "Board manufacturer"),
            (0x05, "product", "Board product"),
            (0x06, "version", "Board version"),
            (0x07, "serial", "Board serial number"),
            (0x08, "asset_tag", "Board asset tag"),
        ],
        3 => &[
            (0x04, "manufacturer", "Chassis manufacturer"),
            (0x06, "version", "Chassis version"),
            (0x07, "serial", "Chassis serial number"),
            (0x08, "asset_tag", "Chassis asset tag"),
        ],
        _ => &[],
    }
}

/// Every copyable identity field in a parsed table, with byte offsets
/// into `data` (the buffer `info` was parsed from).
pub fn identity_fields(data: &[u8], info: &SmbiosInfo) -> Vec<IdentityField> {
    let mut out: Vec<IdentityField> = Vec::new();
    let mut seen: std::collections::HashMap<u8, usize> = std::collections::HashMap::new();
    for s in &info.structures {
        let ordinal = {
            let n = seen.entry(s.stype).or_insert(0);
            let v = *n;
            *n += 1;
            v
        };
        for (field_off, slug, label) in string_field_specs(s.stype) {
            let Some(&index_byte) = data.get(s.offset + field_off) else {
                continue;
            };
            if index_byte == 0 {
                continue; // "unknown" per the spec
            }
            let idx = (index_byte as usize).saturating_sub(1);
            let (Some(value), Some(&byte_offset)) = (s.strings.get(idx), s.string_offsets.get(idx))
            else {
                continue;
            };
            out.push(IdentityField {
                id: format!("type{}_{slug}#{ordinal}", s.stype),
                label: label.to_string(),
                stype: s.stype,
                value: value.clone(),
                byte_offset,
                byte_len: value.len(),
                is_uuid: false,
                ordinal,
            });
        }
        // Type 1 UUID: formatted bytes 0x08..0x18.
        if s.stype == 1 && s.length >= 0x18 {
            if let Some(uuid) = data.get(s.offset + 8..s.offset + 24) {
                out.push(IdentityField {
                    id: format!("type1_uuid#{ordinal}"),
                    label: "System UUID".to_string(),
                    stype: 1,
                    value: uuid_text(uuid),
                    byte_offset: s.offset + 8,
                    byte_len: 16,
                    is_uuid: true,
                    ordinal,
                });
            }
        }
    }
    out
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
/// Returns the strings paired with their file offsets, plus the offset
/// just past the terminating double NUL.
fn parse_strings(d: &[u8], at: usize, limit: usize) -> (Vec<(String, usize)>, usize) {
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
            out.push((s, start));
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
                string_offsets: Vec::new(),
            });
            break;
        }
        let (pairs, next) = parse_strings(data, pos + length, limit);
        let (strings, string_offsets) = pairs
            .into_iter()
            .unzip::<String, usize, Vec<String>, Vec<usize>>();
        out.push(SmbiosStructure {
            offset: pos,
            stype,
            length,
            strings,
            string_offsets,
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
    fn identity_fields_carry_offsets_and_uuid() {
        let mut d = vec![0u8; 0x10000];
        structure_at(&mut d, 0x1000, 0, &[0, 0x18, 1, 2, 3, 4], &["AMI", "1.2"]);
        let next = 0x1000 + 6 + 4 + 4 + 1;
        // Type 1, formatted length 0x1B: manufacturer=1, product=2,
        // version=3, serial=4, then a 16-byte UUID at +8.
        let mut f1 = vec![0u8; 0x1B];
        // File offsets within the structure (helper copies f1[2..] to at+2).
        f1[4] = 1; // manufacturer -> string 1
        f1[5] = 2; // product -> string 2
        f1[6] = 3; // version -> string 3
        f1[7] = 4; // serial -> string 4
        f1[8] = 0x11;
        f1[9] = 0x22;
        structure_at(
            &mut d,
            next,
            1,
            &f1,
            &["Dell Inc.", "XPS Sample", "Rev A", "SN123"],
        );
        let info = parse(&d).expect("smbios table");
        let fields = identity_fields(&d, &info);
        let serial = fields
            .iter()
            .find(|f| f.id.starts_with("type1_serial"))
            .expect("serial field");
        assert_eq!(serial.value, "SN123");
        assert_eq!(serial.byte_len, 5);
        assert_eq!(&d[serial.byte_offset..serial.byte_offset + 5], b"SN123");
        let uuid = fields
            .iter()
            .find(|f| f.id.contains("uuid"))
            .expect("uuid field");
        assert!(uuid.is_uuid);
        assert_eq!(uuid.byte_len, 16);
        assert_eq!(uuid.byte_offset, next + 8);
        assert!(uuid.value.starts_with("00002211"));
        let product = fields
            .iter()
            .find(|f| f.id.starts_with("type1_product"))
            .expect("product field");
        assert_eq!(product.value, "XPS Sample");
    }

    #[test]
    fn empty_data_has_no_table() {
        assert!(parse(&vec![0u8; 0x1000]).is_none());
    }
}
