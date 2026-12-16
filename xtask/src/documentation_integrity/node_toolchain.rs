//! This module owns the committed Node documentation-tool graph contract.

mod unique_json;

use serde_json::{Map, Value};

use crate::repository_file::RepositoryRoot;

use super::error::DocumentationError;
use super::repository_text::{self, RepositoryText};

const INSTALLER_PATH: &str = "scripts/install_documentation_tools.sh";
const INSTALLER_DIGEST: [u8; 32] = [
    0x12, 0xfb, 0x82, 0xcd, 0xdb, 0x65, 0x52, 0xe5, 0xae, 0xdb, 0x14, 0x54, 0x83, 0xf4, 0x8a, 0x8a,
    0x8b, 0x35, 0x54, 0xea, 0x2a, 0x90, 0xeb, 0xd4, 0x82, 0xd7, 0x4a, 0x61, 0x1f, 0xf6, 0xd3, 0xfd,
];
const LOCK_DIGEST: [u8; 32] = [
    0xd1, 0x06, 0x43, 0xb7, 0x96, 0xe3, 0x53, 0x81, 0x7e, 0x10, 0xdf, 0x25, 0xde, 0xae, 0xfb, 0x73,
    0x1a, 0x77, 0x8f, 0x75, 0xf8, 0x8a, 0xe8, 0x10, 0x9a, 0x60, 0x4c, 0xf7, 0x45, 0x6c, 0xea, 0x53,
];
const LOCK_PATH: &str = "scripts/documentation-tools/package-lock.json";
const MANIFEST_PATH: &str = "scripts/documentation-tools/package.json";

pub(super) fn check(
    repository_root: &RepositoryRoot,
) -> Result<[RepositoryText; 3], DocumentationError> {
    let manifest = repository_text::read(repository_root, MANIFEST_PATH)?;
    let lock = repository_text::read(repository_root, LOCK_PATH)?;
    let installer = repository_text::read(repository_root, INSTALLER_PATH)?;
    admit(manifest.as_str(), lock.as_str(), installer.as_str())?;
    admit_lock_bytes(lock.as_str())?;
    manifest.verify(repository_root)?;
    lock.verify(repository_root)?;
    installer.verify(repository_root)?;
    Ok([manifest, lock, installer])
}

fn admit(manifest: &str, lock: &str, installer: &str) -> Result<(), DocumentationError> {
    let manifest = parse(MANIFEST_PATH, manifest)?;
    admit_manifest(&manifest)?;
    let lock = parse(LOCK_PATH, lock)?;
    admit_lock(&lock)?;
    admit_installer(installer)
}

/// The direct dependencies the manifest pins, each with its exact version.
const DIRECT_DEPENDENCIES: [(&str, &str, &str); 3] = [
    (
        "markdownlint-cli2",
        "dependencies.markdownlint-cli2",
        "0.24.2",
    ),
    ("@jirutka/ajv-cli", "dependencies.@jirutka/ajv-cli", "6.0.0"),
    ("ajv", "dependencies.ajv", "8.20.0"),
];

fn admit_manifest(manifest: &Value) -> Result<(), DocumentationError> {
    if manifest.get("overrides").is_some() {
        return Err(contract(MANIFEST_PATH, "dependency overrides are absent"));
    }
    for (name, field, expected) in DIRECT_DEPENDENCIES {
        let observed = manifest
            .get("dependencies")
            .and_then(|dependencies| dependencies.get(name))
            .and_then(Value::as_str);
        if observed != Some(expected) {
            return Err(DocumentationError::RepositoryValue {
                path: MANIFEST_PATH,
                field,
                expected,
                observed: observed.map(str::to_owned),
            });
        }
    }
    Ok(())
}

/// One lock value the admission requires: the package record, the path of
/// fields inside it, the field as a refusal names it, and the exact value.
type LockValue = (
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
);

