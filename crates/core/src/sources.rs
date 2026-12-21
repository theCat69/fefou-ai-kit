//! Other git repositories fak installs skills from ("sources"), as listed in `sources.json`.
//!
//! fefou-ai-kit itself is the default source, prefix [`DEFAULT_SOURCE`]; it is not listed.
//! Its `sources.json` lists the others, and a user file with the same format can add one,
//! replace one (same prefix) or disable one.

use std::{
    collections::HashSet,
    fs, io,
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};

use crate::{DEFAULT_SOURCE, Error, Result, error::IoContext, skill::validate_name};

/// File name of the source list, at the root of fefou-ai-kit and in fak's config folder.
pub const SOURCES_FILE: &str = "sources.json";

/// Prefixes stay short: they are typed in front of every skill name.
pub const MAX_PREFIX_LEN: usize = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesFile {
    #[serde(default)]
    pub sources: Vec<SourceConfig>,
}

/// One source. Unknown keys are refused, so a typo like `includes` is not silently ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceConfig {
    /// Put in front of each skill name: `matt` installs `grilling` as `matt-grilling`.
    pub prefix: String,
    /// Anything `git clone` accepts.
    pub url: String,
    #[serde(default)]
    pub track: Track,
    /// Folder of the repo searched for skills, at any depth.
    #[serde(default = "default_path")]
    pub path: String,
    /// Only these skills (by their name in the source). Empty: all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<String>,
    /// All skills but these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
    /// In the user file: hide a source the repo lists.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

/// How fak follows a source and tells that a skill changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    /// The default branch; a skill is newer when its `metadata.version` is higher.
    /// Needs a version in every skill, and a CHANGELOG to show what changed.
    Frontmatter,
    /// The default branch; a skill changed when its folder's git tree hash did.
    #[default]
    Tree,
    /// The highest semver tag; a skill changed when its folder's git tree hash did.
    Tag,
}

fn default_path() -> String {
    crate::SKILLS_DIR.to_owned()
}

#[derive(Debug, thiserror::Error)]
pub enum SourcesError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(
        "invalid prefix {0:?}: use 1-{MAX_PREFIX_LEN} lowercase letters, digits and single hyphens"
    )]
    BadPrefix(String),
    #[error("prefix {DEFAULT_SOURCE:?} is reserved for fefou-ai-kit's own skills")]
    ReservedPrefix,
    #[error("prefix {0:?} is used by two sources")]
    DuplicatePrefix(String),
    #[error("source {0:?} has no url")]
    MissingUrl(String),
    #[error("source {0:?} has both `include` and `exclude`: use one")]
    BothFilters(String),
    #[error("source {prefix:?} filters an invalid skill name {name:?}")]
    BadSkillName { prefix: String, name: String },
    #[error("source {0:?} has an invalid path: use a folder inside the repo, like `skills`")]
    BadPath(String),
}

impl SourcesFile {
    /// Reads and checks a source list; a missing file lists nothing.
    pub fn load(path: &Path) -> Result<Self> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).at(path),
        };
        Self::parse(&content).map_err(|source| Error::Sources {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn parse(content: &str) -> Result<Self, SourcesError> {
        let file: Self = serde_json::from_str(content)?;
        let mut seen = HashSet::new();
        for source in &file.sources {
            source.check()?;
            if !seen.insert(source.prefix.as_str()) {
                return Err(SourcesError::DuplicatePrefix(source.prefix.clone()));
            }
        }
        Ok(file)
    }

    /// The repo's sources with the user's applied: a user source replaces the repo's one with
    /// the same prefix, or is added after them. Disabled sources are left out.
    pub fn merge(repo: Self, user: Self) -> Vec<SourceConfig> {
        let mut sources = repo.sources;
        for mine in user.sources {
            match sources.iter_mut().find(|s| s.prefix == mine.prefix) {
                Some(theirs) => *theirs = mine,
                None => sources.push(mine),
            }
        }
        sources.retain(|s| !s.disabled);
        sources
    }
}

impl SourceConfig {
    fn check(&self) -> Result<(), SourcesError> {
        let prefix = &self.prefix;
        if prefix == DEFAULT_SOURCE {
            return Err(SourcesError::ReservedPrefix);
        }
        if prefix.len() > MAX_PREFIX_LEN || validate_name(prefix).is_err() {
            return Err(SourcesError::BadPrefix(prefix.clone()));
        }
        if self.url.trim().is_empty() {
            return Err(SourcesError::MissingUrl(prefix.clone()));
        }
        if !self.include.is_empty() && !self.exclude.is_empty() {
            return Err(SourcesError::BothFilters(prefix.clone()));
        }
        if let Some(name) = self
            .include
            .iter()
            .chain(&self.exclude)
            .find(|name| validate_name(name).is_err())
        {
            return Err(SourcesError::BadSkillName {
                prefix: prefix.clone(),
                name: name.clone(),
            });
        }
        // Only plain folder names: `..` or an absolute path would leave the clone.
        let path = Path::new(&self.path);
        if self.path.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(SourcesError::BadPath(prefix.clone()));
        }
        Ok(())
    }

    /// Whether the filters let this skill (its name in the source) through.
    pub fn wants(&self, skill: &str) -> bool {
        let listed = |names: &[String]| names.iter().any(|n| n == skill);
        if !self.include.is_empty() {
            listed(&self.include)
        } else {
            !listed(&self.exclude)
        }
    }
}

