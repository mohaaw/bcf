//! Intel CSE (CSME) partition manifest parser.
//!
//! Implemented from the documented `$MN2` / `$MAN` manifest header layout
//! (the "MANIFEST_HEADER" structure used by Intel ME/CSME firmware and
//! described by public firmware research such as MEAnalyzer):
//!
//! ```text
//! 0x00  HeaderType    "$MN2" tag lives at 0x1C (see below)
//! 0x04  HeaderLength  length in dwords
//! 0x08  HeaderVersion 0x10000 (R1) or 0x21000 (R2, 3072-bit RSA)
//! 0x0C  Flags         bit0 PV (production), bit29 PID-bound, bit31 debug
//! 0x10  VEN_ID        0x8086
//! 0x14  Day (u8), Month (u8), Year (u16)
//! 0x18  Size          manifest size in dwords
//! 0x1C  Tag           "$MN2" / "$MAN" (4 bytes)  <-- searchable signature
//! 0x20  NumModules / BuildTag
//! 0x24  Major (u16), Minor (u16), Hotfix (u16), Build (u16)
//! 0x2C  SVN           security version number
//! ```
//!
//! Because the signature is the Tag field, the structure starts 0x1C bytes
//! before the "$MN2" bytes. The SKU (CON/COR/SLM/CHR) and platform
//! (H/LP/V/N) are not stored in the manifest header itself; on CSME 11+
//! they appear in the long version string inside the ME region
//! (e.g. `16.1.30.2264_COR_LP_A_PRD_EXTR-N`), so this parser reads the
//! structured fields from the header and resolves SKU/platform from that
//! long string when present, falling back to a nearby `_COR_`/`_CON_`/
//! `_SLM_`/`_CHR_` token. Everything is validated before it is reported:
//! a file with a stray "$MN2" in random data is ignored by the
//! HeaderVersion/VEN_ID/plausibility checks.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CseManifest {
    /// Absolute file offset of the manifest structure start.
    pub offset: usize,
    pub major: u16,
    pub minor: u16,
    pub hotfix: u16,
    pub build: u16,
    /// Manifest size in bytes (dwords * 4 from the header).
    pub size_bytes: usize,
    pub svn: u32,
    pub header_version: u32,
    pub pv_bit: bool,
    /// Build date formatted `YYYY-MM-DD` when the header holds a sane date.
    pub date: Option<String>,
    /// Consumer / Corporate / Slim / CHR, when resolvable.
    pub sku: Option<String>,
    /// H / LP / V / N platform letter, when resolvable.
    pub platform: Option<String>,
    /// Long version token found in the region, e.g. `16.1.30.2264_COR_LP_A`.
    pub long_token: Option<String>,
}

impl CseManifest {
    /// Four-part numeric version, e.g. `16.1.30.2264`.
    pub fn version(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.major, self.minor, self.hotfix, self.build
        )
    }

    /// Human family label: `CSME 16.1`, `CSME 18`, `ME 11`, `TXE 3`, …
    pub fn generation(&self) -> String {
        match self.major {
            1..=4 => format!("TXE {}", self.major),
            11 => "ME/CSME 11".to_string(),
            16 if self.minor == 1 => "CSME 16.1".to_string(),
            12..=21 => format!("CSME {}", self.major),
            _ => format!("ME {}", self.major),
        }
    }

    /// Best display version: the long region token when we found one
    /// (it already carries `_COR_LP_A` style suffixes), otherwise the
    /// numeric version plus any resolved `_SKU_PLATFORM` suffix.
    pub fn display_version(&self) -> String {
        if let Some(t) = &self.long_token {
            return t.clone();
        }
        match (&self.sku, &self.platform) {
            (Some(s), Some(p)) => format!("{}_{}_{}", self.version(), s, p),
            (Some(s), None) => format!("{}_{}", self.version(), s),
            _ => self.version(),
        }
    }

    /// One-line summary for notes/reports.
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} manifest at 0x{:08X}: {}",
            self.generation(),
            self.offset,
            self.display_version()
        );
        if let Some(d) = &self.date {
            s.push_str(&format!(" · built {d}"));
        }
        if let Some(sku) = &self.sku {
            s.push_str(&format!(" · SKU {sku}"));
        }
        if let Some(p) = &self.platform {
            s.push_str(&format!(" · platform {p}"));
        }
        s.push_str(&format!(" · SVN {}", self.svn));
        s
    }
}

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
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

