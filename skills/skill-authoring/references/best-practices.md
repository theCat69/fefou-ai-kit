# Skill writing best practices

Summary of Anthropic's "Skill authoring best practices" guide (checked on 2026-10-19). The source
prevails in case of a difference.

## Contents

- How it works and context cost
- Frontmatter
- Name
- Description
- Conciseness
- Degrees of freedom
- Progressive disclosure
- Content
- Scripts
- MCP tools and dependencies
- Evaluation
- Iterating with two instances
- Anthropic's checklist

## How it works and context cost

1. At startup, only the `name` and `description` of each skill are loaded into the system prompt.
2. SKILL.md is read when the skill becomes relevant; its other files, when Claude needs them.
3. A script is run without being read: only its output uses context.
4. A file that is not read costs nothing: a full documentation can be included, as long as it is
   split up and pointed to from SKILL.md.

Once SKILL.md is loaded, every line competes with the conversation and the other skills:
conciseness stays the first quality.

## Frontmatter

| Field | Rules |
|---|---|
| `name` | Required; 64 characters at most; lowercase letters, digits, hyphens; no XML tag; neither "anthropic" nor "claude" |
| `description` | Required, not empty; 1,024 characters at most; no XML tag; says what the skill does and when to use it |

The open Agent Skills specification adds: `name` identical to the folder name, optional fields
`license`, `compatibility`, `metadata` (a map of strings) and `allowed-tools` (experimental). Any
other field is specific to one tool: keep it for skills meant for that tool.

## Name

- Preferably a gerund: `processing-pdfs`, `analyzing-spreadsheets`, `writing-documentation`.
- Acceptable: noun phrase (`pdf-processing`) or action form (`process-pdfs`).
- To avoid: vague names (`helper`, `utils`, `tools`), too generic (`documents`, `data`, `files`),
  reserved words (`claude-tools`), inconsistent patterns within one collection.

## Description

Claude chooses among sometimes more than a hundred skills based on this description alone.

- **Always in the third person**: it is injected into the system prompt, and another point of view
  hinders selection.
  - Good: "Processes Excel files and generates reports"
  - To avoid: "I can help you process Excel files", "You can use this to…"
- **The what and the when**, with key terms and concrete triggers.

Good examples:

```yaml
description: Extract text and tables from PDF files, fill forms, merge documents. Use when working with PDF files or when the user mentions PDFs, forms, or document extraction.
```

```yaml
description: Generate descriptive commit messages by analyzing git diffs. Use when the user asks for help writing commit messages or reviewing staged changes.
```

Bad examples: "Helps with documents", "Processes data", "Does stuff with files".

## Conciseness

Default assumption: Claude is already very capable. For each paragraph: does Claude need it? Does
this paragraph justify its token cost?

- Good (≈ 50 tokens): "Use pdfplumber to extract the text" followed by three lines of code.
- Bad (≈ 150 tokens): explaining what a PDF is, that several libraries exist, that they must be
  installed, before getting to the same code.

## Degrees of freedom

Match the precision to how fragile and variable the task is.

| Freedom | Form | When |
|---|---|---|
| High | Text guidance | Several valid approaches; decision depends on context (e.g. code review) |
| Medium | Pseudocode or parameterized script | A preferred pattern exists; variations are acceptable |
| Low | Exact command, no parameters; "do not modify the command" | Fragile operation; consistency is critical; required sequence (e.g. database migration) |

Anthropic's image: on a narrow bridge with cliffs on both sides, guardrails and exact instructions;
in an open field, a general direction.

## Progressive disclosure

- SKILL.md body **under 500 lines**; split into files when nearing that limit.
- SKILL.md is a table of contents: it points to the details, loaded on demand.
- **One level of references**: every file is cited from SKILL.md. A file cited from another
  reference file may be read only partly (a `head`-style preview).
- **Table of contents** at the top of any reference file over 100 lines.
- Organize by domain (`reference/finance.md`, `reference/sales.md`) to load only what is useful;
  explicit names (`form_validation_rules.md`, not `doc2.md`).
- Paths with `/` only, including on Windows.

Three typical layouts:

1. **Guide and references**: quick start in SKILL.md, then "Filling forms: see FORMS.md", "API:
   see REFERENCE.md".
2. **By domain**: one file per domain, SKILL.md lists the domains and their file; `grep` commands
   to search the references can be added.
