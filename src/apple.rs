//! Apple IM4P package splitting and PBZX stream decoding (static, read-only).
//!
//! An IM4P payload is the publicly documented Apple image container:
//! `IM4P` magic, a big-endian total size, a 32-byte description and a
//! 4-byte type code (e.g. `ibss`, `ibec`, `llb`), followed by the raw
//! payload. This module only locates and bounds payloads; the payload
//! bytes are handed to the caller as named blobs.
//!
//! PBZX is Apple's chunked streaming container for OTA payloads. Its
//! public layout (documented by the classic `pbzx.c` extractor and by
//! later Rust/Go readers) is:
//!
//! ```text
//! "pbzx" (4 bytes, either case) + big-endian u64 header word
//! then repeated chunks, each with two big-endian u64 words + data:
//!   - stored/plain chunk: both words equal the byte count, data copied
//!   - classic chunk: first word is flags (bit 24 = more chunks follow),
//!     second word is the compressed length; a 16 MiB chunk whose data does
//!     not start with the XZ magic is stored plain, otherwise the data is
//!     one XZ stream
//!   - sized chunk: first word is the uncompressed size, second word the
//!     compressed length, data is an XZ stream or a raw LZMA1 stream
//! ```
//!
//! Decoding reuses the private LZMA1 decoder in `firmware.rs`: XZ chunks
//! are unwrapped to their LZMA2 chunks (uncompressed chunks copied, LZMA
//! chunks decoded with the dictionary of everything decoded so far), and
//! raw LZMA1 chunks accept both the classic `.lzma` alone header and the
//! UEFI-style header. Anything this decoder cannot read produces an
//! honest error string naming the chunk — never a guess, never a panic.
//! Truncated or hostile chunk tables are rejected on bounds checks.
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

/// XZ stream magic (`\xFD7zXZ\x00`).
const XZ_MAGIC: [u8; 6] = [0xFD, b'7', b'z', b'X', b'Z', 0x00];
/// Classic PBZX plain-chunk size.
const PBZX_PLAIN_CHUNK: u64 = 0x1000000;
/// Hard cap on one decoded PBZX payload (OTA payloads are far smaller).
const PBZX_MAX_OUTPUT: usize = 512 * 1024 * 1024;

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

/// Offsets of PBZX streams in `data` (either case; the classic writer
/// emits lowercase `pbzx`).
pub fn find_pbzx(data: &[u8]) -> Vec<usize> {
    let mut out = find_all(data, b"PBZX");
    out.extend(find_all(data, b"pbzx"));
    out.sort_unstable();
    out.dedup();
    out
}

// ---------------------------------------------------------------------------
// PBZX decoding
// ---------------------------------------------------------------------------

/// One decoded PBZX chunk, for reporting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PbzxChunk {
    pub index: usize,
    /// Offset of the chunk header inside the original bytes.
    pub offset: usize,
    /// Compressed bytes consumed by this chunk (header excluded).
    pub compressed_len: usize,
    /// Declared uncompressed size when the chunk carries one.
    pub declared_uncompressed: Option<usize>,
    /// How the chunk was stored: "plain", "XZ/LZMA2" or "raw LZMA1".
    pub kind: &'static str,
}

/// A decoded PBZX stream.
#[derive(Clone, Debug)]
pub struct PbzxDecoded {
    /// Reassembled payload bytes.
    pub payload: Vec<u8>,
    /// Bytes consumed in the source (header + chunks), for blob sizing.
    pub consumed: usize,
    pub chunks: Vec<PbzxChunk>,
}

fn be64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

