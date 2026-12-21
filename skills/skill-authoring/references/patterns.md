# Writing patterns

Patterns from Anthropic's guide, to copy then adapt in the skill being written.

## Contents

- Workflow checklist
- Validation loop
- Conditional workflow
- Output template
- Input/output examples
- Plan validated before execution
- Documenting a utility script
- Old patterns

## Workflow checklist

For a multi-step task: a list Claude copies into its answer and ticks off, then one subsection per
step.

````markdown
## Research synthesis

Copy this checklist and tick it off as you go:

```
Progress:
- [ ] Step 1: read all source documents
- [ ] Step 2: identify the themes
- [ ] Step 3: cross-check the claims
- [ ] Step 4: write the synthesis
- [ ] Step 5: check the citations
```

**Step 1: read all source documents**

Read each document in the `sources/` folder; note the arguments and their evidence.

…

**Step 5: check the citations**

Each claim cites the right document. Otherwise, go back to step 3.
````

## Validation loop

Pattern: validate → fix → validate again, before any irreversible step. The validator can be a
script or a rules document Claude rereads.

```markdown
## Editing the document

1. Edit `word/document.xml`
2. **Validate immediately**: `python scripts/validate.py unpacked/`
3. On failure: read the message, fix the XML, run the validation again
4. **Only continue once validation passes**
5. Rebuild: `python scripts/pack.py unpacked/ output.docx`
```

Without a script, the "validator" is a guide (e.g. `STYLE_GUIDE.md`): write, review point by point,
note each gap with its section, fix, review again.

## Conditional workflow

```markdown
1. Determine the type of change:
   **Creating new content?** → follow "Creation" below
   **Editing existing content?** → follow "Editing" below
```

If each branch is long, put it in its own reference file, cited from SKILL.md, and say which one to
read depending on the request.

## Output template

Strict format (API response, data format):

````markdown
## Report structure

ALWAYS use exactly this structure:

```markdown
# [Analysis title]

## Summary
[One paragraph]

## Findings
- Finding 1, with data
```
````

Flexible format: "Suggested default format, adapt it to the analysis", followed by the same
template, and "Adapt the sections as needed".

## Input/output examples

When quality depends on style, concrete pairs work better than a description:

````markdown
## Commit message format

**Example 1**
Input: added JWT token authentication
Output:
```
feat(auth): implement JWT-based authentication

Add login endpoint and token validation middleware
```

Follow this style: type(scope): summary, then a detailed explanation.
````

## Plan validated before execution

For batch, destructive or high-stakes operations: analyze → **write a structured plan** →
**validate it with a script** → execute → verify.

```markdown
1. `python scripts/analyze_form.py input.pdf > fields.json`
2. Write the value of each field in `changes.json`
3. `python scripts/validate_changes.py fields.json changes.json`
   (reports unknown fields, inconsistent values, missing required fields)
4. Fix `changes.json` until validation passes
5. `python scripts/fill_form.py input.pdf changes.json output.pdf`
6. `python scripts/verify_output.py output.pdf`; on failure, go back to step 2
```

The plan can be fixed without touching the originals, and the validator's messages point to the
exact error.

## Documenting a utility script

For each script: role, exact command, output format.

````markdown
**validate_boxes.py**: detects overlapping boxes

```bash
python scripts/validate_boxes.py fields.json
# Prints "OK" or the list of conflicts
```
````

At the top of the script: usage, exit codes, and the justification of each constant.

```python
# An HTTP request usually completes in under 30 s;
# the margin covers slow connections.
REQUEST_TIMEOUT = 30
```

## Old patterns

```markdown
## Current method

Use the v2 endpoint: `api.example.com/v2/messages`

## Old patterns

<details>
<summary>v1 API (deprecated since 2025-08)</summary>

The v1 API used `api.example.com/v1/messages`, which is no longer supported.
</details>
```
