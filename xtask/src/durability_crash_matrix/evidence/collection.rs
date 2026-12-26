//! This module owns bounded, path-free transport of a completed CI run.

mod diagnostic;
pub(in crate::durability_crash_matrix) use diagnostic::failure;
mod launcher;
mod public_files;

use super::{Error, cases, create, digest, encode, io_error, key};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
};

fn refuse(reason: &'static str) -> Error {
    io_error(io::Error::other(reason))
}

fn read(path: &Path, maximum: u64) -> Result<Vec<u8>, Error> {
    let file = open_file(path)?;
    let info = file.metadata().map_err(io_error)?;
    if !info.is_file() || info.len() > maximum {
        return Err(refuse("invalid retention file size or type"));
    }
    let mut bytes = Vec::new();
    file.take(maximum.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if u64::try_from(bytes.len()) != Ok(info.len()) {
        return Err(refuse("incomplete retention file"));
    }
    Ok(bytes)
}

fn document(bytes: &[u8]) -> Result<Value, Error> {
    let value = serde_json::from_slice(bytes).map_err(|_| refuse("invalid retention JSON"))?;
    if encode(&value)? != bytes {
        return Err(refuse("noncanonical retention JSON"));
    }
    Ok(value)
}

pub(in crate::durability_crash_matrix) fn collect(root: &Path) -> Result<(), Error> {
    let report = read(&root.join("launcher.log"), 1_048_576)?;
    if read(&root.join("exit"), 16)? != b"0\n" {
        return Err(refuse("outer launcher did not exit zero"));
    }
    let output = root.join("attempt");
    let plan = read(&root.join("trusted.json"), 65_536)?;
    if read(&output.join("plan.json"), 65_536)? != plan {
        return Err(refuse("plan changed during campaign"));
    }
    let environment = document(&read(&output.join("environment.json"), 65_536)?)?;
    let mount = environment
        .get("mount_id")
        .and_then(Value::as_str)
        .ok_or_else(|| refuse("missing mount ID"))?;
    let observed = launcher::observe(&report, mount)?;
    let index = read(&output.join("index.json"), 524_288)?;
    let manifest = document(&index)?;
    let files = public_files::checked(&output, &manifest)?;
    if files.get("plan.json") != Some(&document(&plan)?)
        || files.get("environment.json") != Some(&environment)
    {
        return Err(refuse("metadata changed during collection"));
    }
    let run = manifest
        .get("run")
        .and_then(Value::as_str)
        .ok_or_else(|| refuse("missing run ID"))?;
    let plan_digest = digest(&plan);
    check_cases(&files, run, &plan_digest)?;
    let packet = json!({"schema":"keep.campaign/1","run":run,"index_blake3":digest(&index),"plan_blake3":plan_digest,
        "launcher_blake3":digest(&report),"launcher":observed,"index":manifest,"files":files});
    if !public_files::permitted(&manifest)
        || files.iter().any(|(name, value)| {
            Path::new(name).extension().is_some_and(|ext| ext == "json")
                && !public_files::permitted(value)
        })
    {
        return Err(refuse("unexpected text in retention evidence"));
    }
    create(&root.join("packet.json"), &encode(&packet)?)
}

fn open_file(path: &Path) -> Result<fs::File, Error> {
    use rustix::fs::{Mode, OFlags, open};
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    open(path, flags, Mode::empty())
        .map(fs::File::from)
        .map_err(|source| io_error(source.into()))
}

fn check_cases(files: &BTreeMap<String, Value>, run: &str, plan: &str) -> Result<(), Error> {
    for case in cases() {
        let coordinate = key(case);
        let record = files
            .get(&format!("cases/{coordinate}.json"))
            .ok_or_else(|| refuse("missing retention coordinate"))?;
        if record.get("run").and_then(Value::as_str) != Some(run)
            || record.get("plan").and_then(Value::as_str) != Some(plan)
            || record.get("key").and_then(Value::as_str) != Some(&coordinate)
            || record.get("error").is_some()
        {
            return Err(refuse("incomplete or mixed retention attempt"));
        }
        for phase in [
            "first",
            "recovered",
            "final",
            "boundary",
            "reached",
            "supervisor",
        ] {
            let reference = record.get(phase);
            let base = format!("artifacts/{coordinate}-{phase}");
            let valid = match phase {
                "boundary" | "reached" => {
                    resolved(files, reference, &format!("{base}.txt")).is_some()
                }
                "supervisor" => {
                    resolved(files, reference, &format!("{base}.json")).is_some_and(|event| {
                        event.get("ready").and_then(Value::as_str) == Some("r")
                            && event.get("signal").and_then(Value::as_u64).is_some()
                            && event.get("code") == Some(&Value::Null)
                    })
                }
                _ => reader(files, reference, &base, phase),
            };
            if !valid {
                return Err(io_error(io::Error::other(format!(
                    "invalid retention observation {coordinate} {phase}"
                ))));
            }
        }
    }
    Ok(())
}

fn reader(
    files: &BTreeMap<String, Value>,
    reference: Option<&Value>,
    base: &str,
    phase: &str,
) -> bool {
    let Some(snapshot) = resolved(files, reference, &format!("{base}-reader.json")) else {
        return false;
    };
    if snapshot.get("retry_started").and_then(Value::as_bool) != Some(phase == "final")
        || snapshot.get("error").is_some()
    {
        return false;
    }
    let present = match snapshot.get("generation") {
        Some(Value::Null) => false,
        Some(generation) if generation.is_u64() => true,
        _ => return false,
    };
    ["head", "root"].iter().all(|field| {
        let artifact = snapshot.get(field);
        if present {
            resolved(files, artifact, &format!("{base}-{field}.bin")).is_some()
        } else {
            artifact == Some(&Value::Null)
        }
    })
}

// Only files already admitted against the exact index are eligible. Bind the
// reference to their canonical bytes and to this coordinate's prescribed path.
fn resolved<'a>(
    files: &'a BTreeMap<String, Value>,
    reference: Option<&Value>,
    path: &str,
) -> Option<&'a Value> {
    use xtask::protocol_admission::{EmptyHex, decode_lower_hex};
    let reference = reference?;
    let payload = files.get(path)?;
    let bytes = match payload {
        Value::String(text) => decode_lower_hex(text, 65_536, EmptyHex::Refuse).ok()?,
        Value::Object(_) => encode(payload).ok()?,
        _ => return None,
    };
    (reference == &json!({"path":path,"length":bytes.len(),"blake3":digest(&bytes)}))
        .then_some(payload)
}

