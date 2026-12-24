//! Where skills come from: fefou-ai-kit (the default source, prefix `fak`) and the other git
//! repos listed in its `sources.json` and in the user's. Each one is a shallow clone in the
//! cache, kept up to date with the system `git`.
//!
//! Layout of the cache folder (`~/.cache/fefou-ai-kit` on Linux, `$FAK_CACHE_DIR` if set):
//! - `repo/`, `last-fetch`: fefou-ai-kit's clone, and the time of its last successful fetch
//! - `sources/<prefix>/repo/`, `sources/<prefix>/last-fetch`: the same for each other source

use std::{
    collections::{HashMap, HashSet},
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail};
use fak_core::{
    DEFAULT_SOURCE, SKILLS_DIR, Version, files,
    skill::{self, Skill},
    sources::{self, SOURCES_FILE, SourceConfig, SourcesFile, Track},
    state::label,
};

use crate::ui;

/// fefou-ai-kit. `$FAK_REPO` overrides it (any URL or path `git clone` accepts).
pub const DEFAULT_REPO: &str = "https://github.com/theCat69/fefou-ai-kit.git";

/// A fetch younger than this is reused, so `fak list` stays instant.
const FRESH_FOR: Duration = Duration::from_secs(15 * 60);

/// One source, synced into the cache.
pub struct Source {
    pub config: SourceConfig,
    dir: PathBuf,
    /// Commit the cached copy is at.
    pub commit: String,
}

/// A skill a source offers, under the name fak installs it as.
pub struct Available<'a> {
    /// Folder name once installed: the source's prefix and the skill's name.
    pub name: String,
    pub skill: Skill,
    pub source: &'a Source,
    /// Git tree hash of the skill folder: it changes only when the skill does.
    pub revision: String,
}

impl Available<'_> {
    pub fn version(&self) -> Option<&Version> {
        self.skill.version()
    }

    /// The version, or the short revision for a skill without one.
    pub fn label(&self) -> String {
        label(self.version(), &self.revision)
    }
}

/// Every source, synced.
pub struct Catalog {
    pub sources: Vec<Source>,
}

impl Catalog {
    /// Syncs fefou-ai-kit, then the sources it and the user list. A source that can't be
    /// fetched and has no cached copy is skipped with a warning: one unreachable repo must not
    /// stop fak. fefou-ai-kit itself is required.
    pub fn load(refresh: bool) -> Result<Self> {
        let cache = cache_dir()?;
        let main = Source::sync(default_config()?, &cache, refresh)?;

        // A broken list in the repo is not the user's to fix: warn and go on without it.
        let listed = SourcesFile::load(&main.dir.join(SOURCES_FILE)).unwrap_or_else(|e| {
            ui::warn(&format!("{:#}; ignoring it", anyhow::Error::from(e)));
            SourcesFile::default()
        });
        let user_file = config_dir()?.join(SOURCES_FILE);
        let mut mine = SourcesFile::load(&user_file)?;
        for config in &mut mine.sources {
            config.url = local_url(&config.url, &user_file);
        }

        let mut all = vec![main];
        for config in SourcesFile::merge(listed, mine) {
            let cache = cache.join("sources").join(&config.prefix);
            let prefix = config.prefix.clone();
            match Source::sync(config, &cache, refresh) {
                Ok(source) => all.push(source),
                Err(e) => ui::warn(&format!("skipping source {prefix}: {e:#}")),
            }
        }
        Ok(Self { sources: all })
    }

    /// Every skill the sources offer, sorted by installed name. A name two sources would
    /// install under is kept for the first one only.
    pub fn skills(&self) -> Vec<Available<'_>> {
        let mut seen = HashSet::new();
        let mut skills = Vec::new();
        for source in &self.sources {
            for available in source.skills() {
                if seen.insert(available.name.clone()) {
                    skills.push(available);
                } else {
                    ui::warn(&format!(
                        "{} from source {} has the name of another source's skill; skipping it",
                        available.name, source.config.prefix
                    ));
                }
            }
        }
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        skills
    }
}

