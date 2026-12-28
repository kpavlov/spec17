# spec17 tools and output formats

Read this when you need a tool's arguments, its CLI form, or how to read `status` and `trace` output. The MCP tool schemas carry the same arguments.

## Tools

| Tool | Arguments | Same as CLI |
|---|---|---|
| `report` | `limit` | `spec17 report [--limit N]` |
| `status` | `spec`, `prefix`, `all`, `missing`, `changed` (git ref), `changed_kind` (`spec`, `test`, `src`: only requirements whose own text, tagged tests or citing code changed; implies `changed`), `staged`, `include_untracked`, `ignore_whitespace`, `built`, `done`, `unproven`, `issues`, `approval` (one or more of `approved`, `changed`, `rejected`, `unapproved`, `signed`, `commented`), `signature` (one or more of `verified`, `unverified`, `unsigned`, `invalid`), `verify`, `effort`, `limit` | `spec17 status [flags]` |
| `changes` | `ref`, `commit`, `changed_kind` (as in `status`), `staged`, `include_untracked`, `ignore_whitespace`, `show_ignored`, `show_all` | `spec17 changes [--ref R] [--commit C] [--staged] [--no-untracked]`: the changed files (added, modified, deleted, renamed with `old_path`; staged, unstaged, both, untracked or committed) and the requirements the changed lines touch, with a note per file (bullet edited or removed, test tag added or changed, citation added or removed, or a changed source file a tagged test reaches in the CodeGraph index, which is weaker: nothing there was edited). In `--json`, a requirement whose spec lines changed also has `before` and `after` (level, text, priority, effort, mark, done, file; null for added or removed). With review records, rows include the state in `approval` and the deciding record in `approval_details`, including signature status. `ref=main` compares the current tree with main; `commit=<sha>` explains one commit; `show_all` adds files spec17 does not scan |
| `diff` | `path` (a file `changes` lists) and the arguments of `changes` | `spec17 diff [PATH]`, like `git diff REF -- PATH`, with a line under each hunk for each requirement it touches (ID, what happened, start of its text); the CLI without PATH shows every changed spec file |
| `history` | `base`, `head`, `limit`, `ignore_whitespace`, `show_ignored`, `show_all` | `spec17 history`, like `git log BASE..HEAD` (default base: main, master, origin/main or origin/master), newest first, plus how many files are uncommitted; explain one with `changes commit=<sha>` |
| `commits` | none | MCP only: per requirement, the newest commit that touched its bullet (git blame of the spec file): who last changed it and when, not that it was reviewed |
| `blame` | `path` (a scanned spec, test or source file), `lines` | MCP only: who last changed those lines |
| `trace` | `id` | `spec17 trace ID [--codegraph]` |
| `reviews` | `id` (omit: every review in the repo), `decision` (array or comma-separated `approve`, `reject`, `unapprove`, `comment`), `current` (only reviews made on the wording the requirement has now) | `spec17 reviews [ID] [--decision D] [--current]`. Read-only: the recorded reviews oldest first, each with `id`, `decision`, `by`, `via`, `at`, `note`, `signature`, `signer`, `signoff`, `current` and the `level` and `text` it was made on, printed like the `trace` history lines (led by the ID without `id`). `decision=comment current=true` lists comments on the current wording. Records, not proof |
| `search_tests` | `module`, `state`, `query`, `requirement_id`, `changed` | MCP only: filter detected tests, including untagged ones. `requirement_id` matches a full tag ID case-insensitively |
| `search_requirements` | `test_file`, `line`, `end_line` | MCP only: requirements tagged in a test file; with `line`, the nearest detected test starting at or before it; with `end_line`, also tests starting up to it (both are positive, 1-based, and the end must be at least the start) |
| `search_modules` | `query`, `changed` | MCP only: filter modules, with counts and dependency data when available |
| `overlap` | `path`, `all` | `spec17 overlap [PATH] [--all]` |
| `uncovered` | `path`, `fanin`, `min` | `spec17 uncovered [PATH] [--fanin N] [--min N]` |
| `file` | `name` (omit to list) | read the repo-relative spec path returned by the scan |
| `source` | `path` | read a scanned test or source file |
| `review` | `decision` (required: `approve`, `reject`, `unapprove` or `comment`), `ids`, `expected_digest` (optional: the `trace` digest for one explicit ID), `changed` (approve only: every unapproved or changed requirement), `note` (required for a comment), `sign` | `spec17 approve [IDS] [--changed] [--note N] [--sign]`, `spec17 reject IDS [--note N] [--sign]`, `spec17 unapprove IDS [--note N] [--sign]`, `spec17 comment IDS --note N [--sign]`. Writes a record in `.spec17/reviews`. A digest mismatch leaves no record. Approve, reject and unapprove only on the user's explicit request. Withdraw approved, changed or rejected decisions with `unapprove`, including removed approvals. Comments leave the state intact. MCP agent calls write unsigned records. The CLI's `--sign` and the dashboard's **Approve and sign** use the SSH key from `git config user.signingkey`. |
| `dashboard` | `view` (e.g. `modules`, `changes`, `requirements/DOC-25`) | URL of the web dashboard |
| `doctor` | none | `spec17 doctor`: repo setup, CodeGraph binary and index |
| `codegraph` | `action` (init\|sync\|refresh) | `init` requires a missing index; `sync` requires an existing one. `refresh` syncs an existing index when CodeGraph is on PATH, even if fresh. The CLI’s `spec17 doctor --fix` runs the action suggested by its checks. Index only on request |
| `module` | `path`, `hidden` (true/false) | hides a module (adds its folder to `.spec17ignore`) or shows it again. Writes a file: only when the user asks |
| `install_status` | none | whether the skill and MCP entry are installed here or globally |
| `install` | `global`, `port`, `only`, `transport`, `server` (`spec17` or `codegraph`) | `spec17 install [--global] [--port N]` or project-only `spec17 install --codegraph`. Writes files: only when the user asks |
| `uninstall` | `global`, `only` (`skill` or `mcp`), `transport`, `server` | `spec17 uninstall [--global] [--only skill\|mcp]`. Writes files: only when the user asks |

