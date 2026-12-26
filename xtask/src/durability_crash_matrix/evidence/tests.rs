//! This module owns offline controls for the versioned retention observations.

use super::super::production_protocol::{
    fixture::GoldenFixture,
    retention::{bundle_authority, preparation},
};
use super::{Run, cases, digest, encode, key, plan};
use crate::test_directory::TestDirectory;
use serde_json::{Value, json};
use std::{collections::BTreeSet, error::Error, fs, io, path::Path};
use xtask::{DurabilityCrashPoint as Point, DurabilityCrashPosition as Position};

type Test = Result<(), Box<dyn Error>>;

fn row<'a>(plan: &'a Value, key: &str) -> io::Result<&'a Value> {
    plan.get("cases")
        .and_then(Value::as_array)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get("key").and_then(Value::as_str) == Some(key))
        })
        .ok_or_else(|| io::Error::other("missing coordinate"))
}

#[test]
fn inventory_distinguishes_the_two_reopens() -> Test {
    let plan = plan::inventory("synthetic")?;
    let expected = cases().map(key).collect::<BTreeSet<_>>();
    let rows = plan
        .get("cases")
        .and_then(Value::as_array)
        .ok_or("missing rows")?;
    assert_eq!(expected.len(), rows.len());
    for coordinate in expected {
        row(&plan, &coordinate)?;
    }
    // At a complete head stage only recovery can expose generation one.
    let stage = row(&plan, "KEEP-CRASH-046-after-0")?;
    assert_eq!(stage.pointer("/first/generation"), Some(&Value::Null));
    assert_eq!(stage.pointer("/recovered/generation"), Some(&json!(1)));
    let replacement = row(&plan, "KEEP-CRASH-048-during-0")?;
    assert_eq!(replacement.get("first"), stage.get("recovered"));
    Ok(())
}

#[test]
fn missing_reader_and_substituted_root_are_distinct_refusals() -> Test {
    controls()
}

