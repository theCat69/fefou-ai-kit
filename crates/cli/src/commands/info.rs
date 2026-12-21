use anyhow::Result;
use fak_core::{DEFAULT_SOURCE, changelog::Changelog};

use crate::{
    scope::Scope,
    source::{self, Catalog},
    status::{self, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN, YELLOW},
};

pub fn run(scope: &Scope, catalog: &Catalog, name: &str) -> Result<()> {
    let skills = catalog.skills();
    let available = source::find(&skills, name)?;
    let row = status::collect(scope, &skills)?
        .into_iter()
        .find(|r| r.name == available.name)
        .expect("every available skill has a row");

    anstream::println!(
        "{} {}",
        ui::paint(BOLD, &available.name),
        ui::paint(CYAN, available.label())
    );
    println!("{}\n", available.skill.manifest.description);
    if available.source.prefix() != DEFAULT_SOURCE {
        anstream::println!(
            "{}\n",
            ui::paint(
                DIM,
                format!(
                    "From source {} ({}), not reviewed by fefou-ai-kit",
                    available.source.prefix(),
                    available.source.config.url
                )
            )
        );
    }

    match &row.installed {
        None => anstream::println!("Not installed in {scope}"),
        Some(installed) => {
            let mut status = row.status().label().to_owned();
            if row.modified {
                status.push_str(", modified locally");
            }
            anstream::println!(
                "Installed {} ({status}) in {scope}, on {}",
                ui::paint(BOLD, installed.label()),
                installed.installed_at
            );
        }
    }

    // Skills from other sources often have no CHANGELOG fak can read.
    let changelog = match available.skill.changelog() {
        Ok(changelog) => changelog,
        Err(e) if available.source.prefix() == DEFAULT_SOURCE => return Err(e.into()),
        Err(_) => {
            anstream::println!("\n{}", ui::paint(DIM, "No CHANGELOG."));
            return Ok(());
        }
    };
    print_changelog(&changelog, new_count(&row, &changelog));
    Ok(())
}

/// How many of the newest entries an update would bring.
fn new_count(row: &status::Row, changelog: &Changelog) -> usize {
    match (&row.installed, row.status()) {
        (Some(installed), Status::Outdated) => installed
            .version
            .as_ref()
            .map_or(0, |version| changelog.newer_than(version).len()),
        _ => 0,
    }
}

/// Every entry, those an update would bring marked `new`.
fn print_changelog(changelog: &Changelog, new_count: usize) {
    anstream::println!("\n{}", ui::paint(BOLD, "Changelog"));
    for (index, entry) in changelog.entries().iter().enumerate() {
        let marker = if index < new_count {
            ui::paint(YELLOW, "  new")
        } else {
            String::new()
        };
        anstream::println!(
            "\n{} {}{marker}",
            ui::paint(GREEN.bold(), &entry.version),
            ui::paint(DIM, &entry.date)
        );
        println!("{}", entry.body);
    }
}
