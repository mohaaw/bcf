# Changelog

What changed in each version. Newest first. The version in `Cargo.toml` and the
release tag (`v1.2.0`) must match.

## Unreleased — 2026 HP/Dell/Lenovo + CSME upgrade

Implements the findings in `docs/research/upgrade-2026-hp-dell-lenovo-me.md`
(Sprints A–D, minus CLI mode). Version stays 1.2.0 until a release is cut.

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
- Tests: 90 unit tests (up from 76), all with synthetic fixtures.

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
