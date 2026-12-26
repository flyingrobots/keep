//! This module owns the transport allowlist for the single public fixture.

use super::super::super::{
    child,
    production_protocol::{fixture::GoldenFixture, retention::preparation},
};
use super::{Error, cases, digest, document, io_error, key, read, refuse};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

fn stored_name(text: &str) -> bool {
    fn hash(name: &str) -> bool {
        name.len() == 64 && name.bytes().all(|c| c.is_ascii_hexdigit())
    }
    let file = if let Some(tail) = text.strip_prefix("retention/roots/") {
        let Some((namespace, leaf)) = tail.split_once('/') else {
            return false;
        };
        if !hash(namespace) {
            return false;
        }
        leaf.strip_suffix(".root")
    } else if let Some(tail) = text.strip_prefix("retention/manifests/") {
        tail.strip_suffix(".manifest")
    } else {
        return matches!(
            text,
            "retention/HEAD"
                | "retention/root.next"
                | "retention/manifest.next"
                | "retention/head.next"
        );
    };
    file.and_then(|leaf| leaf.strip_prefix("0000000000000001-"))
        .is_some_and(hash)
}

pub(super) fn checked(output: &Path, manifest: &Value) -> Result<BTreeMap<String, Value>, Error> {
    let list = manifest
        .get("files")
        .and_then(Value::as_array)
        .filter(|l| l.len() <= 2048)
        .ok_or_else(|| refuse("invalid retention manifest"))?;
    verify_tree(output, list.len())?;
    let mut result = BTreeMap::new();
    let root = GoldenFixture::retention_root()?;
    let prepared = preparation(root.bytes())?;
    let publication = prepared
        .publication()
        .ok_or_else(|| refuse("missing retention publication"))?;
    let fixture = [
        root.bytes(),
        publication.manifest().encoded(),
        publication.head().encoded().as_ref(),
    ];
    for entry in list {
        let name = entry
            .get("path")
            .and_then(Value::as_str)
            .filter(|s| valid_name(s))
            .ok_or_else(|| refuse("invalid retention name"))?;
        let bytes = read(&output.join(name), 65_536)?;
        if entry != &json!({"path":name,"length":bytes.len(),"blake3":digest(&bytes)}) {
            return Err(refuse("retention file does not match index"));
        }
        let payload = if Path::new(name).extension().is_some_and(|ext| ext == "json") {
            document(&bytes)?
        } else {
            public_bytes(name, &bytes, &fixture)?
        };
        if result.insert(name.to_owned(), payload).is_some() {
            return Err(refuse("duplicate retention file"));
        }
    }
    if !result.contains_key("plan.json") || !result.contains_key("environment.json") {
        return Err(refuse("missing metadata"));
    }
    Ok(result)
}

pub(super) fn valid_name(name: &str) -> bool {
    if matches!(name, "plan.json" | "environment.json") {
        return true;
    }
    let Some(("cases" | "artifacts", file)) = name.split_once('/') else {
        return false;
    };
    file.starts_with("KEEP-CRASH-")
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
}

pub(super) fn public_bytes(name: &str, bytes: &[u8], fixture: &[&[u8]]) -> Result<Value, Error> {
    let permitted = if Path::new(name).extension().is_some_and(|ext| ext == "txt") {
        cases().any(|case| {
            name.starts_with(&format!("artifacts/{}-", key(case))) && bytes == child::marker(case)
        })
    } else {
        Path::new(name).extension().is_some_and(|ext| ext == "bin")
            && fixture
                .iter()
                .any(|source| *source == bytes || source.get(..100) == Some(bytes))
    };
    if !permitted {
        return Err(refuse("unrecognized retention payload"));
    }
    let mut hex = String::new();
    for byte in bytes {
        write!(hex, "{byte:02x}").map_err(|_| refuse("cannot encode retention payload"))?;
    }
    Ok(Value::String(hex))
}

pub(super) fn permitted(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields
            .iter()
            .all(|(name, member)| token(name) && permitted(member)),
        Value::Array(items) => items.iter().all(permitted),
        Value::String(text) => token(text),
        _ => true,
    }
}

fn token(text: &str) -> bool {
    if text.len() > 192
        || text.contains("..")
        || text.contains("//")
        || !text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
    {
        return false;
    }
    let schema = text.starts_with("keep.") && text.ends_with("/1");
    if text.contains('/') && !valid_name(text) && !stored_name(text) && !schema {
        return false;
    }
    ![
        "ghp_",
        "ghs_",
        "github_pat_",
        "AKIA",
        "sk-",
        "xoxb-",
        "PRIVATE",
    ]
    .iter()
    .any(|prefix| text.contains(prefix))
}

fn verify_tree(output: &Path, count: usize) -> Result<(), Error> {
    let mut files: usize = 0;
    for directory in ["", "cases", "artifacts"] {
        let path = output.join(directory);
        if !fs::symlink_metadata(&path).map_err(io_error)?.is_dir() {
            return Err(refuse("unexpected retention directory"));
        }
        for entry in fs::read_dir(path).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            if directory.is_empty()
                && matches!(
                    entry.file_name().to_str(),
                    Some("cases" | "artifacts" | "index.json")
                )
            {
                continue;
            }
            files = files.saturating_add(1);
            if files > count || !entry.file_type().map_err(io_error)?.is_file() {
                return Err(refuse("unexpected retention entry"));
            }
        }
    }
    if files != count {
        return Err(refuse("missing retention entry"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_material_is_refused_even_in_nested_records() {
        for value in [
            "/home/runner",
            "../data",
            "github_pat_example",
            "multiple words",
            "https://example.org",
        ] {
            assert!(!permitted(&json!({"nested":[value]})));
        }
        super::super::super::assert_refusal(
            public_bytes("unexpected.bin", b"data", &[b"fixture"]),
            "unrecognized retention payload",
        );
    }
}