/// Decode the PBZX stream starting at `at`. Returns an honest error
/// (never panics) for truncated or unsupported streams.
pub fn decode_pbzx_at(data: &[u8], at: usize) -> Result<PbzxDecoded, String> {
    let magic = data
        .get(at..at + 4)
        .ok_or_else(|| "PBZX stream is truncated (no magic)".to_string())?;
    if !magic.eq_ignore_ascii_case(b"pbzx") {
        return Err("No PBZX magic at the given offset".to_string());
    }
    // 4-byte magic + 8-byte header word (chunk size / flags; informational).
    let _header_word =
        be64(data, at + 4).ok_or_else(|| "PBZX stream is truncated (header)".to_string())?;
    let mut pos = at + 12;
    let mut payload: Vec<u8> = Vec::new();
    let mut chunks: Vec<PbzxChunk> = Vec::new();
    loop {
        if pos + 16 > data.len() {
            if !chunks.is_empty() && data.len() - pos < 16 {
                // Trailing padding after the last chunk.
                break;
            }
            return Err(format!(
                "PBZX chunk {} is truncated at 0x{:08X}",
                chunks.len(),
                pos
            ));
        }
        let a = be64(data, pos).unwrap_or(0);
        let b = be64(data, pos + 8).unwrap_or(0);
        if a == 0 && b == 0 {
            pos += 16;
            break;
        }
        let body_at = pos + 16;
        let index = chunks.len();
        // Stored/plain chunk: both words are the byte count.
        if a == b && a > 0 {
            let len = usize::try_from(a)
                .map_err(|_| format!("PBZX chunk {index} has an impossible size"))?;
            let end = body_at
                .checked_add(len)
                .ok_or_else(|| format!("PBZX chunk {index} size overflows"))?;
            if end > data.len() {
                return Err(format!("PBZX chunk {index} runs past the end of the data"));
            }
            if payload.len() + len > PBZX_MAX_OUTPUT {
                return Err("PBZX payload would exceed 512 MiB; refusing to decode".to_string());
            }
            payload.extend_from_slice(&data[body_at..end]);
            chunks.push(PbzxChunk {
                index,
                offset: pos,
                compressed_len: len,
                declared_uncompressed: Some(len),
                kind: "plain",
            });
            pos = end;
            continue;
        }
        // Compressed chunk: `b` is the compressed length in every known
        // variant; `a` is either flags (classic) or the uncompressed size.
        let comp_len = usize::try_from(b)
            .map_err(|_| format!("PBZX chunk {index} has an impossible compressed size"))?;
        if comp_len == 0 {
            return Err(format!("PBZX chunk {index} declares zero compressed bytes"));
        }
        let end = body_at
            .checked_add(comp_len)
            .ok_or_else(|| format!("PBZX chunk {index} size overflows"))?;
        if end > data.len() {
            return Err(format!(
                "PBZX chunk {index} runs past the end of the data (0x{:08X}..0x{:08X}, file {:#X})",
                body_at,
                end,
                data.len()
            ));
        }
        let body = &data[body_at..end];
        let declared = if a <= PBZX_MAX_OUTPUT as u64 && a > 0 {
            Some(a as usize)
        } else {
            None
        };
        let is_xz = body.starts_with(&XZ_MAGIC);
        let decoded: Vec<u8>;
        let kind: &'static str;
        if comp_len as u64 == PBZX_PLAIN_CHUNK && !is_xz {
            // Classic plain (uncompressed) 16 MiB chunk.
            decoded = body.to_vec();
            kind = "plain";
        } else if is_xz {
            decoded = decode_xz(body).map_err(|e| format!("PBZX chunk {index}: {e}"))?;
            kind = "XZ/LZMA2";
        } else if let Some(expect) = declared {
            match crate::firmware::lzma_alone_decode(body, expect)
                .or_else(|| crate::firmware::lzma_expand(body, expect))
            {
                Some(d) => {
                    decoded = d;
                    kind = "raw LZMA1";
                }
                None => {
                    return Err(format!(
                        "PBZX chunk {index}: raw LZMA1 decode failed ({} compressed bytes, {} expected out)",
                        comp_len, expect
                    ))
                }
            }
        } else {
            return Err(format!(
                "PBZX chunk {index}: unsupported chunk layout (first word 0x{a:016X}, \
                 second word {b}); only plain, XZ and raw-LZMA1 chunks are decoded"
            ));
        }
        if payload.len() + decoded.len() > PBZX_MAX_OUTPUT {
            return Err("PBZX payload would exceed 512 MiB; refusing to decode".to_string());
        }
        payload.extend_from_slice(&decoded);
        chunks.push(PbzxChunk {
            index,
            offset: pos,
            compressed_len: comp_len,
            declared_uncompressed: declared,
            kind,
        });
        pos = end;
        // Classic streams end when a flags word without bit 24 is followed
        // by no further chunk; we simply continue until the data or an
        // end-marker word says stop, which also covers sized chunks.
        if chunks.len() > 4096 {
            return Err("PBZX stream has more than 4096 chunks; refusing".to_string());
        }
    }
    if chunks.is_empty() {
        return Err("PBZX stream contained no chunks".to_string());
    }
    Ok(PbzxDecoded {
        payload,
        consumed: pos - at,
        chunks,
    })
}

