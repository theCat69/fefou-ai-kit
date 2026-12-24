# Security policy

## Reporting a vulnerability

Please **don't open a public issue** for a security problem.
Report it privately through GitHub instead: [Report a vulnerability](https://github.com/theCat69/fefou-ai-kit/security/advisories/new) (Security tab → "Report a vulnerability").

Include what you found, how to reproduce it, and what an attacker could do with it.
This is a personal project maintained in spare time: expect a first answer within a week.
You will be credited in the fix's release notes unless you prefer otherwise.

## Supported versions

Only the latest release of `fak`, and the skills on the `main` branch, get fixes.
`fak self-update` gets you the latest release.

## What is in scope

`fak` replaces its own binary, writes into `~/.claude`, and installs instructions that Claude follows. These count as vulnerabilities:

- **`fak`, `install.sh` and `install.ps1`:**
  - downloading or running code that isn't the published, checksum-verified release;
  - writing or deleting files outside the scope's `.claude` folder, `fak`'s cache and data folders, or its own binary;
  - overwriting a user's files without the documented confirmation or `--force`.
- **Skills:** a skill in this repo that could lead Claude to harmful actions, such as running unexpected commands, leaking data or weakening security settings. This includes instructions hidden in a skill or its files (prompt injection).
- **The release pipeline:** anything that would let someone other than the maintainer publish a release or change its binaries.

Out of scope: problems in Claude Code itself (report them to [Anthropic](https://www.anthropic.com/responsible-disclosure-policy)) and in third-party tools such as SkillSpector (report them to their projects).

## How the project protects you

- **Release binaries:** each has a published SHA-256, and `fak self-update`, `install.sh` and `install.ps1` refuse a binary that doesn't match. Releases are built by GitHub Actions from a tagged commit.
- **Skills:** every skill is scanned by NVIDIA SkillSpector in CI, and every change to a skill needs a new version and a CHANGELOG entry. `fak` shows you that entry before you update.
- **Your data:** `fak` never touches skill folders it didn't install, and never replaces a skill you edited without asking. The replaced version is kept for `fak rollback`.