/// The skill a name designates: its installed name (`matt-grilling`), or its name in its
/// source (`grilling`) when only one source has it.
pub fn find<'s, 'a>(skills: &'s [Available<'a>], name: &str) -> Result<&'s Available<'a>> {
    if let Some(exact) = skills.iter().find(|s| s.name == name) {
        return Ok(exact);
    }
    let matches: Vec<_> = skills.iter().filter(|s| s.skill.name() == name).collect();
    match matches[..] {
        [one] => Ok(one),
        [] => {
            let known: Vec<_> = skills.iter().map(|s| s.name.as_str()).collect();
            bail!("unknown skill `{name}`; available: {}", known.join(", "))
        }
        _ => {
            let names: Vec<_> = matches.iter().map(|s| s.name.as_str()).collect();
            bail!("`{name}` is in several sources: use {}", names.join(" or "))
        }
    }
}

impl Source {
    /// Makes sure the clone exists and is recent (or fetches now if `refresh`).
    /// When a fetch fails but a cached copy exists, warns and goes on with it.
    fn sync(config: SourceConfig, cache: &Path, refresh: bool) -> Result<Self> {
        let url = &config.url;
        let dir = cache.join("repo");
        let marker = cache.join("last-fetch");

        let cloned_from_url = dir.join(".git").is_dir()
            && git(&dir, ["remote", "get-url", "origin"]).is_ok_and(|origin| &origin == url);

        if !cloned_from_url {
            files::remove_if_exists(&dir)?;
            fs::create_dir_all(cache)
                .with_context(|| format!("cannot create {}", cache.display()))?;
            ui::progress(&format!("Downloading skills from {url}"));
            let mut args = vec!["clone", "--quiet", "--depth", "1"];
            let tag = match config.track {
                Track::Tag => Some(latest_tag(cache, url)?),
                Track::Frontmatter | Track::Tree => None,
            };
            if let Some(tag) = &tag {
                args.extend(["--branch", tag]);
            }
            let dir_arg = dir.to_string_lossy();
            // `--`: a URL starting with `-` must not be read as an option.
            args.extend(["--", url, &dir_arg]);
            git(cache, args).with_context(|| format!("cannot download {url}"))?;
            touch(&marker)?;
        } else if refresh || !is_fresh(&marker) {
            match fetch(&dir, config.track) {
                Ok(()) => touch(&marker)?,
                Err(e) => ui::warn(&format!(
                    "could not update {url}, using the cached copy ({e:#})"
                )),
            }
        }

        let commit = git(&dir, ["rev-parse", "HEAD"])?;
        Ok(Self {
            config,
            dir,
            commit,
        })
    }

    pub fn prefix(&self) -> &str {
        &self.config.prefix
    }

    /// The skills this source offers through its filters. A broken skill is skipped with a
    /// warning, so it doesn't hide the others.
    fn skills(&self) -> Vec<Available<'_>> {
        let prefix = self.prefix();
        let root = self.dir.join(&self.config.path);
        let warn = |what: String| ui::warn(&format!("source {prefix}: {what}"));
        if !root.is_dir() {
            warn(format!("no `{}` folder", self.config.path));
            return Vec::new();
        }
        let (dirs, trees) = match (skill::skill_dirs(&root), self.trees()) {
            (Ok(dirs), Ok(trees)) => (dirs, trees),
            (Err(e), _) => {
                warn(format!("{:#}", anyhow::Error::from(e)));
                return Vec::new();
            }
            (_, Err(e)) => {
                warn(format!("{e:#}"));
                return Vec::new();
            }
        };

