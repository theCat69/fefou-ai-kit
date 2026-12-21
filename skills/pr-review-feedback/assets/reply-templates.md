# Reply templates

Rules:

- Language: the one the user asks for, otherwise the reviewer's, otherwise English; if the
  thread's language is unclear, ask along with the plan. Translate the templates as needed.
- Short and factual, without unnecessary pleasantries; cite the short SHA (7 characters) and the
  file when useful.
- Always end with the AI-drafted note, separated by a blank line.
- Never a secret, token, personal data or sensitive log excerpt.

## AI-drafted note

```text
_Drafted with the help of Claude Code._
```

## Templates

| Category | Template |
|---|---|
| To fix | Fixed in <sha>: <what changed, one sentence>. <Test added or check run, if relevant.> |
| Already fixed | Already addressed in <sha>: <what changed>. This thread targeted an earlier version of the PR. |
| Explanation | <Answer, with the supporting fact: code, rule, link>. No change planned; let me know if anything is still unclear. |
| Reasoned decline | I suggest keeping <current choice>: <verifiable argument: convention, constraint, measurement, link>. Leaving this thread open for you to decide. |
| Out of scope | Good point, but it goes beyond this PR: tracked in <issue link>. |
| False positive | No change: <verified reason, e.g. the value cannot be null because it is validated in X>. |
| Clarification | To make sure I fix the right thing: <closed question or the two possible readings>? |
| Suggestion applied | Suggestion applied in <sha><, adapted: reason>. |