/// Decode a PBZX stream at the very start of `data`.
#[allow(dead_code)] // exercised by unit tests; the app uses decode_pbzx_at
pub fn decode_pbzx(data: &[u8]) -> Result<PbzxDecoded, String> {
    decode_pbzx_at(data, 0)
}

// ---------------------------------------------------------------------------
// Minimal XZ -> LZMA2 unwrapping (enough to feed the LZMA1 decoder)
// ---------------------------------------------------------------------------

/// Read an XZ variable-length integer. Returns (value, bytes consumed).
fn xz_varint(data: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    let mut i = at;
    loop {
        let byte = *data.get(i)?;
        i += 1;
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some((value, i - at));
        }
        shift += 7;
        if shift >= 64 || i - at >= 9 {
            return None;
        }
    }
}

/// Decode LZMA2 chunks from `data` until the end marker (0x00) or the
/// bytes run out. `dict` is the running dictionary (all output so far in
/// this XZ stream); the returned count includes the end marker.
fn decode_lzma2(data: &[u8], dict: &mut Vec<u8>) -> Result<usize, String> {
    let mut pos = 0usize;
    loop {
        let control = *data
            .get(pos)
            .ok_or_else(|| "XZ stream ends inside an LZMA2 chunk table".to_string())?;
        pos += 1;
        if control == 0x00 {
            return Ok(pos);
        }
        if control == 0x01 || control == 0x02 {
            // Uncompressed chunk: BE16 size-1 follows.
            let size_bytes = data
                .get(pos..pos + 2)
                .ok_or_else(|| "truncated uncompressed LZMA2 chunk".to_string())?;
            let size = u16::from_be_bytes([size_bytes[0], size_bytes[1]]) as usize + 1;
            pos += 2;
            let body = data
                .get(pos..pos + size)
                .ok_or_else(|| "truncated uncompressed LZMA2 chunk body".to_string())?;
            dict.extend_from_slice(body);
            pos += size;
            continue;
        }
        if control < 0x80 {
            return Err(format!("unknown LZMA2 chunk control byte 0x{control:02X}"));
        }
        // LZMA chunk: BE16 unpacked-1, BE16 packed-1, optional props byte.
        let hdr = data
            .get(pos..pos + 4)
            .ok_or_else(|| "truncated LZMA chunk header".to_string())?;
        let unpacked =
            (((control & 0x1F) as usize) << 16) + u16::from_be_bytes([hdr[0], hdr[1]]) as usize + 1;
        let packed = u16::from_be_bytes([hdr[2], hdr[3]]) as usize + 1;
        pos += 4;
        let props: u8;
        if control & 0x20 != 0 {
            // State reset: a fresh properties byte follows.
            props = *data
                .get(pos)
                .ok_or_else(|| "truncated LZMA chunk properties".to_string())?;
            pos += 1;
        } else if control & 0x40 != 0 {
            return Err(
                "LZMA2 chunk resets the dictionary without resetting LZMA state; not supported"
                    .to_string(),
            );
        } else {
            return Err(
                "LZMA2 chunk continues previous LZMA state without a reset; not supported"
                    .to_string(),
            );
        }
        let body = data
            .get(pos..pos + packed)
            .ok_or_else(|| "truncated LZMA chunk body".to_string())?;
        let history_start = dict.len().saturating_sub(1 << 26);
        let decoded =
            crate::firmware::lzma1_decode_dict(props, unpacked, body, &dict[history_start..])
                .ok_or_else(|| {
                    format!(
                        "LZMA chunk decode failed (props 0x{props:02X}, {unpacked} bytes expected)"
                    )
                })?;
        dict.extend_from_slice(&decoded);
        pos += packed;
    }
}

