//! Shared logic for `fak` (the shipped CLI) and `xtask` (the dev tool).
//!
//! - [`skill`]: a skill folder and its `SKILL.md` frontmatter (`name`, `description`, `metadata.version`)
//! - [`changelog`]: parse `CHANGELOG.md`, list the entries newer than an installed version
//! - [`state`]: the per-scope JSON file recording installed skills

pub mod changelog;
pub mod error;
pub mod skill;
pub mod state;

pub use error::{Error, Result};
pub use semver::Version;

/// Folder of the repo that holds the skills.
pub const SKILLS_DIR: &str = "skills";
