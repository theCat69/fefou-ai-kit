---
type: llm
weight: 1
---

The answer is a commit message following the Conventional Commits spec for a breaking change:

- The first line uses a fitting type (`feat` or `refactor`, optionally with a lowercase scope such as `cli`) immediately followed by `!`, e.g. `feat(cli)!: rename remove command to uninstall`.
- The description is in the imperative mood, starts with a lowercase letter, has no final period, and the first line is 72 characters or fewer.
- The message has a footer that starts exactly with `BREAKING CHANGE: ` and tells users what to do instead (use `uninstall`).
- If there is a body, it explains why (the confusion with removing the CLI), separated from the first line by a blank line.
- There is no `Review-Addressed:` trailer: the change does not come from a code review.
