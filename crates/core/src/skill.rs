//! A skill folder: `SKILL.md` (YAML frontmatter + instructions) and `CHANGELOG.md`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use semver::Version;
use serde::Deserialize;

use crate::{Error, Result, changelog::Changelog, error::IoContext};

pub const MANIFEST_FILE: &str = "SKILL.md";
pub const CHANGELOG_FILE: &str = "CHANGELOG.md";

const MAX_NAME_LEN: usize = 64;
const MAX_DESCRIPTION_LEN: usize = 1024;

/// What fak needs from the `SKILL.md` frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub description: String,
    pub version: Version,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("missing frontmatter: the file must start with a `---` line")]
    MissingFrontmatter,
    #[error("unterminated frontmatter: no closing `---` line")]
    UnterminatedFrontmatter,
    #[error("invalid frontmatter YAML: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error(
        "invalid name {0:?}: use 1-{MAX_NAME_LEN} lowercase letters, digits and single hyphens, not at the start or end"
    )]
    BadName(String),
    #[error("name {name:?} does not match the folder name {dir:?}")]
    NameMismatch { name: String, dir: String },
    #[error("description is empty")]
    EmptyDescription,
    #[error("description is longer than {MAX_DESCRIPTION_LEN} characters")]
    DescriptionTooLong,
    #[error("missing `metadata.version`")]
    MissingVersion,
    #[error("invalid `metadata.version` {value:?}: {source}")]
    BadVersion {
        value: String,
        #[source]
        source: semver::Error,
    },
}

/// The frontmatter as written. Unknown keys (`allowed-tools`, other `metadata` entries…) are ignored.
#[derive(Deserialize)]
struct RawFrontmatter {
    name: String,
    description: String,
    #[serde(default)]
    metadata: RawMetadata,
}

#[derive(Deserialize, Default)]
struct RawMetadata {
    version: Option<String>,
}

impl Manifest {
    /// Parses the frontmatter of a `SKILL.md` file's content.
    pub fn parse(content: &str) -> Result<Self, ManifestError> {
        let raw: RawFrontmatter = serde_yaml_ng::from_str(frontmatter(content)?)?;

        validate_name(&raw.name)?;

        let description = raw.description.trim();
        if description.is_empty() {
            return Err(ManifestError::EmptyDescription);
        }
        if description.chars().count() > MAX_DESCRIPTION_LEN {
            return Err(ManifestError::DescriptionTooLong);
        }

        let value = raw.metadata.version.ok_or(ManifestError::MissingVersion)?;
        let version = Version::parse(value.trim())
            .map_err(|source| ManifestError::BadVersion { value, source })?;

        Ok(Self {
            name: raw.name,
            description: description.to_owned(),
            version,
        })
    }
}

/// Returns the YAML between the opening and closing `---` lines.
fn frontmatter(content: &str) -> Result<&str, ManifestError> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content); // UTF-8 BOM
    let mut lines = content.split_inclusive('\n');

    let first = lines.next().ok_or(ManifestError::MissingFrontmatter)?;
    if first.trim_end() != "---" {
        return Err(ManifestError::MissingFrontmatter);
    }

    let start = first.len();
    let mut end = start;
    for line in lines {
        if line.trim_end() == "---" {
            return Ok(&content[start..end]);
        }
        end += line.len();
    }
    Err(ManifestError::UnterminatedFrontmatter)
}

/// Skill names follow the Agent Skills rules: `my-skill-2`, not `My_Skill` or `-x` or `a--b`.
pub fn validate_name(name: &str) -> Result<(), ManifestError> {
    let valid = (1..=MAX_NAME_LEN).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--");
    if valid {
        Ok(())
    } else {
        Err(ManifestError::BadName(name.to_owned()))
    }
}

/// A skill folder on disk with its parsed manifest.
#[derive(Debug, Clone)]
pub struct Skill {
    pub manifest: Manifest,
    pub dir: PathBuf,
}

impl Skill {
    /// Loads `<dir>/SKILL.md`. The skill name must match the folder name.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST_FILE);
        let content = fs::read_to_string(&path).at(&path)?;
        let invalid = |source| Error::Manifest {
            path: path.clone(),
            source,
        };

        let manifest = Manifest::parse(&content).map_err(invalid)?;

        let dir_name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if manifest.name != dir_name {
            return Err(invalid(ManifestError::NameMismatch {
                name: manifest.name,
                dir: dir_name.to_owned(),
            }));
        }

        Ok(Self {
            manifest,
            dir: dir.to_path_buf(),
        })
    }

    pub fn name(&self) -> &str {
        &self.manifest.name
    }

    pub fn version(&self) -> &Version {
        &self.manifest.version
    }

    /// Reads and parses this skill's `CHANGELOG.md`.
    pub fn changelog(&self) -> Result<Changelog> {
        Changelog::load(&self.dir.join(CHANGELOG_FILE))
    }
}

