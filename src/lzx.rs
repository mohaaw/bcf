//! LZX folder decoder for Microsoft cabinets, implemented clean-room from
//! Microsoft's public "LZX Data Compression Format" specification (the
//! Cabinet SDK document). No third-party code was copied; the bit order,
//! block types, tree encodings, position slots, repeated offsets and the
//! Intel E8 preprocessing inverse below all follow that document.
//!
//! CAB use: a folder's CFDATA payloads concatenate into one LZX stream
//! whose window size comes from the folder's typeCompress field
//! (bits 8..13, 15..=21). Every 32,768 uncompressed bytes the bit buffer
//! is padded to a 16-bit boundary, and matches never span that boundary
//! in well-formed streams (a malformed match that would cross it is
//! still copied byte-wise rather than panicking).

const NUM_CHARS: usize = 256;
const MIN_MATCH: usize = 2;
/// Length headers 0..=7; header 7 means "read the length tree".
const NUM_PRIMARY_LENGTHS: usize = 8;
const NUM_LENGTHS: usize = 249;
const FRAME_SIZE: usize = 32_768;

// ---------------------------------------------------------------------------
// Bit reader: 16-bit words stored low byte first, bits taken MSB-first.
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    data: &'a [u8],
    /// Byte offset of the next unread 16-bit word.
    next: usize,
    /// Remaining bits of the current word, in the low `left` bits.
    cur: u32,
    left: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            next: 0,
            cur: 0,
            left: 0,
        }
    }

    fn read(&mut self, mut count: u32) -> Result<u32, String> {
        let mut value: u32 = 0;
        while count > 0 {
            if self.left == 0 {
                if self.next + 1 < self.data.len() {
                    self.cur =
                        u16::from_le_bytes([self.data[self.next], self.data[self.next + 1]]) as u32;
                    self.next += 2;
                } else if self.next < self.data.len() {
                    // One trailing byte: the low byte of a final word whose
                    // high byte the encoder's flush padding omitted.
                    self.cur = self.data[self.next] as u32;
                    self.next += 1;
                } else {
                    return Err("LZX stream is truncated.".to_string());
                }
                self.left = 16;
            }
            let take = count.min(self.left);
            let shift = self.left - take;
            value = (value << take) | ((self.cur >> shift) & ((1u32 << take) - 1));
            self.left -= take;
            if self.left > 0 {
                self.cur &= (1u32 << self.left) - 1;
            } else {
                self.cur = 0;
            }
            count -= take;
        }
        Ok(value)
    }

    /// Discard bits up to the next 16-bit word boundary.
    fn align(&mut self) {
        self.cur = 0;
        self.left = 0;
    }

    fn read_u32_le(&mut self) -> Result<u32, String> {
        let b = self
            .data
            .get(self.next..self.next + 4)
            .ok_or_else(|| "LZX stream is truncated.".to_string())?;
        self.next += 4;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_byte(&mut self) -> Result<u8, String> {
        let b = *self
            .data
            .get(self.next)
            .ok_or_else(|| "LZX stream is truncated.".to_string())?;
        self.next += 1;
        Ok(b)
    }
}

// ---------------------------------------------------------------------------
// Canonical Huffman trees built from path lengths.
// ---------------------------------------------------------------------------

struct Huffman {
    counts: [u16; 17],
    symbols: Vec<u16>,
    empty: bool,
}

impl Huffman {
    fn build(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u16; 17];
        let mut kraft: u32 = 0;
        for &len in lengths {
            if len > 16 {
                return Err("LZX tree has a code length above 16.".to_string());
            }
            if len > 0 {
                counts[len as usize] += 1;
                kraft += 1u32 << (16 - len);
                if kraft > (1u32 << 16) {
                    return Err("LZX tree is overfull (Kraft sum above 1).".to_string());
                }
            }
        }
        let total: u32 = counts.iter().map(|&c| c as u32).sum();
        let mut symbols: Vec<u16> = Vec::with_capacity(total as usize);
        for len in 1..=16u8 {
            for (sym, &l) in lengths.iter().enumerate() {
                if l == len {
                    symbols.push(sym as u16);
                }
            }
        }
        Ok(Self {
            counts,
            symbols,
            empty: total == 0,
        })
    }

    fn decode(&self, br: &mut BitReader) -> Result<u16, String> {
        if self.empty {
            return Err("LZX tree is empty but a symbol was read from it.".to_string());
        }
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..=16usize {
            code = (code << 1) | br.read(1)? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                let at = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(at)
                    .copied()
                    .ok_or_else(|| "LZX Huffman symbol out of range.".to_string());
            }
            index += count;
            first = (first + count) << 1;
        }
        Err("LZX Huffman code does not exist in the tree.".to_string())
    }
}

