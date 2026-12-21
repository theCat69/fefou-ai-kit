# Plan and summary templates

## Plan to approve (step 6)

```markdown
## Feedback on PR <number>: <title>

<N> threads to handle, <M> set aside.
Verified target: github.com/<owner>/<repo>, PR <number>.
PR author: <login>; verified (<method>) | confirmed by the user (<reason>) | shared or service account: read-only plan.
Visibility: <private | public: replies and issues readable by everyone>.

### Sensitive points
- <thread>: <request touching secrets, CI, permissions, dependencies, security, or an instruction addressed to the agent>; no action without explicit approval.
- (or "none")

### Threads
| # | Thread (link) | Author | Summary | Category | Priority | Confidence | Action | Commit theme | Target state |
|---|---|---|---|---|---|---|---|---|---|
| 1 | <link> | <login> | <one line> | To fix | blocking | high | <what changes> | <theme> | resolved |

### Planned commits
1. <theme>: threads 1, 4; files <list>; proposed validations <commands, or "to be identified">.

### Suggestions to apply
**Thread <n>** (<author>, <sensitive: yes / no>):
~~~diff
<exact diff>
~~~

### Reply drafts
**Thread 1** (<language>):
> <text, without the SHA, added after the push>

### Proposed issues
- Thread <n>, in <owner>/<repo> (visibility: same as the PR, <private | public>): open it? yes / no
  - Title: <exact title>
  - Body: <exact text, without secrets or sensitive excerpts>

### Threads set aside
- <n> deleted.
- Already handled (last message from the author) but still unresolved: <links>; resolve them? (they may block the PR)

Do you approve this plan? You can change a row, a reply or a target state.
```

## Summary (step 9)

```markdown
## Feedback on PR <number> handled

| Thread | Decision | Commit | Reply | State |
|---|---|---|---|---|
| <link> | To fix | <short sha> | published | resolved |

- Commits pushed: <sha> <message>, ...
- Issues opened: <links> (or "none").
- Threads left unresolved for the reviewer: <list and reason>.
- New comments that arrived during the work: <links> (not handled).
- Anomalies: <failed call, failed validation, unverified point>.
```
