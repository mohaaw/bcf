//! Lock/protection DETECTION and per-vendor BIOS-info enrichment.
//!
//! Scope is strictly detection + plain-language guidance (Sprint L1/L3):
//! this module lists what is present in an image (password variable
//! *names*, persistence-module strings, enrollment indicators) and the
//! legitimate owner-recovery route for each. It never reads out secret
//! values, never generates codes, and never removes or bypasses any
//! lock, persistence module or enrollment. BCF's existing VSS
//! clear-by-variable-name on hardware the user owns remains the only
//! settings-reset path, and it lives in `vss.rs`, not here.

use crate::firmware::FirmwareImage;

/// One detected lock/protection item, in plain language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtectionFinding {
    pub title: String,
    /// Name/offset evidence only — never a secret value.
    pub evidence: String,
    pub explanation: String,
    pub recovery: String,
}

const OWNER_ROUTE: &str = "Legitimate route: prove ownership to the manufacturer \
(or use an authorised service partner) — they can clear/replace it after \
checking purchase records. On hardware you own, BCF's Tools screen can \
clear the named settings variable with clear-by-name.";

/// Variable names (VSS/NVAR) that indicate a stored password lock exists.
/// Presence by name only; data bytes are never read here.
fn password_variable_names(img: &FirmwareImage) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for e in crate::vss::variables(img) {
        let lower = e.name.to_ascii_lowercase();
        if (lower.contains("password") || lower.contains("supervisor")) && !names.contains(&e.name)
        {
            names.push(e.name);
        }
    }
    for e in crate::toolkit::find_nvar(img) {
        let lower = e.name.to_ascii_lowercase();
        if (lower.contains("password") || lower.contains("supervisor")) && !names.contains(&e.name)
        {
            names.push(e.name);
        }
    }
    names.sort();
    names
}

/// Detect lock/protection items in the image's strings and variables.
pub fn detect(img: &FirmwareImage) -> Vec<ProtectionFinding> {
    let mut out: Vec<ProtectionFinding> = Vec::new();
    // 1) Stored-password variable presence (names only).
    for name in password_variable_names(img) {
        out.push(ProtectionFinding {
            title: "Stored password variable present".to_string(),
            evidence: format!("variable \"{name}\" (name only; value not read)"),
            explanation:
                "A settings variable whose name marks it as a password store is present in this image. Its presence means the machine may ask for that password at boot or in Setup; the name alone does not reveal the password."
                    .to_string(),
            recovery: OWNER_ROUTE.to_string(),
        });
    }

    // String-marker detections over the already-extracted strings.
    let has = |needle: &str| -> Option<usize> {
        img.strings
            .iter()
            .find(|s| {
                s.text
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase())
            })
            .map(|s| s.offset)
    };
    let marker = |title: &str,
                  needles: &[&str],
                  what: &str,
                  explanation: &str,
                  recovery: String,
                  out: &mut Vec<ProtectionFinding>| {
        for n in needles {
            if let Some(off) = has(n) {
                out.push(ProtectionFinding {
                    title: title.to_string(),
                    evidence: format!("\"{}\" string at 0x{off:08X}", what),
                    explanation: explanation.to_string(),
                    recovery,
                });
                return;
            }
        }
    };

    marker(
        "Absolute / Computrace persistence strings",
        &["Computrace", "Absolute Persistence", "absolute-corp"],
        "Computrace",
        "Strings for Absolute's persistence agent were found. This agent is designed to survive reinstallation and can locate a lost machine; it is a theft-recovery mechanism, not a password lock.",
        "Legitimate route: if this is your machine, the agent is normally managed through the owner's Absolute account. BCF detects and reports it; it does not remove persistence agents.".to_string(),
        &mut out,
    );
    marker(
        "HP SWAT-related strings",
        &["HP SWAT", "SWAT."],
        "SWAT",
        "Strings related to HP's SWAT (Secure/Wipe-and-... service tooling on some business platforms) were found. Presence of the strings means the platform may carry HP service-tool support; it does not by itself mean the machine is locked to you.",
        "Legitimate route: HP service tooling is for authorised technicians with proof of ownership. BCF reports the strings and changes nothing.".to_string(),
        &mut out,
    );
    marker(
        "Chromebook enrollment indicators",
        &["crossystem", "forced re-enrollment", "grapevine", "enrollment"],
        "crossystem/enrollment",
        "ChromeOS enrollment/verified-boot indicators were found (crossystem/VPD-family strings). A device enrolled by a school or employer stays enrolled until the organisation releases it — firmware edits do not unenroll a device.",
        "Legitimate route: ask the organisation that enrolled the device to deprovision it in their admin console. BCF detects and explains; it does not unenroll devices or bypass verified boot.".to_string(),
        &mut out,
    );
    marker(
        "Apple Activation Lock-related strings",
        &["Activation Lock", "activationlockd", "ActivationLock"],
        "Activation Lock",
        "Apple activation-lock-related strings were found in firmware variables/strings. Activation Lock is tied to the owner's Apple Account and the machine's serial in Apple's activation servers.",
        "Legitimate route: the owner signs in with their Apple Account, or Apple Support can remove Activation Lock after proof of purchase. BCF only detects and reports these strings.".to_string(),
        &mut out,
    );
    out
}

