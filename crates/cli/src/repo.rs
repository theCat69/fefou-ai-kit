//! The local cache of the skills repo: a shallow git clone kept up to date with the system `git`.
//!
//! Layout of the cache folder (`~/.cache/fefou-ai-kit` on Linux, `$FAK_CACHE_DIR` if set):
//! - `repo/`: the clone
//! - `last-fetch`: touched after each successful fetch, to skip fetching again for a while

use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail};
use fak_core::{
    SKILLS_DIR, files,
    skill::{self, Skill},
};

use crate::ui;

/// Where skills come from. `$FAK_REPO` overrides it (any URL or path `git clone` accepts).
pub const DEFAULT_REPO: &str = "https://github.com/theCat69/fefou-ai-kit.git";

/// `expect` message for a repo skill's version, which [`Repo::skills`] checked.
pub const VERSIONED: &str = "Repo::skills checks that every skill has a version";

/// A fetch younger than this is reused, so `fak list` stays instant.
const FRESH_FOR: Duration = Duration::from_secs(15 * 60);

pub struct Repo {
    dir: PathBuf,
    /// Commit the cached copy is at.
    pub commit: String,
}

impl Repo {
    /// Makes sure the cache exists and is recent (or fetches now if `refresh`).
    /// When a fetch fails but a cached copy exists, warns and goes on with it.
    pub fn sync(refresh: bool) -> Result<Self> {
        let url = repo_url()?;
        let cache = cache_dir()?;
        let dir = cache.join("repo");
        let marker = cache.join("last-fetch");

        let cloned_from_url = dir.join(".git").is_dir()
            && git(&dir, ["remote", "get-url", "origin"]).is_ok_and(|origin| origin == url);

        if !cloned_from_url {
            files::remove_if_exists(&dir)?;
            fs::create_dir_all(&cache)
                .with_context(|| format!("cannot create {}", cache.display()))?;
            ui::progress(&format!("Downloading skills from {url}"));
            git(
                &cache,
                [
                    "clone",
                    "--quiet",
                    "--depth",
                    "1",
                    "--", // a URL starting with `-` must not be read as an option
                    &url,
                    &dir.to_string_lossy(),
                ],
            )
            .context("cannot download the skills repo")?;
            touch(&marker)?;
        } else if refresh || !is_fresh(&marker) {
            match fetch(&dir) {
                Ok(()) => touch(&marker)?,
                Err(e) => ui::warn(&format!(
                    "could not update the skills repo, using the cached copy ({e:#})"
                )),
            }
        }

        let commit = git(&dir, ["rev-parse", "HEAD"])?;
        Ok(Self { dir, commit })
    }

    /// Every skill in the repo, sorted by name. Each has a version: fak compares them.
    pub fn skills(&self) -> Result<Vec<Skill>> {
        let skills = skill::discover(&self.dir.join(SKILLS_DIR))?;
        for skill in &skills {
            skill.require_version()?;
        }
        Ok(skills)
    }

    /// The skills with these names, in order; fails on the first unknown one.
    pub fn find<'a>(skills: &'a [Skill], names: &[String]) -> Result<Vec<&'a Skill>> {
        names
            .iter()
            .map(|name| {
                skills.iter().find(|s| s.name() == name).with_context(|| {
                    let known: Vec<_> = skills.iter().map(Skill::name).collect();
                    format!("unknown skill `{name}`; available: {}", known.join(", "))
                })
            })
            .collect()
    }
}

/// `$FAK_REPO`, else [`DEFAULT_REPO`].
///
/// A local folder is made absolute: git runs from the cache folder, where a relative path
/// means something else, and the origin check needs the same text from any working folder.
fn repo_url() -> Result<String> {
    let Ok(url) = env::var("FAK_REPO") else {
        return Ok(DEFAULT_REPO.to_owned());
    };
    let path = Path::new(&url);
    if !path.exists() {
        return Ok(url); // a URL (or a path git will reject with a clear message)
    }
    let absolute = absolute(path).with_context(|| format!("cannot resolve FAK_REPO {url}"))?;
    Ok(absolute.to_string_lossy().into_owned())
}

/// `..` and symlinks resolved, so the result is the same from any working folder.
#[cfg(not(windows))]
fn absolute(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// On Windows `canonicalize` returns `\\?\` paths, which git does not handle well; `absolute`
/// already resolves `..` there.
#[cfg(windows)]
fn absolute(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path)
}

/// Brings the clone to the remote's latest commit, dropping anything else.
fn fetch(dir: &Path) -> Result<()> {
    git(dir, ["fetch", "--quiet", "--depth", "1", "origin", "HEAD"])?;
    git(dir, ["reset", "--quiet", "--hard", "FETCH_HEAD"])?;
    git(dir, ["clean", "--quiet", "-fdx"])?;
    Ok(())
}

/// fak's cache folder: `$FAK_CACHE_DIR`, else e.g. `~/.cache/fefou-ai-kit` on Linux.
pub fn cache_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("FAK_CACHE_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::BaseDirs::new().context("cannot find your home folder")?;
    Ok(dirs.cache_dir().join("fefou-ai-kit"))
}

fn is_fresh(marker: &Path) -> bool {
    fs::metadata(marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < FRESH_FOR)
}

fn touch(marker: &Path) -> Result<()> {
    let file =
        fs::File::create(marker).with_context(|| format!("cannot write {}", marker.display()))?;
    file.set_modified(SystemTime::now())?;
    Ok(())
}

/// Runs `git` in `dir` and returns its trimmed stdout, or an error carrying git's stderr.
fn git<I, S>(dir: &Path, args: I) -> Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0") // never hang on a password prompt
        .output()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => {
                anyhow::anyhow!("fak needs `git`, which was not found in PATH")
            }
            _ => anyhow::Error::new(e).context("cannot run git"),
        })?;

    if !output.status.success() {
        bail!(
            "git failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
