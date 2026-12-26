//! This module owns observations between child death and forward retry.

use super::super::{
    child_diagnostic::ChildDiagnostic,
    production_protocol::{fixture::GoldenFixture, verification},
    restart,
};
use super::{Attempt, Case, Error, encode, io_error};
use keep::{
    AdmittedRetentionRoot, CatalogRestartByteLimit, CatalogRestartPolicy,
    FilesystemRetentionSnapshot, ReaderAttemptLimit, SegmentReadPolicy,
};
use serde_json::{Value, json};
use std::{fs, io, os::unix::process::ExitStatusExt, path::Path, process::ExitStatus};

impl Attempt<'_> {
    pub(in crate::durability_crash_matrix) fn supervise(
        &mut self,
        ready: Option<&str>,
        end: Option<&ExitStatus>,
        log: Option<&ChildDiagnostic>,
    ) -> Result<(), Error> {
        let event = json!({"ready":ready,"signal":end.and_then(ExitStatusExt::signal),"code":end.and_then(ExitStatus::code)});
        let reference = self.artifact("supervisor.json", &encode(&event)?)?;
        self.attach("supervisor", reference)?;
        if let Some(log) = log {
            let diagnostic = json!({"observed":log.observed(),"retained_digest":super::digest(log.retained()),"truncated":log.truncated()});
            self.attach("diagnostic", diagnostic)?;
        } else {
            self.attach("diagnostic", json!({"error":"capture-unavailable"}))?;
        }
        Ok(())
    }

    pub(in crate::durability_crash_matrix) fn reached(
        &mut self,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let marker = self.artifact("reached.txt", bytes)?;
        self.attach("reached", marker)
    }

    pub(in crate::durability_crash_matrix) fn boundary(
        &mut self,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let marker = self.artifact("boundary.txt", bytes)?;
        self.attach("boundary", marker)
    }

    pub(in crate::durability_crash_matrix) fn observe(
        &mut self,
        store: &Path,
        case: Case,
    ) -> Result<(), Error> {
        self.placement(store)?;
        self.effects(store, "first")?;
        self.reader(store, "first")?;
        restart::retention::verify_observed(store, case, Some(self))
    }

    pub(in crate::durability_crash_matrix) fn effects(
        &mut self,
        store: &Path,
        phase: &str,
    ) -> Result<(), Error> {
        let mut entries = Vec::new();
        for (number, name) in restart::inventory(store)?.into_iter().enumerate() {
            if !name.starts_with("retention/") {
                continue;
            }
            let path = store.join(&name);
            if !fs::symlink_metadata(&path).map_err(io_error)?.is_file() {
                continue;
            }
            let bytes = fs::read(path).map_err(io_error)?;
            let artifact = self.artifact(&format!("{phase}-stored-{number}.bin"), &bytes)?;
            entries.push(json!({"name":name,"artifact":artifact}));
        }
        self.attach(&format!("{phase}_effects"), Value::Array(entries))
    }

    pub(in crate::durability_crash_matrix) fn reader(
        &mut self,
        store: &Path,
        phase: &str,
    ) -> Result<(), Error> {
        let head = match fs::read(store.join("retention/HEAD")) {
            Ok(bytes) => self.artifact(&format!("{phase}-head.bin"), &bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(io_error(e)),
        };
        let observed = load(store);
        let reader = match &observed {
            Ok((generation, root)) => {
                let selected = root
                    .as_deref()
                    .map(|bytes| self.artifact(&format!("{phase}-root.bin"), bytes))
                    .transpose()?;
                json!({"generation":generation,"head":head,"root":selected,"retry_started":phase=="final"})
            }
            Err(_) => {
                json!({"error":"snapshot-refused","head":head,"retry_started":phase=="final"})
            }
        };
        let reference = self.artifact(&format!("{phase}-reader.json"), &encode(&reader)?)?;
        self.attach(phase, reference)?;
        observed.map(drop)
    }

    pub(in crate::durability_crash_matrix) fn event(
        &mut self,
        field: &str,
        observation: &str,
    ) -> Result<(), Error> {
        self.attach(field, json!(observation))
    }
}

type Snapshot = (Option<u64>, Option<Box<[u8]>>);

fn load(store: &Path) -> Result<Snapshot, Error> {
    let limit = CatalogRestartByteLimit::new(1_048_576)
        .map_err(|e| verification("bound first reader", e))?;
    let policy = CatalogRestartPolicy::new(SegmentReadPolicy::MAXIMUM, limit);
    let snapshot = FilesystemRetentionSnapshot::load(
        store,
        policy,
        ReaderAttemptLimit::DEFAULT,
        keep::StoreExpectation::NoExpectation,
    )
    .map_err(|e| verification("reopen retention evidence", e))?;
    let root = GoldenFixture::retention_root()?;
    let admitted = AdmittedRetentionRoot::decode(root.bytes())
        .map_err(|e| verification("decode root fixture", e))?;
    let generation = snapshot
        .retention_head()
        .map(|head| head.generation().get());
    let selected = snapshot
        .retained_root(admitted.root().namespace().digest())
        .map_err(|e| verification("read selected evidence", e))?;
    Ok((generation, selected))
}

impl Attempt<'_> {
    pub(in crate::durability_crash_matrix) fn recovery(
        &mut self,
        outcome: keep::RetentionRecoveryOutcome,
        steps: &[keep::RetentionRecoveryStep],
    ) -> Result<(), Error> {
        self.attach("recovery", recovery_value(outcome, steps))
    }
}

pub(super) fn recovery_value(
    outcome: keep::RetentionRecoveryOutcome,
    steps: &[keep::RetentionRecoveryStep],
) -> Value {
    use keep::RetentionRecoveryOutcome as Outcome;
    use keep::RetentionRecoveryStep as Step;
    let state = match outcome {
        Outcome::Clean => json!({"state":"clean"}),
        Outcome::Committed => json!({"state":"committed"}),
        Outcome::Protected {
            root_stage,
            manifest_stage,
        } => {
            json!({"state":"protected","root_stage":root_stage,"manifest_stage":manifest_stage})
        }
    };
    let actions = steps
        .iter()
        .map(|step| match step {
            Step::DiscardRootStage => "discard-root-stage",
            Step::DiscardManifestStage => "discard-manifest-stage",
            Step::DiscardHeadStage => "discard-head-stage",
            Step::LinkRoot => "link-root",
            Step::LinkManifest => "link-manifest",
            Step::FinalizeHead => "finalize-head",
            Step::RemoveRootStage => "remove-root-stage",
            Step::RemoveManifestStage => "remove-manifest-stage",
        })
        .collect::<Vec<_>>();
    json!({"outcome":state,"steps":actions})
}

impl Attempt<'_> {
    pub(in crate::durability_crash_matrix) fn disposition(
        &mut self,
        field: &str,
        refusal: Option<&keep::RetentionRecoveryRefusal>,
    ) -> Result<(), Error> {
        let value = match refusal {
            Some(keep::RetentionRecoveryRefusal::IncompleteStageRequiresDisposition {
                stage,
                expected,
                observed,
            }) => {
                json!({"reason":"incomplete-stage","stage":stage.to_string(),"expected":expected,"observed":observed})
            }
            _ => json!("unexpected-disposition"),
        };
        self.attach(field, value)
    }
}
