use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::SystemTime,
};

use anyhow::{Context, Result, bail};
use fak_core::{
    SKILLS_DIR,
    skill::{self, Skill},
};

/// The repo root (xtask lives in `crates/xtask`).
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repo root exists")
}

pub fn skills_dir() -> PathBuf {
    root().join(SKILLS_DIR)
}

pub fn evals_dir() -> PathBuf {
    root().join("evals")
}

/// All skills, or only the one named.
pub fn select(name: Option<&str>) -> Result<Vec<Skill>> {
    let skills = skill::discover(&skills_dir())?;
    let Some(name) = name else {
        return Ok(skills);
    };
    match skills.into_iter().find(|s| s.name() == name) {
        Some(skill) => Ok(vec![skill]),
        None => bail!("no skill named `{name}` in {SKILLS_DIR}/"),
    }
}

/// Today as `YYYY-MM-DD` (UTC), for CHANGELOG headings.
pub fn today() -> String {
    humantime::format_rfc3339_seconds(SystemTime::now()).to_string()[..10].to_owned()
}

/// Runs git in the repo root. Returns the raw output, whatever the exit code.
pub fn git(args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .context("cannot run git")
}

/// Fails with an install hint when `program` is not on PATH.
pub fn require(program: &str, install_hint: &str) -> Result<()> {
    match Command::new(program).arg("--version").output() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            bail!("`{program}` is not installed. Install it with:\n    {install_hint}")
        }
        _ => Ok(()),
    }
}
