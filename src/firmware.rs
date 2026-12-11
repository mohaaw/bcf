//! Firmware analysis engine: image detection, Intel flash descriptor regions,
//! UEFI firmware volumes, checksums and image comparison.
//!
//! Everything here is read-only and operates on bytes the user opened.

use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    IntelDescriptor,
    Uefi,
    UefiCapsule,
    LegacyAmi,
    AppleEfi,
    Amd,
    Coreboot,
    Empty,
    Unknown,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Platform::IntelDescriptor => "Intel flash descriptor image",
            Platform::Uefi => "UEFI firmware image",
            Platform::UefiCapsule => "UEFI capsule",
            Platform::LegacyAmi => "Legacy AMI firmware",
            Platform::AppleEfi => "Apple EFI firmware",
            Platform::Amd => "AMD firmware image",
            Platform::Coreboot => "Coreboot firmware image",
            Platform::Empty => "Empty / erased chip",
            Platform::Unknown => "Unrecognised image",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Platform::IntelDescriptor => "Intel descriptor",
            Platform::Uefi => "UEFI",
            Platform::UefiCapsule => "Capsule",
            Platform::LegacyAmi => "Legacy AMI",
            Platform::AppleEfi => "Apple EFI",
            Platform::Amd => "AMD",
            Platform::Coreboot => "Coreboot",
            Platform::Empty => "Erased",
            Platform::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Region {
    pub index: u8,
    pub name: String,
    pub start: usize,
    pub end: usize,
}

impl Region {
    pub fn size(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn file_name(&self) -> String {
        format!("region_{}_{}.bin", self.index, slug(&self.name))
    }
}

#[derive(Clone, Debug)]
pub struct Descriptor {
    pub component_bytes: Option<u64>,
    pub regions: Vec<Region>,
}

#[derive(Clone, Debug)]
pub struct FoundString {
    pub offset: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Checksums {
    pub sum8: u8,
    pub sum16: u16,
    pub sha256: [u8; 32],
}

impl Checksums {
    pub fn sha256_hex(&self) -> String {
        self.sha256.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Parser facts for one FFS file. Some fields (type/state/checksum) are
/// recorded for completeness and future volume-detail views.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct FfsFile {
    pub offset: usize,
    pub size: usize,
    pub ftype: u8,
    pub type_name: &'static str,
    pub guid: String,
    pub state: u8,
    pub checksum_ok: bool,
    pub name_hint: Option<String>,
    /// True when the file was found inside a compressed section; its offset is
    /// then relative to the expanded data, not to the file on disk.
    pub compressed: bool,
}

#[derive(Clone, Debug)]
pub struct FirmwareVolume {
    pub offset: usize,
    pub size: usize,
    pub header_size: usize,
    pub checksum_ok: bool,
    pub files: Vec<FfsFile>,
    /// Nesting depth found by the scanner (recorded for completeness).
    #[allow(dead_code)]
    pub depth: u8,
    /// True when the volume was found inside a compressed section.
    pub compressed: bool,
}

/// One Intel microcode update patch found in an image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Microcode {
    pub revision: u32,
    pub date: u32,
    pub signature: u32,
}

impl Microcode {
    pub fn date_text(&self) -> String {
        format!("{:08X}", self.date)
    }
}

#[derive(Clone, Debug)]
pub struct FirmwareImage {
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub platform: Platform,
    pub vendor: Option<String>,
    pub family: Option<String>,
    pub version: Option<String>,
    /// The company that wrote the firmware code itself (AMI, Insyde, Phoenix…).
    pub bios_vendor: Option<String>,
    /// Management Engine / TXE firmware version, when an Intel ME region exists.
    pub me_version: Option<String>,
    /// One-line CSME manifest summary (`$MN2`), when one was decoded.
    pub cse_manifest: Option<String>,
    /// Protection labels found in the image (Sure Start, Boot Guard, …).
    pub protections: Vec<String>,
    /// Intel microcode updates found in the image.
    pub microcodes: Vec<Microcode>,
    pub descriptor: Option<Descriptor>,
    pub regions: Vec<Region>,
    pub volumes: Vec<FirmwareVolume>,
    pub strings: Vec<FoundString>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    pub checksums: Checksums,
    pub capsule: Option<(usize, usize)>,
    /// First scanned range (recorded for report/debug completeness).
    #[allow(dead_code)]
    pub analyzed_start: usize,
    #[allow(dead_code)]
    pub analyzed_end: usize,
}

impl FirmwareImage {
    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn file_count(&self) -> usize {
        self.volumes.iter().map(|v| v.files.len()).sum()
    }

    pub fn region_at(&self, offset: usize) -> Option<&Region> {
        self.regions
            .iter()
            .find(|r| offset >= r.start && offset < r.end)
    }

    pub fn volume_at(&self, offset: usize) -> Option<&FirmwareVolume> {
        self.volumes
            .iter()
            .find(|v| offset >= v.offset && offset < v.offset + v.size)
    }

    pub fn file_at(&self, offset: usize) -> Option<&FfsFile> {
        self.volumes
            .iter()
            .flat_map(|v| v.files.iter())
            .find(|f| offset >= f.offset && offset < f.offset + f.size)
    }

    pub fn display_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "firmware.bin".to_string())
    }

    /// A short, human-readable identity line, e.g. "Lenovo · ThinkPad · UEFI".
    pub fn identity(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(v) = &self.vendor {
            parts.push(v.clone());
        }
        if let Some(f) = &self.family {
            if !parts.iter().any(|p| p == f) {
                parts.push(f.clone());
            }
        }
        if let Some(b) = &self.bios_vendor {
            if !parts.iter().any(|p| p == b) {
                parts.push(b.clone());
            }
        }
        parts.push(self.platform.short().to_string());
        parts.join(" · ")
    }
}

