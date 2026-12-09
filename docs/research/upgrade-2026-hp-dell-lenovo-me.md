# BCF Upgrade Research — HP / Dell / Lenovo "new laptop" fixes + ME (CSME 16–21)

*Research only. Sources: current `src/**`, folder material (`bios/biosCreator/app/Readme.txt` = original BiosCreator 2.1.22 changelog, `investigation.cany` = empty), and web research (MEAnalyzer/BIOSUtilities upstream, HP Sure Start whitepaper, Dell support KBs, LVFS/fwupd). No code was changed for this report.*

> **Status update (implemented):** Sprints A–C and D1–D3 from §6/§7 are
> implemented in the working tree (CSME manifest parser, Dell HDR/PFS,
> HP SoftPaq/@AMI chain, MSZIP cabinet decoding with honest LZX reporting,
> PFAT extractor, FIT parser, protection banner, 2025 device data, VSS
> parser + targeted clear, region-aware dual-chip/FD tools, EC v2,
> SMBIOS parser, hex view). CLI mode (§6 item 15) was not built. Remaining
> unknowns, tracked in the investigation: PFAT section/RSA sizes across
> revisions and MSZIP cross-block dictionary references need validation
> against real vendor samples owned by the maintainer. 76 unit tests pass;
> fixtures are synthetic only.

---

## 1. Executive summary

BCF 1.2.0 is a strong *generic* inspector, but for **2023–2026 HP/Dell/Lenovo laptops** it is missing exactly the layer the original tool spent 2020–2024 building:

1. **Vendor package extraction** — BCF scans packages for blobs (`src/toolkit.rs:225 find_blobs`) but cannot *unpack* HP SoftPaq/Winflash, Dell HDR/PFS, or Lenovo InsydeFlash/InnoSetup packages. This is the #1 real-world job (get a flashable dump from a vendor `.exe`).
2. **CSME identification** — ME handling is "HAP bit or erase the region" (`src/repair.rs:104`) with a heuristic version guess (`src/toolkit.rs:402 best_version`, major 5–30). New laptops run **CSME 16.1, 17, 18, 19, 20, 21** with manifest-based SKU/platform data BCF never reads.
3. **Modern protections are invisible** — HP Sure Start Gen7 (protects BIOS **and** ME, self-heals), Dell signed DUPs + `BIOS_IMG.rcv` recovery images, Lenovo LVFS-signed capsules with Boot Guard. BCF neither detects nor explains them; it can cheerfully offer ME edits that Sure Start will silently revert.
4. **Reference data stops at 2024** — `src/devices.rs` has zero 2025 families; new Dell Latitude/XPS 9000-series, HP EliteBook X G1i / ZBook Fury G11, Lenovo ThinkPad X1 Carbon G12/G13, T14 Gen 5/6 are absent.

The original tool's changelog in your folder is effectively a roadmap: PFAT extraction, HP Winflash/BID handling, Dell HDR formats, Lenovo AMD utilities, EC firmware-in-BIOS, VSS NVRAM parsing, FD repair. Most of it is implementable statically (no execution) in Rust.

---

## 2. What your folder sources contain

| Source | Value |
|---|---|
| `bios/biosCreator/app/Readme.txt` (v2.0.10 → v2.1.21 changelog) | **Highest-value document in the folder.** Years of HP/Dell/Lenovo extraction fixes, PFAT, BIOSGuard size bug, VSS parsing, EC tools. Feature list extracted in §4. |
| `bios/biosCreator/app/regions/` | Empty in this copy. |
| `investigation.cany/investigation/findings.md` | Empty ("None yet"). |
| `reference/`, `checks/asks/` | Empty. |
| `bios/biosCreator/README.md`, `keygen/` | Licensing/unlock research for the original — **not** product features; ignore for BCF (and never ship). |

External reference implementations to mirror (all BSD/public research tools, reimplement clean-room in Rust):
- **platomav/MEAnalyzer** — CSME 11–15 official support, FPT/BPDT/LT/FTBL/VFS parsing (original BiosCreator credits it too).
- **platomav/BIOSUtilities** — AMI PFAT extractor, AMI UCP extractor, **Dell PFS extractor**, Dell HDR extractor, Insyde iFlash extractor.
- **TnD MEA++ (2025)** — community CSME **18/19/20/21** identification (family/SKU/platform/date from HEX) — proof the data is statically readable from manifests.
- **zelak/dell-bios-recovery** — Dell `/writehdrfile` HDR capsule layout: BIOS starts `02 02 70 02`, ME starts `20 20 80 0F`, sizes from those blobs; `/ext` also dumps `ME.bin`.

---

## 3. Current BCF audit (evidence)