        let mut found = Vec::new();
        for dir in dirs {
            // Filter on the folder name before loading: an excluded skill may be broken.
            let folder = dir.file_name().unwrap_or_default().to_string_lossy();
            if !self.config.wants(&folder) {
                continue;
            }
            let skill = match Skill::load(&dir) {
                Ok(skill) => skill,
                Err(e) => {
                    warn(format!("skipping {folder}: {:#}", anyhow::Error::from(e)));
                    continue;
                }
            };
            if self.config.track == Track::Frontmatter && skill.version().is_none() {
                warn(format!("skipping {folder}: no `metadata.version`"));
                continue;
            }
            let Some(name) = sources::installed_name(prefix, skill.name()) else {
                warn(format!(
                    "skipping {folder}: `{prefix}-{folder}` is too long"
                ));
                continue;
            };
            let relative = dir.strip_prefix(&self.dir).unwrap_or(&dir);
            found.push(Available {
                name,
                revision: trees.get(relative).cloned().unwrap_or_default(),
                skill,
                source: self,
            });
        }

        for missing in self
            .config
            .include
            .iter()
            .filter(|name| !found.iter().any(|s| s.skill.name() == name.as_str()))
        {
            warn(format!("no skill `{missing}` (listed in `include`)"));
        }
        found
    }

    /// Git tree hash of every folder under the source's path, by path relative to the clone.
    /// One `git` call for the whole source rather than one per skill.
    fn trees(&self) -> Result<HashMap<PathBuf, String>> {
        // `-z`: paths are NUL-terminated and never quoted. `-t`: list the trees too.
        let listing = git(
            &self.dir,
            ["ls-tree", "-r", "-t", "-z", "HEAD", "--", &self.config.path],
        )?;
        Ok(listing
            .split('\0')
            .filter_map(|entry| {
                // `<mode> SP <type> SP <hash> TAB <path>`
                let (meta, path) = entry.split_once('\t')?;
                let mut meta = meta.split(' ');
                let (_, kind, hash) = (meta.next()?, meta.next()?, meta.next()?);
                (kind == "tree").then(|| (PathBuf::from(path), hash.to_owned()))
            })
            .collect())
    }
}

impl Source {
    /// A link showing what changed between two commits, for sources on GitHub.
    pub fn compare_url(&self, from: &str, to: &str) -> Option<String> {
        let repo = self
            .config
            .url
            .strip_prefix("https://github.com/")?
            .trim_end_matches('/')
            .trim_end_matches(".git");
        Some(format!("https://github.com/{repo}/compare/{from}...{to}"))
    }
}

