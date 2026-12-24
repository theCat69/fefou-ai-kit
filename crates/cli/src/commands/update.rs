//! `fak update`: show what changed, choose, and replace skills with their new version.
//!
//! - `fak update`              → pick in a menu (pinned skills start unticked)
//! - `fak update --all` / `-y` → every outdated skill except pinned ones
//! - `fak update a b`          → those skills, pinned or not
//! - `fak update all`          → like `fak update`, for the user folder and every known project
//!
//! Every update keeps the replaced files, so `fak rollback <skill>` can undo it.

use anyhow::{Result, bail};
use dialoguer::{Confirm, MultiSelect, theme::ColorfulTheme};
use fak_core::state::State;

use super::{outdated::print_pending, place};
use crate::{
    projects,
    scope::{Kind, Scope},
    source::Catalog,
    status::{self, Pending, Row, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN},
};

pub struct Options {
    pub all: bool,
    pub yes: bool,
    pub force: bool,
}

/// An update waiting in one scope.
struct Item<'s, 'a> {
    scope: &'s Scope,
    pending: Pending<'s, 'a>,
}

/// The name that stands for every scope, not a skill. Skills are installed under a prefix,
/// so it hides none: one called `all` in its source still has its prefixed name.
const EVERYWHERE: &str = "all";

