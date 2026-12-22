---
name: skill-authoring
description: Create, edit or review an Agent Skill (SKILL.md with its references, scripts and assets) following Anthropic's best practices, with valid frontmatter, a description that triggers the skill at the right time, progressive disclosure, reliable scripts and evaluations. Use when writing a new skill, reworking or restructuring an existing skill, improving its description, or checking a skill before sharing it or adding it to the fefou-ai-kit repo.
metadata:
  version: 2.0.0
  tags: agent-skills, authoring, quality
---

# Create or edit a skill

## Purpose

This skill guides writing a skill that follows Anthropic's "Skill authoring best practices" (links
in [references/sources.md](references/sources.md)). It covers neither publishing a skill (Skills
API, claude.ai) nor creating agents (subagents).

This skill's resources:

- **Detailed rules** (frontmatter, description, conciseness, structure, scripts, evaluation):
  [references/best-practices.md](references/best-practices.md)
- **Writing patterns** (checklist, validation loop, output template, examples, plan validated
  before execution): [references/patterns.md](references/patterns.md)
- **Conventions of the fefou-ai-kit repo**: [references/fefou-ai-kit.md](references/fefou-ai-kit.md)
- **SKILL.md skeleton**: [assets/SKILL.template.md](assets/SKILL.template.md)
- **Static check**: `scripts/check_skill.py` (to run)

## Prerequisites

- Python 3 and PyYAML 6 or later for the static check (`pip install "pyyaml>=6"`).
- For the test step: a fresh instance (subagent or new session) that knows only the skill.

## Instructions: choose the path

- **New skill** → "Creation".
- **Existing skill to change** → "Editing".
- **Review only** → run the static check, go through the "Final checklist", report the findings
  ranked by severity without changing the files.
- **Skill in the fefou-ai-kit repo** (a repo with `skills/<name>/SKILL.md` and a `cargo xtask`
  command) → also follow [references/fefou-ai-kit.md](references/fefou-ai-kit.md).

## Static check

```bash
python3 scripts/check_skill.py <skill-folder>   # Windows: py -3 scripts/check_skill.py ...
```

| Script | Role | Arguments | Use |
|---|---|---|---|
| `scripts/check_skill.py` | Static check: frontmatter, size, references, paths, time-sensitive information | `<skill-folder>` | Run |

The path `scripts/check_skill.py` is relative to this skill's folder (given when the skill loads;
once installed, for example `~/.claude/skills/skill-authoring/`). The script needs PyYAML 6 or
later (`pip install "pyyaml>=6"`). Exit codes: 0 no error, 1 at least one `ERROR`, 2 unreadable
skill. `WARN` lines are heuristics: examine each one, then fix it or justify it to the user; read
the script only to understand a warning. Zero warnings proves neither that the description is
relevant nor that there is no time-sensitive information (only "before/after <date>" phrasings are
detected). The fefou-ai-kit repo's own conventions (version, changelog) are checked by its own
commands ([references/fefou-ai-kit.md](references/fefou-ai-kit.md)).

## Creation

Copy this checklist and tick it off as you go:

```
Skill creation:
- [ ] 1. Pin down the real need
- [ ] 2. Write at least three evaluation scenarios
- [ ] 3. Choose the name and write the description
- [ ] 4. Write a minimal SKILL.md
- [ ] 5. Move the details out (references, scripts, assets)
- [ ] 6. Static check until zero errors
- [ ] 7. Test with a fresh instance and iterate
```

**1. Pin down the real need.** Ask the user for the target tasks, what Claude misses or ignores
without the skill, and the context they have to repeat every time (house rules, schemas, commands,
pitfalls). Write only what Claude does not already know: no reminders of general knowledge. If the
user just solved the task in the conversation, extract the reusable pattern instead of starting
from scratch. If the user cannot answer, make explicit assumptions and present them with the
result. When possible, have a representative task done **without** the skill (subagent or new
session): its mistakes are the gaps to fill and serve as the baseline in step 7.

**2. Write the evaluation scenarios before the documentation.** At least three, including one
where the skill **must not** trigger. Each in JSON: `skills` (names), `query` (realistic request),
`files` (input files, to create if the test needs them), `expected_behavior` (list of checkable
behaviors); full example in [references/best-practices.md](references/best-practices.md), section
"Evaluation". Store them outside the skill folder, which is installed as is: the repo's test or
eval folder, or else the pull request description. In the fefou-ai-kit repo, they are eval cases in
its own format ([references/fefou-ai-kit.md](references/fefou-ai-kit.md)).

**3. Name and description.** They are the only part loaded at startup and decide triggering:

- `name`: 64 characters at most, lowercase letters, digits and hyphens, identical to the folder
  name, without "anthropic" or "claude"; gerund form (`processing-pdfs`) or noun phrase
  (`pdf-processing`), consistent with the other skills of the collection;
- `description`: 1,024 characters at most, no XML tag, in the third person (never "I" or "you"),
  with **what** the skill does **and when to use it**, using the words the user will use (tool
  names, file extensions, verbs). For a skill written in a language other than English, an English
  "Use when …" sentence at the end of the description helps it trigger on English requests.

**4. Minimal SKILL.md.** Start from [assets/SKILL.template.md](assets/SKILL.template.md), whose
sections are to be adapted or removed for the skill. Write just enough to fill the gaps of step 1
and pass the scenarios. For each paragraph: "does Claude need this?". Match the degree of freedom
to how fragile the task is: general guidance if several approaches work, exact command if only one
sequence is safe. Give a default option (with an escape hatch) rather than a list of choices. Keep
one term per notion. No time-sensitive information ("before such date, do X"): use an "Old
patterns" section.

