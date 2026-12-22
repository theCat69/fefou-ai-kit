use anyhow::{Result, bail};
use fak_core::{
    files,
    state::{Installed, State},
};

use super::state_key;
use crate::{
    scope::Scope,
    store,
    ui::{self, BOLD, CYAN, DIM, GREEN},
};

/// Swaps a skill with the version it replaced. Nothing is deleted: the current files become
/// the backup, so running `fak rollback` again goes forward again. Local edits travel along.
pub fn run(scope: &Scope, name: &str) -> Result<()> {
    let state_path = scope.state_path();
    let mut state = State::load(&state_path)?;
    let Some(key) = state_key(&state, name) else {
        bail!("{name} is not installed in {scope}");
    };
    let name = key.as_str();
    let current = state.skills[name].clone();
    let Some(previous) = current.previous.clone() else {
        bail!("{name} has no earlier version to go back to");
    };

    let had_files = files::exists(&scope.skill_dir(name));
    store::swap_with_backup(scope, name)?;
    let hash = restored_hash(scope, name, &previous.hash)?;

    state.skills.insert(
        name.to_owned(),
        Installed {
            source: current.source.clone(),
            skill: current.skill.clone(),
            version: previous.version.clone(),
            revision: previous.revision.clone(),
            commit: previous.commit.clone(),
            hash,
            installed_at: previous.installed_at.clone(),
            pinned: current.pinned,
            previous: had_files.then(|| current.to_backup()),
        },
    );
    state.save(&state_path)?;

    anstream::println!(
        "{} {} {} → {}",
        ui::paint(GREEN, "rolled back"),
        ui::paint(BOLD, name),
        ui::paint(DIM, current.label()),
        ui::paint(CYAN, previous.label()),
    );
    if !current.pinned && previous.version < current.version {
        anstream::println!(
            "{}",
            ui::paint(
                DIM,
                format!("`fak update --all` would update it again; `fak pin {name}` keeps it here")
            )
        );
    }
    Ok(())
}

/// The hash to record for the restored files. A backup from before the skill got its prefix
/// has its old `name:`, which is set to the folder name here. If the files were as fak
/// installed them, the new hash is recorded so they don't look edited; otherwise the old one
/// is kept, and they still count as modified.
fn restored_hash(scope: &Scope, name: &str, recorded: &str) -> Result<String> {
    let dir = scope.skill_dir(name);
    let untouched = files::hash_dir(&dir).is_ok_and(|hash| hash == recorded);
    if store::match_name(scope, name)? && untouched {
        return Ok(files::hash_dir(&dir)?);
    }
    Ok(recorded.to_owned())
}
