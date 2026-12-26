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
            json!({"key":key(case),
            "first":if completed >= 14 {&published} else {&absent},
            "recovered":if completed >= 12 {&published} else {&absent}})
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"schema":"keep.plan/1","sequence":"retention","profile":"linux-ext4",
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
