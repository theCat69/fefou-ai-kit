use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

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
    },
    /// Remove one or more installed skills.
    Uninstall {
        #[arg(required = true)]
        skills: Vec<String>,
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

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Command::List => "list",
            Command::Info { .. } => "info",
            Command::Install { .. } => "install",
            Command::Uninstall { .. } => "uninstall",
            Command::Outdated => "outdated",
            Command::Update { .. } => "update",
            Command::Pin { .. } => "pin",
            Command::Unpin { .. } => "unpin",
            Command::Rollback { .. } => "rollback",
            Command::SelfUpdate => "self-update",
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let _ = (cli.project, cli.json); // used from M2 on
    bail!("`fak {}` is not implemented yet", cli.command.name())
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
