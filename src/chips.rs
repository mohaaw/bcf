//! SPI flash chip reference: the parts that actually hold firmware, with the
//! facts printed on a datasheet — capacity, voltage, package, JEDEC ID, erase
//! geometry and what a programmer needs.
//!
//! These are public part families, not serial-numbered stock. Always confirm
//! against the marking on the chip itself; the same board can ship with more
//! than one supplier.

#[derive(Clone, Copy)]
pub struct Chip {
    pub vendor: &'static str,
    pub part: &'static str,
    /// Capacity in megabytes (1 MB = 1024 * 1024 bytes).
    pub megabytes: u32,
    pub voltage: &'static str,
    pub package: &'static str,
    /// JEDEC identification bytes as read by a programmer, e.g. "EF 40 18".
    pub jedec: &'static str,
    /// Smallest erasable block in kilobytes.
    pub sector_kb: u32,
    /// Maximum bytes in one program operation.
    pub page_bytes: u32,
    pub programmer: &'static str,
    pub notes: &'static str,
}

pub const CHIPS: &[Chip] = &[
    // Winbond
    Chip {
        vendor: "Winbond",
        part: "W25Q80DV",
        megabytes: 1,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 14",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Very common small part on embedded boards.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q16JV",
        megabytes: 2,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 15",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Often used for a second chip or an embedded controller.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q32JV",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Small laptop and mini-PC images.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q64JV",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "One of the most common 8 MB firmware parts.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q128JV",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Standard 16 MB part for Intel-descriptor images.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q256JV",
        megabytes: 32,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 40 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "32 MB images often hold two full BIOS copies.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q128FW",
        megabytes: 16,
        voltage: "1.65-1.95 V",
        package: "SOIC-8 / WSON-8",
        jedec: "EF 60 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 16 MB sibling of the W25Q128JV; check the marking — JV is 3.3 V, FW is 1.8 V.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q512JV",
        megabytes: 64,
        voltage: "2.7-3.6 V",
        package: "WSON-8",
        jedec: "EF 40 20",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Large newer boards; check address-mode support in the programmer.",
    },
    Chip {
        vendor: "Winbond",
        part: "W25Q01JV",
        megabytes: 128,
        voltage: "2.7-3.6 V",
        package: "WSON-8",
        jedec: "EF 40 21",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "High-capacity part; the programmer must support 4-byte addressing.",
    },
    // Macronix
    Chip {
        vendor: "Macronix",
        part: "MX25L8006E",
        megabytes: 1,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "C2 20 14",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older small part, common on routers and embedded boards.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L1606E",
        megabytes: 2,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "C2 20 15",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Often a second chip or controller firmware.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L3233F",
        megabytes: 4,
        voltage: "2.65-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C2 20 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Small UEFI images and embedded boards.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L6433F",
        megabytes: 8,
        voltage: "2.65-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C2 20 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Common 8 MB alternative to the Winbond part.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L12835F",
        megabytes: 16,
        voltage: "2.65-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C2 20 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Common 16 MB firmware part.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L25635F",
        megabytes: 32,
        voltage: "2.65-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C2 20 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Needs a programmer that handles 32 MB parts reliably.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25L51245G",
        megabytes: 64,
        voltage: "2.7-3.6 V",
        package: "WSON-8",
        jedec: "C2 20 1A",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Large part; 4-byte addressing required.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25U6435F",
        megabytes: 8,
        voltage: "1.65-2.0 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C2 25 37",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage part; a 3.3 V programmer can damage it.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25U12835F",
        megabytes: 16,
        voltage: "1.65-2.0 V",
        package: "WSON-8",
        jedec: "C2 25 38",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 16 MB part on thin laptops.",
    },
    Chip {
        vendor: "Macronix",
        part: "MX25U25635F",
        megabytes: 32,
        voltage: "1.65-2.0 V",
        package: "WSON-8",
        jedec: "C2 25 39",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 32 MB part; confirm the adapter before connecting.",
    },
    // GigaDevice
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q80C",
        megabytes: 1,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "C8 40 14",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Compatible footprint with common 1 MB parts.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q16C",
        megabytes: 2,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C8 40 15",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Common low-cost 2 MB part.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q32C",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C8 40 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "4 MB part found on budget boards.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q64C",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C8 40 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Very common 8 MB part.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q128C",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C8 40 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Common 16 MB part, often a drop-in alternative.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25Q256D",
        megabytes: 32,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "C8 40 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "32 MB part; check 4-byte addressing support.",
    },
    Chip {
        vendor: "GigaDevice",
        part: "GD25LQ128E",
        megabytes: 16,
        voltage: "1.65-2.0 V",
        package: "WSON-8",
        jedec: "C8 60 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 16 MB part.",
    },
    // Micron / Numonyx
    Chip {
        vendor: "Micron",
        part: "N25Q064A",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "20 BA 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older 8 MB part; several voltage options exist under this name.",
    },
    Chip {
        vendor: "Micron",
        part: "N25Q128A",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "20 BA 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB part; confirm the suffix on the marking.",
    },
    Chip {
        vendor: "Micron",
        part: "N25Q256A",
        megabytes: 32,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "20 BA 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "32 MB part; needs 4-byte addressing.",
    },
    Chip {
        vendor: "Micron",
        part: "MT25QL128ABA",
        megabytes: 16,
        voltage: "1.7-2.0 V",
        package: "WSON-8",
        jedec: "20 BA 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage part; the same JEDEC ID as the 3 V version, so read the marking.",
    },
    Chip {
        vendor: "Micron",
        part: "MT25QU256ABA",
        megabytes: 32,
        voltage: "1.7-2.0 V",
        package: "WSON-8",
        jedec: "20 BB 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 32 MB part on newer thin laptops.",
    },
    // ISSI
    Chip {
        vendor: "ISSI",
        part: "IS25LP032",
        megabytes: 4,
        voltage: "2.3-3.6 V",
        package: "SOIC-8",
        jedec: "9D 60 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Budget-board part.",
    },
    Chip {
        vendor: "ISSI",
        part: "IS25LP064",
        megabytes: 8,
        voltage: "2.3-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "9D 60 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "8 MB part.",
    },
    Chip {
        vendor: "ISSI",
        part: "IS25LP128",
        megabytes: 16,
        voltage: "2.3-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "9D 60 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB part.",
    },
    Chip {
        vendor: "ISSI",
        part: "IS25LP256",
        megabytes: 32,
        voltage: "2.3-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "9D 60 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "32 MB part; the LP256 often appears on boards that moved up from a 16 MB LP128.",
    },
    Chip {
        vendor: "ISSI",
        part: "IS25WP064",
        megabytes: 8,
        voltage: "1.65-1.95 V",
        package: "WSON-8",
        jedec: "9D 70 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 8 MB part.",
    },
    Chip {
        vendor: "ISSI",
        part: "IS25WP128",
        megabytes: 16,
        voltage: "1.65-1.95 V",
        package: "WSON-8",
        jedec: "9D 70 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 16 MB part.",
    },
    // XMC
    Chip {
        vendor: "XMC",
        part: "XM25QH32C",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "20 40 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Low-cost 4 MB part.",
    },
    Chip {
        vendor: "XMC",
        part: "XM25QH64C",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "20 40 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "8 MB part.",
    },
    Chip {
        vendor: "XMC",
        part: "XM25QH128C",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "20 40 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Common alternative 16 MB part.",
    },
    Chip {
        vendor: "XMC",
        part: "XM25QU128C",
        megabytes: 16,
        voltage: "1.65-1.95 V",
        package: "WSON-8",
        jedec: "20 41 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "1.8 V adapter required",
        notes: "Low-voltage 16 MB part.",
    },
    // Eon
    Chip {
        vendor: "Eon",
        part: "EN25Q32C",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "1C 30 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Budget-board part.",
    },
    Chip {
        vendor: "Eon",
        part: "EN25Q64",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "1C 30 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older 8 MB part.",
    },
    Chip {
        vendor: "Eon",
        part: "EN25Q128",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "1C 30 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB part.",
    },
    // Microchip / Atmel / SST
    Chip {
        vendor: "Microchip",
        part: "SST25VF016B",
        megabytes: 2,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "BF 25 41",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older part; slower erase than modern chips.",
    },
    Chip {
        vendor: "Microchip",
        part: "SST25VF032B",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "BF 25 4A",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older 4 MB part.",
    },
    Chip {
        vendor: "Microchip",
        part: "SST25VF080B",
        megabytes: 1,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "BF 25 8E",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older 1 MB part.",
    },
    Chip {
        vendor: "Microchip",
        part: "AT25SF081",
        megabytes: 1,
        voltage: "2.5-3.6 V",
        package: "SOIC-8",
        jedec: "1F 85 01",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Small embedded part.",
    },
    Chip {
        vendor: "Microchip",
        part: "AT25SF161",
        megabytes: 2,
        voltage: "2.5-3.6 V",
        package: "SOIC-8",
        jedec: "1F 86 01",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Small embedded part.",
    },
    // Infineon / Cypress / Spansion
    Chip {
        vendor: "Infineon",
        part: "S25FL064L",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "01 60 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "8 MB part; some programmers list it under Cypress.",
    },
    Chip {
        vendor: "Infineon",
        part: "S25FL128L",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "01 60 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB part.",
    },
    Chip {
        vendor: "Infineon",
        part: "S25FL256L",
        megabytes: 32,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "01 60 19",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "32 MB part; check 4-byte addressing.",
    },
    Chip {
        vendor: "Infineon",
        part: "S25FL128S",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "01 20 18",
        sector_kb: 64,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Older family with 64 KB erase blocks; some tools expect a 256 KB uniform layout.",
    },
    // Puya and Boya (common in budget boards)
    Chip {
        vendor: "Puya",
        part: "P25Q32H",
        megabytes: 4,
        voltage: "2.3-3.6 V",
        package: "SOIC-8",
        jedec: "85 60 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Budget-board part.",
    },
    Chip {
        vendor: "Puya",
        part: "P25Q64H",
        megabytes: 8,
        voltage: "2.3-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "85 60 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "8 MB budget part.",
    },
    Chip {
        vendor: "Puya",
        part: "P25Q128H",
        megabytes: 16,
        voltage: "2.3-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "85 60 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB budget part.",
    },
    Chip {
        vendor: "Boya",
        part: "BY25Q32AS",
        megabytes: 4,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "68 40 16",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "Budget-board part.",
    },
    Chip {
        vendor: "Boya",
        part: "BY25Q64AS",
        megabytes: 8,
        voltage: "2.7-3.6 V",
        package: "SOIC-8",
        jedec: "68 40 17",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "8 MB budget part.",
    },
    Chip {
        vendor: "Boya",
        part: "BY25Q128AS",
        megabytes: 16,
        voltage: "2.7-3.6 V",
        package: "SOIC-8 / WSON-8",
        jedec: "68 40 18",
        sector_kb: 4,
        page_bytes: 256,
        programmer: "3.3 V programmer",
        notes: "16 MB budget part.",
    },
];

