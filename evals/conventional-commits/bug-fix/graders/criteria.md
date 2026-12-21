---
type: llm
weight: 1
---

The answer is a commit message following the Conventional Commits spec:

- The first line has the form `fix: <description>` or `fix(<scope>): <description>`, with a lowercase scope such as `config` or `parser`. The type must be `fix`, since this is a bug fix.
- The description is in the imperative mood ("handle", "accept", "support"; not "fixed" or "fixes"), starts with a lowercase letter, and has no final period.
- The whole first line is 72 characters or fewer.
- If there is a body, a blank line separates it from the first line, and it explains why the change was needed rather than repeating the diff.
- There is no breaking-change marker (`!` or `BREAKING CHANGE:`): the behaviour only gets more permissive.
- There is no `Review-Addressed:` trailer: the change does not come from a code review.
