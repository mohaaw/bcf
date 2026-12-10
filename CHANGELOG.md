# Changelog

What changed in each version. Newest first. The version in `Cargo.toml` and the
release tag (`v1.3.0`) must match.

## Unreleased — easier, more capable, more reachable

**Easier first run**
- Overview gains an *In short* verdict box: what the file is, whether it
  looks like a protected/signed machine, whether the layout fits, and
  one-click next steps (Regions / Volumes / Compare / Learn).
- Three new beginner guides ("Your first hour with BCF",
  "How to read the Overview warnings", "Choosing the right programmer
  and adapter") and two glossary terms (Donor image, Stock firmware).

**Settings that finish the job**
- Language picker (English / العربية) now drives the tab bar, top bar,
  navigation groups, Home and Settings chrome, with the vendored OFL
  Noto Naskh Arabic font registered so Arabic text renders shaped.
- Accent colour presets + custom `#RRGGBB` (validated), control density
  (Comfortable/Compact), and a collapsible icon-only sidebar — all
  persisted with the existing appearance settings.

**Your own reference data**
- Optional `devices.json` / `chips.json` in the BCF settings folder merge
  over the built-in library (your entries win on a name/JEDEC clash);
  Markdown guides in `knowledge/` appear in Learn. Settings →
  *Your own reference data* shows loaded counts and file errors.
- Library grows to 83 machine families, 59 flash chips (new: Winbond
  W25Q128FW 1.8 V, ISSI IS25LP256; new families: HP Victus, Gigabyte
  AORUS laptops).

**Power tools (from the in-progress upgrade, now finished and wired)**
- CLI mode in the same binary (`analyze`, `compare`, `extract`,
  `stock`, `check-updates`, stable `--json` schemas, exit codes 0/2/3).
- Undo/redo for edits, workspace sessions (paths + hashes only), batch
  folder tools with CSV export, three-way compare, Markdown **and**
  self-contained HTML reports, diagnostics bundle export.
- LZX cabinet decoding alongside MSZIP; descriptor-plugin system
  (JSON signature markers, never-executed) with `docs/PLUGINS.md`;
  signed-checksum (minisign/Ed25519) verification support in the update
  manager (`docs/SIGNING.md`); crash-safety integration tests and
  `fuzz/` targets for the parsers.
- Distribution templates for winget, Homebrew, Flatpak, Snap, AUR,
  .deb and .rpm under `packaging/`, with the owner steps in
  `PACKAGING.md`. Nothing is submitted automatically; store accounts
  and signing certificates remain owner-held.

## 1.3.0 — 2026 HP/Dell/Lenovo + CSME upgrade

Implements the findings in `docs/research/upgrade-2026-hp-dell-lenovo-me.md`
(Sprints A–L plus the GitHub update manager; CLI mode deferred).

**New firmware identification**
- CSME `$MN2`/`$MAN` manifest parser: exact version, build date, SVN, SKU
  (CON/COR/SLM/CHR) and platform (H/LP/V/N) for ME/CSME 11–21. The manifest
  is now the primary ME version source; text heuristics are the fallback.
- Protection detection: HP Sure Start, Endpoint Security Controller, HP BID,
  Absolute Computrace, Intel Boot Guard and AMI BIOS Guard (PFAT) markers
  produce a prominent "protected platform" warning before any edit.
- FIT (Firmware Interface Table) parser following the 0xFFFFFFC0 pointer:
  microcode, startup ACM, Key/Boot Policy Manifests and other entries are
  listed, with best-effort descriptor permission/protected-range readout.

**Vendor packages, read statically (never executed)**
- Dell HDR BIOS/ME blobs (02 02 70 02 / 20 20 80 0F) bounded by descriptor
  regions, plain `.rcv` descriptor images, and Dell PFS containers/entries.
- HP SoftPaq chain: 7z-SFX detection, nested Winflash/BIOSUpdate payloads,
  AMI UCP `@AMI` modules with HP `XXX_MMmm` family/version parsing.
- AMI PFAT (BIOS Guard) extractor: components bounded to the descriptor
  BIOS-region size (the classic over-long-region bug), nested PFAT, trailing
  OEM data, with a "merged ≠ flashable" warning.
- Microsoft cabinets: stored and MSZIP folders decode offline (HP ROM.CAB,
  fwupd `.cab`); LZX/Quantum cabinets are reported honestly as unsupported.
- Lenovo InnoSetup / Insyde iFlash wrapper markers with static payload scan.

**Tools**
- VSS/VSS2 variable-store parser: structured settings view and targeted
  clear-by-variable-name; password clearing now prefers the structured
  store and keeps the heuristic as a labelled fallback.
- ME service guidance is generation-aware (CSME 16+ VPD/donor/SKU advice,
  protected-platform gate on ME erase in the Fix screen).
- Region-aware dual-chip split (at region boundaries, not equal halves),
  per-region file split, two-chip combine, and descriptor rebuild from a
  donor — all always new-file outputs with warnings.
- EC extraction v2 (KB9542, ITE IT82xx/IT85xx) sized/padded to the
  descriptor EC region.
- Structured SMBIOS parser for the identity view; read-only hex view with
  region/volume/file overlay.

**Reference data**
- 2025-era families added: HP EliteBook X G1i/G1a, EliteBook 8 G1i, ZBook
  Fury G11, OMEN 16/17 (2024–25); Dell Latitude 5430/7450/7650, Dell Pro
  14/16, XPS 14 (9440)/16 (9640), Precision 5690, Inspiron 3530/5440;
  Lenovo X1 Carbon G12/G13, T14 Gen 5/6, P14s Gen 5, ThinkBook 14/16 G7,
  Legion 5/7 (2024–25), Yoga Slim 7i. Year ranges extended to 2026.
- Four new guides (Sure Start, Dell BIOS_IMG.rcv recovery, LVFS/fwupd
  capsules, CSME 16–21) and glossary terms (PFAT, BIOS Guard, DUP, LVFS,
  BID, CSME, Sure Start, VSS).
- Editable hex view: click a byte, type a validated hex value (00–FF),
  stage edits, then review a confirmation list of every changed offset
  (with a protected-platform acknowledgement) before applying. Edits land
  on the in-memory copy only, are logged like other edits, can be reverted
  per byte, and are saved as a new file. The region/volume/file overlay
  stays.
- DMI transplant: parse identity fields (serial, UUID, product/SKU,
  asset tag…) from a second source dump and copy the picked fields into
  a new copy of the open image — equal-length only, mismatches skipped
  and shown in a before/after table. When the target has a detectable
  EC region holding the old value, the same copy is offered EC-side.
  The source file is never modified.
- VSS store backup/restore: export a parsed variable store (raw bytes +
  sidecar recording its offset/size) and restore it into a target image
  at the same store offset, size-validated (mismatches are refused),
  keeping the owned-hardware warnings.
- More vendor packages, still static (never executed): Toshiba
  COM-style update utilities, Sony VAIO Package Manager containers,
  Panasonic and Fujitsu SFX/UPC-style packages — marker-detected with
  firmware-validated sizing and honest unsupported-sub-format notes.
- Apple IM4P splitting: payloads located by their IM4P header and
  offered as named blobs. PBZX-compressed streams are detected and
  reported as not decoded (no PBZX decoder is bundled). Apple serial
  display is unchanged.
- Intel BIOS Guard script listing: PFAT script components are decoded
  into a read-only opcode/parameter listing on the Stock screen; a
  script that does not validate is shown as raw hex with a "script not
  decoded" note. No script editing or re-signing.
- GitHub update manager: a notify-only check for a newer release on
  startup (default on, at most one successful check per 24 hours, silent
  into the activity log when offline or rate-limited), a dismissible
  "BCF vX.Y.Z is available" banner with View release / Later, and a manual
  "Check for updates" in Settings, About and the Ctrl+K palette. Update
  choices are saved beside the appearance settings (`update.txt`).
- Optional automatic install (off by default): downloads only the portable
  Windows exe or the Linux AppImage, verifies SHA-256 against
  `SHA256SUMS.txt` before touching anything, replaces the running file and
  restarts. macOS stays notify-only; setup installers are never auto-run.
  With the startup check off, BCF makes zero network calls (see the README
  privacy notes).
- Tests: 100 unit tests (up from 90), all with synthetic fixtures and no
  real network calls.

**Sprints H–L additions (this upgrade)**

- *Opt-in online features (default OFF, zero network while off):* a master
  "Online features" toggle in Settings gates everything below — including
  the GitHub update check, which previously ran by default and now requires
  the master toggle too. Settings lists exactly which hosts are contacted
  (`api.github.com`, vendor support hosts, the Microsoft Update Catalog
  search page, and any https link the user pastes). Sub-toggles for vendor
  pages, downloads, the catalog, and the folder watcher.
- *Downloads tab:* vendor support-page links (HP SoftPaq by number, Dell
  driver ID, Lenovo/Samsung/Apple pages), a Microsoft Update Catalog search
  that opens the public search page in the browser (BCF does not scrape the
  catalog service, which needs a browser session — the user copies the
  download link back), and a direct-download manager: paste an https link,
  choose the save file, watch progress, get the SHA-256, then open the file
  in Stock Builder or the Inspector. Nothing is ever executed.
- *Folder watcher (opt-in):* polls one user-chosen folder (system temp by
  default) about every 1.5 s for new `.bin/.cap/.rom/.fd/.exe` files and
  offers to open the first new one. It never executes, never auto-imports,
  and takes a silent baseline when enabled.
- *Apple PBZX decoding:* PBZX streams are decoded (plain/stored chunks, XZ
  chunks via LZMA2 including real LZMA chunks, and raw LZMA1 chunks),
  reusing the shared LZMA1 decoder now dictionary-aware. Decoded blobs save
  and open as the decoded payload; undecodable streams report the specific
  chunk and reason. IM4P payloads open in the Inspector as before.
- *ME deep end:* conservative CSME marketing-name labels (16.1 LP =
  Alder/Raptor Lake P; 16 H = Alder/Raptor Lake H; 18–21 collective
  Arrow/Meteor/Lunar Lake-era label with no per-chipset claim) plus an
  optional user-supplied `cse-db.json` in the settings folder that overrides
  them; unknown tuples show raw fields. `$FPT` module listing with
  bounds-checked per-module extraction (read-only), `$FTBL`/`$BPDT`
  signature positions reported without decoding their contents, companion
  components (PMC/GSC/PCHC partitions and the FIT CSE entry) listed with
  version text only when it parses, and a PCI option-ROM scanner
  (55 AA + PCIR header, vendor/device/class/size, checksum reported
  honestly, per-ROM extraction).
- *More extractors (all static):* ASUS CAP 2 KiB-header payload detection
  and ASUS exe-installer packages; capsule full-image vs BIOS-region-only
  disambiguation by validating the descriptor inside the capsule;
  Phoenix TDK/SecureCore and Award CBROM/MODBIN paired-marker detection;
  Portwell EFI and Gigabyte desktop AMI package detection; HP EVSA
  signature location reporting (layout undocumented — location and bound
  only, no invented parser, truncated-input crash-safety tested).
  Toshiba/VAIO/Panasonic/Fujitsu spans now also note an inner Microsoft
  cabinet when one is present.
- *Vendor BIOS info + protection detection (display only):* Overview gains
  per-vendor evidence rows (HP BID/`XXX_MMmm`, Dell HDR/`.rcv`, Lenovo
  machine-type/family strings, ASUS board strings) and a "Locks &
  protections detected" report — password variable *names* (values never
  read), Absolute/Computrace strings, HP SWAT-related strings, Chromebook
  enrollment indicators, Apple Activation Lock-related strings — each with
  the legitimate owner-recovery route. Detection and guidance only: no
  password generators, no unlock codes, no removal/bypass of any kind.
