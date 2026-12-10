//! Command-line mode (Sprint N1): the same binary, parsed before any
//! GUI initialisation. With no arguments the GUI runs exactly as before.
//!
//! Exit codes: 0 = ok, 2 = usage error, 3 = input error.
//!
//! `--json` schemas (stable):
//! - analyze: `{file,size,sha256,platform,vendor,family,version,
//!   bios_vendor,me_version,descriptor,protections:[],regions:
//!   [{index,name,start,end,size}],volumes:[{offset,size,files,
//!   checksum_ok}],microcodes,warnings:[]}` (nullable fields are null)
//! - compare: `{a:{file,size,sha256},b:{file,size,sha256},identical,
//!   changed_bytes,blocks,total_blocks}`
//! - stock: `[{index,kind,offset,size,detail}]`
//! - check-updates: `{status:"offline"|"current"|"newer"|"error",...}`

use crate::firmware::{self, FirmwareImage};
use crate::json::Json;
use crate::report::ReportKind;
use std::path::Path;

pub const HELP_TEXT: &str = "\
BCF — BIOS Creator and Fixer (open-source firmware inspector)

Usage:
  bcf                                    Open the graphical app
  bcf analyze <file> [--json] [--report <out.md|out.html>] [--html]
  bcf compare <a> <b> [--json] [--report <out.md|out.html>] [--html]
  bcf extract <file> --region <name|index> <out>
  bcf extract <file> --blob <index> <out>
  bcf stock <package> [--list] [--extract <index> <out>]
  bcf check-updates [--json]
  bcf --help | --version

Exit codes: 0 ok, 2 usage error, 3 input error.
With no arguments the GUI starts. Online features respect the same
Settings toggles as the GUI (off by default: zero network calls).
";

#[derive(Clone, Debug, PartialEq)]
pub enum CliCmd {
    Analyze {
        file: String,
        json: bool,
        report: Option<String>,
        html: bool,
    },
    Compare {
        a: String,
        b: String,
        json: bool,
        report: Option<String>,
        html: bool,
    },
    Extract {
        file: String,
        region: Option<String>,
        blob: Option<usize>,
        out: String,
    },
    Stock {
        package: String,
        list: bool,
        extract: Option<(usize, String)>,
    },
    CheckUpdates {
        json: bool,
    },
    Help,
    Version,
}

fn usage_err(msg: impl Into<String>) -> String {
    msg.into()
}