pub fn vendors_present() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for c in CHIPS {
        if !v.contains(&c.vendor) {
            v.push(c.vendor);
        }
    }
    v.sort_unstable();
    v
}

pub fn search(query: &str, vendor: Option<&str>) -> Vec<&'static Chip> {
    let q = query.trim().to_lowercase();
    CHIPS
        .iter()
        .filter(|c| match vendor {
            Some(v) => c.vendor == v,
            None => true,
        })
        .filter(|c| {
            q.is_empty()
                || c.vendor.to_lowercase().contains(&q)
                || c.part.to_lowercase().contains(&q)
                || c.jedec.to_lowercase().contains(&q)
                || c.voltage.to_lowercase().contains(&q)
                || c.package.to_lowercase().contains(&q)
                || c.notes.to_lowercase().contains(&q)
        })
        .collect()
}

/// Chips whose capacity matches an image of `size_bytes`.
pub fn matching_size(size_bytes: usize) -> Vec<&'static Chip> {
    let mb = size_bytes / (1024 * 1024);
    if mb == 0 {
        return Vec::new();
    }
    let mut out: Vec<&'static Chip> = CHIPS
        .iter()
        .filter(|c| c.megabytes as usize == mb)
        .collect();
    out.sort_by_key(|c| (c.vendor, c.part));
    out
}

