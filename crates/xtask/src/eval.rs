//! `cargo xtask eval <skill>`: quality evaluation with `claude plugin eval`.
//!
//! `claude plugin eval` evaluates a plugin and looks for cases in its `evals/` folder.
//! Our skills and their evals live apart (evals must never be installed), so this assembles
//! a throwaway plugin in `target/xtask-eval/<skill>/`:
//!
//! ```text
//! .claude-plugin/plugin.json
//! skills/<skill>/   ← copy of skills/<skill>/
//! evals/            ← copy of evals/<skill>/ (minus past results)
//! ```
//!
//! `claude plugin eval` then runs every case with the skill and without it (baseline), so the
//! report shows what the skill adds. Results go to `evals/<skill>/results/<time>/` (git-ignored).

use std::{fs, process::Command, time::SystemTime};

use anyhow::{Context, Result, bail};
use fak_core::{files, skill::MANIFEST_FILE};

use crate::util::{evals_dir, require, root, select};

pub fn run(name: &str, extra: &[String]) -> Result<()> {
    require("claude", "see https://docs.claude.com/en/docs/claude-code")?;
    let skill = select(Some(name))?.remove(0);
    let cases = evals_dir().join(name);
    if !cases.is_dir() {
        bail!("no eval cases in evals/{name}/ (`cargo xtask new` creates a first one)");
    }

    let plugin = root().join("target/xtask-eval").join(name);
    files::remove_if_exists(&plugin)?;
    fs::create_dir_all(plugin.join(".claude-plugin"))?;
    let manifest = serde_json::json!({
        "name": name,
        "version": skill.require_version()?.to_string(),
        "description": skill.manifest.description,
    });
    fs::write(
        plugin.join(".claude-plugin/plugin.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    let skill_copy = plugin.join("skills").join(name);
    files::copy_dir(&skill.dir, &skill_copy)?;
    let skill_md = skill_copy.join(MANIFEST_FILE);
    fs::write(
        &skill_md,
        allow_model_invocation(&fs::read_to_string(&skill_md)?),
    )?;

    let plugin_evals = plugin.join("evals");
    fs::create_dir_all(&plugin_evals)?;
    for entry in fs::read_dir(&cases)? {
        let entry = entry?;
        if entry.file_name() == "results" {
            continue;
        }
        let to = plugin_evals.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            files::copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }

    let mut eval = Command::new("claude");
    eval.args(["plugin", "eval"]).arg(&plugin);
    if !extra.iter().any(|a| a == "--output-dir") {
        let stamp = humantime::format_rfc3339_seconds(SystemTime::now())
            .to_string()
            .replace(':', "-");
        eval.arg("--output-dir")
            .arg(cases.join("results").join(stamp));
    }
    eval.args(extra);

    println!(
        "==> claude plugin eval: {name} {} (plugin assembled in {})",
        skill.require_version()?,
        plugin.display()
    );
    let status = eval.status().context("cannot run claude")?;
    if !status.success() {
        bail!("claude plugin eval failed ({status})");
    }
    Ok(())
}

/// `SKILL.md` content without the frontmatter's `disable-model-invocation` line.
///
/// Cases are plain requests, so that the run without the skill can answer them too. Claude would
/// never load a user-only skill for them, and both runs would measure the baseline.
fn allow_model_invocation(content: &str) -> String {
    let mut fences = 0;
    content
        .split_inclusive('\n')
        .filter(|line| {
            if line.trim_end() == "---" {
                fences += 1;
            }
            // One fence seen: we are inside the frontmatter.
            !(fences == 1 && line.starts_with("disable-model-invocation:"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_only_skills_are_made_invocable_for_evals() {
        let skill = "---\nname: a\ndisable-model-invocation: true\nmetadata:\n---\n\nBody\n";
        assert_eq!(
            allow_model_invocation(skill),
            "---\nname: a\nmetadata:\n---\n\nBody\n"
        );
    }

    #[test]
    fn the_body_is_left_alone() {
        let skill = "---\nname: a\n---\n\ndisable-model-invocation: true\n";
        assert_eq!(allow_model_invocation(skill), skill);
    }
}
