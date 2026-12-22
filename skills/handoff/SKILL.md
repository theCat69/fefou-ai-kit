---
name: handoff
description: Write a handoff document, a HANDOFF.md file at the root of the current folder that gives a new agent the project context, the current work, where it stands and what to do next. Use when the user asks for a handoff, wants to pass the work or its context to another agent or a new session, or wants to save the state of the work to resume it later. Not for commit messages, pull request descriptions, changelogs or lasting project documentation.
disable-model-invocation: true
metadata:
  version: 0.2.0
  tags: handoff, context, session
---

# Handoff

## Purpose

Write `HANDOFF.md` for an agent that has never seen this conversation, so that the user does not
have to explain the work again. The reader has the repository, but none of the
conversation: what was decided, tried, ruled out or asked by the user is lost unless it is written
here.

If the user says what the next session is for, select and order the content for that goal.

## Instructions

**1. Check the real state.** Do not rely on memory of the conversation alone:

- In a git repository: branch, uncommitted and untracked files, recent commits, unpushed commits,
  stashes.
- Read the project's agent instructions and README (AGENTS.md, CLAUDE.md, README.md), to point to
  them instead of repeating them.
- Tests, build, lint: report the last result seen, and say if the code changed since. Run them again
  only if they are quick and have no side effects.

**2. Look for an existing HANDOFF.md** in the current folder, and read it before writing:

- Same work: rewrite it as the current state, not as a log. Keep the decisions, dead ends and open
  questions that still hold, and drop what is finished.
- Other work that is still open, or a file that is not a handoff: do not overwrite it. Write
  a separate file next to it, named after the topic (HANDOFF-login-rate-limit.md), and tell the user.

**3. Write the file** at the root of the current folder, with the template below.

**4. Read it again as the new agent.** Is the first next step doable without a question? Is each
claim either checked or marked as unverified? Fix what is not.

**5. Tell the user** the path, the next step you recorded, and anything you could not verify. If the
folder is a git repository, say that the file is not committed. Do not commit it or edit .gitignore
unless asked.

## Template

Remove a section that has nothing real to say, except "Where it stands" and "Next steps".

```markdown
# Handoff: <the work, in a few words>

Written <date and time> on branch `<branch>` at `<short SHA>`. This was true at that moment: check
the git state before acting on it.

## Project

<What the project is and does, in 2 to 4 sentences. The parts of the code this work touches, with
their paths. The commands needed here (run, test, lint). Links to AGENTS.md, README and others for
the rest.>

## Current work

<The goal, why it is needed, and what "done" means. The user's requirements and constraints, in
their own words when the wording matters. Links to the issue, spec or pull request.>

## Where it stands

- Done: <what works, and how it was checked>
- In progress: <what is half-finished, in which files, what is missing>
- Not started: <what remains>
- Uncommitted changes: <files, and what each change is for>
- Tests: <command, result, exact error for a failure>

## Decisions

- <Decision>: <reason>. <Whether the user made or approved it, or the agent assumed it.>

## Dead ends

- <What was tried>: <why it failed>

## Next steps

1. <First action, concrete: file, function, command>
2. <…>

## Open questions

- <Question only the user or someone else can answer, and what it blocks>
```

## Rules

- **Facts and guesses stay apart.** Write "not verified" next to anything assumed. A wrong claim
  stated as a fact misleads the whole next session.
- **Point, don't copy.** Give the path, commit or URL of what is already written down (specs, docs,
  diffs, issues). Copy only what exists nowhere else, such as an error message or a decision made in
  the conversation.
- **Be specific.** "`computeTotal` in src/cart.ts returns NaN when the cart is empty", not "some
  cart bugs remain".
- **No secrets or personal data.** The file sits in the project and may get committed: name the
  environment variable or vault entry, never its value.
- **Keep it short**, about one or two pages. Leave out the story of the conversation: only its
  results matter.
- **Nothing that must outlive this work.** If a lasting project rule came up, suggest adding it to
  AGENTS.md or CLAUDE.md.
