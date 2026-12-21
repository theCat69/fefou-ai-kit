//! The JSON file recording what fak installed in one scope
//! (`~/.claude/fefou-ai-kit.json` for the user, `.claude/fefou-ai-kit.json` for a project).

use std::{collections::BTreeMap, fs, io, path::Path};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::{DEFAULT_SOURCE, Error, Result, error::IoContext};

/// File name of the state file, inside the scope's `.claude` folder.
pub const STATE_FILE: &str = "fefou-ai-kit.json";

/// Format version of the state file. Bump it (and migrate in [`State::parse`]) when the
/// layout changes.
///
/// - 1: fefou-ai-kit skills only, keyed by their name.
/// - 2: skills from several sources, keyed by their installed (prefixed) name.
pub const SCHEMA: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub schema: u32,
    /// Installed skills by folder name. A `BTreeMap` keeps the file sorted, so diffs stay readable.
    #[serde(default)]
    pub skills: BTreeMap<String, Installed>,
}

/// One installed skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    /// Prefix of the source it came from ([`DEFAULT_SOURCE`] for fefou-ai-kit).
    pub source: String,
    /// Its name in the source, without the prefix.
    pub skill: String,
    /// `metadata.version`, when the skill has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    /// Git tree hash of the skill folder in its source: it changes only when the skill does.
    /// Empty for skills installed before schema 2.
    #[serde(default)]
    pub revision: String,
    /// Repo commit the skill was installed from.
    pub commit: String,
    /// Hash of the installed files, to detect local edits before an update.
    pub hash: String,
    /// RFC 3339 timestamp.
    pub installed_at: String,
    /// Excluded from `fak update --all`.
    #[serde(default)]
    pub pinned: bool,
    /// The version this one replaced; its files are kept for `fak rollback`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<Backup>,
}

/// An earlier install of a skill, kept so `fak rollback` can bring it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    #[serde(default)]
    pub revision: String,
    pub commit: String,
    pub hash: String,
    pub installed_at: String,
}

impl Installed {
    /// This install as a backup record (pin and older backups are not part of it).
    pub fn to_backup(&self) -> Backup {
        Backup {
            version: self.version.clone(),
            revision: self.revision.clone(),
            commit: self.commit.clone(),
            hash: self.hash.clone(),
            installed_at: self.installed_at.clone(),
        }
    }

    /// The version to show: `1.2.0`, or the short revision for a skill without one.
    pub fn label(&self) -> String {
        label(self.version.as_ref(), &self.revision)
    }
}

impl Backup {
    pub fn label(&self) -> String {
        label(self.version.as_ref(), &self.revision)
    }
}

/// `metadata.version` if there is one, else the first 7 characters of the revision,
/// as git shortens commit ids.
pub fn label(version: Option<&Version>, revision: &str) -> String {
    match version {
        Some(version) => version.to_string(),
        None => revision.get(..7).unwrap_or(revision).to_owned(),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(
        "schema {found} was written by a newer fak (this one reads up to {SCHEMA}); run `fak self-update`"
    )]
    NewerSchema { found: u32 },
}

impl Default for State {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            skills: BTreeMap::new(),
        }
    }
}

impl State {
    /// Reads the state file; a missing file means nothing is installed yet.
    pub fn load(path: &Path) -> Result<Self> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).at(path),
        };
        Self::parse(&content).map_err(|source| Error::State {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Parses a state file of any schema up to [`SCHEMA`], migrating older ones.
    /// The migrated layout is written back by the next [`State::save`].
    pub fn parse(content: &str) -> Result<Self, StateError> {
        let mut json: serde_json::Value = serde_json::from_str(content)?;
        let schema = json["schema"].as_u64().unwrap_or(0);
        if schema > u64::from(SCHEMA) {
            return Err(StateError::NewerSchema {
                found: u32::try_from(schema).unwrap_or(u32::MAX),
            });
        }
        if schema == 1 {
            migrate_from_1(&mut json);
        }
        Ok(serde_json::from_value(json)?)
    }

    /// Writes the file atomically: to a temp file next to it, then renamed over it,
    /// so a crash never leaves a half-written state file.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).at(parent)?;
        }
        let mut json = serde_json::to_string_pretty(self).expect("State always serializes");
        json.push('\n');

        let tmp = path.with_file_name(format!("{STATE_FILE}.tmp"));
        fs::write(&tmp, json).at(&tmp)?;
        fs::rename(&tmp, path).at(path)
    }
}

