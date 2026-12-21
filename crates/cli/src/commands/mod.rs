pub mod info;
pub mod install;
pub mod list;
pub mod outdated;
pub mod pin;
pub mod rollback;
pub mod self_update;
pub mod uninstall;
pub mod update;

use anyhow::Result;
use fak_core::state::{Installed, State};

use crate::{scope::Scope, source::Available, store, ui};

/// Puts `available` in place in `scope` and records it, replacing what is installed under
/// `key` (if anything). A skill installed before prefixes existed is renamed first.
/// The state is saved after each change, so it always matches the disk.
pub(crate) fn place(
    scope: &Scope,
    state: &mut State,
    available: &Available,
    key: Option<&str>,
    keep_backup: bool,
) -> Result<()> {
    let name = available.name.as_str();
    let state_path = scope.state_path();

    if let Some(old) = key.filter(|k| *k != name) {
        store::rename(scope, old, name)?;
        if let Some(record) = state.skills.remove(old) {
            state.skills.insert(name.to_owned(), record);
        }
        state.save(&state_path)?;
    }

    let current = state.skills.get(name).cloned();
    let placed = store::put_in_place(scope, name, &available.skill.dir, keep_backup)?;
    state.skills.insert(
        name.to_owned(),
        Installed {
            source: available.source.prefix().to_owned(),
            skill: available.skill.name().to_owned(),
            version: available.version().cloned(),
            revision: available.revision.clone(),
            commit: available.source.commit.clone(),
            hash: placed.hash,
            installed_at: ui::now(),
            pinned: current.as_ref().is_some_and(|i| i.pinned),
            previous: current.filter(|_| placed.backed_up).map(|i| i.to_backup()),
        },
    );
    state.save(&state_path)?;
    Ok(())
}

/// The state key a name designates: the key itself, or the record of a skill whose prefixed
/// or source name it is (for skills installed before prefixes existed).
pub(crate) fn state_key(state: &State, name: &str) -> Option<String> {
    if state.skills.contains_key(name) {
        return Some(name.to_owned());
    }
    let mut matches = state.skills.iter().filter(|(_, i)| {
        i.skill == name
            || fak_core::sources::installed_name(&i.source, &i.skill).as_deref() == Some(name)
    });
    match (matches.next(), matches.next()) {
        (Some((key, _)), None) => Some(key.clone()),
        _ => None,
    }
}
