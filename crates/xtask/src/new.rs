//! `cargo xtask new <skill>`: a skill skeleton that `validate` rejects until the TODOs are filled.

use std::fs;

use anyhow::{Result, bail};
use fak_core::skill::{CHANGELOG_FILE, MANIFEST_FILE, validate_name};

use crate::util::{evals_dir, skills_dir, today};

pub fn run(name: &str) -> Result<()> {
    validate_name(name)?;
    let dir = skills_dir().join(name);
    let evals = evals_dir().join(name);
    if dir.exists() || evals.exists() {
        bail!("skills/{name} or evals/{name} already exists");
    }

    let title = name
        .split('-')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or(String::new(), |c| {
                c.to_uppercase().collect::<String>() + chars.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ");

    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join(MANIFEST_FILE),
        format!(
            r#"---
name: {name}
description: "TODO: what this skill does, then when to use it: Use when ..."
metadata:
  version: 0.1.0
---

# {title}

TODO: instructions for Claude.
"#
        ),
    )?;
    fs::write(
        dir.join(CHANGELOG_FILE),
        format!(
            "# Changelog\n\nAll notable changes to this skill are documented here.\n\
             The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) \
             and versions follow [SemVer](https://semver.org/).\n\n\
             ## [0.1.0] - {}\n\n### Added\n- First version.\n",
            today()
        ),
    )?;

    // One eval case in `claude plugin eval` format: a prompt and an LLM-graded criterion.
    let case = evals.join("basic");
    fs::create_dir_all(case.join("graders"))?;
    fs::write(
        case.join("prompt.md"),
        format!(
            "---\nmax_turns: 10\nallowed_tools: [Read, Glob, Grep, Skill]\n---\n\n\
             TODO: a realistic request where the {name} skill should make the answer better.\n"
        ),
    )?;
    fs::write(
        case.join("graders/criteria.md"),
        "---\ntype: llm\nweight: 1\n---\n\nTODO: what a successful answer looks like.\n",
    )?;

    println!("Created skills/{name}/ and evals/{name}/basic/.");
    println!("Fill in the TODOs, then run `cargo xtask validate {name}`.");
    Ok(())
}
