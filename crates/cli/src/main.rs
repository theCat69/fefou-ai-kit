mod commands;
mod projects;
mod release;
mod review;
mod scope;
mod source;
mod status;
mod store;
mod ui;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

use crate::{scope::Scope, source::Catalog};

/// Install, update and manage Claude Code skills from fefou-ai-kit and other git repos.
#[derive(Parser)]
#[command(name = "fak", version, about)]
struct Cli {
    /// Act on the current project's `.claude/skills` instead of `~/.claude/skills`.
    #[arg(long, short, global = true)]
    project: bool,

    /// Machine-readable output (for `list` and `outdated`).
    #[arg(long, global = true)]
    json: bool,

    /// Fetch the skill sources now, even if the cached copies are recent.
    #[arg(long, short, global = true)]
    refresh: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List installed and available skills with their status.
    List {
        /// `all`: also list the skills installed in every known project (with `--project`,
        /// only those).
        which: Option<Which>,
    },
    /// Show a skill's description, versions and CHANGELOG.
    Info { skill: String },
    /// Install one or more skills.
    Install {
        #[arg(required = true)]
        skills: Vec<String>,
        /// Replace a folder fak did not install, or reinstall an installed skill.
        #[arg(long, short)]
        force: bool,
    },
    /// Remove one or more installed skills.
    Uninstall {
        #[arg(required = true)]
        skills: Vec<String>,
        /// Remove even if the skill was modified locally.
        #[arg(long, short)]
        force: bool,
    },
    /// List outdated skills and what changed since the installed version.
    Outdated,
    /// Update skills: pick in a menu, or name them, or `--all`.
    Update {
        /// Skills to update. `all` alone: the outdated skills of your user folder and of every
        /// known project (with `--project`, only of the projects).
        skills: Vec<String>,
        /// Update every outdated skill except pinned ones.
        #[arg(long, conflicts_with = "skills")]
        all: bool,
        /// Don't ask anything (implies `--all` when no skill is named).
        #[arg(long, short)]
        yes: bool,
        /// Replace skills even if they were modified locally (kept for `fak rollback`).
        #[arg(long, short)]
        force: bool,
    },
    /// Exclude a skill from `update --all`.
    Pin { skill: String },
    /// Include a pinned skill in `update --all` again.
    Unpin { skill: String },
    /// Swap a skill with the version its last update replaced (run again to undo).
    Rollback { skill: String },
    /// Update fak itself from the latest GitHub release.
    SelfUpdate {
        /// Only tell whether a newer version exists.
        #[arg(long)]
        check: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Which {
    All,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let scope = Scope::resolve(cli.project)?;

    let result = match &cli.command {
        Command::List { which: None } => {
            commands::list::run(&scope, &Catalog::load(cli.refresh)?, cli.json)
        }
        Command::List {
            which: Some(Which::All),
        } => commands::list::run_all(&scope, &Catalog::load(cli.refresh)?, cli.json),
        Command::Info { skill } => commands::info::run(&scope, &Catalog::load(cli.refresh)?, skill),
        Command::Install { skills, force } => commands::install::run(
            &scope,
            &Catalog::load(cli.refresh)?,
            &unique(skills),
            *force,
        ),
        Command::Uninstall { skills, force } => {
            commands::uninstall::run(&scope, &unique(skills), *force)
        }
        Command::Outdated => {
            commands::outdated::run(&scope, &Catalog::load(cli.refresh)?, cli.json)
        }
        Command::Update {
            skills,
            all,
            yes,
            force,
        } => {
            let opts = commands::update::Options {
                all: *all,
                yes: *yes,
                force: *force,
            };
            commands::update::run(&scope, &Catalog::load(cli.refresh)?, &unique(skills), &opts)
        }
        Command::Pin { skill } => commands::pin::run(&scope, skill, true),
        Command::Unpin { skill } => commands::pin::run(&scope, skill, false),
        Command::Rollback { skill } => commands::rollback::run(&scope, skill),
        Command::SelfUpdate { check } => return commands::self_update::run(*check),
    };

    // Even after a failure: some skills may have been installed or removed before it.
    projects::track(&scope);
    if result.is_ok() {
        release::hint_if_outdated();
    }
    result
}

/// The names in the order given, without repeats. Handling a skill twice in one run
/// would back it up twice, and the second backup would overwrite the first.
fn unique(names: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    // `insert` returns false for a name already seen.
    names.iter().filter(|n| seen.insert(*n)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn unique_keeps_first_occurrences_in_order() {
        let names = ["b", "a", "b", "c", "a"].map(String::from);
        assert_eq!(unique(&names), ["b", "a", "c"]);
    }
}
