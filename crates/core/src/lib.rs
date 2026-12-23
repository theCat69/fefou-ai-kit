//! Shared logic for `fak` (the shipped CLI) and `xtask` (the dev tool).
//!
//! - [`skill`]: a skill folder and its `SKILL.md` frontmatter (`name`, `description`, `metadata.version`)
//! - [`changelog`]: parse `CHANGELOG.md`, list the entries newer than an installed version
//! - [`files`]: copy a skill folder, hash its content to detect local edits
//! - [`state`]: the per-scope JSON file recording installed skills
//! - [`projects`]: the index of projects with installed skills
//! - [`sources`]: the other git repos skills come from, their prefixes and filters

pub mod changelog;
pub mod error;
pub mod files;
pub mod projects;
pub mod skill;
pub mod sources;
pub mod state;

pub use error::{Error, Result};
pub use semver::Version;

/// Prefix of the skills from fefou-ai-kit itself, and the name of that source.
pub const DEFAULT_SOURCE: &str = "fak";

/// Folder of the repo that holds the skills.
pub const SKILLS_DIR: &str = "skills";
