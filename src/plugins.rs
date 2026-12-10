//! Plugin system (Sprint P6, safe subset): an internal
//! `FirmwareParser` trait plus external *data-descriptor* plugins —
//! JSON files in the config `plugins/` folder describing a byte
//! signature, a display kind and a hint. Matching descriptors add
//! clearly-labelled marker blobs to the stock scan; they never execute
//! code. Native library loading is deliberately NOT shipped (see
//! docs/PLUGINS.md): it needs a versioned C ABI, signing and a test
//! harness that this run could not make safe, so the loader is
//! documented as EXTERNAL-BLOCKED rather than faked.

use crate::toolkit::Blob;

/// One firmware parser. The built-in blob finder is the reference
/// implementation; future internal parsers plug in the same way.
pub trait FirmwareParser {
    fn name(&self) -> &'static str;
    fn blobs(&self, data: &[u8]) -> Vec<Blob>;
}

/// The built-in static blob finder, behind the trait.
pub struct FindBlobsParser;

impl FirmwareParser for FindBlobsParser {
    fn name(&self) -> &'static str {
        "builtin-find-blobs"
    }

    fn blobs(&self, data: &[u8]) -> Vec<Blob> {
        crate::toolkit::find_blobs(data)
    }
}

pub fn builtin_parsers() -> Vec<Box<dyn FirmwareParser>> {
    vec![Box::new(FindBlobsParser)]
}

/// A data-descriptor plugin: when `signature` occurs in a scanned
/// file, a marker blob of `kind` is listed with the plugin's `hint`.
#[derive(Clone, Debug, PartialEq)]
pub struct DescriptorPlugin {
    pub name: String,
    pub signature: Vec<u8>,
    pub kind: String,
    pub hint: String,
}

/// Parse one descriptor JSON object:
/// `{name, signature_hex | signature_text, kind, hint}`.
/// `signature_hex` is hex bytes (spaces allowed); `signature_text`
/// takes the literal bytes. Kind and signature are required.
pub fn parse_descriptor(text: &str) -> Result<DescriptorPlugin, String> {
    let root = crate::json::parse(text).map_err(|e| format!("descriptor JSON: {e}"))?;
    let get = |k: &str| {
        root.get(k)
            .and_then(crate::json::Json::as_str)
            .unwrap_or("")
    };
    let name = {
        let n = get("name");
        if n.is_empty() {
            "unnamed plugin".to_string()
        } else {
            n.to_string()
        }
    };
    let kind = get("kind");
    if kind.is_empty() {
        return Err(format!("descriptor '{name}' needs a kind"));
    }
    let signature: Vec<u8> = if let Some(hex) = root
        .get("signature_hex")
        .and_then(crate::json::Json::as_str)
    {
        parse_hex_bytes(hex)
            .ok_or_else(|| format!("descriptor '{name}' has invalid signature_hex"))?
    } else if let Some(lit) = root
        .get("signature_text")
        .and_then(crate::json::Json::as_str)
    {
        lit.as_bytes().to_vec()
    } else {
        return Err(format!(
            "descriptor '{name}' needs signature_hex or signature_text"
        ));
    };
    if signature.is_empty() || signature.len() > 64 {
        return Err(format!(
            "descriptor '{name}' signature must be 1..=64 bytes"
        ));
    }
    Ok(DescriptorPlugin {
        name,
        signature,
        kind: kind.to_string(),
        hint: get("hint").to_string(),
    })
}

pub fn parse_hex_bytes(text: &str) -> Option<Vec<u8>> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() || cleaned.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(cleaned.len() / 2);
    let bytes = cleaned.as_bytes();
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

