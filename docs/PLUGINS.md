# BCF plugins (safe subset)

BCF can be extended without code — with **data-descriptor plugins**:
small JSON files that teach the stock scanner to recognise an extra
byte signature in vendor update packages. Descriptors never execute
anything; a match is listed as a clearly labelled marker blob
("signature match only; nothing was executed") next to the built-in
candidates, and its bytes can be extracted like any other candidate.

## Internal parser trait

Every built-in detector sits behind one trait
(`src/plugins.rs`):

```rust
pub trait FirmwareParser {
    fn name(&self) -> &'static str;
    fn blobs(&self, data: &[u8]) -> Vec<Blob>;
}
```

`FindBlobsParser` wraps the existing `toolkit::find_blobs` scan.
Descriptor markers are merged on top by `plugins::with_descriptors`,
the single entry point shared by the GUI Stock tab and
`bcf stock`.

## Descriptor format

Place any number of `*.json` files in the BCF config folder's
`plugins/` directory (see Settings → "Your own reference data" for
the exact path on your OS). Each file is one object:

```json
{
  "name": "Demo vendor marker",
  "signature_hex": "DE AD BE EF",
  "kind": "Vendor demo blob",
  "hint": "Demo signature — verify the payload layout yourself."
}
```

| Field | Required | Meaning |
|-------|----------|---------|
| `name` | no | Shown in the marker detail (default "unnamed plugin") |
| `signature_hex` | one of the two | Hex bytes, spaces allowed, 1–64 bytes |
| `signature_text` | one of the two | Literal ASCII bytes |
| `kind` | yes | Label shown in the candidate list |
| `hint` | no | Extra explanation appended to the detail line |

Broken files are reported in Settings, never silently loaded.
Merging rules: built-in candidates come first; descriptor markers
are deduplicated by (offset, kind) and the final list is sorted by
offset. A marker's `len` is exactly the signature length — it is a
found *location*, not a guessed payload size.

## Native-code plugins: EXTERNAL-BLOCKED

Dynamic-library plugins (`.so` / `.dll`) are **not shipped**. A safe
loader would need a versioned C ABI with panic-catching at the FFI
boundary (capability flags: analyze-only vs extract), a signing or
trust story for loaded code, and a test `.so` built for every
platform — none of which could be made safe and testable in this
run, so no `libloading` dependency was added and no unsafe shortcut
was taken. The trait above is the seam a future loader would plug
into; until then, descriptors are the whole plugin surface.
Owner action needed: decide a trust model (unsigned-with-warning vs
signed-required), then fund the ABI + per-platform test libraries.
