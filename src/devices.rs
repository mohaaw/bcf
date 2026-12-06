//! Device library: publicly documented firmware traits of common machine
//! families, used to give the user hints and a searchable reference.
//!
//! Every entry describes a family, never a single serial-numbered machine, and
//! holds only facts of the kind printed in service manuals.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    IntelDescriptor,
    AmdSingle,
    AppleEfi,
    Embedded,
}

impl Layout {
    pub fn label(self) -> &'static str {
        match self {
            Layout::IntelDescriptor => "Intel descriptor + regions",
            Layout::AmdSingle => "Single BIOS region (AMD style)",
            Layout::AppleEfi => "Apple EFI layout",
            Layout::Embedded => "Embedded / single volume",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Device {
    pub vendor: &'static str,
    pub family: &'static str,
    pub kind: &'static str,
    pub years: &'static str,
    pub layout: Layout,
    /// Common chip sizes in megabytes.
    pub sizes_mb: &'static [u32],
    pub package: &'static str,
    pub voltage: &'static str,
    /// Publicly documented emergency recovery route, if any.
    pub recovery: &'static str,
    pub notes: &'static str,
}

pub const VENDORS: &[&str] = &[
    "Acer",
    "AMD reference",
    "Apple",
    "ASUS",
    "Clevo",
    "Dell",
    "Framework",
    "Fujitsu",
    "Gigabyte",
    "Google",
    "HP",
    "HPE",
    "Huawei",
    "Intel reference",
    "Lenovo",
    "LG",
    "Microsoft",
    "MSI",
    "Panasonic",
    "Purism",
    "Razer",
    "Samsung",
    "Supermicro",
    "System76",
    "Toshiba",
    "Valve",
    "Xiaomi",
];

pub const DEVICES: &[Device] = &[
    Device { vendor: "Lenovo", family: "ThinkPad T series", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from FAT32 stick with a vendor-named file", notes: "Identity data lives in a settings store inside the BIOS region; often two chips on newer boards." },
    Device { vendor: "Lenovo", family: "ThinkPad X series", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from FAT32 stick", notes: "Compact boards; the chip is frequently under the mainboard shield." },
    Device { vendor: "Lenovo", family: "IdeaPad / Yoga", kind: "Laptop", years: "2014-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor recovery utility on a stick", notes: "Embedded controller firmware is usually a separate chip." },
    Device { vendor: "Lenovo", family: "ThinkCentre desktops", kind: "Desktop", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery jumper plus a stick", notes: "A header on the board exposes the chip pins on many models." },
    Device { vendor: "Dell", family: "Latitude", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Hold a key combination at power on to read a recovery file from a stick", notes: "Service tag and asset data are held in the settings store." },
    Device { vendor: "Dell", family: "XPS", kind: "Laptop", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Key-combination recovery from a stick", notes: "Thin boards; the chip often sits under a heat spreader." },
    Device { vendor: "Dell", family: "OptiPlex / Precision", kind: "Desktop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery jumper plus a stick", notes: "Management Engine region is normally locked against software writes." },
    Device { vendor: "HP", family: "EliteBook", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with a vendor folder layout", notes: "Vendor firmware includes an endpoint security block that restores itself." },
    Device { vendor: "HP", family: "ProBook", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Two chips on several generations: main firmware and embedded controller." },
    Device { vendor: "HP", family: "Pavilion / Envy", kind: "Laptop", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Consumer line; AMD variants use a single BIOS region." },
    Device { vendor: "HP", family: "ProDesk / EliteDesk", kind: "Desktop", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick with a header file", notes: "Chip is usually accessible without removing the board." },
    Device { vendor: "Acer", family: "Aspire", kind: "Laptop", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Crisis recovery from a FAT32 stick with a fixed file name", notes: "Older models accept a plain renamed update file for recovery." },
    Device { vendor: "Acer", family: "Swift / Spin", kind: "Laptop", years: "2016-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Thin chassis; the chip is often beside the memory." },
    Device { vendor: "Acer", family: "Nitro / Predator", kind: "Laptop", years: "2016-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Gaming line; larger images because of extra graphics modules." },
    Device { vendor: "ASUS", family: "ZenBook", kind: "Laptop", years: "2014-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Recovery from a stick with a renamed update file", notes: "Some models carry the serial in a separate small store." },
    Device { vendor: "ASUS", family: "VivoBook", kind: "Laptop", years: "2014-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick", notes: "AMD variants use a single BIOS region with no descriptor." },
    Device { vendor: "ASUS", family: "ROG laptops", kind: "Laptop", years: "2015-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Recovery from a stick", notes: "Large images; several embedded controller blobs inside." },
    Device { vendor: "ASUS", family: "Mainboards (Intel)", kind: "Desktop board", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "USB port that flashes the chip with the board powered but off", notes: "The socketed chip makes external recovery easy." },
    Device { vendor: "ASUS", family: "Mainboards (AMD)", kind: "Desktop board", years: "2016-2024", layout: Layout::AmdSingle, sizes_mb: &[16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "USB flashback port", notes: "No Intel descriptor; the whole file is one BIOS region." },
    Device { vendor: "MSI", family: "Mainboards", kind: "Desktop board", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "USB flash button on higher models", notes: "AMD models use a single region layout." },
    Device { vendor: "MSI", family: "Gaming laptops", kind: "Laptop", years: "2015-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Embedded controller firmware is updated separately." },
    Device { vendor: "Gigabyte", family: "Mainboards", kind: "Desktop board", years: "2012-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 (dual on some)", voltage: "3.3 V", recovery: "Second chip takes over when the first fails", notes: "Dual-chip boards hold a backup copy of the firmware." },
    Device { vendor: "Apple", family: "Intel MacBook Pro", kind: "Laptop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[4, 8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Internet firmware restore with a prepared stick", notes: "Identity and lock state are held in dedicated EFI variables." },
    Device { vendor: "Apple", family: "Intel MacBook Air", kind: "Laptop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Firmware restore with a prepared stick", notes: "Later models add a secure enclave chip the firmware cooperates with." },
    Device { vendor: "Apple", family: "Intel iMac", kind: "Desktop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Firmware restore with a prepared stick", notes: "The chip sits behind the display assembly." },
    Device { vendor: "Toshiba", family: "Satellite / Tecra", kind: "Laptop", years: "2012-2020", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Older models keep a simple single-volume layout." },
    Device { vendor: "Fujitsu", family: "Lifebook", kind: "Laptop", years: "2012-2022", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick with a fixed file name", notes: "Service data is kept in the settings store." },
    Device { vendor: "Samsung", family: "Notebook series", kind: "Laptop", years: "2012-2021", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor update utility only", notes: "No widely documented emergency path on most models." },
    Device { vendor: "LG", family: "Gram", kind: "Laptop", years: "2016-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor update utility", notes: "Very thin board; the chip is hard to reach without full disassembly." },
    Device { vendor: "Razer", family: "Blade", kind: "Laptop", years: "2016-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Large images; several graphics and controller modules." },
    Device { vendor: "Framework", family: "Laptop 13 / 16", kind: "Laptop", years: "2021-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Documented recovery and open firmware notes from the vendor", notes: "One of the few families with public firmware documentation." },
    Device { vendor: "Intel reference", family: "NUC and reference boards", kind: "Small desktop", years: "2013-2023", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Security jumper plus a recovery file on a stick", notes: "Closest to a textbook Intel descriptor layout." },
    Device { vendor: "AMD reference", family: "Embedded and reference boards", kind: "Board", years: "2015-2024", layout: Layout::AmdSingle, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V / 1.8 V", recovery: "External programmer", notes: "A directory table near the start replaces the Intel descriptor." },
    Device { vendor: "Intel reference", family: "Industrial / embedded modules", kind: "Module", years: "2014-2024", layout: Layout::Embedded, sizes_mb: &[4, 8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "External programmer", notes: "Often a single firmware volume with no descriptor." },
    // --- Broader device coverage ------------------------------------------
    Device { vendor: "Microsoft", family: "Surface Pro / Laptop", kind: "Laptop / tablet", years: "2015-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery image on a USB stick", notes: "The chip is soldered and usually under the display or a shield; low-voltage part, so use a 1.8 V adapter." },
    Device { vendor: "Google", family: "Chromebook (coreboot)", kind: "Laptop", years: "2014-2024", layout: Layout::Embedded, sizes_mb: &[8, 16], package: "WSON-8", voltage: "1.8 V", recovery: "Recovery media made with the vendor tool", notes: "Coreboot with a depthcharge payload; the write-protect screw or switch must be released before a software write." },
    Device { vendor: "Valve", family: "Steam Deck", kind: "Handheld", years: "2022-2024", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "SteamOS recovery image on a USB-C stick", notes: "AMD platform with a service processor; the chip sits under a shield on the mainboard." },
    Device { vendor: "ASUS", family: "ROG Ally", kind: "Handheld", years: "2023-2024", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor cloud recovery or USB image", notes: "AMD platform; treat the firmware as vendor-signed and keep a full backup." },
    Device { vendor: "Huawei", family: "MateBook", kind: "Laptop", years: "2017-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V / 3.3 V", recovery: "Vendor recovery tool", notes: "Thin chassis; confirm the chip voltage from the marking before connecting a clip." },
    Device { vendor: "Xiaomi", family: "Mi Notebook / RedmiBook", kind: "Laptop", years: "2017-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery tool", notes: "Budget-to-mid laptops; the same family can ship with different chips." },
    Device { vendor: "System76", family: "Laptops and desktops (coreboot)", kind: "Laptop / desktop", years: "2015-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "Documented firmware update and recovery tools", notes: "Ships with open firmware; the vendor publishes update and recovery instructions." },
    Device { vendor: "Purism", family: "Librem (coreboot / PureBoot)", kind: "Laptop", years: "2017-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "3.3 V", recovery: "Documented firmware reflash procedure", notes: "Open firmware with a measured-boot option; recovery needs the documented procedure." },
    Device { vendor: "Panasonic", family: "Toughbook", kind: "Rugged laptop", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor recovery media", notes: "Rugged chassis with serviceable boards; the chip is usually reachable after the bottom cover." },
    Device { vendor: "Clevo", family: "Barebones (Tongfang / Clevo)", kind: "Laptop", years: "2014-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor or reseller recovery tool", notes: "Many brands rebadge these boards, so the update package name may differ from the laptop brand." },
    Device { vendor: "Dell", family: "PowerEdge servers", kind: "Server", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Lifecycle controller and iDRAC recovery", notes: "Servers often use two firmware chips plus a management controller; back up both." },
    Device { vendor: "HPE", family: "ProLiant servers", kind: "Server", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "iLO and service-media recovery", notes: "Dual-chip designs keep a backup image; the management controller has its own firmware." },
    Device { vendor: "Supermicro", family: "Server and workstation boards", kind: "Server board", years: "2013-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "BIOS recovery jumper and a USB image", notes: "Socketed chips and documented recovery jumpers make external recovery straightforward." },
    Device { vendor: "Samsung", family: "Galaxy Book", kind: "Laptop", years: "2017-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery tool", notes: "Thin chassis; low-voltage firmware part." },
    Device { vendor: "Lenovo", family: "Legion gaming", kind: "Laptop", years: "2017-2024", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Large images with extra controller and graphics modules." },
    Device { vendor: "Microsoft", family: "Surface Studio / Surface Book", kind: "Desktop / laptop", years: "2015-2023", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery image on a USB stick", notes: "Soldered low-voltage chip; the recovery image also restores the UEFI settings store." },
];

pub fn vendors_present() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for d in DEVICES {
        if !v.contains(&d.vendor) {
            v.push(d.vendor);
        }
    }
    v.sort_unstable();
    v
}

pub fn search(query: &str, vendor: Option<&str>) -> Vec<&'static Device> {
    let q = query.trim().to_lowercase();
    DEVICES
        .iter()
        .filter(|d| match vendor {
            Some(v) => d.vendor == v,
            None => true,
        })
        .filter(|d| {
            q.is_empty()
                || d.vendor.to_lowercase().contains(&q)
                || d.family.to_lowercase().contains(&q)
                || d.kind.to_lowercase().contains(&q)
                || d.notes.to_lowercase().contains(&q)
                || d.recovery.to_lowercase().contains(&q)
        })
        .collect()
}

/// Devices whose typical chip size matches an image of `size_bytes`.
pub fn matching_size(size_bytes: usize) -> Vec<&'static Device> {
    let mb = (size_bytes / (1024 * 1024)) as u32;
    if mb == 0 {
        return Vec::new();
    }
    DEVICES
        .iter()
        .filter(|d| d.sizes_mb.contains(&mb))
        .collect()
}

/// Best guesses for a vendor hint found inside an image.
pub fn by_vendor_hint(hint: &str) -> Vec<&'static Device> {
    let h = hint.trim().to_lowercase();
    if h.is_empty() {
        return Vec::new();
    }
    DEVICES
        .iter()
        .filter(|d| d.vendor.to_lowercase().contains(&h) || h.contains(&d.vendor.to_lowercase()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_is_well_formed() {
        assert!(DEVICES.len() >= 30);
        for d in DEVICES {
            assert!(!d.family.is_empty());
            assert!(!d.sizes_mb.is_empty());
            assert!(VENDORS.contains(&d.vendor), "unlisted vendor {}", d.vendor);
        }
    }

    #[test]
    fn search_filters_by_vendor_and_text() {
        let dell = search("", Some("Dell"));
        assert!(!dell.is_empty());
        assert!(dell.iter().all(|d| d.vendor == "Dell"));
        assert!(!search("recovery", None).is_empty());
        assert!(search("zzzz", None).is_empty());
    }

    #[test]
    fn size_and_hint_matching_work() {
        assert!(!matching_size(16 * 1024 * 1024).is_empty());
        assert!(matching_size(0).is_empty());
        assert!(!by_vendor_hint("Lenovo").is_empty());
        assert!(by_vendor_hint("").is_empty());
    }
}