#[derive(Clone, Debug)]
pub struct DiffBlock {
    pub start: usize,
    pub len: usize,
    pub a: Vec<u8>,
    pub b: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct DiffResult {
    pub changed: usize,
    pub blocks: Vec<DiffBlock>,
    pub total_blocks: usize,
}

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

pub fn analyze(path: &Path, data: Vec<u8>) -> FirmwareImage {
    let checksums = checksums(&data);
    let mut warnings = Vec::new();
    let mut notes = Vec::new();

    let empty =
        !data.is_empty() && (data.iter().all(|b| *b == 0xFF) || data.iter().all(|b| *b == 0x00));
    if data.is_empty() {
        warnings.push("The file is empty.".to_string());
    } else if empty {
        warnings.push(
            "Every byte is 0x00 or 0xFF. This looks like a blank or erased chip read.".to_string(),
        );
    }
    if data.len() < 1024 {
        warnings.push(
            "The image is smaller than one flash sector (4 KiB). It may not be a full chip dump."
                .to_string(),
        );
    }
    if data.len() >= 2 && &data[0..2] == b"MZ" {
        warnings.push("This is a Windows executable (an OEM update utility), not a raw firmware image. Extract the payload first.".to_string());
    } else if data.len() >= 4 && (&data[0..2] == b"PK" || &data[0..4] == b"Rar!") {
        warnings.push("This is a compressed archive, not a raw firmware image. Unpack it and open the .bin/.rom inside.".to_string());
    }

    let descriptor = Descriptor::parse(&data, &mut warnings);
    let scanned = scan_strings(&data);
    let strings = scanned.strings;
    let vendor = scanned.vendor;
    let family = scanned.family;
    let version = scanned.version;
    let bios_vendor = scanned.bios_vendor;

    let capsule = detect_capsule(&data);
    let mut volumes = Vec::new();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    if let Some(d) = &descriptor {
        for r in &d.regions {
            if r.size() > 0 {
                ranges.push((r.start, r.end));
            }
        }
    }
    if let Some((start, len)) = capsule {
        ranges.push((start, (start + len).min(data.len())));
    }
    // Always scan the whole file as well. Images without a descriptor, vendor
    // containers and multi-chip dumps hide firmware volumes outside the BIOS
    // region, and the parser is strict enough that false positives are rare.
    ranges.push((0, data.len()));
    for &(s, e) in &ranges {
        if s < e && s < data.len() {
            let end = e.min(data.len());
            scan_volumes(&data, s, end, 0, &mut volumes, &mut warnings, false);
        }
    }
    volumes.sort_by_key(|v| (v.offset, v.size, v.compressed));
    volumes
        .dedup_by(|a, b| a.offset == b.offset && a.size == b.size && a.compressed == b.compressed);

    let amd = detect_amd(&data);
    let coreboot = has_coreboot(bios_vendor.as_deref());

    let platform = if empty {
        Platform::Empty
    } else if descriptor.is_some() {
        Platform::IntelDescriptor
    } else if bios_vendor.as_deref() == Some("Apple EFI") || vendor.as_deref() == Some("Apple") {
        Platform::AppleEfi
    } else if !volumes.is_empty() {
        Platform::Uefi
    } else if capsule.is_some() {
        Platform::UefiCapsule
    } else if coreboot {
        Platform::Coreboot
    } else if amd.is_some() {
        Platform::Amd
    } else if bios_vendor
        .as_deref()
        .map(|b| b.starts_with("AMI"))
        .unwrap_or(false)
    {
        Platform::LegacyAmi
    } else {
        Platform::Unknown
    };

    // CSME manifest first: structured version/date/SKU/platform from the
    // `$MN2` header beats every text heuristic.
    let cse = descriptor
        .as_ref()
        .and_then(|d| d.regions.iter().find(|r| r.index == 2))
        .and_then(|r| {
            let start = r.start.min(data.len());
            let end = r.end.min(data.len());
            crate::cse::parse(&data[start..end], start)
        })
        .or_else(|| crate::cse::parse_file(&data));
    let cse_manifest = cse.as_ref().map(|m| m.summary());
    let me_version = cse.as_ref().map(|m| m.display_version()).or_else(|| {
        descriptor
            .as_ref()
            .and_then(|d| d.regions.iter().find(|r| r.index == 2))
            .and_then(|r| {
                let start = r.start.min(data.len());
                let end = r.end.min(data.len());
                find_me_version(&data[start..end])
            })
    });
    let microcodes = scan_microcodes(&data);

    if let Some(b) = &bios_vendor {
        notes.push(format!("Firmware code looks like {b}."));
    }
    if let Some(d) = &descriptor {
        if let Some(cb) = d.component_bytes {
            notes.push(format!(
                "Flash descriptor component total: {}.",
                format_size(cb as usize)
            ));
        }
    }
    if let Some(v) = &me_version {
        notes.push(format!("Management Engine / TXE firmware version: {v}."));
    }
    if let Some(s) = &cse_manifest {
        notes.push(format!("CSME manifest decoded: {s}."));
    }

    // Protection detection: string markers first, then the FIT table.
    let mut protections = scan_protections(&data, &strings);
    let descriptor_regions: Vec<Region> = descriptor
        .as_ref()
        .map(|d| d.regions.clone())
        .unwrap_or_default();
    if let Some(fit) = crate::fit::parse(&data, &descriptor_regions) {
        for label in crate::fit::entry_protections(&fit.entries) {
            if !protections.contains(&label) {
                protections.push(label);
            }
        }
        let types: Vec<String> = fit
            .entries
            .iter()
            .filter(|e| e.index > 0)
            .map(|e| format!("0x{:02X} {}", e.etype, e.name))
            .collect();
        notes.push(format!(
            "FIT table at 0x{:08X} with {} entries{} — what the hardware checks at reset: {}.",
            fit.offset,
            fit.entries.len(),
            if types.is_empty() {
                String::new()
            } else {
                format!(" ({})", types.join(", "))
            },
            if protections.is_empty() {
                "no Boot Guard manifests".to_string()
            } else {
                protections.join(", ")
            }
        ));
        for n in &fit.descriptor_notes {
            notes.push(n.clone());
        }
    }
    if crate::pfat::contains_pfat(&data) && !protections.iter().any(|p| p.contains("PFAT")) {
        protections.push("AMI BIOS Guard (PFAT)".to_string());
    }
    if !protections.is_empty() {
        let shown: Vec<&str> = protections.iter().take(4).map(|s| s.as_str()).collect();
        warnings.push(format!(
            "Protected platform: this image appears to come from a protected platform ({}): edits may be rejected or automatically reverted. Keep your verified backup.",
            shown.join(" / ")
        ));
    }
    if !microcodes.is_empty() {
        let latest = microcodes
            .iter()
            .map(|m| m.date)
            .max()
            .map(|d| format!("{d:08X}"))
            .unwrap_or_default();
        notes.push(format!(
            "{} Intel microcode update(s) found; newest dated {latest}.",
            microcodes.len()
        ));
    }
    if let Some(reason) = &amd {
        notes.push(format!("AMD firmware structure detected ({reason})."));
    }
    if coreboot {
        notes.push(
            "Coreboot markers found. Coreboot images use a CBFS container rather than UEFI volumes."
                .to_string(),
        );
    }
    let expanded = volumes.iter().filter(|v| v.compressed).count();
    if expanded > 0 {
        notes.push(format!(
            "{expanded} firmware volume(s) were found inside compressed sections and expanded in memory."
        ));
    }

    if descriptor.is_none() && platform != Platform::Unknown && !empty {
        notes.push(
            "No Intel flash descriptor signature was found; regions cannot be mapped.".to_string(),
        );
    }
    if let Some((start, len)) = capsule {
        notes.push(format!(
            "UEFI capsule detected — payload starts at 0x{start:X} and is {} long.",
            format_size(len)
        ));
    }
    if !volumes.is_empty() {
        notes.push(format!(
            "{} firmware volume(s), {} file(s) parsed.",
            volumes.len(),
            volumes.iter().map(|v| v.files.len()).sum::<usize>()
        ));
    } else if platform == Platform::IntelDescriptor {
        notes.push("The BIOS region contains no readable firmware volumes. Newer images often compress or encrypt the BIOS region.".to_string());
    }
    if descriptor.is_none() && platform == Platform::Unknown && !empty {
        warnings.push("No Intel descriptor or UEFI volume was found. This may be a partial dump, a vendor container, or an encrypted image.".to_string());
    }
    if !data.len().is_power_of_two() {
        notes.push(
            "The file size is not a power of two; it may be trimmed or include extra data."
                .to_string(),
        );
    }

    let (analyzed_start, analyzed_end) = ranges.first().copied().unwrap_or((0, data.len()));

    FirmwareImage {
        path: path.to_path_buf(),
        data,
        platform,
        vendor,
        family,
        version,
        bios_vendor,
        me_version,
        cse_manifest,
        protections,
        microcodes,
        descriptor,
        regions: Vec::new(),
        volumes,
        strings,
        warnings,
        notes,
        checksums,
        capsule,
        analyzed_start,
        analyzed_end,
    }
    .with_regions()
}

impl FirmwareImage {
    fn with_regions(mut self) -> Self {
        if let Some(d) = &self.descriptor {
            self.regions = d.regions.clone();
        }
        self
    }
}

impl Descriptor {
    fn parse(data: &[u8], warnings: &mut Vec<String>) -> Option<Descriptor> {
        if data.len() < 0x40 {
            return None;
        }
        let sig = rd_u32(data, 0x10)?;
        // Intel descriptor signature 0x0FF0A55A, stored little-endian.
        if sig != 0x0FF0_A55A {
            // Some images place the signature at 0x14 after an extra header.
            let alt = rd_u32(data, 0x14).unwrap_or(0);
            if alt != 0x0FF0_A55A {
                return None;
            }
        }
        let flmap0 = rd_u32(data, 0x30)?;
        let frba = ((flmap0 & 0xFF) << 4) as usize;
        let fcba = (((flmap0 >> 16) & 0xFF) << 4) as usize;
        let nc = ((flmap0 >> 8) & 0x03) as usize;
        if frba == 0 || frba + 4 > data.len() {
            warnings.push("The descriptor region table points outside the image.".to_string());
            return None;
        }

        let mut regions = Vec::new();
        for i in 0..=11u8 {
            let at = frba + (i as usize) * 4;
            let Some(val) = rd_u32(data, at) else { break };
            let base = (val & 0x7FFF) as usize;
            let limit = ((val >> 16) & 0x7FFF) as usize;
            let present = i == 0 || (limit >= base && (base > 0 || limit > 0));
            if !present {
                continue;
            }
            let start = base * 0x1000;
            let mut end = (limit + 1) * 0x1000;
            if start >= data.len() {
                warnings.push(format!(
                    "Region {} ({}) starts past the end of the image and was ignored.",
                    i,
                    region_name(i)
                ));
                continue;
            }
            if end > data.len() {
                warnings.push(format!(
                    "Region {} ({}) extends past the image; it was clipped.",
                    i,
                    region_name(i)
                ));
                end = data.len();
            }
            if end <= start {
                continue;
            }
            regions.push(Region {
                index: i,
                name: region_name(i).to_string(),
                start,
                end,
            });
        }

        // Overlap check (descriptor region 0 legitimately starts at 0).
        for a in 0..regions.len() {
            for b in (a + 1)..regions.len() {
                let (r1, r2) = (&regions[a], &regions[b]);
                if r1.start < r2.end && r2.start < r1.end {
                    warnings.push(format!(
                        "Regions {} and {} overlap — the descriptor may be damaged.",
                        r1.name, r2.name
                    ));
                }
            }
        }

        let component_bytes = if fcba + 4 <= data.len() {
            let flcomp = rd_u32(data, fcba).unwrap_or(0);
            let d1 = density_bytes((flcomp & 0x0F) as u8);
            let d2 = density_bytes(((flcomp >> 4) & 0x0F) as u8);
            Some(match (d1, nc) {
                (Some(a), 0) => a,
                (Some(a), _) => a + d2.unwrap_or(0),
                _ => 0,
            })
            .filter(|b| *b > 0)
        } else {
            None
        };

        Some(Descriptor {
            component_bytes,
            regions,
        })
    }
}

fn density_bytes(code: u8) -> Option<u64> {
    let kb: u64 = match code {
        0 => 512,
        1 => 1024,
        2 => 2048,
        3 => 4096,
        4 => 8192,
        5 => 16384,
        6 => 32768,
        7 => 65536,
        _ => return None,
    };
    Some(kb * 1024)
}

/// Parse the region table of a descriptor image without doing the full analysis.
/// Returns an empty list when the bytes do not start with a valid descriptor.
pub fn region_map(data: &[u8]) -> Vec<Region> {
    let mut warnings = Vec::new();
    match Descriptor::parse(data, &mut warnings) {
        Some(d) => d.regions,
        None => Vec::new(),
    }
}

pub fn region_name(index: u8) -> &'static str {
    match index {
        0 => "Descriptor",
        1 => "BIOS",
        2 => "ME / TXE",
        3 => "GbE",
        4 => "Platform data",
        5 => "Device expansion 1",
        6 => "Secondary BIOS",
        7 => "Embedded controller",
        8 => "Device expansion 2",
        9 => "IE",
        10 => "10 GbE",
        11 => "PTT",
        _ => "Reserved",
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut last_us = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_us = false;
        } else if !last_us {
            out.push('_');
            last_us = true;
        }
    }
    out.trim_matches('_').to_string()
}

// ---------------------------------------------------------------------------
// Capsule + volumes
// ---------------------------------------------------------------------------

