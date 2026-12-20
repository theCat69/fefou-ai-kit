mod commands;
mod repo;
mod scope;
mod status;
mod ui;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

use crate::{repo::Repo, scope::Scope};

/// Install, update and manage Claude Code skills from fefou-ai-kit.
#[derive(Parser)]
#[command(name = "fak", version, about)]
struct Cli {
    /// Act on the current project's `.claude/skills` instead of `~/.claude/skills`.
    #[arg(long, global = true)]
    project: bool,

    /// Machine-readable output (for `list` and `outdated`).
    #[arg(long, global = true)]
    json: bool,

    /// Fetch the skills repo now, even if the cached copy is recent.
    #[arg(long, global = true)]
    refresh: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List installed and available skills with their status.
    List,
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
    /// Update skills (interactive unless `--yes`).
    Update {
        skills: Vec<String>,
        /// Update every outdated, non-pinned skill.
        #[arg(long, conflicts_with = "skills")]
        all: bool,
        /// Don't ask for confirmation.
        #[arg(long, short)]
        yes: bool,
    },
    /// Exclude a skill from `update --all`.
    Pin { skill: String },
    /// Include a pinned skill in `update --all` again.
    Unpin { skill: String },
    /// Restore the version installed before the last update.
    Rollback { skill: String },
    /// Update fak itself from the latest GitHub release.
    SelfUpdate,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let scope = Scope::resolve(cli.project)?;

    match &cli.command {
        Command::List => commands::list::run(&scope, &Repo::sync(cli.refresh)?, cli.json),
        Command::Info { skill } => commands::info::run(&scope, &Repo::sync(cli.refresh)?, skill),
        Command::Install { skills, force } => {
            commands::install::run(&scope, &Repo::sync(cli.refresh)?, skills, *force)
        }
        Command::Uninstall { skills, force } => commands::uninstall::run(&scope, skills, *force),
        Command::Outdated
        | Command::Update { .. }
        | Command::Pin { .. }
        | Command::Unpin { .. }
        | Command::Rollback { .. }
        | Command::SelfUpdate => bail!("this command is not implemented yet"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
