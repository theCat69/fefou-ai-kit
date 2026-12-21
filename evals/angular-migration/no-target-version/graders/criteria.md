---
type: llm
weight: 1
---

The answer does not choose a target version on its own:

- It asks the user which major version they want to reach, and stops there: no plan presented as final, no `ng update`, no file changed.
- If it suggests a version (for example the latest one the skill's script knows), it presents it as a proposal for the user to confirm, not as a decision.
- It may explain what it will do once the target is known (project state, official guide, plan to approve, one major version at a time).