fn detect_capsule(data: &[u8]) -> Option<(usize, usize)> {
    if data.len() < 0x1C {
        return None;
    }
    let header = rd_u32(data, 0x10)? as usize;
    let image = rd_u32(data, 0x18)? as usize;
    if header < 0x1C || header >= data.len() || image == 0 {
        return None;
    }
    let end = header.checked_add(image)?;
    if end > data.len() {
        return None;
    }
    // The capsule GUID should look like a GUID, not erased flash.
    if data[0..16].iter().all(|b| *b == 0xFF || *b == 0x00) {
        return None;
    }
    // Require a firmware volume somewhere in the payload, or a plausible payload
    // larger than its header. This keeps random data from looking like a capsule.
    let payload = &data[header..end];
    let has_fv = payload.windows(4).any(|w| w == b"_FVH");
    if has_fv || (image > 0x1000 && header >= 0x1C) {
        Some((header, image))
    } else {
        None
    }
}

fn scan_volumes(
    data: &[u8],
    start: usize,
    end: usize,
    depth: u8,
    out: &mut Vec<FirmwareVolume>,
    warnings: &mut Vec<String>,
    compressed: bool,
) {
    if depth > 6 || start >= end || end > data.len() {
        return;
    }
    let mut pos = start;
    while pos + 0x38 <= end {
        // FV signature lives at header offset 0x28.
        if data.get(pos + 0x28..pos + 0x2C) != Some(b"_FVH") {
            pos += 8;
            continue;
        }
        let Some(fv_len) = rd_u64(data, pos + 0x20) else {
            pos += 8;
            continue;
        };
        let fv_len = fv_len as usize;
        let header_size = rd_u16(data, pos + 0x30).unwrap_or(0) as usize;
        let plausible = fv_len >= 0x48
            && fv_len <= end - pos
            && header_size >= 0x38
            && header_size <= fv_len
            && header_size % 8 == 0;
        if !plausible {
            pos += 8;
            continue;
        }

        let checksum_ok = fv_checksum_ok(data, pos, header_size);
        if !checksum_ok {
            warnings.push(format!(
                "Firmware volume at 0x{pos:X} has an invalid header checksum."
            ));
        }
        let mut files = Vec::new();
        let mut fpos = pos + header_size;
        let fv_end = pos + fv_len;
        while fpos + 24 <= fv_end {
            if data[fpos..fpos + 24].iter().all(|b| *b == 0xFF) {
                break;
            }
            let ftype = data[fpos + 18];
            let attrs = data[fpos + 19];
            let mut fsize = u24(data, fpos + 20) as usize;
            let mut hdr_len = 24;
            if attrs & 0x01 != 0 {
                if fpos + 32 > fv_end {
                    break;
                }
                fsize = rd_u64(data, fpos + 24).unwrap_or(0) as usize;
                hdr_len = 32;
            }
            if fsize < hdr_len || fpos + fsize > fv_end {
                break;
            }
            let state = data[fpos + 23];
            let guid = format_guid(&data[fpos..fpos + 16]);
            let checksum_ok = data[fpos..fpos + hdr_len]
                .iter()
                .fold(0u8, |a, b| a.wrapping_add(*b))
                == 0;
            let name_hint =
                hint_name(&data[fpos + hdr_len..(fpos + fsize).min(fpos + hdr_len + 256)]);
            files.push(FfsFile {
                offset: fpos,
                size: fsize,
                ftype,
                type_name: ffs_type_name(ftype),
                guid,
                state,
                checksum_ok,
                name_hint,
                compressed,
            });
            // Recurse into nested firmware volume images.
            if ftype == 0x0B {
                scan_volumes(
                    data,
                    fpos + hdr_len,
                    fpos + fsize,
                    depth + 1,
                    out,
                    warnings,
                    compressed,
                );
            }
            // Look inside the sections too: raw volume images and compressed
            // sections hide most of a real AMI/Insyde/Phoenix BIOS.
            scan_sections(
                data,
                fpos + hdr_len,
                fpos + fsize,
                compressed,
                depth + 1,
                out,
                warnings,
            );
            let next = (fpos + fsize + 7) & !7;
            if next <= fpos {
                break;
            }
            fpos = next;
        }

        out.push(FirmwareVolume {
            offset: pos,
            size: fv_len,
            header_size,
            checksum_ok,
            files,
            depth,
            compressed,
        });
        pos += fv_len;
        pos = (pos + 7) & !7;
    }
}

fn fv_checksum_ok(data: &[u8], pos: usize, header_size: usize) -> bool {
    if pos + header_size > data.len() || header_size % 2 != 0 {
        return false;
    }
    let mut sum: u16 = 0;
    let mut i = 0;
    while i + 1 < header_size {
        sum = sum.wrapping_add(rd_u16(data, pos + i).unwrap_or(0));
        i += 2;
    }
    sum == 0
}

// ---------------------------------------------------------------------------
// FFS sections: nested volume images, raw sections and compressed data
// ---------------------------------------------------------------------------

const EFI_SECTION_COMPRESSION: u8 = 0x01;
const EFI_SECTION_GUID_DEFINED: u8 = 0x02;
const EFI_SECTION_FIRMWARE_VOLUME_IMAGE: u8 = 0x17;
const EFI_SECTION_RAW: u8 = 0x19;

/// Walk the section stream of one FFS file. Compressed sections are expanded
/// when the format is one this app can decode, so files hidden inside a real
/// BIOS are still listed.
fn scan_sections(
    data: &[u8],
    start: usize,
    end: usize,
    compressed: bool,
    depth: u8,
    out: &mut Vec<FirmwareVolume>,
    warnings: &mut Vec<String>,
) {
    if depth > 8 || start >= end || end > data.len() {
        return;
    }
    let mut pos = start;
    while pos + 4 <= end {
        let size = u24(data, pos) as usize;
        let stype = data[pos + 3];
        if size < 4 || pos + size > end || pos + size > data.len() {
            break;
        }
        match stype {
            EFI_SECTION_COMPRESSION => {
                if size >= 8 {
                    let expanded_len = u24(data, pos + 4) as usize;
                    let ctype = data[pos + 7];
                    match ctype {
                        0 => scan_sections(
                            data,
                            pos + 8,
                            pos + size,
                            compressed,
                            depth + 1,
                            out,
                            warnings,
                        ),
                        2 => match lzma_expand(&data[pos + 8..pos + size], expanded_len) {
                            Some(expanded) => scan_volumes(
                                &expanded,
                                0,
                                expanded.len(),
                                depth + 1,
                                out,
                                warnings,
                                true,
                            ),
                            None => warnings.push(format!(
                                "A compressed section at 0x{pos:X} could not be opened."
                            )),
                        },
                        other => warnings.push(format!(
                            "A section at 0x{pos:X} uses compression type {other}, which this app does not open yet."
                        )),
                    }
                }
            }
            EFI_SECTION_GUID_DEFINED => {
                if size >= 8 {
                    let header = rd_u16(data, pos + 4).unwrap_or(0) as usize;
                    if header >= 4 && header < size {
                        scan_sections(
                            data,
                            pos + header,
                            pos + size,
                            compressed,
                            depth + 1,
                            out,
                            warnings,
                        );
                    }
                }
            }
            EFI_SECTION_FIRMWARE_VOLUME_IMAGE | EFI_SECTION_RAW => {
                scan_volumes(
                    data,
                    pos + 4,
                    pos + size,
                    depth + 1,
                    out,
                    warnings,
                    compressed,
                );
            }
            _ => {}
        }
        let next = (pos + size + 3) & !3;
        if next <= pos {
            break;
        }
        pos = next;
    }
}

// ---------------------------------------------------------------------------
// LZMA decoder (the compression used by AMI, Insyde and Phoenix volumes)
// ---------------------------------------------------------------------------

const LZMA_NUM_STATES: usize = 12;
const LZMA_POS_BITS_MAX: usize = 4;
const LZMA_LEN_TO_POS_STATES: usize = 4;
const LZMA_END_POS_MODEL_INDEX: usize = 14;
const LZMA_FULL_DISTANCES: usize = 1 << (LZMA_END_POS_MODEL_INDEX >> 1);
const LZMA_ALIGN_BITS: u32 = 4;
const LZMA_MATCH_MIN_LEN: u32 = 2;
const LZMA_MAX_OUTPUT: usize = 64 * 1024 * 1024;

/// Expand a UEFI LZMA section: 1 property byte, 8 bytes of uncompressed size
/// (little-endian), then the raw LZMA stream.
pub fn lzma_expand(payload: &[u8], expected: usize) -> Option<Vec<u8>> {
    if payload.len() < 14 || expected == 0 || expected > LZMA_MAX_OUTPUT {
        return None;
    }
    let props = payload[0];
    let declared = u64::from_le_bytes(payload[1..9].try_into().ok()?);
    let size = if declared as usize == expected {
        expected
    } else if declared > 0 && declared as usize <= LZMA_MAX_OUTPUT {
        declared as usize
    } else {
        expected
    };
    lzma_decode(props, size, &payload[9..])
}

/// Decode a raw LZMA1 stream (no header) with a known properties byte and
/// output size. Used by the PBZX decoder for LZMA/LZMA2 chunk payloads.
#[allow(dead_code)] // the PBZX path uses the dictionary variant below
pub fn lzma1_decode(props: u8, out_size: usize, data: &[u8]) -> Option<Vec<u8>> {
    lzma_decode(props, out_size, data)
}

/// Decode a classic `.lzma` "alone" stream: 1 property byte, 4 dictionary-size
/// bytes, 8 bytes of uncompressed size (little-endian, or all-ones for
/// unknown), then the raw stream. `expected` is used when the header size is
/// unknown or zero. Returns None on any inconsistency; never panics.
pub fn lzma_alone_decode(payload: &[u8], expected: usize) -> Option<Vec<u8>> {
    if payload.len() < 13 {
        return None;
    }
    let declared = u64::from_le_bytes(payload[5..13].try_into().ok()?);
    let size = if declared > 0 && declared != u64::MAX && (declared as usize) <= LZMA_MAX_OUTPUT {
        declared as usize
    } else {
        expected
    };
    if size == 0 || size > LZMA_MAX_OUTPUT {
        return None;
    }
    lzma_decode(payload[0], size, &payload[13..])
}

