//! This module owns the committed Node documentation-tool graph contract.

mod unique_json;

use serde_json::{Map, Value};

use crate::repository_file::RepositoryRoot;

use super::error::DocumentationError;
use super::repository_text::{self, RepositoryText};

const INSTALLER_PATH: &str = "scripts/install_documentation_tools.sh";
const INSTALLER_DIGEST: [u8; 32] = [
    0xbd, 0xcf, 0xf6, 0x0a, 0xe1, 0xfc, 0xb1, 0xa1, 0x92, 0x1a, 0x46, 0xb1, 0x85, 0x4b, 0x32, 0x31,
    0x8a, 0x75, 0x76, 0x63, 0x9f, 0x41, 0xbc, 0x63, 0x4e, 0xbd, 0x23, 0x5b, 0xc3, 0x27, 0xdc, 0xfe,
];
const LOCK_DIGEST: [u8; 32] = [
    0xc1, 0x34, 0x60, 0x64, 0x54, 0xa9, 0xa7, 0xab, 0xc5, 0x04, 0x64, 0x43, 0xe8, 0xfc, 0x00, 0x24,
    0x94, 0xfd, 0x1a, 0x83, 0x62, 0x61, 0x73, 0x03, 0x38, 0x64, 0x11, 0x7b, 0xe7, 0x96, 0x0e, 0x5c,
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
const DIRECT_DEPENDENCIES: [(&str, &str, &str); 2] = [
    (
        "markdownlint-cli2",
        "dependencies.markdownlint-cli2",
        "0.24.2",
    ),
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

const LOCK_VALUES: [LockValue; 6] = [
    (
        "",
        &["dependencies", "markdownlint-cli2"],
        "packages[\"\"].dependencies.markdownlint-cli2",
        "0.24.2",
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
        "node_modules/ajv",
        &["version"],
        "packages[\"node_modules/ajv\"].version",
        "8.20.0",
    ),
];

/// The one `ajv` the lock may hold. A second copy, nested anywhere, could be
/// the one Node resolves, which would bypass the pin.
const PINNED_AJV: &str = "node_modules/ajv";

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
    require_one_ajv(packages)?;
    require_provenance(packages)?;
    Ok(())
}

fn require_one_ajv(packages: &Map<String, Value>) -> Result<(), DocumentationError> {
    let duplicate = packages
        .keys()
        .find(|path| path.as_str() != PINNED_AJV && path.ends_with("/node_modules/ajv"));
    duplicate.map_or(Ok(()), |path| {
        Err(DocumentationError::RepositoryContractAt {
            path: LOCK_PATH,
            subject: path.clone(),
            requirement: "the lock holds one ajv, the pinned top-level copy",
        })
    })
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