/// Parse command-line arguments (excluding the program name). Pure.
pub fn parse_args(args: &[String]) -> Result<CliCmd, String> {
    let Some(first) = args.first() else {
        return Err("no command given".to_string());
    };
    match first.as_str() {
        "--help" | "-h" | "help" => Ok(CliCmd::Help),
        "--version" | "-V" | "version" => Ok(CliCmd::Version),
        "analyze" => {
            let (mut file, mut json, mut report, mut html) =
                (None::<String>, false, None::<String>, false);
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--json" => json = true,
                    "--html" => html = true,
                    "--report" => {
                        i += 1;
                        report = Some(
                            args.get(i)
                                .cloned()
                                .ok_or_else(|| usage_err("--report needs a path"))?,
                        );
                    }
                    other if other.starts_with('-') => {
                        return Err(usage_err(format!("unknown option '{other}' for analyze")));
                    }
                    other => {
                        if file.is_some() {
                            return Err(usage_err("analyze takes exactly one file"));
                        }
                        file = Some(other.to_string());
                    }
                }
                i += 1;
            }
            Ok(CliCmd::Analyze {
                file: file.ok_or_else(|| usage_err("analyze needs a file"))?,
                json,
                report,
                html,
            })
        }
        "compare" => {
            let (mut files, mut json, mut report, mut html) =
                (Vec::new(), false, None::<String>, false);
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--json" => json = true,
                    "--html" => html = true,
                    "--report" => {
                        i += 1;
                        report = Some(
                            args.get(i)
                                .cloned()
                                .ok_or_else(|| usage_err("--report needs a path"))?,
                        );
                    }
                    other if other.starts_with('-') => {
                        return Err(usage_err(format!("unknown option '{other}' for compare")));
                    }
                    other => files.push(other.to_string()),
                }
                i += 1;
            }
            if files.len() != 2 {
                return Err(usage_err("compare needs exactly two files"));
            }
            Ok(CliCmd::Compare {
                a: files[0].clone(),
                b: files[1].clone(),
                json,
                report,
                html,
            })
        }
        "extract" => {
            let (mut file, mut region, mut blob, mut out) = (
                None::<String>,
                None::<String>,
                None::<usize>,
                None::<String>,
            );
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--region" => {
                        i += 1;
                        region = Some(
                            args.get(i)
                                .cloned()
                                .ok_or_else(|| usage_err("--region needs a name or index"))?,
                        );
                    }
                    "--blob" => {
                        i += 1;
                        let text = args
                            .get(i)
                            .cloned()
                            .ok_or_else(|| usage_err("--blob needs an index"))?;
                        blob = Some(
                            text.parse::<usize>()
                                .map_err(|_| usage_err("--blob index must be a number"))?,
                        );
                    }
                    other if other.starts_with('-') => {
                        return Err(usage_err(format!("unknown option '{other}' for extract")));
                    }
                    other => {
                        if file.is_none() {
                            file = Some(other.to_string());
                        } else if out.is_none() {
                            out = Some(other.to_string());
                        } else {
                            return Err(usage_err("extract takes a file and one output path"));
                        }
                    }
                }
                i += 1;
            }
            if region.is_some() == blob.is_some() {
                return Err(usage_err("extract needs exactly one of --region or --blob"));
            }
            Ok(CliCmd::Extract {
                file: file.ok_or_else(|| usage_err("extract needs a file"))?,
                region,
                blob,
                out: out.ok_or_else(|| usage_err("extract needs an output path"))?,
            })
        }
        "stock" => {
            let (mut package, mut list, mut extract) =
                (None::<String>, false, None::<(usize, String)>);
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--list" => list = true,
                    "--extract" => {
                        i += 1;
                        let index_text = args
                            .get(i)
                            .cloned()
                            .ok_or_else(|| usage_err("--extract needs an index"))?;
                        i += 1;
                        let out = args
                            .get(i)
                            .cloned()
                            .ok_or_else(|| usage_err("--extract needs an output path"))?;
                        let index = index_text
                            .parse::<usize>()
                            .map_err(|_| usage_err("--extract index must be a number"))?;
                        extract = Some((index, out));
                    }
                    other if other.starts_with('-') => {
                        return Err(usage_err(format!("unknown option '{other}' for stock")));
                    }
                    other => {
                        if package.is_some() {
                            return Err(usage_err("stock takes exactly one package"));
                        }
                        package = Some(other.to_string());
                    }
                }
                i += 1;
            }
            Ok(CliCmd::Stock {
                package: package.ok_or_else(|| usage_err("stock needs a package file"))?,
                list,
                extract,
            })
        }
        "check-updates" => {
            let mut json = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--json" => json = true,
                    other => {
                        return Err(usage_err(format!(
                            "unknown option '{other}' for check-updates"
                        )))
                    }
                }
            }
            Ok(CliCmd::CheckUpdates { json })
        }
        other => Err(usage_err(format!("unknown command '{other}'"))),
    }
}

// ---------------------------------------------------------------------------
// JSON builders (stable schemas, unit-tested)
// ---------------------------------------------------------------------------

fn opt_text(value: &Option<String>) -> Json {
    match value {
        Some(v) => Json::text(v.clone()),
        None => Json::null(),
    }
}

