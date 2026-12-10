//! Deterministic truncated/corrupted-input sweeps for every parser the
//! upgrade touches (Sprint M3). Each test feeds prefixes and seeded
//! mutations of structured buffers and asserts the parser returns
//! (Ok/Err/None/empty) instead of panicking. A panic anywhere fails
//! the test, which is exactly the crash-safety property we want.

use std::path::Path;

/// Small deterministic PRNG so the sweeps are reproducible offline.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| (self.next() % 256) as u8).collect()
    }
}

/// Feed every prefix length of `base` plus seeded mutations to `f`.
fn sweep<F: Fn(&[u8])>(base: &[u8], f: F) {
    for cut in 0..=base.len() {
        f(&base[..cut]);
    }
    let mut rng = Lcg(0xBCF_5EED);
    for _ in 0..48 {
        let mut v = base.to_vec();
        for _ in 0..8 {
            if !v.is_empty() {
                let at = (rng.next() as usize) % v.len();
                v[at] = (rng.next() % 256) as u8;
            }
        }
        f(&v);
    }
    for size in [0usize, 1, 17, 255, 4096] {
        f(&rng.bytes(size));
    }
}

fn structured_image() -> Vec<u8> {
    // Descriptor signature + a FIT pointer + vendor-ish markers, so the
    // parsers all find something to chew on before truncating.
    let mut v = vec![0xFFu8; 0x10000];
    v[0x10..0x14].copy_from_slice(&0x0FF0_A55Au32.to_le_bytes());
    v[0x40..0x44].copy_from_slice(b"$MN2");
    v[0x80..0x84].copy_from_slice(b"_FVH");
    v[0x100..0x104].copy_from_slice(b"PFAT");
    v[0x180..0x184].copy_from_slice(b"EVSA");
    v[0x1C0..0x1C8].copy_from_slice(b"PBZX\x00\x00\x00\x00");
    v[0x200..0x204].copy_from_slice(b"MSCF");
    v[0x300..0x302].copy_from_slice(&[0x55, 0xAA]); // PCI ROM marker
    v[0xFFC0..0xFFC4].copy_from_slice(&0xFFFF_FFC0u32.to_le_bytes());
    v[0xFFC8..0xFFCC].copy_from_slice(&0x1000u32.to_le_bytes());
    v
}

#[test]
fn analyze_never_panics_on_truncations() {
    let base = structured_image();
    sweep(&base[..4096], |d| {
        let _ = bcf::firmware::analyze(Path::new("sweep.bin"), d.to_vec());
    });
}

#[test]
fn find_blobs_never_panics_on_truncations() {
    let base = structured_image();
    sweep(&base[..4096], |d| {
        let _ = bcf::toolkit::find_blobs(d);
        let _ = bcf::toolkit::unpack_cabinet(d);
    });
}

#[test]
fn pbzx_and_im4p_never_panic_on_truncations() {
    let mut base = Vec::new();
    base.extend_from_slice(b"PBZX");
    base.extend_from_slice(&[0u8; 64]);
    base.extend_from_slice(b"IM4P");
    base.extend_from_slice(&[0xAB; 256]);
    sweep(&base, |d| {
        let _ = bcf::apple::decode_pbzx(d);
        let _ = bcf::apple::parse_im4p(d);
        let _ = bcf::apple::decode_xz(d);
    });
}

#[test]
fn pfat_never_panics_on_truncations() {
    let base = structured_image();
    sweep(&base[..2048], |d| {
        let _ = bcf::pfat::parse_all(d, None);
        let _ = bcf::pfat::parse_all(d, Some(1024));
    });
}

#[test]
fn fit_never_panics_on_truncations() {
    let base = structured_image();
    let regions = vec![bcf::firmware::Region {
        index: 2,
        name: "BIOS".to_string(),
        start: 0,
        end: 0x10000,
    }];
    sweep(&base, |d| {
        let _ = bcf::fit::parse(d, &regions);
    });
}

#[test]
fn vss_never_panics_on_truncations() {
    let mut base = vec![0u8; 4096];
    // "_FVH"-adjacent store header area plus NVAR-ish name bytes.
    base[0x100..0x104].copy_from_slice(b"$VSS");
    base[0x120..0x130].copy_from_slice(b"BootOrder\x00\x00\x00\x00\x00\x00\x00");
    sweep(&base, |d| {
        let _ = bcf::vss::parse(d);
    });
}

#[test]
fn cse_never_panics_on_truncations() {
    let base = structured_image();
    sweep(&base[..2048], |d| {
        let _ = bcf::cse::parse_file(d);
        let _ = bcf::cse::parse(d, 0);
    });
}

#[test]
fn orom_never_panics_on_truncations() {
    let base = structured_image();
    sweep(&base[..2048], |d| {
        let _ = bcf::orom::scan(d);
    });
}

#[test]
fn lzx_never_panics_on_truncations() {
    // A synthetic LZX stream prefix at every length must either decode
    // or error — never panic. (The stream itself comes from the test
    // encoder used by the unit tests; here we just need bytes.)
    let mut base = Vec::new();
    base.extend_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]);
    base.extend_from_slice(&[0xFF; 512]);
    base.extend_from_slice(&[0x00; 512]);
    sweep(&base, |d| {
        let expected = d.len().saturating_mul(2).min(1 << 20);
        let _ = bcf::lzx::decode(d, 15, expected);
    });
}

#[test]
fn protection_and_smbios_scans_never_panic() {
    let base = structured_image();
    sweep(&base[..4096], |d| {
        let img = bcf::firmware::analyze(Path::new("sweep.bin"), d.to_vec());
        let _ = bcf::protect::detect(&img);
        let _ = bcf::protect::vendor_info_rows(&img);
        let _ = bcf::smbios::parse(&img.data);
    });
}
