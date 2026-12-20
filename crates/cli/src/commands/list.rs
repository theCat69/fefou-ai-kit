use anyhow::Result;
use fak_core::Version;
use serde::Serialize;

use crate::{
    repo::Repo,
    scope::Scope,
    status::{self, Row, Status},
    ui::{self, BOLD, DIM, GREEN, RED, YELLOW},
};

/// One line of `fak list --json`.
#[derive(Serialize)]
struct JsonRow<'a> {
    name: &'a str,
    installed: Option<&'a Version>,
    available: Option<&'a Version>,
    status: &'static str,
    modified: bool,
    pinned: bool,
}

pub fn run(scope: &Scope, repo: &Repo, json: bool) -> Result<()> {
    let skills = repo.skills()?;
    let rows = status::collect(scope, &skills)?;

    if json {
        let out: Vec<_> = rows
            .iter()
            .map(|row| JsonRow {
                name: &row.name,
                installed: row.installed_version(),
                available: row.available_version(),
                status: row.status().label(),
                modified: row.modified,
                pinned: row.installed.as_ref().is_some_and(|i| i.pinned),
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    print_table(&rows);
    anstream::println!(
        "\n{}",
        ui::paint(DIM, format!("{scope} · repo at {}", &repo.commit[..7]))
    );
    Ok(())
}

fn print_table(rows: &[Row]) {
    let version = |v: Option<&Version>| v.map_or("-".to_owned(), Version::to_string);
    let lines: Vec<[String; 4]> = rows
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                version(row.installed_version()),
                version(row.available_version()),
                status_text(row),
            ]
        })
        .collect();

    let header = ["SKILL", "INSTALLED", "AVAILABLE", "STATUS"];
    // Widest cell of each column, header included. The last column is not padded.
    let widths: [usize; 3] = std::array::from_fn(|col| {
        lines
            .iter()
            .map(|l| l[col].len())
            .fold(header[col].len(), usize::max)
    });

    anstream::println!(
        "{}  {}  {}  {}",
        ui::cell(BOLD, header[0], widths[0]),
        ui::cell(BOLD, header[1], widths[1]),
        ui::cell(BOLD, header[2], widths[2]),
        ui::paint(BOLD, header[3]),
    );
    for (row, line) in rows.iter().zip(&lines) {
        let style = match (row.status(), row.modified) {
            (Status::Missing | Status::NotInRepo, _) | (_, true) => RED,
            (Status::Outdated, _) => YELLOW,
            (Status::UpToDate, _) => GREEN,
            (Status::NotInstalled, _) => DIM,
        };
        anstream::println!(
            "{}  {}  {}  {}",
            ui::cell(BOLD, &line[0], widths[0]),
            ui::cell(Default::default(), &line[1], widths[1]),
            ui::cell(Default::default(), &line[2], widths[2]),
            ui::paint(style, &line[3]),
        );
    }
}

fn status_text(row: &Row) -> String {
    let mut text = row.status().label().to_owned();
    if row.modified {
        text.push_str(", modified locally");
    }
    if row.installed.as_ref().is_some_and(|i| i.pinned) {
        text.push_str(", pinned");
    }
    text
}
