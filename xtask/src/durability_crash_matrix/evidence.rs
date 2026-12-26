//! This module owns immutable attempts for the retention evidence v1 format.

mod collection;
pub(super) use collection::{collect, failure};
mod encoding;
use encoding::encode;
mod observation;
mod placement;
mod plan;
#[cfg(test)]
mod tests;

use super::{DurabilityCrashMatrixError as Error, process};
use crate::filesystem_campaign::mount_observation::MountObservation;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use xtask::{DurabilityCrashCase as Case, DurabilityCrashSequence};

const fn io_error(source: io::Error) -> Error {
    Error::io("export retention evidence", source)
}

fn cases() -> impl Iterator<Item = Case> {
    Case::in_sequence(DurabilityCrashSequence::Retention)
}

fn key(case: Case) -> String {
    format!(
        "{}-{}-{}",
        case.point().identifier(),
        case.position().identifier(),
        case.occurrence()
            .map_or(0, xtask::DurabilityCrashOccurrence::get)
    )
}

fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn create(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = File::create_new(path).map_err(io_error)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_error)
}

pub(super) fn freeze(path: &Path) -> Result<(), Error> {
    create(path, &encode(&plan::build()?)?)
}

fn supplied(name: &str) -> Result<String, Error> {
    std::env::var(name)
        .ok()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 96
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        .ok_or_else(|| io_error(io::Error::other(format!("missing or invalid {name}"))))
}

pub(super) fn export(repository: &Path, output: &Path) -> Result<(), Error> {
    fs::create_dir(output).map_err(io_error)?;
    let environment = environment()?;
    let plan = plan::build()?;
    let trusted = std::env::var_os("KEEP_EVIDENCE_PLAN")
        .ok_or_else(|| io_error(io::Error::other("missing KEEP_EVIDENCE_PLAN")))?;
    check_plan(Path::new(&trusted), &plan)?;
    let mut run = Run::new(output, &environment, &plan)?;
    for case in cases() {
        let mut attempt = run.start(case);
        let observed = process::run_observed(repository, case, Some(&mut attempt));
        attempt.finish(observed.is_err())?;
        if let Err(error) = observed {
            run.seal()?;
            return Err(error.at_case(case));
        }
    }
    run.seal()
}

fn environment() -> Result<Value, Error> {
    let root = File::open(std::env::temp_dir()).map_err(io_error)?;
    let mount = MountObservation::of_opened(&root).map_err(io_error)?;
    if mount.filesystem_type != "ext4" {
        return Err(io_error(io::Error::other(
            "retention export requires an ext4 campaign",
        )));
    }
    let placement = placement::provision(&mount)?;
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").map_err(io_error)?;
    Ok(
        json!({"schema":"keep.environment/1","arch":std::env::consts::ARCH,
        "placement":placement,
        "runner":supplied("KEEP_EVIDENCE_RUNNER")?,"mkfs_ext4":supplied("KEEP_EVIDENCE_MKFS")?,
        "kernel":kernel.trim(),"scratch":"TMPDIR","mount_id":mount.id,
        "driver":mount.filesystem_type,"profile":"repository-tasks",
        "admission":"unchecked-repository-reopen","subvolume":null,
        "debug_assertions":cfg!(debug_assertions)}),
    )
}

struct Run {
    output: PathBuf,
    id: String,
    plan: String,
    entries: BTreeMap<String, Value>,
    mount: Option<String>,
}

impl Run {
    fn new(output: &Path, environment: &Value, plan: &Value) -> Result<Self, Error> {
        let _name = output
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| {
                name.len() <= 96
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            })
            .ok_or(Error::Usage)?;
        for sub in ["artifacts", "cases"] {
            fs::create_dir(output.join(sub)).map_err(io_error)?;
        }
        let plan = encode(plan)?;
        let mut run = Self {
            output: output.to_owned(),
            id: run_id()?,
            plan: digest(&plan),
            entries: BTreeMap::new(),
            mount: environment
                .get("mount_id")
                .and_then(Value::as_str)
                .map(str::to_owned),
        };
        run.write("plan.json", &plan)?;
        run.write("environment.json", &encode(environment)?)?;
        Ok(run)
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<Value, Error> {
        if self.entries.len() >= 2048 || bytes.len() > 65_536 {
            return Err(io_error(io::Error::other(
                "retention output exceeds file or byte budget",
            )));
        }
        create(&self.output.join(path), bytes)?;
        let entry = json!({"path":path,"length":bytes.len(),"blake3":digest(bytes)});
        self.entries.insert(path.to_owned(), entry.clone());
        Ok(entry)
    }

    fn start(&mut self, case: Case) -> Attempt<'_> {
        let key = key(case);
        let record = json!({"schema":"keep.case/1","plan":self.plan,"run":self.id,
            "key":key,"fixture":"one-anchor-root","sequence":"retention"});
        Attempt {
            run: self,
            key,
            record,
        }
    }

    fn seal(self) -> Result<(), Error> {
        let index = json!({"schema":"keep.index/1","run":self.id,
            "artifacts":"keep.artifact/1","files":self.entries.into_values().collect::<Vec<_>>()});
        create(&self.output.join("index.json"), &encode(&index)?)
    }
}

pub(super) struct Attempt<'a> {
    run: &'a mut Run,
    key: String,
    record: Value,
}

impl Attempt<'_> {
    fn attach(&mut self, field: &str, value: Value) -> Result<(), Error> {
        self.record
            .as_object_mut()
            .ok_or(Error::Usage)?
            .insert(field.into(), value);
        Ok(())
    }

    fn artifact(&mut self, label: &str, bytes: &[u8]) -> Result<Value, Error> {
        self.run
            .write(&format!("artifacts/{}-{label}", self.key), bytes)
    }

    fn finish(mut self, interrupted: bool) -> Result<(), Error> {
        if interrupted {
            self.attach("error", json!("campaign-interrupted"))?;
        }
        self.run
            .write(&format!("cases/{}.json", self.key), &encode(&self.record)?)?;
        Ok(())
    }
}

fn check_plan(path: &Path, actual: &Value) -> Result<(), Error> {
    use std::io::Read;
    let bytes = encode(actual)?;
    let bound = u64::try_from(bytes.len())
        .map_err(|_| Error::Usage)?
        .checked_add(1)
        .ok_or(Error::Usage)?;
    let mut expected = Vec::new();
    File::open(path)
        .and_then(|f| f.take(bound).read_to_end(&mut expected))
        .map_err(io_error)?;
    if bytes != expected {
        return Err(io_error(io::Error::other(
            "retention plan differs from independently frozen bytes",
        )));
    }
    Ok(())
}

/// Attempt identity belongs to the runner, independent of the reproducible plan.
fn run_id() -> Result<String, Error> {
    use std::io::Read;
    let mut nonce = [0; 32];
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut nonce))
        .map_err(io_error)?;
    Ok(digest(&nonce))
}

#[cfg(test)]
fn assert_refusal<T>(result: Result<T, Error>, cause: &str) {
    assert!(
        matches!(result,Err(Error::Io{action:"export retention evidence",source})
        if source.kind()==io::ErrorKind::Other && source.to_string()==cause),
        "expected export retention evidence refusal: {cause}"
    );
}
