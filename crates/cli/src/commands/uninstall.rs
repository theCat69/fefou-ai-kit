use anyhow::{Result, bail};
use fak_core::{files, state::State};

use super::state_key;
use crate::{
    scope::Scope,
    status, store,
    ui::{self, BOLD, GREEN},
};

pub fn run(scope: &Scope, names: &[String], force: bool) -> Result<()> {
    let state_path = scope.state_path();
    let mut state = State::load(&state_path)?;

    // Check everything first: either all the skills are removed, or none.
    let mut keys = Vec::new();
    for name in names {
        let key = state_key(&state, name);
        let name = key.as_deref().unwrap_or(name);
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
        if !force && files::exists(&target) && status::is_modified(&target, &installed.hash) {
            bail!("{name} was modified locally; use --force to remove it anyway");
        }
        keys.push(name.to_owned());
    }

    for name in &keys {
        store::remove(scope, name)?;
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
