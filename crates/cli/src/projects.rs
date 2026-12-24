//! Keeps the index of projects with installed skills up to date (`fak list all` and
//! `fak update all` read it).

use std::path::PathBuf;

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
    // Unreadable state: the command already reported it, and we can't tell what is installed.
    let Ok(state) = State::load(&scope.state_path()) else {
        return Ok(());
    };
    let path = index_path()?;
    let mut index = Projects::load(&path)?;
    let root = scope.root();
    let changed = if state.skills.is_empty() {
        index.roots.remove(root)
    } else {
        index.roots.insert(root.to_path_buf())
    };
    if changed {
        index.save(&path)?;
    }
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
/// emptied since are dropped from the index; one whose state can't be read is kept.
fn scopes() -> Result<Vec<Scope>> {
    let path = index_path()?;
    let mut index = Projects::load(&path)?;
    let known = index.roots.len();
    let mut scopes = Vec::new();

    index.roots.retain(|root| {
        let scope = Scope::project_at(root);
        match State::load(&scope.state_path()) {
            Ok(state) if state.skills.is_empty() => {
                ui::progress(&format!(
                    "{} has no skills installed by fak anymore: removed from the list of projects",
                    root.display()
                ));
                return false;
            }
            // Unreadable ones too: the caller reports them.
            _ => scopes.push(scope),
        }
        true
    });

    if index.roots.len() != known
        && let Err(e) = index.save(&path)
    {
        ui::warn(&format!("cannot update the list of projects: {e}"));
    }
    Ok(scopes)
}

fn index_path() -> Result<PathBuf> {
    Ok(source::data_dir()?.join(PROJECTS_FILE))
}