/// Chips whose JEDEC bytes match the first three bytes of the given slice.
pub fn by_jedec(id: &[u8]) -> Option<&'static Chip> {
    if id.len() < 3 {
        return None;
    }
    let want = format!("{:02X} {:02X} {:02X}", id[0], id[1], id[2]);
    CHIPS.iter().find(|c| c.jedec == want)
}

// ---------------------------------------------------------------------------
// User databases (Sprint P3): slice-based lookups + JSON overrides.
// Built-in < user; user wins on the same JEDEC id.
// ---------------------------------------------------------------------------

fn leak_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub fn vendors_present_in(chips: &[Chip]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for c in chips {
        if !v.contains(&c.vendor) {
            v.push(c.vendor);
        }
    }
    v.sort_unstable();
    v
}

pub fn search_in<'a>(chips: &'a [Chip], query: &str, vendor: Option<&str>) -> Vec<&'a Chip> {
    let q = query.trim().to_lowercase();
    chips
        .iter()
        .filter(|c| match vendor {
            Some(v) => c.vendor == v,
            None => true,
        })
        .filter(|c| {
            q.is_empty()
                || c.vendor.to_lowercase().contains(&q)
                || c.part.to_lowercase().contains(&q)
                || c.jedec.to_lowercase().contains(&q)
                || c.voltage.to_lowercase().contains(&q)
                || c.package.to_lowercase().contains(&q)
                || c.notes.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn matching_size_in(chips: &[Chip], size_bytes: usize) -> Vec<&Chip> {
    let mb = size_bytes / (1024 * 1024);
    if mb == 0 {
        return Vec::new();
    }
    let mut out: Vec<&Chip> = chips
        .iter()
        .filter(|c| c.megabytes as usize == mb)
        .collect();
    out.sort_by_key(|c| (c.vendor, c.part));
    out
}

pub fn by_jedec_in<'a>(chips: &'a [Chip], id: &[u8]) -> Option<&'a Chip> {
    if id.len() < 3 {
        return None;
    }
    let want = format!("{:02X} {:02X} {:02X}", id[0], id[1], id[2]);
    chips.iter().find(|c| c.jedec == want)
}