- *MSDM own-key restore:* paste your own product key and BCF writes it into
  the MSDM table only when a readable ASCII slot already exists, repairing
  the ACPI checksum byte; when only the raw binary key field exists it
  explains that plainly instead of guessing an encoding.
- *Fix:* the shared LZMA1 decoder chose its distance-slot model from the
  length *including* the 2-byte minimum match length; corrected to the raw
  decoded length. Streams with short matches (valid LZMA2/XZ test vectors)
  that previously failed or decoded wrong now decode correctly; all
  existing firmware tests still pass.
- *Skipped, deliberately (L4 "disable onboard RAM"):* no public,
  documented, safe mechanism was found in this pass — RAM-down/disabled-RAM
  behaviour is board- and strap-specific vendor service territory, and
  inventing a patch risks unbootable machines. Skipped rather than guessed;
  revisit only with a documented mechanism.
- Detected-but-not-decoded in this pass, with reasons: Phoenix TDK module
  packing and Award CBROM/MODBIN containers (packed, not publicly laid out
  enough to decode safely); HP EVSA contents (undocumented layout — location
  only); `$FTBL`/`$BPDT` contents (signature positions only); LZMA2 chunks
  that continue LZMA state without a reset, and XZ blocks using non-LZMA2
  filters or unsupported check types (honest per-chunk errors); inner
  payloads of the Toshiba/VAIO/Panasonic/Fujitsu markers when no firmware
  validates inside and no cabinet is present (compressed sub-format).
