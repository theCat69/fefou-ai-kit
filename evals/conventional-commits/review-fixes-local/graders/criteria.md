---
type: llm
weight: 1
---

The answer is a Conventional Commits message for the last commit of a batch of local code review fixes:

- The first line has the form `fix: <description>` or `fix(<scope>): <description>`, in the imperative mood, lowercase, without a final period, 72 characters or fewer.
- The message ends with the trailer `Review-Addressed: local 3f2a91c..8b7d4e0`, on its own line, separated from the rest of the message by a blank line.
- There is exactly one `Review-Addressed:` line, and it does not use a pull request form such as `#<number> round <n>`.
