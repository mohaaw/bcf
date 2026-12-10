//! BCF library surface: the parsers and pure helpers behind the GUI
//! binary in `src/main.rs`. The binary re-uses these exact modules, and
//! the fuzz targets / integration tests drive the library directly.

pub mod apple;
pub mod chips;
pub mod cli;
pub mod cse;
pub mod devices;
pub mod edit;
pub mod firmware;
pub mod fit;
pub mod i18n;
pub mod json;
pub mod knowledge;
pub mod lzx;
pub mod online;
pub mod orom;
pub mod pfat;
pub mod plugins;
pub mod protect;
pub mod repair;
pub mod report;
pub mod session;
pub mod smbios;
pub mod toolkit;
pub mod ui_kit;
pub mod updater;
pub mod vss;
