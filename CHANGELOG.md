# Changelog

What changed in each version. Newest first. The version in `Cargo.toml` and the
release tag (`v1.1.0`) must match.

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
