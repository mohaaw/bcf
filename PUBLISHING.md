# How to publish BCF

This page is a step-by-step guide. You do not need to know how to code to
follow it. Everything here is free for a public project.

Publishing means three things:

1. Put the source code on GitHub so anyone can read, use and improve it.
2. Let GitHub build the app for Windows, macOS and Linux.
3. Attach those downloads to a "release" people can find and install.

The project already contains two helper files that do steps 2 and 3 for you:

- `.github/workflows/ci.yml` checks every change (build + tests).
- `.github/workflows/release.yml` builds the downloads and publishes them.

---

## Before you start

- **Do not upload the `bios/` folder.** It holds the old Windows program this
  project replaces. Publishing someone else's program is a licence problem, and
  the new app does not need it. `.gitignore` already blocks it.
- **Do not upload the Craft Anything records** (`craft.json`, `feed.json`,
  `transcript.json`, `investigation.cany`, `checks/`, `capture/`, `reference/`,
  `inbox/`, `pinned/`, `build-activity*.log`, …). They can contain private notes
  and file listings. `.gitignore` already blocks them too.
- You keep the MIT licence. Anyone may reuse the app, including commercially, as
  long as they keep the copyright notice. That is what "open source" means here.

---

## Step 1 — Make a GitHub account and a repository

1. Go to <https://github.com> and create a free account if you do not have one.
2. Click the **+** in the top right, then **New repository**.
3. Fill in:
   - **Repository name:** `bcf` (or any name you like).
   - **Description:** `Free, open-source BIOS and firmware toolkit for Windows,
     macOS and Linux`.
   - **Public** (required for free unlimited builds and for people to find it).
   - Do **not** tick "Add a README", "Add .gitignore" or "Choose a licence" —
     the project already has them.
4. Click **Create repository**.

## Step 2 — Upload the project

The easy way, with no commands:

1. Install **GitHub Desktop** from <https://desktop.github.com>.
2. In GitHub Desktop: **File → Add local repository…**, choose this project
   folder.
3. It offers to create a repository — accept. Commit message: `First public
   version`.
4. Click **Publish repository** and make sure **Keep this code private** is
   **unchecked**.

The command-line way, if you prefer a terminal:

```sh
git init
git add .
git commit -m "First public version"
git branch -M main
git remote add origin https://github.com/YOUR-NAME/bcf.git
git push -u origin main
```

Replace `YOUR-NAME` with your GitHub username. If GitHub asks for a password,
use a personal access token (GitHub no longer accepts account passwords for
this).

After the upload, open the **Actions** tab on your repository. The
"Build and test" workflow should start on its own and turn green in a few
minutes. A red X means a build failed — see *If something goes wrong* below.

## Step 3 — Publish the first release

1. In your repository, click **Releases** (right side), then **Draft a new
   release**.
2. In **Choose a tag**, type `v1.4.0` and click **Create new tag on publish**.
3. Title: `BCF v1.4.0`. Write two or three lines about what the app does, or
   copy the top of `CHANGELOG.md`.
4. Click **Publish release** (leave the file boxes empty).

That creates the tag. Within a few minutes the **Publish a release** workflow
starts, builds the app on three systems, and adds these files to the release:

| Download | For |
|---|---|
| `bcf-1.4.0-windows-x64-setup.exe` | Windows installer — double-click to install (per-user, no admin) |
| `bcf-1.4.0-windows-x64.exe` | Windows portable app — double-click to run, nothing to install |
| `bcf-1.4.0-windows-x64.zip` | Windows portable app with README + licence |
| `bcf-1.4.0-macos.dmg` | macOS disk image — open it and drag **BCF.app** to Applications |
| `bcf-1.4.0-macos-universal.zip` | macOS 11 or newer, Intel and Apple silicon (`BCF.app` inside) |
| `bcf-1.4.0-linux-x64.AppImage` | Linux one-click app — `chmod +x`, then double-click |
| `bcf-1.4.0-linux-x64.tar.gz` | Linux (64-bit) plain binary archive |
| `SHA256SUMS.txt` | Fingerprints so people can check a download |

Refresh the release page to see them. That page is now your public download
link. Share it.

## Step 4 — Make it easy to find

Put the link in the repository's **About** box (top right of the code page),
for example:

> Free BIOS/firmware toolkit — inspect, compare, extract, repair. Windows,
> macOS, Linux. Downloads under Releases.

Add topics such as `bios`, `firmware`, `uefi`, `rust`, `open-source` so people
searching GitHub can find it.

Optional next places, roughly in order of effort:

- **crates.io** — `cargo publish` shares the source as a Rust package. You need
  a free crates.io account and an API token. Check the name `bcf` is free first.
  This publishes source only, not the ready-made apps.
- **winget** (Windows package manager) — needs a published release first, then a
  small pull request to the `microsoft/winget-pkgs` repository. This lets people
  install with `winget install bcf`.
- **Homebrew** (macOS) — a "cask" file that points at your macOS zip. Can live
  in your own repository to start with.
- **Flathub** (Linux) — a manifest and a review; the largest reach, the most
  paperwork.
- **A short post** on a BIOS/firmware forum or subreddit, saying what it does,
  that it is free, and where the downloads are.

Start with GitHub Releases only. Add the others once the first release works.

## Step 5 — Publishing updates later

1. Change the version in `Cargo.toml` (for example `1.4.0` → `1.5.0`).
2. Add a section at the top of `CHANGELOG.md` saying what changed.
3. Commit and push.
4. Draft a new release with the matching tag `v1.4.0` and publish it. The
   workflow builds and attaches everything again.

Version numbers: `1.4.0` for new features, `1.1.1` for small fixes, `2.0.0` for
a big change that breaks old habits.

---

## Costs and accounts

| Thing | Cost |
|---|---|
| Public GitHub repository | Free |
| Build minutes for public repositories | Free |
| GitHub Releases downloads | Free |
| crates.io, winget, Homebrew, Flathub accounts | Free |
| Optional code signing | Paid (Apple 99 USD/year, Windows certificate varies) |

## Code signing (optional)

Unsigned apps still run, but the system shows a warning the first time:

- **Windows:** "Windows protected your PC" → **More info → Run anyway**.
- **macOS:** "cannot be opened because the developer cannot be verified" →
  right-click the app → **Open** → **Open** again.

Both warnings disappear only with a paid signing certificate. Put this
explanation next to the download link so people are not scared by it. Never
tell people to disable their antivirus.

## If something goes wrong

- **Red X in Actions:** open the failed run, click the red step, read the last
  lines. The message names the file and line that failed.
- **Release exists but has no downloads:** open **Actions → Publish a release**
  and check the run from that tag. Re-running it is safe; it replaces files
  instead of duplicating them.
- **Linux build fails:** it usually needs the window libraries listed in the
  workflow's "Install Linux window libraries" step. They are already there; if
  the runner image changed, update that list.
- **macOS build fails on the two-architecture step:** remove the `x86_64-apple-
  darwin` lines to ship an Apple-silicon-only app, or remove the
  `aarch64-apple-darwin` lines for Intel only.
- **You published by accident:** you can make a repository private again in
  **Settings → General → Danger Zone**, or delete a release or the whole
  repository. The MIT licence cannot be taken back from people who already
  downloaded a copy.

## A note on safety

Firmware tools attract people who want to bypass passwords or locks they do not
own. The README already says to use the app only on hardware you own or are
authorised to service. Keep that line in the release notes; it protects you and
sets the tone for the project.