/// Structured per-vendor BIOS-info rows for the Overview screen (Sprint
/// L1, display only): vendor, the version evidence found, and where it
/// was found. Rows appear only when the underlying evidence exists.
pub fn vendor_info_rows(img: &FirmwareImage) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = Vec::new();
    let string_at = |needle: &str| -> Option<(usize, String)> {
        img.strings
            .iter()
            .find(|s| {
                s.text
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase())
            })
            .map(|s| (s.offset, s.text.clone()))
    };

    if let Some((fam, ver)) = crate::toolkit::hp_bios_info(&img.data) {
        rows.push((
            "HP BIOS family / version".to_string(),
            format!("BID family {fam}, version {ver} (XXX_MMmm-style name in image)"),
        ));
    }
    if let Some((off, _)) = string_at("BID#") {
        rows.push((
            "HP BID marker".to_string(),
            format!("BID# string at 0x{off:08X}"),
        ));
    }
    if img.data.windows(4).any(|w| w == [0x02, 0x02, 0x70, 0x02]) {
        let at = img
            .data
            .windows(4)
            .position(|w| w == [0x02, 0x02, 0x70, 0x02])
            .unwrap_or(0);
        rows.push((
            "Dell HDR BIOS blob".to_string(),
            format!("HDR signature (02 02 70 02) at 0x{at:08X}"),
        ));
    }
    let file_name = img.display_name().to_ascii_lowercase();
    if file_name.contains(".rcv") || file_name.contains("bios_img") {
        rows.push((
            "Dell recovery image".to_string(),
            "file name looks like a Dell BIOS_IMG.rcv recovery image".to_string(),
        ));
    }
    if let Some((off, text)) = string_at("machine type") {
        rows.push((
            "Lenovo machine-type string".to_string(),
            format!("\"{}\" at 0x{off:08X}", truncate(&text, 80)),
        ));
    }
    if let Some((off, text)) = string_at("thinkpad") {
        rows.push((
            "Lenovo family string".to_string(),
            format!("\"{}\" at 0x{off:08X}", truncate(&text, 80)),
        ));
    }
    if let Some((off, text)) = string_at("asus") {
        rows.push((
            "ASUS board string".to_string(),
            format!("\"{}\" at 0x{off:08X}", truncate(&text, 80)),
        ));
    }
    if let Some(v) = &img.version {
        rows.push(("Version hint".to_string(), v.clone()));
    }
    rows
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max).collect();
        format!("{cut}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn image_with(data: Vec<u8>) -> FirmwareImage {
        crate::firmware::analyze(Path::new("sample.bin"), data)
    }

    #[test]
    fn detects_persistence_and_enrollment_strings() {
        let mut d = vec![0u8; 0x8000];
        let s1 = b"Absolute Computrace";
        d[0x100..0x100 + s1.len()].copy_from_slice(s1);
        let s2 = b"crossystem";
        d[0x400..0x400 + s2.len()].copy_from_slice(s2);
        let img = image_with(d);
        let findings = detect(&img);
        assert!(
            findings.iter().any(|f| f.title.contains("Computrace")),
            "{findings:?}"
        );
        assert!(
            findings.iter().any(|f| f.title.contains("Chromebook")),
            "{findings:?}"
        );
        // Guidance must name the legitimate route, never a bypass.
        for f in &findings {
            assert!(f.recovery.contains("Legitimate route"), "{}", f.recovery);
            assert!(!f.recovery.to_ascii_lowercase().contains("master password"));
        }
    }

    #[test]
    fn clean_image_has_no_findings_or_vendor_rows() {
        let img = image_with(vec![0xFFu8; 0x4000]);
        assert!(detect(&img).is_empty());
        assert!(vendor_info_rows(&img).is_empty());
    }

    #[test]
    fn hp_bid_row_comes_from_filename_pattern() {
        let mut d = vec![0u8; 0x8000];
        let name = b"87A1_0115.bin";
        d[0x100..0x100 + name.len()].copy_from_slice(name);
        let img = image_with(d);
        let rows = vendor_info_rows(&img);
        assert!(
            rows.iter()
                .any(|(k, v)| k.contains("HP") && v.contains("87A1")),
            "{rows:?}"
        );
    }

    #[test]
    fn truncated_inputs_do_not_panic() {
        let img = image_with(vec![0x41]);
        assert!(detect(&img).is_empty());
        let img2 = image_with(Vec::new());
        assert!(detect(&img2).is_empty());
        assert!(vendor_info_rows(&img2).is_empty());
    }
}
