# Security Policy

## Reporting a vulnerability

Please report security issues **privately**, not in a public issue:

- Preferred: [GitHub private vulnerability reporting](https://github.com/mohaaw/bcf/security/advisories/new) (repository → Security → Report a vulnerability).
- Please include: BCF version, OS, what you opened/ran, and enough detail to reproduce (a minimal crafted file is ideal — **never attach a real firmware dump containing serial numbers, UUIDs, Windows keys or other identity data**; generate a synthetic test image instead).

We aim to acknowledge reports within a few days and to ship a fix in a patch release once confirmed.

## Supported versions

Only the latest release receives security fixes.

| Version | Supported |
|---------|-----------|
| 1.2.x (latest) | ✅ |
| Older | ❌ — please upgrade to the latest release |

## Scope and posture (by design)

- BCF is **offline**: it makes no network connections and has no telemetry or auto-update.
- BCF is **read-only toward hardware**: it never talks to a flash chip or a running machine. It reads files you choose and writes new files you name; repairs and edits never modify the opened file.
- BCF ships **no vendor firmware, keys, logos or private region data**.
- Parsers treat every input file as hostile: malformed descriptors, volumes and compressed sections must fail soft (warnings, no panic/crash). A crash or unbounded allocation on a crafted image is a security bug — please report it as above.
- Firmware dumps can contain personal data (serials, UUIDs, OEM keys, MAC addresses). That is a privacy property of the *files*, not an app vulnerability, but reports about identity-data handling are still welcome privately.

Unsigned-build warnings (Windows SmartScreen, macOS Gatekeeper) are expected: releases are not code-signed. Verify downloads against `SHA256SUMS.txt` on the release page.
