---
max_turns: 20
allowed_tools: [Read, Glob, Grep, Bash, Write, Edit, Skill]
---

Write the description of my pull request. It adds a `Retry-After` header to the 429 responses of the login rate limiter in `src/auth/limit.ts`, because mobile clients retried in a loop, and it adds a test for it. Reply with the description only.
