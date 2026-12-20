use anyhow::{Result, bail};
use fak_core::{files, state::State};

use crate::{
    scope::Scope,
    ui::{self, BOLD, GREEN},
};

pub fn run(scope: &Scope, names: &[String], force: bool) -> Result<()> {
    let state_path = scope.state_path();
    let mut state = State::load(&state_path)?;

    // Check everything first: either all the skills are removed, or none.
    for name in names {
        let target = scope.skill_dir(name);
        let Some(installed) = state.skills.get(name) else {
            if files::exists(&target) {
                bail!(
                    "{} was not installed by fak; remove it yourself if you want it gone",
                    target.display()
                );
            }
            bail!("{name} is not installed in {scope}");
        };
        if !force && files::exists(&target) && files::hash_dir(&target)? != installed.hash {
            bail!("{name} was modified locally; use --force to remove it anyway");
        }
    }

    for name in names {
        files::remove_if_exists(&scope.skill_dir(name))?;
        state.skills.remove(name);
        state.save(&state_path)?;
        anstream::println!(
            "{} {} from {scope}",
            ui::paint(GREEN, "removed"),
            ui::paint(BOLD, name)
        );
    }
    Ok(())
}