| Capability | Today | Evidence |
|---|---|---|
| ME disable | HAP bit16 + AltMeDisable bit7; or erase whole ME region to 0xFF | `src/repair.rs:104-197` |
| ME version | Label search ("ME Version") else heuristic `major.minor…` with major 5–30 | `src/toolkit.rs:380-434, 501-504` |
| ME structure | `$FPT` header + up to 64 entries (name/owner/offset/len) | `src/toolkit.rs:452-517` |
| Vendor guess | String scoring (lenovo/dell/hp + families) | `src/firmware.rs:1213-1302` |
| Package scan | Descriptor sig, `_FVH`, 3 capsule GUIDs, MSCF/MZ/PK noted **but not unpacked** | `src/toolkit.rs:225-345` |
| NVRAM | `NVAR` (AA55) records only, clear = mark invalid + optional wipe | `src/toolkit.rs:746-847` |
| Passwords | 11 marker names, blank 32 bytes after name (heuristic, warned) | `src/repair.rs:205-333` |
| Devices | 65 families, years end **2024**, 0 entries for 2025 | `src/devices.rs` |
| Chips | incl. 64/128 MB parts | `src/chips.rs` |
| Protections | Boot Guard mentioned in prose only; no FIT, no PFAT, no PRx, no Sure Start detection | `src/knowledge.rs:99-108, 188-198` |

**Consequences on new laptops:** a 2025 EliteBook dump opens as "AMI Aptio · UEFI" with no Sure Start/BID info; a Dell `.rcv`/HDR update shows as unknown blobs; a CSME 18 ME region shows a guessed version with no SKU; stock-building from `spXXXXX.exe` fails unless a raw `_FVH`/descriptor happens to sit uncompressed inside.

---

## 4. Feature inventory from the original tool (your Readme.txt) that BCF lacks

| Original feature (changelog) | Why it matters now |
|---|---|
| **AMI PFAT extraction** — own implementation (v2.1.16); BIOSGuard extracted-region-too-long bugfix (v2.1.21) | Most new AMI-based HP/Dell/Lenovo updates are PFAT-armored. Without it, "stock builder" finds components but not a correct BIOS region. Signature: `_AMIPFAT.AMI_BIOS_GUARD_FLASH_CONFIGURATIONS` (BIOSUtilities). |
| **HP Winflash extraction**, HP AMI System BIOS detection, BID# autodetect + version info (business up to G9), AMD HP extraction, HP padding fix (15-dk), multiple-BIN size fix | HP SoftPaq flow: `sp*.exe` (7z SFX) → `Winflash.exe`/`BIOSUpdate.exe` → AMIUCP `@AMI` payload → `BID.bin` / `XXX_MMmm.bin`. Current users do this with 7z + AMIUCP by hand. |
| **Dell HDR/PFS formats** — old + new DUP formats, `/writeromfile` ROM handling, multiple firmware sets in one exe, Dell EC region replace in UEFI, Alienware extraction | Dell is the most common "new laptop won't flash" case; HDR static parsing is well documented (signatures above). |
| **Lenovo InsydeFlash/InnoSetup extraction**, Lenovo AMD utility detection, CAP-with-embedded-EC, old Lenovo formats | Lenovo `.exe` updaters are InnoSetup/Insyde wrappers; payloads are inside but BCF only lists blobs it recognizes at top level. |
| **ME/TXE/CSME data files** (v2.1.21: "Updated file data… for analyzing ME/TXE/CSME") | Original shipped an MEAnalyzer-style database. BCF has none — version/SKU identification is guesswork. |
| **VSS/VSS2 store parser + AMI NVRAM entries**, NVRAM reset for AMI UEFI incl. AMD, Dell 5490 fix | BCF's NVAR-only scan misses the VSS store where Aptio actually keeps Setup variables (and where password flags live). Proper VSS parsing = targeted, safe clearing instead of 32-byte blind blanks. |
| **EC firmware tool**: extract EC from System BIOS (ITE IT8227E/IT8587E, KB9542), EC resize ≤1024 KB, EC-from-EXE for AMD | New HP/Lenovo AMD models keep EC inside the BIOS image; BCF EC split is heuristic offsets only. |
| **FD region repair** with backup; **GbE backup/restore**; combine 2 SPI chips / split full image into 2 chips *by region* | BCF split = equal halves only (`src/edit.rs:322`). Dual-chip boards (common on new HP/Dell) need region-aware split/combine. |
| HEX view | BCF has diff hex but no raw hex editor — original users expect it. |
| Chromebook utility (serial/device-secret) | BCF only notes coreboot. Optional P2. |
| **Explicitly do NOT copy**: master-password generator, SWAT/Absolute bypass tooling, iCloud stub, keygen/unlock material | Keep BCF's lawful-owner posture: detect + explain + reset *settings/NVRAM* on owned hardware with warnings; no password generators or persistence-removal bypasses. |