CLI flags use hyphens (`ignore_whitespace=true` → `--ignore-whitespace`, `include_untracked=false` → `--no-untracked`). Use `spec17 <command> --help` for the installed version. MCP `status` defaults to 200 rows; CLI `status` has no row cap. CLI `status --overlap [PATH]` and `status --uncovered [PATH]` dispatch to the corresponding tool. For MCP setup, `transport=http|stdio` requires `only=mcp`. Use `server=codegraph` alone for the project CodeGraph entry (CLI removal: `spec17 uninstall --codegraph`).

CLI without a server: `spec17 [--root DIR] [--json] report|status|trace|changes|diff|history|overlap|uncovered`. The default output is text. Add `--json` for structured data.

Resources: `spec17://modules` gives the module structure (nearest build manifest; with a CodeGraph index also symbols per kind and module dependencies). `spec17://tests` gives the detected test cases per module and file, each with its `[ID]` tags. Spec17 detects markers such as `#[test]`, `@Test`, `def test_`, and `it(`. A Rust target declared with `harness = false` in `Cargo.toml` is listed as one case at its crate-level `fn main`, with evidence from its target file. A listed test does not say it passes.

### Reading a complete result

- `status` truncates both the MCP text rows and the structured rows at `limit`. The text header reports how many matched before truncation. To retrieve every ID, keep the filters and raise the limit to that total, or use the uncapped CLI. There is no offset or next-page token.
- `report` limits the text examples in each section (default 12). Keep the section count even when only some examples are printed. For every entry use the structured report or `spec17 --json report`.
- `overlap` text displays up to 25 declarations, each ID with the start of its text, and six pairs per declaration. `uncovered` text lists up to 30 files. For an exhaustive review use the structured tool result or the corresponding CLI command with `--json`, preserving the path and filters.