3. **Conditional details**: the common case in SKILL.md, advanced cases in files read only when the
   request concerns them.

## Content

- **No time-sensitive information** that will become wrong (such as "before this date, use the old
  API"). Describe the current method and put the history in a collapsible "Old patterns" section
  (`<details>`).
- **Consistent terminology**: one term per notion (always "field", never in turn "field", "box",
  "element").
- **One default option** rather than a list ("use pdfplumber; for a scanned PDF that needs OCR,
  pdf2image with pytesseract").
- **Concrete examples**, not abstract ones; input/output pairs when the output style matters.
- **Numbered steps** for complex tasks, with a checklist to copy; if a workflow gets long, move it
  to its own file.

## Scripts

- **Solve, don't punt**: the script handles its errors (missing file, permissions) with a useful
  message, instead of failing and leaving Claude to improvise.
- **No magic constants**: justify each value in a comment ("30 s: an HTTP request usually completes
  in under 30 s"). If the author does not know the right value, Claude will not guess it.
- **Provided utility scripts** rather than generated code: more reliable, cheaper in tokens, faster,
  consistent from one run to the next.
- **Explicit intent**: "Run `analyze_form.py` to extract the fields" (running, the most common
  case) or "See `analyze_form.py` for the algorithm" (reading).
- Document for each script the command, the arguments and the output format.
- **Checkable intermediate outputs** for batch, destructive or high-stakes operations: a structured
  plan (e.g. `changes.json`), validated by a script, then executed.
- Precise validation messages ("field X not found; available fields: A, B, C").
- **Visual analysis**: if the input can be rendered as an image (e.g. the pages of a PDF), convert
  it so Claude can examine it.

## MCP tools and dependencies

- Cite an MCP tool by its full name `Server:tool` (e.g. `GitHub:create_issue`), otherwise it may
  not be found when several servers are connected.
- Do not assume a package is installed: give the install command, then the usage.
- Environments: claude.ai can install npm and PyPI packages; the Claude API has no network access
  and no installation at run time. Check that packages are available in the target environment
  (Claude Code and OpenCode use the user's machine).

## Evaluation

Create the evaluations **before** the detailed documentation:

1. Have representative tasks done without the skill; note the failures and the missing context.
2. Write at least three scenarios that target those gaps.
3. Measure the baseline without the skill.
4. Write the minimum instructions that fill the gaps.
5. Replay the scenarios, compare with the baseline, refine.

Format suggested by Anthropic (no built-in tool runs it):

```json
{
  "skills": ["pdf-processing"],
  "query": "Extract all text from this PDF file and save it to output.txt",
  "files": ["test-files/document.pdf"],
  "expected_behavior": [
    "Successfully reads the PDF file using an appropriate PDF processing library or command-line tool",
    "Extracts text content from all pages in the document without missing any pages",
    "Saves the extracted text to a file named output.txt in a clear, readable format"
  ]
}
```

## Iterating with two instances

- **Claude A** helps design and refine the skill; **Claude B**, a fresh instance with the skill
  loaded, uses it on real tasks.
- Creation: solve a task with Claude A without a skill, spot the context provided several times,
  ask it to turn that into a skill, prune unneeded explanations, reorganize (e.g. schemas in a
  reference file), test with Claude B.
- Improvement: observe Claude B, report the precise behavior to Claude A ("forgot to filter out
  test accounts"), apply its proposals (more visible rule, "MUST", reorganization), test again.
- Watch for: unexpected reading order (unintuitive structure), links not followed (pointer too
  discreet), a file read over and over (its content belongs in SKILL.md), a file never read
  (useless or badly pointed to).
- Test with each targeted model: what is enough for Opus may lack detail for Haiku; what helps
  Haiku may over-explain for Opus.

## Anthropic's checklist

Quality:

- Precise description, with key terms, the what and the when
- SKILL.md body under 500 lines; details in separate files if needed
- No time-sensitive information (or in "Old patterns")
- Consistent terminology; concrete examples
- One level of references; progressive disclosure used wisely
- Clear steps in workflows

Code and scripts:

- Scripts solve problems instead of punting them to Claude
- Explicit, helpful error handling; no magic constants
- Required packages listed and available; scripts documented
- No Windows paths (backslashes)
- Validation steps for critical operations; feedback loops for tasks where quality matters

Tests:

- At least three evaluations
- Tested with Haiku, Sonnet and Opus (or the targeted models)
- Tested on real scenarios; team feedback included
