use anyhow::Result;

use crate::{
    repo::Repo,
    repo::VERSIONED,
    scope::Scope,
    status::{self, Status},
    ui::{self, BOLD, CYAN, DIM, GREEN, YELLOW},
};

pub fn run(scope: &Scope, repo: &Repo, name: &str) -> Result<()> {
    let skills = repo.skills()?;
    let skill = Repo::find(&skills, &[name.to_owned()])?[0];
    let changelog = skill.changelog()?;
    let row = status::collect(scope, &skills)?
        .into_iter()
        .find(|r| r.name == name)
        .expect("a skill of the repo always has a row");

    anstream::println!(
        "{} {}",
        ui::paint(BOLD, skill.name()),
        ui::paint(CYAN, skill.version().expect(VERSIONED))
    );
    println!("{}\n", skill.manifest.description);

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

    // Versions an update would bring get a marker.
    let new_count = match (&row.installed, row.status()) {
        (Some(installed), Status::Outdated) => installed
            .version
            .as_ref()
            .map_or(0, |version| changelog.newer_than(version).len()),
        _ => 0,
    };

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
    Ok(())
}
