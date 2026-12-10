# Implementation Prompt #4 — BCF: everything remaining (non-stop, to completion)

> Copy everything below the line into Craft Anything in this repo.

---

```
ROLE
You are the implementing engineer for BCF — BIOS Creator and Fixer (Rust/eframe, MIT,
offline-by-default, read-only toward hardware). Current state: v1.3.0 released (commits
8131b1c, 16fa277, 322c30b + tag v1.3.0). Sprints A–L + GitHub update manager are done:
127 tests passing, fmt/clippy/release clean. Version stays 1.3.0 in this run — extend the
CHANGELOG "Unreleased" section, do NOT bump version, do NOT push/tag/create releases.

WORKING MODE — NON-STOP UNTIL FINISHED
Implement Sprints M → R in order, continuously, without stopping to ask questions.
After EACH sprint run the full gate (below). Gate fails?: fix it (max 3 attempts on the
same failure, then write BLOCKED + evidence into your working notes, mark that item,
and CONTINUE with the next sprint — never silently loop, never stall everything on one item).
Undocumented sub-format after a real search?: detection + honest note, then continue.
External credentials/accounts unavailable (code-signing certs, store submissions)?:
build the complete gated pipeline + submission-ready files + docs, mark EXTERNAL-BLOCKED
with the exact owner action needed, and continue. Only stop early if every remaining item
is blocked by the same environmental cause. Finish means: every sprint is either DONE
(proven by gate output) or BLOCKED/EXTERNAL-BLOCKED with evidence — nothing skipped silently.

FIRST — READ BEFORE WRITING CODE
1. docs/research/upgrade-2026-hp-dell-lenovo-me.md and CHANGELOG.md (all sections to 1.3.0)
2. promptnow.md, promptnow2.md, promptnow3.md (previous Craft prompts — patterns to reuse:
   synthetic-test style, sprint gates, honest-limit reporting)
3. bios/biosCreator/app/Readme.txt — feature-clue list ONLY. Never copy code; never
   touch/commit anything from bios/; no keygen/unlock material, ever.
4. Current code map: src/main.rs (tabs/UI/App state), src/ui_kit.rs (toasts/pickers/hex
   editor/themes/config), src/updater.rs + src/online.rs (network, default-off rules),
   src/firmware.rs (analysis, LZMA decoder, sha256), src/toolkit.rs (find_blobs, MS-CAB),
   src/cse.rs, src/fit.rs, src/pfat.rs, src/vss.rs, src/smbios.rs, src/apple.rs (PBZX),
   src/orom.rs, src/protect.rs, src/repair.rs, src/edit.rs, src/devices.rs, src/chips.rs,
   src/knowledge.rs, src/report.rs, packaging/ (windows Inno, linux desktop, macos plist),
   scripts/build-appimage.sh, .github/workflows/release.yml.

SPRINT M — Extraction depth + release trust
M1. LZX cabinet decoder (src/toolkit.rs MS-CAB section): implement LZX folder decoding per
    the public Microsoft cabinet/LZX format (chunk/block headers, Huffman trees, RLE,
    sliding window) clean-room from the spec. MSZIP keeps working; Quantum also detected
    and honestly reported (decode only if the same engine cleanly covers it). Tests:
    synthetic LZX cabinet built by a small test encoder or spec test-vectors (no vendor files).
M2. Signed checksums: support minisign-compatible Ed25519 signing of SHA256SUMS.txt.
    - Release workflow: step gated on secret BCF_SIGNING_KEY — if present, sign the combined
      SHA256SUMS.txt and attach SHA256SUMS.txt.minisig; if absent, skip gracefully (release
      must never fail because an optional key is missing).
    - App (src/updater.rs): embed a SIGNING_PUBLIC_KEY const (empty = not configured);
      when configured, auto-update AND manual download verify the .minisig before trusting
      hashes; when not configured, keep today's SHA-match behaviour and say so in Settings.
    - Use a vetted pure-Rust Ed25519/minisign crate (justify in Cargo.toml comment like
      flate2/ureq). Tests with a throwaway test keypair (never the production key).
    - docs/SIGNING.md: exact owner steps to generate the key, store the secret, rotate it.
M3. Crash-safety hardening: add deterministic truncated/corrupted-input tests for every
    parser touched in M–Q (PBZX, PFAT, FIT, VSS, CSE, LZX, OROM, EVSA path). Add cargo-fuzz
    target files under fuzz/ (excluded from the default workspace so `cargo test` at root
    is unaffected) + fuzzing instructions in docs/testing.

SPRINT N — CLI, sessions, batch, undo
N1. CLI mode in the same binary (parse args BEFORE any GUI init in main()):
      bcf analyze <file> [--json] [--report out.md]
      bcf compare <a> <b> [--json] [--report out.md]
      bcf extract <file> --region <name|index> <out>   |  --blob <index> <out>
      bcf stock <package> [--list] [--extract <index> <out>]
      bcf check-updates [--json]        (reuses updater logic; respects offline settings)
      bcf --help / --version
    No args = GUI exactly as today. Exit codes: 0 ok, 2 usage, 3 input-error.
    JSON schemas are stable and documented in README. Pure parsing/serialization tests.
N2. Session persistence: Save/Load session (JSON, user-chosen path via existing Picker,
    + "Save workspace" button). Store: image paths + SHA-256 (re-read on load, warn if a
    file changed/vanished — never embed dumps), compare pair, active tab, notes text,
    transplant/hx-edit state where feasible. Round-trip test with synthetic temp files.
N3. Batch operations (new Tools section or tab, background thread + progress + cancel):
    folder analyze → table + CSV export; compare-every-file vs one reference; batch extract
    one region / one blob kind to an output folder with collision-safe names and a summary log.
N4. Unified undo/redo: snapshot-based EditStack in App (cap: last 8 snapshots or ~512MB,
    whichever first; label per op). Wire hex edits, text replace, region import/replace,
    VSS clears/imports, pad/resize, transplant applies. Ctrl+Z / Ctrl+Shift+Z + buttons.
    Pure stack-logic unit tests.

SPRINT O — Compare, reports, performance, diagnostics
O1. Three-way compare: optional third image in Compare tab; per-region byte-change counts
    for A–B, A–C, B–C plus semantic summary lines ("ME region changed", "NVRAM variables
    differ", "identical except FV checksums"). Tests on synthetic images.
O2. Rich reports (src/report.rs): self-contained HTML report (inline CSS, region map as
    inline SVG bar, warnings, checksums, protection findings) in addition to Markdown.
    PDF: only via a small justified pure-Rust crate; if unjustified, HTML + "print to PDF"
    note is the deliverable — do not fake a PDF. Report-kind picker in UI + CLI flag.
O3. Performance pass: profile analyze/edit on a 32MB synthetic image; remove redundant
    full-image clones where the API safely allows (borrow/Cow refactors), single-pass where
    low-risk. Add a CI-friendly timing smoke test (generous bound, no flaky assert) and
    document before/after in your report. Correctness gates outrank speed.
O4. Diagnostics export: About/Settings button writes a diagnostics .txt bundle (BCF/OS/arch
    versions, settings snapshot without secrets, last 200 activity-log lines, feature-state)
    via Picker. NEVER include dump bytes, file paths' directory parts beyond basenames,
    keys, or identity data.
O5. Persist light workspace state: recent files (load/save), last active tab, window size —
    same config-dir pattern as Appearance, backward-compatible defaults + tests.

SPRINT P — Localization + customization
P1. i18n framework (new src/i18n.rs): Language enum {En, Ar} persisted in settings;
    string-table lookup with English fallback; migrate at minimum: all tab labels, top bar,
    Settings, About, Home headings/buttons, status/toast templates, OS-pill labels.
    Arabic translations by you (careful, natural MSA, technical terms transliterated where
    Egyptian/Levantine repair slang is standard — keep firmware terms like BIOS/NVRAM in Latin).
    - Font: register an Arabic-capable font if a legally-redistributable file (OFL: Noto
      Naskh Arabic) can be vendored under assets/fonts/ WITH its license file; otherwise
      load a user font from the config dir and document it. Never bundle a font without license.
    - RTL: apply right-to-left layout for the main chrome where egui supports it without
      breaking widgets; at minimum Arabic text must render shaped correctly (no tofu boxes).
    - Tests: language parse/round-trip, lookupfallback, persisted settings compat.
P2. Themes: Accent color presets + custom hex (validated #RRGGBB) stored in Appearance
    (backward-compatible format extension + migration tests like existing appearance tests);
    theme mode System/Light/Dark using whatever egui/eframe exposes (best-effort, documented).
    Apply accent across widgets that currently hardcode ACCENT.
P3. User databases: optional JSON overrides/additions in config dir for devices, chips,
    and the ME tuple DB (H4 schema). Merge rules documented (built-in < user; user wins on
    same key), load errors shown in Settings, counts displayed. Pure merge-logic tests.
P4. User knowledge import: Learn tab loads .md files from a config-dir knowledge/ folder
    (title = first '#', otherwise filename), rendered as plain wrapped text (no HTML/JS).
    Parser tests incl. malicious-looking content treated as inert text.
P5. Shortcuts & layout: remappable main commands (palette/open/settings/tab-jumps at
    minimum) with conflict detection; density setting (Comfortable/Compact spacing);
    collapsible sidebar. Persist all; tests for bind parsing/conflicts.
P6. Plugin system (safe subset first): internal FirmwareParser trait + discovery of
    external data-descriptor plugins (JSON: signature, kind label, extractor hints) merged
    into find_blobs kinds. Dynamic-library loading ONLY via a versioned C ABI with
    libloading, DISABLED by default, unsigned-plugin warning banner, capability flags
    (analyze-only vs extract). If the .so/.dll path can't be made safe+testable in this run,
    ship trait+discovery+docs and mark the loader EXTERNAL-BLOCKED with evidence. No unsafe
    shortcuts, no exceptions-file; FFI panics must be caught at the boundary.

SPRINT Q — Distribution & release trust (prepare everything; gated on owner secrets)
Q1. packaging/ submissions-ready files:
    - packaging/winget/ (installer + locale + version manifests with REPLACE_ME version/sha
      placeholders + a fill-in script reading SHA256SUMS.txt)
    - packaging/homebrew/bcf.rb (cask template, same placeholder approach)
    - packaging/flatpak/io.github.mohaaw.bcf.yml + desktop + AppStream metainfo XML
      (metainfo also copied into the AppImage usr/share/metainfo to silence linuxdeploy)
    - packaging/snap/snapcraft.yaml, packaging/aur/PKGBUILD, packaging/deb + rpm spec skeletons
    - PACKAGING.md: exact submission steps per store. Do NOT submit anywhere (no accounts).
Q2. CI provenance: add SLSA attest-build-provenance for release artifacts if the token
    permissions allow (id-token: write, attestations: write); if the repo plan forbids it,
    document and continue. Keep release job green either way.
Q3. Code-signing readiness (all steps gated on secrets, absent secrets = today's behaviour):
    - Windows: signtool step if WIN_CSC_LINK + WIN_CSC_KEY_PASSWORD present (sign exe and
      setup exe before SHA step).
    - macOS: Developer ID sign + notarytool + stapler if APPLE_* secrets present.
    - docs/SIGNING.md covers cert acquisition. Never commit secrets; CI logs must never print them.
Q4. WASM demo (attempt; native must stay green): web/ scaffold building the app for
    wasm32 with browser file-input → in-memory bytes → existing analyze/report paths,
    feature-gated so native builds are untouched. If the std::fs-based UI blocks this after
    the 3-attempt rule, deliver the spike findings + screenshots of the blocker and mark
    EXTERNAL-BLOCKED — do not destabilize the native app for the web build.

SPRINT R — Samples, media, docs
R1. Optional real-sample harness: samples/ dir (gitignored; add to .gitignore if absent)
    + tests gated on env BCF_TEST_SAMPLES=1 that run analyze/find_blobs over any files found
    and only assert "no panic + completes". Never commit samples.
R2. Media: try to capture real GUI screenshots (virtual display if tooling exists in the
    environment: xvfb + a screenshot CLI); if impossible here, add docs/capture-screenshots.sh
    + honest note. Embed assets/poster-bcf.png in README hero (width ~720) and any real
    screenshots under a Screenshots section.
R3. Docs pass: README (CLI, sessions, batch, i18n, themes, signing status, packaging links,
    test count), CHANGELOG Unreleased extension per sprint, CONTRIBUTING packaging notes,
    PUBLISHING.md asset table unchanged names (v1.3.0 filenames stay until next bump).

EXPLICITLY FORBIDDEN (unchanged from previous prompts)
- Master-password generation; per-model password unlock algorithms; service-tag unlock codes;
  SWAT/Absolute or Chromebook unenrollment REMOVAL; Apple Activation Lock / iCloud / EFI
  password bypass; executing vendor updaters; credential harvesting; shipping vendor blobs.
  Detection + explanation + owner-recovery guidance (protect.rs) is the ceiling here.
- Silently enabling network callers: every online feature stays opt-in (updater check may
  default on for notify-only as already shipped; downloads/FileMon default OFF).

HARD CONSTRAINTS
- Rust, existing style, clean-room format implementations (public specs/research only,
  no pasted third-party code; new deps justified in Cargo.toml comments like flate2/ureq).
- Read-only toward hardware; every write = new named file; Sure Start/Boot Guard gates intact.
- All 127 existing tests keep passing. New unit tests per parser/tool/service, including
  truncated-input crash-safety tests. Synthetic fixtures only.
- Measure twice on perf (O3) and GUI changes: run the app path you touched (headless test
  compile is necessary but note any manual GUI check you could/couldn't do).
- Gates after EVERY sprint: cargo build --release, cargo test, cargo fmt -- --check,
  cargo clippy -- -D warnings. Paste real outputs in the final report.
- Do NOT bump version, do NOT git push/tag/release, do NOT use/commit any secret values.

REPORT BACK WITH
- Per-sprint DONE/BLOCKED/EXTERNAL-BLOCKED table with evidence, test-count delta,
  every gate output, dependency additions with justification, new asset/file inventory,
  honest unsupported-format list, owner actions needed (signing keys, store accounts,
  sample files to test with), and manual-test notes. No "done" claim without command output.
```
