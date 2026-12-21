# Sources

Checked on 2026-12-15.

| Source | Use |
|---|---|
| [REST, reply to a review comment](https://docs.github.com/en/rest/pulls/comments#create-a-reply-for-a-review-comment) | replies endpoint, reply to the first message only, user and is_copilot_code_review fields |
| [gh pr view](https://cli.github.com/manual/gh_pr_view), [gh pr comment](https://cli.github.com/manual/gh_pr_comment), [gh api](https://cli.github.com/manual/gh_api) | JSON fields, options, GraphQL pagination |
| [Commenting on a pull request](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/commenting-on-a-pull-request) | Who may resolve a conversation |
| [Incorporating feedback](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/incorporating-feedback-in-your-pull-request) | Applying suggestions |
| [Copilot code review](https://docs.github.com/en/copilot/using-github-copilot/code-review/using-copilot-code-review) | Copilot does not read replies |
| [github/github-mcp-server, pullrequests.go](https://github.com/github/github-mcp-server/blob/main/pkg/github/pullrequests.go) | Tools pull_request_read, add_reply_to_pull_request_comment, pull_request_review_write; reviewThreads GraphQL fields and resolveReviewThread mutation used by the official server |

## Points not verified in the documentation

To confirm on a test PR, then remove from this list:

- GitHub GraphQL: the online reference could not be read. The query's fields (id, isResolved,
  isOutdated, comments, path, line, originalLine, url, author) and the resolveReviewThread mutation
  come from the official MCP server's code; the thread field of the mutation's response is
  assumed. The GitHub reference gives the introspection check.
- Markdown syntax of a suggestion block: not described in the pages read.
- GitHub MCP server: name of the tool that returns the authenticated account (get_me).