/// Loads every skill folder directly under `root`, sorted by name.
/// Hidden entries and plain files are skipped; any other folder must be a valid skill.
/// A symlink is refused: it could make fak copy any folder on the machine.
pub fn discover(root: &Path) -> Result<Vec<Skill>> {
    let mut skills = Vec::new();
    for entry in fs::read_dir(root).at(root)? {
        let entry = entry.at(root)?;
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        let path = entry.path();
        // `file_type()` does not follow symlinks, unlike `Path::is_dir()`.
        let kind = entry.file_type().at(&path)?;
        if hidden || kind.is_file() {
            continue;
        }
        if !kind.is_dir() {
            return Err(Error::Symlink { path });
        }
        skills.push(Skill::load(&path)?);
    }
    skills.sort_by(|a, b| a.name().cmp(b.name()));
    Ok(skills)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "---
name: my-skill
description: Does a thing. Use when things.
allowed-tools: Read
metadata:
  version: 1.2.0
  author: fefou
---

# My skill
";

    #[test]
    fn parses_valid_frontmatter() {
        let m = Manifest::parse(VALID).unwrap();
        assert_eq!(m.name, "my-skill");
        assert_eq!(m.description, "Does a thing. Use when things.");
        assert_eq!(m.version, Version::new(1, 2, 0));
    }

    #[test]
    fn accepts_crlf_and_bom() {
        let content = format!("\u{feff}{}", VALID.replace('\n', "\r\n"));
        assert_eq!(Manifest::parse(&content).unwrap().name, "my-skill");
    }

    #[test]
    fn rejects_missing_or_unterminated_frontmatter() {
        assert!(matches!(
            Manifest::parse("# no frontmatter"),
            Err(ManifestError::MissingFrontmatter)
        ));
        assert!(matches!(
            Manifest::parse("---\nname: x\n"),
            Err(ManifestError::UnterminatedFrontmatter)
        ));
    }

    #[test]
    fn rejects_missing_or_bad_version() {
        let no_version = "---\nname: a\ndescription: d\n---\n";
        assert!(matches!(
            Manifest::parse(no_version),
            Err(ManifestError::MissingVersion)
        ));

        let bad = "---\nname: a\ndescription: d\nmetadata:\n  version: v1\n---\n";
        assert!(matches!(
            Manifest::parse(bad),
            Err(ManifestError::BadVersion { .. })
        ));
    }

    #[test]
    fn rejects_empty_description() {
        let content = "---\nname: a\ndescription: '  '\nmetadata:\n  version: 1.0.0\n---\n";
        assert!(matches!(
            Manifest::parse(content),
            Err(ManifestError::EmptyDescription)
        ));
    }

    #[test]
    fn validates_names() {
        for ok in ["a", "my-skill", "skill-2", &"a".repeat(64)] {
            assert!(validate_name(ok).is_ok(), "{ok:?} should be valid");
        }
        for bad in [
            "",
            "My-Skill",
            "my_skill",
            "-a",
            "a-",
            "a--b",
            &"a".repeat(65),
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?} should be invalid");
        }
    }

    #[test]
    fn load_checks_folder_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("other-name");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(MANIFEST_FILE), VALID).unwrap();

        let err = Skill::load(&dir).unwrap_err();
        assert!(matches!(
            err,
            Error::Manifest {
                source: ManifestError::NameMismatch { .. },
                ..
            }
        ));
    }

    #[test]
    fn discover_loads_sorted_skills_and_skips_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["zeta", "alpha"] {
            let dir = tmp.path().join(name);
            fs::create_dir(&dir).unwrap();
            fs::write(
                dir.join(MANIFEST_FILE),
                format!("---\nname: {name}\ndescription: d\nmetadata:\n  version: 0.1.0\n---\n"),
            )
            .unwrap();
        }
        fs::create_dir(tmp.path().join(".git")).unwrap();
        fs::write(tmp.path().join("README.md"), "").unwrap();

        let names: Vec<_> = discover(tmp.path())
            .unwrap()
            .iter()
            .map(|s| s.name().to_owned())
            .collect();
        assert_eq!(names, ["alpha", "zeta"]);
    }

    #[cfg(unix)]
    #[test]
    fn discover_refuses_a_symlinked_skill_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let (outside, root) = (tmp.path().join("outside"), tmp.path().join("skills"));
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(outside.join("SKILL.md"), VALID.replace("my-skill", "notes")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("notes")).unwrap();

        assert!(matches!(discover(&root), Err(Error::Symlink { .. })));
    }
}
