//! This module owns the command-line request for one filesystem campaign.

use std::ffi::{OsStr, OsString};

use super::error::FilesystemCampaignError as Error;
use super::filesystem_kind::FilesystemKind;
use super::scratch_roots::VARIABLES;

const REQUIRED_FLAG: &str = "--required";
const USES_FLAG: &str = "--uses";
const COMMAND_SEPARATOR: &str = "--";

/// What to do when the machine cannot provide the requested kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Requirement {
    /// Report the skip and succeed: the local default.
    Optional,
    /// Fail: what a required CI job asks for.
    Required,
}

/// The program a campaign starts, with its arguments.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct CampaignCommand {
    pub(super) program: OsString,
    pub(super) arguments: Vec<OsString>,
}

/// One parsed `KIND [--required] [--uses ROOT] [-- COMMAND [ARGUMENT]...]`.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct CampaignRequest {
    pub(super) kind: FilesystemKind,
    pub(super) requirement: Requirement,
    /// The scratch root the campaign has to use, by its variable.
    pub(super) required_root: Option<&'static str>,
    /// The campaign, or `None` to provision, observe and release only.
    pub(super) command: Option<CampaignCommand>,
}

impl CampaignRequest {
    /// Parses the complete argument list.
    pub(super) fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Self, Error> {
        let kind = arguments.next().ok_or(Error::Usage)?;
        let kind = kind
            .to_str()
            .and_then(FilesystemKind::from_identifier)
            .ok_or_else(|| Error::UnknownKind(kind.to_string_lossy().into_owned()))?;
        let mut requirement = Requirement::Optional;
        let mut next = arguments.next();
        if next.as_deref() == Some(OsStr::new(REQUIRED_FLAG)) {
            requirement = Requirement::Required;
            next = arguments.next();
        }
        let mut required_root = None;
        if next.as_deref() == Some(OsStr::new(USES_FLAG)) {
            let named = arguments.next().ok_or(Error::Usage)?;
            let root = VARIABLES.into_iter().find(|variable| named == *variable);
            required_root = Some(root.ok_or(Error::Usage)?);
            next = arguments.next();
        }
        let command = match next {
            None => None,
            Some(separator) if separator == OsStr::new(COMMAND_SEPARATOR) => {
                Some(CampaignCommand {
                    program: arguments.next().ok_or(Error::Usage)?,
                    arguments: arguments.collect(),
                })
            }
            Some(_) => return Err(Error::Usage),
        };
        if required_root.is_some() && command.is_none() {
            return Err(Error::Usage);
        }
        Ok(Self {
            kind,
            requirement,
            required_root,
            command,
        })
    }
}
