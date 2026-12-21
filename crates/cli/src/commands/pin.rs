use anyhow::{Result, bail};
use fak_core::state::State;

use super::state_key;
use crate::{
    scope::Scope,
    ui::{self, BOLD},
};

/// `fak pin` (`pinned = true`) and `fak unpin` (`pinned = false`).
pub fn run(scope: &Scope, name: &str, pinned: bool) -> Result<()> {
    let state_path = scope.state_path();
    let mut state = State::load(&state_path)?;
    let Some(key) = state_key(&state, name) else {
        bail!("{name} is not installed in {scope}");
    };
    let name = key.as_str();
    let installed = state.skills.get_mut(name).expect("state_key returns a key");

    let skill = ui::paint(BOLD, name);
    match (installed.pinned, pinned) {
        (true, true) => println!("{name} is already pinned"),
        (false, false) => println!("{name} is not pinned"),
        (_, true) => {
            installed.pinned = true;
            anstream::println!(
                "pinned {skill} at {}: `fak update --all` will skip it",
                installed.label()
            );
        }
        (_, false) => {
            installed.pinned = false;
            anstream::println!("unpinned {skill}");
        }
    }
    state.save(&state_path)?;
    Ok(())
}
