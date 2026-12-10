//! Built-in knowledge base: plain-language explanations of firmware topics,
//! safe-practice guidance and a glossary. No network access, all offline.

#[derive(Clone, Copy)]
pub struct Article {
    pub title: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub body: &'static [&'static str],
}

pub struct Term {
    pub term: &'static str,
    pub meaning: &'static str,
}

pub const CATEGORIES: &[&str] = &[
    "Basics", "Layout", "Hardware", "Flashing", "Recovery", "Security", "Privacy", "Workflow",
];

pub const ARTICLES: &[Article] = &[
    Article {
        title: "What a BIOS image actually is",
        category: "Basics",
        summary: "A firmware dump is a byte-for-byte copy of the chip that starts your machine.",
        body: &[
            "The chip on the mainboard holds the first code a computer runs. A dump (often called a BIOS file, a bin or a ROM) is a copy of every byte on that chip, in order.",
            "Because it is an exact copy, its size matches the chip: 2, 4, 8, 16 or 32 megabytes are the common sizes. A file that is not close to one of those sizes is usually an update package, not a raw dump.",
            "Inside the dump there are areas with different jobs: setup code, settings storage, a service processor image, and on many machines a network controller area.",
            "This app only reads the file you open. It never talks to the chip, and it never writes to your hardware.",
        ],
    },
    Article {
        title: "Legacy BIOS versus UEFI",
        category: "Basics",
        summary: "Old firmware was one block of code; modern firmware is a small filesystem.",
        body: &[
            "Older machines used a single compressed blob with a 16-bit boot block at the very end of the chip.",
            "Modern machines use UEFI, which stores many small files inside containers called firmware volumes. Each file has its own identifier, type and checksum.",
            "That is why this app shows a tree for UEFI images: volumes at the top, then the files inside them.",
            "An image can contain both: a UEFI body plus a compatibility module that behaves like the old BIOS.",
        ],
    },
    Article {
        title: "Reading the region map",
        category: "Layout",
        summary: "Intel-style images start with a descriptor that names each area of the chip.",
        body: &[
            "On most Intel-based machines the first 4 kilobytes of the chip are a flash descriptor: a small table that says where each region starts and ends.",
            "Typical regions are Descriptor, BIOS, Management Engine, Gigabit Ethernet, Platform Data, and on newer parts several Embedded Controller or Innovation Engine areas.",
            "A region whose end is before its start is marked unused. The app hides those and warns when a region runs past the end of the file.",
            "AMD-based and Apple machines have no such descriptor, so the whole file is treated as one BIOS region.",
        ],
    },
    Article {
        title: "Which region holds your serial number",
        category: "Layout",
        summary: "Service data usually lives in a small settings area, not in the main code.",
        body: &[
            "Serial numbers, model names and UUIDs are normally kept in a non-volatile settings store inside the BIOS region.",
            "When a board is repaired and the chip is replaced, that store is often the only part that needs to be carried across from the old chip.",
            "The app's text search shows readable strings with their position, which is the quickest way to see whether an image still carries identity data.",
            "Treat any identity data you find as personal information: do not publish dumps that contain it.",
        ],
    },
    Article {
        title: "Making a backup before anything else",
        category: "Flashing",
        summary: "Two matching reads of the original chip are the only safety net that works.",
        body: &[
            "Read the chip twice with your programmer and compare both files. If they differ, the clip is not making good contact and nothing you flash will be reliable.",
            "This app's compare screen does exactly that comparison and lists every block that differs.",
            "Keep the backup somewhere other than the machine you are working on.",
            "Only after two identical reads should you consider writing anything.",
        ],
    },
    Article {
        title: "Why a write can be refused",
        category: "Flashing",
        summary: "Protected ranges, descriptor permissions and a locked configuration all block writes.",
        body: &[
            "The descriptor carries permission bits that say which part of the system may write to which region. A locked descriptor stops software updates to the Management Engine area.",
            "Protected range registers set by the running firmware can also refuse writes while the machine is on.",
            "An external programmer with the machine powered off ignores all of that, which is why hardware flashing is the fallback when software flashing fails.",
            "Vendor-signed firmware still has to be valid, so a hardware write does not let you run arbitrary code on a machine with verified boot.",
        ],
    },
    Article {
        title: "Recovering a machine that will not start",
        category: "Recovery",
        summary: "Most vendors keep an emergency path that reads a named file from a USB stick.",
        body: &[
            "Many desktops and laptops look for a specific file name on a FAT32 stick when a key combination is held at power on.",
            "The file name and the key combination differ per vendor; the device list in this app records the ones that are publicly documented.",
            "If no emergency path exists, the chip has to be written with an external programmer.",
            "Before any recovery attempt, check the image you intend to write: the app shows the size, the volumes and the warnings it found.",
        ],
    },
    Article {
        title: "Signatures, keys and verified boot",
        category: "Security",
        summary: "Modern firmware checks itself, so edited images are often rejected.",
        body: &[
            "Boot Guard and similar schemes store a key fingerprint in the chipset. Firmware that does not match is refused before it runs.",
            "Secure Boot works a level higher: it checks the operating system loader, not the firmware itself.",
            "Because of this, editing a modern image usually produces something that will not boot. Use this app to understand an image, not to defeat its protections.",
            "If a machine is locked by a vendor service password, the lawful route is the vendor or an authorised repairer.",
        ],
    },
    Article {
        title: "A safe way to work",
        category: "Workflow",
        summary: "Open, inspect, extract, compare, and keep notes of every step.",
        body: &[
            "Open the image and read the overview: size, detected type, vendor hints and warnings.",
            "Look at the region map and the volume tree to see what the image is made of.",
            "Extract only the regions you need; every extraction writes a new file and never changes the original.",
            "Compare any modified file against your backup before you consider writing it anywhere.",
            "Export the report so you have a record of what the image looked like on the day you worked on it.",
        ],
    },
    Article {
        title: "Chip sizes, packages and clips",
        category: "Workflow",
        summary: "Most firmware chips are 8-pin SPI parts in one of two package styles.",
        body: &[
            "SOIC-8 is the wide surface-mount package a test clip fits easily. WSON-8 is a flat package with no legs, where a clip usually will not grip.",
            "Chips of 1.8 volts and 3.3 volts both exist. Using the wrong voltage can destroy the part, so read the number printed on the chip first.",
            "Larger boards sometimes use two chips; the firmware is then split across both.",
            "The app reports the file size so you can check it against the chip you actually have.",
        ],
    },
    Article {
        title: "Update packages versus raw dumps",
        category: "Basics",
        summary: "An update file is not the same thing as a copy of the chip, even when both end in .bin.",
        body: &[
            "A raw dump is a byte-for-byte copy of the whole chip: descriptor, BIOS, management engine and settings areas together.",
            "A vendor update is usually an executable or a cabinet that contains one or more firmware pieces, sometimes compressed, sometimes wrapped in a capsule with a header.",
            "Writing an update file directly to a chip rarely works: it is often smaller, and it may not include the descriptor or the settings store.",
            "Use the stock builder to pull a candidate out of a package, then check its size and region map before treating it as a full image.",
        ],
    },
    Article {
        title: "Checksums, hashes and signatures",
        category: "Basics",
        summary: "A checksum catches damage; a hash identifies a file; a signature decides whether firmware may run.",
        body: &[
            "A checksum is a small number calculated from the bytes. Firmware volumes store one so the next stage can notice accidental corruption.",
            "A hash such as SHA-256 is a long fingerprint. Two files with the same fingerprint are identical, which is why a backup is often recorded by its hash.",
            "A signature is different: it proves the image came from a key the machine trusts. Editing an image breaks the signature even when every checksum is repaired.",
            "This app can show checksums and rebuild volume checksums, but it cannot create a vendor signature. Do not expect a signed machine to accept an edited image.",
        ],
    },
    Article {
        title: "AMD and Apple firmware layouts",
        category: "Layout",
        summary: "Not every machine starts with an Intel descriptor.",
        body: &[
            "AMD platforms usually put a directory table near the start of the chip and keep the BIOS in one large region. There is no Intel flash descriptor, so the region screen may show nothing.",
            "Apple Intel Macs use an EFI layout with its own containers and a firmware map. Identity, lock state and boot policy live in dedicated variables.",
            "Treat an unknown layout as a single image: use the text search, the volume tree and the compare screen instead of relying on region names.",
            "When in doubt, compare a known-good dump of the same model against the one you are examining.",
        ],
    },
    Article {
        title: "Dual-chip and split firmware",
        category: "Layout",
        summary: "Some boards keep two copies, or split the firmware across two chips.",
        body: &[
            "A dual-BIOS board holds a main image and a backup. The backup may be a full copy or only the BIOS region.",
            "A split design puts the system firmware on one chip and the embedded controller or a second BIOS on another. A single dump then looks incomplete.",
            "Before replacing a chip, read every firmware chip on the board and label the files by chip position.",
            "This app can split a combined dump at a detected BIOS volume, but it cannot tell which physical chip a region came from.",
        ],
    },
    Article {
        title: "Settings stores: NVRAM, DMI and SMBIOS",
        category: "Layout",
        summary: "Serial numbers, boot entries and setup options live in small stores, not in the main code.",
        body: &[
            "NVRAM is the variable store used by UEFI. It holds boot entries, setup options and sometimes a setup password flag.",
            "DMI and SMBIOS tables hold the machine's identity: manufacturer, model, serial number and UUID. Some vendors keep a second copy in a protected area.",
            "Clearing NVRAM resets settings but does not change the firmware code. Replacing identity text changes only the bytes you name, and the image keeps its size.",
            "Keep a copy of any identity data before you change it; it is often needed for warranty or service records.",
        ],
    },
    Article {
        title: "The Management Engine, in plain words",
        category: "Security",
        summary: "A small computer inside the chipset that runs beside the main processor.",
        body: &[
            "Intel calls it the Management Engine; older or smaller versions are TXE and CSME. It has its own firmware, stored in its own region.",
            "It provides remote management, boot measurement and some power features. It keeps running while the main processor is off in low-power states.",
            "Disabling it is a common repair and privacy request. The usual method sets a strap bit that tells the chipset to hold the engine in reset at boot.",
            "Erasing the region without a matching replacement can stop the machine from starting, so always build a new file and keep the original.",
            "Vendors increasingly sign the engine firmware. On those machines the strap method may be ignored, and the app says so instead of promising a result.",
        ],
    },
    Article {
        title: "1.8 V and 3.3 V chips: the adapter rule",
        category: "Hardware",
        summary: "The most common way to destroy a firmware chip is to power it at the wrong voltage.",
        body: &[
            "A 3.3 V programmer connected directly to a 1.8 V part can damage it immediately. Use a proper 1.8 V adapter, not a resistor divider.",
            "The voltage is printed on the chip or encoded in the part number. Check it with a magnifier before attaching a clip.",
            "Some programmers detect the voltage automatically; many cheap ones do not. Never assume.",
            "The chip reference in this app lists the voltage and the adapter each part needs.",
        ],
    },
    Article {
        title: "Reading the part number on a flash chip",
        category: "Hardware",
        summary: "The marking tells you the maker, capacity and often the voltage family.",
        body: &[
            "The first line is usually the maker and family, for example W25Q128 or MX25L128. The number in the middle is the capacity: 64 means 8 MB, 128 means 16 MB, 256 means 32 MB.",
            "A suffix such as JV, F, C or E identifies the revision and package. It matters for timing and for programmer support.",
            "A letter U or L in the family (MX25U, IS25WP, GD25LQ) usually means a low-voltage 1.8 V part.",
            "The app's chip library lists common parts with capacity, voltage, package, JEDEC ID and erase geometry.",
        ],
    },
    Article {
        title: "Programmers, clips and good contact",
        category: "Hardware",
        summary: "Two identical reads prove the connection; one read proves nothing.",
        body: &[
            "A test clip only works on packages with accessible legs. WSON and BGA parts usually need the board removed or a different probe.",
            "Clean the chip, seat the clip straight, and avoid powering the board while the programmer is attached.",
            "Read twice and compare. A single flipped bit means the clip moved, the voltage sagged or the chip is failing.",
            "If reads keep differing, lower the programmer speed and try again before assuming the chip is bad.",
        ],
    },
    Article {
        title: "Sharing a dump without leaking identity",
        category: "Privacy",
        summary: "A firmware dump is also a record of the machine and sometimes of the person who used it.",
        body: &[
            "Serial numbers, UUIDs, the Windows OEM key and network MAC addresses can all sit inside a dump.",
            "Before posting an image for help, search the text view for serial, UUID, key and MAC patterns and remove or blank what you find.",
            "Do not publish a dump from a machine you do not own or have permission to service.",
            "The app can save a report with checksums and a region map, which is often enough to ask a question without sharing the whole image.",
        ],
    },
    Article {
        title: "What to do when a write fails",
        category: "Recovery",
        summary: "Stop, keep the backup, and separate a connection problem from a protected image.",
        body: &[
            "If verification fails, do not reboot and do not start another write. Read the chip again and compare it with the backup.",
            "A mismatch right after a write usually means contact, voltage or a write-protected range. Re-seat the clip and check the descriptor permissions.",
            "If software flashing is refused but the machine still starts, use the vendor's own recovery path before opening the case.",
            "If the machine no longer starts, an external programmer writing the backup is the reliable route. Work on a copy and verify after writing.",
        ],
    },
    Article {
        title: "Legal and ethical boundaries",
        category: "Workflow",
        summary: "Repairing your own hardware is normal; bypassing someone else's security is not.",
        body: &[
            "Use this app on hardware you own or are authorised to service. Keep proof of ownership for machines you repair for other people.",
            "Do not use it to remove activation, bypass paid features or defeat a security control on a machine you do not own.",
            "Vendor firmware and logos remain the vendor's property. This app ships no vendor images, keys or private region libraries.",
            "If a machine is locked by a vendor service password, the lawful route is the vendor or an authorised repairer.",
        ],
    },
    Article {
        title: "Which BIOS maker wrote your firmware",
        category: "Basics",
        summary: "The logo on the case is not the company that wrote the firmware; the string scan can name it.",
        body: &[
            "Most PC firmware comes from a handful of companies: AMI (Aptio), Insyde (H2O), Phoenix (SecureCore), Award, Byosoft, or an open project such as coreboot.",
            "Each one leaves its name and its own module names in the image. The overview screen shows the best match it found as the BIOS maker.",
            "Knowing the maker helps you search for the right service manual, the right update package and the right recovery file name.",
            "A machine maker (Lenovo, Dell, HP) usually rebrands another company's firmware, so both names can appear and both are useful.",
        ],
    },
    Article {
        title: "Why parts of a BIOS look empty: compressed volumes",
        category: "Layout",
        summary: "Real BIOS images squeeze most of their code, and this app expands the common LZMA form.",
        body: &[
            "To fit in a small chip, firmware stores many modules in compressed sections: a small header, then a compressed block.",
            "The most common form is LZMA. AMI, Insyde and Phoenix all use it. This app expands LZMA sections in memory and lists the volumes and files inside them.",
            "Volumes found this way are marked as being inside compressed data. Their offsets are positions in the expanded data, not in the original file.",
            "If a section uses a different compression, the app says so instead of pretending the image is empty. Nothing is written back to your file.",
        ],
    },
    Article {
        title: "AMD images do not use an Intel descriptor",
        category: "Layout",
        summary: "AMD firmware has a different directory, so the region map will be empty and that is normal.",
        body: &[
            "Intel-style images begin with a flash descriptor that maps named regions. AMD images do not; they use a directory with signatures such as PSP, AMDF or AGESA.",
            "That is why a perfectly good AMD dump can show no regions. The app labels it as an AMD firmware image and still scans the whole file for volumes.",
            "Keep a full backup of an AMD image before editing anything. Many AMD platforms check signatures at boot.",
            "On AMD boards the whole chip is one address space, so pad and resize tools matter more than region extraction.",
        ],
    },
    Article {
        title: "Microcode and ME firmware: the two hidden update layers",
        category: "Basics",
        summary: "A BIOS carries CPU patches and a small service processor firmware, and both have their own versions.",
        body: &[
            "Microcode is a patch for the CPU. Each update has a revision, a date and a processor signature. Vendors ship several inside one image.",
            "The Management Engine (or TXE on low-power chips) is a separate processor inside the chipset with its own firmware version.",
            "This app lists the microcode updates it finds and reads the ME version next to its header, so you can compare two dumps without guessing.",
            "Neither number is a security judgement by itself. They are simply facts that help you tell images apart and confirm that a transplant kept the right pieces.",
        ],
    },
    Article {
        title: "HP Sure Start: why your edit reverted",
        category: "Security",
        summary: "Business HP machines watch their own firmware and restore it if it changes.",
        body: &[
            "HP Sure Start (with the Endpoint Security Controller on current business models) keeps a protected copy of the BIOS and, on newer generations, of the Management Engine firmware too. It compares the running firmware against that copy at start-up.",
            "If your edit differs, the machine can reject it silently, or restore the original on the next boot — which looks exactly like the repair 'did nothing'. Edited descriptor or ME regions are the most common trigger.",
            "This app detects Sure Start, Endpoint Security Controller and HP BID markers in an image and warns you before you build an ME edit. The warning does not mean the machine is broken; it means vendor-signed, self-healing firmware is in charge.",
            "Practical route: keep two verified backups, work on a copy, and expect signed business models to refuse unsigned edits. There is no supported way to make such a machine accept arbitrary firmware.",
        ],
    },
    Article {
        title: "Dell BIOS_IMG.rcv and the Ctrl+Esc recovery flow",
        category: "Recovery",
        summary: "Dell's recovery image is a plain descriptor image with a recovery name.",
        body: &[
            "On many Dell laptops the emergency recovery reads a file named BIOS_IMG.rcv from a FAT32 USB stick while Ctrl+Esc is held at power-on. It is used when a normal update was interrupted and the machine no longer starts.",
            "The .rcv file is usually a full Intel descriptor image — the same payload that sits inside the signed DUP update executable, sometimes byte-identical to it. It can be opened and inspected like any other dump in this app.",
            "Dell HDR capsules carry the BIOS and ME pieces separately, starting with the signatures 02 02 70 02 (BIOS) and 20 20 80 0F (ME). The stock builder lists those candidates without running the update executable.",
            "Recovery only helps with a file for your exact model. Keep the original backup copy above all else; a recovery image from another model can still leave the machine unbootable.",
        ],
    },
    Article {
        title: "Lenovo LVFS / fwupd signed capsules",
        category: "Basics",
        summary: "Linux firmware updates arrive as signed capsules, and this app reads them statically.",
        body: &[
            "Lenovo publishes many ThinkPad updates through LVFS (the Linux Vendor Firmware Service), downloaded with fwupd as .cab cabinets containing signed UEFI capsules.",
            "Capsule listings on LVFS often flag 'Contains Intel Boot Guard' and 'Contains Absolute Computrace Agent' — both mean the firmware is verified at boot, so edited images will usually be refused.",
            "The stock builder recognises fwupd cabinets (MSZIP compression) and UEFI capsules, and lists the raw payload as a candidate. It never runs the vendor updater.",
            "If you simply want stock firmware for your own machine, the capsule payload from LVFS is the same code the Windows updater writes. Keep your chip backup before flashing anything extracted from a capsule.",
        ],
    },
    Article {
        title: "CSME 16-21: what changed since ME 11",
        category: "Security",
        summary: "Newer Intel service-engine firmware needs generation-aware handling, not blind erasing.",
        body: &[
            "Intel's Management Engine became 'CSME' from version 11 onward. Generations 16.1, 17, 18, 19, 20 and 21 ship in 2022-2026 laptops and are identified by a signed partition manifest ($MN2) inside the ME region.",
            "The manifest carries the exact version (for example 16.1.30.2264), the build date and a security version number. The long version string adds the SKU (CON consumer, COR corporate, SLM slim, CHR) and platform (H, LP, V, N). This app reads the manifest first and only falls back to text heuristics when none exists.",
            "On CSME 16 and newer the old 'set HAP and forget it' trick is often ignored on signed business platforms, and blanking the ME region without a matching donor (same SKU and platform, VPD preserved) usually prevents booting.",
            "Match donors by the full SKU+platform string, keep a verified backup of every chip, and treat protected-platform warnings as a stop sign for blind ME erasing.",
        ],
    },
    Article {
        title: "Your first hour with BCF, step by step",
        category: "Basics",
        summary: "Open a backup, read the In short verdict, then regions, then compare — in that order.",
        body: &[
            "Drag your verified chip backup onto the window (or press Ctrl+O). BCF reads a copy; the file on disk is never modified.",
            "Start on Overview. The In short box tells you what the file looks like, whether it came from a protected machine, and whether the internal layout fits together. Read that before any other screen.",
            "Next, the Regions screen shows each area of the chip (BIOS, ME, GbE, EC...). Click an area to see exactly where it starts and how big it is.",
            "If you change anything, every tool writes a brand-new file. Open Compare, load your original backup as the second file, and check that only the bytes you meant to change differ.",
            "Save a Markdown or HTML report from the report buttons. Only flash after the compare looks exactly right — and only with a programmer and a backup you trust.",
        ],
    },
    Article {
        title: "How to read the Overview warnings",
        category: "Workflow",
        summary: "Warnings are a checklist, not decoration: each one names what to verify before editing.",
        body: &[
            "A layout warning usually means a region ends outside the file or two regions overlap. That can be a truncated dump, a wrong-size file, or a capsule payload instead of a raw dump — the stock builder is the right tool for the last case.",
            "A protected-platform warning (HP Sure Start, Boot Guard, BIOS Guard, signed firmware) means the machine may refuse edited images or restore the original by itself. Detection is not a puzzle to defeat: keep your backup and use only the machine maker's recovery routes.",
            "The locks & protections report lists what it found in plain words — password variable names (never values), persistence or enrollment markers — plus the legitimate owner-recovery route for each.",
            "If the In short box says the layout check passed and no protection was detected, you are in the normal case. Anything else deserves ten minutes of reading before ten seconds of editing.",
        ],
    },
    Article {
        title: "Choosing the right programmer and adapter",
        category: "Hardware",
        summary: "Match the voltage on the chip marking first; a 1.8 V chip on a 3.3 V programmer can be destroyed.",
        body: &[
            "Read the marking on the chip. Parts marked W25Q128JV-class run at 3.3 V; FW and WP suffix families (and many 2023+ thin laptops) run at 1.8 V and need a 1.8 V adapter between programmer and chip. The Devices and Chips screens list the expected voltage for common parts.",
            "A SOIC-8 test clip works on most socketed or exposed chips without soldering. WSON-8 chips flush to the board need soldering or a dedicated clip frame — budget time for that instead of forcing a clip.",
            "Cheap CH341A programmers are fine at the right voltage. Raspberry Pi GPIO adapters work too, but mind the pinout and level-shifting notes for your board.",
            "Whatever you use: read twice, compare the two reads in this app, and only then touch anything. Most flashing disasters are bad reads, not bad tools.",
        ],
    },
];

