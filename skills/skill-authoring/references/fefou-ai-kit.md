# Conventions of the fefou-ai-kit repo

Apply these on top of the general rules when the skill lives in `skills/<name>/` of the
fefou-ai-kit repo, whose `fak` CLI installs skills from it. The repo's CONTRIBUTING.md prevails in
case of a difference.

## Contents

- Structure and frontmatter
- Creating a skill
- Eval cases
- Version and changelog
- Scripts
- Files cited in SKILL.md
- Checks before the pull request

## Structure and frontmatter

- One skill per need, flat in `skills/<name>/`. For a family of rules that vary by technology or
  case (e.g. code review for Angular, TypeScript, Java), write **a single** skill that picks the
  variant and loads its reference file (`references/<variant>.md`), not one skill per variant plus
  an orchestrating skill: each installed skill is loaded on its description alone, and nothing then
  guarantees the orchestrator runs first.
- `fak` installs the whole folder: put in it only what Claude needs (`SKILL.md`, `CHANGELOG.md`,
  `references/`, `scripts/`, `assets/`). No tests, eval cases or symlinks: `fak` refuses symlinks,
  and `cargo xtask validate` reports them.
- Frontmatter: `name`, `description` and `metadata`, with `version` (required, never at the top
  level) and optionally `tags` (1 to 5 lowercase keywords separated by commas **on one line,
  without brackets**, since the specification only allows strings in `metadata`). Claude Code
  fields are allowed when the skill needs them, such as `disable-model-invocation: true` for a
  skill that only the user starts; the static check's `WARN` about them is expected.
- `description` on **one line**, as strict YAML: no ": " (colon followed by a space) in the text,
  or the frontmatter becomes unreadable for parsers.
- Skills are written in English.
- Sections used by the existing skills: `## Purpose`, `## Prerequisites`, `## Instructions: …`,
  `## Examples`, `## FAQ` (table Symptom / Likely cause / Fix, with the real error messages) and
  `## Limitations`; for a skill with scripts, a table `| Script | Role | Arguments | Use |`. Real
  content only: no empty section.
- Sources in a `sources` Markdown file in the skill's `references/` folder, with the official links
  and the date they were checked.

## Creating a skill

```bash
cargo xtask new <name>
```

It creates `skills/<name>/` (SKILL.md and CHANGELOG.md at 0.1.0) and a first eval case in
`evals/<name>/basic/`, with `TODO:` placeholders that `cargo xtask validate` rejects until they
are filled. Set the version to 1.0.0 only if the skill is ready to be relied on.

## Eval cases

The scenarios of "Creation", step 2, are written as `claude plugin eval` cases, outside the skill:

```
evals/<name>/<case>/
├── prompt.md            # frontmatter max_turns, allowed_tools; then the user's request
└── graders/
    └── criteria.md      # frontmatter type: llm, weight; then what a good answer does
```

- `prompt.md`: a realistic request, with the facts the answer needs (a diff, an error message).
  `allowed_tools` lists the tools the case needs, for example `[Read, Glob, Grep, Bash, Skill]`.
- `criteria.md`: checkable behaviors, one per bullet, including what the answer must **not** do.
- `cargo xtask eval <name>` runs each case with and without the skill and compares the scores. It
  runs Claude and **costs money**: run it only when the user asks.
- Changes under `evals/` alone need no version bump.

## Version and changelog

`metadata.version` is MAJOR.MINOR.PATCH. `CHANGELOG.md` follows Keep a Changelog: one
`## [x.y.z] - YYYY-MM-DD` entry per version, newest first, whose version matches
`metadata.version` (no `[Unreleased]` entry for skills).

```bash
cargo xtask bump <name> patch|minor|major
```

It updates the version and adds a dated entry with a `TODO:` to replace by a user-facing
description of the change.

| Level | When |
|---|---|
| major | Users may need to adapt: a rule removed or reversed, a section removed, a different output format, a renamed skill |
| minor | New or improved behavior, nothing removed: a new rule, section, script or supported case |
| patch | Same behavior with better wording: typo, link, clearer example |

A broadened or refocused description changes triggering: minor (major if the skill stops covering
a case it covered). Every change to a skill under `skills/` needs a bump; never edit the version or
date of a released entry.

## Scripts

- Python 3 with the standard library (plus PyYAML if needed).
- Exception: JavaScript (`.mjs`, Node.js 18 or later, no dependency) for a skill used only in
  Node.js projects (Angular…), where Node.js is always present and Python may not be.
- In SKILL.md, give the command for Linux/macOS (`python3`) and Windows (`py -3`); the script must
  not crash on a character the Windows console cannot display.
- Tests live outside the skill, in `tests/skills/`, and fake every network answer:
  - Python: `tests/skills/test_<skill_name>.py` (`unittest`, script loaded with `importlib`), run
    with `uv run --no-project --with "pyyaml>=6" python -B -m unittest discover -s tests/skills`
    (`-B` keeps `__pycache__` out of the skill);
  - Node.js: `tests/skills/<name>.test.ts` (`node:test`, the script run as a separate process),
    run with `node --test 'tests/skills/**/*.test.ts'` (a glob: Node.js 24 does not search a folder).

## Files cited in SKILL.md

SkillSpector looks in the skill folder for each mention in SKILL.md that looks like a file. When
there is none, it lists a `reference_missing` finding, even if the text did not mean a file of the
skill. It does not fail the scan, but it adds noise. What looks like a file:

- a name with an extension (1 to 12 letters or digits after the last dot) written in backticks or
  quotes, such as the Gradle build file, a version number like 3.0.3, or a host name;
- a path with a slash and an extension, even without backticks, such as config.json in a public
  folder written as a path;
- anything that starts with a dot and a slash, even in a code block, such as the Gradle wrapper
  called through a relative path.

Use backticks or quotes for such names only when they are the skill's own files (`references/…`,
`scripts/…`, `assets/…`). Write the rest as plain text: file names of the user's project, versions,
hosts, plugin or class identifiers. For example: "edit build.gradle", "OpenAPI 3.0.3", "the
config.json file of the public folder", "run gradlew build from the project root".

## Checks before the pull request

```bash
cargo xtask validate <name>      # frontmatter, CHANGELOG, TODOs, symlinks, version bump
cargo xtask spector <name>       # SkillSpector static scan, as in CI
# if the skill has Python scripts:
uv run --no-project --with "pyyaml>=6" python -B -m unittest discover -s tests/skills
node --test 'tests/skills/**/*.test.ts'   # if it has Node.js scripts
```

- Add the skill to the "Skills in this repo" table of README.md, and say there if its scripts need
  Python or Node.js.
- Read each SkillSpector finding; fix it, or explain in the pull request why it is acceptable.
- Commit with the skill's name as the scope: `feat(<name>): …`.
