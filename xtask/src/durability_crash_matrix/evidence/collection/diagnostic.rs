//! This module owns diagnostic-only transport when a run cannot be accepted.

use super::super::super::production_protocol::{fixture::GoldenFixture, retention::preparation};
use super::{Error, create, digest, document, encode, fs, io_error, public_files, read, refuse};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(in crate::durability_crash_matrix) fn failure(root: &Path) -> Result<(), Error> {
    let log = read(&root.join("launcher.log"), 1_048_576)?;
    let exit = read(&root.join("exit"), 16)?;
    let code = std::str::from_utf8(&exit)
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .ok_or_else(|| refuse("missing launcher status"))?;
    let output = root.join("attempt");
    let mut files = BTreeMap::new();
    if fs::symlink_metadata(&output).is_ok_and(|meta| meta.is_dir()) {
        for name in ["index.json", "plan.json", "environment.json"] {
            if let Ok(bytes) = read(&output.join(name), 524_288) {
                files.insert(name.to_owned(), record(&bytes));
            }
        }
        for directory in ["cases", "artifacts"] {
            salvage(&output, directory, &mut files)?;
        }
    }
    let packet = json!({"schema":"keep.campaign-diagnostic/1","launcher_exit":code,
        "retained_log_blake3":digest(&log),"retained_log_bytes":log.len(),"files":files});
    create(&root.join("failure.json"), &encode(&packet)?)
}

fn record(bytes: &[u8]) -> Value {
    document(bytes)
        .ok()
        .filter(public_files::permitted)
        .unwrap_or_else(|| redacted(bytes))
}

fn redacted(bytes: &[u8]) -> Value {
    json!({"redacted_digest":digest(bytes),"length":bytes.len()})
}

fn salvage(
    output: &Path,
    directory: &str,
    files: &mut BTreeMap<String, Value>,
) -> Result<(), Error> {
    let path = output.join(directory);
    if !fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) {
        return Ok(());
    }
    let root = GoldenFixture::retention_root()?;
    let prepared = preparation(root.bytes())?;
    let publication = prepared
        .publication()
        .ok_or_else(|| refuse("missing retention fixture"))?;
    let fixture = [
        root.bytes(),
        publication.manifest().encoded(),
        publication.head().encoded().as_ref(),
    ];
    for entry in fs::read_dir(path).map_err(io_error)?.take(2048) {
        let Ok(entry) = entry else { continue };
        let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let name = format!("{directory}/{file}");
        if !public_files::valid_name(&name)
            || !public_files::permitted(&Value::String(name.clone()))
        {
            continue;
        }
        let Ok(bytes) = read(&entry.path(), 65_536) else {
            continue;
        };
        let value = if entry.path().extension().is_some_and(|ext| ext == "json") {
            record(&bytes)
        } else {
            public_files::public_bytes(&name, &bytes, &fixture).unwrap_or_else(|_| redacted(&bytes))
        };
        files.insert(name, value);
    }
    Ok(())
}
