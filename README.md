<p align="center">
  <img alt="BCF — BIOS Creator and Fixer" src="assets/bcf.svg" width="200">
</p>

<h1 align="center">BCF — BIOS Creator and Fixer</h1>

<p align="center">
  <strong>A free, open-source, cross-platform firmware toolkit.</strong> Inspect, extract, compare, repair, and understand BIOS/UEFI images — all from files, with zero hardware access.
</p>

<p align="center">
  <a href="https://github.com/mohaaw/bcf/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/mohaaw/bcf?label=Release&style=for-the-badge"></a>
  <a href="https://github.com/mohaaw/bcf/actions/workflows/ci.yml"><img alt="Build Status" src="https://img.shields.io/github/actions/workflow/status/mohaaw/bcf/ci.yml?branch=main&style=for-the-badge"></a>
  <a href="https://github.com/mohaaw/bcf/blob/main/LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-green?style=for-the-badge"></a>
</p>

<p align="center">
  <a href="#-downloads">Downloads</a> •
  <a href="#-features">Features</a> •
  <a href="#-system-requirements">Requirements</a> •
  <a href="#-installation">Installation</a> •
  <a href="#-quick-start">Quick Start</a> •
  <a href="#-building-from-source">Build</a> •
  <a href="#-safety--limits">Safety</a> •
  <a href="#-contributing">Contributing</a>
</p>

---

## 🎯 What is BCF?

BCF (**B**IOS **C**reator and **F**ixer) is a ground-up rewrite of a legacy Windows-only BIOS tool. It does the same job — and more — but better:

| Before | BCF |
|--------|-----|
| Windows only | **Windows, macOS, Linux** (native GUI on all three) |
| Opaque operations | **Plain-language explanations** for every finding |
| Limited device support | **83 machine families** across 32 vendors, incl. 2025 HP/Dell/Lenovo lines |
| No chip database | **59 SPI flash chips** with full specs (JEDEC ID, voltage, erase geometry, programmer needs) |
| Licence keys / paid tiers | **Completely free, MIT licensed** — no keys, no accounts, no tracking (the optional update check is disclosed under [Safety](#updates-and-privacy)) |
| Single-purpose | **Unified toolkit**: inspect, extract, compare, repair, learn |

**Core principle:** *Everything is read-only toward hardware.* BCF never talks to a chip, never writes to a running machine. It reads files you choose and writes new files you name. You stay in control.

---

## 📥 Downloads

### Latest Release: `v1.4.0` — easier, more capable, more reachable

| Platform | One-click download | Also available | Notes |
|----------|--------------------|----------------|-------|
| **Windows 10/11** (x64) | 📦 [`bcf-1.4.0-windows-x64-setup.exe`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-windows-x64-setup.exe) — installer, double-click to install | [`bcf-1.4.0-windows-x64.exe`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-windows-x64.exe) (portable, double-click to run) · [`bcf-1.4.0-windows-x64.zip`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-windows-x64.zip) | Per-user install (no admin), Start Menu + uninstall entry. Portable exe needs nothing at all. |
| **macOS 11+** (Universal) | 💿 [`bcf-1.4.0-macos.dmg`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-macos.dmg) — disk image, double-click and drag to Applications | [`bcf-1.4.0-macos-universal.zip`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-macos-universal.zip) (contains `BCF.app`) | One universal binary: Intel + Apple Silicon. |
| **Linux** (x86_64) | 🐧 [`bcf-1.4.0-linux-x64.AppImage`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-linux-x64.AppImage) — `chmod +x` once, then double-click | [`bcf-1.4.0-linux-x64.tar.gz`](https://github.com/mohaaw/bcf/releases/download/v1.4.0/bcf-1.4.0-linux-x64.tar.gz) | AppImage bundles the X11/Wayland libraries; only a GPU/OpenGL driver is taken from the host. No install, no root. |

> **Verify your download:** Check the `SHA256SUMS.txt` file attached to each release.
> ```sh
> sha256sum -c SHA256SUMS.txt  # Linux/macOS
> Get-FileHash bcf-1.4.0-windows-x64.zip -Algorithm SHA256  # Windows PowerShell
> ```

### ⚠️ Unsigned Builds — What to Expect

| OS | Warning | How to Run |
|----|---------|------------|
| **Windows** | "Windows protected your PC" | **More info → Run anyway** |
| **macOS** | "Cannot be opened because the developer cannot be verified" | Right-click app → **Open** → **Open** again |
| **Linux** | No warning | AppImage: `chmod +x bcf-*.AppImage` once, then double-click (or `./bcf-*.AppImage`) |

These are standard OS protections for unsigned software. **Code signing certificates cost $100–$500/year** — this project is free and community-funded. The warnings disappear only with paid certificates. We document this openly so you're not surprised.

---

## ✨ Features

### 🔍 Understand Any Firmware Image
- **Format detection:** Raw dumps, Intel flash descriptors, UEFI capsules, firmware volumes, AMD firmware directories, Apple EFI, coreboot, and vendor update packages (`.exe`, `.cab`, `.cap`, `.zip`, `.bin`)
- **BIOS maker identification:** AMI Aptio, AMI legacy, Insyde H2O, Phoenix SecureCore, Award, Byosoft, coreboot, Apple EFI, Microsoft UEFI, EDK II and U-Boot
- **Region mapping:** Descriptor, BIOS, ME/TXE, GbE, Platform Data, EC, and more — with **overlap and out-of-range warnings**
- **UEFI volume parsing:** Files, GUIDs, checksums, section types, and **LZMA-compressed sections expanded in memory** so hidden volumes and files are still listed
- **Hidden update layers:** Management Engine / TXE firmware version and Intel microcode updates (revision, date, signature)
- **CSME manifest decoding:** exact version, build date, SVN, SKU (CON/COR/SLM/CHR) and platform from the `$MN2` manifest for ME/CSME 11–21
- **Protection detection:** HP Sure Start, Endpoint Security Controller, HP BID, Absolute Computrace, Boot Guard and AMI BIOS Guard (PFAT) markers — with a clear "protected platform" warning before you edit
- **Lock detection report (detection only):** stored-password variable *names* (values never read), Absolute/Computrace and HP SWAT-related strings, Chromebook enrollment indicators and Apple Activation Lock-related strings — each with the legitimate owner-recovery route. BCF never generates codes or removes/bypasses any lock
- **FIT table reading:** microcode, startup ACM, Key/Boot Policy Manifest entries and descriptor protected ranges — "what will the hardware refuse?"
- **String extraction:** Readable text with byte offsets (serials, versions, vendor strings)
- **Checksums:** SHA-256, CRC32, Adler-32, plus firmware-volume checksums
- **Smart matching:** Suggests machine families and flash chips by image size

### 📦 Build Stock Firmware from Vendor Packages
- Scan OEM update packages **without executing them**
- Lists every raw firmware candidate: kind, offset, size, description
- One-click extract → opens directly in inspector
- **Dell:** HDR BIOS/ME blobs, `.rcv` recovery images and PFS container entries
- **HP:** SoftPaq (7z-SFX) → Winflash/BIOSUpdate payloads → AMI UCP `@AMI` modules, with BIOS family/version from `XXX_MMmm` names; ROM.CAB cabinets unpack offline (LZX cabinets are reported honestly as unsupported)
- **Lenovo:** InnoSetup/Insyde wrapper detection with static payload scan; fwupd/LVFS `.cab` cabinets unpack to signed capsules
- **AMI PFAT (BIOS Guard):** component extraction bounded to the descriptor BIOS-region size, nested PFAT and trailing OEM data — with a warning that merged components are not automatically a flashable image. BIOS Guard script components get a read-only opcode/parameter listing (raw hex + an honest note when a script does not decode)
- **Toshiba / Sony VAIO / Panasonic / Fujitsu:** COM-style and SFX/UPC-style update packages and Sony VAIO Package Manager containers are detected statically, sized by inner descriptor/volume validation, with honest "unsupported sub-format" notes where the payload is compressed
- **Apple IM4P/PBZX:** IM4P payloads split out by their header as named blobs that open in the Inspector; PBZX streams are decoded (plain, XZ/LZMA2 and raw-LZMA chunks) and the decoded payload saves/opens as a candidate

### ⚖️ Compare & Report
- **Byte-level comparison** of two images with region-aware difference map
- Side-by-side hex view of changed blocks
- **Three-way compare:** a third image in the same view, with per-region change counts for every pair
- **Undo / redo** (`Ctrl+Z` / `Ctrl+Shift+Z`) for edits, workspace **sessions** (save which files are open — paths and hashes only, never firmware bytes), and **batch tools** (analyse a whole folder to a table/CSV, or extract one region from every file)
- **Markdown and HTML reports:** full image report (regions, volumes, checksums, warnings) or comparison diff; HTML reports are self-contained and printable to PDF from the browser
- Copy buttons for hashes, strings, offsets

### 🛠️ Create & Repair (All Operations Write NEW Files)
| Action | Description |
|--------|-------------|
| **Extract region** | Save any descriptor region to its own file |
| **Replace region** | From raw region file or full donor image |
| **Disable ME/TXE** | Set HAP strap bit **or** erase ME region for clean replacement |
| **Clear NVRAM** | Remove variables, scan for stored-password markers, build password-cleared copy |
| **MSDM key backup** | Extract Windows OEM key from ACPI table |
| **DMI/SMBIOS view** | Inspect identity fields (UUID, serial, SKU, etc.) |
| **EC split** | Separate embedded controller from system BIOS |
| **GbE MAC edit** | Set custom MAC address |
| **Text replace** | Equal-length string replacement (preserves checksums) |
| **Volume checksum rebuild** | Fix UEFI firmware volume checksums after edits |
| **Capsule extract** | Pull payload from UEFI capsule |
| **Pad/resize** | Match exact flash chip size |
| **Blank image / split dump** | Create empty image or split in half |
| **VSS variable clear** | Structured UEFI settings-store view; clear one named variable (password clearing prefers this over the heuristic) |
| **Dual-chip split / combine** | Split at descriptor-region boundaries (not equal halves), per-region files, join two chip files |
| **Descriptor rebuild** | Copy a donor/backup flash descriptor into a new file, with layout warnings |
| **EC firmware v2** | KB9542 / ITE IT82xx/IT85xx candidates sized and 0xFF-padded to the EC region |
| **Hex editor** | Click a byte, type a validated hex value (00–FF), stage edits, review every changed offset, then apply to the in-memory copy (revert per byte; saving writes a new file) — with the region/volume/file overlay at any offset |
| **DMI transplant** | Copy identity fields (serial, UUID, SKU, asset tag…) from a second dump into a new copy — equal-length only, skipped fields listed, optional EC-side copy when the EC holds the old value |
| **VSS store backup/restore** | Export a settings store (raw bytes + sidecar) and restore it into a target image at the same store offset, size-validated |

### 📚 Know Before You Flash (Built-in Reference)
- **83 machine families** / 32 vendors: ThinkPad (incl. X1 Carbon G12/G13, T14 Gen 5/6), Latitude/Dell Pro, XPS 9440/9640, EliteBook X G1i/G1a, ZBook Fury G11, OMEN 16/17, Victus, AORUS, Chromebook, Surface, Steam Deck, Framework, System76, Purism, servers, routers, NAS, ARM boards, and more
- **59 SPI flash chips:** Capacity, voltage, package, JEDEC ID, erase geometry, page size, **programmer/adapter requirements**
- **12 BIOS maker profiles:** How to recognise each firmware family, its layout, its update file and its recovery route
- **33 guide articles** + **55-term glossary**: Layouts, flashing, recovery, security (Sure Start, CSME 16–21, LVFS), privacy, voltage safety, legal boundaries
- **Your own data files (optional):** drop `devices.json`, `chips.json`, `cse-db.json` or Markdown guides into the BCF settings folder and they merge over the built-ins (Settings → *Your own reference data* shows counts and any load errors)
- **JEDEC ID lookup** in-app

### ⚡ Modern UX
- **Animated Home** with job cards, rotating tips, live data counts
- **Command Palette** (`Ctrl+K`) — jump anywhere without menus
- **Shortcuts:** `Ctrl+O` (open), `Ctrl+S` (save), `Ctrl+,` (settings), `Ctrl+1–9` (screens), `Esc` (close)
- **Clickable maps:** Hover to inspect, click for start/size/share, side-by-side diff
- **Filter pills, expandable activity log, copy buttons, recent files**
- **Full-window drag-and-drop** — drop any file to open
- **Light/dark theme, text scaling, reduced motion** — saved locally
- **English / العربية interface** (Settings → Language; Arabic font bundled under the OFL), **accent colour presets + custom `#RRGGBB`**, control density, and a collapsible icon-only sidebar
- **Plain-language Overview verdict:** an *In short* box says what the file is, whether it looks protected, and where to go next
- **Built-in file browser** on every open/save — no path typing
- **Update checker** — a quiet notify-only check for a newer GitHub release (dismissible banner, manual check in Settings/About), with optional checksum-verified automatic install on Windows portable / Linux AppImage builds; macOS stays notify-only. See [Updates and privacy](#updates-and-privacy)
- **Downloads tab (opt-in, off by default)** — vendor support-page links (HP SoftPaq, Dell, Lenovo, Samsung, Apple), Microsoft Update Catalog search page, and a direct-download manager with progress and SHA-256, plus an optional folder watcher that politely offers to open new firmware-like files. **Online features are off until you turn them on in Settings; while off, BCF makes zero network calls**

---

## 💻 System Requirements

### Runtime (Pre-built Downloads)

| OS | Minimum Version | Architecture | Dependencies |
|----|-----------------|--------------|--------------|
| **Windows** | Windows 10 1809+ | x86_64 | None (self-contained) |
| **macOS** | macOS 11 (Big Sur) | x86_64 + arm64 (universal) | None (self-contained) |
| **Linux** | glibc 2.28+ | x86_64 | See below |

**Linux runtime dependencies** (Debian/Ubuntu/Fedora/Arch examples):
```sh
# Debian / Ubuntu / Mint / Pop!_OS
sudo apt install libxcb-render0 libxcb-shape0 libxcb-xfixes0 libxkbcommon0 libwayland-client0 libx11-6 libxi6 libgl1 libegl1

# Fedora / RHEL / CentOS Stream
sudo dnf install libxcb libxkbcommon wayland-libs libX11 libXi mesa-libGL mesa-libEGL

# Arch / Manjaro
sudo pacman -S libxcb libxkbcommon wayland libx11 libxi mesa
```
> Most desktop Linux installs already have these. Minimal/server installs may need them.

### Build from Source

| Tool | Minimum Version | Install |
|------|-----------------|---------|
| **Rust** | 1.78+ (stable) | <https://rustup.rs> |
| **C compiler** | GCC 10+ / Clang 12+ / MSVC 2019+ | Platform default |
| **Linux build deps** | See below | Platform package manager |

**Linux build dependencies:**
```sh
# Debian / Ubuntu
sudo apt install build-essential pkg-config libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libgl1-mesa-dev libegl1-mesa-dev

# Fedora
sudo dnf install gcc pkgconfig libxcb-devel libxkbcommon-devel wayland-devel libX11-devel libXi-devel mesa-libGL-devel mesa-libEGL-devel

# Arch
sudo pacman -S base-devel pkgconf libxcb libxkbcommon wayland libx11 libxi mesa
```

---

## 🚀 Installation

### Option 1: One-click downloads (Recommended)

No terminal, no compiler, no dependencies to hunt down:

- **Windows:** download `bcf-<version>-windows-x64-setup.exe` → double-click →
  Next → Install (per-user, no admin password). Or skip installing entirely:
  download `bcf-<version>-windows-x64.exe` and double-click — that's the whole app.
- **macOS:** download `bcf-<version>-macos.dmg` → double-click → drag **BCF**
  onto **Applications**. First launch: right-click the app → **Open** → **Open**
  (Gatekeeper, because the build is unsigned), then it opens normally forever.
- **Linux:** download `bcf-<version>-linux-x64.AppImage` → make it executable
  once (`chmod +x bcf-*.AppImage`, or right-click → Properties → Allow executing)
  → double-click. It runs on any modern desktop distro (Ubuntu, Fedora, Arch,
  Mint, EndeavourOS, …) with no installation and no root. To add it to your app
  grid, drop the file in `~/Applications/` and use the Gearbox/AppImageLauncher
  tool if you like — optional.

Verify any download against `SHA256SUMS.txt` on the release page
(`sha256sum -c SHA256SUMS.txt` on Linux/macOS,
`Get-FileHash <file> -Algorithm SHA256` on Windows).

Want the plain archive instead? Windows `.zip` / macOS `.zip` (with `BCF.app`) /
Linux `.tar.gz` are published alongside the one-click files.

### Option 2: Cargo (Rust Users)

```sh
# Build from this repo (a crates.io package is planned, not yet published)
git clone https://github.com/mohaaw/bcf.git
cd bcf
cargo build --release
./target/release/bcf        # Linux/macOS
.\target\release\bcf.exe    # Windows
```

### Option 3: Package Managers (Community-maintained)

| Manager | Command | Status |
|---------|---------|--------|
| **winget** (Windows) | `winget install bcf` | Pending PR |
| **Homebrew** (macOS) | `brew install --cask bcf` | Pending PR |
| **AUR** (Arch) | `yay -S bcf` | Community |
| **Flathub** (Linux) | `flatpak install flathub io.github.bcf` | Planned |

> Want to maintain a package? See [CONTRIBUTING.md](CONTRIBUTING.md#packaging).

---

## 🏁 Quick Start

```mermaid
flowchart TD
    A[Dump chip twice with programmer] --> B[Open backup in BCF]
    B --> C{Overview OK?}
    C -- No --> D[Investigate warnings]
    C -- Yes --> E[Regions & Volumes tabs]
    E --> F[Create / Fix: make changes]
    F --> G[Compare new vs. backup]
    G --> H[Save Markdown report]
    H --> I[Flash new image]
    style A fill:#fff3cd
    style I fill:#f8d7da
```

### Step-by-Step

1. **Backup** — Read your SPI chip **twice** with a hardware programmer (CH341A, Raspberry Pi, Dediprog, etc.). Compare both dumps (`sha256sum`). Keep one offline.
2. **Open** — Drag the backup onto BCF or use `Ctrl+O`. Check **Overview**: size, layout, warnings, matching devices/chips.
3. **Inspect** — **Regions** tab: descriptor map with warnings. **Volumes** tab: UEFI files with checksums.
4. **Modify** — **Create** or **Fix** tab: extract/replace regions, disable ME, clear NVRAM, edit MAC/text, etc. **Every action creates a new file.**
5. **Verify** — **Compare** tab: diff new file against backup. Save **Report** (Markdown).
6. **Flash** — Only after verification. Use your programmer to write the new image.

> **Vendor update package?** Use **Stock Builder** first — drop the `.exe`/`.cab`/`.cap`/`.zip` to extract raw firmware.

---

## 💻 Command line

The same binary works without the GUI (`bcf --help` for the full text).
Exit codes: `0` ok, `2` usage error, `3` input error.

```sh
bcf analyze <file> [--json] [--report out.md|out.html] [--html]
bcf compare <a> <b> [--json] [--report out.md|out.html] [--html]
bcf extract <file> --region <name|index> <out>
bcf extract <file> --blob <index> <out>
bcf stock <package> [--list] [--extract <index> <out>]
bcf check-updates [--json]
bcf --help | --version
```

`--json` schemas are stable: `analyze` → `{file,size,sha256,platform,vendor,family,version,bios_vendor,me_version,descriptor,protections,regions,volumes,microcodes,warnings}`; `compare` → `{a,b,identical,changed_bytes,blocks,total_blocks}`; `stock` → a list of `{index,kind,offset,size,detail}`. The CLI respects the same Settings toggles as the GUI — with Online features off (the default) it makes zero network calls.

---

## 🔨 Building from Source

```sh
# 1. Clone
git clone https://github.com/mohaaw/bcf.git
cd bcf

# 2. Install Rust (if not already)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# 3. Install Linux build deps (see System Requirements above)

# 4. Build release
cargo build --release

# 5. Run tests (180 tests: 170 unit + 10 crash-safety integration)
cargo test

# 6. Run
./target/release/bcf        # Linux/macOS
.\target\release\bcf.exe    # Windows
```

### Cross-Compilation

| Target | Command |
|--------|---------|
| Windows (from Linux/macOS) | `cargo build --release --target x86_64-pc-windows-gnu` (needs `mingw-w64`) |
| macOS Universal (from macOS) | `cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin` then `lipo -create ...` |
| Linux (from macOS/Windows) | Not recommended — use CI |

---

## ⚠️ Safety & Limits

| Risk | Mitigation |
|------|------------|
| **Bricked machine** | Keep ≥1 verified backup of every chip. Test with `Compare` before flashing. |
| **Boot Guard / Secure Boot** | Edited images fail signature verification. BCF repairs checksums; **cannot create vendor signatures.** |
| **ME disable / password clear** | Best-effort. Some vendors store passwords in separate chips/TPM. App reports limitations on screen. |
| **Proprietary packages** | Compressed/encrypted OEM containers may need vendor extractor. Stock Builder covers common formats. |
| **No vendor blobs** | BCF ships **zero** vendor firmware, keys, logos, or private region libraries. You supply files. |

### Updates and privacy
- **Online features are off by default (master toggle):** Settings → *Online features* defaults to **off**, and while it is off BCF makes **zero network calls** — no update check, no downloads, no folder-watching traffic. The update check additionally requires its own toggle below. When online features are on, BCF contacts only `api.github.com` (update check), the vendor support/download hosts for pages and links **you** start (HP, Dell, Lenovo, Samsung, Apple), the Microsoft Update Catalog *search page* in your browser, and any `https://` link you paste into the Downloads tab yourself.
- **Update check, notify-only:** with both toggles on, *Check for updates on startup* sends **one request** to `https://api.github.com/repos/mohaaw/bcf/releases/latest` on startup, at most once in any 24 hours (after a successful check). Like any web request it tells GitHub your IP address and a `BCF/<version>` user-agent — nothing else. No firmware file, serial number or usage data is ever sent. If a newer release exists you get a small dismissible banner; **nothing is downloaded automatically**.
- **Automatic install is off by default** and opt-in in Settings. When on, BCF downloads only the portable Windows exe (`bcf-<ver>-windows-x64.exe`) or the Linux AppImage, verifies it against the release's `SHA256SUMS.txt`, and only then replaces the running file and restarts. A checksum mismatch aborts and installs nothing. macOS is notify-only, setup installers / MSI / DMG contents are never run automatically, and nothing ever elevates privileges.
- **Off means off:** with the master toggle off (the default), the *Check for updates* buttons in Settings and About (and the Ctrl+K palette) explain that online features are off instead of contacting anyone, and the Downloads tab shows its disabled state.

### Legal & Ethical
- Use **only on hardware you own or are authorised to service**
- Firmware dumps contain PII: serials, UUIDs, Windows keys, MAC addresses — **blank identity fields before sharing**
- MIT license allows commercial use — but **you assume all risk**

---

## 🛣️ Roadmap

- [ ] ARM64 Windows build
- [ ] Flatpak / Snap store submissions (templates ready in `packaging/` — see [PACKAGING.md](PACKAGING.md); needs store accounts)
- [x] More vendor package formats (Dell HDR/PFS, HP SoftPaq/@AMI, PFAT, MSZIP cabinets)
- [x] Intel CSME manifest parsing (generations 11–21)
- [x] Apple PBZX decoding (plain / XZ-LZMA2 / raw LZMA chunks)
- [x] Opt-in downloads + vendor pages (default off, master toggle)
- [x] PCI option-ROM scan, CSE module extraction, lock-detection report
- [ ] AMD PSP region parsing
- [x] CLI mode (`bcf analyze|compare|extract|stock --json`)
- [x] Plugin system (safe subset): parser trait + JSON signature-descriptor plugins; native-code loading deliberately not shipped (see `docs/PLUGINS.md`)
- [x] Localization (i18n): English + العربية for the main chrome, OFL Arabic font bundled
- [x] Undo/redo, sessions, batch tools, three-way compare, HTML reports, diagnostics bundle

---

## 🤝 Contributing

We welcome:
- **New device families** (add to `src/devices.rs`)
- **New flash chips** (add to `src/chips.rs`)
- **Guide articles / glossary terms** (add to `src/knowledge.rs`)
- **Detection improvements** (firmware parsing, region mapping)
- **Translations** (UI strings in `src/ui_kit.rs`)
- **Packaging** for winget, Homebrew, Flathub, distros

### Contribution Flow

1. Fork → branch → changes → tests pass (`cargo test`)
2. Format: `cargo fmt` | Lint: `cargo clippy -- -D warnings`
3. Open PR with: description, test output, **no identity data in dumps**
4. CI runs on Windows, macOS, Linux — must pass

See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

---

## 📄 License

**MIT License** — free to use, modify, distribute, commercially, with attribution.

```
Copyright (c) 2026 BCF Contributors
```

See [LICENSE](LICENSE) for full text.

---

## 🙏 Acknowledgments

- **eframe / egui** — immediate-mode GUI framework
- **UEFI Specification** / **Intel Flash Descriptor** docs
- Community firmware researchers & reverse engineers
- Hardware programmers: CH341A, Raspberry Pi GPIO, Dediprog, Bus Pirate

---

## 🔗 Links

| Resource | URL |
|----------|-----|
| **Releases / Downloads** | <https://github.com/mohaaw/bcf/releases> |
| **Issue Tracker** | <https://github.com/mohaaw/bcf/issues> |
| **Discussions / Q&A** | <https://github.com/mohaaw/bcf/discussions> |
| **Publishing Guide** | [PUBLISHING.md](PUBLISHING.md) |
| **Changelog** | [CHANGELOG.md](CHANGELOG.md) |
| **Security Policy** | [SECURITY.md](SECURITY.md) |

---

<p align="center">
  <sub>Built with ❤️ by the BCF community. Star ⭐ the repo if you find it useful!</sub>
</p>