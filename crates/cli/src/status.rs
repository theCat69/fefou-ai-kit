//! Compares what the sources offer with what is installed in a scope.
//! Used by `list`, `info`, `install`, `outdated` and `update`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use fak_core::{
    DEFAULT_SOURCE,
    changelog::Entry,
    files,
    sources::Track,
    state::{Installed, State},
};

use crate::{
    review::{self, FileChanges},
    scope::Scope,
    source::Available,
    ui,
};

/// One skill as seen from a scope: offered by a source, installed, or both.
pub struct Row<'s, 'a> {
    /// The name it is (or would be) installed under.
    pub name: String,
    /// Its key in the state file, when installed. It differs from `name` for a skill installed
    /// before prefixes existed: its next update renames it.
    pub key: Option<String>,
    pub available: Option<&'s Available<'a>>,
    pub installed: Option<Installed>,
    /// The installed folder (or where it would go).
    pub dir: PathBuf,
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
    /// Installed, but its source no longer offers it.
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

impl<'s, 'a> Row<'s, 'a> {
    pub fn status(&self) -> Status {
        match (&self.installed, self.available) {
            (None, _) => Status::NotInstalled,
            (Some(_), _) if !self.present => Status::Missing,
            (Some(_), None) => Status::NotInRepo,
            (Some(installed), Some(available))
                if self.renamed() || is_newer(available, installed) =>
            {
                Status::Outdated
            }
            (Some(_), Some(_)) => Status::UpToDate,
        }
    }

    /// Installed under a name without its prefix: the next update renames it.
    pub fn renamed(&self) -> bool {
        self.key.as_ref().is_some_and(|key| key != &self.name)
    }

    pub fn source(&self) -> Option<&str> {
        match (self.available, &self.installed) {
            (Some(available), _) => Some(available.source.prefix()),
            (None, Some(installed)) => Some(&installed.source),
            (None, None) => None,
        }
    }

    pub fn installed_label(&self) -> Option<String> {
        self.installed.as_ref().map(Installed::label)
    }

    pub fn available_label(&self) -> Option<String> {
        self.available.map(Available::label)
    }

    /// For an outdated skill: what an update would install, with the CHANGELOG entries it brings.
    pub fn pending(&self) -> Result<Option<Pending<'s, 'a>>> {
        let (Status::Outdated, Some(available), Some(installed), Some(key)) =
            (self.status(), self.available, &self.installed, &self.key)
        else {
            return Ok(None);
        };
        // fefou-ai-kit's skills are reviewed before they are merged; others' are not.
        let files = (available.source.prefix() != DEFAULT_SOURCE)
            .then(|| review::compare(&self.dir, &available.skill.dir, &available.name))
            .transpose()
            .unwrap_or_else(|e| {
                ui::warn(&format!("cannot compare the files of {}: {e:#}", self.name));
                None
            });
        Ok(Some(Pending {
            available,
            key: key.clone(),
            installed: installed.clone(),
            modified: self.modified,
            changes: changes(available, installed)?,
            files,
        }))
    }
}

/// Whether the source has a newer version than the installed one.
fn is_newer(available: &Available, installed: &Installed) -> bool {
    match available.source.config.track {
        Track::Frontmatter => available.version() > installed.version.as_ref(),
        Track::Tree | Track::Tag => available.revision != installed.revision,
    }
}

/// The CHANGELOG entries newer than the installed version. fefou-ai-kit requires one in each
/// skill; other repos rarely have one fak can read, so for them a missing or unreadable one
/// means no entries, whatever the source's track.
fn changes(available: &Available, installed: &Installed) -> Result<Vec<Entry>> {
    let Some(version) = &installed.version else {
        return Ok(Vec::new());
    };
    match available.skill.changelog() {
        Ok(changelog) => Ok(changelog.newer_than(version).to_vec()),
        Err(e) if available.source.prefix() == DEFAULT_SOURCE => Err(e.into()),
        Err(_) => Ok(Vec::new()),
    }
}

/// An update waiting to happen.
pub struct Pending<'s, 'a> {
    /// The new version, in its source.
    pub available: &'s Available<'a>,
    /// The state key it is installed under now.
    pub key: String,
    /// What is installed now.
    pub installed: Installed,
    pub modified: bool,
    /// CHANGELOG entries newer than the installed version, newest first.
    pub changes: Vec<Entry>,
    /// For a skill from another source: the files the update adds, changes or removes.
    pub files: Option<FileChanges>,
}

impl Pending<'_, '_> {
    /// Whether `other` brings the same changes from the same starting point, in another scope.
    pub fn same_update(&self, other: &Self) -> bool {
        self.name() == other.name()
            && self.key == other.key
            && self.installed.label() == other.installed.label()
            && self.installed.commit == other.installed.commit
            && self.installed.pinned == other.installed.pinned
            && self.modified == other.modified
            && self.files == other.files
    }

    /// The name it will be installed under.
    pub fn name(&self) -> &str {
        &self.available.name
    }
}

/// Every skill the sources offer or that is installed in `scope`, sorted by name.
pub fn collect<'s, 'a>(scope: &Scope, available: &'s [Available<'a>]) -> Result<Vec<Row<'s, 'a>>> {
    let state = State::load(&scope.state_path())?;
    let mut unmatched: Vec<&String> = state.skills.keys().collect();

    let mut rows: Vec<Row> = available
        .iter()
        .map(|skill| {
            // Its own name, or the record of the same skill from before prefixes.
            let key = state.skills.get_key_value(&skill.name).or_else(|| {
                state.skills.iter().find(|(_, i)| {
                    i.source == skill.source.prefix() && i.skill == skill.skill.name()
                })
            });
            let key = key.map(|(key, _)| key.clone());
            unmatched.retain(|k| Some(*k) != key.as_ref());
            row(scope, &state, skill.name.clone(), key, Some(skill))
        })
        .collect();

    for key in unmatched {
        rows.push(row(scope, &state, key.clone(), Some(key.clone()), None));
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}

fn row<'s, 'a>(
    scope: &Scope,
    state: &State,
    name: String,
    key: Option<String>,
    available: Option<&'s Available<'a>>,
) -> Row<'s, 'a> {
    let installed = key.as_ref().and_then(|k| state.skills.get(k)).cloned();
    let dir = scope.skill_dir(key.as_deref().unwrap_or(&name));
    let present = files::exists(&dir);
    let modified = match &installed {
        Some(i) if present => is_modified(&dir, &i.hash),
        _ => false,
    };
    Row {
        name,
        key,
        available,
        installed,
        dir,
        present,
        modified,
    }
}

/// The row a name designates: its installed name, its state key, or its name in its source
/// when only one row has it.
pub fn find<'r, 's, 'a>(rows: &'r [Row<'s, 'a>], name: &str) -> Option<&'r Row<'s, 'a>> {
    rows.iter()
        .find(|r| r.name == name || r.key.as_deref() == Some(name))
        .or_else(|| {
            let mut by_skill = rows.iter().filter(|r| {
                r.available.is_some_and(|a| a.skill.name() == name)
                    || r.installed.as_ref().is_some_and(|i| i.skill == name)
            });
            match (by_skill.next(), by_skill.next()) {
                (Some(one), None) => Some(one),
                _ => None,
            }
        })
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