#[cfg(test)]
mod tests {
    use super::super::super::production_protocol::{
        fixture::GoldenFixture,
        retention::{bundle_authority, preparation},
    };
    use super::super::{Run, plan};
    use super::*;
    use crate::test_directory::TestDirectory;

    #[test]
    fn indexed_publication_round_trips_but_a_changed_file_is_rejected()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = TestDirectory::create("transport")?;
        let store = directory.path().canonicalize()?.join("store");
        fs::create_dir(&store)?;
        let mut authority = bundle_authority(&store)?;
        let root = GoldenFixture::retention_root()?;
        let prepared = preparation(root.bytes())?;
        let _receipt = keep::execute_retention_publication(&mut authority, &prepared)?;
        let output = directory.path().join("attempt");
        fs::create_dir(&output)?;
        let mut run = Run::new(
            &output,
            &json!({"schema":"keep.environment/1"}),
            &plan::inventory("synthetic")?,
        )?;
        let mut attempt = run.start(cases().next().ok_or("missing case")?);
        attempt.reader(&store, "first")?;
        attempt.effects(&store, "first")?;
        attempt.finish(false)?;
        run.seal()?;
        let manifest = document(&fs::read(output.join("index.json"))?)?;
        let files = public_files::checked(&output, &manifest)?;
        assert!(public_files::permitted(&manifest));
        for (name, record) in files {
            if Path::new(&name)
                .extension()
                .is_some_and(|ext| ext == "json")
            {
                assert!(public_files::permitted(&record), "{name}");
            }
        }
        fs::write(output.join("environment.json"), b"{}")?;
        super::super::assert_refusal(
            public_files::checked(&output, &manifest),
            "retention file does not match index",
        );
        directory.close()?;
        Ok(())
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;
    use crate::test_directory::TestDirectory;
    use std::os::unix::fs::symlink;

    #[test]
    fn resolved_observation_binds_the_phase_and_nested_artifacts()
    -> Result<(), Box<dyn std::error::Error>> {
        let base = "artifacts/KEEP-CRASH-046-after-0-recovered";
        let path = format!("{base}-reader.json");
        let head = format!("{base}-head.bin");
        let root = format!("{base}-root.bin");
        let snapshot = json!({"generation":1,"retry_started":false,
            "head":{"path":head,"length":1,"blake3":digest(b"h")},
            "root":{"path":root,"length":1,"blake3":digest(b"r")}});
        let bytes = encode(&snapshot)?;
        let reference = json!({"path":path,"length":bytes.len(),"blake3":digest(&bytes)});
        let mut files = BTreeMap::from([
            (path, snapshot),
            (head, json!("68")),
            (root.clone(), json!("72")),
        ]);
        assert!(reader(&files, Some(&reference), base, "recovered"));
        for (field, value) in [
            ("length", json!(0)),
            ("blake3", json!(digest(b"changed"))),
            ("path", json!("another.json")),
        ] {
            let mut bad = reference.clone();
            *bad.get_mut(field).ok_or("missing reference field")? = value;
            assert!(!reader(&files, Some(&bad), base, "recovered"));
        }
        files.remove(&root);
        assert!(!reader(&files, Some(&reference), base, "recovered"));
        Ok(())
    }

    #[test]
    fn evidence_read_refuses_a_symlink_at_open() -> Result<(), Box<dyn std::error::Error>> {
        let directory = TestDirectory::create("collection-file")?;
        let original = directory.path().join("original");
        let link = directory.path().join("link");
        fs::write(&original, b"abc")?;
        symlink(&original, &link)?;
        assert_eq!(read(&original, 3)?, b"abc");
        super::super::assert_refusal(read(&original, 2), "invalid retention file size or type");
        let result = read(&link, 3);
        assert!(
            matches!(&result,Err(Error::Io{action:"export retention evidence",source})
            if source.raw_os_error()==Some(rustix::io::Errno::LOOP.raw_os_error())),
            "{result:?}"
        );
        directory.close()?;
        Ok(())
    }

    #[test]
    fn observation_requires_a_resolved_first_reader() -> Result<(), Box<dyn std::error::Error>> {
        let case = key(cases().next().ok_or("missing coordinate")?);
        let path = format!("artifacts/{case}-first-reader.json");
        let expected = format!("invalid retention observation {case} first");
        for first in [
            Value::Null,
            json!({"path":path}),
            json!({"path":path,"length":2,"blake3":digest(b"{}")}),
        ] {
            let row = json!({"run":"run","plan":"plan","key":case,"first":first,"boundary":null,"reached":null,"supervisor":null,"recovered":null,"final":null});
            let files = BTreeMap::from([(format!("cases/{case}.json"), row)]);
            let result = check_cases(&files, "run", "plan");
            assert!(
                matches!(&result,Err(Error::Io{action:"export retention evidence",source}) if source.to_string()==expected),
                "{result:?}"
            );
        }
        Ok(())
    }
}
