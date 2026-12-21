use anyhow::{Result, bail};
use fak_core::{
    files,
    state::{Installed, State},
};

use crate::{
    repo::Repo,
    repo::VERSIONED,
    scope::Scope,
    store,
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
        let current = state.skills.get(name);

        if !force && files::exists(&target) {
            match current {
                Some(installed) if &installed.version == skill.version().expect(VERSIONED) => {
                    println!("{name} {} is already installed", installed.version);
                    continue;
                }
                Some(installed) => {
                    println!(
                        "{name} {} is installed, {} is available: run `fak update {name}`",
                        installed.version,
                        skill.version().expect(VERSIONED)
                    );
                    continue;
                }
                None => bail!(
                    "{} already exists and was not installed by fak; use --force to replace it",
                    target.display()
                ),
            }
        }

        // Reinstalling a skill fak manages keeps the replaced files for `fak rollback`;
        // a folder fak did not install is simply replaced (that is what --force asked for).
        let placed = store::put_in_place(scope, name, &skill.dir, current.is_some())?;
        let installed = Installed {
            version: skill.version().expect(VERSIONED).clone(),
            commit: repo.commit.clone(),
            hash: placed.hash,
            installed_at: ui::now(),
            pinned: current.is_some_and(|i| i.pinned),
            previous: current
                .filter(|_| placed.backed_up)
                .map(Installed::to_backup),
        };
        state.skills.insert(name.to_owned(), installed);
        // Saved after each skill, so the state matches the disk even if a later one fails.
        state.save(&state_path)?;

        anstream::println!(
            "{} {} {} in {scope}",
            ui::paint(GREEN, "installed"),
            ui::paint(BOLD, name),
            ui::paint(CYAN, skill.version().expect(VERSIONED))
        );
    }
    Ok(())
}
