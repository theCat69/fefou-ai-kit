//! A skill folder: `SKILL.md` (YAML frontmatter + instructions) and, in fefou-ai-kit, `CHANGELOG.md`.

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
    /// `metadata.version`. fefou-ai-kit skills must have one ([`Skill::require_version`]);
    /// skills from other repos often don't.
    pub version: Option<Version>,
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

        // A version that is there but invalid is an error, not "no version": it is a typo.
        let version = raw
            .metadata
            .version
            .map(|value| {
                Version::parse(value.trim())
                    .map_err(|source| ManifestError::BadVersion { value, source })
            })
            .transpose()?;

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

/// `SKILL.md` content with the frontmatter's `name:` set to `name`; everything else is kept
/// byte for byte. fak installs skills under a prefixed folder name, and the name must match it.
/// `None` when the frontmatter has no top-level `name:` line.
pub fn rewrite_name(content: &str, name: &str) -> Option<String> {
    let yaml = frontmatter(content).ok()?;
    // `frontmatter` returns a slice of `content`, so its offset locates it.
    let start = yaml.as_ptr() as usize - content.as_ptr() as usize;
    let mut offset = start;
    for line in yaml.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("name:") {
            let ending = &rest[rest.trim_end_matches(['\r', '\n']).len()..];
            let mut out = String::with_capacity(content.len() + name.len());
            out.push_str(&content[..offset]);
            out.push_str(&format!("name: {name}{ending}"));
            out.push_str(&content[offset + line.len()..]);
            return Some(out);
        }
        offset += line.len();
    }
    None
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

    pub fn version(&self) -> Option<&Version> {
        self.manifest.version.as_ref()
    }

    /// The version, for code that needs one: fefou-ai-kit skills always have it.
    pub fn require_version(&self) -> Result<&Version> {
        self.version().ok_or_else(|| Error::Manifest {
            path: self.dir.join(MANIFEST_FILE),
            source: ManifestError::MissingVersion,
        })
    }

    /// Reads and parses this skill's `CHANGELOG.md`.
    pub fn changelog(&self) -> Result<Changelog> {
        Changelog::load(&self.dir.join(CHANGELOG_FILE))
    }
}

/// Loads every skill under `root` ([`skill_dirs`]), sorted by name. Any of them failing to
/// load is an error: use [`skill_dirs`] and [`Skill::load`] to skip broken ones instead.
pub fn discover(root: &Path) -> Result<Vec<Skill>> {
    let mut skills = skill_dirs(root)?
        .iter()
        .map(|dir| Skill::load(dir))
        .collect::<Result<Vec<_>>>()?;
    skills.sort_by(|a, b| a.name().cmp(b.name()));
    Ok(skills)
}

/// The folders under `root` that hold a `SKILL.md`, at any depth, sorted by path:
/// other repos group skills in category folders (`skills/productivity/grilling`).
///
/// Hidden folders are skipped, and so are symlinks: following one could make fak copy any
/// folder on the machine. A skill folder's own subfolders are not searched.
pub fn skill_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).at(&dir)? {
            let entry = entry.at(&dir)?;
            let path = entry.path();
            // `file_type()` does not follow symlinks, unlike `Path::is_dir()`.
            let is_dir = entry.file_type().at(&path)?.is_dir();
            if !is_dir || entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if path.join(MANIFEST_FILE).is_file() {
                found.push(path);
            } else {
                pending.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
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
        assert_eq!(m.version, Some(Version::new(1, 2, 0)));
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
    fn version_is_optional_but_must_be_valid() {
        let no_version = "---\nname: a\ndescription: d\n---\n";
        assert_eq!(Manifest::parse(no_version).unwrap().version, None);

        let bad = "---\nname: a\ndescription: d\nmetadata:\n  version: v1\n---\n";
        assert!(matches!(
            Manifest::parse(bad),
            Err(ManifestError::BadVersion { .. })
        ));
    }

    #[test]
    fn rewrite_name_changes_only_the_name_line() {
        let out = rewrite_name(VALID, "fak-my-skill").unwrap();
        assert_eq!(out, VALID.replace("name: my-skill", "name: fak-my-skill"));
        assert_eq!(Manifest::parse(&out).unwrap().name, "fak-my-skill");

        let crlf = format!("\u{feff}{}", VALID.replace('\n', "\r\n"));
        let out = rewrite_name(&crlf, "x").unwrap();
        assert_eq!(out, crlf.replace("name: my-skill", "name: x"));

        // A `name:` nested in metadata or in the body is not the skill's name.
        let nested = "---\ndescription: d\nmetadata:\n  name: n\n---\nname: body\n";
        assert_eq!(rewrite_name(nested, "x"), None);
        assert_eq!(rewrite_name("no frontmatter", "x"), None);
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

    #[test]
    fn skill_dirs_searches_category_folders_but_not_inside_skills() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["eng/tdd", "eng/review", "solo", "solo/nested", ".hidden/x"] {
            let dir = tmp.path().join(dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(MANIFEST_FILE), "").unwrap();
        }
        fs::create_dir_all(tmp.path().join("empty/deeper")).unwrap();

        let found: Vec<_> = skill_dirs(tmp.path())
            .unwrap()
            .iter()
            .map(|d| d.strip_prefix(tmp.path()).unwrap().to_owned())
            .collect();
        let expected: Vec<PathBuf> = ["eng/review", "eng/tdd", "solo"].map(PathBuf::from).into();
        assert_eq!(found, expected);
    }

    #[test]
    fn require_version_names_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("a");
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join(MANIFEST_FILE),
            "---\nname: a\ndescription: d\n---\n",
        )
        .unwrap();

        let skill = Skill::load(&dir).unwrap();
        let err = skill.require_version().unwrap_err();
        assert!(matches!(
            err,
            Error::Manifest {
                source: ManifestError::MissingVersion,
                ..
            }
        ));
    }

    #[cfg(unix)]
    #[test]
    fn skill_dirs_skips_symlinked_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let (outside, root) = (tmp.path().join("outside"), tmp.path().join("skills"));
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(outside.join("SKILL.md"), VALID.replace("my-skill", "notes")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("notes")).unwrap();

        assert!(skill_dirs(&root).unwrap().is_empty());
    }
}
