//! Apple IM4P package splitting (static, read-only).
//!
//! An IM4P payload is the publicly documented Apple image container:
//! `IM4P` magic, a big-endian total size, a 32-byte description and a
//! 4-byte type code (e.g. `ibss`, `ibec`, `llb`), followed by the raw
//! payload. This module only locates and bounds payloads; the payload
//! bytes are handed to the caller as named blobs.
//!
//! PBZX-compressed streams (the chunked LZMA container Apple wraps
//! around payloads in OTA updates) are *detected and reported* but not
//! decoded: there is no PBZX decoder in BCF, and inventing one is worse
//! than saying so plainly.
//!
//! Apple serial display stays exactly as it was: no iCloud checks and
//! no EFI password handling anywhere in this module.

/// One located IM4P payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplePayload {
    /// Offset of the `IM4P` magic.
    pub offset: usize,
    /// Offset where the payload bytes start (after the 0x2C header).
    pub payload_offset: usize,
    /// Total container size from the header, magic included.
    pub total_len: usize,
    /// Payload length (`total_len` minus the header).
    pub payload_len: usize,
    /// 4-character type code from the header, e.g. `ibss`.
    pub fourcc: String,
    /// 32-byte description field, trimmed.
    pub description: String,
}

const HEADER_LEN: usize = 0x2C;

fn find_all(data: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || data.len() < needle.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= data.len() {
        if &data[i..i + needle.len()] == needle {
            out.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

fn printable_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|b| (0x20..=0x7Eu8).contains(b))
        .map(|b| *b as char)
        .collect()
}

/// Every well-formed IM4P payload in `data`. A candidate is accepted
/// only when its big-endian total size covers the header and lands
/// inside the supplied bytes, so random `IM4P` text is not offered.
pub fn parse_im4p(data: &[u8]) -> Vec<ApplePayload> {
    let mut out = Vec::new();
    for at in find_all(data, b"IM4P") {
        if at + HEADER_LEN > data.len() {
            continue;
        }
        let total =
            u32::from_be_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        if total < HEADER_LEN || at + total > data.len() {
            continue;
        }
        let description = printable_text(&data[at + 8..at + 8 + 32]);
        let fourcc = printable_text(&data[at + 8 + 32..at + HEADER_LEN]);
        out.push(ApplePayload {
            offset: at,
            payload_offset: at + HEADER_LEN,
            payload_len: total - HEADER_LEN,
            total_len: total,
            fourcc,
            description,
        });
    }
    out
}

/// Offsets of PBZX-compressed streams in `data` (detected, not decoded).
pub fn find_pbzx(data: &[u8]) -> Vec<usize> {
    find_all(data, b"PBZX")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_im4p() -> Vec<u8> {
        let mut d = vec![0xEEu8; 0x4000];
        let at = 0x100usize;
        d[at..at + 4].copy_from_slice(b"IM4P");
        let total: usize = HEADER_LEN + 0x800;
        d[at + 4..at + 8].copy_from_slice(&(total as u32).to_be_bytes());
        let desc = b"SamplePayload";
        d[at + 8..at + 8 + desc.len()].copy_from_slice(desc);
        d[at + 40..at + 44].copy_from_slice(b"ibss");
        d[at + HEADER_LEN..at + HEADER_LEN + 4].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        d
    }

    #[test]
    fn parses_im4p_header_and_bounds_payload() {
        let d = synthetic_im4p();
        let payloads = parse_im4p(&d);
        assert_eq!(payloads.len(), 1);
        let p = &payloads[0];
        assert_eq!(p.offset, 0x100);
        assert_eq!(p.payload_offset, 0x100 + HEADER_LEN);
        assert_eq!(p.payload_len, 0x800);
        assert_eq!(p.fourcc, "ibss");
        assert_eq!(p.description, "SamplePayload");
        assert_eq!(
            &d[p.payload_offset..p.payload_offset + 4],
            &[0xDE, 0xAD, 0xBE, 0xEF]
        );
    }

    #[test]
    fn rejects_im4p_with_implausible_size_and_finds_pbzx() {
        let mut d = vec![0u8; 0x1000];
        d[0..4].copy_from_slice(b"IM4P");
        d[4..8].copy_from_slice(&u32::MAX.to_be_bytes()); // runs past the end
        assert!(parse_im4p(&d).is_empty());
        let mut p = vec![0u8; 0x100];
        p[0x10..0x14].copy_from_slice(b"PBZX");
        assert_eq!(find_pbzx(&p), vec![0x10]);
    }
}