/// Decode one XZ stream occupying all of `data` (concatenated streams are
/// followed). Only LZMA2-filtered blocks are supported; other filters and
/// check types produce an honest error. CRCs in the XZ container headers
/// are not verified — the decoded bytes still have to pass being used.
pub fn decode_xz(data: &[u8]) -> Result<Vec<u8>, String> {
    if !data.starts_with(&XZ_MAGIC) {
        return Err("not an XZ stream (bad magic)".to_string());
    }
    // Check-field size from the stream flags (second header word).
    let check_size = |flags2: u8| -> Result<usize, String> {
        Ok(match flags2 & 0x0F {
            0x00 => 0,
            0x01 => 4,
            0x04 => 8,
            0x0A => 32,
            other => {
                return Err(format!(
                    "XZ check type 0x{other:X} is not supported by the built-in decoder"
                ))
            }
        })
    };
    let mut out: Vec<u8> = Vec::new();
    let mut pos = 0usize;
    let mut streams = 0usize;
    while pos + 12 <= data.len() && data[pos..].starts_with(&XZ_MAGIC) {
        let flags2 = data[pos + 7];
        let csize = check_size(flags2)?;
        pos += 12; // stream header: magic(6) + flags(2) + header CRC(4)
        let mut dict: Vec<u8> = Vec::new();
        let mut blocks = 0usize;
        loop {
            let bh = *data
                .get(pos)
                .ok_or_else(|| "XZ stream ends inside a block header".to_string())?;
            if bh == 0 {
                pos += 1; // index begins; footer/check handled below
                break;
            }
            let header_len = (bh as usize + 1) * 4;
            let header = data
                .get(pos..pos + header_len)
                .ok_or_else(|| "XZ block header is truncated".to_string())?;
            let block_flags = header[1];
            let mut p = 2usize;
            if block_flags & 0x40 != 0 {
                let (_, n) = xz_varint(header, p)
                    .ok_or_else(|| "bad XZ block compressed-size field".to_string())?;
                p += n;
            }
            if block_flags & 0x80 != 0 {
                let (_, n) = xz_varint(header, p)
                    .ok_or_else(|| "bad XZ block uncompressed-size field".to_string())?;
                p += n;
            }
            let mut saw_lzma2 = false;
            // Block flags bits 0..1 hold (number of filters - 1); the rest
            // of the header after the filters is zero padding + CRC32.
            let num_filters = (block_flags & 0x03) as usize + 1;
            for _ in 0..num_filters {
                let (fid, n1) =
                    xz_varint(header, p).ok_or_else(|| "bad XZ filter id".to_string())?;
                p += n1;
                let (plen, n2) = xz_varint(header, p)
                    .ok_or_else(|| "bad XZ filter properties length".to_string())?;
                p += n2;
                let plen = plen as usize;
                if p + plen > header.len() {
                    return Err("XZ filter properties run past the block header".to_string());
                }
                if fid == 0x21 {
                    saw_lzma2 = true;
                }
                p += plen;
            }
            if !saw_lzma2 {
                return Err(
                    "XZ block does not use the LZMA2 filter; not supported by the built-in decoder"
                        .to_string(),
                );
            }
            let body_at = pos + header_len;
            let body = data
                .get(body_at..)
                .ok_or_else(|| "XZ block body is missing".to_string())?;
            let used = decode_lzma2(body, &mut dict)?;
            pos = body_at + used;
            // Block padding to a 4-byte boundary, then the check field.
            let total_block = header_len + used;
            let pad = (4 - (total_block % 4)) % 4;
            pos += pad + csize;
            blocks += 1;
            if blocks > 4096 {
                return Err("XZ stream has too many blocks; refusing".to_string());
            }
            if dict.len() > PBZX_MAX_OUTPUT {
                return Err("XZ payload would exceed 512 MiB; refusing".to_string());
            }
        }
        out.extend_from_slice(&dict);
        streams += 1;
        // Skip the index and 12-byte footer by finding the next stream.
        match find_all(&data[pos.min(data.len())..], &XZ_MAGIC)
            .first()
            .copied()
        {
            Some(rel) if pos + rel > pos => pos += rel,
            _ => break,
        }
        if streams > 64 {
            return Err("too many concatenated XZ streams; refusing".to_string());
        }
    }
    if streams == 0 {
        return Err("no XZ stream could be read".to_string());
    }
    Ok(out)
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

    // Small LZMA2/XZ and raw LZMA fixtures built once with Python's lzma
    // module from the payload text below (no vendor bytes anywhere).
    const PAYLOAD: &[u8] = b"Hello PBZX synthetic fixture! 12345";

    /// XZ stream (check=None) of PAYLOAD: one uncompressed LZMA2 chunk.
    const XZ_PLAIN: &[u8] = &[
        0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00, 0x00, 0x00, 0xFF, 0x12, 0xD9, 0x41, 0x02, 0x00, 0x21,
        0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2F, 0xE5, 0xA3, 0x01, 0x00, 0x22, 0x48, 0x65, 0x6C,
        0x6C, 0x6F, 0x20, 0x50, 0x42, 0x5A, 0x58, 0x20, 0x73, 0x79, 0x6E, 0x74, 0x68, 0x65, 0x74,
        0x69, 0x63, 0x20, 0x66, 0x69, 0x78, 0x74, 0x75, 0x72, 0x65, 0x21, 0x20, 0x31, 0x32, 0x33,
        0x34, 0x35, 0x00, 0x00, 0x00, 0x01, 0x33, 0x23, 0x69, 0xA1, 0x8A, 0x76, 0x06, 0x72, 0x9E,
        0x7A, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x59, 0x5A,
    ];

    /// XZ stream (check=None) of the repetitive payload: one real LZMA2
    /// LZMA chunk with a properties byte.
    const XZ_LZMA: &[u8] = &[
        0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00, 0x00, 0x00, 0xFF, 0x12, 0xD9, 0x41, 0x02, 0x00, 0x21,
        0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2F, 0xE5, 0xA3, 0xE0, 0x06, 0x8F, 0x00, 0x37, 0x5D,
        0x00, 0x21, 0x10, 0xC4, 0xE2, 0x87, 0xC2, 0x2C, 0xFF, 0x80, 0x08, 0x25, 0x3E, 0x7A, 0x0C,
        0x74, 0xB1, 0xC5, 0xAE, 0x8C, 0x87, 0xDA, 0x6E, 0xB3, 0x9C, 0x1E, 0xF8, 0xE6, 0xB0, 0x28,
        0xCE, 0xDF, 0x3F, 0xE4, 0x13, 0x8B, 0xF3, 0xAC, 0x17, 0xC9, 0xEC, 0x88, 0xE0, 0x2F, 0x75,
        0xF0, 0xF4, 0xCB, 0xC3, 0x17, 0x1D, 0xC1, 0xB7, 0x4D, 0x35, 0x4E, 0x00, 0x00, 0x00, 0x01,
        0x4B, 0x90, 0x0D, 0x00, 0x00, 0x00, 0xBF, 0xD1, 0xA6, 0x85, 0xA8, 0x00, 0x0A, 0xFC, 0x02,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x59, 0x5A,
    ];

    fn pbzx_wrap(chunks: &[(&[u8], u64)]) -> Vec<u8> {
        // chunks: (body, first-word) — sized-chunk layout.
        let mut d = Vec::new();
        d.extend_from_slice(b"pbzx");
        d.extend_from_slice(&0x1000000u64.to_be_bytes());
        for (body, first) in chunks {
            d.extend_from_slice(&first.to_be_bytes());
            d.extend_from_slice(&(body.len() as u64).to_be_bytes());
            d.extend_from_slice(body);
        }
        d
    }

    fn rep_payload() -> Vec<u8> {
        b"BCF synthetic firmware fixture ABCDEFGHIJ ".repeat(40)
    }

    #[test]
    fn pbzx_plain_chunk_round_trips() {
        let body = b"stored payload bytes here";
        let mut d = Vec::new();
        d.extend_from_slice(b"PBZX");
        d.extend_from_slice(&0u64.to_be_bytes());
        d.extend_from_slice(&(body.len() as u64).to_be_bytes());
        d.extend_from_slice(&(body.len() as u64).to_be_bytes());
        d.extend_from_slice(body);
        let decoded = decode_pbzx(&d).expect("plain pbzx");
        assert_eq!(decoded.payload, body.to_vec());
        assert_eq!(decoded.chunks.len(), 1);
        assert_eq!(decoded.chunks[0].kind, "plain");
    }

    #[test]
    fn pbzx_xz_uncompressed_chunk_decodes() {
        let d = pbzx_wrap(&[(XZ_PLAIN, 0x1000000)]);
        let decoded = decode_pbzx(&d).expect("xz plain pbzx");
        assert_eq!(decoded.payload, PAYLOAD.to_vec());
        assert_eq!(decoded.chunks[0].kind, "XZ/LZMA2");
    }

    #[test]
    fn pbzx_xz_lzma_chunk_decodes() {
        let expected = rep_payload();
        let d = pbzx_wrap(&[(XZ_LZMA, expected.len() as u64)]);
        let decoded = decode_pbzx(&d).expect("xz lzma pbzx");
        assert_eq!(decoded.payload, expected);
    }

    #[test]
    fn pbzx_raw_lzma_chunk_decodes() {
        // Classic .lzma alone fixture generated with Python lzma from the
        // repetitive payload (size field patched to the known length).
        const ALONE: &[u8] = &[
            0x5D, 0x00, 0x00, 0x80, 0x00, 0x90, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x21, 0x10, 0xC4, 0xE2, 0x87, 0xC2, 0x2C, 0xFF, 0x80, 0x08, 0x25, 0x3E, 0x7A, 0x0C,
            0x74, 0xB1, 0xC5, 0xAE, 0x8C, 0x87, 0xDA, 0x6E, 0xB3, 0x9C, 0x1E, 0xF8, 0xE6, 0xB0,
            0x28, 0xCE, 0xDF, 0x3F, 0xE4, 0x13, 0x8B, 0xF3, 0xAC, 0x17, 0xC9, 0xEC, 0x88, 0xE0,
            0x2F, 0x75, 0xF0, 0xF4, 0xCB, 0xC3, 0x17, 0x1D, 0xC1, 0xBB, 0xD5, 0x3E, 0xFB, 0x3F,
            0xFD, 0xD0, 0xA8, 0x00,
        ];
        let expected = rep_payload();
        assert_eq!(expected.len(), 1680);
        let d = pbzx_wrap(&[(ALONE, expected.len() as u64)]);
        let decoded = decode_pbzx(&d).expect("raw lzma pbzx");
        assert_eq!(decoded.payload, expected);
        assert_eq!(decoded.chunks[0].kind, "raw LZMA1");
    }

    #[test]
    fn pbzx_truncated_and_hostile_inputs_error_without_panic() {
        // Just the magic.
        assert!(decode_pbzx(b"pbzx").is_err());
        // Header word of 0xAA bytes (random data): chunk runs past end.
        let mut d = vec![0xAAu8; 0x4000];
        d[0x2000..0x2004].copy_from_slice(b"PBZX");
        assert!(decode_pbzx_at(&d, 0x2000).is_err());
        // Chunk claiming more bytes than remain.
        let mut d = Vec::new();
        d.extend_from_slice(b"pbzx");
        d.extend_from_slice(&0u64.to_be_bytes());
        d.extend_from_slice(&10u64.to_be_bytes());
        d.extend_from_slice(&0xFFFFu64.to_be_bytes());
        d.extend_from_slice(b"short");
        assert!(decode_pbzx(&d).is_err());
        // Empty and tiny inputs.
        assert!(decode_pbzx(&[]).is_err());
        assert!(decode_pbzx(b"p").is_err());
        // XZ magic alone (truncated stream).
        assert!(decode_xz(&XZ_MAGIC).is_err());
    }

    #[test]
    fn pbzx_lowercase_magic_is_found() {
        let mut d = vec![0u8; 0x100];
        d[0x40..0x44].copy_from_slice(b"pbzx");
        assert_eq!(find_pbzx(&d), vec![0x40]);
    }
}
