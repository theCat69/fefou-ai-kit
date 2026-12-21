---
name: conventional-commits
description: Write git commit messages following the Conventional Commits spec. Use when creating a commit, writing or fixing a commit message, or when the user asks for a "conventional" commit.
metadata:
  version: 0.2.0
---

# Conventional Commits

Write every commit message in this form:

```
<type>(<optional scope>): <description>

<optional body>

<optional footer(s)>
```

## Type

Pick the one that best describes the change:

| Type | Use for |
|---|---|
| `feat` | A new feature for the user |
| `fix` | A bug fix |
| `docs` | Documentation only |
| `refactor` | Code change that neither fixes a bug nor adds a feature |
| `perf` | Performance improvement |
| `test` | Adding or fixing tests |
| `build` | Build system or dependencies |
| `ci` | CI configuration |
| `chore` | Anything else that doesn't touch source or tests |

## Rules

- **Description**: imperative mood ("add", not "added"), lowercase first letter, no final period, 72 characters max for the whole first line.
- **Scope**: the area touched, in lowercase (`feat(cli): ...`). Leave it out when the change is broad.
- **Body**: explain *why*, not *what*; wrap at 72 characters; separate from the subject with a blank line.
- **Breaking changes**: add `!` after the type/scope (`feat(api)!: ...`) **and** a `BREAKING CHANGE: <explanation>` footer.
- **One logical change per commit.** If the staged diff mixes unrelated changes, suggest splitting it.
- Keep any trailers the user or tooling requires (e.g. `Co-Authored-By:`) as footers at the end.

## Code review fixes

When a commit ends a batch of fixes for a code review (comments on a pull request, or the findings
of a local review such as `/code-review`), add a `Review-Addressed:` trailer to that last commit, so
the history shows up to which commit the review was handled:

| Review | Trailer value |
|---|---|
| Pull request | `#<PR number> round <n>`: n is 1 plus the number of `Review-Addressed: #<PR number>` trailers already on the branch |
| Local | `local <base>..<head>`: short SHAs of the reviewed commits, as they were before the fixes; `local <head>+uncommitted` if the review covered uncommitted changes |

- Only the last commit of the batch carries it. A review that needed no commit gets no trailer.
- Add it with `git commit --trailer "Review-Addressed: <value>"`. If the batch ends on another
  commit that is not pushed yet, move the trailer with `git commit --amend`; never amend a pushed
  commit.
- Find the last marked commit: `git log -1 --grep='^Review-Addressed:'`.

## Examples

```
fix(parser): accept CRLF line endings in frontmatter
```

```
feat(cli)!: rename `fak remove` to `fak uninstall`

`remove` was easy to confuse with removing the CLI itself.

BREAKING CHANGE: `fak remove` no longer exists; use `fak uninstall`.
```

```
fix(orders): return 0 for an empty cart total

Addresses the review threads on computeTotal and its tests.

Review-Addressed: #57 round 2
```