fn read(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

#[test]
fn immutable_reader_bytes_survive_a_later_publication() -> Test {
    let directory = TestDirectory::create("retention-export")?;
    let store = directory.path().canonicalize()?.join("store");
    fs::create_dir(&store)?;
    let mut authority = bundle_authority(&store)?;
    let plan = plan::inventory("synthetic")?;
    let mut run = Run::new(
        directory.path(),
        &json!({"schema":"keep.environment/1"}),
        &plan,
    )?;
    let case = cases()
        .find(|case| case.point() == Point::WriteHeadStage && case.position() == Position::After)
        .ok_or("missing case")?;
    let mut attempt = run.start(case);
    attempt.reader(&store, "first")?;
    let root = GoldenFixture::retention_root()?;
    let prepared = preparation(root.bytes())?;
    let _published = keep::execute_retention_publication(&mut authority, &prepared)?;
    attempt.reader(&store, "recovered")?;
    attempt.finish(false)?;
    run.seal()?;
    let first = read(
        &directory
            .path()
            .join(format!("artifacts/{}-first-reader.json", key(case))),
    )?;
    assert_eq!(
        encode(&first)?,
        br#"{"generation":null,"head":null,"retry_started":false,"root":null}"#
    );
    let recovered = read(
        &directory
            .path()
            .join(format!("artifacts/{}-recovered-reader.json", key(case))),
    )?;
    let expected = row(&plan, &key(case))?;
    assert_eq!(
        judge(
            directory.path(),
            expected.get("recovered").ok_or("missing law")?,
            &recovered
        ),
        Ok(())
    );
    assert_eq!(
        recovered.pointer("/root/blake3"),
        expected.pointer("/recovered/root")
    );
    assert_eq!(
        recovered.pointer("/head/blake3"),
        expected.pointer("/recovered/head")
    );
    let index = read(&directory.path().join("index.json"))?;
    for entry in index
        .get("files")
        .and_then(Value::as_array)
        .ok_or("no index")?
    {
        let file = entry
            .get("path")
            .and_then(Value::as_str)
            .ok_or("missing path")?;
        let bytes = fs::read(directory.path().join(file))?;
        assert_eq!(entry.get("length"), Some(&json!(bytes.len())));
        assert_eq!(entry.get("blake3"), Some(&json!(digest(&bytes))));
    }
    directory.close()?;
    Ok(())
}

fn second_root_bytes() -> Result<Vec<u8>, Box<dyn Error>> {
    let golden = GoldenFixture::retention_root()?;
    let first = keep::AdmittedRetentionRoot::decode(golden.bytes())?;
    let root = first.root();
    let second = keep::RetentionRoot::new(
        root.namespace().clone(),
        keep::RootGeneration::new(2)?,
        keep::RetentionPolicy::new(root.profile(), root.limits()),
        Some(first.digest()),
        root.anchors().to_vec(),
    )?;
    let encoded = keep::CanonicalRetentionRoot::from_root(&second)?;
    let admitted = keep::AdmittedRetentionRoot::decode(encoded.encoded())?;
    assert_eq!(admitted.root().generation(), keep::RootGeneration::new(2)?);
    Ok(encoded.encoded().to_vec())
}

#[test]
fn failed_attempt_remains_separate_from_the_next_run() -> Test {
    let directory = TestDirectory::create("retention-runs")?;
    let plan = plan::inventory("synthetic")?;
    let case = cases().next().ok_or("no cases")?;
    let mut ids = BTreeSet::new();
    for (name, interrupted) in [("attempt-a", true), ("attempt-b", false)] {
        let output = directory.path().join(name);
        fs::create_dir(&output)?;
        let mut run = Run::new(&output, &json!({"schema":"keep.environment/1"}), &plan)?;
        let mut attempt = run.start(case);
        attempt.event("retry", if interrupted { "refused" } else { "Published" })?;
        attempt.finish(interrupted)?;
        run.seal()?;
        let index = read(&output.join("index.json"))?;
        assert!(
            ids.insert(
                index
                    .get("run")
                    .and_then(Value::as_str)
                    .ok_or("missing run")?
                    .to_owned()
            )
        );
    }
    let record = read(
        &directory
            .path()
            .join(format!("attempt-a/cases/{}.json", key(case))),
    )?;
    assert_eq!(record.get("error"), Some(&json!("campaign-interrupted")));
    assert_eq!(record.get("retry"), Some(&json!("refused")));
    assert!(record.get("passed").is_none());
    directory.close()?;
    Ok(())
}

#[test]
fn only_exact_frozen_plan_bytes_can_start_an_export() -> Test {
    let directory = TestDirectory::create("frozen-retention")?;
    let trusted = directory.path().join("trusted.json");
    let plan = plan::inventory("original")?;
    fs::write(&trusted, encode(&plan)?)?;
    super::check_plan(&trusted, &plan)?;
    let reason = "retention plan differs from independently frozen bytes";
    super::assert_refusal(
        super::check_plan(&trusted, &plan::inventory("changed")?),
        reason,
    );
    let mut appended = encode(&plan)?;
    appended.push(b' ');
    fs::write(&trusted, appended)?;
    super::assert_refusal(super::check_plan(&trusted, &plan), reason);
    directory.close()?;
    Ok(())
}

#[test]
fn wrong_marker_and_missing_diagnostic_preserve_supervisor_evidence() -> Test {
    use std::os::unix::process::ExitStatusExt;
    let directory = TestDirectory::create("failed-supervision")?;
    let case = cases().next().ok_or("no cases")?;
    let plan = plan::inventory("synthetic")?;
    let mut run = Run::new(
        directory.path(),
        &json!({"schema":"keep.environment/1"}),
        &plan,
    )?;
    let mut attempt = run.start(case);
    let status = std::process::ExitStatus::from_raw(rustix::process::Signal::KILL.as_raw());
    attempt.supervise(Some("r"), Some(&status), None)?;
    let marker = b"wrong boundary";
    let case_root = TestDirectory::create("observed-marker")?;
    fs::write(case_root.path().join("prepared-case"), marker)?;
    assert!(matches!(
        super::super::process::verify_marker(case_root.path(), case, Some(&mut attempt)),
        Err(super::Error::ArtifactBytesMismatch { .. })
    ));
    attempt.finish(true)?;
    run.seal()?;
    let event = read(
        &directory
            .path()
            .join(format!("artifacts/{}-supervisor.json", key(case))),
    )?;
    assert_eq!(Some(&event), plan.get("termination"));
    assert_eq!(
        fs::read(
            directory
                .path()
                .join(format!("artifacts/{}-boundary.txt", key(case)))
        )?,
        marker
    );
    let record = read(&directory.path().join(format!("cases/{}.json", key(case))))?;
    assert_eq!(
        record.pointer("/diagnostic/error"),
        Some(&json!("capture-unavailable"))
    );
    case_root.close()?;
    directory.close()?;
    Ok(())
}

#[test]
fn two_runs_with_the_same_directory_name_have_distinct_ids() -> Test {
    let directory = TestDirectory::create("unique-attempts")?;
    let mut ids = BTreeSet::new();
    for parent in ["one", "two"] {
        let output = directory.path().join(parent).join("attempt");
        fs::create_dir_all(&output)?;
        let run = Run::new(&output, &json!({}), &plan::inventory("synthetic")?)?;
        assert!(ids.insert(run.id.clone()));
    }
    directory.close()?;
    Ok(())
}

#[test]
fn plan_binds_typed_refusals_preservation_and_final_state() -> Test {
    let plan = plan::inventory("synthetic")?;
    let partial = row(&plan, "KEEP-CRASH-046-during-0")?;
    let refusal =
        json!({"reason":"incomplete-stage","stage":"head.next","expected":144,"observed":100});
    assert_eq!(partial.get("recovery"), Some(&refusal));
    assert_eq!(partial.get("retry"), Some(&refusal));
    assert_eq!(partial.get("preserve"), Some(&json!(true)));
    assert_eq!(partial.pointer("/final/generation"), Some(&Value::Null));
    let complete = row(&plan, "KEEP-CRASH-046-after-0")?;
    assert_eq!(complete.get("retry"), Some(&json!("already-committed")));
    assert_eq!(
        complete.pointer("/recovery/steps"),
        Some(&json!([
            "finalize-head",
            "remove-root-stage",
            "remove-manifest-stage"
        ]))
    );
    assert_eq!(complete.pointer("/final/generation"), Some(&json!(1)));
    assert_eq!(
        plan.pointer("/required_placement/kind"),
        Some(&json!("ext4"))
    );
    Ok(())
}

fn checked_file(directory: &Path, reference: &Value) -> Result<Vec<u8>, &'static str> {
    let path = reference
        .get("path")
        .and_then(Value::as_str)
        .ok_or("missing reference")?;
    let bytes = fs::read(directory.join(path)).map_err(|_| "missing artifact")?;
    if reference.get("length") != Some(&json!(bytes.len()))
        || reference.get("blake3") != Some(&json!(digest(&bytes)))
    {
        return Err("artifact mismatch");
    }
    Ok(bytes)
}

