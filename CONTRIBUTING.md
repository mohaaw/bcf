# Contributing to BCF

Thanks for helping! BCF is a free, open-source (MIT) firmware toolkit. This guide gets you from clone to a green pull request.

## Development setup

You need:

- **Rust** (stable, via [rustup](https://rustup.rs))
- A C compiler (GCC/Clang on Linux/macOS, MSVC on Windows)
- On Linux, the egui/winit window libraries. Debian/Ubuntu:

  ```sh
  sudo apt install build-essential pkg-config \
    libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libwayland-dev libx11-dev libxi-dev \
    libgl1-mesa-dev libegl1-mesa-dev
  ```

  Fedora: `gcc pkgconfig libxcb-devel libxkbcommon-devel wayland-devel libX11-devel libXi-devel mesa-libGL-devel mesa-libEGL-devel`
  Arch: `base-devel pkgconf libxcb libxkbcommon wayland libx11 libxi mesa`

## Build, test, run

```sh
git clone https://github.com/mohaaw/bcf.git
cd bcf
cargo build --release     # target/release/bcf (bcf.exe on Windows)
cargo test                # 47 unit tests - must all pass
cargo fmt -- --check      # formatting
cargo clippy -- -D warnings
cargo run                 # debug run with console window
```

Every push is built and tested by GitHub Actions on Windows, macOS and Linux (`.github/workflows/ci.yml`). A red CI run blocks merging.

## Where things live

| Area | File |
|------|------|
| App shell, screens, file browser | `src/main.rs` |
| Firmware analysis (descriptor, UEFI volumes, LZMA, strings) | `src/firmware.rs` |
| Creator operations (MAC, text replace, pad/resize, checksums) | `src/edit.rs` |
| Repair operations (ME disable/erase, password clearing) | `src/repair.rs` |
| Stock builder, ME/TXE, EC split, NVRAM, MSDM, identity | `src/toolkit.rs` |
| Markdown reports | `src/report.rs` |
| Machine families (65) + BIOS makers | `src/devices.rs` |
| SPI flash chip library (JEDEC IDs, voltages) | `src/chips.rs` |
| Guide articles + glossary | `src/knowledge.rs` |
| Shared widgets, themes, icons | `src/ui_kit.rs` |

Good first contributions: a new machine family in `src/devices.rs`, a missing flash chip in `src/chips.rs`, a guide article in `src/knowledge.rs`, or better vendor-package detection in `src/toolkit.rs` (`find_blobs`).

## Pull request flow

1. Fork, branch from `main`, make your change.
2. Add or update unit tests next to the code (every module has a `#[cfg(test)]` section).
3. Run the four commands above; all must pass.
4. Open the PR describing what changed and paste real command output.
5. Keep the safety stance intact: **read-only toward hardware, every edit writes a new file, warnings stay honest.** BCF ships no vendor firmware, keys or logos — never add any.
6. Never attach a firmware dump containing someone else's serial numbers, UUIDs, Windows keys or MAC addresses to an issue or PR. Scrub identity data first (the app's text search shows what is in a dump).
7. Use the app only on hardware you own or are authorised to service.

## Packaging

Releases are built by `.github/workflows/release.yml` on every published GitHub release tag (`vX.Y.Z`, matching `Cargo.toml`):

- **Windows:** portable `bcf.exe` (icon + version info embedded by `build.rs`/`winresource`), portable zip, and an Inno Setup installer from `packaging/windows/bcf.iss` (`bcf-<version>-windows-x64-setup.exe`, per-user install).
- **macOS:** universal binary (Intel + Apple silicon) assembled into `BCF.app` (`packaging/macos/Info.plist` + `assets/bcf.icns`), shipped as `.zip` and `.dmg`.
- **Linux:** self-contained AppImage built by `scripts/build-appimage.sh` (bundles X11/Wayland runtime libraries via linuxdeploy; host GL stays system-provided), plus a plain `.tar.gz`.
- Every asset gets a line in `SHA256SUMS.txt`.

To cut a release: bump `version` in `Cargo.toml`, add a `CHANGELOG.md` section, commit, push `main`, then publish a GitHub release with the matching tag. See [PUBLISHING.md](PUBLISHING.md) for the plain-language walkthrough.

Packaging maintainers (winget/Homebrew/Flathub/distro packages) are very welcome — the release assets are stable filenames with SHA-256 sums, which is everything a package recipe needs. Open an issue if you are packaging BCF.

## Icon regeneration

`python3 packaging/make_icon.py` regenerates `assets/bcf.png` (+ `.ico`), and `python3 packaging/make_icns.py` regenerates `assets/bcf.icns`, from one drawing routine. Both need Pillow.