pub const GLOSSARY: &[Term] = &[
    Term { term: "Firmware volume", meaning: "A container inside a UEFI image that holds many small files." },
    Term { term: "FFS file", meaning: "One item inside a firmware volume: a driver, a setting store or a compressed section." },
    Term { term: "GUID", meaning: "A long identifier that names a firmware file or volume uniquely." },
    Term { term: "Flash descriptor", meaning: "The small table at the start of Intel-style images that maps the regions." },
    Term { term: "ME region", meaning: "The area holding the Management Engine, a service processor that runs beside the main CPU." },
    Term { term: "GbE region", meaning: "A small area holding settings for an on-board Intel network controller, including its MAC address." },
    Term { term: "NVRAM", meaning: "The settings store where firmware keeps options, serial numbers and boot entries." },
    Term { term: "Capsule", meaning: "A wrapped update file with a header in front of the firmware body." },
    Term { term: "Boot block", meaning: "The part of the firmware that starts first and can recover the rest." },
    Term { term: "Checksum", meaning: "A short number computed from the bytes, used to notice accidental damage." },
    Term { term: "SHA-256", meaning: "A fingerprint of a file; two files with the same fingerprint are the same file." },
    Term { term: "SPI", meaning: "The simple wiring used between the chipset and the firmware chip." },
    Term { term: "Programmer", meaning: "A small USB device that reads and writes a firmware chip directly." },
    Term { term: "Boot Guard", meaning: "An Intel feature that refuses firmware which is not signed by the expected key." },
    Term { term: "Secure Boot", meaning: "A check on the operating system loader, done by the firmware." },
    Term { term: "Padding", meaning: "Filler bytes, usually all 0xFF, between the useful parts of an image." },
    Term { term: "JEDEC ID", meaning: "Three bytes a flash chip returns to identify its maker and capacity." },
    Term { term: "SOIC-8", meaning: "A surface-mount package with eight legs; a test clip can grip it." },
    Term { term: "WSON-8", meaning: "A flat eight-pad package with no legs; a clip usually cannot grip it." },
    Term { term: "1.8 V part", meaning: "A low-voltage flash chip that needs a 1.8 V adapter, not a 3.3 V programmer." },
    Term { term: "HAP bit", meaning: "A strap bit that tells the chipset to hold the Management Engine in reset." },
    Term { term: "TXE", meaning: "A smaller version of Intel's Management Engine used on low-power platforms." },
    Term { term: "PTT", meaning: "Platform Trust Technology: firmware-based TPM functionality on some Intel systems." },
    Term { term: "DMI", meaning: "Desktop Management Interface: the tables holding model, serial and UUID data." },
    Term { term: "SMBIOS", meaning: "The standard structure that exposes machine identity to the operating system." },
    Term { term: "FIT", meaning: "Intel's firmware interface table, used to describe and locate firmware components." },
    Term { term: "EC", meaning: "Embedded controller: a small processor that handles keyboard, battery and power tasks." },
    Term { term: "Coreboot", meaning: "An open-source firmware that replaces the vendor's initial boot code." },
    Term { term: "Dual BIOS", meaning: "A board with a second firmware chip that can take over when the first fails." },
    Term { term: "TPM", meaning: "Trusted Platform Module: a small security chip or firmware service that stores measurements and keys." },
    Term { term: "Measured boot", meaning: "Recording a hash of each boot stage so a later stage can check what ran." },
    Term { term: "Region permission", meaning: "A descriptor setting that says which component may read or write a region." },
    Term { term: "Page program", meaning: "The smallest write operation a flash chip accepts, usually 256 bytes." },
    Term { term: "Erase block", meaning: "The smallest erasable area, commonly 4 KB but 64 KB on some parts." },
    Term { term: "4-byte addressing", meaning: "The mode a flash chip needs above 16 MB so every address can be reached." },
    Term { term: "OROM", meaning: "Option ROM: firmware a card or controller runs during boot." },
    Term { term: "Microcode", meaning: "A CPU update blob that the firmware loads at boot." },
    Term { term: "Aptio", meaning: "AMI's UEFI firmware family, found on many desktops and laptops." },
    Term { term: "H2O", meaning: "Insyde's UEFI firmware family." },
    Term { term: "SecureCore", meaning: "Phoenix's UEFI firmware family." },
    Term { term: "CBFS", meaning: "Coreboot File System: the container coreboot uses instead of UEFI volumes." },
    Term { term: "PSP", meaning: "AMD Platform Security Processor: a small processor with its own firmware directory." },
    Term { term: "AGESA", meaning: "AMD's boot code library; its name appears inside AMD firmware." },
    Term { term: "LZMA", meaning: "A compression method used inside UEFI volumes to save space." },
    Term { term: "FFS section", meaning: "A typed block inside an FFS file: code, data, or a compressed container." },
    Term { term: "PFAT", meaning: "AMI Platform Firmware Armoring Technology (BIOS Guard): update components in signed sections; merged parts are not automatically a flashable image." },
    Term { term: "BIOS Guard", meaning: "AMI's firmware-armoring scheme (PFAT). Not Intel Boot Guard: different mechanism, similar name." },
    Term { term: "DUP", meaning: "Dell's signed update package executable; its payload can often be read statically instead of running it." },
    Term { term: "LVFS", meaning: "Linux Vendor Firmware Service: publishes signed firmware capsules that the fwupd tool downloads as cabinets." },
    Term { term: "BID", meaning: "HP BIOS ID: the family identifier (for example in BID.bin or XXX_MMmm.bin names) stamped on HP business firmware." },
    Term { term: "CSME", meaning: "Intel Converged Security and Management Engine: the ME firmware family from generation 11 onward." },
    Term { term: "Sure Start", meaning: "HP's self-healing firmware protection: it watches BIOS (and newer ME) firmware and restores it when tampering is detected." },
    Term { term: "VSS", meaning: "The UEFI variable store inside the BIOS region: structured settings records with names and GUIDs (NVAR entries)." },
    Term { term: "Donor image", meaning: "A working firmware image from a compatible machine, used as a source of regions or identity data for your own board." },
    Term { term: "Stock firmware", meaning: "The unmodified firmware exactly as the machine maker ships it, recovered from a dump or an update package." },
];

