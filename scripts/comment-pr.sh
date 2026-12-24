#!/usr/bin/env bash
set -euo pipefail

if [[ ! -s "${SUMMARY_FILE:-}" ]]; then
  echo '::warning::spec17 could not post a PR comment because no summary was generated.'
  exit 0
fi
if [[ -z "${GH_TOKEN:-}" ]] || ! command -v gh >/dev/null; then
  echo '::warning::spec17 could not post a PR comment: GitHub CLI or workflow token unavailable.'
  exit 0
fi
pr=$(jq -r '.pull_request.number // empty' "${GITHUB_EVENT_PATH:-}" 2>/dev/null || true)
server=${GITHUB_SERVER_URL:-https://github.com}
host=${server#https://}
repo=${GITHUB_REPOSITORY:-}
if [[ ! "$pr" =~ ^[1-9][0-9]*$ || ! "$host" =~ ^[a-zA-Z0-9.-]+$ || ! "$repo" =~ ^[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+$ ]]; then
  echo '::warning::spec17 could not determine the pull request or repository.'
  exit 0
fi

# (ACTION-08) Send the pre-rendered summary as JSON; the comment body is never a CLI argument.
# A hidden marker finds this action's earlier comment, written by the workflow token's bot, so a new push updates it instead of adding another.
marker='<!-- spec17-report -->'
id=$(gh api --hostname "$host" --paginate "repos/$repo/issues/$pr/comments" \
  --jq ".[] | select(.user.login == \"github-actions[bot]\" and (.body | startswith(\"$marker\"))) | .id" 2>/dev/null | tail -n1 || true)
method=POST endpoint="repos/$repo/issues/$pr/comments"
if [[ "$id" =~ ^[0-9]+$ ]]; then method=PATCH endpoint="repos/$repo/issues/comments/$id"; fi
if result=$({ printf '%s\n' "$marker"; cat "$SUMMARY_FILE"; } | jq -Rs '{body: (if length > 65536 then "<!-- spec17-report -->\nThe report is too long for a PR comment. See the job summary and log." else . end)}' | gh api --hostname "$host" --method "$method" "$endpoint" --input - --jq '.html_url' 2>&1); then
  printf 'Posted or updated spec17 report summary on PR #%s.\n' "$pr"
else
  # GitHub's error may include PR-controlled text. Log it with workflow commands disabled.
  command_token=$(openssl rand -hex 32)
  printf '::stop-commands::%s\n%s\n::%s::\n' "$command_token" "$result" "$command_token"
  echo '::warning::spec17 could not post the PR comment. Ensure the workflow token has pull-requests: write permission; fork PRs may receive a read-only token.'
fi
