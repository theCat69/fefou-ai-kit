---
max_turns: 6
allowed_tools: [Read, Glob, Grep, Skill]
---

In our CLI I renamed the `remove` command to `uninstall`, because people confused it with removing the CLI itself. The old `remove` command no longer exists, so scripts that call it will break.

Write the commit message for this change. Reply with the commit message only.