struct RangeDecoder<'a> {
    data: &'a [u8],
    pos: usize,
    range: u32,
    code: u32,
}

impl<'a> RangeDecoder<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        if data.len() < 5 || data[0] != 0 {
            return None;
        }
        Some(Self {
            data,
            pos: 5,
            range: 0xFFFF_FFFF,
            code: u32::from_be_bytes([data[1], data[2], data[3], data[4]]),
        })
    }

    fn normalize(&mut self) {
        if self.range < 0x0100_0000 {
            self.range <<= 8;
            let b = self.data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.code = (self.code << 8) | b as u32;
        }
    }

    fn bit(&mut self, prob: &mut u16) -> u32 {
        let bound = (self.range >> 11) * (*prob as u32);
        let bit;
        if self.code < bound {
            self.range = bound;
            *prob += (2048 - *prob) >> 5;
            bit = 0;
        } else {
            self.range -= bound;
            self.code -= bound;
            *prob -= *prob >> 5;
            bit = 1;
        }
        self.normalize();
        bit
    }

    fn direct_bits(&mut self, count: u32) -> u32 {
        let mut result = 0;
        for _ in 0..count {
            self.range >>= 1;
            let mut bit = 0;
            if self.code >= self.range {
                self.code -= self.range;
                bit = 1;
            }
            result = (result << 1) | bit;
            self.normalize();
        }
        result
    }
}

fn bit_tree(probs: &mut [u16], bits: u32, rc: &mut RangeDecoder<'_>) -> u32 {
    let mut m = 1usize;
    for _ in 0..bits {
        m = (m << 1) | rc.bit(&mut probs[m]) as usize;
    }
    (m - (1 << bits)) as u32
}

fn reverse_bit_tree(probs: &mut [u16], offset: usize, bits: u32, rc: &mut RangeDecoder<'_>) -> u32 {
    let mut m = 1usize;
    let mut symbol = 0u32;
    for i in 0..bits {
        let bit = rc.bit(&mut probs[offset + m]);
        m = (m << 1) | bit as usize;
        symbol |= bit << i;
    }
    symbol
}

struct LenDecoder {
    choice: u16,
    choice2: u16,
    low: [[u16; 8]; 16],
    mid: [[u16; 8]; 16],
    high: [u16; 256],
}

impl LenDecoder {
    fn new() -> Self {
        Self {
            choice: 0x400,
            choice2: 0x400,
            low: [[0x400; 8]; 16],
            mid: [[0x400; 8]; 16],
            high: [0x400; 256],
        }
    }

    fn decode(&mut self, pos_state: usize, rc: &mut RangeDecoder<'_>) -> u32 {
        if rc.bit(&mut self.choice) == 0 {
            bit_tree(&mut self.low[pos_state], 3, rc)
        } else if rc.bit(&mut self.choice2) == 0 {
            8 + bit_tree(&mut self.mid[pos_state], 3, rc)
        } else {
            16 + bit_tree(&mut self.high, 8, rc)
        }
    }
}

fn lzma_decode(props: u8, out_size: usize, data: &[u8]) -> Option<Vec<u8>> {
    lzma_decode_inner(props, out_size, data, &[])
}

/// LZMA1 decode where matches may reference a preceding dictionary (the
/// previous output). `out_size` is only this chunk's own output; the returned
/// vector contains just the new bytes. Position state counts from the start
/// of this chunk, matching LZMA2 state-reset chunks; with an empty dictionary
/// this is exactly a plain LZMA1 stream.
pub fn lzma1_decode_dict(props: u8, out_size: usize, data: &[u8], dict: &[u8]) -> Option<Vec<u8>> {
    lzma_decode_inner(props, out_size, data, dict)
}

fn lzma_decode_inner(props: u8, out_size: usize, data: &[u8], dict: &[u8]) -> Option<Vec<u8>> {
    let props = props as u32;
    if props >= 9 * 5 * 5 || out_size > LZMA_MAX_OUTPUT {
        return None;
    }
    let lc = (props % 9) as usize;
    let rest = props / 9;
    let lp = (rest % 5) as usize;
    let pb = (rest / 5) as usize;
    let pos_states = 1usize << pb;
    let literal_states = 0x300usize << (lc + lp);

    let mut rc = RangeDecoder::new(data)?;
    // History buffer: dictionary bytes first, then this chunk's output.
    // `made` counts only this chunk's bytes, which drives position state.
    let dict_len = dict.len().min(LZMA_MAX_OUTPUT);
    let mut out: Vec<u8> = Vec::with_capacity(dict_len + out_size.min(4 * 1024 * 1024));
    out.extend_from_slice(&dict[..dict_len]);
    let target = dict_len + out_size;
    let mut state = 0usize;
    let mut reps = [0u32; 4];
    let mut is_match = [0x400u16; LZMA_NUM_STATES * (1 << LZMA_POS_BITS_MAX)];
    let mut is_rep = [0x400u16; LZMA_NUM_STATES];
    let mut is_rep_g0 = [0x400u16; LZMA_NUM_STATES];
    let mut is_rep_g1 = [0x400u16; LZMA_NUM_STATES];
    let mut is_rep_g2 = [0x400u16; LZMA_NUM_STATES];
    let mut is_rep0_long = [0x400u16; LZMA_NUM_STATES * (1 << LZMA_POS_BITS_MAX)];
    let mut pos_slot: [[u16; 64]; LZMA_LEN_TO_POS_STATES] =
        [[0x400u16; 64]; LZMA_LEN_TO_POS_STATES];
    let mut pos_decoders = [0x400u16; LZMA_FULL_DISTANCES - LZMA_END_POS_MODEL_INDEX];
    let mut align = [0x400u16; 1 << LZMA_ALIGN_BITS];
    let mut len_decoder = LenDecoder::new();
    let mut rep_len_decoder = LenDecoder::new();
    let mut literal = vec![0x400u16; literal_states];
    let pos_mask = pos_states - 1;

    while out.len() < target {
        let made = out.len() - dict_len;
        let pos_state = made & pos_mask;
        if rc.bit(&mut is_match[state * (1 << LZMA_POS_BITS_MAX) + pos_state]) == 0 {
            // Literal byte.
            let prev = out.last().copied().unwrap_or(0) as usize;
            let lit_state = ((made & ((1 << lp) - 1)) << lc) + (prev >> (8 - lc));
            let base = 0x300 * lit_state;
            let mut symbol = 1usize;
            if state >= 7 {
                let mut match_byte =
                    *out.get(out.len().checked_sub(reps[0] as usize + 1)?)? as usize;
                loop {
                    let match_bit = (match_byte >> 7) & 1;
                    match_byte <<= 1;
                    let bit = rc.bit(&mut literal[base + ((1 + match_bit) << 8) + symbol]) as usize;
                    symbol = (symbol << 1) | bit;
                    if match_bit != bit || symbol >= 0x100 {
                        break;
                    }
                }
            }
            while symbol < 0x100 {
                symbol = (symbol << 1) | rc.bit(&mut literal[base + symbol]) as usize;
            }
            out.push((symbol & 0xFF) as u8);
            state = if state < 4 {
                0
            } else if state < 10 {
                state - 3
            } else {
                state - 6
            };
            continue;
        }

        let len;
        if rc.bit(&mut is_rep[state]) == 0 {
            // A normal match: length, then distance. The distance-slot
            // model is selected by the raw decoded length value (before
            // adding the minimum match length), capped at 3.
            let raw_len = len_decoder.decode(pos_state, &mut rc);
            len = raw_len + LZMA_MATCH_MIN_LEN;
            state = if state < 7 { 7 } else { 10 };
            let len_state = (raw_len as usize).min(LZMA_LEN_TO_POS_STATES - 1);
            let slot = bit_tree(&mut pos_slot[len_state], 6, &mut rc);
            let dist = if slot < 4 {
                slot
            } else {
                let direct = (slot >> 1) - 1;
                let mut dist = (2 | (slot & 1)) << direct;
                if (slot as usize) < LZMA_END_POS_MODEL_INDEX {
                    dist += reverse_bit_tree(
                        &mut pos_decoders,
                        (dist - slot) as usize,
                        direct,
                        &mut rc,
                    );
                } else {
                    dist += rc.direct_bits(direct - LZMA_ALIGN_BITS) << LZMA_ALIGN_BITS;
                    dist += reverse_bit_tree(&mut align, 0, LZMA_ALIGN_BITS, &mut rc);
                }
                dist
            };
            reps[3] = reps[2];
            reps[2] = reps[1];
            reps[1] = reps[0];
            reps[0] = dist;
        } else {
            if rc.bit(&mut is_rep_g0[state]) == 0 {
                if rc.bit(&mut is_rep0_long[state * (1 << LZMA_POS_BITS_MAX) + pos_state]) == 0 {
                    // Short repeat: copy the byte at the last distance.
                    state = if state < 7 { 9 } else { 11 };
                    let byte = *out.get(out.len().checked_sub(reps[0] as usize + 1)?)?;
                    out.push(byte);
                    continue;
                }
            } else {
                let dist;
                if rc.bit(&mut is_rep_g1[state]) == 0 {
                    dist = reps[1];
                } else if rc.bit(&mut is_rep_g2[state]) == 0 {
                    dist = reps[2];
                } else {
                    dist = reps[3];
                    reps[3] = reps[2];
                }
                reps[2] = reps[1];
                reps[1] = reps[0];
                reps[0] = dist;
            }
            len = rep_len_decoder.decode(pos_state, &mut rc) + LZMA_MATCH_MIN_LEN;
            state = if state < 7 { 8 } else { 11 };
        }

        let dist = reps[0] as usize + 1;
        if dist > out.len() {
            return None;
        }
        for _ in 0..len {
            let byte = out[out.len() - dist];
            out.push(byte);
            if out.len() >= target {
                break;
            }
        }
    }
    Some(out.split_off(dict_len))
}