fn judge(directory: &Path, expected: &Value, reader: &Value) -> Result<(), &'static str> {
    if reader.get("retry_started") != Some(&Value::Bool(false)) {
        return Err("missing first reader");
    }
    if reader.get("generation") != expected.get("generation") {
        return Err("outside legal pair");
    }
    for field in ["head", "root"] {
        let reference = reader.get(field).ok_or("missing reader field")?;
        let actual = if reference.is_null() {
            Value::Null
        } else {
            json!(digest(&checked_file(directory, reference)?))
        };
        if expected.get(field) != Some(&actual) {
            return Err("outside legal pair");
        }
    }
    Ok(())
}

fn first_reader(directory: &Path, record: &Value) -> Result<Value, &'static str> {
    let reference = record.get("first").ok_or("missing first reader")?;
    let bytes = match checked_file(directory, reference) {
        Err("missing artifact") => return Err("missing first reader"),
        other => other?,
    };
    serde_json::from_slice(&bytes).map_err(|_| "invalid first reader")
}

fn controls() -> Test {
    let directory = TestDirectory::create("reader-controls")?;
    let output = directory.path();
    let store = output.canonicalize()?.join("store");
    fs::create_dir(&store)?;
    let mut authority = bundle_authority(&store)?;
    let root = GoldenFixture::retention_root()?;
    let prepared = preparation(root.bytes())?;
    let _published = keep::execute_retention_publication(&mut authority, &prepared)?;
    let plan = plan::inventory("synthetic")?;
    let mut run = Run::new(output, &json!({}), &plan)?;
    let case = cases()
        .find(|c| c.point() == Point::ReplaceRetentionHead && c.position() == Position::After)
        .ok_or("no replacement case")?;
    let mut attempt = run.start(case);
    attempt.reader(&store, "first")?;
    let second = attempt.artifact("generation-two.bin", &second_root_bytes()?)?;
    attempt.finish(false)?;
    run.seal()?;
    let record = read(&output.join(format!("cases/{}.json", key(case))))?;
    let reference = record.get("first").ok_or("missing reader")?;
    let mut reader = first_reader(output, &record)?;
    let law = row(&plan, &key(case))?.get("first").ok_or("missing law")?;
    assert_eq!(judge(output, law, &reader), Ok(()));
    reader
        .as_object_mut()
        .ok_or("missing tuple")?
        .insert("root".into(), second);
    assert_eq!(judge(output, law, &reader), Err("outside legal pair"));
    let path = reference
        .get("path")
        .and_then(Value::as_str)
        .ok_or("missing path")?;
    fs::remove_file(output.join(path))?;
    fs::write(output.join("summary.json"), br#"{"status":"green"}"#)?;
    assert_eq!(first_reader(output, &record), Err("missing first reader"));
    directory.close()?;
    Ok(())
}

#[test]
fn nonzero_launcher_retains_an_unsealed_partial_case_without_private_text() -> Test {
    let directory = TestDirectory::create("failed-launcher")?;
    let root = directory.path();
    let output = root.join("attempt");
    fs::create_dir(&output)?;
    let mut run = Run::new(&output, &json!({}), &plan::inventory("synthetic")?)?;
    let case = cases().next().ok_or("missing case")?;
    let mut attempt = run.start(case);
    attempt.event("retry", "refused")?;
    attempt.finish(true)?;
    fs::write(root.join("exit"), b"7\n")?;
    fs::write(root.join("launcher.log"), b"failure with /private/path\n")?;
    fs::write(
        output.join("artifacts/KEEP-CRASH-036-before-0-reached.txt"),
        b"/private/path",
    )?;
    let args = ["--sequence", "retention", "--collect-failure"].map(std::ffi::OsString::from);
    super::super::run(root, args.into_iter().chain([root.as_os_str().to_owned()]))?;
    let failure = read(&root.join("failure.json"))?;
    assert_eq!(failure.get("launcher_exit"), Some(&json!(7)));
    assert_eq!(
        failure.pointer(&format!("/files/cases~1{}.json/error", key(case))),
        Some(&json!("campaign-interrupted"))
    );
    assert!(!failure.to_string().contains("private"));
    assert!(!root.join("packet.json").exists());
    directory.close()?;
    Ok(())
}