/// The folder name a skill is installed under: `prefix-skill`, or `skill` alone when it
/// already starts with the prefix (`flawless-ui-ux` from source `flawless`).
/// `None` when the result is not a valid skill name (too long).
pub fn installed_name(prefix: &str, skill: &str) -> Option<String> {
    let name = if skill == prefix || skill.starts_with(&format!("{prefix}-")) {
        skill.to_owned()
    } else {
        format!("{prefix}-{skill}")
    };
    validate_name(&name).is_ok().then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATT: &str = r#"{"sources": [
        {"prefix": "matt", "url": "https://github.com/mattpocock/skills", "include": ["grilling"]},
        {"prefix": "flawless", "url": "https://github.com/smokeeaasd/flawless-ui-ux", "track": "tag"}
    ]}"#;

    fn source(json: &str) -> Result<SourcesFile, SourcesError> {
        SourcesFile::parse(&format!(r#"{{"sources": [{json}]}}"#))
    }

    #[test]
    fn parses_with_defaults() {
        let file = SourcesFile::parse(MATT).unwrap();
        let [matt, flawless] = &file.sources[..] else {
            panic!("{file:?}")
        };
        assert_eq!(matt.track, Track::Tree);
        assert_eq!(matt.path, "skills");
        assert_eq!(matt.include, ["grilling"]);
        assert_eq!(flawless.track, Track::Tag);
        assert!(!flawless.disabled);
    }

    #[test]
    fn missing_file_lists_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let file = SourcesFile::load(&tmp.path().join(SOURCES_FILE)).unwrap();
        assert!(file.sources.is_empty());
    }

    #[test]
    fn rejects_bad_sources() {
        let cases = [
            (r#"{"prefix": "fak", "url": "u"}"#, "reserved"),
            (r#"{"prefix": "Matt", "url": "u"}"#, "invalid prefix"),
            (
                r#"{"prefix": "a-very-long-prefix-indeed", "url": "u"}"#,
                "invalid prefix",
            ),
            (r#"{"prefix": "m", "url": " "}"#, "no url"),
            (
                r#"{"prefix": "m", "url": "u", "include": ["a"], "exclude": ["b"]}"#,
                "both",
            ),
            (
                r#"{"prefix": "m", "url": "u", "include": ["Bad_Name"]}"#,
                "invalid skill name",
            ),
            (r#"{"prefix": "m", "url": "u", "path": "../x"}"#, "path"),
            (r#"{"prefix": "m", "url": "u", "path": "/etc"}"#, "path"),
            (
                r#"{"prefix": "m", "url": "u", "includes": ["a"]}"#,
                "unknown field",
            ),
            (
                r#"{"prefix": "m", "url": "u", "track": "main"}"#,
                "unknown variant",
            ),
        ];
        for (json, expected) in cases {
            let err = source(json).unwrap_err().to_string();
            assert!(err.contains(expected), "{json}: {err}");
        }
        let twice = source(r#"{"prefix": "m", "url": "u"}, {"prefix": "m", "url": "v"}"#);
        assert!(matches!(twice, Err(SourcesError::DuplicatePrefix(_))));
    }

    #[test]
    fn user_sources_replace_add_and_disable() {
        let repo = SourcesFile::parse(MATT).unwrap();
        let user = SourcesFile::parse(
            r#"{"sources": [
                {"prefix": "matt", "url": "https://github.com/mattpocock/skills", "include": ["grilling", "tdd"]},
                {"prefix": "flawless", "url": "x", "disabled": true},
                {"prefix": "mine", "url": "git@example.com:me/skills.git"}
            ]}"#,
        )
        .unwrap();

        let merged = SourcesFile::merge(repo, user);
        let prefixes: Vec<_> = merged.iter().map(|s| s.prefix.as_str()).collect();
        assert_eq!(prefixes, ["matt", "mine"]);
        assert_eq!(merged[0].include, ["grilling", "tdd"]);
    }

    #[test]
    fn filters() {
        let file = SourcesFile::parse(MATT).unwrap();
        let (matt, flawless) = (&file.sources[0], &file.sources[1]);
        assert!(matt.wants("grilling"));
        assert!(!matt.wants("tdd"));
        assert!(flawless.wants("anything"));

        let excluding = source(r#"{"prefix": "m", "url": "u", "exclude": ["tdd"]}"#).unwrap();
        assert!(!excluding.sources[0].wants("tdd"));
        assert!(excluding.sources[0].wants("grilling"));
    }

    #[test]
    fn installed_names() {
        assert_eq!(installed_name("matt", "grilling").unwrap(), "matt-grilling");
        assert_eq!(
            installed_name("flawless", "flawless-ui-ux").unwrap(),
            "flawless-ui-ux"
        );
        assert_eq!(installed_name("fak", "fak").unwrap(), "fak");
        // `fakir` does not start with the prefix `fak-`.
        assert_eq!(installed_name("fak", "fakir").unwrap(), "fak-fakir");
        assert_eq!(installed_name("fak", &"a".repeat(61)), None);
    }
}