/// Whether an article matches a search query (empty matches everything).
pub fn matches(a: &Article, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    a.title.to_lowercase().contains(&q)
        || a.summary.to_lowercase().contains(&q)
        || a.category.to_lowercase().contains(&q)
        || a.body.iter().any(|b| b.to_lowercase().contains(&q))
}

pub fn articles_in(category: &str) -> impl Iterator<Item = &'static Article> + '_ {
    ARTICLES.iter().filter(move |a| a.category == category)
}

pub fn search(query: &str) -> Vec<&'static Article> {
    ARTICLES.iter().filter(|a| matches(a, query)).collect()
}

// ---------------------------------------------------------------------------
// User knowledge import (Sprint P4): plain .md files from the config
// knowledge/ folder. Content is always inert plain text — never HTML
// or script — mirroring the built-in articles' plain rendering.
// ---------------------------------------------------------------------------

fn leak_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Parse one Markdown file: title is the first '# ' heading, else the
/// file name stem; category is "Imported"; body keeps every line
/// verbatim (including any markup-looking text, as inert text).
pub fn parse_markdown_article(file_name: &str, text: &str) -> Article {
    let stem = std::path::Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());
    let mut title: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("# ") {
            title = Some(rest.trim().to_string());
            break;
        }
        if let Some(rest) = t.strip_prefix('#') {
            if !rest.starts_with('#') {
                title = Some(rest.trim().to_string());
                break;
            }
        }
    }
    let mut summary = String::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        summary = t.chars().take(160).collect();
        break;
    }
    let body_lines: Vec<&'static str> = text.lines().map(|l| leak_str(l.to_string())).collect();
    Article {
        title: leak_str(title.unwrap_or(stem)),
        category: "Imported",
        summary: leak_str(summary),
        body: Box::leak(body_lines.into_boxed_slice()),
    }
}

