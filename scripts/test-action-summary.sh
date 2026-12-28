#!/usr/bin/env bash
set -euo pipefail
# macOS bash 3.2 ignores a failed [[ ]] under `set -e`, so every check ends in `|| fail`.
fail() { echo "check failed at line ${BASH_LINENO[0]}" >&2; exit 1; }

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
  --arg compare baseline --arg sections changes,problems --arg diffs false --arg run '' -f scripts/action-summary.jq)
[[ "$summary" == *'<details open>'* ]] || fail
[[ "$summary" == *"$base/sub/specs/a%20%5Bb%5D%28c%29%23.md#L7)"* ]] || fail
[[ "$summary" == *'&#60;script&#62;'* ]] || fail
[[ "$summary" == *'javascript&#58;alert&#40;1&#41;'* ]] || fail
[[ "$summary" != *'<script>'* && "$summary" != *'](javascript:'* ]] || fail
[[ "$summary" != *'::warning::'* && "$summary" != *$'\033'* ]] || fail
[[ "$summary" != *"$base/sub/../outside.md"* ]] || fail
[[ "$summary" != *'Requirements &amp; specifications'* ]] || fail
[[ "$summary" != *'evidence'* && "$summary" != *'Evidence'* ]] || fail
printf 'Summary escaping and repository links passed.\n'

# Comment-tagged IDs are one count line, not findings; long lists link the run's job log.
run='https://github.com/example/repo/actions/runs/123'
tagged=$(jq -n '{unimplemented: [], untested: [], unproven: [], built: [], invalid_tests: {}, spec_issues: [],
  dangling_tests: [], dangling_sources: [], overlaps: [], problems: {}, total_problems: 0, index: false,
  comment_tagged: [range(30) | {id: "DEM-\(.)", file: "t.py", line: 1}]}, {rows: []}, null' |
  jq -ers --arg base '' --arg prefix '' --arg compare '' --arg sections problems --arg diffs false --arg run "$run" -f scripts/action-summary.jq)
[[ "$tagged" == *'No problems reported.'* && "$tagged" == *'ℹ️ 30 requirement IDs tagged in test comments'* ]] || fail
[[ "$tagged" == *"[job log]($run)"* && "$tagged" != *'DEM-'* && "$tagged" != *'<details open>'* ]] || fail
printf 'Comment-tagged count and job log link passed.\n'

# (ACTION-09) Requirement diffs: off by default, changed sentences as a diff block, repository text escaped, total size bounded.
render_changes() {
  jq -n "$1" | jq -ers --arg base "$base" --arg prefix '' --arg compare baseline --arg sections changes \
    --arg diffs "$2" --arg run "$run" -f scripts/action-summary.jq
}
report='{unimplemented: [], untested: [], unproven: [], built: [], invalid_tests: {}, spec_issues: [],
  dangling_tests: [], dangling_sources: [], overlaps: [], problems: {}, total_problems: 0, index: false}, {rows: []}'
diffs="$report"', {files: [{path: "gone.rs", change: "deleted"}], requirements: [
  {id: "DEM-01", state: "tested", changed: ["spec", "test"], file: "s.md", line: 3,
   before: {level: "SHOULD", text: "return 400 for <b>bad</b> input", file: "s.md"},
   after: {level: "MUST", text: "return 422 for <b>bad</b> input", file: "s.md"},
   notes: [{role: "spec", action: "edited", file: "s.md", line: 3}, {role: "src", action: "citation removed", file: "gone.rs", line: null}]},
  {id: "DEM-02", state: "none", changed: ["spec"], file: "s.md", line: 4, before: null, after: {level: "MUST", text: "new one"}, notes: []},
  {id: "DEM-03", deleted: true, state: "deleted", changed: ["spec"], file: "s.md", line: 0, before: {level: "MUST", text: "old [x](javascript:y)"}, after: null, notes: []},
  {id: "DEM-04", state: "tested", changed: ["test"], file: "s.md", line: 6, before: null, after: null,
   notes: [range(12) | {role: "test", action: "changed", file: "t\(.).rs", line: 42}]},
  {id: "DEM-05", state: "none", changed: ["spec"], file: "s.md", line: 2,
   before: {level: "SHOULD", text: "same"}, after: {level: "MUST", text: "same"}, notes: []},
  {id: "DEM-06", deleted: true, state: "deleted", changed: ["spec"], file: "s.md", line: 0,
   before: {file: "s.md", line: 9, text: "removed"}, after: null,
   notes: [{role: "spec", action: "removed", file: "s.md", line: null}]}]}'
