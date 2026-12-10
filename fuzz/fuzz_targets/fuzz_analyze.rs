#![no_main]

use libfuzzer_sys::fuzz_target;
use std::path::Path;

fuzz_target!(|data: &[u8]| {
    let _ = bcf::firmware::analyze(Path::new("fuzz.bin"), data.to_vec());
    let _ = bcf::toolkit::find_blobs(data);
});