pub fn run(scope: &Scope, catalog: &Catalog, names: &[String], opts: &Options) -> Result<()> {
    let everywhere = names.iter().any(|n| n == EVERYWHERE);
    if everywhere && names.len() > 1 {
        bail!("`fak update all` updates every outdated skill: don't name skills with it");
    }
    let (scopes, names) = if everywhere {
        (projects::everywhere(scope)?, &[][..])
    } else {
        (vec![scope.clone()], names)
    };
    // Where a message is about, when there are several scopes: ` in /path/to/project`.
    let place = |scope: &Scope| match everywhere {
        true => format!(" in {}", scope.place()),
        false => String::new(),
    };

    let skills = catalog.skills();
    let interactive = ui::interactive() && !opts.yes;
    let theme = ColorfulTheme::default();

    // 1. What could be updated.
    let mut items: Vec<Item> = Vec::new();
    let mut failed = 0;
    for scope in &scopes {
        let pending = status::collect(scope, &skills).and_then(|rows| {
            if names.is_empty() {
                outdated(&rows)
            } else {
                named(scope, &rows, names)
            }
        });
        let pending = match pending {
            Ok(pending) => pending,
            // A problem in one project must not hold back the others.
            Err(e) if everywhere => {
                ui::warn(&format!("skipping {}: {e:#}", scope.place()));
                failed += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        items.extend(pending.into_iter().map(|pending| Item { scope, pending }));
    }

    // Explicit names win over a pin, and the menu shows pinned skills unticked;
    // only `--all` / `--yes` without names skips them.
    let pick_in_menu = names.is_empty() && !opts.all && !opts.yes;
    if names.is_empty() && !pick_in_menu {
        items.retain(|Item { scope, pending }| {
            if pending.installed.pinned {
                println!(
                    "skipping {}{}: pinned (update it by name to override)",
                    pending.name(),
                    place(scope)
                );
            }
            !pending.installed.pinned
        });
    }

    if items.is_empty() {
        check_failed(failed)?;
        match (everywhere, scope.kind) {
            (false, _) => println!("Nothing to update in {scope}."),
            (true, Kind::User) => {
                println!("Nothing to update in your user folder or any known project.")
            }
            (true, Kind::Project) => println!("Nothing to update in any known project."),
        }
        return Ok(());
    }

    // 2. Show what changes, then choose or confirm.
    print_items(&items, everywhere);

    let selected: Vec<Item> = if pick_in_menu {
        if !interactive && everywhere {
            bail!("add --yes to update them all without being asked");
        }
        if !interactive {
            bail!("choose what to update: `fak update <skill>...` or `fak update --all`");
        }
        let labels: Vec<String> = items
            .iter()
            .map(|Item { scope, pending }| {
                format!(
                    "{} {} → {}{}",
                    pending.name(),
                    pending.installed.label(),
                    pending.available.label(),
                    place(scope)
                )
            })
            .collect();
        let ticked: Vec<bool> = items.iter().map(|i| !i.pending.installed.pinned).collect();
        let chosen = MultiSelect::with_theme(&theme)
            .with_prompt("Skills to update (space: toggle, enter: confirm)")
            .items(&labels)
            .defaults(&ticked)
            .interact()?;
        items
            .into_iter()
            .enumerate()
            .filter(|(i, _)| chosen.contains(i))
            .map(|(_, item)| item)
            .collect()
    } else if opts.yes {
        items
    } else {
        if !interactive {
            bail!("add --yes to update without being asked");
        }
        let question = format!("Update {} skill(s)?", items.len());
        // A script nobody reviewed is about to change: make "no" the easy answer.
        let scripts = items.iter().any(|i| {
            i.pending
                .files
                .as_ref()
                .is_some_and(|f| !f.scripts.is_empty())
        });
        if !Confirm::with_theme(&theme)
            .with_prompt(question)
            .default(!scripts)
            .interact()?
        {
            return Ok(());
        }
        items
    };

    // 3. Apply.
    for Item { scope, pending } in &selected {
        let name = pending.name();
        let place = place(scope);
        if pending.modified
            && !opts.force
            && !confirm_overwrite(scope, name, &place, interactive, &theme)?
        {
            ui::warn(&format!(
                "skipped {name}{place}: modified locally (use --force to replace your changes)"
            ));
            continue;
        }

        match apply(scope, pending) {
            Ok(()) => anstream::println!(
                "{} {} {} → {}{place}",
                ui::paint(GREEN, "updated"),
                ui::paint(BOLD, name),
                ui::paint(DIM, pending.installed.label()),
                ui::paint(CYAN, pending.available.label())
            ),
            // Same here: a read-only folder, say.
            Err(e) if everywhere => {
                ui::warn(&format!("cannot update {name}{place}: {e:#}"));
                failed += 1;
            }
            Err(e) => return Err(e),
        }
    }
    check_failed(failed)
}

/// An error if some updates failed, or some folders could not be checked at all.
fn check_failed(failed: usize) -> Result<()> {
    if failed > 0 {
        bail!("{failed} update(s) failed, see the warnings above");
    }
    Ok(())
}

/// Every outdated skill.
fn outdated<'s, 'a>(rows: &[Row<'s, 'a>]) -> Result<Vec<Pending<'s, 'a>>> {
    let mut pending = Vec::new();
    for row in rows {
        pending.extend(row.pending()?);
    }
    Ok(pending)
}

/// The outdated ones among the skills named. A name that can't be updated is an error.
fn named<'s, 'a>(
    scope: &Scope,
    rows: &[Row<'s, 'a>],
    names: &[String],
) -> Result<Vec<Pending<'s, 'a>>> {
    let mut pending = Vec::new();
    for name in names {
        let Some(row) = status::find(rows, name) else {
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
    Ok(pending)
}

/// Shows what each update changes. With `places`, an update that is the same in several
/// scopes is shown once, with the scopes it is for.
fn print_items(items: &[Item], places: bool) {
    let mut groups: Vec<(&Pending, Vec<String>)> = Vec::new();
    for Item { scope, pending } in items {
        match groups.iter_mut().find(|(p, _)| p.same_update(pending)) {
            Some((_, scopes)) => scopes.push(scope.place()),
            None => groups.push((pending, vec![scope.place()])),
        }
    }
    for (pending, scopes) in &groups {
        print_pending(pending, if places { scopes } else { &[] });
    }
}

fn apply(scope: &Scope, pending: &Pending) -> Result<()> {
    let mut state = State::load(&scope.state_path())?;
    place(
        scope,
        &mut state,
        pending.available,
        Some(&pending.key),
        true,
    )
}

/// Asks before replacing a skill the user edited. Without a terminal, the answer is no.
fn confirm_overwrite(
    scope: &Scope,
    name: &str,
    place: &str,
    interactive: bool,
    theme: &ColorfulTheme,
) -> Result<bool> {
    if !interactive {
        return Ok(false);
    }
    let flag = match scope.kind {
        Kind::User => "",
        Kind::Project => " --project",
    };
    Ok(Confirm::with_theme(theme)
        .with_prompt(format!(
            "{name}{place} was modified locally. Replace it? (your version stays available with `fak rollback {name}{flag}`)"
        ))
        .default(false)
        .interact()?)
}
