# Implementation Prompt #3 — BCF: remaining BiosCreator features, non-stop

> Copy everything below the line into Craft Anything in this repo.

---

```
ROLE
You are the implementing engineer for BCF — BIOS Creator and Fixer (Rust/eframe, MIT,
offline-by-default, read-only toward hardware). Current state: commits 8131b1c + 16fa277
merged (Sprints A–G: CSME manifest, Dell HDR/PFS/.rcv, HP SoftPaq/@AMI, PFAT, FIT, VSS,
hex editor, DMI transplant, Toshiba/VAIO/Panasonic/Fujitsu detectors, Apple IM4P,
BIOS Guard script view). 90 tests passing, fmt/clippy/release clean. Version still 1.2.0
with an "Unreleased" CHANGELOG section — extend it, do NOT bump version, do NOT push/tag.

WORKING MODE — NON-STOP
Implement Sprints H → L in order, continuously, without stopping to ask questions.
After each sprint: run the full gate (below). If a gate fails, fix it (max 3 attempts per
failure, then log BLOCKED with evidence and CONTINUE to the next sprint — never silently
loop, never stall the whole run on one item). If a sub-format is undocumented after a
reasonable search, implement detection + an honest "unsupported sub-format" note and move on.
Only stop early for a hard blocker that affects every remaining sprint.

FIRST — READ BEFORE WRITING CODE
1. docs/research/upgrade-2026-hp-dell-lenovo-me.md (previous findings/sprints)
2. bios/biosCreator/app/Readme.txt (original changelog v2.1.21→2.0.10) — feature-clue list
   ONLY. Never copy its code; never touch/commit anything from bios/; no keygen material.
3. Current code map: src/main.rs (tabs/UI), src/ui_kit.rs (toasts/pickers/hex editor),
   src/toolkit.rs (find_blobs + MS-CAB/MSZIP), src/firmware.rs (analysis + private LZMA
   decoder), src/cse.rs, src/fit.rs, src/pfat.rs, src/vss.rs, src/smbios.rs, src/apple.rs,
   src/repair.rs, src/edit.rs, src/devices.rs, src/knowledge.rs, src/report.rs.
4. README.md Privacy/Safety sections (your online work must update them honestly).

SPRINT H — Opt-in online features (ALL default OFF; zero network when disabled)
H1. Settings master toggle "Online features" (default OFF) + sub-toggles, persisted in the
    ui_kit.rs-style config (new update/online.txt or extend existing — follow test pattern).
    When the master toggle is off: no sockets, no threads phoning home, Downloads tab shows
    a clear "disabled — enable in Settings" state. UI text must disclose exactly which
    hosts get contacted when enabled.
H2. Downloads tab (new Tab in main.rs, keyboard shortcut follows Ctrl+1-9 pattern):
    - Vendor update URL builders + "open vendor page" (browser) for HP SoftPaq, Dell
      support/DUP, Lenovo PC Support, Samsung, Apple firmware pages.
    - Microsoft Update Catalog: implement search/download against its public web service
      endpoints only if they respond to a plain HTTPS GET with a browser UA from a normal
      client; otherwise fall back to builder+open-in-browser. No scraping behind login,
      no bypassing CAPTCHAs/rate limits; polite single requests, timeouts, UA "BCF/<ver>".
    - Download manager: download selected file to user-chosen folder (existing Picker),
      progress via status/toast, SHA-256 shown after download (reuse firmware::sha256),
      then offer "Open in Stock Builder" (existing flow). HTTPS via ureq+rustls
      (add dependency like flate2 with a justifying comment; no default-feature bloat).
H3. FileMon watcher (opt-in sub-toggle): background thread polling (std::fs only, ~1-2s)
    a user-configurable watch folder (default: %TEMP% / TMPDIR + optional SWSetup) for
    newly appearing .bin/.cap/.rom/.fd/.exe files; when found, toast "New firmware-like
    file appeared — Import?" with buttons to open it in Inspector/Stock Builder.
    NEVER execute, never auto-import destructively, never watch outside chosen folders.
H4. External ME database update: loader for an optional JSON database in the BCF config
    dir (schema: manifest-tuple → marketing name/notes). No bundled hosted URL until a
    release provides one; Settings shows current DB source/path and "None loaded" honestly.

SPRINT I — Apple deepening (detection + own-dump tools only)
I1. PBZX decoder (src/apple.rs): parse PBZX chunked container (magic, chunk type/length
    table), decode LZMA chunks reusing the firmware.rs LZMA decoder (refactor visibility
    minimally), reassemble payload, surface as blobs. Synthetic PBZX fixtures in tests
    (build tiny LZMA stream with existing encoder? If no encoder exists, hand-craft stored/
    uncompressed chunks + one small LZMA chunk via a minimal fixture). Honest errors otherwise.
I2. IM4P payloads openable in the inspector (open_bytes path) so existing tools apply.
    Serial field editing stays the existing generic equal-length edit on the user's own dump.

SPRINT J — ME deep end (src/cse.rs, src/fit.rs, new src/orom.rs)
J1. Manifest-tuple knowledge base: built-in static table mapping (major.minor, SKU, platform)
    → platform marketing names (e.g. 16.1 COR_LP = Alder/Raptor Lake P; 18/19/20/21 Arrow/
    Meteor/Lunar Lake-era labels where publicly documented) + optional JSON DB merge (H4).
    Never claim a mapping you cannot source; unknown tuples display raw fields.
J2. CSE module unpacking (read-only extraction): from $FPT entries and (where present)
    LT/FTBL structures, list modules (FTPR, NISP, MFS, kernel…) with offsets/sizes and
    allow extracting each module to its own file. Validate bounds; no rebuilding/signing.
J3. Companion components: from FIT/BPDT entries, name GSC/PMC/PCHC entries present and
    show version strings when their headers parse; otherwise name+offset only.
J4. OROM parser (new src/orom.rs): scan BIOS region volumes for PCI option ROMs
    (55 AA signature + PCIR header: vendor/device IDs, class code, image length,
    checksum byte validation) — list + extract per ROM, report bad checksums honestly.

SPRINT K — Remaining extractors (src/toolkit.rs, static, no-exec, honest flags)
K1. ASUS quirks: 2 KB CAP header strip detection; capsule that contains BIOS-region-only
    vs full-size image disambiguation using descriptor FLCOMP/size validation (fix the
    classic over-long/under-long candidate sizing); ASUS exe-installer payload scan.
K2. Phoenix TDK packer + Award module containers: signature detection + component listing
    where the public layout is documented; otherwise detector + "unsupported sub-format".
K3. Portwell EFI + Gigabyte desktop AMI capsules: same detector pattern.
K4. HP EVSA: detect EVSA signature/region, bounds-check and report location/size only
    (do not invent a parser for an undocumented layout; a crash-safety test with truncated
    EVSA bytes is mandatory).
K5. Deepen Toshiba COM / VAIO / Panasonic / Fujitsu inner payloads: decode the documented
    inner containers where feasible (reuse MSZIP/LZMA paths), keep honest flags elsewhere.

SPRINT L — Misc + protection DETECTION (explicitly not bypasses)
L1. Per-vendor BIOS Info enrichment in Overview: structured rows per detected vendor
    (HP: BID + XXX_MMmm version; Dell: HDR/.rcv version fields; Lenovo: machine-type +
    capsule version strings; ASUS: board name strings) — display only.
L2. Windows OEM key setter (own-key restore): let the user paste THEIR OWN product key and
    write it into the MSDM table when a readable ASCII key slot already exists in their
    dump (structure-validated, checksum byte repaired, new output file). If only the raw
    binary key field exists, explain plainly instead of guessing an encoding.
L3. Lock/protection DETECTION report (new section in Overview + image report):
    - Detect and list: supervisor/power-on password variable PRESENCE by name (VSS names,
      never values), Absolute/Computrace persistence module strings, HP SWAT-related
      strings, Chromebook enrollment indicators (VPD/crossystem strings), Apple Activation
      Lock-related strings in EFI variables when present.
    - For each: plain-language explanation + the legitimate owner-recovery route
      (vendor proof-of-ownership process, authorised service, settings reset on owned
      hardware via existing VSS clear-by-name). NO removal, NO generation, NO bypass.
L4. "Disable onboard RAM" (#142 in original): research only inside this sprint — if no
    public, documented, safe mechanism is found, SKIP it and document why in the changelog.
    Do not invent a patch.

EXPLICITLY FORBIDDEN (do not implement in any sprint)
- Master-password generators; per-model supervisor/BIOS password unlock algorithms
  (Lenovo/HP/Dell/Surface); Dell service-tag unlock codes; SWAT or Absolute Persistence
  REMOVAL; Chromebook unenrollment/device-secret bypass; Apple iCloud/Activation Lock or
  EFI password bypass/decoding; executing any vendor updater; credential/secret harvesting.
  Detection + guidance (L3) is the ceiling for this category.

HARD CONSTRAINTS
- Rust, existing style. Synthetic fixtures only; ship no vendor firmware/keys/logos.
- Offline-by-default: master online toggle OFF = zero network calls (H1 tests/logic must
make this structurally true, not just visually).
- Read-only toward hardware; every write = new named file; keep Sure Start/Boot Guard gates.
- All 90 existing tests keep passing; new unit tests per parser/tool (synthetic containers,
  truncated-input crash-safety cases mandatory for new parsers).
- Fact-check vendor claims against public docs; unknown → display raw/unknown, never guess.
- Gates after EVERY sprint: cargo build --release, cargo test, cargo fmt -- --check,
  cargo clippy -- -D warnings. Paste real outputs in your final report.
- Update CHANGELOG.md Unreleased section + README (features, downloads/privacy disclosure
  for online toggles). Do NOT bump version, do NOT git push/tag/release.

REPORT BACK WITH
- Per-sprint results + test-count delta, all gate outputs, list of formats
  detected-but-not-decoded with reasons, skipped items (incl. L4 decision) with evidence,
  and manual synthetic-test notes. No "done" claim without command output.
```
