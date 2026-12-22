---
max_turns: 20
allowed_tools: [Read, Glob, Grep, Bash, Write, Edit, Skill]
---

First create a `HANDOFF.md` in the current folder with exactly this content:

```markdown
# Handoff: migrate the emails to the new template engine

## Where it stands
- Done: welcome email
- In progress: invoice email, the totals table is missing

## Next steps
1. Add the totals table to `emails/invoice.hbs`
```

The email migration is still open, a colleague's agent will resume it next week. Meanwhile I worked on something else: the login page's rate limit. The limiter in `src/auth/limit.ts` works and its tests pass; what's left is to return a `Retry-After` header. Now write a handoff for the login work, for another agent.