pub fn ffs_type_name(t: u8) -> &'static str {
    match t {
        0x00 => "All",
        0x01 => "RAW",
        0x02 => "Freeform",
        0x03 => "Security core",
        0x04 => "PEI core",
        0x05 => "DXE core",
        0x06 => "PEIM",
        0x07 => "DXE driver",
        0x08 => "Combined PEIM/DXE",
        0x09 => "Application",
        0x0A => "SMM driver",
        0x0B => "Firmware volume image",
        0x0C => "Combined SMM/DXE",
        0x0D => "SMM core",
        0x0E => "Standalone MM",
        0x0F => "MM core",
        0xF0 => "Pad",
        0xFF => "RAW (FFS)",
        _ => "Unknown",
    }
}

fn format_guid(b: &[u8]) -> String {
    if b.len() < 16 {
        return String::new();
    }
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    format!(
        "{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn hint_name(bytes: &[u8]) -> Option<String> {
    let mut best: Option<String> = None;
    let mut run = String::new();
    for &b in bytes {
        if (0x20..=0x7E).contains(&b) {
            run.push(b as char);
        } else {
            consider_name(&mut best, &run);
            run.clear();
        }
    }
    consider_name(&mut best, &run);
    best
}

fn consider_name(best: &mut Option<String>, run: &str) {
    let t = run.trim();
    if t.len() >= 6
        && t.len() <= 48
        && t.chars().any(|c| c.is_ascii_alphabetic())
        && !t.starts_with("http")
        && !t.to_ascii_lowercase().contains("copyright")
        && best.as_ref().is_none_or(|b| t.len() < b.len())
    {
        *best = Some(t.to_string());
    }
}

// ---------------------------------------------------------------------------
// Strings, vendor, version
// ---------------------------------------------------------------------------

const VENDOR_SIGS: &[(&str, &[&str])] = &[
    ("Lenovo", &["lenovo", "thinkpad", "thinkcentre", "ideapad"]),
    (
        "Dell",
        &[
            "dell inc",
            "dell computer",
            "latitude",
            "optiplex",
            "alienware",
        ],
    ),
    (
        "HP",
        &[
            "hewlett-packard",
            "hp inc",
            "hpq",
            "elitebook",
            "probook",
            "zbook",
            "compaq",
        ],
    ),
    ("ASUS", &["asustek", "asus ", "zenbook", "vivobook", "rog "]),
    (
        "Acer",
        &["acer inc", "acer ", "aspire", "predator", "travelmate"],
    ),
    ("MSI", &["micro-star", "msi ", "msi_"]),
    ("Gigabyte", &["gigabyte", "aorus"]),
    ("ASRock", &["asrock"]),
    ("Samsung", &["samsung"]),
    ("Toshiba", &["toshiba", "dynabook"]),
    ("Sony", &["sony ", "vaio"]),
    ("Fujitsu", &["fujitsu"]),
    ("LG", &["lg electronics", "lg gram"]),
    ("Razer", &["razer"]),
    ("Apple", &["macbook", "imac", "apple inc", "apple computer"]),
    (
        "Microsoft",
        &[
            "microsoft corporation",
            "surface pro",
            "surface book",
            "surface laptop",
        ],
    ),
    ("Huawei", &["huawei", "matebook"]),
    ("Xiaomi", &["xiaomi", "redmibook"]),
    ("Panasonic", &["panasonic", "toughbook"]),
    ("ECS", &["elitegroup", "ecs "]),
    ("Chuwi", &["chuwi"]),
    ("Biostar", &["biostar"]),
    ("AMI", &["american megatrends", "ami bios", "ami "]),
    ("Insyde", &["insyde"]),
    (
        "Phoenix",
        &["phoenix technologies", "phoenix bios", "phoenix "],
    ),
    ("Byosoft", &["byosoft"]),
];

const FAMILY_SIGS: &[(&str, &[&str])] = &[
    ("ThinkPad", &["thinkpad"]),
    ("ThinkCentre", &["thinkcentre"]),
    ("IdeaPad", &["ideapad"]),
    ("Latitude", &["latitude"]),
    ("OptiPlex", &["optiplex"]),
    ("Alienware", &["alienware"]),
    ("EliteBook", &["elitebook"]),
    ("ProBook", &["probook"]),
    ("ZBook", &["zbook"]),
    ("MacBook", &["macbook"]),
    ("iMac", &["imac"]),
    (
        "Surface",
        &["surface pro", "surface book", "surface laptop"],
    ),
    ("ZenBook", &["zenbook"]),
    ("VivoBook", &["vivobook"]),
    ("ROG", &["rog "]),
    ("Aspire", &["aspire"]),
    ("Predator", &["predator"]),
    ("TravelMate", &["travelmate"]),
    ("VAIO", &["vaio"]),
    ("Toughbook", &["toughbook"]),
    ("MateBook", &["matebook"]),
    ("AORUS", &["aorus"]),
];

const BIOS_SIGS: &[(&str, &[&str])] = &[
    ("AMI Aptio", &["aptio", "ami aptio"]),
    (
        "AMI",
        &["american megatrends", "amibios", "ami bios", "ami "],
    ),
    ("Insyde H2O", &["insydeh2o", "insyde h2o", "h2o setup"]),
    ("Insyde", &["insyde"]),
    ("Phoenix SecureCore", &["securecore", "phoenix securecore"]),
    (
        "Phoenix",
        &["phoenix technologies", "phoenixbios", "phoenix bios"],
    ),
    (
        "Award",
        &["award modular bios", "award software", "award bios"],
    ),
    ("Byosoft", &["byosoft"]),
    ("coreboot", &["coreboot", "depthcharge"]),
    ("Apple EFI", &["apple inc", "apple computer"]),
    ("Microsoft UEFI", &["microsoft corporation"]),
    ("U-Boot", &["u-boot", "u_boot"]),
    ("EDK II", &["edk ii", "edk2"]),
];

struct StringScan {
    strings: Vec<FoundString>,
    vendor: Option<String>,
    family: Option<String>,
    version: Option<String>,
    bios_vendor: Option<String>,
}

fn scan_strings(data: &[u8]) -> StringScan {
    let mut strings: Vec<FoundString> = Vec::new();
    let mut start: Option<usize> = None;
    let mut vendor_scores: Vec<(&str, i32)> = Vec::new();
    let mut family_scores: Vec<(&str, i32)> = Vec::new();
    let mut bios_scores: Vec<(&str, i32)> = Vec::new();
    let mut version_candidates: Vec<(i32, String)> = Vec::new();

    let mut finish = |run: &[u8], start: usize| {
        if run.len() < 5 {
            return;
        }
        let text = String::from_utf8_lossy(&run[..run.len().min(160)]).to_string();
        if strings.len() < 900 {
            strings.push(FoundString {
                offset: start,
                text: text.clone(),
            });
        }
        let low = text.to_ascii_lowercase();
        for (name, sigs) in VENDOR_SIGS {
            if sigs.iter().any(|s| low.contains(s)) {
                let entry = vendor_scores.iter_mut().find(|(n, _)| *n == *name);
                match entry {
                    Some((_, score)) => *score += if start < 0x10000 { 4 } else { 1 },
                    None => vendor_scores.push((name, if start < 0x10000 { 4 } else { 1 })),
                }
            }
        }
        for (name, sigs) in FAMILY_SIGS {
            if sigs.iter().any(|s| low.contains(s)) {
                let entry = family_scores.iter_mut().find(|(n, _)| *n == *name);
                match entry {
                    Some((_, score)) => *score += if start < 0x10000 { 3 } else { 1 },
                    None => family_scores.push((name, if start < 0x10000 { 3 } else { 1 })),
                }
            }
        }
        for (idx, (name, sigs)) in BIOS_SIGS.iter().enumerate() {
            if sigs.iter().any(|s| low.contains(s)) {
                // Earlier entries are more specific (Aptio before AMI, H2O
                // before Insyde), so they get a small head start.
                let base = (BIOS_SIGS.len() - idx) as i32;
                let entry = bios_scores.iter_mut().find(|(n, _)| *n == *name);
                match entry {
                    Some((_, score)) => *score += base,
                    None => bios_scores.push((name, base)),
                }
            }
        }
        if text.len() <= 64 {
            if let Some(score) = version_score(&text) {
                version_candidates.push((score, text));
            }
        }
    };

    for (i, &b) in data.iter().enumerate() {
        if (0x20..=0x7E).contains(&b) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            finish(&data[s..i], s);
        }
    }
    if let Some(s) = start {
        finish(&data[s..], s);
    }

    vendor_scores.sort_by_key(|(_, s)| -s);
    family_scores.sort_by_key(|(_, s)| -s);
    bios_scores.sort_by_key(|(_, s)| -s);
    version_candidates.sort_by_key(|(s, _)| -s);

    StringScan {
        strings,
        vendor: vendor_scores.first().map(|(n, _)| n.to_string()),
        family: family_scores.first().map(|(n, _)| n.to_string()),
        version: version_candidates.first().map(|(_, t)| t.clone()),
        bios_vendor: bios_scores.first().map(|(n, _)| n.to_string()),
    }
}

