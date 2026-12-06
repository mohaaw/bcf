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
}

#[derive(Clone, Debug)]
pub struct FirmwareVolume {
    pub offset: usize,
    pub size: usize,
    pub header_size: usize,
    pub checksum_ok: bool,
    pub files: Vec<FfsFile>,
    pub depth: u8,
}

#[derive(Clone, Debug)]
pub struct FirmwareImage {
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub platform: Platform,
    pub vendor: Option<String>,
    pub family: Option<String>,
    pub version: Option<String>,
    pub descriptor: Option<Descriptor>,
    pub regions: Vec<Region>,
    pub volumes: Vec<FirmwareVolume>,
    pub strings: Vec<FoundString>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    pub checksums: Checksums,
    pub capsule: Option<(usize, usize)>,
    pub analyzed_start: usize,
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
    let (strings, vendor, family, version) = scan_strings(&data);

    let capsule = detect_capsule(&data);
    let mut volumes = Vec::new();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    if let Some(d) = &descriptor {
        for r in d.regions.iter().filter(|r| r.index == 1 || r.index == 6) {
            if r.size() > 0 {
                ranges.push((r.start, r.end));
            }
        }
    }
    if ranges.is_empty() {
        if let Some((start, len)) = capsule {
            ranges.push((start, (start + len).min(data.len())));
        } else {
            ranges.push((0, data.len()));
        }
    }
    for &(s, e) in &ranges {
        if s < e && s < data.len() {
            let end = e.min(data.len());
            scan_volumes(&data, s, end, 0, &mut volumes, &mut warnings);
        }
    }
    volumes.sort_by_key(|v| v.offset);

    let platform = if empty {
        Platform::Empty
    } else if descriptor.is_some() {
        Platform::IntelDescriptor
    } else if !volumes.is_empty() {
        Platform::Uefi
    } else if capsule.is_some() {
        Platform::UefiCapsule
    } else if vendor.as_deref() == Some("Apple") {
        Platform::AppleEfi
    } else if vendor.as_deref() == Some("AMI") {
        Platform::LegacyAmi
    } else {
        Platform::Unknown
    };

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
) {
    if depth > 4 || start >= end || end > data.len() {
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
            });
            // Recurse into nested firmware volume images.
            if ftype == 0x0B {
                scan_volumes(data, fpos + hdr_len, fpos + fsize, depth + 1, out, warnings);
            }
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
    {
        if best.as_ref().map(|b| t.len() < b.len()).unwrap_or(true) {
            *best = Some(t.to_string());
        }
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

fn scan_strings(
    data: &[u8],
) -> (
    Vec<FoundString>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let mut strings: Vec<FoundString> = Vec::new();
    let mut start: Option<usize> = None;
    let mut vendor_scores: Vec<(&str, i32)> = Vec::new();
    let mut family_scores: Vec<(&str, i32)> = Vec::new();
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
    version_candidates.sort_by_key(|(s, _)| -s);

    (
        strings,
        vendor_scores.first().map(|(n, _)| n.to_string()),
        family_scores.first().map(|(n, _)| n.to_string()),
        version_candidates.first().map(|(_, t)| t.clone()),
    )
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
        put_u32(&mut data, 0x40, 0 | (0 << 16));
        put_u32(&mut data, 0x44, 1 | (0xFF << 16));
        data
    }

    fn build_fv(at: usize, len: usize) -> Vec<u8> {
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
        scan_volumes(&data, 0x1000, data.len(), 0, &mut out, &mut warnings);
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
}
