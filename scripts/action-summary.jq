# Markdown rendered in the GitHub Actions job summary. Inputs: report, status --all, changes.
# (ACTION-07) Encode user-controlled punctuation in one pass so it cannot become markup.
def md:
  gsub("[\\p{Cc}\\p{Cf}]"; " ")
  | gsub("(?<c>[&<>\"'!#()*.:@\\[\\]\\\\`|~_])"; "&#\(.c | explode[0]);");

def location_at($url; $file; $line):
  ($line | if type == "number" and . > 0 then floor else 0 end) as $line
  | if ($file // "") == "" then "—"
  else
    ($file + if ($line // 0) > 0 then ":\($line)" else "" end | md) as $label
    | if $url == "" or ($file | startswith("/") or test("^[A-Za-z]:") or (split("/") | any(. == ".."))) then $label
      else "[\($label)](\($url)/\(($prefix + $file) | split("/") | map(@uri) | join("/"))\(if ($line // 0) > 0 then "#L\($line)" else "" end))"
      end
  end;

def location($file; $line): location_at($base; $file; $line);

def previous_location($file; $line):
  location_at((if $base == "" or $compare == "" then "" else $base | sub("[^/]+$"; $compare) end); $file; $line);

def show($category): ($sections | split(",") | index($category)) != null;

def coverage($tested; $due):
  if $due == 0 then "—"
  elif $tested == $due then "✅ \($tested) / \($due)"
  else "⚠️ \($tested) / \($due)" end;

def problem_icon($kind):
  if ["unimplemented", "invalid_tests", "spec_issues"] | index($kind) then "❌" else "⚠️" end;

def state_label:
  if . == "tested" then "🧪 tagged test"
  elif . == "src-only" then "🔗 source only"
  elif . == "none" then "⚠️ no test or citation"
  elif . == "manual" then "📝 manual"
  elif . == "later" then "⏳ later"
  else (. // "—" | md) end;

def finding($kind; $label; $file; $line):
  {kind: $kind, label: $label, file: $file, line: $line};

if ($sections | split(",") - ["", "changes", "problems", "coverage", "codegraph", "reviews"] | length) > 0 then
  error("unknown summary category: \($sections)")
else . end
| .[0] as $report | .[1] as $status | .[2] as $changes
| INDEX($status.rows[]?; .id) as $rows
| [
    ($report.unimplemented[] as $id | finding("unimplemented"; $id; $rows[$id].file; $rows[$id].line)),
    ($report.untested[] as $id | finding("untested"; $id; $rows[$id].file; $rows[$id].line)),
    ($report.unproven[] | finding("unproven_done"; "\(.id) · \(.verdict)"; .file; .line)),
    ($report.built[] as $id | finding("later_but_built"; $id; $rows[$id].file; $rows[$id].line)),
    ($report.invalid_tests | to_entries[] | .key as $kind | .value[] | finding("invalid_tests"; "\(.id) · \($kind)"; .file; .line)),
    ($report.spec_issues[] | (split(" ")[0]) as $id | finding("spec_issues"; .; $rows[$id].file; $rows[$id].line)),
    ($report.dangling_tests[] | finding("dangling_citations"; "\(.) · test"; null; null)),
    ($report.dangling_sources[] | finding("dangling_citations"; "\(.) · source"; null; null)),
    ($report.overlaps[] | finding("specs_to_compare"; (.ids | join(", ")); .file; .line))
  ] as $findings
| ($report.comment_tagged // [] | length) as $comment_tagged
| (if $run == "" then "job log" else "[job log](\($run))" end) as $log
| $report
| "## spec17 report",
  "",
  (if show("changes") then
    if $changes == null then "⚪ **Changes unavailable.** Check out the comparison history (`fetch-depth: 0`).", ""
    elif ($changes.requirements | length) == 0 and ($changes.files | length) == 0 then "✅ **No related changes.**", ""
    else
      "<details>",
      "<summary>📝 Changes · Requirements: \($changes.requirements | length) · Related files: \($changes.files | length)</summary>",
      "",
      (if $changes.requirements | length > 0 then
        "| Requirement | Requirement status | Changed in | Location |", "| --- | --- | --- | --- |",
        ($changes.requirements[:25][] | "| \(if .deleted then "🗑️" elif .before == null and .after != null then "➕" else "📝" end) \(.id | md) | \(if .deleted then "—" else .state | state_label end) | \(.changed | join(", ") | md) | \(if .deleted then previous_location(.before.file // .file; .before.line // .line) else location(.file; .line) end) |"),
        (if $changes.requirements | length > 25 then "", "Showing 25 of \($changes.requirements | length) requirements. See the changes JSON in the \($log)." else empty end), ""
      else empty end),
      (if $changes.files | length > 0 then
        "| Related file | Change |", "| --- | --- |",
        ($changes.files[:25][] | "| \(if .change == "deleted" then previous_location(.path; null) else location(.path; null) end) | \(.change | md) |"),
        (if $changes.files | length > 25 then "", "Showing 25 of \($changes.files | length) files. See the changes JSON in the \($log)." else empty end), ""
      else empty end),
      "</details>", ""
    end
  else empty end),
  (if show("coverage") then
  "| 📋 Requirements | 🧪 Tagged-test coverage |",
  "| ---: | ---: |",
  "| **\(.requirements)** | **\(coverage(.tested; .due))\(if .due > 0 then " (\(.tested_pct)%)" else "" end)** |",
  "",
  "<details>",
  "<summary>📂 Requirements &amp; specifications (\(.spec_files) files)</summary>",
  "",
  "| Requirement status | Count |",
  "| --- | ---: |",
  "| 🧪 Tagged tests | \(.tested) |",
  "| 🔗 Source citations only | \(.src_only) |",
  "| ⚠️ No test or source citation | \(.none) |",
  "| 📝 Manual | \(.manual) |",
  "| ⏳ Later | \(.later) |",
  "| 📚 Reference docs | \(.refs) |",
  "| 🗃️ Retired | \(.retired) |",
  "",
  "| Specification | Tagged / due | Manual | Later |",
  "| --- | ---: | ---: | ---: |",
  ($status.by_spec[]? | "| \(location(.file; null)) | \(coverage(.tested; .due)) | \(.manual) | \(.later) |"),
  "",
  "</details>",
  ""
  else empty end),
  (if show("problems") then
  if .total_problems == 0 and ($findings | length) == 0 then "✅ **No problems reported.**", ""
  else
  (if $findings | length > 0 then "<details open>" else "<details>" end),
  "<summary>\(if .total_problems == 0 then "✅" else "⚠️" end) Problems (\(.total_problems))</summary>",
  "",
  (if .total_problems > 0 then
    "| Check | Count |",
    "| --- | ---: |",
    (.problems | to_entries[] | select(.value > 0) | "| \(problem_icon(.key)) \(.key | gsub("_"; " ") | md) | \(.value) |")
  else empty end),
  (if $findings | length > 0 then
    "", "| Finding | Requirement / details | Location |", "| --- | --- | --- |",
    ($findings[:25][] | "| \(problem_icon(.kind)) \(.kind | gsub("_"; " ")) | \(.label | md) | \(location(.file; .line)) |"),
    (if $findings | length > 25 then "", "Showing 25 of \($findings | length) entries. See the JSON report in the \($log)." else empty end)
  else empty end),
  "",
  "</details>",
  ""
  end,
  (if $comment_tagged > 0 then
    "ℹ️ \($comment_tagged) requirement ID\(if $comment_tagged == 1 then "" else "s" end) tagged in test comments. See the JSON report in the \($log).", ""
  else empty end)
  else empty end),
  (if show("problems") and (show("codegraph") | not) and (.index | not) then
    "⚪ CodeGraph test-to-code links were not checked.", ""
  else empty end),
  (if show("codegraph") then
  "<details>",
  "<summary>\(if .index then "🔎 CodeGraph analysis" else "⚪ CodeGraph analysis unavailable" end)\(if .uncovered != null then " · \(.uncovered.units) uncovered units" else "" end)</summary>",
  "",
  (if .index then "Test-to-code links available." else "Test-to-code links were not checked." end),
  "",
  (if .uncovered == null then "Uncovered code was not checked."
   else "Code with no requirement: **\(.uncovered.units) units / \(.uncovered.lines) lines / \(.uncovered.files | length) files**.",
     (if .uncovered.files | length > 0 then
       "", "| File | Units | Lines |", "| --- | ---: | ---: |",
       (.uncovered.files[:10][] | "| \(location(.units[0].file; .units[0].lo)) | \(.units | length) | \(.lines) |"),
       (if .uncovered.files | length > 10 then "", "Showing 10 of \(.uncovered.files | length) files. See the JSON report in the \($log)." else empty end)
     else empty end)
   end),
  "",
  "</details>",
  ""
  else empty end),
  (if show("reviews") and .approvals != null then
    "<details>",
    "<summary>📝 Requirement reviews · \(.approvals.approved) approved</summary>",
    "",
    "| Review state | Count |",
    "| --- | ---: |",
    "| Approved | \(.approvals.approved) |",
    "| Changed since review | \(.approvals.changed) |",
    "| Rejected | \(.approvals.rejected) |",
    "| Unapproved | \(.approvals.unapproved) |",
    "",
    "Signatures: \(.approvals.signatures.verified) verified · \(.approvals.signatures.unverified) unverified · \(.approvals.signatures.unsigned) unsigned · \(.approvals.signatures.invalid) invalid.",
    (.approvals.notes[]? | "- \(. | md)"),
    "",
    "</details>",
    ""
  else empty end),
  "_Tagged tests indicate traceability. Run your tests separately to verify behavior._",
  "",
  "[spec17 website](https://spec17.dev/) · [Source repository](https://github.com/kpavlov/spec17)"
