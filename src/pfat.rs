//! AMI PFAT (Platform Firmware Armoring Technology / BIOS Guard) extractor.
//!
//! Implemented from the publicly documented PFAT container structure
//! (see the BIOSUtilities/AMI-UCP research notes):
//!
//! * An 8-byte main header (total size + checksum) precedes the unique
//!   signature string `_AMIPFAT.AMI_BIOS_GUARD_FLASH_CONFIGURATIONS`.
//! * A short text configuration block follows, listing component codes
//!   and file names (`1 /P 11 ;BIOS_FV_MAIN.bin`, …).
//! * Each component section is: revision (u32) + platform (16 bytes),
//!   then a 0x1C-byte Intel BIOS Guard block header whose Block Size
//!   (from block start) and Image Size (from block end) fields locate
//!   the component image, followed by an RSA signed block
//!   (0x20C bytes for 2048-bit RSA revisions, 0x30C for 3072-bit).
//! * Anything after the last section up to the size in the main header
//!   is trailing OEM data.
//!
//! Two honest warnings are baked into the results:
//! * Merged PFAT components do **not** necessarily form a flashable SPI
//!   image — PFAT does not always encode an explicit component order.
//! * The classic "extracted region too long" bug is avoided by bounding
//!   the BIOS component to the descriptor BIOS-region size when the
//!   caller knows it (`bios_bound`), and by hard-bounding every image
//!   to the container end.
//!
//! Components may themselves contain a nested PFAT container; those are
//! resolved recursively (depth-capped) and reported with a name prefix.

pub const PFAT_SIGNATURE: &[u8] = b"_AMIPFAT.AMI_BIOS_GUARD_FLASH_CONFIGURATIONS";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PfatComponent {
    pub name: String,
    pub offset: usize,
    pub len: usize,
    pub revision: u32,
    /// True when this component came from inside another component.
    pub nested: bool,
    /// True when the length was clipped to the descriptor BIOS bound.
    pub bounded: bool,
}