const LOCK_VALUES: [LockValue; 8] = [
    (
        "",
        &["dependencies", "markdownlint-cli2"],
        "packages[\"\"].dependencies.markdownlint-cli2",
        "0.24.2",
    ),
    (
        "",
        &["dependencies", "@jirutka/ajv-cli"],
        "packages[\"\"].dependencies.@jirutka/ajv-cli",
        "6.0.0",
    ),
    (
        "",
        &["dependencies", "ajv"],
        "packages[\"\"].dependencies.ajv",
        "8.20.0",
    ),
    (
        "node_modules/markdownlint-cli2",
        &["dependencies", "js-yaml"],
        "packages[\"node_modules/markdownlint-cli2\"].dependencies.js-yaml",
        "5.5.0",
    ),
    (
        "node_modules/js-yaml",
        &["version"],
        "packages[\"node_modules/js-yaml\"].version",
        "5.5.0",
    ),
    (
        "node_modules/markdown-it",
        &["version"],
        "packages[\"node_modules/markdown-it\"].version",
        "15.0.3",
    ),
    (
        "node_modules/@jirutka/ajv-cli",
        &["version"],
        "packages[\"node_modules/@jirutka/ajv-cli\"].version",
        "6.0.0",
    ),
    (
        "node_modules/ajv",
        &["version"],
        "packages[\"node_modules/ajv\"].version",
        "8.20.0",
    ),
];

/// A copy of `ajv` nested under the command line would bypass the pin.
const NESTED_AJV: &str = "node_modules/@jirutka/ajv-cli/node_modules/ajv";

fn admit_lock(lock: &Value) -> Result<(), DocumentationError> {
    if lock.get("lockfileVersion").and_then(Value::as_u64) != Some(3) {
        return Err(contract(LOCK_PATH, "lockfileVersion is exactly 3"));
    }
    let packages = lock.get("packages").and_then(Value::as_object).ok_or(
        DocumentationError::RepositoryContract {
            path: LOCK_PATH,
            requirement: "packages is an object",
        },
    )?;
    for (package, fields, field, expected) in LOCK_VALUES {
        require_package_value(packages, package, fields, field, expected)?;
    }
    if packages.contains_key(NESTED_AJV) {
        return Err(contract(
            LOCK_PATH,
            "the ajv command line resolves the pinned top-level ajv",
        ));
    }
    require_provenance(packages)?;
    Ok(())
}

fn admit_installer(installer: &str) -> Result<(), DocumentationError> {
    if blake3::hash(installer.as_bytes()).as_bytes() == &INSTALLER_DIGEST {
        Ok(())
    } else {
        Err(contract(
            INSTALLER_PATH,
            "installer bytes match the reviewed digest",
        ))
    }
}

fn admit_lock_bytes(lock: &str) -> Result<(), DocumentationError> {
    if blake3::hash(lock.as_bytes()).as_bytes() == &LOCK_DIGEST {
        Ok(())
    } else {
        Err(contract(LOCK_PATH, "lock bytes match the reviewed digest"))
    }
}

fn parse(path: &'static str, raw: &str) -> Result<Value, DocumentationError> {
    unique_json::parse(raw).map_err(|source| DocumentationError::RepositoryJson { path, source })
}

fn require_package_value(
    packages: &Map<String, Value>,
    package: &'static str,
    fields: &[&str],
    field: &'static str,
    expected: &'static str,
) -> Result<(), DocumentationError> {
    let mut value = packages.get(package);
    for field in fields {
        value = value.and_then(|current| current.get(field));
    }
    let observed = value.and_then(Value::as_str);
    if observed == Some(expected) {
        Ok(())
    } else {
        Err(DocumentationError::RepositoryValue {
            path: LOCK_PATH,
            field,
            expected,
            observed: observed.map(str::to_owned),
        })
    }
}

fn require_provenance(packages: &Map<String, Value>) -> Result<(), DocumentationError> {
    for (path, package) in packages {
        if !path.is_empty() {
            let object = package.as_object();
            if !object.is_some_and(|fields| {
                fields.contains_key("resolved") && fields.contains_key("integrity")
            }) {
                return Err(DocumentationError::RepositoryContractAt {
                    path: LOCK_PATH,
                    subject: path.clone(),
                    requirement: "package records resolved and integrity fields",
                });
            }
        }
    }
    Ok(())
}

const fn contract(path: &'static str, requirement: &'static str) -> DocumentationError {
    DocumentationError::RepositoryContract { path, requirement }
}

#[cfg(test)]
#[path = "node_toolchain/tests.rs"]
mod tests;
