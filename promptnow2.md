# Implementation Prompt #2 — BCF: remaining BiosCreator features worth adding

> Copy everything below the line into Craft Anything in this repo.

---

```
ROLE
You are the implementing engineer for BCF — BIOS Creator and Fixer (Rust/eframe, MIT,
offline, read-only toward hardware). Previous upgrade is already merged (commit 8131b1c):
CSME manifest parser, Dell HDR/PFS/.rcv, HP SoftPaq/@AMI, PFAT, FIT, VSS, 2025 devices —
76 tests passing, fmt/clippy/release clean, version still 1.2.0 with an "Unreleased"
CHANGELOG section you must extend (do not bump the version, do not tag/push/release).

FIRST — READ BEFORE WRITING CODE
1. docs/research/upgrade-2026-hp-dell-lenovo-me.md (previous findings; your Sprint A–C work)
2. bios/biosCreator/app/Readme.txt — original BiosCreator changelog. Feature-clue list ONLY:
   never copy its code, never touch/commit anything from bios/, never use keygen/unlock material.
3. Current code: src/main.rs (UI/tabs), src/ui_kit.rs (widgets incl. read-only hex view),
   src/toolkit.rs (stock builder/blob kinds), src/edit.rs, src/repair.rs, src/vss.rs,
   src/smbios.rs, src/firmware.rs, src/knowledge.rs.

GOAL
Close the remaining worthwhile gaps vs the original BiosCreator, in this priority order:

SPRINT E — Editors & identity tools (do first)
E1. Editable hex view (src/ui_kit.rs + main.rs): upgrade the read-only hex view into an
    editor: click a byte, type a new hex value (validated 00–FF), edit applies to the
    in-memory copy only (App already works on copies) and is recorded like other edits
    (activity log + confirm dialog listing changed offsets). Region/volume/file overlay
    highlighting from the current hex view must stay. "Revert byte" per change if practical.
E2. DMI transplant (src/smbios.rs + toolkit.rs + main.rs Tools tab):
    - Parse identity fields from TWO open dumps (source + target) using the structured
      SMBIOS parser; let the user pick fields (serial, UUID, SKU, asset tag…) and copy
      source → target with equal-length, in-place writes into a NEW file (never modify
      the opened source file). Show before/after table; warn if lengths differ (skip field).
    - EC sync helper: when an image contains a detectable EC region, also show EC-side
      identity strings found by the existing EC hint scan and offer the same copy per field.
E3. NVRAM store save/restore (src/vss.rs):
    - Export the parsed VSS store region to a file (raw store bytes + metadata sidecar
      name), and import/restore a previously exported store into a target image at the
      same store offset (size-validated, warns on mismatch). This is backup/restore of the
      user's own settings store — keep the existing owned-hardware warnings.

SPRINT F — More vendor package extractors (src/toolkit.rs find_blobs, same static no-exec rule)
F1. Toshiba COM-style update files + Sony VAIO Package Manager containers: signature-scan
    based blob detection with named kinds (mirror the existing Blob{kind,detail} pattern),
    candidates sized by inner headers/descriptor validation, no execution, honest
    "unsupported sub-format" notes where parsing is incomplete.
F2. Panasonic + Fujitsu (SFX/UPC-style) update packages: same pattern — detect container,
    recursively scan payloads with existing logic, surface BIOS/EC/ME candidates.
F3. Apple IM4P package splitting (new src/apple.rs or toolkit section): detect IM4P payloads
    (and PBZX-compressed streams if encountered: report honestly if a decoder is missing),
    extract firmware payloads as named blobs; Apple serial display stays as-is (no iCloud,
    no EFI password decoding).

SPRINT G — BIOS Guard script view (src/pfat.rs extension)
G1. Decompile/display the Intel BIOS Guard script blocks inside PFAT components as a
    readable opcode/parameter listing (read-only view in the PFAT/stock screen).
    No script editing, no re-signing, no bypass help text. If any script sub-format is
    undecodable, show raw hex + an honest "script not decoded" note.

EXPLICITLY OUT OF SCOPE (do not implement, do not stub)
- Online features: downloads tab, MS Update Catalog / vendor downloaders, ME database
  downloads, self-updater, temp-folder file monitoring. BCF stays offline. If you find a
  natural place where a manual "downloaded file" hint helps users, a static hint label is OK.
- Password/unlock suite: supervisor-password unlocks per model, Dell service-tag unlocks,
  Surface unlocks, SWAT/Absolute removal, master-password generation, Chromebook
  unenrollment/device-secret handling. Detection/reporting already in app is enough.
- MEAnalyzer MEA.dat repository matching and CSE module unpacking (future research, not now).
- Windows-key *setting* (BCF backs up MSDM only — keep it that way).

HARD CONSTRAINTS
- Rust, existing module style. Synthetic test fixtures only (in #[cfg(test)]), never real
  vendor firmware. Ship no vendor blobs/keys/logos.
- Read-only toward hardware; every write produces a new named file; keep all existing
  Sure Start / Boot Guard / protected-platform warnings, and gate new edit features with them.
- All 76 existing tests must keep passing; add unit tests for every new parser/tool
  (hex edit validation, transplant length rules, VSS export/import round-trip, each new
  extractor signature with a synthetic container).
- Finish only when clean: cargo build --release, cargo test, cargo fmt -- --check,
  cargo clippy -- -D warnings. Paste real outputs in your report.
- Update CHANGELOG.md (extend the Unreleased section) and README.md feature list where
  behavior changed. Do NOT bump Cargo.toml version, do NOT git push/tag/release.

REPORT BACK WITH
- Per-sprint summary + test count delta, fmt/clippy/release outputs,
  formats detected-but-not-decoded (honest list), and manual synthetic-fixture notes.
```
