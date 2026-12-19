#!/usr/bin/env bash
set -euo pipefail

# Repository text can contain HTML, Markdown, URL syntax, and workflow commands.
payload=$'<script>alert(1)</script> [click](javascript:alert(1)) |\n::warning::\033[31m'
file='specs/a [b](c)#.md'
base='https://github.com/example/repo/blob/abcdef'
input=$(jq -n --arg payload "$payload" --arg file "$file" '
  {unimplemented: ["DEM-01"], untested: [], unproven: [], built: [], invalid_tests: {},
   spec_issues: [$payload], dangling_tests: [], dangling_sources: [], overlaps: [],
   problems: {unimplemented: 1, spec_issues: 1}, total_problems: 2, index: false},
  {rows: [{id: "DEM-01", file: $file, line: 7}]},
  {requirements: [{id: "DEM-01", state: "none", changed: ["spec"], file: $file, line: 7}],
   files: [{path: $file, change: "modified"}, {path: "../outside.md", change: "added"}]}
')
summary=$(printf '%s\n' "$input" | jq -ers --arg base "$base" --arg prefix 'sub/' \
  --arg compare baseline --arg sections changes,problems --arg run '' -f scripts/action-summary.jq)
[[ "$summary" == *'<details open>'* ]]
[[ "$summary" == *"$base/sub/specs/a%20%5Bb%5D%28c%29%23.md#L7)"* ]]
[[ "$summary" == *'&#60;script&#62;'* ]]
[[ "$summary" == *'javascript&#58;alert&#40;1&#41;'* ]]
[[ "$summary" != *'<script>'* && "$summary" != *'](javascript:'* ]]
[[ "$summary" != *'::warning::'* && "$summary" != *$'\033'* ]]
[[ "$summary" != *"$base/sub/../outside.md"* ]]
[[ "$summary" != *'Requirements &amp; specifications'* ]]
[[ "$summary" != *'evidence'* && "$summary" != *'Evidence'* ]]
printf 'Summary escaping and repository links passed.\n'

# Comment-tagged IDs are one count line, not findings; long lists link the run's job log.
run='https://github.com/example/repo/actions/runs/123'
tagged=$(jq -n '{unimplemented: [], untested: [], unproven: [], built: [], invalid_tests: {}, spec_issues: [],
  dangling_tests: [], dangling_sources: [], overlaps: [], problems: {}, total_problems: 0, index: false,
  comment_tagged: [range(30) | {id: "DEM-\(.)", file: "t.py", line: 1}]}, {rows: []}, null' |
  jq -ers --arg base '' --arg prefix '' --arg compare '' --arg sections problems --arg run "$run" -f scripts/action-summary.jq)
[[ "$tagged" == *'No problems reported.'* && "$tagged" == *'ℹ️ 30 requirement IDs tagged in test comments'* ]]
[[ "$tagged" == *"[job log]($run)"* && "$tagged" != *'DEM-'* && "$tagged" != *'<details open>'* ]]
printf 'Comment-tagged count and job log link passed.\n'

# Exercise posting without credentials or network access.
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
printf '%s\n' "$summary" > "$temp/summary.md"
printf '{"pull_request":{"number":42}}\n' > "$temp/event.json"
cat > "$temp/gh" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
# The lookup of earlier comments runs the script's own --jq filter over the comments the test supplies, oldest first.
if [[ "$*" == *--paginate* ]]; then
  [[ "$*" == "api --hostname github.com --paginate repos/example/repo/issues/42/comments --jq "* ]] || { echo "unexpected gh lookup: $*" >&2; exit 1; }
  while [[ $# -gt 0 && "$1" != --jq ]]; do shift; done
  jq -r "$2" <<< "$LIST_JSON"
  exit 0
fi
# set -e is off while the script under test runs this in an `if`, so fail explicitly.
[[ "$*" == "api --hostname github.com --method $EXPECT --input - --jq .html_url" ]] || { echo "unexpected gh call: $*" >&2; exit 1; }
jq -er '.body' > "$POSTED_BODY"
if [[ "$REJECT_POST" == true ]]; then
  printf 'HTTP 403: Resource not accessible by integration\n' >&2
  exit 1
fi
SH
chmod +x "$temp/gh"
export PATH="$temp:$PATH" SUMMARY_FILE="$temp/summary.md" GITHUB_EVENT_PATH="$temp/event.json"
export GITHUB_SERVER_URL=https://github.com GITHUB_REPOSITORY=example/repo GH_TOKEN=test POSTED_BODY="$temp/posted.md"
export REJECT_POST=false LIST_JSON='[]'
# No earlier comment: create one.
export EXPECT='POST repos/example/repo/issues/42/comments'
result=$(bash scripts/comment-pr.sh)
[[ "$result" == *'Posted or updated spec17 report summary on PR #42.'* ]]
expected_body="<!-- spec17-report -->"$'\n'"$summary"
[[ $(cat "$POSTED_BODY") == "$expected_body" ]]
# Several earlier comments: update the latest of ours; a person quoting the marker and a bot comment without it are left alone.
marker='<!-- spec17-report -->'
export LIST_JSON=$(jq -n --arg m "$marker" '[
  {id: 101, user: {login: "github-actions[bot]"}, body: ($m + "\nold")},
  {id: 150, user: {login: "github-actions[bot]"}, body: "another workflow"},
  {id: 205, user: {login: "github-actions[bot]"}, body: ($m + "\nnewer")},
  {id: 300, user: {login: "someone"}, body: ($m + "\nquoted")},
  {id: 310, user: {login: "github-actions[bot]"}, body: ("see " + $m)}]')
export EXPECT='PATCH repos/example/repo/issues/comments/205'
rm -f "$POSTED_BODY"
result=$(bash scripts/comment-pr.sh)
[[ "$result" == *'Posted or updated'* ]]
[[ $(cat "$POSTED_BODY") == "$expected_body" ]]
export LIST_JSON='[]' EXPECT='POST repos/example/repo/issues/42/comments'
export REJECT_POST=true
result=$(bash scripts/comment-pr.sh)
[[ "$result" == *'HTTP 403'* && "$result" == *'::warning::spec17 could not post'* && "$result" == *'pull-requests: write'* ]]
[[ "$result" == *'::stop-commands::'* ]]
result=$(GH_TOKEN= bash scripts/comment-pr.sh)
[[ "$result" == *'::warning::'* && "$result" == *'token unavailable'* ]]
printf 'PR comment success and permission diagnostics passed.\n'
