//! Compares what the repo offers with what is installed in a scope.
//! Used by `list`, `info`, `outdated` and `update`.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use anyhow::Result;
use fak_core::{
    Version,
    changelog::Entry,
    files,
    skill::Skill,
    state::{Installed, State},
};

use crate::{scope::Scope, ui};

/// One skill as seen from a scope: in the repo, installed, or both.
pub struct Row<'a> {
    pub name: String,
    pub available: Option<&'a Skill>,
    pub installed: Option<Installed>,
    /// The installed folder is still on disk.
    pub present: bool,
    /// The installed files differ from what fak installed.
    pub modified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    UpToDate,
    Outdated,
    /// Recorded as installed, but its folder was deleted.
    Missing,
    /// Installed, but no longer in the repo.
    NotInRepo,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::NotInstalled => "not installed",
            Status::UpToDate => "up to date",
            Status::Outdated => "outdated",
            Status::Missing => "missing",
            Status::NotInRepo => "not in repo",
        }
    }
}

impl<'a> Row<'a> {
    pub fn status(&self) -> Status {
        match (&self.installed, self.available) {
            (None, _) => Status::NotInstalled,
            (Some(_), _) if !self.present => Status::Missing,
            (Some(_), None) => Status::NotInRepo,
            (Some(installed), Some(skill)) if skill.version() > installed.version.as_ref() => {
                Status::Outdated
            }
            (Some(_), Some(_)) => Status::UpToDate,
        }
    }

    pub fn installed_version(&self) -> Option<&Version> {
        self.installed.as_ref().and_then(|i| i.version.as_ref())
    }

    pub fn available_version(&self) -> Option<&Version> {
        self.available.and_then(Skill::version)
    }

    /// For an outdated skill: what an update would install, with the CHANGELOG entries it brings.
    pub fn pending(&self) -> Result<Option<Pending<'a>>> {
        let (Status::Outdated, Some(skill), Some(installed)) =
            (self.status(), self.available, &self.installed)
        else {
            return Ok(None);
        };
        let changes = match &installed.version {
            Some(version) => skill.changelog()?.newer_than(version).to_vec(),
            None => Vec::new(),
        };
        Ok(Some(Pending {
            skill,
            installed: installed.clone(),
            modified: self.modified,
            changes,
        }))
    }
}

/// An update waiting to happen.
pub struct Pending<'a> {
    /// The new version, in the repo.
    pub skill: &'a Skill,
    /// What is installed now.
    pub installed: Installed,
    pub modified: bool,
    /// CHANGELOG entries newer than the installed version, newest first.
    pub changes: Vec<Entry>,
}

impl Pending<'_> {
    pub fn name(&self) -> &str {
        self.skill.name()
    }
}

/// Every skill in the repo or installed in `scope`, sorted by name.
pub fn collect<'a>(scope: &Scope, available: &'a [Skill]) -> Result<Vec<Row<'a>>> {
    let state = State::load(&scope.state_path())?;
    let by_name: BTreeMap<&str, &Skill> = available.iter().map(|s| (s.name(), s)).collect();
    let names: BTreeSet<&str> = by_name
        .keys()
        .copied()
        .chain(state.skills.keys().map(String::as_str))
        .collect();

    names
        .into_iter()
        .map(|name| {
            let installed = state.skills.get(name).cloned();
            let dir = scope.skill_dir(name);
            let present = files::exists(&dir);
            let modified = match &installed {
                Some(i) if present => is_modified(&dir, &i.hash),
                _ => false,
            };
            Ok(Row {
                name: name.to_owned(),
                available: by_name.get(name).copied(),
                installed,
                present,
                modified,
            })
        })
        .collect()
}

/// Whether an installed skill's files differ from what fak installed.
///
/// A folder fak can't hash (it now holds a symlink, or a file can't be read) counts as
/// modified, with a warning: one odd skill must not stop the command for all the others,
/// and treating it as modified keeps it from being replaced without `--force`.
pub fn is_modified(dir: &Path, installed_hash: &str) -> bool {
    match files::hash_dir(dir) {
        Ok(hash) => hash != installed_hash,
        Err(e) => {
            ui::warn(&format!("{e}; treating it as modified locally"));
            true
        }
    }
}