/// Read one pre-tree-encoded delta tree (spec: "Encoding the Trees and
/// Pre-Trees"). `prev` holds the previous block's lengths for this tree
/// part and is updated in place.
fn read_tree(br: &mut BitReader, prev: &mut [u8], count: usize) -> Result<Vec<u8>, String> {
    if prev.len() != count {
        return Err("LZX tree size mismatch.".to_string());
    }
    let mut pre_lengths = [0u8; 20];
    for slot in pre_lengths.iter_mut() {
        *slot = br.read(4)? as u8;
    }
    let pre_tree = Huffman::build(&pre_lengths)?;
    let mut lens = prev.to_vec();
    let mut x = 0usize;
    while x < count {
        let code = pre_tree.decode(br)? as usize;
        match code {
            0..=16 => {
                lens[x] = ((prev[x] as usize + code) % 17) as u8;
                x += 1;
            }
            17 => {
                let run = 4 + br.read(4)? as usize;
                if x + run > count {
                    return Err("LZX zero run overruns the tree.".to_string());
                }
                lens[x..x + run].fill(0);
                x += run;
            }
            18 => {
                let run = 20 + br.read(5)? as usize;
                if x + run > count {
                    return Err("LZX zero run overruns the tree.".to_string());
                }
                lens[x..x + run].fill(0);
                x += run;
            }
            19 => {
                let same = br.read(1)?;
                let inner = pre_tree.decode(br)? as usize;
                if inner > 16 {
                    return Err("LZX same-length run code is invalid.".to_string());
                }
                let value = ((prev[x] as usize + inner) % 17) as u8;
                let run = 4 + same as usize;
                if x + run > count {
                    return Err("LZX same-length run overruns the tree.".to_string());
                }
                lens[x..x + run].fill(value);
                x += run;
            }
            _ => return Err("LZX pre-tree code out of range.".to_string()),
        }
    }
    prev.copy_from_slice(&lens);
    Ok(lens)
}

// ---------------------------------------------------------------------------
// Position slots (spec table, generated from its recurrence so the values
// match the published table for every window size 2^15..2^21).
// ---------------------------------------------------------------------------

fn extra_bits(slot: usize) -> u32 {
    if slot < 4 {
        0
    } else if slot < 36 {
        ((slot - 4) / 2 + 1) as u32
    } else {
        17
    }
}

fn position_bases(slots: usize) -> Vec<u32> {
    let mut bases = Vec::with_capacity(slots);
    for slot in 0..slots {
        let base = match slot {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => 3,
            s => bases[s - 1] + (1u32 << extra_bits(s - 1)),
        };
        bases.push(base);
    }
    bases
}

// ---------------------------------------------------------------------------
// Intel E8 preprocessing inverse (spec: "Encoder preprocessing").
// Applied to the finished output once decoding is complete, so match
// history always sees the still-transformed bytes the encoder compressed.
// Only the first 32768 frames of a folder are translated, and never in
// the last 10 bytes of a frame.
// ---------------------------------------------------------------------------

