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
    "GL.iNet",
    "Google",
    "HP",
    "HPE",
    "Huawei",
    "Intel reference",
    "Lenovo",
    "LG",
    "Microsoft",
    "MikroTik",
    "MSI",
    "Orange Pi",
    "Panasonic",
    "Pine64",
    "Purism",
    "Razer",
    "Samsung",
    "Supermicro",
    "Synology",
    "System76",
    "Toshiba",
    "Valve",
    "Xiaomi",
];

pub const DEVICES: &[Device] = &[
    Device { vendor: "Lenovo", family: "ThinkPad T series", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from FAT32 stick with a vendor-named file", notes: "Identity data lives in a settings store inside the BIOS region; often two chips on newer boards." },
    Device { vendor: "Lenovo", family: "ThinkPad X series", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from FAT32 stick", notes: "Compact boards; the chip is frequently under the mainboard shield." },
    Device { vendor: "Lenovo", family: "IdeaPad / Yoga", kind: "Laptop", years: "2014-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor recovery utility on a stick", notes: "Embedded controller firmware is usually a separate chip." },
    Device { vendor: "Lenovo", family: "ThinkCentre desktops", kind: "Desktop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery jumper plus a stick", notes: "A header on the board exposes the chip pins on many models." },
    Device { vendor: "Dell", family: "Latitude", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Hold a key combination at power on to read a recovery file from a stick", notes: "Service tag and asset data are held in the settings store." },
    Device { vendor: "Dell", family: "XPS", kind: "Laptop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Key-combination recovery from a stick", notes: "Thin boards; the chip often sits under a heat spreader." },
    Device { vendor: "Dell", family: "OptiPlex / Precision", kind: "Desktop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery jumper plus a stick", notes: "Management Engine region is normally locked against software writes." },
    Device { vendor: "HP", family: "EliteBook", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with a vendor folder layout", notes: "Vendor firmware includes an endpoint security block that restores itself." },
    Device { vendor: "HP", family: "ProBook", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Two chips on several generations: main firmware and embedded controller." },
    Device { vendor: "HP", family: "Pavilion / Envy", kind: "Laptop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Consumer line; AMD variants use a single BIOS region." },
    Device { vendor: "HP", family: "ProDesk / EliteDesk", kind: "Desktop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick with a header file", notes: "Chip is usually accessible without removing the board." },
    Device { vendor: "Acer", family: "Aspire", kind: "Laptop", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Crisis recovery from a FAT32 stick with a fixed file name", notes: "Older models accept a plain renamed update file for recovery." },
    Device { vendor: "Acer", family: "Swift / Spin", kind: "Laptop", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Thin chassis; the chip is often beside the memory." },
    Device { vendor: "Acer", family: "Nitro / Predator", kind: "Laptop", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Gaming line; larger images because of extra graphics modules." },
    Device { vendor: "ASUS", family: "ZenBook", kind: "Laptop", years: "2014-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Recovery from a stick with a renamed update file", notes: "Some models carry the serial in a separate small store." },
    Device { vendor: "ASUS", family: "VivoBook", kind: "Laptop", years: "2014-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick", notes: "AMD variants use a single BIOS region with no descriptor." },
    Device { vendor: "ASUS", family: "ROG laptops", kind: "Laptop", years: "2015-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Recovery from a stick", notes: "Large images; several embedded controller blobs inside." },
    Device { vendor: "ASUS", family: "Mainboards (Intel)", kind: "Desktop board", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "USB port that flashes the chip with the board powered but off", notes: "The socketed chip makes external recovery easy." },
    Device { vendor: "ASUS", family: "Mainboards (AMD)", kind: "Desktop board", years: "2016-2026", layout: Layout::AmdSingle, sizes_mb: &[16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "USB flashback port", notes: "No Intel descriptor; the whole file is one BIOS region." },
    Device { vendor: "MSI", family: "Mainboards", kind: "Desktop board", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "USB flash button on higher models", notes: "AMD models use a single region layout." },
    Device { vendor: "MSI", family: "Gaming laptops", kind: "Laptop", years: "2015-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Embedded controller firmware is updated separately." },
    Device { vendor: "Gigabyte", family: "Mainboards", kind: "Desktop board", years: "2012-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8 (dual on some)", voltage: "3.3 V", recovery: "Second chip takes over when the first fails", notes: "Dual-chip boards hold a backup copy of the firmware." },
    Device { vendor: "Apple", family: "Intel MacBook Pro", kind: "Laptop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[4, 8, 16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Internet firmware restore with a prepared stick", notes: "Identity and lock state are held in dedicated EFI variables." },
    Device { vendor: "Apple", family: "Intel MacBook Air", kind: "Laptop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Firmware restore with a prepared stick", notes: "Later models add a secure enclave chip the firmware cooperates with." },
    Device { vendor: "Apple", family: "Intel iMac", kind: "Desktop", years: "2011-2020", layout: Layout::AppleEfi, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Firmware restore with a prepared stick", notes: "The chip sits behind the display assembly." },
    Device { vendor: "Toshiba", family: "Satellite / Tecra", kind: "Laptop", years: "2012-2020", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Crisis recovery from a stick", notes: "Older models keep a simple single-volume layout." },
    Device { vendor: "Fujitsu", family: "Lifebook", kind: "Laptop", years: "2012-2022", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Recovery from a stick with a fixed file name", notes: "Service data is kept in the settings store." },
    Device { vendor: "Samsung", family: "Notebook series", kind: "Laptop", years: "2012-2021", layout: Layout::IntelDescriptor, sizes_mb: &[4, 8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor update utility only", notes: "No widely documented emergency path on most models." },
    Device { vendor: "LG", family: "Gram", kind: "Laptop", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor update utility", notes: "Very thin board; the chip is hard to reach without full disassembly." },
    Device { vendor: "Razer", family: "Blade", kind: "Laptop", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Large images; several graphics and controller modules." },
    Device { vendor: "Framework", family: "Laptop 13 / 16", kind: "Laptop", years: "2021-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Documented recovery and open firmware notes from the vendor", notes: "One of the few families with public firmware documentation." },
    Device { vendor: "Intel reference", family: "NUC and reference boards", kind: "Small desktop", years: "2013-2023", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Security jumper plus a recovery file on a stick", notes: "Closest to a textbook Intel descriptor layout." },
    Device { vendor: "AMD reference", family: "Embedded and reference boards", kind: "Board", years: "2015-2026", layout: Layout::AmdSingle, sizes_mb: &[8, 16, 32], package: "SOIC-8", voltage: "3.3 V / 1.8 V", recovery: "External programmer", notes: "A directory table near the start replaces the Intel descriptor." },
    Device { vendor: "Intel reference", family: "Industrial / embedded modules", kind: "Module", years: "2014-2026", layout: Layout::Embedded, sizes_mb: &[4, 8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "External programmer", notes: "Often a single firmware volume with no descriptor." },
    // --- Broader device coverage ------------------------------------------
    Device { vendor: "Microsoft", family: "Surface Pro / Laptop", kind: "Laptop / tablet", years: "2015-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery image on a USB stick", notes: "The chip is soldered and usually under the display or a shield; low-voltage part, so use a 1.8 V adapter." },
    Device { vendor: "Google", family: "Chromebook (coreboot)", kind: "Laptop", years: "2014-2026", layout: Layout::Embedded, sizes_mb: &[8, 16], package: "WSON-8", voltage: "1.8 V", recovery: "Recovery media made with the vendor tool", notes: "Coreboot with a depthcharge payload; the write-protect screw or switch must be released before a software write." },
    Device { vendor: "Valve", family: "Steam Deck", kind: "Handheld", years: "2022-2026", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "SteamOS recovery image on a USB-C stick", notes: "AMD platform with a service processor; the chip sits under a shield on the mainboard." },
    Device { vendor: "ASUS", family: "ROG Ally", kind: "Handheld", years: "2023-2026", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor cloud recovery or USB image", notes: "AMD platform; treat the firmware as vendor-signed and keep a full backup." },
    Device { vendor: "Huawei", family: "MateBook", kind: "Laptop", years: "2017-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V / 3.3 V", recovery: "Vendor recovery tool", notes: "Thin chassis; confirm the chip voltage from the marking before connecting a clip." },
    Device { vendor: "Xiaomi", family: "Mi Notebook / RedmiBook", kind: "Laptop", years: "2017-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery tool", notes: "Budget-to-mid laptops; the same family can ship with different chips." },
    Device { vendor: "System76", family: "Laptops and desktops (coreboot)", kind: "Laptop / desktop", years: "2015-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "Documented firmware update and recovery tools", notes: "Ships with open firmware; the vendor publishes update and recovery instructions." },
    Device { vendor: "Purism", family: "Librem (coreboot / PureBoot)", kind: "Laptop", years: "2017-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "3.3 V", recovery: "Documented firmware reflash procedure", notes: "Open firmware with a measured-boot option; recovery needs the documented procedure." },
    Device { vendor: "Panasonic", family: "Toughbook", kind: "Rugged laptop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor recovery media", notes: "Rugged chassis with serviceable boards; the chip is usually reachable after the bottom cover." },
    Device { vendor: "Clevo", family: "Barebones (Tongfang / Clevo)", kind: "Laptop", years: "2014-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor or reseller recovery tool", notes: "Many brands rebadge these boards, so the update package name may differ from the laptop brand." },
    Device { vendor: "Dell", family: "PowerEdge servers", kind: "Server", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Lifecycle controller and iDRAC recovery", notes: "Servers often use two firmware chips plus a management controller; back up both." },
    Device { vendor: "HPE", family: "ProLiant servers", kind: "Server", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "iLO and service-media recovery", notes: "Dual-chip designs keep a backup image; the management controller has its own firmware." },
    Device { vendor: "Supermicro", family: "Server and workstation boards", kind: "Server board", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8 (often socketed)", voltage: "3.3 V", recovery: "BIOS recovery jumper and a USB image", notes: "Socketed chips and documented recovery jumpers make external recovery straightforward." },
    Device { vendor: "Samsung", family: "Galaxy Book", kind: "Laptop", years: "2017-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery tool", notes: "Thin chassis; low-voltage firmware part." },
    Device { vendor: "Lenovo", family: "Legion gaming", kind: "Laptop", years: "2017-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Large images with extra controller and graphics modules." },
    Device { vendor: "Microsoft", family: "Surface Studio / Surface Book", kind: "Desktop / laptop", years: "2015-2023", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery image on a USB stick", notes: "Soldered low-voltage chip; the recovery image also restores the UEFI settings store." },
    Device { vendor: "Framework", family: "Laptop 16", kind: "Laptop", years: "2023-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Documented recovery and open firmware notes from the vendor", notes: "Modular design; the chip is reachable with the mainboard out and the vendor documents the layout." },
    Device { vendor: "Valve", family: "Steam Deck OLED", kind: "Handheld", years: "2023-2026", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "SteamOS recovery image on a USB-C stick", notes: "Same AMD platform family as the LCD model; low-voltage part under a shield." },
    Device { vendor: "Lenovo", family: "Legion Go", kind: "Handheld", years: "2023-2026", layout: Layout::AmdSingle, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery tool", notes: "AMD handheld; keep a full backup because the firmware is signed." },
    Device { vendor: "ASUS", family: "ROG Ally X", kind: "Handheld", years: "2024", layout: Layout::AmdSingle, sizes_mb: &[16], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor cloud recovery or USB image", notes: "AMD handheld; the chip is under a shield on the mainboard." },
    Device { vendor: "HP", family: "OMEN laptops", kind: "Laptop", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Gaming line with large images; the embedded controller is usually a second chip." },
    Device { vendor: "ASUS", family: "TUF Gaming", kind: "Laptop / desktop board", years: "2016-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8 / SOIC-8", voltage: "3.3 V", recovery: "USB flashback on boards that have it", notes: "AMD variants use a single BIOS region; Intel variants keep the descriptor layout." },
    Device { vendor: "Dell", family: "Inspiron", kind: "Laptop", years: "2013-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Key combination recovery from a stick", notes: "Consumer line; service tag and asset data stay in the settings store." },
    Device { vendor: "Acer", family: "Chromebook", kind: "Laptop", years: "2016-2026", layout: Layout::Embedded, sizes_mb: &[8, 16], package: "WSON-8", voltage: "1.8 V", recovery: "ChromeOS recovery media made with the vendor tool", notes: "Coreboot with a depthcharge payload; write protection must be released before a software write." },
    Device { vendor: "Microsoft", family: "Surface Laptop Studio", kind: "Laptop", years: "2021-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "1.8 V", recovery: "Vendor recovery image on a USB stick", notes: "Soldered low-voltage chip under the display assembly." },
    Device { vendor: "GL.iNet", family: "Travel routers (OpenWrt)", kind: "Router / appliance", years: "2017-2026", layout: Layout::Embedded, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "U-Boot web recovery or TFTP", notes: "OpenWrt devices with a single SPI chip; the vendor and community publish flash layouts." },
    Device { vendor: "MikroTik", family: "RouterBOARD", kind: "Router / appliance", years: "2012-2026", layout: Layout::Embedded, sizes_mb: &[16, 32], package: "SOIC-8", voltage: "3.3 V", recovery: "Netinstall over Ethernet", notes: "RouterOS appliances; keep the licence and identity data in mind before swapping an image." },
    Device { vendor: "Synology", family: "DiskStation NAS", kind: "NAS", years: "2013-2026", layout: Layout::Embedded, sizes_mb: &[8, 16], package: "SOIC-8", voltage: "3.3 V", recovery: "Vendor assistant tool over the network", notes: "The firmware chip is separate from the disks; back it up before any update experiment." },
    Device { vendor: "Pine64", family: "PineBook / RockPro64", kind: "Laptop / board", years: "2016-2026", layout: Layout::Embedded, sizes_mb: &[4, 8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "SD-card boot and documented reflash procedure", notes: "Open ARM boards; the firmware is often U-Boot plus a small bootloader area." },
    Device { vendor: "Orange Pi", family: "Single-board computers", kind: "Board", years: "2015-2026", layout: Layout::Embedded, sizes_mb: &[4, 8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V / 1.8 V", recovery: "SD-card boot and vendor images", notes: "ARM boards with U-Boot; the same board name can ship with different flash chips." },
    // --- 2024-2026 HP / Dell / Lenovo families -----------------------------
    Device { vendor: "HP", family: "EliteBook X G1i (AI PC)", kind: "Laptop", years: "2025-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with the vendor folder layout", notes: "Business line with Sure Start protection: edited ME/BIOS may be reverted automatically. CSME 18-21 class firmware (Intel) on G1i models." },
    Device { vendor: "HP", family: "EliteBook X G1a (AMD)", kind: "Laptop", years: "2025-2026", layout: Layout::AmdSingle, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with the vendor folder layout", notes: "AMD variant of the EliteBook X line; single-region layout with no Intel descriptor. Sure Start protection still applies." },
    Device { vendor: "HP", family: "EliteBook 8 G1i", kind: "Laptop", years: "2025-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with the vendor folder layout", notes: "Renamed business line replacing numbered EliteBook generations; BID-named BIOS updates from SoftPaq packages." },
    Device { vendor: "HP", family: "ZBook Fury G11", kind: "Mobile workstation", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Workstation line with large images and a separate embedded controller chip on several configurations." },
    Device { vendor: "HP", family: "OMEN 16 (2024-2025)", kind: "Gaming laptop", years: "2024-2025", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Gaming line; Intel variants keep the descriptor layout, AMD variants use a single BIOS region with EC firmware inside." },
    Device { vendor: "HP", family: "OMEN 17 (2024-2025)", kind: "Gaming laptop", years: "2024-2025", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick", notes: "Large-chassis gaming line; large images because of extra graphics and controller modules." },
    Device { vendor: "Dell", family: "Latitude 5430 / 7450 / 7650", kind: "Laptop", years: "2022-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Ctrl+Esc recovery reading BIOS_IMG.rcv from a FAT32 stick", notes: "Updates ship as signed DUP executables; BIOS_IMG.rcv recovery images carry the same payload. Service tag lives in the settings store." },
    Device { vendor: "Dell", family: "Dell Pro 14 / Pro 16", kind: "Laptop", years: "2025-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Ctrl+Esc recovery reading BIOS_IMG.rcv from a FAT32 stick", notes: "Rebranded business line replacing Latitude naming; signed DUP updates and RCV recovery images." },
    Device { vendor: "Dell", family: "XPS 14 (9440) / XPS 16 (9640)", kind: "Laptop", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Key-combination recovery from a stick (BIOS_IMG.rcv)", notes: "Thin boards; the recovery image is often byte-identical to the payload inside the update executable." },
    Device { vendor: "Dell", family: "Precision 5690", kind: "Mobile workstation", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Ctrl+Esc recovery reading BIOS_IMG.rcv from a FAT32 stick", notes: "Workstation graphics models; large firmware images with several extra modules." },
    Device { vendor: "Dell", family: "Inspiron 3530 / 5440", kind: "Laptop", years: "2023-2026", layout: Layout::IntelDescriptor, sizes_mb: &[8, 16], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Key-combination recovery from a stick", notes: "Consumer line with Intel and AMD variants; AMD models use a single BIOS region." },
    Device { vendor: "Lenovo", family: "ThinkPad X1 Carbon G12 / G13", kind: "Laptop", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a FAT32 stick with a vendor-named file", notes: "Updates are LVFS/fwupd signed capsules on many configs; Boot Guard and Computrace presence is flagged on the capsule listing." },
    Device { vendor: "Lenovo", family: "ThinkPad T14 Gen 5 / Gen 6", kind: "Laptop", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a FAT32 stick with a vendor-named file", notes: "Intel and AMD variants exist; settings and password variables live in the UEFI variable store." },
    Device { vendor: "Lenovo", family: "ThinkPad P14s Gen 5", kind: "Mobile workstation", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Crisis recovery from a FAT32 stick with a vendor-named file", notes: "Workstation sibling of the T14 line; Intel and AMD variants." },
    Device { vendor: "Lenovo", family: "ThinkBook 14 / 16 G7", kind: "Laptop", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "SOIC-8 / WSON-8", voltage: "3.3 V", recovery: "Vendor recovery utility on a stick", notes: "Business line with Intel and AMD variants; capsules are signed (Boot Guard class protection)." },
    Device { vendor: "Lenovo", family: "Legion 5 / Legion 7 (2024-2025)", kind: "Gaming laptop", years: "2024-2025", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool", notes: "Gaming line including Slim/Pro variants; large images, EC firmware may live inside the BIOS image on AMD models." },
    Device { vendor: "Lenovo", family: "Yoga Slim 7i", kind: "Laptop", years: "2024-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery utility on a stick", notes: "Thin consumer line; verify chip voltage from the marking (1.8 V parts appear on some variants)." },
    Device { vendor: "Gigabyte", family: "AORUS gaming laptops", kind: "Laptop", years: "2018-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Vendor recovery tool from a stick", notes: "Gaming line from the mainboard maker; embedded-controller firmware usually travels inside the BIOS image." },
    Device { vendor: "HP", family: "Victus gaming", kind: "Laptop", years: "2021-2026", layout: Layout::IntelDescriptor, sizes_mb: &[16, 32], package: "WSON-8", voltage: "3.3 V", recovery: "Emergency recovery from a stick with a vendor folder layout", notes: "Consumer gaming sibling of the OMEN line; treat the image as signed until proven otherwise." },
];

/// The companies that actually write PC firmware, and how to tell them apart.
pub struct BiosMaker {
    pub name: &'static str,
    pub company: &'static str,
    pub era: &'static str,
    pub layout: &'static str,
    pub identify: &'static str,
    pub notes: &'static str,
}

pub const BIOS_MAKERS: &[BiosMaker] = &[
    BiosMaker {
        name: "AMI Aptio",
        company: "American Megatrends (AMI)",
        era: "2008-now",
        layout: "UEFI volumes, usually inside an Intel descriptor",
        identify: "Aptio, AMITSE and American Megatrends strings; many compressed volumes",
        notes: "The most common PC firmware. Settings live in the NVRAM store inside the BIOS region; updates are often .cap or .rom files.",
    },
    BiosMaker {
        name: "AMI legacy (AMIBIOS)",
        company: "American Megatrends (AMI)",
        era: "1990s-2010s",
        layout: "One compressed blob with a boot block near the end",
        identify: "AMIBIOS and American Megatrends strings; no UEFI volumes",
        notes: "Older images often have a 64 KB or 128 KB boot block at the top of the chip. Keep it intact when swapping the main block.",
    },
    BiosMaker {
        name: "Insyde H2O",
        company: "Insyde Software",
        era: "2005-now",
        layout: "UEFI volumes, Intel descriptor on Intel machines",
        identify: "InsydeH2O and H2O Setup strings; DXE and PEI volumes",
        notes: "Common on Acer, HP consumer, Lenovo consumer and many tablets. Update packages are often .fd or a vendor .exe.",
    },
    BiosMaker {
        name: "Phoenix SecureCore",
        company: "Phoenix Technologies",
        era: "2005-now",
        layout: "UEFI volumes, Intel descriptor on Intel machines",
        identify: "SecureCore, Phoenix Technologies and Phoenix SCT strings",
        notes: "Used by Dell, Fujitsu and several OEMs. Some images keep a legacy compatibility block beside the UEFI body.",
    },
    BiosMaker {
        name: "Award / Phoenix Award",
        company: "Award Software (later Phoenix)",
        era: "1990s-2010s",
        layout: "One compressed blob plus a boot block",
        identify: "Award Modular BIOS and Award Software strings",
        notes: "Very common on older desktops. The boot block at the top is what makes a failed flash recoverable from a floppy or stick.",
    },
    BiosMaker {
        name: "Byosoft",
        company: "Byosoft",
        era: "2010-now",
        layout: "UEFI volumes",
        identify: "Byosoft strings and module names",
        notes: "Mostly seen on Chinese-brand laptops and small boards. Treat the update package format as vendor-specific.",
    },
    BiosMaker {
        name: "Coreboot",
        company: "Coreboot project (open source)",
        era: "2000-now",
        layout: "CBFS container, sometimes with a UEFI payload",
        identify: "coreboot and depthcharge strings; CBFS headers",
        notes: "Open firmware used by Chromebooks, System76, Purism and some servers. It is the easiest family to inspect because the source is public.",
    },
    BiosMaker {
        name: "Apple EFI",
        company: "Apple",
        era: "2006-now",
        layout: "Apple EFI container, Intel Macs use descriptor regions",
        identify: "Apple Inc, MacBook and iMac strings",
        notes: "Identity and lock state live in dedicated EFI variables. Keep an untouched backup; Apple firmware checks its own signatures.",
    },
    BiosMaker {
        name: "Microsoft UEFI",
        company: "Microsoft",
        era: "2012-now",
        layout: "UEFI volumes inside an Intel descriptor",
        identify: "Microsoft Corporation strings; Surface module names",
        notes: "Seen on Surface devices. The chip is often a low-voltage soldered part, so use the correct adapter.",
    },
    BiosMaker {
        name: "EDK II",
        company: "TianoCore community",
        era: "2007-now",
        layout: "UEFI volumes",
        identify: "EDK II strings and standard TianoCore module names",
        notes: "The open reference implementation that many vendors build on. A pure EDK II image is the easiest UEFI to learn from.",
    },
    BiosMaker {
        name: "U-Boot",
        company: "Das U-Boot project (open source)",
        era: "2000-now",
        layout: "Single blob, often on embedded boards",
        identify: "U-Boot strings and version banner",
        notes: "Common on ARM boards, routers and appliances. Usually no UEFI volumes and no Intel descriptor.",
    },
];

pub fn bios_makers(query: &str) -> Vec<&'static BiosMaker> {
    let q = query.trim().to_lowercase();
    BIOS_MAKERS
        .iter()
        .filter(|m| {
            q.is_empty()
                || m.name.to_lowercase().contains(&q)
                || m.company.to_lowercase().contains(&q)
                || m.layout.to_lowercase().contains(&q)
                || m.identify.to_lowercase().contains(&q)
                || m.notes.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn vendors_present() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = VENDORS
        .iter()
        .filter(|vendor| DEVICES.iter().any(|d| d.vendor == **vendor))
        .copied()
        .collect();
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
/// Kept as library API for hint-driven device suggestions.
#[allow(dead_code)]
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

// ---------------------------------------------------------------------------
// User databases (Sprint P3): slice-based lookups + JSON overrides.
// Built-in < user; user wins on the same (vendor, family) key.
// ---------------------------------------------------------------------------

fn leak_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub fn vendors_present_in(devices: &[Device]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for d in devices {
        if !v.contains(&d.vendor) {
            v.push(d.vendor);
        }
    }
    v.sort_unstable();
    v
}

pub fn search_in<'a>(devices: &'a [Device], query: &str, vendor: Option<&str>) -> Vec<&'a Device> {
    let q = query.trim().to_lowercase();
    devices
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

pub fn matching_size_in(devices: &[Device], size_bytes: usize) -> Vec<&Device> {
    let mb = (size_bytes / (1024 * 1024)) as u32;
    if mb == 0 {
        return Vec::new();
    }
    devices
        .iter()
        .filter(|d| d.sizes_mb.contains(&mb))
        .collect()
}

pub fn by_vendor_hint_in<'a>(devices: &'a [Device], hint: &str) -> Vec<&'a Device> {
    let h = hint.trim().to_lowercase();
    if h.is_empty() {
        return Vec::new();
    }
    devices
        .iter()
        .filter(|d| d.vendor.to_lowercase().contains(&h) || h.contains(&d.vendor.to_lowercase()))
        .collect()
}

pub fn merge_user_devices(base: &[Device], user: &[Device]) -> Vec<Device> {
    let mut out: Vec<Device> = base.to_vec();
    for u in user {
        if let Some(slot) = out.iter_mut().find(|d| {
            d.vendor.eq_ignore_ascii_case(u.vendor) && d.family.eq_ignore_ascii_case(u.family)
        }) {
            *slot = *u;
        } else {
            out.push(*u);
        }
    }
    out
}

pub fn layout_from_str(text: &str) -> Option<Layout> {
    let t = text.trim();
    Some(match t {
        "IntelDescriptor" | "Intel descriptor + regions" => Layout::IntelDescriptor,
        "AmdSingle" | "Single BIOS region (AMD style)" => Layout::AmdSingle,
        "AppleEfi" | "Apple EFI layout" => Layout::AppleEfi,
        "Embedded" | "Embedded / single volume" => Layout::Embedded,
        _ => return None,
    })
}

/// Parse a user devices.json: an array of objects with vendor, family,
/// kind, years, layout, sizes_mb, package, voltage, recovery, notes.
/// Missing string fields default to "" (vendor/family are required).
pub fn parse_user_devices(text: &str) -> Result<Vec<Device>, String> {
    let root = crate::json::parse(text).map_err(|e| format!("devices.json: {e}"))?;
    let arr = root
        .as_arr()
        .ok_or_else(|| "devices.json must be a JSON array".to_string())?;
    let mut out = Vec::new();
    for (i, entry) in arr.iter().enumerate() {
        let get = |k: &str| {
            entry
                .get(k)
                .and_then(crate::json::Json::as_str)
                .unwrap_or("")
                .to_string()
        };
        let vendor = get("vendor");
        let family = get("family");
        if vendor.is_empty() || family.is_empty() {
            return Err(format!("devices.json entry {i} needs vendor and family"));
        }
        let layout_text = get("layout");
        let layout = if layout_text.is_empty() {
            Layout::Embedded
        } else {
            layout_from_str(&layout_text).ok_or_else(|| {
                format!("devices.json entry {i} has unknown layout '{layout_text}'")
            })?
        };
        let sizes: Vec<u32> = match entry.get("sizes_mb") {
            Some(crate::json::Json::Arr(items)) => items
                .iter()
                .filter_map(crate::json::Json::as_u64)
                .map(|n| n as u32)
                .collect(),
            _ => Vec::new(),
        };
        let sizes_mb: &'static [u32] = Box::leak(sizes.into_boxed_slice());
        out.push(Device {
            vendor: leak_str(vendor),
            family: leak_str(family),
            kind: leak_str(get("kind")),
            years: leak_str(get("years")),
            layout,
            sizes_mb,
            package: leak_str(get("package")),
            voltage: leak_str(get("voltage")),
            recovery: leak_str(get("recovery")),
            notes: leak_str(get("notes")),
        });
    }
    Ok(out)
}

/// Load the optional user `devices.json` from the BCF config folder.
/// Returns (entries, errors); a missing file is not an error.
pub fn load_user_from_config() -> (Vec<Device>, Vec<String>) {
    let Some(dir) = crate::ui_kit::config_dir() else {
        return (Vec::new(), Vec::new());
    };
    let path = dir.join("devices.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => match parse_user_devices(&text) {
            Ok(v) => (v, Vec::new()),
            Err(e) => (Vec::new(), vec![format!("{}: {e}", path.display())]),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), Vec::new()),
        Err(e) => (Vec::new(), vec![format!("{}: {e}", path.display())]),
    }
}

// ---------------------------------------------------------------------------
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
    fn bios_maker_reference_is_well_formed() {
        assert!(BIOS_MAKERS.len() >= 8);
        for m in BIOS_MAKERS {
            assert!(!m.name.is_empty());
            assert!(!m.identify.is_empty());
        }
        assert!(!bios_makers("insyde").is_empty());
        assert!(bios_makers("zzzz").is_empty());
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
    fn new_2025_families_are_present() {
        for q in [
            "EliteBook X G1i",
            "EliteBook X G1a",
            "EliteBook 8 G1i",
            "ZBook Fury G11",
            "OMEN 16",
            "9440",
            "9640",
            "Precision 5690",
            "X1 Carbon G12",
            "T14 Gen 5",
            "P14s Gen 5",
            "ThinkBook 14",
            "Legion 5",
            "Yoga Slim 7i",
            "Dell Pro 14",
        ] {
            assert!(!search(q, None).is_empty(), "missing family for query {q}");
        }
        assert!(DEVICES
            .iter()
            .any(|d| d.years.contains("2025") || d.years.contains("2026")));
    }

    #[test]
    fn size_and_hint_matching_work() {
        assert!(!matching_size(16 * 1024 * 1024).is_empty());
        assert!(matching_size(0).is_empty());
        assert!(!by_vendor_hint("Lenovo").is_empty());
        assert!(by_vendor_hint("").is_empty());
    }
}
