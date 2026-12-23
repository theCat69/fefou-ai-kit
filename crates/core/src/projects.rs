//! The index of projects holding skills fak installed, for `fak list all`.
//!
//! It lists only the projects' root folders. What is installed in each stays in the project's
//! own state file ([`crate::state`]), so the two can't disagree on a version.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, error::IoContext, files};

/// File name of the index, inside fak's data folder.
pub const PROJECTS_FILE: &str = "projects.json";

/// Format version of the index.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projects {
    schema: u32,
    /// Root folders. A `BTreeSet` keeps them sorted and unique.
    #[serde(default, rename = "projects")]
    pub roots: BTreeSet<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectsError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(
        "schema {found} was written by a newer fak (this one reads up to {SCHEMA}); run `fak self-update`"
    )]
    NewerSchema { found: u32 },
}

impl Default for Projects {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            roots: BTreeSet::new(),
        }
    }
}

impl Projects {
    /// Reads the index; a missing file means no project is known yet.
    pub fn load(path: &Path) -> Result<Self> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).at(path),
        };
        Self::parse(&content).map_err(|source| Error::Projects {
            path: path.to_path_buf(),
            source,
        })
    }

    fn parse(content: &str) -> Result<Self, ProjectsError> {
        // Only the schema first: a newer layout may not fit `Projects` at all.
        #[derive(Deserialize)]
        struct Header {
            schema: u32,
        }
        let Header { schema } = serde_json::from_str(content)?;
        if schema > SCHEMA {
            return Err(ProjectsError::NewerSchema { found: schema });
        }
        Ok(serde_json::from_str(content)?)
    }

    /// Writes the index atomically. Fails on a folder name that is not valid Unicode, which
    /// JSON can't hold.
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut json = serde_json::to_string_pretty(self).map_err(|e| Error::Projects {
            path: path.to_path_buf(),
            source: e.into(),
        })?;
        json.push('\n');
        files::write_atomic(path, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_an_empty_index() {
        let tmp = tempfile::tempdir().unwrap();
        let index = Projects::load(&tmp.path().join(PROJECTS_FILE)).unwrap();
        assert_eq!(index, Projects::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("data").join(PROJECTS_FILE); // parent created by save

        let mut index = Projects::default();
        assert!(index.roots.insert("/b".into()));
        assert!(index.roots.insert("/a".into()));
        assert!(!index.roots.insert("/b".into()));
        index.save(&path).unwrap();

        assert_eq!(Projects::load(&path).unwrap(), index);
        let json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "schema": 1, "projects": ["/a", "/b"] })
        );
    }

    #[test]
    fn rejects_newer_schema_and_broken_json() {
        assert!(matches!(
            Projects::parse(r#"{"schema":2,"projects":{}}"#),
            Err(ProjectsError::NewerSchema { found: 2 })
        ));
        assert!(matches!(
            Projects::parse("nope"),
            Err(ProjectsError::Json(_))
        ));
    }
}
