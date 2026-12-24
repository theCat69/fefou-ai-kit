//! Where skills get installed: for the user (`~/.claude`) or for the current project (`<root>/.claude`).

use std::{
    env,
    fmt::{self, Display},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use fak_core::state::STATE_FILE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    User,
    Project,
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub kind: Kind,
    /// The `.claude` folder of this scope.
    pub claude_dir: PathBuf,
}

impl Scope {
    pub fn resolve(project: bool) -> Result<Self> {
        if project {
            let cwd = env::current_dir().context("cannot read the current folder")?;
            Ok(Self::project_at(&project_root(&cwd)))
        } else {
            Self::user()
        }
    }

    pub fn user() -> Result<Self> {
        Ok(Self {
            kind: Kind::User,
            claude_dir: user_claude_dir()?,
        })
    }

    /// The scope of the project whose root folder is `root`.
    pub fn project_at(root: &Path) -> Self {
        Self {
            kind: Kind::Project,
            claude_dir: root.join(".claude"),
        }
    }

    /// The folder holding this scope's `.claude`: for a project, its root.
    pub fn root(&self) -> &Path {
        self.claude_dir.parent().unwrap_or(&self.claude_dir)
    }

    /// How to name this scope among several: a project by its root folder.
    pub fn place(&self) -> String {
        match self.kind {
            Kind::User => self.to_string(),
            Kind::Project => self.root().display().to_string(),
        }
    }

    /// Whether both are the same folder on disk, even reached through different paths: a
    /// symlink, or another case on Windows.
    pub fn same_folder(&self, other: &Self) -> bool {
        // A folder that doesn't exist can't be resolved: compare its path as written.
        let real = |dir: &Path| dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        real(&self.claude_dir) == real(&other.claude_dir)
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.claude_dir.join("skills")
    }

    pub fn state_path(&self) -> PathBuf {
        self.claude_dir.join(STATE_FILE)
    }

    pub fn skill_dir(&self, name: &str) -> PathBuf {
        self.skills_dir().join(name)
    }

    /// fak's own working folder in this scope (staging and backups).
    /// Outside `skills/`, so Claude Code never loads a staged copy or a backup as a skill.
    /// Inside `.claude`, so it is on the same disk and renames stay atomic.
    pub fn work_dir(&self) -> PathBuf {
        self.claude_dir.join("fefou-ai-kit")
    }

    pub fn staging_dir(&self) -> PathBuf {
        self.work_dir().join("staging")
    }

    pub fn backup_dir(&self, name: &str) -> PathBuf {
        self.work_dir().join("backups").join(name)
    }
}

impl Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind {
            Kind::User => "user",
            Kind::Project => "project",
        };
        write!(f, "{kind} scope ({})", self.skills_dir().display())
    }
}

/// `$CLAUDE_CONFIG_DIR` if set (Claude Code honours it too), else `~/.claude`.
fn user_claude_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::BaseDirs::new().context("cannot find your home folder")?;
    Ok(dirs.home_dir().join(".claude"))
}

/// The nearest folder holding `.git`, starting from `start`; `start` itself if there is none.
/// So `fak install --project` from a sub-folder still installs at the project root.
fn project_root(start: &Path) -> PathBuf {
    start
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(start)
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_root_is_nearest_git_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let sub = root.join("a/b");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();

        assert_eq!(project_root(&sub), root);
        assert_eq!(project_root(tmp.path()), tmp.path());
    }
}