/// Format a manifest BCD-ish year/month/day triple. Intel stores these as
/// plain values below 13 for month/day, but the year is commonly packed so
/// its hex digits read as the decimal year (2022 stored as 0x2022).
fn format_date(day: u8, month: u8, year_raw: u16) -> Option<String> {
    let year = if (2000..=2100).contains(&year_raw) {
        year_raw as u32
    } else {
        // Interpret the hex digits as the written year (0x2022 -> 2022).
        let hex = format!("{year_raw:04X}");
        hex.parse::<u32>().ok()?
    };
    if !(1990..=2100).contains(&year) {
        return None;
    }
    let month_dec = if month <= 12 {
        month as u32
    } else {
        format!("{month:02X}").parse::<u32>().ok()?
    };
    let day_dec = if day <= 31 {
        day as u32
    } else {
        format!("{day:02X}").parse::<u32>().ok()?
    };
    if !(1..=12).contains(&month_dec) || !(1..=31).contains(&day_dec) {
        return None;
    }
    Some(format!("{year:04}-{month_dec:02}-{day_dec:02}"))
}

const SKUS: &[(&str, &str)] = &[
    ("COR", "COR"), // Corporate
    ("CON", "CON"), // Consumer
    ("SLM", "SLM"), // Slim
    ("CHR", "CHR"), // CHR (Chromebook-class CSME)
];

