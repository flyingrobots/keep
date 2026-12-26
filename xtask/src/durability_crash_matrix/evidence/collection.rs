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
    let info = fs::symlink_metadata(path).map_err(io_error)?;
    if !info.is_file() || info.len() > maximum {
        return Err(refuse("invalid retention file size or type"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(maximum).read_to_end(&mut bytes))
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

fn check_cases(files: &BTreeMap<String, Value>, run: &str, plan: &str) -> Result<(), Error> {
    for case in cases() {
        let record = files
            .get(&format!("cases/{}.json", key(case)))
            .ok_or_else(|| refuse("missing retention coordinate"))?;
        if record.get("run").and_then(Value::as_str) != Some(run)
            || record.get("plan").and_then(Value::as_str) != Some(plan)
            || record.get("error").is_some()
            || [
                "boundary",
                "reached",
                "supervisor",
                "first",
                "recovered",
                "final",
            ]
            .iter()
            .any(|name| record.get(name).is_none())
        {
            return Err(refuse("incomplete or mixed retention attempt"));
        }
    }
    Ok(())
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
        assert!(public_files::checked(&output, &manifest).is_err());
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
    fn evidence_read_refuses_a_symlink_at_open() -> Result<(), Box<dyn std::error::Error>> {
        let directory = TestDirectory::create("collection-file")?;
        let original = directory.path().join("original");
        let link = directory.path().join("link");
        fs::write(&original, b"abc")?;
        symlink(&original, &link)?;
        assert_eq!(read(&original, 3)?, b"abc");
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
