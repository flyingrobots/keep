//! This module owns documentation-integrity orchestration regression evidence.

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use crate::repository_fixture::run_git;
use crate::test_directory::TestDirectory;

use super::{DocumentationError, check_with};

const LOCK_PATH: &str = "scripts/documentation-tools/package-lock.json";

/// The files whose content the fixed-policy admission reads before the tools
/// run. The fixture tracks only these, so its cost does not grow with the
/// repository's history or file count.
const POLICY_FIXTURE_PATHS: [&str; 9] = [
    "CONTRIBUTING.md",
    "docs/Documentation Standards.md",
    "scripts/documentation-tools/package.json",
    LOCK_PATH,
    "scripts/install_documentation_tools.sh",
    ".github/dependabot.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/pr-changelog.yml",
    "Cargo.toml",
];

#[test]
fn fixed_policy_replacement_during_tool_execution_is_refused() -> Result<(), Box<dyn Error>> {
    let directory = TestDirectory::create("documentation-policy-replacement")?;
    let repository = directory.path().join("repository");
    track_policy_files(&repository)?;
    let result = check_with(&repository, |_, _, _, _| replace_lock(&repository));
    assert!(matches!(
        result,
        Err(DocumentationError::RepositoryFileChanged(LOCK_PATH))
    ));
    Ok(directory.close()?)
}

/// Copies the workspace's policy files into a fresh repository and tracks them.
fn track_policy_files(repository: &Path) -> Result<(), Box<dyn Error>> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| io::Error::other("workspace root is unavailable"))?;
    fs::create_dir(repository)?;
    run_git(repository, &["init", "--quiet", "--template="])?;
    for path in POLICY_FIXTURE_PATHS {
        let target = repository.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(workspace.join(path), target)?;
    }
    let mut arguments = vec!["add", "--"];
    arguments.extend(POLICY_FIXTURE_PATHS);
    run_git(repository, &arguments)
}

fn replace_lock(repository: &Path) -> Result<(), DocumentationError> {
    let lock = repository.join(LOCK_PATH);
    let replacement = repository.join("replacement-package-lock.json");
    fs::write(&replacement, "{}\n").map_err(inspect)?;
    fs::rename(replacement, lock).map_err(inspect)
}

fn inspect(source: io::Error) -> DocumentationError {
    DocumentationError::RepositoryFileInspect {
        path: LOCK_PATH,
        source,
    }
}
