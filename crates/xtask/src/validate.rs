//! `cargo xtask validate`: everything that must hold before a skill change is pushed.

use std::{fs, path::Path};

use anyhow::{Result, bail};
use fak_core::{
    SKILLS_DIR, Version, files,
    skill::{CHANGELOG_FILE, MANIFEST_FILE, Manifest, Skill},
    sources::{SOURCES_FILE, SourcesFile},
};

use crate::util::{evals_dir, git, root, skills_dir};

/// Leftover from `cargo xtask new` / `bump` templates.
const TODO: &str = "TODO:";

#[derive(Default)]
struct Report {
    errors: Vec<String>,
    warnings: Vec<String>,
}

pub fn run(only: Option<&str>, base: Option<&str>) -> Result<()> {
    let base = resolve_base(base)?;

    // Walk the folders ourselves (not `skill::discover`): one broken skill must not hide
    // the problems of the others.
    let mut dirs: Vec<_> = fs::read_dir(skills_dir())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| !file_name(p).starts_with('.'))
        .filter(|p| only.is_none_or(|name| file_name(p) == name))
        .collect();
    dirs.sort();
    if dirs.is_empty() {
        bail!("no skill to validate");
    }

    let mut failed = 0;
    for dir in &dirs {
        let report = check(dir, base.as_deref());
        let name = file_name(dir);
        if report.errors.is_empty() {
            println!("ok    {name}");
        } else {
            failed += 1;
            println!("FAIL  {name}");
        }
        for error in &report.errors {
            println!("      error: {error}");
        }
        for warning in &report.warnings {
            println!("      warning: {warning}");
        }
    }

    // fak ignores a broken source list in the repo (with a warning), so catch it here.
    if only.is_none() {
        match SourcesFile::load(&root().join(SOURCES_FILE)) {
            Ok(_) => println!("ok    {SOURCES_FILE}"),
            Err(e) => {
                println!("FAIL  {SOURCES_FILE}");
                println!("      error: {:#}", anyhow::Error::from(e));
                bail!("{SOURCES_FILE} is invalid");
            }
        }
    }

    if failed > 0 {
        bail!("{failed} of {} skill(s) failed validation", dirs.len());
    }
    Ok(())
}

fn check(dir: &Path, base: Option<&str>) -> Report {
    let mut report = Report::default();

    // fak skips a symlinked skill folder and refuses symlinks inside one (`copy_dir`/`hash_dir`):
    // catch them here, before they reach `main` and break installs.
    if fs::symlink_metadata(dir).is_ok_and(|m| m.is_symlink()) {
        report
            .errors
            .push("the skill folder is a symlink: make it a real folder".to_owned());
        return report;
    }
    if let Err(e) = files::hash_dir(dir) {
        report.errors.push(e.to_string());
    }
    let skill = match Skill::load(dir) {
        Ok(skill) => skill,
        Err(e) => {
            report.errors.push(format!("{:#}", anyhow::Error::from(e)));
            return report;
        }
    };
    let name = skill.name();
    let version = match skill.require_version() {
        Ok(version) => version,
        Err(e) => {
            report.errors.push(format!("{:#}", anyhow::Error::from(e)));
            return report;
        }
    };

    match skill.changelog() {
        Ok(log) if &log.latest().version != version => report.errors.push(format!(
            "version is {version} but the newest {CHANGELOG_FILE} entry is {}",
            log.latest().version
        )),
        Ok(_) => {}
        Err(e) => report.errors.push(format!("{:#}", anyhow::Error::from(e))),
    }

    for file in [MANIFEST_FILE, CHANGELOG_FILE] {
        if fs::read_to_string(dir.join(file)).is_ok_and(|text| text.contains(TODO)) {
            report
                .errors
                .push(format!("{file} still contains a `{TODO}` placeholder"));
        }
    }

    let evals = evals_dir().join(name);
    if !evals.is_dir() {
        report
            .warnings
            .push(format!("no eval cases (evals/{name}/)"));
    } else if contains_todo(&evals) {
        report.warnings.push(format!(
            "evals/{name}/ still contains `{TODO}` placeholders"
        ));
    }

    if let Some(base) = base
        && let Some(error) = check_bump(&skill, base)
    {
        report.errors.push(error);
    }
    report
}

/// A skill whose files changed since `base` must have a higher version than at `base`.
fn check_bump(skill: &Skill, base: &str) -> Option<String> {
    let name = skill.name();
    let path = format!("{SKILLS_DIR}/{name}");

    let at_base = git(&["show", &format!("{base}:{path}/{MANIFEST_FILE}")]).ok()?;
    if !at_base.status.success() {
        return None; // a new skill: any version is fine
    }
    let base_version: Version = Manifest::parse(&String::from_utf8_lossy(&at_base.stdout))
        .ok()?
        .version?;
    let version = skill.version()?;

    // `git diff` sees changes to tracked files; `ls-files --others` sees new, untracked ones.
    let diff = git(&["diff", "--quiet", base, "--", &path]).ok()?;
    let untracked = git(&["ls-files", "--others", "--exclude-standard", "--", &path]).ok()?;
    let changed = diff.status.code() == Some(1) || !untracked.stdout.is_empty();

    (changed && version <= &base_version).then(|| {
        format!(
            "changed since {base} but its version is still {version}: run `cargo xtask bump {name} patch` (or minor/major)"
        )
    })
}

/// The ref to compare with: the one given (must exist), else `origin/main` if there is one.
fn resolve_base(base: Option<&str>) -> Result<Option<String>> {
    let exists = |r: &str| {
        git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{r}^{{commit}}"),
        ])
        .is_ok_and(|o| o.status.success())
    };
    match base {
        Some(r) if exists(r) => Ok(Some(r.to_owned())),
        Some(r) => bail!("unknown git ref `{r}`"),
        None if exists("origin/main") => Ok(Some("origin/main".to_owned())),
        None => {
            println!("note: no origin/main, skipping the version bump checks");
            Ok(None)
        }
    }
}

fn contains_todo(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            file_name(&path) != "results" && contains_todo(&path)
        } else {
            fs::read_to_string(&path).is_ok_and(|text| text.contains(TODO))
        }
    })
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