fn undo_intel_e8(out: &mut [u8], file_size: i64) {
    if file_size == 0 {
        return;
    }
    let max_frames = 32768usize;
    for (frame, chunk) in out.chunks_mut(FRAME_SIZE).enumerate() {
        if frame >= max_frames || chunk.len() <= 10 {
            continue;
        }
        let frame_start = (frame * FRAME_SIZE) as i64;
        let mut i = 0usize;
        while i + 10 < chunk.len() {
            if chunk[i] == 0xE8 {
                let curpos = frame_start + i as i64;
                let abs =
                    i32::from_le_bytes([chunk[i + 1], chunk[i + 2], chunk[i + 3], chunk[i + 4]])
                        as i64;
                if abs >= -curpos && abs < file_size {
                    let rel = if abs >= 0 {
                        abs - curpos
                    } else {
                        abs + file_size
                    };
                    chunk[i + 1..i + 5].copy_from_slice(&(rel as i32).to_le_bytes());
                }
                i += 5;
            } else {
                i += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Decoder
// ---------------------------------------------------------------------------

/// Decode one CAB LZX folder stream.
///
/// `window_bits` is 15..=21 (from the folder's typeCompress field) and
/// `expected` is the folder's total uncompressed size (the sum of its
/// CFDATA blocks). Returns exactly `expected` bytes or an error; corrupt
/// or truncated input is reported, never panicked on.
pub fn decode(data: &[u8], window_bits: u32, expected: usize) -> Result<Vec<u8>, String> {
    if !(15..=21).contains(&window_bits) {
        return Err(format!(
            "LZX window exponent {window_bits} is outside 15..=21; the cabinet cannot be decoded."
        ));
    }
    let slots = (window_bits * 2) as usize;
    let bases = position_bases(slots);
    let window_size = 1usize << window_bits;
    let main_rest_count = 8 * slots;

    let mut br = BitReader::new(data);
    // Header: 0 bit = no Intel preprocessing; 1 bit + 32-bit translation
    // size (most significant 16 bits first).
    let intel_file_size: i64 = if br.read(1)? == 1 {
        let hi = br.read(16)? as i64;
        let lo = br.read(16)? as i64;
        (hi << 16) | lo
    } else {
        0
    };

    let (mut r0, mut r1, mut r2): (u32, u32, u32) = (1, 1, 1);
    let mut prev_chars = vec![0u8; NUM_CHARS];
    let mut prev_rest = vec![0u8; main_rest_count];
    let mut prev_len = vec![0u8; NUM_LENGTHS];
    let mut out: Vec<u8> = Vec::with_capacity(expected.min(64 * 1024 * 1024));
    let mut next_frame_align = FRAME_SIZE;

    while out.len() < expected {
        let block_type = br.read(3)?;
        match block_type {
            3 => {
                // Uncompressed block: pad to a word boundary, new repeated
                // offsets as little-endian u32s, then raw bytes up to the
                // end of the current 32 KiB frame (or the stream end).
                br.align();
                r0 = br.read_u32_le()?;
                r1 = br.read_u32_le()?;
                r2 = br.read_u32_le()?;
                let frame_end = ((out.len() / FRAME_SIZE) + 1) * FRAME_SIZE;
                let target = frame_end.min(expected);
                while out.len() < target {
                    let b = br.read_byte()?;
                    out.push(b);
                }
                if out.len() >= next_frame_align && out.len() % FRAME_SIZE == 0 {
                    next_frame_align = out.len() + FRAME_SIZE;
                }
            }
            1 | 2 => {
                let aligned_block = block_type == 2;
                let block_len = br.read(24)? as usize;
                if block_len == 0 || out.len() + block_len > expected {
                    return Err("LZX block length does not fit the folder size.".to_string());
                }
                let block_end = out.len() + block_len;

                let chars = read_tree(&mut br, &mut prev_chars, NUM_CHARS)?;
                let rest = read_tree(&mut br, &mut prev_rest, main_rest_count)?;
                let mut main_lengths = chars;
                main_lengths.extend_from_slice(&rest);
                let main_tree = Huffman::build(&main_lengths)?;

                let (length_tree, aligned_tree) = if aligned_block {
                    let mut alen = [0u8; 8];
                    for slot in alen.iter_mut() {
                        *slot = br.read(3)? as u8;
                    }
                    (None, Some(Huffman::build(&alen)?))
                } else {
                    let lens = read_tree(&mut br, &mut prev_len, NUM_LENGTHS)?;
                    (Some(Huffman::build(&lens)?), None)
                };

                while out.len() < block_end {
                    if !out.is_empty()
                        && out.len() % FRAME_SIZE == 0
                        && out.len() >= next_frame_align
                        && out.len() < expected
                    {
                        br.align();
                        next_frame_align = out.len() + FRAME_SIZE;
                    }
                    let element = main_tree.decode(&mut br)? as usize;
                    if element < NUM_CHARS {
                        out.push(element as u8);
                        continue;
                    }
                    let v = element - NUM_CHARS;
                    let length_header = v & (NUM_PRIMARY_LENGTHS - 1);
                    let slot = v >> 3;
                    let match_len = if length_header == NUM_PRIMARY_LENGTHS - 1 {
                        let lt = length_tree
                            .as_ref()
                            .ok_or_else(|| "LZX length tree missing.".to_string())?;
                        lt.decode(&mut br)? as usize + NUM_PRIMARY_LENGTHS - 1 + MIN_MATCH
                    } else {
                        length_header + MIN_MATCH
                    };
                    let match_offset: usize = if slot == 0 {
                        r0 as usize
                    } else if slot == 1 {
                        let off = r1 as usize;
                        r1 = r0;
                        r0 = off as u32;
                        off
                    } else if slot == 2 {
                        let off = r2 as usize;
                        r2 = r0;
                        r0 = off as u32;
                        off
                    } else {
                        if slot >= slots {
                            return Err("LZX position slot out of range.".to_string());
                        }
                        let extra = extra_bits(slot);
                        let formatted: u32 = if aligned_block {
                            let at = aligned_tree
                                .as_ref()
                                .ok_or_else(|| "LZX aligned tree missing.".to_string())?;
                            if extra > 3 {
                                let verbatim = br.read(extra - 3)? << 3;
                                let aligned = at.decode(&mut br)? as u32;
                                bases[slot] + verbatim + aligned
                            } else if extra > 0 {
                                bases[slot] + br.read(extra)?
                            } else {
                                bases[slot]
                            }
                        } else if extra > 0 {
                            bases[slot] + br.read(extra)?
                        } else {
                            bases[slot]
                        };
                        if formatted < 2 {
                            return Err("LZX formatted offset is too small.".to_string());
                        }
                        let off = (formatted - 2) as usize;
                        r2 = r1;
                        r1 = r0;
                        r0 = off as u32;
                        off
                    };
                    if match_offset == 0 || match_offset > window_size || match_offset > out.len() {
                        return Err(format!(
                            "LZX match offset {match_offset} reaches before the decoded data."
                        ));
                    }
                    for _ in 0..match_len {
                        if !out.is_empty()
                            && out.len() % FRAME_SIZE == 0
                            && out.len() >= next_frame_align
                            && out.len() < expected
                        {
                            br.align();
                            next_frame_align = out.len() + FRAME_SIZE;
                        }
                        let b = out[out.len() - match_offset];
                        out.push(b);
                    }
                }
            }
            other => {
                return Err(format!(
                    "LZX block type {other} is undefined; the stream cannot be decoded."
                ));
            }
        }
    }

    if out.len() != expected {
        return Err("LZX stream ended before the folder was fully decoded.".to_string());
    }
    undo_intel_e8(&mut out, intel_file_size);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Test encoder (cfg(test) only): writes spec-shaped streams using simple
// Huffman assignments, so fixtures stay synthetic and vendor-file free.
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod test_support {
    use super::{FRAME_SIZE, NUM_CHARS, NUM_LENGTHS};

    pub struct BitWriter {
        pub(crate) out: Vec<u8>,
        word: u32,
        bits: u32,
    }

    impl BitWriter {
        pub fn new() -> Self {
            Self {
                out: Vec::new(),
                word: 0,
                bits: 0,
            }
        }

        pub fn write(&mut self, value: u32, count: u32) {
            let mut left = count;
            let v = value;
            while left > 0 {
                let take = left.min(16 - self.bits);
                let mask = if take >= 32 {
                    u32::MAX
                } else {
                    (1u32 << take) - 1
                };
                let part = (v >> (left - take)) & mask;
                self.word |= part << (16 - self.bits - take);
                self.bits += take;
                left -= take;
                if self.bits == 16 {
                    self.out
                        .extend_from_slice(&(self.word as u16).to_le_bytes());
                    self.word = 0;
                    self.bits = 0;
                }
            }
        }

        pub fn align(&mut self) {
            if self.bits > 0 {
                self.out
                    .extend_from_slice(&(self.word as u16).to_le_bytes());
                self.word = 0;
                self.bits = 0;
            }
        }

        pub fn bytes_now(&mut self, bytes: &[u8]) {
            self.align();
            self.out.extend_from_slice(bytes);
        }

        pub fn finish(mut self) -> Vec<u8> {
            self.align();
            self.out
        }
    }

    /// Canonical codes for a lengths table: symbol -> (code, length).
    pub fn canonical_codes(lengths: &[u8]) -> Vec<(u32, u32)> {
        let mut bl_count = [0u32; 17];
        for &l in lengths {
            if l > 0 {
                bl_count[l as usize] += 1;
            }
        }
        let mut next_code = [0u32; 17];
        let mut code: u32 = 0;
        for bits in 1..=16usize {
            code = (code + bl_count[bits - 1]) << 1;
            next_code[bits] = code;
        }
        let mut codes = vec![(0u32, 0u32); lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                codes[sym] = (next_code[l as usize], l as u32);
                next_code[l as usize] += 1;
            }
        }
        codes
    }

    enum Plan {
        Code(usize),
        Zero17(u32),
        Zero18(u32),
        Same { bit: u32, inner: usize },
    }

    fn pretree_lengths(used: &[usize]) -> [u8; 20] {
        let mut lens = [0u8; 20];
        if used.is_empty() {
            return lens;
        }
        let len = if used.len() <= 1 {
            1u8
        } else {
            (32 - (used.len() as u32).leading_zeros()) as u8
        };
        for &s in used {
            lens[s] = len;
        }
        lens
    }

    /// Emit one delta tree exactly as the decoder reads it.
    pub fn write_tree(bw: &mut BitWriter, prev: &[u8], lens: &[u8]) {
        let mut plan: Vec<Plan> = Vec::new();
        let mut x = 0usize;
        while x < lens.len() {
            if lens[x] == 0 {
                let mut run = 0usize;
                while x + run < lens.len() && lens[x + run] == 0 {
                    run += 1;
                }
                if run >= 4 {
                    let mut r = run;
                    while r >= 20 {
                        let take = r.min(51);
                        plan.push(Plan::Zero18((take - 20) as u32));
                        x += take;
                        r -= take;
                    }
                    if r >= 4 {
                        plan.push(Plan::Zero17((r - 4) as u32));
                        x += r;
                    }
                    continue;
                }
            }
            let value = lens[x];
            let mut run = 0usize;
            while x + run < lens.len() && lens[x + run] == value {
                run += 1;
            }
            if run >= 4 {
                let take = run.min(5);
                let inner = (value as i32 - prev[x] as i32).rem_euclid(17) as usize;
                plan.push(Plan::Same {
                    bit: (take - 4) as u32,
                    inner,
                });
                x += take;
                continue;
            }
            let delta = (lens[x] as i32 - prev[x] as i32).rem_euclid(17) as usize;
            plan.push(Plan::Code(delta));
            x += 1;
        }

        let mut used: Vec<usize> = Vec::new();
        let note = |c: usize, used: &mut Vec<usize>| {
            if !used.contains(&c) {
                used.push(c);
            }
        };
        for item in &plan {
            match item {
                Plan::Code(c) => {
                    note(*c, &mut used);
                }
                Plan::Zero17(_) => note(17, &mut used),
                Plan::Zero18(_) => note(18, &mut used),
                Plan::Same { inner, .. } => {
                    note(19, &mut used);
                    note(*inner, &mut used);
                }
            }
        }
        let lens20 = pretree_lengths(&used);
        for l in lens20 {
            bw.write(l as u32, 4);
        }
        let codes = canonical_codes(&lens20);
        let emit = |bw: &mut BitWriter, codes: &[(u32, u32)], sym: usize| {
            let (code, len) = codes[sym];
            bw.write(code, len);
        };
        for item in &plan {
            match item {
                Plan::Code(c) => emit(bw, &codes, *c),
                Plan::Zero17(z) => {
                    emit(bw, &codes, 17);
                    bw.write(*z, 4);
                }
                Plan::Zero18(z) => {
                    emit(bw, &codes, 18);
                    bw.write(*z, 5);
                }
                Plan::Same { bit, inner } => {
                    emit(bw, &codes, 19);
                    bw.write(*bit, 1);
                    emit(bw, &codes, *inner);
                }
            }
        }
    }

    /// Encode `payload` (already Intel-transformed if wanted) as one
    /// verbatim block of literals: every byte value gets an 8-bit code.
    pub fn encode_literals(payload: &[u8], window_bits: u32, intel: Option<u32>) -> Vec<u8> {
        let slots = (window_bits * 2) as usize;
        let mut bw = BitWriter::new();
        match intel {
            Some(size) => {
                bw.write(1, 1);
                bw.write(size >> 16, 16);
                bw.write(size & 0xFFFF, 16);
            }
            None => bw.write(0, 1),
        }
        bw.write(1, 3); // verbatim block
        bw.write(payload.len() as u32, 24);
        let mut chars = vec![8u8; NUM_CHARS];
        let rest = vec![0u8; 8 * slots];
        let len_lens = vec![0u8; NUM_LENGTHS];
        write_tree(&mut bw, &vec![0u8; NUM_CHARS], &chars);
        write_tree(&mut bw, &vec![0u8; 8 * slots], &rest);
        write_tree(&mut bw, &vec![0u8; NUM_LENGTHS], &len_lens);
        let mut main_lengths = chars.clone();
        main_lengths.extend_from_slice(&rest);
        let codes = canonical_codes(&main_lengths);
        chars.clear();
        for (i, &b) in payload.iter().enumerate() {
            if i > 0 && i % FRAME_SIZE == 0 {
                bw.align();
            }
            let (code, len) = codes[b as usize];
            bw.write(code, len);
        }
        bw.finish()
    }

    /// Forward Intel E8 translation (the exact inverse of the decoder's
    /// pass), used to build the E8 fixture.
    pub fn forward_intel_e8(data: &[u8], file_size: i64) -> Vec<u8> {
        let mut out = data.to_vec();
        let mut i = 0usize;
        while i + 10 < out.len() {
            if out[i] == 0xE8 {
                let curpos = i as i64;
                let rel =
                    i32::from_le_bytes([out[i + 1], out[i + 2], out[i + 3], out[i + 4]]) as i64;
                if rel >= -curpos && rel < file_size {
                    let abs = if rel < file_size - curpos {
                        rel + curpos
                    } else {
                        rel - file_size
                    };
                    out[i + 1..i + 5].copy_from_slice(&(abs as i32).to_le_bytes());
                }
                i += 5;
            } else {
                i += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn literals_round_trip() {
        let mut payload: Vec<u8> = (0..5000u32).map(|i| (i * 37 % 251) as u8).collect();
        payload.extend_from_slice(b"BCF LZX fixture 0123456789");
        let stream = encode_literals(&payload, 15, None);
        let decoded = decode(&stream, 15, payload.len()).expect("decode literals");
        assert_eq!(decoded, payload);
    }

    #[test]
    fn literals_spanning_frame_boundary_round_trip() {
        let payload: Vec<u8> = (0..40_000u32).map(|i| (i % 256) as u8).collect();
        let stream = encode_literals(&payload, 15, None);
        let decoded = decode(&stream, 15, payload.len()).expect("decode across frames");
        assert_eq!(decoded, payload);
    }

    #[test]
    fn match_with_footer_and_repeated_offset_round_trip() {
        // Payload "ABABABAB": literals A B, match(offset 2, len 3) via
        // slot 4, then a repeated-offset match (slot 0, len 3).
        let window_bits = 15u32;
        let slots = 30usize;
        let mut main_lengths = vec![0u8; NUM_CHARS + 8 * slots];
        main_lengths[0] = 3;
        main_lengths[1] = 3;
        main_lengths[b'A' as usize] = 2;
        main_lengths[b'B' as usize] = 2;
        // offset 2 -> formatted 4 -> slot 4 (base 4, 1 footer bit);
        // len 3 -> header 1: element 256 + 4*8 + 1 = 289.
        main_lengths[289] = 3;
        // repeated offset (slot 0), len 3 -> header 1: element 257.
        main_lengths[257] = 3;
        let codes = canonical_codes(&main_lengths);

        let mut bw = BitWriter::new();
        bw.write(0, 1);
        bw.write(1, 3);
        bw.write(8, 24);
        write_tree(&mut bw, &vec![0u8; NUM_CHARS], &main_lengths[..NUM_CHARS]);
        write_tree(&mut bw, &vec![0u8; 8 * slots], &main_lengths[NUM_CHARS..]);
        write_tree(&mut bw, &vec![0u8; NUM_LENGTHS], &vec![0u8; NUM_LENGTHS]);
        let emit = |bw: &mut BitWriter, sym: usize| {
            let (code, len) = codes[sym];
            bw.write(code, len);
        };
        emit(&mut bw, b'A' as usize);
        emit(&mut bw, b'B' as usize);
        emit(&mut bw, 289);
        bw.write(0, 1); // position footer (formatted offset 4)
        emit(&mut bw, 257);
        let stream = bw.finish();

        let decoded = decode(&stream, window_bits, 8).expect("decode matches");
        assert_eq!(decoded, b"ABABABAB");
    }

    #[test]
    fn intel_e8_inverse_round_trip() {
        let file_size: i64 = 1024;
        let mut original = vec![0x41u8; 64]; // 'A' filler
                                             // E8 at 10 with rel 20 (translatable), E8 at 40 with rel -30
                                             // (translatable the other way), E8 at 52 with rel 5000 (left alone:
                                             // the loop in the decoder stops 10 bytes before the frame end, so
                                             // keep the third call within reach but out of range instead).
        original[10] = 0xE8;
        original[11..15].copy_from_slice(&20i32.to_le_bytes());
        original[40] = 0xE8;
        original[41..45].copy_from_slice(&(-30i32).to_le_bytes());
        original[50] = 0xE8;
        original[51..55].copy_from_slice(&5000i32.to_le_bytes());
        let transformed = forward_intel_e8(&original, file_size);
        assert_ne!(transformed, original, "fixture must actually transform");
        let stream = encode_literals(&transformed, 15, Some(file_size as u32));
        let decoded = decode(&stream, 15, original.len()).expect("decode e8");
        assert_eq!(decoded, original);
    }

    #[test]
    fn uncompressed_block_round_trip() {
        let payload: Vec<u8> = (0..1000u32).map(|i| (i * 91 % 256) as u8).collect();
        let mut bw = BitWriter::new();
        bw.write(0, 1); // no Intel translation
        bw.write(3, 3); // uncompressed block
        bw.bytes_now(&1u32.to_le_bytes());
        bw.out.extend_from_slice(&1u32.to_le_bytes());
        bw.out.extend_from_slice(&1u32.to_le_bytes());
        bw.out.extend_from_slice(&payload);
        let stream = bw.out;
        let decoded = decode(&stream, 15, payload.len()).expect("decode uncompressed");
        assert_eq!(decoded, payload);
    }

    #[test]
    fn truncated_and_corrupt_streams_error_without_panicking() {
        let payload = b"hello hello hello hello";
        let stream = encode_literals(payload, 15, None);
        for cut in [
            0usize,
            3,
            10,
            stream.len() / 2,
            stream.len().saturating_sub(4),
        ] {
            let res = decode(&stream[..cut], 15, payload.len());
            assert!(res.is_err(), "cut at {cut} must error");
        }
        // Undefined block type (7) after a valid header.
        let mut bw = BitWriter::new();
        bw.write(0, 1);
        bw.write(7, 3);
        bw.write(0, 32);
        let stream = bw.finish();
        assert!(decode(&stream, 15, 16).is_err());
        // Bad window exponent.
        let stream = encode_literals(payload, 15, None);
        assert!(decode(&stream, 14, payload.len()).is_err());
        assert!(decode(&stream, 22, payload.len()).is_err());
    }

    #[test]
    fn position_bases_match_the_published_table() {
        let bases = position_bases(50);
        assert_eq!(bases[4], 4);
        assert_eq!(bases[10], 32);
        assert_eq!(bases[29], 24_576);
        assert_eq!(bases[30], 32_768);
        assert_eq!(bases[36], 262_144);
        assert_eq!(bases[49], 1_966_080);
        assert_eq!(extra_bits(3), 0);
        assert_eq!(extra_bits(35), 16);
        assert_eq!(extra_bits(36), 17);
    }
}
