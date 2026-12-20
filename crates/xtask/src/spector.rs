//! `cargo xtask spector`: NVIDIA SkillSpector security scan, one skill folder at a time.
//!
//! SkillSpector exits 0 when a skill looks safe, 1 on risky findings (a CRITICAL issue or a
//! risk score above 50), 2 when the scan itself failed. Both 1 and 2 fail this command.

use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::util::{require, select};

pub const INSTALL: &str =
    "uv tool install --python 3.13 git+https://github.com/NVIDIA/SkillSpector.git";

pub fn run(only: Option<&str>, llm: bool, extra: &[String]) -> Result<()> {
    require("skillspector", INSTALL)?;
    let skills = select(only)?;

    let mut failed = Vec::new();
    for skill in &skills {
        println!("==> skillspector scan {}", skill.name());
        let mut scan = Command::new("skillspector");
        scan.arg("scan").arg(&skill.dir);
        if !llm {
            scan.arg("--no-llm"); // static analysis only: no model, no API key
        }
        let status = scan
            .args(extra)
            .status()
            .context("cannot run skillspector")?;
        if !status.success() {
            let why = match status.code() {
                Some(1) => "risky findings",
                Some(2) => "scan failed",
                _ => "error",
            };
            failed.push(format!("{} ({why})", skill.name()));
        }
    }

    if !failed.is_empty() {
        bail!("SkillSpector flagged: {}", failed.join(", "));
    }
    println!("SkillSpector: {} skill(s) passed", skills.len());
    Ok(())
}
