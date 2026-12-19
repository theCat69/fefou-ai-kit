//! Shared logic for `fak` (the shipped CLI) and `xtask` (the dev tool).
//!
//! Planned modules (milestone M1):
//! - `skill`: a skill folder and its `SKILL.md` frontmatter (`name`, `description`, `metadata.version`)
//! - `changelog`: parse `CHANGELOG.md`, list the entries between two versions
//! - `state`: the per-scope JSON file recording installed skills

/// Folder of the repo that holds the skills.
pub const SKILLS_DIR: &str = "skills";