/// Load every .md file in `dir` (sorted by name). Returns the articles
/// plus human-readable errors for files that could not be read.
pub fn load_user_articles(dir: &std::path::Path) -> (Vec<Article>, Vec<String>) {
    let mut articles = Vec::new();
    let mut errors = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (articles, errors);
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        })
        .collect();
    paths.sort();
    for path in paths {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "article.md".to_string());
                articles.push(parse_markdown_article(&name, &text));
            }
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    (articles, errors)
}

pub fn articles_in_list<'a>(articles: &'a [Article], category: &str) -> Vec<&'a Article> {
    articles.iter().filter(|a| a.category == category).collect()
}

pub fn search_in<'a>(articles: &'a [Article], query: &str) -> Vec<&'a Article> {
    articles.iter().filter(|a| matches(a, query)).collect()
}

// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_article_has_a_known_category() {
        for a in ARTICLES {
            assert!(
                CATEGORIES.contains(&a.category),
                "{} has an unknown category",
                a.title
            );
            assert!(!a.body.is_empty());
        }
    }

    #[test]
    fn search_finds_by_word_and_falls_back_to_all() {
        assert!(!search("descriptor").is_empty());
        assert_eq!(search("   ").len(), ARTICLES.len());
        assert!(search("zzzznotapresentword").is_empty());
    }

    #[test]
    fn glossary_terms_are_unique() {
        for (i, t) in GLOSSARY.iter().enumerate() {
            assert!(
                !GLOSSARY[..i].iter().any(|o| o.term == t.term),
                "duplicate term {}",
                t.term
            );
        }
    }
}
