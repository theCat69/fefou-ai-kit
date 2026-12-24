//! Keeps the index of projects with installed skills up to date (`fak list all` and
//! `fak update all` read it).

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use fak_core::{
    projects::{PROJECTS_FILE, Projects},
    state::State,
};

use crate::{
    scope::{Kind, Scope},
    source, ui,
};

/// Records `scope`'s project in the index, or drops it once no skill is left in it.
/// Does nothing for the user scope. The index is only a convenience, so a problem with it is
/// a warning: it must not fail a command that did its work.
pub fn track(scope: &Scope) {
    if let Err(e) = try_track(scope) {
        ui::warn(&format!("cannot update the list of projects: {e:#}"));
    }
}

fn try_track(scope: &Scope) -> Result<()> {
    // `--project` run from the home folder can designate the user scope itself.
    if scope.kind != Kind::Project || scope.same_folder(&Scope::user()?) {
        return Ok(());
    }
    // No state file: nothing was ever installed, or this git branch doesn't have it.
    // Uninstalling the last skill leaves an empty state, not a missing one.
    let state_path = scope.state_path();
    if !state_path.exists() {
        return Ok(());
    }
    // Unreadable state: the command already reported it, and we can't tell what is installed.
    let Ok(state) = State::load(&state_path) else {
        return Ok(());
    };
    let path = index_path()?;
    let root = scope.root();
    let has_skills = !state.skills.is_empty();
    // Most commands change nothing: don't take the lock for them.
    if Projects::load(&path)?.roots.contains(root) == has_skills {
        return Ok(());
    }
    Projects::update(&path, |roots| {
        if has_skills {
            roots.insert(root.to_path_buf())
        } else {
            roots.remove(root)
        }
    })?;
    Ok(())
}

/// What `list all` and `update all` work on: the user scope, then every known project; only
/// the projects when `scope` is a project. Each `.claude` folder is there once, whatever the
/// paths leading to it: updating it twice would replace its backup with the new version.
/// The state of a scope may be unreadable: the caller reports it and goes on with the others.
pub fn everywhere(scope: &Scope) -> Result<Vec<Scope>> {
    // First, so a project fak didn't know yet is already included.
    track(scope);
    // The user scope comes first, to win over a project that is the same folder.
    let mut all = vec![Scope::user()?];
    for project in scopes()? {
        if !all.iter().any(|known| known.same_folder(&project)) {
            all.push(project);
        }
    }
    if scope.kind == Kind::Project {
        all.remove(0);
    }
    Ok(all)
}

/// The scopes of all known projects, sorted by path. Projects that were deleted, moved or
/// emptied are dropped from the index. One that may only be out of reach is skipped but kept.
fn scopes() -> Result<Vec<Scope>> {
    let path = index_path()?;
    let mut scopes = Vec::new();
    let mut gone = Vec::new();

    for root in Projects::load(&path)?.roots {
        let scope = Scope::project_at(&root);
        let state_path = scope.state_path();
        // Only a sure "no": for any other problem, loading the state says what is wrong.
        let missing = matches!(state_path.try_exists(), Ok(false));
        if missing && !deleted(&root) {
            ui::warn(&format!(
                "skipping {}: {} not found (if this project is gone for good, remove it from {})",
                root.display(),
                state_path.display(),
                path.display()
            ));
        } else if missing || State::load(&state_path).is_ok_and(|s| s.skills.is_empty()) {
            ui::progress(&format!(
                "{} has no skills installed by fak anymore: removed from the list of projects",
                root.display()
            ));
            gone.push(root);
        } else {
            scopes.push(scope);
        }
    }

    if !gone.is_empty()
        && let Err(e) = Projects::update(&path, |roots| {
            gone.iter().for_each(|root| {
                roots.remove(root);
            });
            true
        })
    {
        ui::warn(&format!("cannot update the list of projects: {e}"));
    }
    Ok(scopes)
}

/// Whether the project folder was deleted or moved, rather than out of reach. When a drive is
/// not mounted, the folder around the project is missing too, or is an empty mount point.
fn deleted(root: &Path) -> bool {
    let around = root.parent().and_then(|parent| fs::read_dir(parent).ok());
    matches!(root.try_exists(), Ok(false)) && around.is_some_and(|mut dir| dir.next().is_some())
}

fn index_path() -> Result<PathBuf> {
    Ok(source::data_dir()?.join(PROJECTS_FILE))
}