/// Discover descriptor plugins in `dir` (*.json, sorted). Returns the
/// plugins plus human-readable errors for unreadable/invalid files.
pub fn discover(dir: &std::path::Path) -> (Vec<DescriptorPlugin>, Vec<String>) {
    let mut plugins = Vec::new();
    let mut errors = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (plugins, errors);
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect();
    paths.sort();
    for path in paths {
        match std::fs::read_to_string(&path) {
            Ok(text) => match parse_descriptor(&text) {
                Ok(plugin) => plugins.push(plugin),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    (plugins, errors)
}

/// Load descriptor plugins from `<config>/plugins/`.
pub fn load_from_config() -> (Vec<DescriptorPlugin>, Vec<String>) {
    match crate::ui_kit::config_dir() {
        Some(dir) => discover(&dir.join("plugins")),
        None => (Vec::new(), Vec::new()),
    }
}

fn find_all(data: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || data.len() < needle.len() {
        return out;
    }
    for i in 0..=data.len() - needle.len() {
        if &data[i..i + needle.len()] == needle {
            out.push(i);
        }
    }
    out
}

/// Merge descriptor-marker blobs into a blob list (deduped by
/// offset+kind, sorted by offset, built-in order kept for ties).
pub fn merge_descriptor_blobs(data: &[u8], blobs: &mut Vec<Blob>, plugins: &[DescriptorPlugin]) {
    for plugin in plugins {
        for at in find_all(data, &plugin.signature) {
            let blob = Blob {
                offset: at,
                len: plugin.signature.len(),
                kind: plugin.kind.clone(),
                detail: format!(
                    "Plugin descriptor '{}' marker{}{}",
                    plugin.name,
                    if plugin.hint.is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", plugin.hint)
                    },
                    " (signature match only; nothing was executed)"
                ),
            };
            if !blobs
                .iter()
                .any(|b| b.offset == blob.offset && b.kind == blob.kind)
            {
                blobs.push(blob);
            }
        }
    }
    blobs.sort_by_key(|b| b.offset);
}

/// Built-in blob scan plus descriptor markers — the one entry point
/// the GUI and CLI stock scans share.
pub fn with_descriptors(data: &[u8], plugins: &[DescriptorPlugin]) -> Vec<Blob> {
    let mut blobs = crate::toolkit::find_blobs(data);
    merge_descriptor_blobs(data, &mut blobs, plugins);
    blobs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_parses_hex_and_text_signatures() {
        let p = parse_descriptor(
            r#"{"name":"t","signature_hex":"DE AD be ef","kind":"Vendor X blob","hint":"check offset"}"#,
        )
        .expect("hex descriptor");
        assert_eq!(p.signature, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(p.kind, "Vendor X blob");
        let p2 = parse_descriptor(r#"{"signature_text":"$FOO$","kind":"Foo"}"#).expect("text");
        assert_eq!(p2.signature, b"$FOO$".to_vec());
        assert!(parse_descriptor(r#"{"signature_text":"x"}"#).is_err());
        assert!(parse_descriptor(r#"{"kind":"x"}"#).is_err());
        assert!(parse_descriptor(r#"{"signature_hex":"zz","kind":"x"}"#).is_err());
        assert!(parse_descriptor("not json").is_err());
    }

    #[test]
    fn merge_adds_markers_sorted_and_deduped() {
        let plugin = DescriptorPlugin {
            name: "t".into(),
            signature: b"$FOO$".to_vec(),
            kind: "Foo marker".into(),
            hint: "demo".into(),
        };
        let data = b"..$FOO$....$FOO$..";
        let mut blobs = Vec::new();
        merge_descriptor_blobs(data, &mut blobs, std::slice::from_ref(&plugin));
        assert_eq!(blobs.len(), 2);
        assert_eq!(blobs[0].offset, 2);
        assert_eq!(blobs[1].offset, 11);
        assert!(blobs[0].detail.contains("nothing was executed"));
        // Merging again does not duplicate.
        merge_descriptor_blobs(data, &mut blobs, std::slice::from_ref(&plugin));
        assert_eq!(blobs.len(), 2);
    }

    #[test]
    fn builtin_parser_matches_find_blobs() {
        let data = b"MSCF....";
        let via_trait = FindBlobsParser.blobs(data);
        let direct = crate::toolkit::find_blobs(data);
        assert_eq!(via_trait.len(), direct.len());
        assert_eq!(FindBlobsParser.name(), "builtin-find-blobs");
    }
}