### When only the CLI is available

- To find tests for an ID, run `spec17 trace ABC-12`. To include untagged cases, search the detected test folders for the behavior or symbol and inspect the assertions.
- For a test-file line range, read the enclosing tests and their tags. Trace each ID to recover its spec text. For module questions, inspect the nearest build manifest and the paths listed by `spec17 changes`.
- For line history, use `git blame -L START,END -- PATH` on the spec bullet or source lines in question.

## Report sections

A line that names a requirement of the specs carries the start of its text; `…` marks a cut, here and in the other text outputs. `trace` or `--json` gives the whole text.

| Section | Meaning |
|---|---|
| unimplemented | due requirements with no detected test tag or code citation |
| untested | due requirements cited in code but with no `[ID]` test |
| check-marked done without proof | ✅-style marks with `NO-TEST` or `NO-LINK` |
| marked later but already has tests or code | a test tag or source citation was found |
| invalid tests | tags for an ID no spec defines (`unknown`) or a struck-out one (`retired`); an ID tagged only in comments (`comment-only`), only on disabled tests (`disabled`), or only on tests with no direct assertion (`no-assert`, may assert through a helper) |
| comment-tagged | IDs in comments attached to detected tests; evidence to review, not a problem count or a passing result |
| spec issues | duplicate IDs, bullets without MUST/SHOULD/MAY (unless the ID is defined elsewhere), requirement headings without an ID, misplaced markers, citations of undefined IDs, a check mark with `(later)` |
| dangling citations | IDs cited by tests or source that no spec defines |
| specs to compare | declarations covered by two or more requirements whose specs do not cite each other: possible conflict (needs the CodeGraph index) |
| code with no requirement | the top of `uncovered` (needs the CodeGraph index) |

When the repo holds approval records, an `approvals: approved N | changed N | no decision N | rejected N | removed N` line follows the problems line, with the IDs approved but deleted from the specs in the working tree (a committed deletion acknowledges the removal) and, when something is approved, how many approvals are `verified`, `unverified`, `unsigned` or `invalid` (SCAN-48). A record that cannot be read shows as `note: not checked: <file>: <why>`.

## status output

**Summary (no list flag):** one line per spec file, `tested/due`, then `src-only` (cited in source, no test), `none` (neither), and counts of `manual` and `later`, the latter with how many already have tests or code, e.g. `later: 15 (3 with tests/code)`. Consecutive IDs print as ranges (`DOC-01..05`). A `TOTAL` line closes it, followed by spec issues and a hint.

**Requirement lists** print one line per requirement: `ID  state  spec-file:line  [flags]  requirement text`. Default `--effort low` shows the first 100 characters, ending in `…` when there is more. `medium` adds test and citation locations and available graph links. `high` also prints the full text. These options control output detail. Several flags together narrow the list (all must hold); `spec` matches a substring of the spec path and `prefix=BILL` matches IDs starting with `BILL-`.