fn version_score(text: &str) -> Option<i32> {
    let low = text.to_ascii_lowercase();
    let has_digit = text.chars().any(|c| c.is_ascii_digit());
    if !has_digit {
        return None;
    }
    if low.starts_with("http") || low.contains("copyright") || low.contains("@") {
        return None;
    }
    let mut score = 0;
    if low.contains("bios") {
        score += 3;
    }
    if low.contains("version") || low.contains("ver.") {
        score += 3;
    }
    if low.contains("uefi") {
        score += 2;
    }
    if low.contains("rev") {
        score += 1;
    }
    if text.len() >= 8 && text.len() <= 40 {
        score += 1;
    }
    if low.contains("id") {
        score += 1;
    }
    if score >= 4 {
        Some(score)
    } else {
        None
    }
}

fn has_coreboot(bios_vendor: Option<&str>) -> bool {
    matches!(bios_vendor, Some("coreboot"))
}

/// AMD images have no Intel descriptor. Their directories use a few stable
/// signatures, which is enough to name the layout without guessing regions.
fn detect_amd(data: &[u8]) -> Option<String> {
    let head = &data[..data.len().min(0x10_0000)];
    if head.windows(4).any(|w| w == b"$PSP") {
        return Some("PSP directory found".to_string());
    }
    if head.windows(4).any(|w| w == b"AMDF") {
        return Some("AMD firmware header found".to_string());
    }
    if head.windows(5).any(|w| w == b"AGESA") {
        return Some("AGESA code found".to_string());
    }
    None
}

