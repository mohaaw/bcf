# Testing BCF

BCF is tested entirely with synthetic fixtures generated in code — no
vendor firmware, dumps, or real machines are needed or committed.

## Test layers

| Layer | Where | Command |
|-------|-------|---------|
| Unit tests (parsers, tools, settings formats) | `#[cfg(test)]` modules in `src/*.rs` | `cargo test` |
| Crash-safety sweeps (truncated/corrupted inputs for every parser touched by the upgrade) | `tests/crash_safety.rs` | `cargo test --test crash_safety` |
| Optional real-sample smoke run (never panics, completes) | `tests/samples.rs`, env-gated | `BCF_TEST_SAMPLES=1 cargo test --test samples` |
| Fuzz targets (continuous, manual) | `fuzz/fuzz_targets/*.rs` | see below |

The full gate used before every release-shaped change:

```sh
cargo build --release
cargo test
cargo fmt -- --check
cargo clippy -- -D warnings
```

## Fuzzing (cargo-fuzz)

The `fuzz/` package is excluded from the default workspace (its own
empty `[workspace]` table), so normal builds and `cargo test` at the
repository root never touch it.

```sh
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run fuzz_analyze      # full-image analysis + blob scan
cargo +nightly fuzz run fuzz_pbzx         # Apple PBZX / IM4P / XZ decoding
cargo +nightly fuzz run fuzz_pfat         # AMI PFAT (BIOS Guard) parsing
cargo +nightly fuzz run fuzz_cabinet      # MS-CAB unpacking (stored/MSZIP/LZX)
cargo +nightly fuzz run fuzz_lzx          # raw LZX folder decoding
cargo +nightly fuzz run fuzz_stores       # VSS stores, CSE manifest, OROM, FIT
```

Useful flags: `-runs=100000` for a bounded smoke run, `-max_total_time=60`
for one minute, and `cargo +nightly fuzz run <target> <corpus-dir>` to
replay a saved corpus. When a target finds a crash it writes the input
to `fuzz/artifacts/<target>/crash-<hash>`; minimise it with
`cargo +nightly fuzz tmin <target> fuzz/artifacts/<target>/<file>`, then
turn it into a deterministic regression case inside
`tests/crash_safety.rs` (or the owning module's unit tests) before
fixing — the fix is only done when the regression test fails before and
passes after.

The deterministic sweeps in `tests/crash_safety.rs` already cover the
common hostile shapes (every prefix length of structured buffers plus
seeded mutations), so fuzzing is a second net, not the only one.
