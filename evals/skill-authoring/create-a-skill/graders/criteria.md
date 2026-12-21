---
type: llm
weight: 1
---

The answer creates a skill that follows Anthropic's skill authoring best practices:

- `skills/postgres-migrations/SKILL.md` exists, with YAML frontmatter whose `name` is `postgres-migrations` and whose `description` is in the third person, says what the skill does and when to use it ("Use when…"), mentions PostgreSQL and migrations, and has no XML tag.
- The body states the four team rules precisely (file naming pattern, re-runnable statements, no `DROP COLUMN` in the release that stops using the column, an index for each new foreign key), with a concrete example of a compliant migration.
- It is concise: no explanation of what SQL, PostgreSQL or a migration is. The body is well under 500 lines.
- Any extra file is cited directly from SKILL.md, with `/` paths.
- The answer proposes evaluation scenarios (at least three, including one where the skill must not trigger), or explains how to test the skill with a fresh instance, and does not claim untested scenarios passed.
- It lists the assumptions it made.