- Tests: 127 unit tests (up from 100). New: PBZX plain/XZ-uncompressed/
  XZ-LZMA/raw-LZMA round-trips and hostile-input cases, OROM scan/checksum/
  truncation, ME marketing labels + external DB parsing + `$FPT` bounds,
  MSDM setter accept/refuse cases, EVSA truncation, Phoenix/Award/Gigabyte
  marker detection, protection-detection content, online-settings defaults
  (master OFF), and a disabled-download test proving no file is created
  (and no network attempt made) while online features are off.

## 1.2.0 — the any-BIOS edition

Completes the app for firmware from any major BIOS vendor.

**Opens more of any BIOS**
- Names the BIOS maker: AMI Aptio, AMI legacy, Insyde H2O, Phoenix SecureCore,
  Award, Byosoft, coreboot, Apple EFI, Microsoft UEFI, EDK II and U-Boot.
- Expands LZMA-compressed UEFI sections in memory, so volumes and files hidden
  inside a real AMI/Insyde/Phoenix image are listed and marked as expanded.
- Scans every descriptor region and the whole file for firmware volumes, then
  removes duplicates.
- Recognises AMD firmware directories (PSP/AMDF/AGESA) and coreboot images
  instead of calling them unrecognised.
- Reads the Management Engine / TXE firmware version and lists Intel microcode
  updates with revision and date.