fn contains_icase(data: &[u8], needle: &str) -> bool {
    let n = needle.as_bytes();
    if n.is_empty() || data.len() < n.len() {
        return false;
    }
    data.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn contains_utf16_icase(data: &[u8], needle: &str) -> bool {
    let n: Vec<u8> = needle.bytes().flat_map(|b| [b, 0]).collect();
    if data.len() < n.len() {
        return false;
    }
    // Case-insensitive on the ASCII letters: compare lower-cased copies
    // of just the letter positions by checking both needle cases simply
    // through windows + eq_ignore_ascii_case on the interleaved bytes.
    data.windows(n.len()).any(|w| w.eq_ignore_ascii_case(&n))
}

/// Protection markers: HP Sure Start / Endpoint Security Controller,
/// Absolute Computrace, Intel Boot Guard (incl. KM/BPM structure tags)
/// and AMI BIOS Guard (PFAT). Detection + explanation only — nothing
/// here attempts to bypass any of these protections.
fn scan_protections(data: &[u8], strings: &[FoundString]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |label: &str| {
        if !out.iter().any(|p| p == label) {
            out.push(label.to_string());
        }
    };
    let has = |needle: &str| contains_icase(data, needle) || contains_utf16_icase(data, needle);
    if has("Sure Start") {
        push("HP Sure Start");
    }
    if has("Endpoint Security Controller") {
        push("HP Endpoint Security Controller");
    }
    // HP BID (BIOS ID) markers in strings: `BID#…`, `BID.bin`.
    let bid_hit = strings.iter().any(|s| {
        let up = s.text.to_uppercase();
        up.contains("BID#") || up.contains("BID.BIN") || up.starts_with("BID")
    }) || has("BID#")
        || has("BID.bin");
    if bid_hit {
        push("HP BID (BIOS ID)");
    }
    if has("Computrace") {
        push("Absolute Computrace agent");
    } else if has("Absolute") {
        push("Absolute agent software");
    }
    if has("Boot Guard") || has("__KEYM__") || has("__ACBP__") {
        push("Intel Boot Guard");
    }
    if has("BIOS Guard") || contains_icase(data, "_AMIPFAT.AMI_BIOS_GUARD") {
        push("AMI BIOS Guard (PFAT)");
    }
    out
}

/// Management Engine / TXE version, read next to the `$MAN` / `$MN2` header.
fn find_me_version(region: &[u8]) -> Option<String> {
    for magic in [&b"$MAN"[..], &b"$MN2"[..]] {
        if let Some(pos) = region.windows(4).position(|w| w == magic) {
            let end = (pos + 0x200).min(region.len());
            if let Some(v) = version_in(&region[pos..end]) {
                return Some(v);
            }
        }
    }
    None
}

fn version_in(data: &[u8]) -> Option<String> {
    let mut i = 0;
    while i < data.len() {
        if data[i].is_ascii_digit() {
            let start = i;
            let mut dots = 0;
            let mut j = i;
            while j < data.len() && (data[j].is_ascii_digit() || data[j] == b'.') {
                if data[j] == b'.' {
                    dots += 1;
                }
                j += 1;
            }
            if let Ok(text) = std::str::from_utf8(&data[start..j]) {
                if dots == 3
                    && text.len() >= 8
                    && text.len() <= 24
                    && !text.starts_with('.')
                    && !text.ends_with('.')
                {
                    return Some(text.to_string());
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

/// Intel microcode updates: a 48-byte header whose first word is 1, a loader
/// revision of 1, a data size in whole kilobytes and a header checksum of zero.
fn scan_microcodes(data: &[u8]) -> Vec<Microcode> {
    let mut found: Vec<Microcode> = Vec::new();
    let mut i = 0;
    while i + 48 <= data.len() {
        if rd_u32(data, i) == Some(1) {
            let revision = rd_u32(data, i + 4).unwrap_or(0);
            let date = rd_u32(data, i + 8).unwrap_or(0);
            let signature = rd_u32(data, i + 12).unwrap_or(0);
            let loader = rd_u32(data, i + 20).unwrap_or(0);
            let size = rd_u32(data, i + 28).unwrap_or(0) as usize;
            if loader == 1
                && revision > 0
                && signature != 0
                && (1024..=0x10000).contains(&size)
                && size % 1024 == 0
                && i + 48 + size <= data.len()
            {
                let total = 48 + size;
                let sum = (0..total / 4).fold(0u32, |a, k| {
                    a.wrapping_add(rd_u32(data, i + k * 4).unwrap_or(0))
                });
                if sum == 0 {
                    if !found
                        .iter()
                        .any(|m| m.revision == revision && m.signature == signature)
                    {
                        found.push(Microcode {
                            revision,
                            date,
                            signature,
                        });
                    }
                    i += total;
                    continue;
                }
            }
        }
        i += 4;
    }
    found
}

// ---------------------------------------------------------------------------
// Checksums
// ---------------------------------------------------------------------------

pub fn checksums(data: &[u8]) -> Checksums {
    let sum8 = data.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    let mut sum16: u16 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum16 = sum16.wrapping_add(u16::from_le_bytes([data[i], data[i + 1]]));
        i += 2;
    }
    if i < data.len() {
        sum16 = sum16.wrapping_add(data[i] as u16);
    }
    Checksums {
        sum8,
        sum16,
        sha256: sha256(data),
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

// ---------------------------------------------------------------------------
// Compare
// ---------------------------------------------------------------------------

pub fn compare(a: &[u8], b: &[u8]) -> DiffResult {
    let max = a.len().max(b.len());
    let mut res = DiffResult::default();
    let mut i = 0;
    let mut current: Option<DiffBlock> = None;
    let mut last_change = 0usize;
    while i < max {
        let differs = i >= a.len() || i >= b.len() || a[i] != b[i];
        if differs {
            res.changed += 1;
            match current.as_mut() {
                Some(block) => {
                    block.len = i + 1 - block.start;
                    if block.a.len() < 24 {
                        block.a.push(a.get(i).copied().unwrap_or(0));
                    }
                    if block.b.len() < 24 {
                        block.b.push(b.get(i).copied().unwrap_or(0));
                    }
                }
                None => {
                    current = Some(DiffBlock {
                        start: i,
                        len: 1,
                        a: a.get(i).copied().into_iter().collect(),
                        b: b.get(i).copied().into_iter().collect(),
                    });
                }
            }
            last_change = i;
        } else if let Some(block) = current.take() {
            res.total_blocks += 1;
            if res.blocks.len() < 4000 {
                res.blocks.push(block);
            }
            let _ = last_change;
        }
        i += 1;
    }
    if let Some(block) = current {
        res.total_blocks += 1;
        if res.blocks.len() < 4000 {
            res.blocks.push(block);
        }
    }
    res
}

/// Per-region byte-change counts for a three-way comparison.
#[derive(Clone, Debug, Default)]
pub struct ThreeWayRegion {
    pub name: String,
    pub ab: usize,
    pub ac: usize,
    pub bc: usize,
}

/// Result of comparing three images pairwise (Sprint O1).
#[derive(Clone, Debug, Default)]
pub struct ThreeWay {
    pub ab_changed: usize,
    pub ac_changed: usize,
    pub bc_changed: usize,
    pub regions: Vec<ThreeWayRegion>,
    /// Plain-language summary lines (e.g. "ME region changed").
    pub lines: Vec<String>,
}

fn region_slice(img: &FirmwareImage, start: usize, end: usize) -> &[u8] {
    let end = end.min(img.data.len());
    if start >= end {
        &[]
    } else {
        &img.data[start..end]
    }
}

fn count_diffs(a: &[u8], b: &[u8]) -> usize {
    let max = a.len().max(b.len());
    (0..max).filter(|&i| a.get(i) != b.get(i)).count()
}

/// Three-way compare: byte-change totals for A–B, A–C and B–C, per-region
/// counts (regions taken from image A), and semantic summary lines.
/// Sizes may differ freely; missing tails count as differences.
pub fn three_way(a: &FirmwareImage, b: &FirmwareImage, c: &FirmwareImage) -> ThreeWay {
    let mut out = ThreeWay {
        ab_changed: compare(&a.data, &b.data).changed,
        ac_changed: compare(&a.data, &c.data).changed,
        bc_changed: compare(&b.data, &c.data).changed,
        regions: Vec::new(),
        lines: Vec::new(),
    };
    for region in &a.regions {
        let (sa, sb, sc) = (
            region_slice(a, region.start, region.end),
            region_slice(b, region.start, region.end),
            region_slice(c, region.start, region.end),
        );
        out.regions.push(ThreeWayRegion {
            name: region.name.clone(),
            ab: count_diffs(sa, sb),
            ac: count_diffs(sa, sc),
            bc: count_diffs(sb, sc),
        });
    }
    // Semantic lines, in a stable order.
    let is_me = |name: &str| {
        let n = name.to_ascii_uppercase();
        n.contains("ME") || n.contains("CSME") || n.contains("TXE")
    };
    for r in &out.regions {
        if is_me(&r.name) {
            if r.ab > 0 && r.ac > 0 && r.bc == 0 {
                out.lines.push(format!(
                    "{} region changed in both B and C the same way",
                    r.name
                ));
            } else {
                if r.ab > 0 {
                    out.lines
                        .push(format!("{} region changed between A and B", r.name));
                }
                if r.ac > 0 {
                    out.lines
                        .push(format!("{} region changed between A and C", r.name));
                }
                if r.bc > 0 && r.ab == 0 && r.ac == 0 {
                    out.lines
                        .push(format!("{} region differs between B and C only", r.name));
                }
            }
        }
    }
    // NVRAM variables: compare the structured variable-name sets.
    let var_names = |img: &FirmwareImage| -> std::collections::BTreeSet<String> {
        crate::vss::parse_image(img)
            .iter()
            .flat_map(|s| s.entries.iter().map(|e| e.name.clone()))
            .collect()
    };
    let (va, vb, vc) = (var_names(a), var_names(b), var_names(c));
    if va != vb {
        out.lines
            .push("NVRAM variables differ between A and B".to_string());
    }
    if va != vc {
        out.lines
            .push("NVRAM variables differ between A and C".to_string());
    }
    if vb != vc && va == vb {
        out.lines
            .push("NVRAM variables differ between B and C".to_string());
    }
    // "Identical except FV checksums": every differing byte sits inside
    // a firmware-volume header (its checksum field neighbourhood).
    let only_checksums = |x: &FirmwareImage, y: &FirmwareImage| -> bool {
        if x.data.len() != y.data.len() || x.data == y.data {
            return false;
        }
        let mut inside: Vec<bool> = vec![false; x.data.len()];
        for v in &x.volumes {
            let from = v.offset;
            let to = (v.offset + v.header_size.min(0x100)).min(x.data.len());
            for slot in inside.iter_mut().take(to).skip(from) {
                *slot = true;
            }
        }
        (0..x.data.len()).all(|i| x.data[i] == y.data[i] || inside[i])
    };
    if only_checksums(a, b) {
        out.lines
            .push("A and B are identical except firmware-volume header checksums".to_string());
    }
    if only_checksums(a, c) {
        out.lines
            .push("A and C are identical except firmware-volume header checksums".to_string());
    }
    if only_checksums(b, c) {
        out.lines
            .push("B and C are identical except firmware-volume header checksums".to_string());
    }
    out
}

// ---------------------------------------------------------------------------
// Region extraction / merge
// ---------------------------------------------------------------------------

pub fn extract_region<'a>(data: &'a [u8], region: &Region) -> &'a [u8] {
    let end = region.end.min(data.len());
    if region.start >= end {
        &[]
    } else {
        &data[region.start..end]
    }
}

/// Merge replacement bytes into a region (pad/clip to region size).
/// Library API used by `edit::import_region`.
#[allow(dead_code)]
pub fn merge_region(data: &mut [u8], region: &Region, bytes: &[u8]) -> Result<(), String> {
    let end = region.end.min(data.len());
    let expected = end - region.start;
    if bytes.len() != expected {
        return Err(format!(
            "{} is {} but the region needs {}. Use the file extracted from this image.",
            region.name,
            format_size(bytes.len()),
            format_size(expected)
        ));
    }
    data[region.start..end].copy_from_slice(bytes);
    Ok(())
}

// ---------------------------------------------------------------------------
// Small helpers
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

fn u24(d: &[u8], o: usize) -> u32 {
    let a = *d.get(o).unwrap_or(&0) as u32;
    let b = *d.get(o + 1).unwrap_or(&0) as u32;
    let c = *d.get(o + 2).unwrap_or(&0) as u32;
    a | (b << 8) | (c << 16)
}

pub fn format_size(bytes: usize) -> String {
    let b = bytes as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

/// Short printable preview of a byte block (library helper).
#[allow(dead_code)]
pub fn format_bytes_preview(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(d: &mut [u8], o: usize, v: u32) {
        d[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn build_ifd() -> Vec<u8> {
        let mut data = vec![0xFFu8; 0x100000];
        put_u32(&mut data, 0x10, 0x0FF0_A55A);
        // FRBA = 0x40 (field 4), FCBA = 0x80 (field 8), one component.
        put_u32(&mut data, 0x30, 4 | (8 << 16));
        // Component 1 density 8 MB (code 4).
        put_u32(&mut data, 0x80, 4);
        // Region 0: 0..0x1000, region 1: 0x1000..0x100000.
        put_u32(&mut data, 0x40, 0);
        put_u32(&mut data, 0x44, 1 | (0xFF << 16));
        data
    }

    fn build_fv(_at: usize, len: usize) -> Vec<u8> {
        let mut data = vec![0u8; len];
        data[0x28..0x2C].copy_from_slice(b"_FVH");
        data[0x20..0x28].copy_from_slice(&(len as u64).to_le_bytes());
        data[0x30..0x32].copy_from_slice(&0x48u16.to_le_bytes());
        data[0x37] = 2;
        // FFS file at 0x48: DXE driver, 0x40 bytes.
        let f = 0x48;
        data[f..f + 16].copy_from_slice(&[
            0xEF, 0xBE, 0xAD, 0xDE, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA,
            0xBB, 0xCC,
        ]);
        data[f + 18] = 0x07;
        data[f + 19] = 0x00;
        data[f + 20] = 0x40;
        data[f + 23] = 0x07;
        data[f + 24..f + 30].copy_from_slice(b"TestDr");
        let sum = data[f..f + 24].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        data[f + 16] = 0u8.wrapping_sub(sum);
        // Header checksum.
        let mut sum16 = 0u16;
        let mut i = 0;
        while i + 1 < 0x48 {
            sum16 = sum16.wrapping_add(u16::from_le_bytes([data[i], data[i + 1]]));
            i += 2;
        }
        let fix = 0u16.wrapping_sub(sum16);
        data[0x32..0x34].copy_from_slice(&fix.to_le_bytes());
        data
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            checksums(b"abc").sha256_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn descriptor_regions_parse() {
        let data = build_ifd();
        let mut warnings = Vec::new();
        let d = Descriptor::parse(&data, &mut warnings).expect("descriptor");
        assert_eq!(d.regions.len(), 2);
        assert_eq!(d.regions[1].start, 0x1000);
        assert_eq!(d.regions[1].size(), 0xFF000);
    }

    #[test]
    fn volume_and_file_parse() {
        let mut data = build_ifd();
        let fv = build_fv(0x2000, 0x1000);
        data[0x2000..0x3000].copy_from_slice(&fv);
        let mut out = Vec::new();
        let mut warnings = Vec::new();
        scan_volumes(&data, 0x1000, data.len(), 0, &mut out, &mut warnings, false);
        assert_eq!(out.len(), 1, "one volume");
        assert_eq!(out[0].files.len(), 1, "one file");
        assert_eq!(out[0].files[0].type_name, "DXE driver");
        assert_eq!(out[0].files[0].guid, "DEADBEEF-2211-4433-5566-778899AABBCC");
        assert!(out[0].checksum_ok);
        assert!(out[0].files[0].checksum_ok);
    }

    #[test]
    fn compare_counts_and_groups() {
        let a = vec![0u8; 100];
        let mut b = a.clone();
        b[10] = 1;
        b[11] = 1;
        b[50] = 2;
        let d = compare(&a, &b);
        assert_eq!(d.changed, 3);
        assert_eq!(d.total_blocks, 2);
    }

    #[test]
    fn extraction_roundtrip() {
        let mut data = build_ifd();
        let mut warnings = Vec::new();
        let d = Descriptor::parse(&data, &mut warnings).unwrap();
        let r = d.regions[1].clone();
        let bytes = extract_region(&data, &r).to_vec();
        data[r.start] = 0;
        merge_region(&mut data, &r, &bytes).unwrap();
        assert_eq!(extract_region(&data, &r), bytes.as_slice());
    }

    #[test]
    fn human_sizes() {
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(8 * 1024 * 1024), "8.0 MB");
    }

    fn from_hex(s: &str) -> Vec<u8> {
        let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        (0..clean.len() / 2)
            .map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn lzma_stream_expands() {
        let plain = b"BCF compressed volume test. ".repeat(12);
        let compressed = from_hex(
            "002110c4e2872d684dd7b3100c96aa076c01752ab2841e410435b05eb5f447af7a2144e658fffffca04000",
        );
        let out = lzma_decode(0x5D, plain.len(), &compressed).expect("lzma");
        assert_eq!(out, plain);
    }

    #[test]
    fn compressed_section_reveals_hidden_volume() {
        let compressed = from_hex(
            "00006e1a4c203f4b64f579da1eb5edf61e910fb97318bfcacf5310582599e736aa4359727dd070c7e9de38ed36fb929081fc8492b24fbde0979fffe4b36000",
        );
        let decoded = lzma_decode(0x5D, 0x400, &compressed).expect("decode fv");
        assert_eq!(decoded.len(), 0x400, "decoded length");
        assert_eq!(&decoded[0x28..0x2C], b"_FVH", "volume signature at 0x28");
        assert_eq!(u16::from_le_bytes([decoded[0x30], decoded[0x31]]), 0x48);
        let payload_len = 9 + compressed.len();
        let size = 4 + 4 + payload_len;
        let mut section = Vec::new();
        section.extend_from_slice(&(size as u32).to_le_bytes()[..3]);
        section.push(EFI_SECTION_COMPRESSION);
        section.extend_from_slice(&(0x400u32).to_le_bytes()[..3]);
        section.push(2);
        section.push(0x5D);
        section.extend_from_slice(&(0x400u64).to_le_bytes());
        section.extend_from_slice(&compressed);

        let mut out = Vec::new();
        let mut warnings = Vec::new();
        scan_sections(
            &section,
            0,
            section.len(),
            false,
            0,
            &mut out,
            &mut warnings,
        );
        assert_eq!(out.len(), 1, "warnings: {warnings:?}");
        assert!(out[0].compressed);
        assert_eq!(out[0].size, 0x400);
    }

    #[test]
    fn microcode_updates_are_found() {
        let mut data = vec![0xFFu8; 0x1000];
        let at = 0x100;
        put_u32(&mut data, at, 1);
        put_u32(&mut data, at + 4, 0x1234);
        put_u32(&mut data, at + 8, 0x2024_0101);
        put_u32(&mut data, at + 12, 0xABCD_EF01);
        put_u32(&mut data, at + 20, 1);
        put_u32(&mut data, at + 28, 1024);
        for k in 28..(48 + 1024) / 4 {
            put_u32(&mut data, at + k * 4, 0x1122_3344);
        }
        put_u32(&mut data, at + 16, 0);
        let sum = (0..(48 + 1024) / 4).fold(0u32, |a, k| {
            a.wrapping_add(rd_u32(&data, at + k * 4).unwrap())
        });
        put_u32(&mut data, at + 16, 0u32.wrapping_sub(sum));
        let sum_after = (0..(48 + 1024) / 4).fold(0u32, |a, k| {
            a.wrapping_add(rd_u32(&data, at + k * 4).unwrap())
        });
        assert_eq!(sum_after, 0, "checksum");
        let found = scan_microcodes(&data);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].revision, 0x1234);
    }

    #[test]
    fn bios_vendor_is_recognised() {
        assert_eq!(
            scan_strings(b"xx Aptio Setup Utility xx")
                .bios_vendor
                .as_deref(),
            Some("AMI Aptio")
        );
        assert_eq!(
            scan_strings(b"xx InsydeH2O Setup xx")
                .bios_vendor
                .as_deref(),
            Some("Insyde H2O")
        );
        assert!(scan_strings(b"nothing here").bios_vendor.is_none());
    }

    #[test]
    fn amd_layout_is_recognised() {
        let mut data = vec![0xFFu8; 0x1000];
        data[0x200..0x204].copy_from_slice(b"$PSP");
        let img = analyze(Path::new("amd.bin"), data);
        assert_eq!(img.platform, Platform::Amd);
    }

    #[test]
    fn protection_markers_are_detected() {
        for (marker, label) in [
            ("HP Sure Start Gen7".as_bytes(), "Sure Start"),
            (b"Endpoint Security Controller", "Endpoint Security"),
            (b"Absolute Computrace", "Computrace"),
            (b"Intel Boot Guard", "Boot Guard"),
            (b"BID#86A1", "BID"),
        ] {
            let mut data = vec![0u8; 0x4000];
            data[0x1000..0x1000 + marker.len()].copy_from_slice(marker);
            let img = analyze(Path::new("p.bin"), data);
            assert!(
                img.protections.iter().any(|p| p.contains(label)),
                "marker {label} not detected: {:?}",
                img.protections
            );
            assert!(
                img.warnings
                    .iter()
                    .any(|w| w.contains("Protected platform")),
                "protected-platform warning missing for {label}"
            );
        }
    }

    #[test]
    fn csme_manifest_becomes_the_me_version() {
        // Descriptor image: ME region pages 1..3 (0x1000..0x4000), with a
        // synthetic $MN2 manifest + long version token inside it.
        let mut d = vec![0u8; 0x4000];
        d[0x10..0x14].copy_from_slice(&0x0FF0_A55Au32.to_le_bytes());
        let flmap0: u32 = 0x40 | (1 << 16);
        d[0x30..0x34].copy_from_slice(&flmap0.to_le_bytes());
        let reg = |d: &mut Vec<u8>, idx: usize, base: u32, limit: u32| {
            let at = 0x400 + idx * 4;
            d[at..at + 4].copy_from_slice(&(base | (limit << 16)).to_le_bytes());
        };
        reg(&mut d, 0, 0, 0);
        reg(&mut d, 2, 1, 3);
        let hdr = 0x1100usize;
        d[hdr + 0x08..hdr + 0x0C].copy_from_slice(&0x21000u32.to_le_bytes());
        d[hdr + 0x10..hdr + 0x14].copy_from_slice(&0x8086u32.to_le_bytes());
        d[hdr + 0x1C..hdr + 0x20].copy_from_slice(b"$MN2");
        d[hdr + 0x24..hdr + 0x26].copy_from_slice(&16u16.to_le_bytes());
        d[hdr + 0x26..hdr + 0x28].copy_from_slice(&1u16.to_le_bytes());
        d[hdr + 0x28..hdr + 0x2A].copy_from_slice(&30u16.to_le_bytes());
        d[hdr + 0x2A..hdr + 0x2C].copy_from_slice(&2264u16.to_le_bytes());
        let tok = b"16.1.30.2264_COR_LP_A_PRD_EXTR-N";
        d[0x2000..0x2000 + tok.len()].copy_from_slice(tok);
        let img = analyze(Path::new("me.bin"), d);
        assert_eq!(
            img.me_version.as_deref(),
            Some("16.1.30.2264_COR_LP_A_PRD_EXTR-N")
        );
        assert!(img
            .cse_manifest
            .as_deref()
            .unwrap_or("")
            .contains("CSME 16.1"));
    }

    fn three_way_fixture() -> (FirmwareImage, FirmwareImage, FirmwareImage) {
        let base = vec![0xABu8; 4096];
        let mk = |name: &str, edits: &[(usize, u8)]| {
            let mut data = base.clone();
            for &(at, v) in edits {
                data[at] = v;
            }
            let mut img = analyze(Path::new(name), data);
            img.regions = vec![
                Region {
                    index: 1,
                    name: "BIOS".to_string(),
                    start: 0,
                    end: 2048,
                },
                Region {
                    index: 2,
                    name: "ME".to_string(),
                    start: 2048,
                    end: 4096,
                },
            ];
            img
        };
        // B changes one ME byte; C changes the same ME byte plus one BIOS byte.
        let a = mk("a.bin", &[]);
        let b = mk("b.bin", &[(3000, 0x01)]);
        let c = mk("c.bin", &[(3000, 0x01), (10, 0x02)]);
        (a, b, c)
    }

    #[test]
    fn three_way_counts_pairs_and_regions() {
        let (a, b, c) = three_way_fixture();
        let tw = three_way(&a, &b, &c);
        assert_eq!(tw.ab_changed, 1);
        assert_eq!(tw.ac_changed, 2);
        assert_eq!(tw.bc_changed, 1);
        let me = tw.regions.iter().find(|r| r.name == "ME").unwrap();
        assert_eq!((me.ab, me.ac, me.bc), (1, 1, 0));
        let bios = tw.regions.iter().find(|r| r.name == "BIOS").unwrap();
        assert_eq!((bios.ab, bios.ac, bios.bc), (0, 1, 1));
        assert!(tw
            .lines
            .iter()
            .any(|l| l.contains("ME region changed in both B and C the same way")));
    }

    #[test]
    fn three_way_identical_files_have_no_changes() {
        let (a, _, _) = three_way_fixture();
        let tw = three_way(&a, &a, &a);
        assert_eq!(tw.ab_changed + tw.ac_changed + tw.bc_changed, 0);
        assert!(tw
            .regions
            .iter()
            .all(|r| r.ab == 0 && r.ac == 0 && r.bc == 0));
    }

    #[test]
    fn analyze_32mb_synthetic_image_within_generous_bound() {
        // Sprint O3 timing smoke test: 32 MiB of synthetic descriptor +
        // volume-shaped filler must analyse well within a generous bound,
        // asserting completion only — no flaky performance claim. The bound
        // is deliberately loose (300 s): shared CI runners vary widely
        // (macos-latest debug builds measured ~108 s), and a failure here
        // must mean "infinite loop", not "slow runner". Elapsed time is
        // printed for the before/after record in the sprint report.
        let mut data = vec![0xFFu8; 32 * 1024 * 1024];
        data[0x10..0x14].copy_from_slice(&0x0FF0_A55Au32.to_le_bytes());
        let started = std::time::Instant::now();
        let img = analyze(Path::new("big.bin"), data);
        let elapsed = started.elapsed();
        assert_eq!(img.size(), 32 * 1024 * 1024);
        assert!(
            elapsed.as_secs() < 300,
            "32 MiB analysis took {elapsed:?}, expected well under 300 s"
        );
        eprintln!("32 MiB synthetic analyze: {elapsed:?}");
    }

    #[test]
    fn three_way_flags_checksum_only_differences() {
        let mut a = analyze(Path::new("a.bin"), vec![0xFFu8; 4096]);
        a.volumes = vec![FirmwareVolume {
            offset: 0,
            size: 4096,
            header_size: 0x50,
            checksum_ok: true,
            files: Vec::new(),
            depth: 0,
            compressed: false,
        }];
        let mut data = a.data.clone();
        data[0x20] = 0x00; // inside the volume header
        let b = analyze(Path::new("b.bin"), data);
        let mut b = b;
        b.volumes = a.volumes.clone();
        let tw = three_way(&a, &b, &a);
        assert!(tw
            .lines
            .iter()
            .any(|l| l.contains("identical except firmware-volume header checksums")));
    }
}
