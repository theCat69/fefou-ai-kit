//! `fak update`: show what changed, choose, and replace skills with their new version.
//!
//! - `fak update`              → pick in a menu (pinned skills start unticked)
//! - `fak update --all` / `-y` → every outdated skill except pinned ones
//! - `fak update a b`          → those skills, pinned or not
//!
//! Every update keeps the replaced files, so `fak rollback <skill>` can undo it.

use anyhow::{Result, bail};
use dialoguer::{Confirm, MultiSelect, theme::ColorfulTheme};
use fak_core::state::State;

use super::{outdated::print_pending, place};
use crate::{
    scope::Scope,
    source::Catalog,
    status::{self, Pending, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN},
};

pub struct Options {
    pub all: bool,
    pub yes: bool,
    pub force: bool,
}

pub fn run(scope: &Scope, catalog: &Catalog, names: &[String], opts: &Options) -> Result<()> {
    let skills = catalog.skills();
    let rows = status::collect(scope, &skills)?;
    let interactive = ui::interactive() && !opts.yes;
    let theme = ColorfulTheme::default();

    // 1. What could be updated.
    let mut pending: Vec<Pending> = Vec::new();
    if names.is_empty() {
        for row in &rows {
            pending.extend(row.pending()?);
        }
    } else {
        for name in names {
            let Some(row) = status::find(&rows, name) else {
                bail!("unknown skill `{name}`");
            };
            let name = &row.name;
            match row.status() {
                Status::Outdated => pending.extend(row.pending()?),
                Status::NotInstalled => {
                    bail!("{name} is not installed in {scope}; use `fak install {name}`")
                }
                Status::Missing => {
                    bail!("the folder of {name} is gone; reinstall it with `fak install {name}`")
                }
                Status::NotInRepo => println!("{name} is no longer in the repo, nothing to update"),
                Status::UpToDate => println!("{name} is up to date"),
            }
        }
    }

    // Explicit names win over a pin, and the menu shows pinned skills unticked;
    // only `--all` / `--yes` without names skips them.
    let pick_in_menu = names.is_empty() && !opts.all && !opts.yes;
    if names.is_empty() && !pick_in_menu {
        pending.retain(|p| {
            if p.installed.pinned {
                println!(
                    "skipping {}: pinned (update it by name to override)",
                    p.name()
                );
            }
            !p.installed.pinned
        });
    }

    if pending.is_empty() {
        println!("Nothing to update in {scope}.");
        return Ok(());
    }

    // 2. Show what changes, then choose or confirm.
    for p in &pending {
        print_pending(p);
    }

    let selected: Vec<Pending> = if pick_in_menu {
        if !interactive {
            bail!("choose what to update: `fak update <skill>...` or `fak update --all`");
        }
        let labels: Vec<String> = pending
            .iter()
            .map(|p| {
                format!(
                    "{} {} → {}",
                    p.name(),
                    p.installed.label(),
                    p.available.label()
                )
            })
            .collect();
        let ticked: Vec<bool> = pending.iter().map(|p| !p.installed.pinned).collect();
        let chosen = MultiSelect::with_theme(&theme)
            .with_prompt("Skills to update (space: toggle, enter: confirm)")
            .items(&labels)
            .defaults(&ticked)
            .interact()?;
        pending
            .into_iter()
            .enumerate()
            .filter(|(i, _)| chosen.contains(i))
            .map(|(_, p)| p)
            .collect()
    } else if opts.yes {
        pending
    } else {
        if !interactive {
            bail!("add --yes to update without being asked");
        }
        let question = format!("Update {} skill(s)?", pending.len());
        // A script nobody reviewed is about to change: make "no" the easy answer.
        let scripts = pending
            .iter()
            .any(|p| p.files.as_ref().is_some_and(|f| !f.scripts.is_empty()));
        if !Confirm::with_theme(&theme)
            .with_prompt(question)
            .default(!scripts)
            .interact()?
        {
            return Ok(());
        }
        pending
    };

    // 3. Apply.
    let mut state = State::load(&scope.state_path())?;
    for p in selected {
        let name = p.name();
        if p.modified && !opts.force && !confirm_overwrite(name, interactive, &theme)? {
            ui::warn(&format!(
                "skipped {name}: modified locally (use --force to replace your changes)"
            ));
            continue;
        }

        place(scope, &mut state, p.available, Some(&p.key), true)?;

        anstream::println!(
            "{} {} {} → {}",
            ui::paint(GREEN, "updated"),
            ui::paint(BOLD, name),
            ui::paint(DIM, p.installed.label()),
            ui::paint(CYAN, p.available.label())
        );
    }
    Ok(())
}

/// Asks before replacing a skill the user edited. Without a terminal, the answer is no.
fn confirm_overwrite(name: &str, interactive: bool, theme: &ColorfulTheme) -> Result<bool> {
    if !interactive {
        return Ok(false);
    }
    Ok(Confirm::with_theme(theme)
        .with_prompt(format!(
            "{name} was modified locally. Replace it? (your version stays available with `fak rollback {name}`)"
        ))
        .default(false)
        .interact()?)
}
