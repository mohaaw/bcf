# Packaging & store submissions

BCF ships per-user/per-machine installers from GitHub Releases (see
README → Downloads). This guide covers the extra stores and package
formats. All templates in `packaging/` are submission-ready except for
values that only exist at release time:

| Placeholder | Meaning |
|---|---|
| `REPLACE_ME_VERSION` | Release version without the `v` (e.g. `1.4.0`) |
| `REPLACE_ME_SHA256_*` | SHA-256 from the release's `SHA256SUMS.txt` |
| `REPLACE_ME_DATE` | Release date (ISO `YYYY-MM-DD`) |

Never submit with placeholders still in the files — every store either
rejects them or, worse, publishes a broken package.

## winget (Windows)

Templates: `packaging/winget/mohaaw.bcf.{version,installer,locale.en-US}.yaml`

1. Fill `PackageVersion`, the setup-exe URL and its SHA-256.
2. Validate: `winget validate --manifest packaging/winget`
3. Submit: `wingetcreate submit packaging/winget/mohaaw.bcf.version.yaml`
   (needs a Microsoft account; the PR is opened automatically).

## Homebrew (macOS)

Template: `packaging/homebrew/bcf.rb` (a Cask — BCF is a prebuilt app).

1. Fill `version` and `sha256`.
2. Test: `brew audit --cask packaging/homebrew/bcf.rb` and
   `brew install --cask packaging/homebrew/bcf.rb`.
3. Open a PR against `homebrew/homebrew-cask` copying the file to
   `Casks/b/bcf.rb`. Unsigned-build Gatekeeper note is already in the
   cask's `caveats`.

## Flatpak (Flathub)

Templates: `packaging/flatpak/io.github.mohaaw.bcf.yml` +
`io.github.mohaaw.bcf.metainfo.xml`

1. Fill the Linux binary URL/version and SHA-256 in the manifest.
2. Note the desktop file: Flathub expects `Icon=io.github.mohaaw.bcf`;
   the manifest installs the icon under that name — adjust the desktop
   entry's `Icon=` line in the Flatpak build if lint complains.
3. Build locally: `flatpak-builder --install --user build-dir packaging/flatpak/io.github.mohaaw.bcf.yml`
4. Submit by opening a PR to `flathub/flathub` with the manifest in
   `io.github.mohaaw.bcf/` (needs a Flathub/GitHub account).

The AppStream metainfo is also copied into the AppImage
(`usr/share/metainfo/`) to silence linuxdeploy warnings.

## Snap

Template: `packaging/snap/snapcraft.yaml`

1. Set `version`, place the Linux binary next to the snapcraft file.
2. Build: `snapcraft pack`
3. Submit: `snapcraft push bcf_*_amd64.snap` (needs a Snap Store account).

## AUR (Arch Linux)

Template: `packaging/aur/PKGBUILD` (`bcf-bin`, prebuilt binary).

1. Fill `pkgver`/`sha256sums`, test with `makepkg -si`.
2. Push to `aur.archlinux.org/bcf-bin.git` (needs an AUR account).

## .deb / .rpm skeletons

`packaging/deb/bcf.control` and `packaging/rpm/bcf.spec` package the
Linux binary for Debian/Fedora-family builders. They are skeletons:
wire the binary, desktop file and icon paths for your builder
(`dpkg-deb --build` / `rpmbuild -bb`) and fill the version fields.

## Signing (optional, owner-held secrets)

Code-signing certificates and store accounts are deliberately **not**
in this repo. `docs/SIGNING.md` describes the exact owner steps for
minisign release signing and for Windows/macOS code signing in CI;
absent secrets, releases build exactly as today (unsigned, documented
in the README).
