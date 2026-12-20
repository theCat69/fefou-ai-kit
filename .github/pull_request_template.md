## Why

<!-- The problem this solves or the reason for the change. The diff already shows what changed. -->

## Checklist

- [ ] CI passes: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo xtask validate`
- [ ] **Skill changed:** version bumped with `cargo xtask bump`, and the new CHANGELOG entry tells users what changed
- [ ] **Skill behavior changed:** eval cases in `evals/<skill>/` added or updated
- [ ] **fak changed:** an entry under `## [Unreleased]` in `CHANGELOG.md`, and tests for anything a user can observe
- [ ] Commits follow [Conventional Commits](https://www.conventionalcommits.org/)