fn normalize_jedec(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

pub fn merge_user_chips(base: &[Chip], user: &[Chip]) -> Vec<Chip> {
    let mut out: Vec<Chip> = base.to_vec();
    for u in user {
        let key = normalize_jedec(u.jedec);
        if let Some(slot) = out
            .iter_mut()
            .find(|c| normalize_jedec(c.jedec) == key && !key.is_empty())
        {
            *slot = *u;
        } else {
            out.push(*u);
        }
    }
    out
}

/// Parse a user chips.json: an array of objects with vendor, part,
/// megabytes, voltage, package, jedec, sector_kb, page_bytes,
/// programmer, notes.
pub fn parse_user_chips(text: &str) -> Result<Vec<Chip>, String> {
    let root = crate::json::parse(text).map_err(|e| format!("chips.json: {e}"))?;
    let arr = root
        .as_arr()
        .ok_or_else(|| "chips.json must be a JSON array".to_string())?;
    let mut out = Vec::new();
    for (i, entry) in arr.iter().enumerate() {
        let get = |k: &str| {
            entry
                .get(k)
                .and_then(crate::json::Json::as_str)
                .unwrap_or("")
                .to_string()
        };
        let num = |k: &str| {
            entry
                .get(k)
                .and_then(crate::json::Json::as_u64)
                .unwrap_or(0) as u32
        };
        let vendor = get("vendor");
        let part = get("part");
        if vendor.is_empty() || part.is_empty() {
            return Err(format!("chips.json entry {i} needs vendor and part"));
        }
        out.push(Chip {
            vendor: leak_str(vendor),
            part: leak_str(part),
            megabytes: num("megabytes"),
            voltage: leak_str(get("voltage")),
            package: leak_str(get("package")),
            jedec: leak_str(normalize_jedec(&get("jedec"))),
            sector_kb: num("sector_kb"),
            page_bytes: num("page_bytes"),
            programmer: leak_str(get("programmer")),
            notes: leak_str(get("notes")),
        });
    }
    Ok(out)
}

/// Load the optional user `chips.json` from the BCF config folder.
/// Returns (entries, errors); a missing file is not an error.
pub fn load_user_from_config() -> (Vec<Chip>, Vec<String>) {
    let Some(dir) = crate::ui_kit::config_dir() else {
        return (Vec::new(), Vec::new());
    };
    let path = dir.join("chips.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => match parse_user_chips(&text) {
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
    fn chip_library_is_well_formed() {
        assert!(CHIPS.len() >= 40, "only {} chips", CHIPS.len());
        for c in CHIPS {
            assert!(!c.part.is_empty());
            assert!(volt_ok(c.voltage), "odd voltage {}", c.voltage);
            assert!(c.jedec.len() == 8, "odd jedec {} for {}", c.jedec, c.part);
            assert_eq!(c.jedec.matches(' ').count(), 2);
            assert!(c.megabytes.is_power_of_two());
            assert!(c.sector_kb > 0 && c.page_bytes > 0);
        }
    }

    fn volt_ok(v: &str) -> bool {
        v.contains('V')
    }

    #[test]
    fn parts_are_unique() {
        for (i, c) in CHIPS.iter().enumerate() {
            assert!(
                !CHIPS[..i].iter().any(|o| o.part == c.part),
                "duplicate part {}",
                c.part
            );
        }
    }

    #[test]
    fn search_and_size_matching_work() {
        assert!(!search("winbond", None).is_empty());
        assert_eq!(
            search("", Some("Winbond")).len(),
            CHIPS.iter().filter(|c| c.vendor == "Winbond").count()
        );
        assert!(search("zzzz", None).is_empty());
        assert!(!matching_size(16 * 1024 * 1024).is_empty());
        assert!(matching_size(3 * 1024 * 1024).is_empty());
    }

    #[test]
    fn jedec_lookup_finds_a_known_part() {
        let c = by_jedec(&[0xEF, 0x40, 0x18]).expect("w25q128");
        assert_eq!(c.part, "W25Q128JV");
        assert!(by_jedec(&[0x00]).is_none());
    }
}
