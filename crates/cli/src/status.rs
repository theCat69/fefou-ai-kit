//! Compares what the repo offers with what is installed in a scope.
//! Used by `list`, `info`, and later `outdated` / `update`.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use fak_core::{
    Version, files,
    skill::Skill,
    state::{Installed, State},
};

use crate::scope::Scope;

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

impl Row<'_> {
    pub fn status(&self) -> Status {
        match (&self.installed, self.available) {
            (None, _) => Status::NotInstalled,
            (Some(_), _) if !self.present => Status::Missing,
            (Some(_), None) => Status::NotInRepo,
            (Some(installed), Some(skill)) if skill.version() > &installed.version => {
                Status::Outdated
            }
            (Some(_), Some(_)) => Status::UpToDate,
        }
    }

    pub fn installed_version(&self) -> Option<&Version> {
        self.installed.as_ref().map(|i| &i.version)
    }

    pub fn available_version(&self) -> Option<&Version> {
        self.available.map(Skill::version)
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
                Some(i) if present => files::hash_dir(&dir)? != i.hash,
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
