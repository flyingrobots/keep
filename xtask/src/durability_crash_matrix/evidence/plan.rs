//! This module owns the pre-execution retention inventory and legal byte pairs.

use super::super::{
    production_protocol::{fixture::GoldenFixture, retention::preparation},
    restart::retention::prefix,
};
use super::{Error, cases, digest, key};
use serde_json::{Value, json};
use std::{fs::File, io};

pub(super) fn build() -> Result<Value, Error> {
    let binary = std::env::current_exe()
        .and_then(File::open)
        .map_err(super::io_error)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(binary).map_err(super::io_error)?;
    let revision = super::supplied("KEEP_EVIDENCE_REVISION")?;
    if !matches!(revision.len(), 40 | 64)
        || !revision
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(Error::Usage);
    }
    let mut plan = inventory(hasher.finalize().to_hex().as_ref())?;
    plan.as_object_mut()
        .ok_or(Error::Usage)?
        .insert("candidate_commit".into(), json!(revision));
    Ok(plan)
}

pub(super) fn inventory(binary: &str) -> Result<Value, Error> {
    let root = GoldenFixture::retention_root()?;
    let prepared = preparation(root.bytes())?;
    let publication = prepared
        .publication()
        .ok_or_else(|| super::io_error(io::Error::other("missing publication fixture")))?;
    let published = json!({"generation":1,"head":digest(publication.head().encoded()),"root":digest(root.bytes())});
    let absent = json!({"generation":null,"head":null,"root":null});
    let inventory = cases()
        .map(|case| {
            let (completed, _) = prefix(case);
            let (recovery,retry,preserve)=law(case);
            let published_final=matches!(retry.as_str(),Some("published"|"already-committed"));
            json!({"key":key(case),
            "recovery":recovery,"retry":retry,"preserve":preserve,"final":if published_final {&published} else {&absent},
            "first":if completed >= 14 {&published} else {&absent},
            "recovered":if completed >= 12 {&published} else {&absent}})
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"schema":"keep.plan/1","sequence":"retention","profile":"linux-ext4",
        "required_placement":{"kind":"ext4","tool":"mkfs.ext4","loop":true,"image_bytes":1_073_741_824,"objects":["store","retention","catalog","segment","head"]},
        "termination":{"ready":"r","signal":rustix::process::Signal::KILL.as_raw(),"code":null},
        "policy":"keep.retention-process-death/1","required_environment":["arch","kernel","driver","runner","mount_id","mkfs_ext4","scratch"],
        "repetitions":1,"hash":"blake3","candidate_binary":binary,
        "dependency_lock":digest(include_bytes!("../../../../Cargo.lock")),
        "oracle":digest(include_bytes!("../restart/retention.rs")),
        "harness":digest(include_bytes!("../process.rs")),
        "fixture":{"root":digest(root.bytes()),"segment":digest(GoldenFixture::bundle_segment()?.bytes()),
        "head":digest(GoldenFixture::bundle_head()?.bytes()),"catalog":digest(GoldenFixture::bundle_catalog()?.bytes())},
        "controls":["missing-reader","mixed-generation"],"cases":inventory}),
    )
}

fn law(case: super::Case) -> (Value, Value, bool) {
    use super::super::restart::retention::{Retry, expected};
    use keep::RetentionRecoveryStep as Step;
    if let Some(stage) = prefix(case).1 {
        let (path, minimum) = match stage {
            Step::DiscardRootStage => ("root.next", 192),
            Step::DiscardManifestStage => ("manifest.next", 160),
            Step::DiscardHeadStage => ("head.next", 144),
            _ => return (Value::Null, Value::Null, false),
        };
        let refusal =
            json!({"reason":"incomplete-stage","stage":path,"expected":minimum,"observed":100});
        return (refusal.clone(), refusal, true);
    }
    let (steps, outcome, retry) = expected(case);
    let label = match retry {
        Retry::Published => "published",
        Retry::AlreadyCommitted => "already-committed",
        Retry::Refused => "retained-stage",
    };
    (
        super::observation::recovery_value(outcome, &steps),
        json!(label),
        false,
    )
}