/// Find a long version token such as `16.1.30.2264_COR_LP_A_PRD_EXTR-N`
/// anywhere in `data`, starting the search at `from`.
fn find_long_token(
    data: &[u8],
    from: usize,
    major: u16,
) -> Option<(String, Option<String>, Option<String>)> {
    let major_s = major.to_string();
    let mut bare_hit: Option<(String, Option<String>, Option<String>)> = None;
    let mut i = from;
    while i < data.len() {
        // Candidate must start where a digit sequence begins.
        if data[i].is_ascii_digit()
            && (i == 0 || !data[i - 1].is_ascii_digit() && data[i - 1] != b'.')
        {
            let mut j = i;
            while j < data.len()
                && (data[j].is_ascii_digit()
                    || data[j].is_ascii_uppercase()
                    || data[j] == b'.'
                    || data[j] == b'_'
                    || data[j] == b'-')
            {
                j += 1;
            }
            if let Ok(tok_with_suffix) = std::str::from_utf8(&data[i..j]) {
                // Numeric head must be a four-part version with our major.
                let head: String = tok_with_suffix
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                let parts: Vec<&str> = head.split('.').collect();
                if parts.len() == 4 && parts[0] == major_s {
                    let rest = &tok_with_suffix[head.len()..];
                    let mut sku = None;
                    let mut platform = None;
                    for seg in rest.split('_').filter(|s| !s.is_empty()) {
                        if sku.is_none() {
                            if let Some((_, code)) = SKUS.iter().find(|(c, _)| *c == seg) {
                                sku = Some(code.to_string());
                                continue;
                            }
                        }
                        if platform.is_none() && matches!(seg, "H" | "LP" | "V" | "N") {
                            platform = Some(seg.to_string());
                        }
                    }
                    // A suffixed token wins immediately; a bare numeric
                    // version is remembered and the search continues in
                    // case the long `_COR_LP_A…` form appears later.
                    let token = if rest.is_empty() {
                        head.clone()
                    } else {
                        tok_with_suffix.trim_end_matches('_').to_string()
                    };
                    if rest.is_empty() {
                        if bare_hit.is_none() {
                            bare_hit = Some((token, sku, platform));
                        }
                    } else {
                        return Some((token, sku, platform));
                    }
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    bare_hit
}

/// Fallback SKU/platform scan near the manifest when no long token matched.
fn near_sku_platform(data: &[u8], around: usize) -> (Option<String>, Option<String>) {
    let start = around.saturating_sub(0x4000);
    let end = (around + 0x4000).min(data.len());
    let win = &data[start..end];
    let mut sku = None;
    for (code, _) in SKUS {
        let needle = format!("_{code}_");
        if !find_all(win, needle.as_bytes()).is_empty() {
            sku = Some(code.to_string());
            break;
        }
    }
    let mut platform = None;
    for p in ["_LP_", "_H_", "_V_", "_N_"] {
        if !find_all(win, p.as_bytes()).is_empty() {
            platform = Some(p.trim_matches('_').to_string());
            break;
        }
    }
    (sku, platform)
}

/// Parse the first plausible `$MN2`/`$MAN` manifest in `data`.
/// `base` is the absolute file offset of `data[0]` (0 for whole-file scans).
/// When a whole-chip image is passed, set `base` to the ME region start so
/// reported offsets are absolute.
pub fn parse(data: &[u8], base: usize) -> Option<CseManifest> {
    let mut candidates: Vec<usize> = Vec::new();
    for sig in [&b"$MN2"[..], &b"$MAN"[..], &b"$MAN2"[..]] {
        candidates.extend(find_all(data, sig));
    }
    candidates.sort_unstable();
    candidates.dedup();

    for sig_at in candidates {
        // The tag is at header offset 0x1C; `$MAN2` is five bytes, so its
        // structure start needs the same 0x1C back-off from the tag start.
        let Some(hdr_rel) = sig_at.checked_sub(0x1C) else {
            continue;
        };
        if hdr_rel + 0x30 > data.len() {
            continue;
        }
        let hdr = hdr_rel;
        let header_version = rd_u32(data, hdr + 0x08).unwrap_or(0);
        let ven_id = rd_u32(data, hdr + 0x10).unwrap_or(0);
        // Known manifest revisions; anything else is probably noise, but a
        // correct VEN_ID plus a plausible version still earns a parse.
        let known_rev = matches!(header_version, 0x10000 | 0x21000);
        if !known_rev && ven_id != 0x8086 {
            continue;
        }
        let major = rd_u16(data, hdr + 0x24).unwrap_or(0);
        let minor = rd_u16(data, hdr + 0x26).unwrap_or(0);
        let hotfix = rd_u16(data, hdr + 0x28).unwrap_or(0);
        let build = rd_u16(data, hdr + 0x2A).unwrap_or(0);
        if !(1..=30).contains(&major) || build == 0 {
            continue;
        }
        let flags = rd_u32(data, hdr + 0x0C).unwrap_or(0);
        let size_dwords = rd_u32(data, hdr + 0x18).unwrap_or(0) as usize;
        let size_bytes = size_dwords.saturating_mul(4);
        let day = data.get(hdr + 0x14).copied().unwrap_or(0);
        let month = data.get(hdr + 0x15).copied().unwrap_or(0);
        let year = rd_u16(data, hdr + 0x16).unwrap_or(0);
        let date = format_date(day, month, year);
        let svn = rd_u32(data, hdr + 0x2C).unwrap_or(0);

        // Long version token: search from just before the manifest through
        // the rest of the supplied region (bounded to 8 MiB ahead).
        let search_from = hdr.saturating_sub(0x100);
        let search_to = (hdr + 0x800000).min(data.len());
        let (long_token, mut sku, mut platform) =
            match find_long_token(&data[search_from..search_to], 0, major) {
                Some((t, s, p)) => (Some(t), s, p),
                None => (None, None, None),
            };
        if sku.is_none() || platform.is_none() {
            let (s2, p2) = near_sku_platform(data, hdr);
            if sku.is_none() {
                sku = s2;
            }
            if platform.is_none() {
                platform = p2;
            }
        }

        return Some(CseManifest {
            offset: base + hdr,
            major,
            minor,
            hotfix,
            build,
            size_bytes,
            svn,
            header_version,
            pv_bit: flags & 1 != 0,
            date,
            sku,
            platform,
            long_token,
        });
    }
    None
}

/// Convenience wrapper for whole-file data.
pub fn parse_file(data: &[u8]) -> Option<CseManifest> {
    parse(data, 0)
}

/// Parse the major version out of a display string like
/// `16.1.30.2264_COR_LP_A` or the older bare `11.8.50.3425`.
pub fn major_of(version: &str) -> Option<u32> {
    version
        .split('.')
        .next()
        .and_then(|s| s.trim().parse::<u32>().ok())
}

/// Plain-language service guidance for a CSE generation. Displayed in the
/// Fix screen before any ME edit is built. `protected` means protection
/// markers (Sure Start / Boot Guard / FIT KM-BPM) were found in the image.
pub fn service_guidance(major: Option<u32>, version: &str, protected: bool) -> Vec<String> {
    let mut out = Vec::new();
    match major {
        Some(m) if m >= 16 => {
            out.push(format!(
                "{version} is CSME {m}: the HAP strap alone is often ignored on signed business platforms, and erasing the ME region without a matching donor usually leaves the machine unbootable."
            ));
            out.push(
                "Preserve VPD and match the donor by the full SKU+platform string (for example 16.1.xxxxx_COR_LP), not by version numbers alone."
                    .to_string(),
            );
        }
        Some(m) if (11..=15).contains(&m) => {
            out.push(format!(
                "{version} is ME/CSME {m}: the HAP disable request is normally honoured, but a same-generation donor is still required for an erase-and-replace repair."
            ));
        }
        Some(_) => {
            out.push(format!(
                "{version} is an older ME/TXE generation: strap-based disable is the least destructive option; keep the original region bytes saved before any erase."
            ));
        }
        None => {
            out.push(
                "No CSME manifest version was read, so generation-specific ME advice is unavailable; treat any ME edit as best-effort."
                    .to_string(),
            );
        }
    }
    if protected {
        out.push(
            "Protected platform markers were found in this image (Sure Start / Boot Guard class): edits may be rejected or automatically reverted. Do not blind-erase the ME region on this machine without a verified offline backup."
                .to_string(),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic manifest: header at `at`, tag at at+0x1C.
    fn manifest_bytes(
        at: usize,
        major: u16,
        minor: u16,
        hotfix: u16,
        build: u16,
        svn: u32,
    ) -> Vec<u8> {
        let mut d = vec![0u8; at + 0x400];
        // HeaderVersion R2 at +0x08, VEN_ID at +0x10.
        d[at + 0x08..at + 0x0C].copy_from_slice(&0x21000u32.to_le_bytes());
        d[at + 0x0C..at + 0x10].copy_from_slice(&1u32.to_le_bytes()); // PV bit
        d[at + 0x10..at + 0x14].copy_from_slice(&0x8086u32.to_le_bytes());
        d[at + 0x14] = 17; // day
        d[at + 0x15] = 5; // month
        d[at + 0x16..at + 0x18].copy_from_slice(&0x2022u16.to_le_bytes()); // year (BCD-style)
        d[at + 0x18..at + 0x1C].copy_from_slice(&0xA0u32.to_le_bytes()); // size dwords -> 0x280 bytes
        d[at + 0x1C..at + 0x20].copy_from_slice(b"$MN2");
        d[at + 0x24..at + 0x26].copy_from_slice(&major.to_le_bytes());
        d[at + 0x26..at + 0x28].copy_from_slice(&minor.to_le_bytes());
        d[at + 0x28..at + 0x2A].copy_from_slice(&hotfix.to_le_bytes());
        d[at + 0x2A..at + 0x2C].copy_from_slice(&build.to_le_bytes());
        d[at + 0x2C..at + 0x30].copy_from_slice(&svn.to_le_bytes());
        d
    }

    #[test]
    fn parses_csme16_cor_lp_with_long_token() {
        let mut d = manifest_bytes(0x100, 16, 1, 30, 2264, 7);
        let tok = b"16.1.30.2264_COR_LP_A_PRD_EXTR-N";
        d[0x300..0x300 + tok.len()].copy_from_slice(tok);
        let m = parse_file(&d).expect("manifest");
        assert_eq!(m.version(), "16.1.30.2264");
        assert_eq!(m.generation(), "CSME 16.1");
        assert_eq!(m.sku.as_deref(), Some("COR"));
        assert_eq!(m.platform.as_deref(), Some("LP"));
        assert_eq!(m.date.as_deref(), Some("2022-05-17"));
        assert_eq!(m.size_bytes, 0x280);
        assert_eq!(m.svn, 7);
        assert!(m.pv_bit);
        assert_eq!(m.display_version(), "16.1.30.2264_COR_LP_A_PRD_EXTR-N");
        assert_eq!(m.offset, 0x100);
    }

    #[test]
    fn parses_csme18_con_h_without_long_token() {
        let mut d = manifest_bytes(0x1C, 18, 0, 5, 1234, 3);
        // Nearby tokens only (no full version string): _CON_ and _H_ hits.
        let near = b"__CON__H__";
        d[0x200..0x200 + near.len()].copy_from_slice(near);
        let m = parse_file(&d).expect("manifest");
        assert_eq!(m.generation(), "CSME 18");
        assert_eq!(m.sku.as_deref(), Some("CON"));
        assert_eq!(m.platform.as_deref(), Some("H"));
        assert_eq!(m.display_version(), "18.0.5.1234_CON_H");
    }

    #[test]
    fn ignores_stray_signature_in_noise() {
        let mut d = vec![0xABu8; 0x800];
        d[0x100..0x104].copy_from_slice(b"$MN2");
        // No valid HeaderVersion/VEN_ID and no plausible version fields.
        assert!(parse_file(&d).is_none());
    }

    #[test]
    fn guidance_is_generation_aware() {
        let v16 = service_guidance(Some(16), "16.1.30.2264_COR_LP_A", true);
        assert!(v16.iter().any(|s| s.contains("CSME 16")));
        assert!(v16.iter().any(|s| s.contains("VPD")));
        assert!(v16.iter().any(|s| s.contains("Protected platform")));
        let v11 = service_guidance(Some(11), "11.8.50.3425", false);
        assert!(v11.iter().any(|s| s.contains("HAP")));
        assert_eq!(major_of("18.2.1.100_CON_H"), Some(18));
        assert_eq!(major_of("not a version"), None);
    }
}