off=$(render_changes "$diffs" false)
[[ "$off" == *'DEM-01'* && "$off" != *'```'* && "$off" != *'text unchanged'* ]] || fail
on=$(render_changes "$diffs" true)
[[ "$on" == *'<summary>📝 DEM-01 · edited</summary>'* && "$on" == *'- **level:** SHOULD → MUST'* ]] || fail
[[ "$on" == *$'- **text:**\n\n```diff\n-   return 400 for <b>bad</b> input\n+   return 422 for <b>bad</b> input\n```\n'* ]] || fail
[[ "$on" == *'src citation removed: [gone&#46;rs](https://github.com/example/repo/blob/baseline/gone.rs)'* ]] || fail
[[ "$on" == *'<summary>➕ DEM-02 · added</summary>'* && "$on" == *$'```diff\n+   new one\n```'* ]] || fail
[[ "$on" == *'<summary>🗑️ DEM-03 · removed</summary>'* && "$on" == *$'```diff\n-   old [x](javascript:y)\n```'* ]] || fail
[[ "$on" == *'<summary>📝 DEM-04 · text unchanged</summary>'* && "$on" == *"test changed: [t0&#46;rs&#58;42]($base/t0.rs#L42)"* && "$on" == *'- and 2 more'* ]] || fail
[[ "$on" == *'<summary>📝 DEM-05 · edited</summary>'*$'\n\n- **level:** SHOULD → MUST\n- **text:** unchanged'* ]] || fail
[[ "$on" == *'spec removed: [s&#46;md&#58;9](https://github.com/example/repo/blob/baseline/s.md#L9)'* ]] || fail
long=$(render_changes "$report"', {files: [], requirements: [range(25) | {id: "DEM-\(.)", state: "none", changed: ["spec"], file: "s.md", line: 1,
  before: null, after: {level: "MUST", text: ("word. " * 500)}, notes: []}]}' true)
[[ ${#long} -lt 65536 && "$long" == *'requirements left out to keep the report short. See the changes JSON in the [job log]'* ]] || fail
printf 'Requirement diffs passed.\n'

# Text with backtick fences and newlines stays inside a longer fence; long sentences wrap.
fenced=$(render_changes "$report"', {files: [], requirements: [{id: "DEM-01", state: "none", changed: ["spec"], file: "s.md", line: 1,
  before: {text: "Keep. ``` Old."}, after: {text: ("Keep. ```\n```\n<b> " + "word " * 30)}, notes: []}]}' true)
[[ "$fenced" == *$'````diff\n    Keep.\n-   ``` Old.\n+   ``` ``` <b> word'*$'\n+   word'*$'\n````\n'* ]] || fail

# Edits to spacing or invisible characters are not hidden by the sentence split.
spacing=$(render_changes "$report"', {files: [], requirements: [["a; b", "a;  b"], ["a. b", "a. b\u200b"] | {id: "DEM-01", state: "none", changed: ["spec"], file: "s.md", line: 1,
  before: {text: .[0]}, after: {text: .[1]}, notes: []}]}' true)
[[ "$spacing" == *$'    a;\n-   b\n+    b\n'* && "$spacing" == *$'    a.\n-   b\n+   b \n'* ]] || fail

# Past the sentence-pair cutoff the whole text shows as replaced; at the cutoff sentences are still matched.
edit() { render_changes "$report"', {files: [], requirements: [{id: "DEM-01", state: "none", changed: ["spec"], file: "s.md", line: 1,
  before: {text: ("w. " * '"$1"' + "old")}, after: {text: ("w. " * '"$1"' + "new")}, notes: []}]}' true; }
[[ $(edit 249) == *$'    w.\n-   old\n+   new\n'* && $(edit 250) == *$'-   old\n+   w.\n'* ]] || fail

# The size budget includes the other report sections as well as diff sections.
large=$(render_changes "$report"', {files: [range(25) | {path: ("path/" * 100), change: "modified"}], requirements: [range(25) | {id: "DEM-\(.)", state: "none", changed: ["spec"], file: ("path/" * 100), line: 1, before: null, after: {text: ("word " * 400)}, notes: []}]}' true)
[[ ${#large} -lt 65000 && "$large" == *'requirements left out'* ]] || fail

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
[[ "$result" == *'Posted or updated spec17 report summary on PR #42.'* ]] || fail
expected_body="<!-- spec17-report -->"$'\n'"$summary"
[[ $(cat "$POSTED_BODY") == "$expected_body" ]] || fail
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
[[ "$result" == *'Posted or updated'* ]] || fail
[[ $(cat "$POSTED_BODY") == "$expected_body" ]] || fail
export LIST_JSON='[]' EXPECT='POST repos/example/repo/issues/42/comments'
jq -nr '"x" * 66000' > "$SUMMARY_FILE"
result=$(bash scripts/comment-pr.sh)
[[ "$result" == *'Posted or updated'* && $(cat "$POSTED_BODY") == *'The report is too long for a PR comment. See the job summary and log.'* ]] || fail
export REJECT_POST=true
result=$(bash scripts/comment-pr.sh)
[[ "$result" == *'HTTP 403'* && "$result" == *'::warning::spec17 could not post'* && "$result" == *'pull-requests: write'* ]] || fail
[[ "$result" == *'::stop-commands::'* ]] || fail
result=$(GH_TOKEN= bash scripts/comment-pr.sh)
[[ "$result" == *'::warning::'* && "$result" == *'token unavailable'* ]] || fail
printf 'PR comment success and permission diagnostics passed.\n'
