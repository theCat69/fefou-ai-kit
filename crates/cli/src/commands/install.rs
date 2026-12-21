use anyhow::{Result, bail};
use fak_core::{files, state::State};

use super::place;
use crate::{
    scope::Scope,
    source::{self, Available, Catalog},
    status::{self, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN},
};

pub fn run(scope: &Scope, catalog: &Catalog, names: &[String], force: bool) -> Result<()> {
    let skills = catalog.skills();
    // Resolve every name first: a typo in the 3rd name installs nothing.
    let selected = names
        .iter()
        .map(|name| source::find(&skills, name))
        .collect::<Result<Vec<&Available>>>()?;
    let rows = status::collect(scope, &skills)?;
    let mut state = State::load(&scope.state_path())?;

    for available in selected {
        let name = available.name.as_str();
        let row = rows
            .iter()
            .find(|r| r.name == name)
            .expect("every available skill has a row");

        if !force {
            match (&row.installed, row.status()) {
                (Some(installed), Status::UpToDate) => {
                    println!("{name} {} is already installed", installed.label());
                    continue;
                }
                (Some(installed), Status::Outdated) => {
                    println!(
                        "{name} {} is installed, {} is available: run `fak update {name}`",
                        installed.label(),
                        available.label()
                    );
                    continue;
                }
                (None, _) if files::exists(&scope.skill_dir(name)) => bail!(
                    "{} already exists and was not installed by fak; use --force to replace it",
                    scope.skill_dir(name).display()
                ),
                _ => {}
            }
        }

        // Reinstalling a skill fak manages keeps the replaced files for `fak rollback`;
        // a folder fak did not install is simply replaced (that is what --force asked for).
        let key = row.key.as_deref();
        place(scope, &mut state, available, key, key.is_some())?;

        anstream::println!(
            "{} {} {} in {scope}",
            ui::paint(GREEN, "installed"),
            ui::paint(BOLD, name),
            ui::paint(CYAN, available.label())
        );
        if available.source.prefix() != fak_core::DEFAULT_SOURCE {
            anstream::println!(
                "{}",
                ui::paint(
                    DIM,
                    format!(
                        "  from {}, not reviewed by fefou-ai-kit",
                        available.source.config.url
                    )
                )
            );
        }
    }
    Ok(())
}
