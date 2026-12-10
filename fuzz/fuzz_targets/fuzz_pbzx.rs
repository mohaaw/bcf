#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = bcf::apple::decode_pbzx(data);
    let _ = bcf::apple::parse_im4p(data);
    let _ = bcf::apple::decode_xz(data);
});