**More reference data**
- 14 more machine families (Framework 16, Steam Deck OLED, Legion Go, ROG Ally
  X, Omen, TUF, Inspiron, Chromebook, Surface Laptop Studio, GL.iNet, MikroTik,
  Synology, Pine64, Orange Pi), for 65 families across 32 vendors.
- A new BIOS makers view with 12 profiles: era, layout, how to spot it, notes.
- Four new guide articles and nine new glossary terms.

**One-click installers (new packaging)**
- Windows: `bcf-<version>-windows-x64-setup.exe` per-user installer (Start Menu,
  uninstall entry, no admin rights) plus a standalone portable `.exe` that runs
  by double-click. The exe carries an embedded icon and version information.
- macOS: `bcf-<version>-macos.dmg` disk image containing **BCF.app** (universal
  Intel + Apple silicon) — drag to Applications and open.
- Linux: `bcf-<version>-linux-x64.AppImage` — one file, `chmod +x`, double-click;
  bundles the X11/Wayland runtime libraries, no installation or root needed.
- A proper application icon (`assets/bcf.png`, `.ico`, `.icns`, `.svg`, Linux
  desktop entry) ships with the project.

## 1.1.0 — the interactive edition

First public, open-source release.

**Understand an image**
- Detects raw dumps, Intel flash descriptors, UEFI capsules, firmware volumes
  and vendor update packages.
- Maps descriptor regions with overlap and out-of-range warnings.
- Parses UEFI volumes and the files inside them, with checksum checks.
- Lists readable strings with offsets; shows SHA-256 and simple checksums.
- Suggests machine families and flash chips that match the image size.

**Build, compare, repair**
- Stock builder scans OEM `.exe`, `.cab`, `.cap`, `.zip` and `.bin` packages for
  raw firmware candidates without running them.
- Region extraction and replacement, ME/TXE disable or erase, NVRAM clearing,
  password-marker scan, MSDM key backup, DMI/SMBIOS identity view, EC split,
  GbE MAC edit, equal-length text replace, volume checksum rebuild, capsule
  extraction, pad/resize, blank image and dump split.
- Byte-level comparison with a region-aware difference map and side-by-side
  hex view.
- Markdown image and comparison reports.

**Know before you flash**
- 50 machine families across 27 vendors.
- 50+ SPI flash chips with JEDEC IDs, voltage, package and erase geometry.
- 22 guide articles and a 37-term glossary.
- A JEDEC ID lookup in the app.

**Easier to use**
- Command palette (Ctrl K), shortcuts (Ctrl O, Ctrl ,, Ctrl 1–9, Esc).
- Clickable region and difference maps; hover to inspect, click for detail.
- Filter pills, copy buttons, expandable activity log, recent files and
  full-window drag and drop.
- Light/dark theme, text size and reduced motion, saved locally.
- Built-in file browser on every open and save action.

**Publishing**
- MIT licence.
- GitHub Actions workflow that builds Windows, macOS (universal) and Linux
  downloads and attaches them to a release.
- `PUBLISHING.md` with plain-language steps for a first release.