---

## 5. Web research findings (2023–2026 realities)

### Intel ME → CSME 16–21 (all three vendors)
- Official MEAnalyzer still tops out at **CSME 15**; the 2025 community TnD MEA++ covers **18/19/20/21** by reading HEX/manifests: family, full version (`16.1.30.2264_COR_LP_A_PRD_EXTR-N`), SKU (CON/COR/SLM/CHR), platform (H/LP/V/N), date, size, health.
- Modern CSE structures BCF should parse: **$MN2/$MAN2 manifest** (version/date/SKU), **BPDT/IFWI** descriptor table, **LT** layout table, **FTBL/EFST** file table, **VFS/EFS** filesystems, PMC/GSC companion components next to the ME in IFWI. Today BCF reads only `$FPT` entry names.
- Practical implication: ME *cleaning* on CSME 16+ is not "erase region" — vendors (HP especially) store a protected ME backup and Boot Guard signs the IBB/OEM key manifest. BCF should identify generation+SKU, then advise correctly per generation instead of one generic HAP/erase.

### HP
- **Sure Start Gen7 (2023)**: FIPS 140-3, SPI host-interface monitoring; protects BIOS **and** ME firmware (Gen5 already: full ME backup/integrity/recovery), settings+credentials in Endpoint Security Controller protected storage. Effect on repairs: edited ME/descriptor may be detected and self-healed on business models — users must be warned *before* they flash, and BCF should detect Sure Start/BID/BIOS-family strings and say so.
- **SoftPaq anatomy (documented):** `spXXXXX.exe` self-extracts to `C:\SWSetup\SPxxxxx` containing `HPQFlash/ ROM.CAB` (MSCab), DOS `XXX_MMmm.bin`, `ME Flash/XXX_bbbb.bin`, and Winflash/AMIUCP payloads with `@AMI` modules; the BIOS `.bin` may bundle component firmwares (USB-C PD, etc.) staged via UEFI partition. Static route: 7z-SFX scan → inner exe scan → AMIUCP/PFAT → BID-named BIOS candidate + version parse from `XXX_MMmm` filename/strings.
- **Absolute Computrace** agent presence is flagged on LVFS for Lenovo and exists on HP business lines — detection/warning value, with the lawful-repair framing above.

### Dell
- Updates are **DUPs**: signed with SHA-256+, signature verified before install; `/s /e=<path>` extracts files if you *run* it — BCF must replicate statically: **HDR capsule** (`/writehdrfile` equivalent: `BIOS.cap` → `BIOS_BIOS.bin`, ME blob `20 20 80 0F…`), **PFS** containers (platomav DellPfsExtract handles LVFS ThinOS PKG too), and **`BIOS_IMG.rcv`** recovery images (often byte-identical SHA to the `.exe` payload, e.g. XPS 9320 — BCF should recognize `.rcv` and extract regions directly).
- Dell recovery flow (Ctrl+Esc / BIOS Recovery Tool, FAT32 USB) belongs in guides + candidate naming (`BIOS_IMG.rcv`).
- Original-tool Dell fixes to absorb: multiple firmware sets per exe, EC region inject/replace inside Dell UEFI, Inspiron/Alienware HDR quirks.