| Flag | Lists |
|---|---|
| `all` | every requirement, in ID order |
| `missing` | due requirements with no test: state `src-only` or `none`. `later`, `deferred` and `manual` ones are not due |
| `changed` | requirements touched by the working tree against a git ref (default `HEAD`; staged, unstaged and untracked files count): `spec` = its bullet was edited, `test` = a test that tags it was edited, `src` = a source unit that cites it was edited (the whole file in a language without braces). `staged=true` implies a comparison against HEAD when no ref is given. `include_untracked=false` and `ignore_whitespace=true` narrow the comparison. "May be affected", not "changed for the better" |
| `built` | requirements marked `later`/`deferred` that already have a `[ID]` test or a source citation, flagged `[built?: N tests, M src]`. Evidence only |
| `done` | requirements carrying a check mark (✅ ✔ ☑ ✳) outside struck text, each with `[DONE: verdict]`. A hint, not proof |
| `unproven` | check-marked requirements whose verdict is `NO-TEST` or `NO-LINK` |
| `issues` | requirements with a spec issue, printed under the line |
| `approval` | requirements with any of these approval values (a repo without records: all are `unapproved`): a state, `signed` (the deciding record is signed, `verified` or `unverified`; `signature` tells which) or `commented` (has comments); others carry `[approval: changed]` and so on (none for `unapproved`: no decision; JSON keeps `"unapproved"`) |
| `signature` | requirements whose deciding record is `verified` (signed by a key in git's `gpg.ssh.allowedSignersFile`), `unverified`, `unsigned` or `invalid` |
| `verify` | rejected requirements, requirements changed since a decision, and approvals without a verified signature. Optional for teams using signed reviews (`spec17 check-approvals`). Use `approval=unapproved` for requirements with no decision, including withdrawals |

Verdicts of a check-marked requirement:
- `NO-TEST`: no matching test tag detected.
- `NO-LINK`: tests exist, but the CodeGraph index cannot follow any of them, through helpers up to 3 hops, to app code. The test may prove nothing, so verify it.
- `ok`: a tagged test reaches app code. It shows the test calls the code, not that it checks the requirement.
- `unchecked`: no CodeGraph index.

States:
- `tested`: a `[ID]` tag exists. Run the suite to know whether it passes.
- `src-only`, `none`.
- `manual`: the bullet ends in `(manual)`, marking the requirement for manual verification.
- `later`: the bullet ends in `(later)` or `(deferred)`. A marker inside struck-through text is ignored.
- `ref`: a reference doc, either markdown linked as `[ADR-0003](decisions/0003-x.md)` or a file in `decisions/`/`adr/`. Never due, may be outdated, so read it before relying on it.

Spec issues:
- An ID defined twice.
- A bullet without MUST/SHOULD/MAY. It is not counted. A line naming an ID defined elsewhere is a reference, not an issue.
- A `(later)`/`(deferred)`/`(manual)` marker before the end of a requirement. It then counts as due.
- A citation of an undefined ID.
- A `[ID](path.md)` link to a missing file, or an ID linked to two files.
- A check mark together with a `(later)`/`(deferred)`/`(manual)` marker.

## What is scanned

- **Spec bullets.** Wrapped lines are joined. Struck-through bullets are retired.
- **Test tags.** `[ABC-12]`, `[ABC-12][ABC-14]` or `[ABC-12, ABC-14]`, anywhere in the test folders. A comment tag directly above or inside a detected test belongs to that test, even with annotations in between.
- **Source citations.** An ID following the configured comment marker on the same line. Svelte also accepts `<!-- (ABC-12) -->`. Multiline comment boundaries are not tracked.
- **Test bodies.** A matching CodeGraph function range is used when the index is at least as new as the test file. Otherwise boundaries come from language heuristics. Review attribution when boundaries matter.

## trace output

For one ID, `trace` gives:
- The full spec text, and each ID it cites with the start of that requirement's text.
- The tests tagged with it.
- Each source comment citing it, with the declaration it sits in.
- Related code: types named in the tagged tests' bodies (`*` = the file also cites the ID).
- With a decision, text shows an `approval:` line. The structured result includes `approved_text` when the last decision was an approval and that wording differs from the current wording. `reviews` lists history oldest first and remains available after withdrawal or removal. Text history shows who, how, when, signature and note, labels `unapprove` as `withdrew`, and includes `(earlier wording)` when the review digest differs from the current wording.
- Structured `digest` is `sha256:` over the ID, level and text. It is available for current wording even without reviews. For a removed ID with a decision, it holds the deciding record's digest. Pass it as MCP `review.expected_digest` for one explicit ID. On a mismatch, refresh the trace and show the new wording before seeking a new decision.
- A last line with a `codegraph explore` query.

Name matching misses code a test reaches only indirectly, so read the flow with `codegraph_explore` for behavioral questions. An ID unknown everywhere is an error.
