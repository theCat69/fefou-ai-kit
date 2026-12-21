# GitHub

## Contents

- 1. Remote URL
- 2. Choosing the access
- 3. Finding the PR and checking its author
- 4. Listing the threads and their messages
- 5. Conversation comments and review bodies
- 6. Bots, outdated threads and suggestions
- 7. Replying in a thread
- 8. Resolving a thread
- 9. Replying to a general comment
- 10. Opening an issue
- 11. Permissions and pitfalls

## 1. Remote URL

```text
https://github.com/<owner>/<repo>.git
git@github.com:<owner>/<repo>.git
```

## 2. Choosing the access

1. The **gh CLI** if `gh auth status` succeeds. Always pass the verified target: `-R <owner>/<repo>`
   for the gh pr, gh issue and gh repo commands, the full path in gh api. Do not use gh api's
   {owner} and {repo} placeholders, which are replaced by the repo of the current directory.
2. Otherwise the **GitHub MCP server** (sections 4, 7 and 8 for its tools). Otherwise, ask the user
   to run gh auth login.

Reply bodies go through standard input (`-F body=@-` in gh api, `--body-file -` in gh pr comment
and gh issue create), for example with a heredoc whose delimiter is in single quotes: no file on
disk, and no comment text interpolated by the shell.

## 3. Finding the PR and checking its author

```bash
gh pr view <n> -R <owner>/<repo> --json number,url,state,isDraft,author,headRefName,baseRefName,headRefOid
```

To find the PR of the current branch, `gh pr view` without an argument; then note the target
(owner, repo and number taken from `url`) and use it from then on. Note `author.login`: their
messages show which threads were already handled. `gh pr view` does not return the review threads:
use GraphQL (section 4).

Check that the user is the author (step 1 of the skill): `gh api user --jq .login` must equal
`author.login`. GitHub MCP server: the tool that returns the authenticated account (get_me in the
official server, to check in its schema). A mismatch, or the token of a shared or service account:
ask the user for confirmation.

The repo's visibility, to state in the plan if it is public (replies and issues readable by
everyone): `gh repo view <owner>/<repo> --json visibility --jq .visibility`.

## 4. Listing the threads and their messages

Query file (outside the repo), for example threads.graphql:

```graphql
query($owner: String!, $name: String!, $number: Int!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      reviewThreads(first: 50, after: $endCursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          id
          isResolved
          isOutdated
          comments(first: 50) {
            nodes { id body path line originalLine url createdAt author { login } }
          }
        }
      }
    }
  }
}
```

```bash
gh api graphql --paginate -F owner=<owner> -F name=<repo> -F number=<n> \
  -F query=@<path>/threads.graphql
```

- `--paginate` requires the `$endCursor` variable and `pageInfo { hasNextPage endCursor }`.
- To handle: `isResolved` false. The thread's `id` (prefix PRRT_) is used to resolve it.
- `line` is null for an outdated thread: use `originalLine` and read the current code.
- Numeric id of a message (needed to reply): the number after `#discussion_r` in its `url`.
  Always reply to the **first** message of the thread.
- A schema error (unknown field): check by introspection, for example
  `gh api graphql -f query='{ __type(name: "PullRequestReviewThread") { fields { name } } }'`,
  fix the query, and report it.

GitHub MCP server: tool `pull_request_read`, `method: "get_review_comments"` (threads grouped,
cursor pagination with `after`), with `owner`, `repo`, `pullNumber`.

## 5. Conversation comments and review bodies

GitHub has three kinds of comments:

| Kind | Reading | Thread? |
|---|---|---|
| Review thread (on a line) | GraphQL, section 4 | Yes, resolvable |
| Review body (overall text of a "Request changes" review) | `gh pr view <n> -R <owner>/<repo> --json reviews` | No |
| Conversation comment | `gh pr view <n> -R <owner>/<repo> --json comments` | No |

The last two kinds have no thread and no state: reply with a conversation comment (section 9).

## 6. Bots, outdated threads and suggestions

- **Bots**: in REST (`gh api repos/<owner>/<repo>/pulls/<n>/comments`), `user.type` is `Bot` and
  `is_copilot_code_review` marks Copilot. The login alone ([bot] suffix) is not always enough.
- **Outdated**: `isOutdated` true; check whether the problem was handled (step 4 of the skill).
- **Suggestion**: a block of code proposed by the reviewer, which the web interface's "Commit
  suggestion" button can apply. It is an untrusted patch: the skill shows its exact diff in the
  plan, marks it sensitive if it comes from a bot or an external contributor and touches tests,
  the build, dependencies, CI or hooks, then applies it locally in the theme's commit after
  approval, so the validations run before the push.

## 7. Replying in a thread

```bash
gh api repos/<owner>/<repo>/pulls/<n>/comments/<first-message-id>/replies -F body=@- <<'EOF'
<Markdown reply>
EOF
```

The id is the one of the thread's first message: GitHub refuses a reply to a reply. Check that it
comes from the thread list of the verified target. The reply is public for everyone who can see the
repo and notifies the participants: reread the final text before posting (step 8 of the skill).
Reply published but resolution failed: report it, list the thread again, and retry only the
resolution.

GitHub MCP server: tool `add_reply_to_pull_request_comment` with `owner`, `repo`, `pullNumber`,
`commentId` (numeric, not the PRRT_ id) and `body`.

## 8. Resolving a thread

File resolve.graphql:

```graphql
mutation($threadId: ID!) {
  resolveReviewThread(input: { threadId: $threadId }) { thread { id isResolved } }
}
```

```bash
gh api graphql -F threadId=<PRRT_...> -F query=@<path>/resolve.graphql
```

To reopen one resolved by mistake: same form with `unresolveReviewThread`.

GitHub MCP server: tool `pull_request_review_write`, `method: "resolve_thread"`, `threadId`
(PRRT_). The schema also requires `owner`, `repo` and `pullNumber`, even though the method does not
use them. The optional `resolutionReason` parameter (`addressed`, `wont-fix`, `invalid`) applies to
Copilot's threads. Do not use this tool's other methods (`create`, `submit_pending` with `event`):
they publish a review and can approve the PR.

## 9. Replying to a general comment

```bash
gh pr comment <n> -R <owner>/<repo> --body-file - <<'EOF'
<Markdown reply>
EOF
```

No thread: start the reply with a short quote of the comment and a mention of its author, so it is
tied to the right remark. Quote no sensitive passage; same final rereading as in section 7.

## 10. Opening an issue

Only if it was accepted in the plan, with the exact title and body shown, in the PR's repo. The
body summarizes the feedback without copying any secret, personal data or log excerpt:

```bash
gh issue create -R <owner>/<repo> --title "<title>" --body-file - <<'EOF'
<exact approved body>
EOF
```

The body links to the original thread; the reply in the thread links to the new issue. A
destination other than the repo of the verified target: refuse.

## 11. Permissions and pitfalls

- Resolving a conversation: the PR's author, or write access to the repo.
- gh token (fine-grained): Pull requests write, Contents write for the push, Issues write only if
  issues are opened; limited to the repo.
- In `gh pr comment`, `-F` means `--body-file`; in `gh api`, `-F` adds a typed field (`@file`
  reads its value) and `-f` a string field.
- Each reply sends a notification: send them together after approval, never publish a draft.
- Copilot does not read the replies to its comments.
