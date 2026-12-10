#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The first bytes pick a plausible window and a bounded output size;
    // the decoder itself must never panic on any stream shape.
    let window_bits = 15 + ((data.first().copied().unwrap_or(0) % 7) as u32);
    let expected = (data.len().saturating_mul(4)).min(1 << 20);
    let _ = bcf::lzx::decode(data, window_bits, expected);
});
