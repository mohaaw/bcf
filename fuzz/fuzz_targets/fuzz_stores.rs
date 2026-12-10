#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = bcf::vss::parse(data);
    let _ = bcf::cse::parse_file(data);
    let _ = bcf::orom::scan(data);
    let regions = vec![bcf::firmware::Region {
        index: 2,
        name: "BIOS".to_string(),
        start: 0,
        end: data.len(),
    }];
    let _ = bcf::fit::parse(data, &regions);
});
