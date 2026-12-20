use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use fak_core::{
    files,
    state::{Installed, State},
};

use crate::{
    repo::Repo,
    scope::Scope,
    ui::{self, BOLD, CYAN, GREEN},
};

pub fn run(scope: &Scope, repo: &Repo, names: &[String], force: bool) -> Result<()> {
    let skills = repo.skills()?;
    // Resolve every name first: a typo in the 3rd name installs nothing.
    let selected = Repo::find(&skills, names)?;
    let state_path = scope.state_path();
    let mut state = State::load(&state_path)?;

    for skill in selected {
        let name = skill.name();
        let target = scope.skill_dir(name);

        if !force && files::exists(&target) {
            match state.skills.get(name) {
                Some(installed) if &installed.version == skill.version() => {
                    println!("{name} {} is already installed", installed.version);
                    continue;
                }
                Some(installed) => {
                    println!(
                        "{name} {} is installed, {} is available: run `fak update {name}`",
                        installed.version,
                        skill.version()
                    );
                    continue;
                }
                None => bail!(
                    "{} already exists and was not installed by fak; use --force to replace it",
                    target.display()
                ),
            }
        }

        let hash = put_in_place(&skill.dir, &target)?;
        let pinned = state.skills.get(name).is_some_and(|i| i.pinned);
        state.skills.insert(
            name.to_owned(),
            Installed {
                version: skill.version().clone(),
                commit: repo.commit.clone(),
                hash,
                installed_at: ui::now(),
                pinned,
            },
        );
        // Saved after each skill, so the state matches the disk even if a later one fails.
        state.save(&state_path)?;

        anstream::println!(
            "{} {} {} in {scope}",
            ui::paint(GREEN, "installed"),
            ui::paint(BOLD, name),
            ui::paint(CYAN, skill.version())
        );
    }
    Ok(())
}

/// Copies `src` to `target`, replacing what is there, and returns the hash of the new files.
///
/// The copy goes to a hidden sibling folder first and is then renamed into place,
/// so an interrupted copy never leaves a half-installed skill at `target`.
pub fn put_in_place(src: &Path, target: &Path) -> Result<String> {
    let parent = target.parent().context("skill folder has no parent")?;
    let file_name = target
        .file_name()
        .context("skill folder has no name")?
        .to_string_lossy();
    let incoming = parent.join(format!(".fak-new-{file_name}"));
    let outgoing = parent.join(format!(".fak-old-{file_name}"));

    fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
    // Leftovers of an interrupted run.
    files::remove_if_exists(&incoming)?;
    files::remove_if_exists(&outgoing)?;

    files::copy_dir(src, &incoming)?;
    if files::exists(target) {
        fs::rename(target, &outgoing)
            .with_context(|| format!("cannot move {}", target.display()))?;
    }
    fs::rename(&incoming, target).with_context(|| format!("cannot create {}", target.display()))?;
    files::remove_if_exists(&outgoing)?;

    Ok(files::hash_dir(target)?)
}
