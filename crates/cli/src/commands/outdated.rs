use anyhow::Result;
use fak_core::Version;
use serde::Serialize;

use crate::{
    repo::Repo,
    repo::VERSIONED,
    scope::Scope,
    status::{self, Pending},
    ui::{self, BOLD, CYAN, DIM, GREEN, YELLOW},
};

#[derive(Serialize)]
struct JsonPending<'a> {
    name: &'a str,
    installed: Option<&'a Version>,
    available: &'a Version,
    pinned: bool,
    modified: bool,
    changes: Vec<JsonEntry<'a>>,
}

#[derive(Serialize)]
struct JsonEntry<'a> {
    version: &'a Version,
    date: &'a str,
    body: &'a str,
}

pub fn run(scope: &Scope, repo: &Repo, json: bool) -> Result<()> {
    let skills = repo.skills()?;
    let rows = status::collect(scope, &skills)?;
    let mut pending = Vec::new();
    for row in &rows {
        pending.extend(row.pending()?);
    }

    if json {
        let out: Vec<_> = pending.iter().map(to_json).collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    if pending.is_empty() {
        anstream::println!("All skills in {scope} are up to date.");
        return Ok(());
    }
    for p in &pending {
        print_pending(p);
    }
    anstream::println!(
        "{}",
        ui::paint(DIM, "Run `fak update` to choose what to update.")
    );
    Ok(())
}

/// `alpha 1.0.0 → 1.1.0 (pinned)` followed by the CHANGELOG entries it brings.
pub fn print_pending(p: &Pending) {
    let mut notes = Vec::new();
    if p.installed.pinned {
        notes.push("pinned");
    }
    if p.modified {
        notes.push("modified locally");
    }
    let notes = if notes.is_empty() {
        String::new()
    } else {
        ui::paint(YELLOW, format!(" ({})", notes.join(", ")))
    };

    anstream::println!(
        "{} {} → {}{notes}",
        ui::paint(BOLD, p.name()),
        ui::paint(DIM, p.installed.label()),
        ui::paint(CYAN, p.skill.version().expect(VERSIONED)),
    );
    if p.changes.is_empty() {
        anstream::println!("  {}", ui::paint(GREEN, "(no CHANGELOG entries)"));
    }
    ui::print_entries(&p.changes, "  ");
    println!();
}

fn to_json<'a>(p: &'a Pending) -> JsonPending<'a> {
    JsonPending {
        name: p.name(),
        installed: p.installed.version.as_ref(),
        available: p.skill.version().expect(VERSIONED),
        pinned: p.installed.pinned,
        modified: p.modified,
        changes: p
            .changes
            .iter()
            .map(|e| JsonEntry {
                version: &e.version,
                date: &e.date,
                body: &e.body,
            })
            .collect(),
    }
}
