#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = bcf::pfat::parse_all(data, None);
    let _ = bcf::pfat::parse_all(data, Some(4096));
});