/// fefou-ai-kit as a source: versioned skills with a CHANGELOG, no filter.
fn default_config() -> Result<SourceConfig> {
    Ok(SourceConfig {
        prefix: DEFAULT_SOURCE.to_owned(),
        url: repo_url()?,
        track: Track::Frontmatter,
        path: SKILLS_DIR.to_owned(),
        include: Vec::new(),
        exclude: Vec::new(),
        disabled: false,
    })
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

/// A source `url` from the user's file that is a relative path to an existing folder, made
/// absolute from that file's folder (git runs from the cache folder). Anything else is kept.
fn local_url(url: &str, file: &Path) -> String {
    let path = Path::new(url);
    if url.contains("://") || !path.is_relative() {
        return url.to_owned();
    }
    let joined = file.parent().unwrap_or(Path::new("")).join(path);
    match absolute(&joined) {
        Ok(found) if joined.exists() => found.to_string_lossy().into_owned(),
        _ => url.to_owned(),
    }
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

/// Brings the clone to the remote's latest commit (or latest tag), dropping anything else.
fn fetch(dir: &Path, track: Track) -> Result<()> {
    let wanted = match track {
        Track::Tag => format!("refs/tags/{}", latest_tag(dir, "origin")?),
        Track::Frontmatter | Track::Tree => "HEAD".to_owned(),
    };
    git(dir, ["fetch", "--quiet", "--depth", "1", "origin", &wanted])?;
    git(dir, ["reset", "--quiet", "--hard", "FETCH_HEAD"])?;
    git(dir, ["clean", "--quiet", "-fdx"])?;
    Ok(())
}

/// The remote's highest release tag (`v3.0.0` or `3.0.0`), asked with `git ls-remote`: it
/// works on any host and with the user's credentials, unlike a host's API.
fn latest_tag(dir: &Path, remote: &str) -> Result<String> {
    let listing = git(dir, ["ls-remote", "--tags", "--refs", "--", remote])?;
    highest_tag(&listing).with_context(|| format!("{remote} has no version tag like v1.2.3"))
}

/// The highest semver tag of a `git ls-remote --tags` listing. Pre-releases are skipped.
fn highest_tag(listing: &str) -> Option<String> {
    listing
        .lines()
        .filter_map(|line| line.split_once("\trefs/tags/").map(|(_, tag)| tag))
        .filter_map(|tag| {
            let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
            version.pre.is_empty().then_some((version, tag))
        })
        .max()
        .map(|(_, tag)| tag.to_owned())
}

/// fak's cache folder: `$FAK_CACHE_DIR`, else e.g. `~/.cache/fefou-ai-kit` on Linux.
pub fn cache_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("FAK_CACHE_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::BaseDirs::new().context("cannot find your home folder")?;
    Ok(own_folder(dirs.cache_dir(), "cache"))
}

/// fak's config folder, which holds the user's `sources.json`: `$FAK_CONFIG_DIR`, else e.g.
/// `~/.config/fefou-ai-kit` on Linux.
pub fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("FAK_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::BaseDirs::new().context("cannot find your home folder")?;
    Ok(dirs.config_dir().join("fefou-ai-kit"))
}

/// fak's data folder, which holds the list of projects: `$FAK_DATA_DIR`, else e.g.
/// `~/.local/share/fefou-ai-kit` on Linux. Not the cache folder, which users may delete.
pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("FAK_DATA_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let dirs = directories::BaseDirs::new().context("cannot find your home folder")?;
    Ok(own_folder(dirs.data_local_dir(), "data"))
}

/// fak's folder in `base`. On Windows the bases of the cache and of the data are the same
/// folder, `%LOCALAPPDATA%`: `kind` keeps them apart, so deleting the cache keeps the data.
fn own_folder(base: &Path, kind: &str) -> PathBuf {
    let own = base.join("fefou-ai-kit");
    if cfg!(windows) { own.join(kind) } else { own }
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
        // Git for Windows converts text files to CRLF by default: that breaks shell scripts,
        // and a skill would not have the same hash on every system.
        // `core.eol` is for repos whose `.gitattributes` has `text=auto`: they ignore autocrlf.
        .args(["-c", "core.autocrlf=false", "-c", "core.eol=lf"])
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

#[cfg(test)]
mod tests {
    use super::*;

    fn source(url: &str) -> Source {
        let mut config = default_config().unwrap();
        config.url = url.to_owned();
        Source {
            config,
            dir: PathBuf::new(),
            commit: String::new(),
        }
    }

    #[test]
    fn highest_tag_compares_versions_not_text() {
        let listing = "a\trefs/tags/v1.9.0\nb\trefs/tags/v1.10.0\nc\trefs/tags/v2.0.0-rc.1\n\
                       d\trefs/tags/nightly\ne\trefs/tags/1.2.0";
        assert_eq!(highest_tag(listing).unwrap(), "v1.10.0");
        assert_eq!(highest_tag("d\trefs/tags/nightly"), None);
    }

    #[test]
    fn compare_url_only_for_github() {
        assert_eq!(
            source("https://github.com/mattpocock/skills.git")
                .compare_url("a", "b")
                .unwrap(),
            "https://github.com/mattpocock/skills/compare/a...b"
        );
        assert_eq!(
            source("https://github.com/o/r/")
                .compare_url("a", "b")
                .unwrap(),
            "https://github.com/o/r/compare/a...b"
        );
        assert_eq!(
            source("git@example.com:o/r.git").compare_url("a", "b"),
            None
        );
    }
}
