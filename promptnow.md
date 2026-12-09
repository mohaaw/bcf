# Implementation Prompt — BCF Upgrade (HP / Dell / Lenovo new-laptop fixes + CSME 16–21)

> Copy everything below the line into a fresh agent session in this repo. It is self-contained.

---

```
ROLE
You are the implementing engineer for BCF — BIOS Creator and Fixer, a free MIT-licensed
Rust/eframe firmware toolkit (Windows/macOS/Linux, offline, read-only toward hardware).
Repo root contains Cargo.toml (package `bcf`, version 1.2.0), src/*.rs (9 modules),
.github/workflows/{ci,release}.yml, packaging/, scripts/, assets/.

FIRST — READ BEFORE WRITING ANY CODE
1. docs/research/upgrade-2026-hp-dell-lenovo-me.md  (THE findings report this task implements — follow its §6 priorities and §7 sprint order)
2. README.md (usage/safety stance), CHANGELOG.md, PUBLISHING.md
3. bios/biosCreator/app/Readme.txt — the ORIGINAL tool's changelog (v2.0.10→v2.1.21).
   Use it ONLY as a feature/format clue list. Do NOT copy its code, do NOT include any
   keygen/license/unlock material from bios/, and never commit anything from bios/.
4. Current code you will extend: src/repair.rs (ME), src/toolkit.rs (stock builder, ME/FPT,
   NVRAM), src/firmware.rs (analysis, vendor scoring), src/edit.rs, src/devices.rs,
   src/chips.rs, src/knowledge.rs, src/main.rs (UI), src/ui_kit.rs.

GOAL
Close the "2023–2026 HP/Dell/Lenovo laptop" gaps identified in the research report:
CSME 16–21 identification, vendor package extraction (HP SoftPaq/Winflash, Dell HDR/PFS/.rcv,
Lenovo InnoSetup/Insyde/LVFS capsules), AMI PFAT + FIT/BPDT parsing, VSS variable-store
parsing, protection detection (HP Sure Start, Boot Guard, Computrace), and 2025 device data.

HARD CONSTRAINTS (non-negotiable)
- Rust only, following existing module style. No new runtime network features: app stays offline.
- Read-only toward hardware. Every edit/repair builds a NEW file; never modify the opened file.
- Ship NO vendor firmware, keys, logos, or private dumps. Test fixtures must be synthetic bytes
  built in #[cfg(test)] code (see existing tests), never real vendor images.
- NO password generators, NO master-password tools, NO SWAT/Absolute/Computrace/iCloud bypass
  tooling, NO running vendor updater executables. Detection + explanation + settings/NVRAM
  reset on owned hardware with clear warnings = allowed. Bypasses = forbidden.
- Clean-room: implement formats from their documented structures/signatures (cite format names
  in code comments). You may consult public research (platomav MEAnalyzer/BIOSUtilities
  behavior, Dell/HP/Lenovo public docs) but do not paste their code.
- Keep every existing warning honest: if a feature cannot work on Boot Guard / Sure Start /
  signed-firmware machines, the UI must say so before the user writes anything.
- All 47 existing tests must keep passing. Add unit tests for EVERY new parser (synthetic
  fixtures like existing tests in toolkit.rs/firmware.rs).
- Before finishing: `cargo build --release`, `cargo test`, `cargo fmt -- --check`,
  `cargo clippy -- -D warnings` — all clean. Show real command output.

SPRINT A — P0 (do this first, ship-ready)
A1. CSME manifest parser (new src/cse.rs, wire into toolkit::analyze_me + firmware notes):
    - Locate $MN2/$MAN2 manifest inside the ME region; decode version, build date, SKU
      (CON/COR/SLM/CHR), platform (H/LP/V/N), size; support generations 11–21 with correct
      labels (e.g. 16.1.xxxxx_COR_LP_A style), falling back to current FPT/version heuristics
      only when no manifest exists. Replace the `best_version` guesswork as primary source.
    - Surface: full version string, SKU, platform, date in ME info + image report.
    - Tests: synthetic manifest bytes for CSME 16.1 COR_LP and 18.x CON_H.
A2. Dell HDR + BIOS_IMG.rcv extraction (src/toolkit.rs find_blobs / stock builder):
    - Recognize Dell HDR capsules statically: BIOS blob signature 02 02 70 02, ME blob
      signature 20 20 80 0F; bound sizes by the image descriptor (FLCOMP/region map).
    - Recognize plain .rcv recovery images (BIOS_IMG.rcv) as descriptor images.
    - Name candidates clearly (BIOS region / ME region / full image). Never execute the .exe.
    - Tests: synthetic HDR blobs (BIOS+ME) inside a fake MZ wrapper.
A3. HP SoftPaq static chain (src/toolkit.rs):
    - Detect 7z-SFX SoftPaq executables (MZ with embedded 7z signature); enumerate inner
      payloads (Winflash.exe/BIOSUpdate.exe/HPQFlash) by scanning for MZ offsets.
    - Detect AMIUCP "@AMI" payloads inside those; surface inner BIOS candidate as BID-style
      stock image; parse HP BIOS family/version from XXX_MMmm.bin-style strings and BID text.
    - ROM.CAB: implement MSZIP decompression (add flate2 dependency); if LZX detected,
      report it honestly ("LZX cabinet — needs a dedicated decoder") instead of failing silently.
    - Tests: synthetic SFX with nested MZ containing @AMI + fake BIOS region.
A4. Protection detection (src/firmware.rs analyze + Overview UI in src/main.rs):
    - Scan existing strings for: HP Sure Start, Endpoint Security Controller, BID, Absolute,
      Computrace, Boot Guard hints. When found, add a prominent warning note:
      "This image appears to come from a protected platform (HP Sure Start / signed firmware):
      edits may be rejected or automatically reverted. Keep your verified backup."
    - Tests: synthetic image containing each marker.
A5. 2025 device data (src/devices.rs): add HP EliteBook X G1i/G1a, EliteBook 8 G1i,
    ZBook Fury G11, OMEN 16/17 2024–25; Dell Latitude 5430/7450/7650, Pro 14/16, XPS 14/16
    (9440/9640), Precision 5690, Inspiron 3530/5440; Lenovo ThinkPad X1 Carbon G12/G13,
    T14 Gen 5/6, P14s Gen 5, ThinkBook 14/16 G7, Legion 5/7 (2024–25), Yoga Slim 7i.
    Extend years fields past 2024. Keep entries factual/service-manual grade only.
A6. Knowledge articles (src/knowledge.rs): "HP Sure Start: why your edit reverted",
    "Dell BIOS_IMG.rcv and the Ctrl+Esc recovery flow", "Lenovo LVFS/fwupd signed capsules",
    "CSME 16–21: what changed since ME 11". Update glossary (PFAT, BIOSGuard, DUP, LVFS, BID).

SPRINT B — P1 core parsers
B1. AMI PFAT extractor (new src/pfat.rs): signature _AMIPFAT.AMI_BIOS_GUARD_FLASH_CONFIGURATIONS;
    main header + component table, nested PFAT, trailing OEM data; bound BIOS component to
    correct size (descriptor FLCOMP/region sizes — the classic "extracted region too long" bug);
    warn that merged components do not necessarily form a flashable image. Hook into stock builder.
B2. FIT/BPDT (IFWI) parser (new src/fit.rs): FIT header search near end of BIOS region
    (0xFFFFFFC0 pointer), entry types (microcode, startup ACM, BIOS Guard KM/BPM, IBB/OBB, ME,
    FV, DER/OBB…), plus flash-descriptor permission bits + PR0–PR5 if present. UI: "What will
    the hardware refuse?" panel listing protections found.

SPRINT C — P1 data & tools
C1. VSS/VSS2 variable-store parser (new src/vss.rs): locate Aptio VSS store in BIOS region,
    parse entries (GUID, UTF-16 name, data, state) — structured NVRAM view; targeted
    "clear variable by name" replacing/augmenting blind marker blanking in repair.rs
    (keep the heuristic path, clearly labeled best-effort).
C2. Dell PFS extractor + Lenovo InnoSetup/Insyde-iFlash static payload scan (recursive
    find_blobs on inner payloads; fwupd .cab = MSCab via A3 decoder).
C3. Region-aware dual-chip tools (src/edit.rs): split full image by descriptor regions into
    per-chip files (not equal halves) and combine two chip files back; FD descriptor rebuild
    (FLMAP0/1/2/3) from a donor/backup descriptor — always as new-file output with warnings.
C4. EC extraction v2 (src/toolkit.rs): KB9542 + ITE IT82xx/IT85xx signatures inside BIOS
    region, extract/resize to descriptor EC region size with 0xFF padding.

SPRINT D — P2 (only if A–C are clean)
D1. CSME-aware ME service guidance in repair.rs: per-generation advice from A1 parser
    (HAP applicability, VPD preservation warning, donor matching by SKU+platform string).
    Do NOT blind-erase ME on Sure Start business models without the A4 warning gate.
D2. SMBIOS structured parser (src/smbios.rs) for identity view (types 0/1/2/3/17…).
D3. Read-only hex view with region/volume overlay (src/ui_kit.rs widget + main.rs tab).

RELEASE HYGIENE
- Update CHANGELOG.md (new section), README.md (features/downloads if behavior changed),
  docs/research report status checkboxes if you track them there.
- Bump version in Cargo.toml only when told to cut a release. Do NOT push, tag, or create a
  GitHub release unless explicitly instructed in that session.
- Commit in logical commits per sprint (e.g. "cse: parse \$MN2 manifest (CSME 16-21)").

REPORT BACK WITH
- Per-sprint summary, new tests count, full cargo test/fmt/clippy output,
  known limitations (formats detected-but-not-decoded, protections that block edits),
  and manual test notes (which synthetic fixtures you built). No "done" claims without output.
```
