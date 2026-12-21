//! Every skill in this repo must load, and its CHANGELOG must match its version.
//! (A first, cheap version of `cargo xtask validate` that runs with `cargo test`.)

use std::path::Path;

use fak_core::{SKILLS_DIR, skill};

#[test]
fn repo_skills_are_valid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(SKILLS_DIR);
    let skills = skill::discover(&root).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!skills.is_empty(), "no skills found in {}", root.display());

    for skill in skills {
        let changelog = skill.changelog().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(
            &changelog.latest().version,
            skill.require_version().unwrap_or_else(|e| panic!("{e:?}")),
            "{}: latest CHANGELOG entry must match metadata.version",
            skill.name()
        );
    }
}
