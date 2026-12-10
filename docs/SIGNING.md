# Signing BCF releases

Two different kinds of signing keep BCF trustworthy. Both are optional
today: without them, releases are verified by SHA-256 match only, and
the app says so plainly in Settings. Nothing in CI fails because an
optional key is absent.

| Kind | What it proves | Status |
|------|----------------|--------|
| **Checksum signing** (minisign / Ed25519 over `SHA256SUMS.txt`) | The hash list itself came from the project key, so the hashes inside it can be trusted | Pipeline ready; needs the owner's key (below) |
| **Code signing** (Windows Authenticode, macOS Developer ID + notarisation) | The executable/publisher identity to the OS, silencing SmartScreen/Gatekeeper | Pipeline ready and gated on certificates (below) |

## 1. Checksum signing with minisign

### Owner setup (once)

1. Install [minisign](https://github.com/jedisct1/minisign) (any
   compatible implementation, including the Rust `minisign` crate
   binary, produces the same file formats).
2. Generate the keypair (press Enter twice at the password prompts to
   create an unencrypted key file, so CI can sign non-interactively;
   the file itself is then protected only by GitHub's secret storage —
   treat it like a password):

   ```sh
   minisign -G -p minisign.pub -s minisign.key
   ```

3. Store the secrets in the GitHub repository
   (Settings → Secrets and variables → Actions):
   - `BCF_SIGNING_KEY` — the base64 encoding of `minisign.key`:
     `base64 -w0 minisign.key`
   - (no password secret is needed for an empty-password key)
4. Paste the contents of the **second line** of `minisign.pub` (the
   `RW…` base64 blob) into `SIGNING_PUBLIC_KEY` in `src/updater.rs`
   and commit. From that build on, the app verifies
   `SHA256SUMS.txt.minisig` before trusting any hash, for manual and
   automatic update downloads alike.

### How it runs

The release workflow's *Attach downloads to release* job has a step
that runs only when `BCF_SIGNING_KEY` is present: it decodes the key,
installs minisign, signs the combined `SHA256SUMS.txt`, attaches
`SHA256SUMS.txt.minisig` to the release, and shreds the decoded key.
When the secret is absent the step is skipped and the release uploads
exactly as before.

Verify a downloaded release manually at any time:

```sh
minisign -V -p minisign.pub -m SHA256SUMS.txt -x SHA256SUMS.txt.minisig
sha256sum -c SHA256SUMS.txt
```

### Rotating the key

1. Generate a new keypair (step 2 above).
2. Replace `BCF_SIGNING_KEY` with the new secret key file.
3. Paste the new public blob into `SIGNING_PUBLIC_KEY`, commit, and
   ship a normal release. (Old releases keep their old signatures;
   apps built with the old embedded key can still verify old releases,
   and apps built with the new key verify new ones.)
4. Delete the old secret values everywhere they were stored.

## 2. Code signing (Windows / macOS)

Certificates cost money and are tied to a legal identity, so this
pipeline is fully prepared but stays inert until the owner adds
certificates. The release workflow checks for the secrets and skips
signing gracefully when they are absent.

### Windows (Authenticode)

- Get an EV or OV code-signing certificate (e.g. from a CA such as
  DigiCert/Sectigo, ~US$100–500/year; EV is hardware-token based and is
  what the automation below expects via PKCS#12 export).
- Export it as `.pfx`, base64-encode it, and store:
  - `WIN_CSC_LINK` — base64 of the `.pfx`
  - `WIN_CSC_KEY_PASSWORD` — the .pfx password
- The workflow then runs `signtool sign` on `bcf.exe` and on the
  Inno Setup output **before** the SHA-256 step, so hashes always
  describe the signed files.

### macOS (Developer ID + notarisation)

- Enrol in the Apple Developer Program (~US$99/year).
- Create a "Developer ID Application" certificate, export it as
  `.p12`, base64-encode it, and store:
  - `APPLE_CERTIFICATE` — base64 of the `.p12`
  - `APPLE_CERTIFICATE_PASSWORD` — the .p12 password
  - `APPLE_ID`, `APPLE_APP_SPECIFIC_PASSWORD`, `APPLE_TEAM_ID` — for
    `notarytool`
- The workflow then imports the certificate into a temporary keychain,
  codesigns `BCF.app` with the hardened runtime, submits it to
  `notarytool`, staples the ticket, and only then builds the `.dmg`,
  so the disk image contains a notarised app.

### Never

- Never commit a key, certificate, `.pfx`, `.p12`, or password to the
  repository, and never print one in CI logs. Secrets live only in
  the Actions secret store.