#[derive(Clone, Debug)]
pub struct PfatImage {
    /// Absolute offset of the main header (8 bytes before the signature)
    /// when present, otherwise the signature offset.
    pub offset: usize,
    /// Total container length (main-header size when known, else to the
    /// end of the last section, clamped to the supplied data).
    pub total_len: usize,
    pub components: Vec<PfatComponent>,
    /// Trailing OEM data after the last section, when a size is known.
    pub trailing_oem: Option<(usize, usize)>,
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

/// Parse the `;FILENAME` names out of the PFAT text configuration block.
fn config_names(data: &[u8], from: usize, to: usize) -> Vec<String> {
    let mut names = Vec::new();
    let end = to.min(data.len());
    let mut i = from;
    while i < end {
        if data[i] == b';' {
            let start = i + 1;
            let mut j = start;
            while j < end
                && (data[j].is_ascii_alphanumeric() || matches!(data[j], b'_' | b'-' | b'.'))
            {
                j += 1;
            }
            if j > start {
                if let Ok(s) = std::str::from_utf8(&data[start..j]) {
                    names.push(s.to_string());
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    names
}

fn plausible_section(data: &[u8], pos: usize) -> Option<(u32, usize, usize)> {
    // Returns (revision, image_offset, image_len) when a section header at
    // `pos` (revision + platform + 0x1C block header) looks sane.
    if pos + 0x30 > data.len() {
        return None;
    }
    let rev = rd_u32(data, pos)?;
    if !(1..=3).contains(&rev) {
        return None;
    }
    // Platform field: free-form name, mostly printable or NUL.
    let platform = &data[pos + 4..pos + 0x14];
    if platform
        .iter()
        .filter(|b| **b != 0 && !(0x20..=0x7Eu8).contains(b))
        .count()
        > 2
    {
        return None;
    }
    let block_start = pos + 0x14;
    let block_size = rd_u32(data, block_start + 8)? as usize;
    let image_size = rd_u32(data, block_start + 12)? as usize;
    if image_size == 0 || block_size < 0x1C + image_size {
        return None;
    }
    if block_start + block_size > data.len() {
        return None;
    }
    Some((rev, block_start + 0x1C, image_size))
}

fn rsa_block_len(rev: u32) -> usize {
    // Signature(4) + Flags(4) + RSA key + exponent(4) + RSA signature.
    // 2048-bit: 8 + 256 + 4 + 256 = 0x20C. 3072-bit: 8 + 384 + 4 + 384 = 0x30C.
    if rev == 1 {
        0x20C
    } else {
        0x30C
    }
}

fn parse_at(
    data: &[u8],
    sig_at: usize,
    base: usize,
    bios_bound: Option<usize>,
    depth: usize,
) -> Option<PfatImage> {
    if depth > 2 {
        return None;
    }
    let sig_end = sig_at + PFAT_SIGNATURE.len();

    // Main header: 8 bytes (size + checksum) immediately before the
    // signature, when that size lands inside the supplied data.
    let (container_start, mut container_end) = if sig_at >= 8 {
        let size = rd_u32(data, sig_at - 8).unwrap_or(0) as usize;
        let start = sig_at - 8;
        if size >= 0x40 && start + size <= data.len() {
            (start, start + size)
        } else {
            (sig_at, data.len())
        }
    } else {
        (sig_at, data.len())
    };

    // Locate the first section: scan (4-byte steps) after the signature
    // for the first plausible revision+platform+block header. The text
    // configuration block sits between signature and sections.
    let search_to = (sig_end + 0x4000).min(data.len());
    let mut first: Option<usize> = None;
    let mut pos = sig_end;
    while pos + 0x30 <= search_to {
        if plausible_section(data, pos).is_some() {
            first = Some(pos);
            break;
        }
        pos += 4;
    }
    let mut pos = first?;

    let names = config_names(data, sig_end, pos);
    let mut components: Vec<PfatComponent> = Vec::new();
    let mut last_end = pos;

    loop {
        let (rev, img_off, mut img_len) = plausible_section(data, pos)?;
        let block_start = pos + 0x14;
        let block_size = rd_u32(data, block_start + 8).unwrap_or(0) as usize;

        // Hard-bound the image to the container/file end.
        let hard_max = container_end.saturating_sub(img_off);
        let mut bounded = false;
        if img_len > hard_max {
            img_len = hard_max;
            bounded = true;
        }
        // Bound an over-long BIOS component to the descriptor size.
        if let Some(bound) = bios_bound {
            if bound > 0 && img_len > bound {
                // Only clip the plausible BIOS component: the largest one.
                let is_largest_so_far = components.iter().all(|c| c.len <= img_len);
                if is_largest_so_far {
                    img_len = bound;
                    bounded = true;
                }
            }
        }
        if img_len == 0 {
            break;
        }
        let idx = components.len();
        let name = names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("component_{idx}"));
        components.push(PfatComponent {
            name,
            offset: base + img_off,
            len: img_len,
            revision: rev,
            nested: depth > 0,
            bounded,
        });
        last_end = block_start + block_size;

        // Advance past this section's RSA block to the next section.
        let after_block = last_end;
        let mut next: Option<usize> = None;
        for rsa_len in [rsa_block_len(rev), 0x20Cusize, 0x30Cusize, 0usize] {
            let cand = after_block + rsa_len;
            if cand >= container_end {
                next = None;
                break;
            }
            if plausible_section(data, cand).is_some() {
                next = Some(cand);
                break;
            }
        }
        match next {
            Some(n) if n > pos => pos = n,
            _ => break,
        }
        if components.len() >= 64 {
            break;
        }
    }

    if components.is_empty() {
        return None;
    }

    // Trailing OEM data: only when the main header gave a total size
    // beyond the last section's RSA block.
    let trailing_oem = if container_end > last_end && sig_at >= 8 {
        // Skip a final RSA block if present for the last component.
        let last_rev = components.last().map(|c| c.revision).unwrap_or(1);
        let after_rsa = last_end + rsa_block_len(last_rev);
        let t_start = if after_rsa < container_end {
            after_rsa
        } else {
            last_end
        };
        if t_start < container_end {
            Some((base + t_start, container_end - t_start))
        } else {
            None
        }
    } else {
        None
    };
    if sig_at < 8 {
        container_end = last_end.min(data.len());
    }

    // Nested PFAT inside components (depth-capped recursion).
    let mut all = components.clone();
    for comp in &components {
        let rel = comp.offset - base;
        let slice = &data[rel..rel + comp.len.min(data.len() - rel)];
        for sub_sig in find_all(slice, PFAT_SIGNATURE) {
            if sub_sig == 0 {
                continue; // the component itself starts with PFAT: handled below
            }
            if let Some(sub) = parse_at(slice, sub_sig, comp.offset, bios_bound, depth + 1) {
                for mut sc in sub.components {
                    sc.name = format!("{}/{}", comp.name, sc.name);
                    sc.nested = true;
                    all.push(sc);
                }
            }
        }
        // Component data that *is* a PFAT container starting at its head.
        if slice.starts_with(PFAT_SIGNATURE) {
            if let Some(sub) = parse_at(slice, 0, comp.offset, bios_bound, depth + 1) {
                for mut sc in sub.components {
                    sc.name = format!("{}/{}", comp.name, sc.name);
                    sc.nested = true;
                    all.push(sc);
                }
            }
        }
    }

    Some(PfatImage {
        offset: base + container_start,
        total_len: container_end - container_start,
        components: all,
        trailing_oem,
    })
}

/// Parse the first PFAT container in `data`. `bios_bound` optionally caps
/// an over-long BIOS component to a descriptor BIOS-region size.
#[allow(dead_code)]
pub fn parse(data: &[u8], bios_bound: Option<usize>) -> Option<PfatImage> {
    let sig_at = find_all(data, PFAT_SIGNATURE).into_iter().next()?;
    parse_at(data, sig_at, 0, bios_bound, 0)
}

/// Every PFAT container in `data` (top-level occurrences).
pub fn parse_all(data: &[u8], bios_bound: Option<usize>) -> Vec<PfatImage> {
    let mut out = Vec::new();
    for sig_at in find_all(data, PFAT_SIGNATURE) {
        if let Some(img) = parse_at(data, sig_at, 0, bios_bound, 0) {
            if !out.iter().any(|p: &PfatImage| p.offset == img.offset) {
                out.push(img);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Intel BIOS Guard script listing (read-only)
// ---------------------------------------------------------------------------

/// One decoded BIOS Guard script command: an opcode word plus its
/// parameter words, exactly as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardOp {
    /// Absolute offset of the opcode word in the source data.
    pub offset: usize,
    pub opcode: u32,
    pub params: Vec<u32>,
}

impl GuardOp {
    /// Short mnemonic for the very small set of opcodes we label;
    /// everything else is shown numerically so nothing is guessed at.
    pub fn mnemonic(&self) -> String {
        match self.opcode {
            0 => "NOP".to_string(),
            op => format!("OP(op=0x{op:08X})"),
        }
    }
}

/// The decoded (or honestly undecodable) script found in one PFAT
/// component. `decoded` false means `note` explains why and the caller
/// should show the raw bytes instead of an opcode listing.
#[derive(Clone, Debug)]
pub struct GuardScript {
    pub component_name: String,
    /// Absolute offset of the script component in the source data.
    pub offset: usize,
    pub len: usize,
    pub ops: Vec<GuardOp>,
    pub decoded: bool,
    pub note: String,
}

/// Decode a BIOS Guard script body: a command-count word followed by
/// commands of the form `[opcode u32][parameter-count u32][params…]`
/// (all little-endian). Validation is strict — a plausible count whose
/// commands do not land inside the body exactly is reported as
/// undecodable rather than guessed at. Opcode *meanings* beyond NOP/0
/// are not asserted: parameters are shown exactly as stored.
pub fn decode_guard_script(bytes: &[u8], base_offset: usize) -> (Vec<GuardOp>, bool, String) {
    let rd = |o: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(o..o + 4)?.try_into().ok()?))
    };
    let Some(count) = rd(0) else {
        return (
            Vec::new(),
            false,
            "script is shorter than its header".to_string(),
        );
    };
    if count == 0 || count > 4096 {
        return (
            Vec::new(),
            false,
            format!("script not decoded: implausible command count {count}"),
        );
    }
    let mut ops = Vec::new();
    // Per command: [opcode][nparams][params…], right after the count word.
    let mut pos = 4usize;
    for _ in 0..count {
        let (Some(opcode), Some(nparams)) = (rd(pos), rd(pos + 4)) else {
            return (
                Vec::new(),
                false,
                "script not decoded: a command runs past the end of the component".to_string(),
            );
        };
        if nparams > 16 {
            return (
                Vec::new(),
                false,
                format!("script not decoded: command at +0x{pos:X} claims {nparams} parameters"),
            );
        }
        let params_at = pos + 8;
        let end = params_at + nparams as usize * 4;
        if end > bytes.len() {
            return (
                Vec::new(),
                false,
                "script not decoded: parameters run past the end of the component".to_string(),
            );
        }
        let params: Vec<u32> = (0..nparams as usize)
            .map(|i| rd(params_at + i * 4).unwrap_or(0))
            .collect();
        ops.push(GuardOp {
            offset: base_offset + pos,
            opcode,
            params,
        });
        pos = end;
    }
    (ops, true, format!("{count} command(s) decoded"))
}

/// Find BIOS Guard script components inside parsed PFAT images and
/// decode each one for the read-only listing. A component counts as a
/// script when its configured file name says so (`…SCRIPT…`); anything
/// undecodable still comes back with `decoded: false` and a note.
pub fn guard_scripts(data: &[u8], images: &[PfatImage]) -> Vec<GuardScript> {
    let mut out = Vec::new();
    for img in images {
        for comp in &img.components {
            if comp.nested {
                continue;
            }
            let upper = comp.name.to_ascii_uppercase();
            if !(upper.contains("SCRIPT")
                || upper.contains("BIOS_GUARD")
                || upper.contains("GUARD"))
            {
                continue;
            }
            let end = (comp.offset + comp.len).min(data.len());
            if comp.offset >= end {
                continue;
            }
            let slice = &data[comp.offset..end];
            let (ops, decoded, note) = decode_guard_script(slice, comp.offset);
            out.push(GuardScript {
                component_name: comp.name.clone(),
                offset: comp.offset,
                len: comp.len,
                ops,
                decoded,
                note,
            });
        }
    }
    out
}

pub fn contains_pfat(data: &[u8]) -> bool {
    data.windows(PFAT_SIGNATURE.len())
        .any(|w| w == PFAT_SIGNATURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic PFAT container with two sections.
    /// Layout: main header (8 B) + signature + config text + sections.
    fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; 0x4000];
        let sig_at = 8usize;
        d[sig_at..sig_at + PFAT_SIGNATURE.len()].copy_from_slice(PFAT_SIGNATURE);
        let cfg = b"1 /N 1 ;BIOS_FV_NVRAM.bin\r\n1 /P 11 ;BIOS_FV_MAIN.bin\r\n";
        let cfg_at = sig_at + PFAT_SIGNATURE.len();
        d[cfg_at..cfg_at + cfg.len()].copy_from_slice(cfg);
        // Align the first section this parser will find at a 4-byte step.
        let mut pos = cfg_at + cfg.len();
        if pos % 4 != 0 {
            pos += 4 - (pos % 4);
        }
        let section = |d: &mut Vec<u8>, pos: usize, rev: u32, payload: &[u8]| -> usize {
            d[pos..pos + 4].copy_from_slice(&rev.to_le_bytes());
            let plat = b"DellExamplePlt!\0";
            d[pos + 4..pos + 4 + 16].copy_from_slice(&plat[..16]);
            let block_start = pos + 0x14;
            let block_size = 0x1C + payload.len();
            d[block_start + 8..block_start + 12]
                .copy_from_slice(&(block_size as u32).to_le_bytes());
            d[block_start + 12..block_start + 16]
                .copy_from_slice(&(payload.len() as u32).to_le_bytes());
            d[block_start + 0x1C..block_start + 0x1C + payload.len()].copy_from_slice(payload);
            block_start + block_size + rsa_block_len(rev)
        };
        let nvr = vec![0xAAu8; 0x200];
        let main = vec![0xBBu8; 0x1000];
        let after1 = section(&mut d, pos, 1, &nvr);
        let after2 = section(&mut d, after1, 1, &main);
        // Trailing OEM data after the last RSA block.
        d[after2..after2 + 0x80].copy_from_slice(&[0x5Au8; 0x80]);
        let total = after2 + 0x80;
        // Main header size covers header + signature + everything.
        d[0..4].copy_from_slice(&(total as u32).to_le_bytes());
        d.resize(total, 0);
        d
    }

    #[test]
    fn extracts_two_components_with_names_and_trailing_oem() {
        let d = synthetic();
        let img = parse(&d, None).expect("pfat");
        assert_eq!(img.components.len(), 2);
        assert_eq!(img.components[0].name, "BIOS_FV_NVRAM.bin");
        assert_eq!(img.components[0].len, 0x200);
        assert_eq!(img.components[1].name, "BIOS_FV_MAIN.bin");
        assert_eq!(img.components[1].len, 0x1000);
        assert_eq!(d[img.components[1].offset], 0xBB);
        let (off, len) = img.trailing_oem.expect("trailing oem");
        assert_eq!(len, 0x80);
        assert_eq!(d[off], 0x5A);
    }

    #[test]
    fn bios_component_is_bounded_to_descriptor_size() {
        let d = synthetic();
        let img = parse(&d, Some(0x800)).expect("pfat");
        let main = img
            .components
            .iter()
            .find(|c| c.name.contains("MAIN"))
            .expect("main component");
        assert_eq!(main.len, 0x800);
        assert!(main.bounded);
    }

    fn script_bytes() -> Vec<u8> {
        // count=2; [op=1, params 0x11111111, 0x22222222], [op=0, no params]
        let mut b = Vec::new();
        for w in [2u32, 1, 2, 0x1111_1111, 0x2222_2222, 0, 0] {
            b.extend_from_slice(&w.to_le_bytes());
        }
        b
    }

    #[test]
    fn guard_script_decodes_opcodes_and_params() {
        let (ops, decoded, note) = decode_guard_script(&script_bytes(), 0x1000);
        assert!(decoded, "{note}");
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].offset, 0x1004);
        assert_eq!(ops[0].opcode, 1);
        assert_eq!(ops[0].params, vec![0x1111_1111, 0x2222_2222]);
        assert_eq!(ops[0].mnemonic(), "OP(op=0x00000001)");
        assert_eq!(ops[1].opcode, 0);
        assert_eq!(ops[1].mnemonic(), "NOP");
        assert!(ops[1].params.is_empty());
    }

    #[test]
    fn guard_script_undecodable_input_is_reported_honestly() {
        // Absurd count, and a truncated command stream.
        let mut bad = Vec::new();
        bad.extend_from_slice(&999_999u32.to_le_bytes());
        let (_, decoded, note) = decode_guard_script(&bad, 0);
        assert!(!decoded);
        assert!(note.contains("not decoded"), "{note}");
        let mut trunc = Vec::new();
        for w in [1u32, 5, 9, 1] {
            trunc.extend_from_slice(&w.to_le_bytes());
        }
        let (_, decoded, note) = decode_guard_script(&trunc, 0);
        assert!(!decoded);
        assert!(note.contains("past the end"), "{note}");
        let (_, decoded, _) = decode_guard_script(&[], 0);
        assert!(!decoded);
    }

    #[test]
    fn detects_signature_and_rejects_noise() {
        assert!(contains_pfat(&synthetic()));
        assert!(!contains_pfat(b"just some text without the marker"));
        assert!(parse(b"no pfat here at all", None).is_none());
    }
}