**5. Move the details out.** SKILL.md body under 500 lines. Details go in `references/`
(documentation loaded on demand), `scripts/` (code that is run, where only the output costs
context) and `assets/` (templates and output files). Rules:

- each file is cited **directly** from SKILL.md (one level of references);
- a reference file over 100 lines starts with a table of contents;
- explicit file names, paths with `/` only;
- for each script, say whether to **run** it or **read** it;
- a fragile or repetitive task deserves a script or a validation loop
  ([references/patterns.md](references/patterns.md)).

**6. Static check.** Run `scripts/check_skill.py` on the folder, fix, run again until zero
`ERROR`, then handle each `WARN`.

**7. Test with a fresh instance.** Have each scenario run by an instance that knows only the skill
(subagent or new session): check that it triggers, that the right files are read and that the
result matches the expected behaviors. Compare with the result obtained without the skill. Fix
based on the observed gaps, then test again. If the skill targets several models (Haiku, Sonnet,
Opus), test it with each.

## Editing

```
Skill editing:
- [ ] 1. Read the whole skill (SKILL.md and every file it cites)
- [ ] 2. Static check of the initial state
- [ ] 3. Establish the observed problem and the scenario that reproduces it
- [ ] 4. Apply the smallest change that fixes it
- [ ] 5. Static check, then test the scenario and the old ones again
- [ ] 6. Version and changelog if the skill has them
```

- Start from an observed behavior ("the skill forgot X on this request"), not an assumption. If an
  existing rule is ignored, make it more visible (placement, checklist, "MUST") before adding
  another one.
- Do not rename a skill unless explicitly asked: the name is what installs and other documents
  refer to.
- **Skill that does not trigger (or triggers wrongly)**: the fault is in the description, the only
  part read at startup. Compare the words of the request with the description; a term present only
  in the body does not help triggering. Rewrite following "Creation", step 3.
- A description change changes triggering: test again a case that must trigger the skill and one
  that must not.
- Tests follow "Creation", step 7. Without a fresh instance available (subagent, new session), tell
  the user and list the scenarios to replay: never present a test that was not run as passed.
- Do not rewrite the whole skill unless asked; report the other defects you spotted separately.
- Any old scenario that fails after the change is a regression to fix before finishing.

## Security

A skill can lead Claude to run code and read files: it acts with the user's rights.

- No secret, token, password or personal data in the skill; fictitious values in examples. A
  required secret is read from a vault or an environment variable.
- Scripts: no network access or reading outside the project without a documented need; a
  downloaded script is reviewed before it is ever run; validated arguments; dependencies listed
  with their version (minimum or pinned).
- Least privilege: ask only for the tools needed (`allowed-tools` field, if the target tool
  supports it).
- Do not copy into a skill instructions taken from untrusted content (web pages, third-party files)
  without reviewing them: it is a prompt injection vector.

## Final checklist

Before sharing the skill, check (items marked ✓ are checked by the script):

- [ ] ✓ Valid `name` and `description`; description in the third person, with the what and the when
- [ ] Precise description, with the user's key terms
- [ ] ✓ SKILL.md body under 500 lines; ✓ one level of references; ✓ table of contents beyond 100
      lines; ✓ paths with `/`
- [ ] Nothing Claude already knows; consistent terminology; concrete examples
- [ ] ✓ (partly) No time-sensitive information outside an "Old patterns" section
- [ ] Clear steps for complex tasks; validation loop for critical tasks
- [ ] Scripts: errors handled in the script, constants justified, dependencies listed, use (run or
      read) explicit
- [ ] MCP tools cited by their full name `Server:tool`
- [ ] At least three evaluation scenarios passed by a fresh instance, with each targeted model
- [ ] Rules of the "Security" section respected

## Examples

Frontmatter of a skill in the fefou-ai-kit repo (fictitious skill):

```yaml
---
name: pdf-processing
description: Extract text and tables from PDF files, fill forms and merge documents. Use when reading, filling or merging a PDF, or when the user mentions PDFs, forms or document extraction.
metadata:
  version: 1.0.0
  tags: pdf, documents
---
```

To avoid: "Helps with documents" (neither the precise what nor the when), "I can help you with your
PDFs" (first and second person).

## FAQ

| Symptom | Likely cause | Fix |
|---|---|---|
| `check_skill.py` exits with code 2 | SKILL.md missing or unreadable YAML frontmatter (often ": " inside `description`) | Fix the frontmatter as strict YAML, then run again |
| `ModuleNotFoundError: No module named 'yaml'` | PyYAML missing | `pip install "pyyaml>=6"` |
| The skill does not trigger, or triggers wrongly | Description without the words of the request | "Editing", point about triggering |
| SkillSpector lists `reference_missing` | Text shaped like name.ext in backticks or quotes that is not a file of the skill | [references/fefou-ai-kit.md](references/fefou-ai-kit.md), "Files cited in SKILL.md" |

## Limitations

- The static check relies on simple rules (regular expressions): it judges neither relevance, nor
  conciseness, nor the skill's real behavior. Only tests by a fresh instance do, and a model is not
  deterministic: a passed test is not a guarantee.
- Anthropic's guide evolves: when in doubt about a rule, check the links in
  [references/sources.md](references/sources.md) instead of assuming.
- Frontmatter fields specific to one tool (Claude Code, OpenCode…) are not described here: check
  their documentation before adding any.