pub fn analyze_json(img: &FirmwareImage) -> Json {
    Json::obj(vec![
        ("file".into(), Json::text(img.display_name())),
        ("size".into(), Json::uint(img.size() as u64)),
        ("sha256".into(), Json::text(img.checksums.sha256_hex())),
        ("platform".into(), Json::text(img.platform.label())),
        ("vendor".into(), opt_text(&img.vendor)),
        ("family".into(), opt_text(&img.family)),
        ("version".into(), opt_text(&img.version)),
        ("bios_vendor".into(), opt_text(&img.bios_vendor)),
        ("me_version".into(), opt_text(&img.me_version)),
        ("descriptor".into(), Json::bool(img.descriptor.is_some())),
        (
            "protections".into(),
            Json::arr(
                img.protections
                    .iter()
                    .map(|p| Json::text(p.clone()))
                    .collect(),
            ),
        ),
        (
            "regions".into(),
            Json::arr(
                img.regions
                    .iter()
                    .map(|r| {
                        Json::obj(vec![
                            ("index".into(), Json::uint(r.index as u64)),
                            ("name".into(), Json::text(r.name.clone())),
                            ("start".into(), Json::uint(r.start as u64)),
                            ("end".into(), Json::uint(r.end as u64)),
                            ("size".into(), Json::uint(r.size() as u64)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "volumes".into(),
            Json::arr(
                img.volumes
                    .iter()
                    .map(|v| {
                        Json::obj(vec![
                            ("offset".into(), Json::uint(v.offset as u64)),
                            ("size".into(), Json::uint(v.size as u64)),
                            ("files".into(), Json::uint(v.files.len() as u64)),
                            ("checksum_ok".into(), Json::bool(v.checksum_ok)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("microcodes".into(), Json::uint(img.microcodes.len() as u64)),
        (
            "warnings".into(),
            Json::arr(img.warnings.iter().map(|w| Json::text(w.clone())).collect()),
        ),
    ])
}

pub fn compare_json(a: &FirmwareImage, b: &FirmwareImage, diff: &firmware::DiffResult) -> Json {
    let side = |img: &FirmwareImage| {
        Json::obj(vec![
            ("file".into(), Json::text(img.display_name())),
            ("size".into(), Json::uint(img.size() as u64)),
            ("sha256".into(), Json::text(img.checksums.sha256_hex())),
        ])
    };
    Json::obj(vec![
        ("a".into(), side(a)),
        ("b".into(), side(b)),
        ("identical".into(), Json::bool(diff.changed == 0)),
        ("changed_bytes".into(), Json::uint(diff.changed as u64)),
        ("blocks".into(), Json::uint(diff.blocks.len() as u64)),
        ("total_blocks".into(), Json::uint(diff.total_blocks as u64)),
    ])
}

pub fn stock_json(blobs: &[crate::toolkit::Blob]) -> Json {
    Json::arr(
        blobs
            .iter()
            .enumerate()
            .map(|(index, blob)| {
                Json::obj(vec![
                    ("index".into(), Json::uint(index as u64)),
                    ("kind".into(), Json::text(blob.kind.clone())),
                    ("offset".into(), Json::uint(blob.offset as u64)),
                    ("size".into(), Json::uint(blob.len as u64)),
                    ("detail".into(), Json::text(blob.detail.clone())),
                ])
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

const EXIT_OK: i32 = 0;
const EXIT_INPUT: i32 = 3;

fn read_input(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("could not read '{path}': {e}"))
}

fn write_output(path: &str, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("could not write '{path}': {e}"))
}

fn analyze_text(img: &FirmwareImage) -> String {
    format!(
        "{} — {} bytes\nDetected: {}\nSHA-256: {}\nRegions: {}  Volumes: {}  Files: {}\nWarnings: {}",
        img.display_name(),
        img.size(),
        img.platform.label(),
        img.checksums.sha256_hex(),
        img.regions.len(),
        img.volumes.len(),
        img.file_count(),
        img.warnings.len()
    )
}

/// Run one parsed command. Prints to stdout/stderr; returns the exit code.
pub fn run(cmd: &CliCmd) -> i32 {
    match cmd {
        CliCmd::Help => {
            print!("{HELP_TEXT}");
            EXIT_OK
        }
        CliCmd::Version => {
            println!("bcf {}", env!("CARGO_PKG_VERSION"));
            EXIT_OK
        }
        CliCmd::Analyze {
            file,
            json,
            report,
            html,
        } => {
            let data = match read_input(file) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
            };
            let img = firmware::analyze(Path::new(file), data);
            if let Some(report_path) = report {
                let kind = if *html {
                    ReportKind::Html
                } else {
                    ReportKind::from_extension(Path::new(report_path))
                };
                let text = crate::report::image_report_kind(&img, kind);
                if let Err(e) = write_output(report_path, text.as_bytes()) {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
                println!("Report written to {report_path}");
            }
            if *json {
                println!("{}", crate::json::stringify(&analyze_json(&img), false));
            } else if report.is_none() {
                println!("{}", analyze_text(&img));
            }
            EXIT_OK
        }
        CliCmd::Compare {
            a,
            b,
            json,
            report,
            html,
        } => {
            let (data_a, data_b) = match (read_input(a), read_input(b)) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(e), _) | (_, Err(e)) => {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
            };
            // Diff first, from the borrowed slices, so neither buffer
            // needs a full-image clone just to analyse it (Sprint O3).
            let diff = firmware::compare(&data_a, &data_b);
            let img_a = firmware::analyze(Path::new(a), data_a);
            let img_b = firmware::analyze(Path::new(b), data_b);
            if let Some(report_path) = report {
                let kind = if *html {
                    ReportKind::Html
                } else {
                    ReportKind::from_extension(Path::new(report_path))
                };
                let text = crate::report::diff_report_kind(&img_a, &img_b, &diff, kind);
                if let Err(e) = write_output(report_path, text.as_bytes()) {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
                println!("Report written to {report_path}");
            }
            if *json {
                println!(
                    "{}",
                    crate::json::stringify(&compare_json(&img_a, &img_b, &diff), false)
                );
            } else if report.is_none() {
                if diff.changed == 0 {
                    println!("The two files are identical.");
                } else {
                    println!(
                        "{} bytes differ across {} block(s).",
                        diff.changed, diff.total_blocks
                    );
                }
            }
            EXIT_OK
        }
        CliCmd::Extract {
            file,
            region,
            blob,
            out,
        } => {
            let data = match read_input(file) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
            };
            let extracted: Option<Vec<u8>> = if let Some(name) = region {
                crate::session::extract_region_by_name(Path::new(file), &data, name)
                    .map(|(_, bytes)| bytes)
            } else if let Some(index) = blob {
                let blobs = crate::toolkit::find_blobs(&data);
                blobs
                    .get(*index)
                    .map(|b| crate::toolkit::extract_blob(&data, b))
            } else {
                None
            };
            match extracted {
                Some(bytes) => match write_output(out, &bytes) {
                    Ok(()) => {
                        println!("Wrote {} bytes to {out}", bytes.len());
                        EXIT_OK
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        EXIT_INPUT
                    }
                },
                None => {
                    eprintln!("nothing matched that region/blob in '{file}'");
                    EXIT_INPUT
                }
            }
        }
        CliCmd::Stock {
            package,
            list,
            extract,
        } => {
            let data = match read_input(package) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{e}");
                    return EXIT_INPUT;
                }
            };
            let blobs = crate::toolkit::find_blobs(&data);
            if let Some((index, out)) = extract {
                match blobs.get(*index) {
                    Some(blob) => {
                        let bytes = crate::toolkit::extract_blob(&data, blob);
                        match write_output(out, &bytes) {
                            Ok(()) => {
                                println!("Wrote {} bytes to {out}", bytes.len());
                                EXIT_OK
                            }
                            Err(e) => {
                                eprintln!("{e}");
                                EXIT_INPUT
                            }
                        }
                    }
                    None => {
                        eprintln!("blob index {index} is out of range ({} found)", blobs.len());
                        EXIT_INPUT
                    }
                }
            } else {
                // --list or bare `stock` both print the candidate list.
                let _ = list;
                if blobs.is_empty() {
                    println!("No firmware candidates found in '{package}'.");
                } else {
                    for (i, blob) in blobs.iter().enumerate() {
                        println!(
                            "{i}: {} at 0x{:X} ({} bytes) — {}",
                            blob.kind, blob.offset, blob.len, blob.detail
                        );
                    }
                }
                EXIT_OK
            }
        }
        CliCmd::CheckUpdates { json } => {
            let online = crate::online::load_online_settings().enabled();
            let (code, text) = check_updates(online, *json);
            if *json || code == EXIT_OK {
                println!("{text}");
            } else {
                eprintln!("{text}");
            }
            code
        }
    }
}

/// The update check behind `check-updates`, split out so the offline
/// behaviour is testable without any network. Returns (exit code, text);
/// with `json` the text is a JSON document.
pub fn check_updates(online_enabled: bool, json: bool) -> (i32, String) {
    if !online_enabled {
        let message = "Online features are off in Settings, so BCF made no network calls. Turn them on in the app to check for updates.";
        if json {
            return (
                EXIT_OK,
                crate::json::stringify(
                    &Json::obj(vec![
                        ("status".into(), Json::text("offline")),
                        ("message".into(), Json::text(message)),
                    ]),
                    false,
                ),
            );
        }
        return (EXIT_OK, message.to_string());
    }
    match crate::updater::fetch_latest_release() {
        Ok(release) => {
            let current = env!("CARGO_PKG_VERSION");
            if crate::updater::is_newer_than(&release.tag, current) {
                let message = format!(
                    "BCF {} is available (you have {}).",
                    crate::updater::display_version(&release.tag),
                    current
                );
                if json {
                    (
                        EXIT_OK,
                        crate::json::stringify(
                            &Json::obj(vec![
                                ("status".into(), Json::text("newer")),
                                ("latest".into(), Json::text(release.tag.clone())),
                                ("current".into(), Json::text(current)),
                                ("url".into(), Json::text(release.html_url.clone())),
                            ]),
                            false,
                        ),
                    )
                } else {
                    (EXIT_OK, message)
                }
            } else {
                let message = format!("BCF {current} is the latest version.");
                if json {
                    (
                        EXIT_OK,
                        crate::json::stringify(
                            &Json::obj(vec![
                                ("status".into(), Json::text("current")),
                                ("current".into(), Json::text(current)),
                            ]),
                            false,
                        ),
                    )
                } else {
                    (EXIT_OK, message)
                }
            }
        }
        Err(e) => {
            if json {
                (
                    EXIT_INPUT,
                    crate::json::stringify(
                        &Json::obj(vec![
                            ("status".into(), Json::text("error")),
                            ("message".into(), Json::text(e)),
                        ]),
                        false,
                    ),
                )
            } else {
                (EXIT_INPUT, format!("update check failed: {e}"))
            }
        }
    }
}

/// Entry point used by `main()` when arguments are present. Returns the
/// process exit code; the caller exits with it without starting the GUI.
pub fn main_from_args(args: &[String]) -> i32 {
    match parse_args(args) {
        Ok(CliCmd::Help) => {
            print!("{HELP_TEXT}");
            0
        }
        Ok(cmd) => run(&cmd),
        Err(message) => {
            eprintln!("bcf: {message}");
            eprintln!("Run 'bcf --help' for usage.");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(parse_args(&args(&["--help"])).unwrap(), CliCmd::Help);
        assert_eq!(parse_args(&args(&["--version"])).unwrap(), CliCmd::Version);
        assert_eq!(
            parse_args(&args(&["analyze", "a.bin", "--json"])).unwrap(),
            CliCmd::Analyze {
                file: "a.bin".into(),
                json: true,
                report: None,
                html: false
            }
        );
        assert_eq!(
            parse_args(&args(&[
                "compare", "a.bin", "b.bin", "--report", "r.html", "--html"
            ]))
            .unwrap(),
            CliCmd::Compare {
                a: "a.bin".into(),
                b: "b.bin".into(),
                json: false,
                report: Some("r.html".into()),
                html: true
            }
        );
        assert_eq!(
            parse_args(&args(&["extract", "a.bin", "--region", "BIOS", "out.bin"])).unwrap(),
            CliCmd::Extract {
                file: "a.bin".into(),
                region: Some("BIOS".into()),
                blob: None,
                out: "out.bin".into()
            }
        );
        assert_eq!(
            parse_args(&args(&["stock", "pkg.exe", "--extract", "2", "out.bin"])).unwrap(),
            CliCmd::Stock {
                package: "pkg.exe".into(),
                list: false,
                extract: Some((2, "out.bin".into()))
            }
        );
        assert_eq!(
            parse_args(&args(&["check-updates", "--json"])).unwrap(),
            CliCmd::CheckUpdates { json: true }
        );
    }

    #[test]
    fn rejects_usage_errors() {
        for bad in [
            &["bogus"][..],
            &["analyze"][..],
            &["compare", "only.bin"][..],
            &["extract", "a.bin", "out.bin"][..],
            &["extract", "a.bin", "--region", "BIOS"][..],
            &["extract", "a.bin", "--blob", "x", "out.bin"][..],
            &["stock"][..],
            &["analyze", "a.bin", "--nope"][..],
            &["check-updates", "extra"][..],
        ] {
            assert!(parse_args(&args(bad)).is_err(), "must reject {bad:?}");
        }
    }

    #[test]
    fn analyze_json_has_the_documented_shape() {
        let img = firmware::analyze(Path::new("t.bin"), vec![0xFFu8; 2048]);
        let v = analyze_json(&img);
        assert_eq!(v.get("file").and_then(Json::as_str), Some("t.bin"));
        assert_eq!(v.get("size").and_then(Json::as_u64), Some(2048));
        assert_eq!(
            v.get("sha256").and_then(Json::as_str).map(str::len),
            Some(64)
        );
        assert!(v.get("regions").and_then(Json::as_arr).is_some());
        assert!(v.get("warnings").and_then(Json::as_arr).is_some());
        // The whole document must serialize and re-parse.
        let text = crate::json::stringify(&v, false);
        assert!(crate::json::parse(&text).is_ok());
    }

    #[test]
    fn compare_json_reports_identical() {
        let a = firmware::analyze(Path::new("a.bin"), vec![1u8; 128]);
        let b = firmware::analyze(Path::new("b.bin"), vec![1u8; 128]);
        let diff = firmware::compare(&a.data, &b.data);
        let v = compare_json(&a, &b, &diff);
        assert_eq!(v.get("identical").and_then(Json::as_bool), Some(true));
        assert_eq!(v.get("changed_bytes").and_then(Json::as_u64), Some(0));
    }

    #[test]
    fn check_updates_offline_makes_no_network_call() {
        let (code, text) = check_updates(false, true);
        assert_eq!(code, 0);
        let v = crate::json::parse(&text).unwrap();
        assert_eq!(v.get("status").and_then(Json::as_str), Some("offline"));
        let (code, text) = check_updates(false, false);
        assert_eq!(code, 0);
        assert!(text.contains("no network calls"));
    }

    #[test]
    fn help_text_documents_every_command() {
        for word in [
            "analyze",
            "compare",
            "extract",
            "stock",
            "check-updates",
            "--json",
        ] {
            assert!(HELP_TEXT.contains(word), "help must mention {word}");
        }
    }
}