### Lenovo
- ThinkPad firmware is on **LVFS/fwupd** as signed UEFI capsules (ESRT), many entries flagged **"Contains Intel Boot Guard"** and "Contains Absolute Computrace Agent"; updates also via `fwupdmgr` `.cab` downloads from fwupd. BCF stock builder should recognize fwupd `.cab` (MSCab) + Lenovo capsule GUIDs and label Boot Guard/Computrace presence from strings.
- Password types (power-on/supervisor/system-management/NVMe) live in the UEFI variable store — again pointing at a **VSS parser** as the correct fix, replacing marker-window blanking for Aptio variables generally (all three vendors).
- Lenovo `.exe` updaters: InnoSetup + InsydeFlash payloads (original fixes #230 AMD utilities, #211/#212 CAP hangs) — static InnoSetup payload-offset scan + Insyde iFlash parsing (BIOSUtilities has both).

---

## 6. Recommended additions (prioritized)

### P0 — quick wins, biggest user value (≈1–2 weeks)
1. **CSME manifest parser** (`src/cse.rs`): find `$MN2`/`$MAN2`, decode version/date/SKU/platform; label generations 16–21 (16.1 Alder/Raptor, 17, 18, 19, 20, 21); replace `best_version` heuristic; show PMC/GSC siblings if present. *Replaces the weakest current feature.*
2. **Dell HDR + `.rcv` extractor** in stock builder (`src/toolkit.rs`): signatures `02 02 70 02` (BIOS) / `20 20 80 0F` (ME) + descriptor-bounded sizing; recognize `BIOS_IMG.rcv`; name candidates `BIOS_BIOS.bin`-style. Static, no execution.
3. **HP SoftPaq static chain**: detect 7z-SFX `sp*.exe` → scan inner MZ payloads → AMIUCP `@AMI` marker → extract BIOS candidate named by BID; parse `XXX_MMmm` version; add MSZIP decompression for `ROM.CAB` (add `flate2` dep) + detect LZX cabinets and say so.
4. **Protection detection banner**: scan strings for Sure Start / HP Endpoint Security Controller / BID / Computrace / Absolute / Boot Guard key-manifest hints; Overview shows "protected platform — edits may be rejected or reverted" per vendor. Pure detection, zero risk.
5. **2025 device data**: add HP EliteBook X G1i/G1a, EliteBook 8 G1i, ZBook Fury G11, OMEN 16/17 (2024–25); Dell Latitude 5430/7450/7650, Pro 14/16, XPS 14/16 (9440/9640), Precision 5690, Inspiron 3530/5440; Lenovo ThinkPad X1 Carbon G12/G13, T14 Gen 5/6, P14s Gen 5, ThinkBook 14/16 G7, Legion Slim/Pro 5/7 (2024–25), Yoga Slim 7i. Update years beyond 2024.
6. **Guides**: "HP Sure Start: why your edit reverted", "Dell BIOS_IMG.rcv recovery explained", "Lenovo LVFS/fwupd capsules", "CSME 16–21: what changed from ME 11". (knowledge.rs)

### P1 — core parsers (≈3–5 weeks)
7. **AMI PFAT extractor** (`src/pfat.rs`): `_AMIPFAT.AMI_BIOS_GUARD_FLASH_CONFIGURATIONS` signature, component table, nested PFAT, trailing OEM data; fix the known "BIOS region longer than correct size" by bounding to descriptor/FLCOMP size. Warn: merged components ≠ flashable image.
8. **FIT/BPDT (IFWI) parser** (`src/fit.rs`): FIT header at 0xFFFFFFC0, entries (microcode, ME, BIOS Guard KM/BPM, ACM, IBB/OBB…) + descriptor permissions/PRx ranges → "what will the hardware refuse?" view. (Was Phase 1 in the earlier upgrade plan; still the right foundation.)
9. **VSS/VSS2 store parser** (`src/vss.rs`): Aptio variable store entries (GUID, name, data, state) → structured NVRAM screen; targeted variable clear replaces heuristic password blanking for AMI machines (keep warnings; owned-hardware only).
10. **Dell PFS extractor** + **Lenovo InnoSetup/Insyde iFlash static scan** (nested-MZ payload offsets; reuse `find_blobs` recursively).
11. **Region-aware 2-chip split/combine** + **FD descriptor rebuild** from donor/backups (FLMAP0/1/2/3) — absorbs original FD-repair tool safely (build new file, warn loudly).
12. **EC firmware extraction v2**: KB9542 + ITE signatures inside BIOS region, resize-to-region with 0xFF pad bounded by descriptor EC region size.

### P2 — power features (≈later)
13. **CSME-aware ME service**: per-generation guidance (HAP applicability, VPD preservation, donor-ME matching by SKU/platform from parser #1) — *not* blind erase on protected HP business models.
14. **Hex editor** with region/volume overlay (read-only default).
15. **CLI mode** (`bcf analyze|compare|extract|stock --json`) + session persistence — automation for repair shops.
16. **SMBIOS structured parser** (replaces identity string-search; needed for HP DMI SystemBIOS↔EC copying done safely).

### Explicitly out of scope (keep BCF's stance)
Master-password generation, SWAT/Absolute/Computrace *removal* tooling, iCloud/Apple unlocks, running vendor updaters, any keygen/license material from the original folder. Detection + explanation + settings reset on owned hardware = yes; bypass generators = no.

---

## 7. Suggested order

1. **Sprint A (P0):** CSME manifest parser → Dell HDR/.rcv → HP SoftPaq chain → protection banner → 2025 devices + 4 guides. *This alone closes the "new HP/Dell/Lenovo laptop" gap users hit first.*
2. **Sprint B (P1 core):** PFAT extractor + FIT/BPDT parser.
3. **Sprint C (P1 data):** VSS parser → PFS/InnoSetup → 2-chip tools + FD rebuild + EC v2.
4. **Sprint D (P2):** CSME-aware ME service, SMBIOS parser, hex view, CLI/session.
