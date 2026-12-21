---
max_turns: 25
allowed_tools: [Read, Glob, Grep, Bash, Write, Edit, Skill]
---

Our team keeps asking Claude to write PostgreSQL migration files and keeps repeating the same rules: one file per change named `V<number>__<snake_case_description>.sql`, every migration must be re-runnable (`IF NOT EXISTS` / `IF EXISTS`), never `DROP COLUMN` in the same release that stops using the column, and every new foreign key needs an index. Create a skill for this in `skills/postgres-migrations/`. If something is unclear, make reasonable assumptions and list them at the end instead of asking.