/// Schema 1 only had fefou-ai-kit skills, keyed by their own name. They keep that key (and
/// folder) until their next update renames them with the prefix.
fn migrate_from_1(json: &mut serde_json::Value) {
    if let Some(skills) = json["skills"].as_object_mut() {
        for (name, skill) in skills.iter_mut() {
            if let Some(skill) = skill.as_object_mut() {
                skill.insert("source".into(), DEFAULT_SOURCE.into());
                skill.insert("skill".into(), name.clone().into());
            }
        }
    }
    json["schema"] = SCHEMA.into();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(version: &str) -> Installed {
        Installed {
            source: "fak".into(),
            skill: "x".into(),
            version: Some(Version::parse(version).unwrap()),
            revision: "0123456789abcdef".into(),
            commit: "abc123".into(),
            hash: "sha256:00".into(),
            installed_at: "2026-12-20T10:00:00Z".into(),
            pinned: false,
            previous: None,
        }
    }

    #[test]
    fn missing_file_is_empty_state() {
        let tmp = tempfile::tempdir().unwrap();
        let state = State::load(&tmp.path().join(STATE_FILE)).unwrap();
        assert_eq!(state, State::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(".claude").join(STATE_FILE); // parent created by save

        let mut state = State::default();
        state.skills.insert("b-skill".into(), installed("1.0.0"));
        state.skills.insert("a-skill".into(), installed("0.2.1"));
        state.save(&path).unwrap();

        assert_eq!(State::load(&path).unwrap(), state);
        assert!(!path.with_file_name(format!("{STATE_FILE}.tmp")).exists());

        let json = fs::read_to_string(&path).unwrap();
        assert!(json.find("a-skill").unwrap() < json.find("b-skill").unwrap());
    }

    #[test]
    fn pinned_defaults_to_false() {
        let json = r#"{"schema":2,"skills":{"x":{"source":"fak","skill":"x","commit":"c","hash":"h","installed_at":"t"}}}"#;
        assert!(!State::parse(json).unwrap().skills["x"].pinned);
    }

    #[test]
    fn migrates_schema_1() {
        let json = r#"{"schema":1,"skills":{"alpha":{"version":"1.0.0","commit":"c","hash":"h","installed_at":"t","pinned":true,
            "previous":{"version":"0.9.0","commit":"b","hash":"g","installed_at":"s"}}}}"#;
        let state = State::parse(json).unwrap();
        assert_eq!(state.schema, SCHEMA);

        let alpha = &state.skills["alpha"];
        assert_eq!(
            (alpha.source.as_str(), alpha.skill.as_str()),
            ("fak", "alpha")
        );
        assert_eq!(alpha.version, Some(Version::new(1, 0, 0)));
        assert_eq!(alpha.revision, "");
        assert!(alpha.pinned);
        assert_eq!(alpha.previous.as_ref().unwrap().label(), "0.9.0");
    }

    #[test]
    fn label_falls_back_to_the_short_revision() {
        let mut skill = installed("1.0.0");
        assert_eq!(skill.label(), "1.0.0");
        skill.version = None;
        assert_eq!(skill.label(), "0123456");
        assert_eq!(label(None, "abc"), "abc");
    }

    #[test]
    fn previous_is_optional_and_round_trips() {
        let mut skill = installed("1.1.0");
        skill.previous = Some(installed("1.0.0").to_backup());
        let mut state = State::default();
        state.skills.insert("x".into(), skill);

        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(State::parse(&json).unwrap(), state);

        state.skills.get_mut("x").unwrap().previous = None;
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("previous"), "{json}");
    }

    #[test]
    fn rejects_newer_schema() {
        assert!(matches!(
            State::parse(r#"{"schema":3}"#),
            Err(StateError::NewerSchema { found: 3 })
        ));
    }
}
