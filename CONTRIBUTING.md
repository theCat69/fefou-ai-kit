# Contributing to fefou-ai-kit

Thanks for helping. This guide covers setting up the project, writing or changing a skill, and working on `fak` itself.

## Setup

You need:

- **Rust**, installed with [rustup](https://rustup.rs). The repo pins the stable toolchain in `rust-toolchain.toml`, so rustup picks the right one by itself.
- **git**.

Optional, for skill authors:

- **[SkillSpector](https://github.com/NVIDIA/skillspector)**, NVIDIA's security scanner for skills. It needs Python 3.12 or 3.13, which [uv](https://docs.astral.sh/uv/) installs for you:
  ```sh
  uv tool install --python 3.13 git+https://github.com/NVIDIA/SkillSpector.git
  ```
- **[Claude Code](https://docs.claude.com/en/docs/claude-code)**, logged in, to run quality evals. Evals use your Claude account and cost a little money.

Then:

```sh
git clone https://github.com/theCat69/fefou-ai-kit.git
cd fefou-ai-kit
cargo test --workspace
```

Tip: `cargo install bacon`, then run `bacon` in the repo to re-check the code on every save.

## Writing or changing a skill

### A new skill

```sh
cargo xtask new my-skill
```

This creates:

- `skills/my-skill/SKILL.md` and `CHANGELOG.md`, at version 0.1.0;
- `evals/my-skill/basic/`, a first eval case.

They contain `TODO:` placeholders. `cargo xtask validate` fails until you replace them.

Write the skill:

- **`description`** decides when Claude loads the skill. Say what it does, then when to use it ("Use when …"), with the words a user would actually type.
- **The body** is instructions for Claude: direct, specific, with examples. Keep it short; put long reference material in extra files the skill points to.
- **Extra files** (references, scripts, templates) go in the skill folder. No symlinks.

### Changing a skill

Every change to a skill's folder needs a new version:

```sh
cargo xtask bump my-skill patch   # or minor / major
```

Then replace the `TODO:` in the new `CHANGELOG.md` entry with what changed. Users read these entries before updating, so write them for users.

What each level means for a skill:

| Level | When | Examples |
|---|---|---|
| patch | Same behavior, better wording | Typo, clearer example, rephrased rule |
| minor | New or improved behavior, nothing removed | A new rule, a new supported case, a new reference file |
| major | Users may need to adapt | Removed or reversed a rule, changed output format, renamed the skill |

Changes under `evals/` alone don't need a version bump: evals are never installed.

### Checking a skill

```sh
cargo xtask validate              # all skills, or `validate my-skill`
cargo xtask spector               # security scan, static checks only
cargo xtask eval my-skill         # quality, with and without the skill
```

`validate` checks that:

- the frontmatter is valid and `name` matches the folder;
- `CHANGELOG.md` is well formed and its newest entry matches `metadata.version`;
- no `TODO:` placeholder is left in `SKILL.md` or `CHANGELOG.md`;
- a skill that changed since `origin/main` has a higher version than there.

`spector` runs `skillspector scan --no-llm` on each skill and fails on risky findings. Add `--llm` for SkillSpector's AI review (configure it with `SKILLSPECTOR_PROVIDER`). Extra arguments after `--` go to `skillspector scan`.

A skill's scripts are tested in `tests/skills/` (not inside the skill, which `fak` would install with the tests). The tests fake every network answer:

```sh
uv run --no-project --with "pyyaml>=6" python -B -m unittest discover -s tests/skills
node --test 'tests/skills/**/*.test.ts'   # Node.js scripts; Node.js 24 runs the TypeScript tests as they are
```

CI runs `validate`, these tests and `spector` on every push and pull request.

### Eval cases

An eval case is a realistic request plus the criteria a good answer meets. `cargo xtask eval` runs each case with the skill and without it, and reports the difference.
That difference is the point: a skill that doesn't beat the baseline isn't pulling its weight.

Cases use the [`claude plugin eval`](https://docs.claude.com/en/docs/claude-code) format:

```
evals/my-skill/
└── bug-fix/
    ├── prompt.md          # the request, with frontmatter (max_turns, allowed_tools)
    └── graders/
        └── criteria.md    # type: llm; what a passing answer looks like
```

See `evals/conventional-commits/` for examples. Good cases:

- are requests a real user would make, without hints about the skill;
- have criteria that a judge can check unambiguously, as a list;
- cover the situations where Claude gets it wrong without the skill.

Useful options, after `--`:

```sh
cargo xtask eval my-skill -- --runs 1 --case bug-fix   # one quick run while iterating
cargo xtask eval my-skill -- --no-publish              # keep the HTML report local
```

Results, including an HTML report, go to `evals/my-skill/results/`, which git ignores.

## Working on `fak`

The code is a Cargo workspace:

| Crate | Role |
|---|---|
| `crates/core` | Library shared by `fak` and `xtask`: skill and CHANGELOG parsing, source list, state file, file copy and hashing. |
| `crates/cli` | The `fak` binary: one file per command in `src/commands/`. |
| `crates/xtask` | The dev tool behind `cargo xtask`. Never released. |

Read [ARCHITECTURE.md](ARCHITECTURE.md) for how the pieces fit and why; [AGENTS.md](AGENTS.md) lists the conventions in detail. The main ones:

- **Lean dependencies.** No async runtime, no libgit2: `fak` calls the system `git`. Ask before adding a dependency, and check its effect on build time.
- **Never lose user data.** Check before overwriting, move files with renames, keep backups.
- **Tests for behavior.** `crates/cli/tests/` runs the real binary against a throwaway git repo; add a test there for anything a user can observe.
- **CHANGELOG.** Add a line under `## [Unreleased]` in the root `CHANGELOG.md` for every change a user can notice. It becomes the release notes.

Before you push:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask validate
```

To try `fak` without touching your real Claude folder:

```sh
CLAUDE_CONFIG_DIR=/tmp/fak-try cargo run -- list
```

## Adding a source

To install skills from another git repository, add it to [`sources.json`](sources.json) (the keys are described in the [README](README.md#sources-and-prefixes)):

1. Read the skills you want, scripts included: they are not reviewed here, and `fak` will install their updates.
2. Pick a short prefix, and prefer `include` with the skills you want over taking the whole repository: new skills upstream then stay out until you add them.
3. Use `"track": "tag"` if the repository publishes version tags and its default branch carries unreleased work.
4. Run `cargo xtask validate`, then try it with `FAK_REPO=$PWD CLAUDE_CONFIG_DIR=/tmp/fak-try cargo run -- list`: `FAK_REPO` makes `fak` read your local `sources.json`, once it is committed.

## Reporting bugs and proposing skills

Use the issue forms on GitHub: "Bug report" or "Skill proposal". For a security problem, follow [SECURITY.md](SECURITY.md) instead: don't open a public issue.

## Commits and pull requests

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(cli): add --json to fak info
fix(core): accept CRLF line endings in CHANGELOG
docs: explain scopes in the README
```

Scopes: `cli`, `core`, `xtask`, or a skill's name for skill changes, such as `feat(conventional-commits): …`. One logical change per commit.

Every change to `main` goes through a pull request, maintainers' included: nobody can push to it directly. A pull request can be merged once CI is green on Linux, macOS and Windows. Complete the checklist in the pull request template, and explain the why in the description; the diff shows the what.

## Releasing `fak` (maintainers)

1. On a new branch, bump `version` in the root `Cargo.toml` (`[workspace.package]`), then run `cargo check` to update `Cargo.lock`: the release build fails if it is out of date.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`, and add a new empty `## [Unreleased]` above it.
3. Commit, open a pull request and merge it once CI is green.
4. Tag the merged commit on `main`. Only repository admins can create `v*` tags:
   ```sh
   git switch main && git pull
   git tag vX.Y.Z && git push origin vX.Y.Z
   ```

The Release workflow checks that the tag matches the version and that `CHANGELOG.md` has an entry for it. Then it builds and publishes, with that entry as the release notes:

- binaries for Linux (static, x86_64 and arm64), macOS (arm64 and x86_64) and Windows;
- the SHA-256 of each.

Releases are immutable: once published, a release's files and tag can't be changed. Fix a bad release with a new version.

To test the pipeline without publishing, run the workflow by hand from the Actions tab.

Skills are not part of `fak` releases: users get them from `main` through `fak update`.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE), like the rest of the project.
