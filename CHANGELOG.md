# Changelog

## Unreleased

### Added

- GitHub Action input `requirement-diffs`: an expandable section per changed requirement with its text before and after (changed sentences in red and green) and the files that touch it. Off by default.

### Changed

- The GitHub Action now fails by default on `unimplemented`, `invalid_tests` and `spec_issues`. Set `fail-on: ""` to only report.

### Fixed

- Settings offers to update a stdio MCP entry that does not name this repo as its root, instead of showing it as installed.
- A Rust `fn main` in a macro's parentheses or brackets no longer counts as a harnessless test.
- MCP subscribers are notified when only a test's `Cargo.toml` changes, also with a CodeGraph index.

## 0.13.0

### Added

- SDD format presets (`sdd_style`) for Kiro, GitHub Spec Kit and OpenSpec, including preset-specific discovery, parsing and change tracking. OpenSpec changes override base requirements and can retire them. `doctor` suggests detected presets. Requirement IDs must be unique across the repository.
- GitHub Action with configurable evidence gates, job summaries, pull request change reports and optional PR comments.
- `spec17 report --fail-on unimplemented,invalid_tests,spec_issues` exits with status 1 when any selected problem kind is non-zero. CI gates are opt-in.

### Changed

- Optimize release builds for speed. CLI benchmarks with 8,000 requirements run 7–10% faster than the previous size-optimized profile on Apple Silicon.
- Update `rusqlite` to 0.44.

### Fixed

- Test detection for Python multiline strings and JavaScript/TypeScript test calls with options objects before callbacks.
- MCP review schemas mark omitted signature and sign-off fields as optional.
- Concurrent creation of `.mcp.json` preserves both MCP server entries.
- Dashboard refreshes spec and source files after rescan, preserves scroll position and renders inline code correctly in release builds.

## 0.12.0

### Added

- Support multipart requirement IDs such as `REQ-AUTH-01` and `REQ_AUTH_02` throughout scanning, traceability and dashboard links.
- Optional `default_level` in `spec17.json` for requirement lines without an explicit level. Level-less repeats of defined IDs remain references.
- Docker Sandbox configurations for Claude Code, Codex and OpenCode, with spec17 running over stdio inside the sandbox.
- CI smoke tests for the release CLI, stdio MCP, HTTP MCP and dashboard. Run `make all` for a clean build and all checks.

### Fixed

- Exclude ID look-alikes such as `ISO-8601` and `AES-GCM-256` consistently across the scanner and dashboard.

## 0.11.0

### Added

- Record requirement approvals, rejections, withdrawals and comments in Git from the CLI, MCP or dashboard. Review history retains the wording, and changed wording is flagged for review.
- Optionally sign reviews with SSH and inspect signature status. `spec17 check-approvals` lists rejected or changed requirements and approvals without a verified signature. It omits requirements without a decision.
- Filter requirements by approval state, signature and comments. The dashboard shows decisions and review history alongside requirement details.
- Add the `spec17-requirements` skill for writing and reviewing requirements. Installation manages both skills.
- Preserve whitespace inside backtick code spans when computing requirement digests. Existing version 1 review records remain readable and verifiable.

### Removed

- The dashboard's per-browser Reviewed checkbox and filter. Review decisions are stored in Git.

## 0.10.0

### Changed

- Faster `report` with a CodeGraph index, and faster commit history.
- `uncovered` checks every source folder, not only the first; with several, paths are relative to the repo root.

### Fixed

- `changes`, `diff` and the commit lookup work from a subfolder, with non-ASCII or quoted file names and with custom git diff prefixes.
- A repo with no commits no longer fails `changes`, `diff` or `history`.
- An untracked symlink that points outside the repo is no longer read by `changes` or `diff`.
- An uncommitted spec no longer fails the requirement commit lookup.
- Hiding a module no longer overwrites a `.spec17ignore` that cannot be read.
- `.mcp.json` is replaced as a whole, so a failed write keeps the old file; its permissions, group and ACL are kept.
- `install` and `uninstall` with nothing to change succeed in a folder you cannot write.
- `changes` and `history` keep spec files whose names git quotes (quotes, tabs, backslashes) or that contain `[`, and files deleted along with the last spec.
- `uncovered` skips ignored files and folders that only look like a source folder, and accepts a source folder written with a trailing `/` or a leading `./`.
- Commit lookup works in SHA-256 repos.
- `install` keeps other entries when two run at once and leaves a dangling `.mcp.json` symlink alone.
- `diff` without a path no longer rescans the repo or rereads every untracked file for each changed spec file.
- Dashboard: list more than 5,000 requirements; link every supported ID shape; no links inside a link or its address; refresh on staging, commits and, in MCP Apps hosts, wording changes.

## 0.9.0

### Added

- Coloured CLI output, startup lines and errors on terminals that support it; piped output, `NO_COLOR` and `--json` stay plain.
- `spec17 diff` without a path shows the diff of every changed spec file.
- Show the start of each requirement's text next to its ID in the text output of `report`, `trace` (cited IDs), `diff` and `overlap`, in the CLI and MCP.
- Dashboard and docs support forced colors (contrast themes): outlined buttons, a marked selection and current page, and underlined added words in the requirement wording diff.

### Changed

- `report` lists unimplemented, untested and later-but-built requirements one per line, with location and text, instead of ID ranges per spec file; the example limit now counts requirements.
- `trace` lists cited IDs one per line, and `diff` adds one line per requirement under a hunk.
- Mark every cut text in these outputs with `…`.
- Dashboard: borderless buttons, a filled style for every selected segment and toggle, a `Diff ▾` button for each file on Changes in place of `±` and “Hide diff”, a bar beside the current page, stronger diff colours, and a blue tone for renamed files.
- Bundle Svelte 5.60.2 and Vite 8.4.1 in the dashboard.
- Docs site: rewritten home page, reorganised guides, and canonical, Open Graph and structured-data tags.

### Fixed

- A spec issue for a heading with no ID no longer prints its first word as the ID in `status --issues`.
- The hover state of a selected button is visible in the dark theme.

## 0.8.0

### Added

- MCP 2026-07-28 over stdio, as on `/mcp`: requests carry `_meta` and need no `initialize`, and `server/discover` is answered.

### Changed

- Every MCP result names the server (`spec17`, version, website) in `_meta`.
- A successful tool result has a second text block holding `structuredContent` as JSON, for clients that do not read structured content.
- Update `rmcp` to 3.12.1.

### Fixed

- An unknown tool name is a JSON-RPC error `-32602` (Invalid Params), not a tool result with `isError`.

## 0.7.0

### Added

- Show requirement changes as a diff: the old and new text compared word by word, and each changed field (level, priority, effort, mark, check mark, file) as old → new. Switch the Changes requirements section between list and diff; opening a requirement from Changes shows its diff in the preview.
- `changes` returns `before` and `after` for each requirement whose spec lines changed.
- Filter `changes` and `status` by what changed in a requirement: `changed_kind` in MCP, `--changed-kind spec,test,src` (or `code`) in the CLI.
- Name source lines in `changes` notes and related code, and open dashboard links to a requirement's tests and code at that line.

### Changed

- The dashboard's Changed filter picks All, Text, Code, Tests or Nothing, and several kinds at once; the search box takes `changed:text`, `changed:code` and `changed:tests`.
- Use sentence case for button, toggle and filter labels.
- Show a disabled review checkbox, instead of a dot, on a requirement that has uncommitted lines.

### Fixed

- `changes` with `staged` reads the new side from the index, not the working tree.

## 0.6.0

### Changed

- Dashboard and Changes sections resize by dragging the gap below them (up-down cursor; ↑/↓ and Home from the keyboard, double-click to reset). This replaces the small corner grip, and Dashboard sections now remember their height and open state too.
- Dashboard and docs: calmer, higher-contrast light and dark palette with an automated WCAG and APCA check; one type scale with a 13px floor.
- Show each evidence state as a colour-coded icon with its own shape; its name and meaning are on hover, focus and tap, and the state filter doubles as the key. A check mark in a spec with no tagged test, or none linked to code, gets its own orange icon.
- Keep requirement rows to one line, with status in its own column, long locations cut in the middle (full path on hover or focus, with a copy button), and several change reasons folded into one pill.
- Replace the always-open filter rows with a "+ Filter" menu and a chip per selected value, on Requirements, Changes and Tests. The menu starts closed.
- Head every page with the repository name, git branch (each with its own icon, apart from the product name) and scan age (`/api/info` now includes `branch`); cap running text outside requirement lists at 70 characters a line.
- Rebuild the Dashboard around a summary strip and one problem list grouped into errors and collapsed warnings. Specs to compare are now listed; before, they counted in the total but were not shown.
- Add display settings: row density, text size and theme. Make the dark theme a lighter blue-grey, like Zed's One Dark, and the light theme's violet accent more saturated.
- Add a vivid brand violet for the product name in the dashboard and docs headers and for the browser tab icon.
- Docs site: fonts, product name, tab icon, theme button, keyboard hints and menu highlight now match the dashboard. The table of contents sits close under its page, without a second scroll area, and marks the current section on a neutral line. Text uses its type scale one step larger, and the stripe along the top is the brand violet.
- Add a command palette (⌘K or Ctrl+K) over views, actions, saved views and requirement IDs.
- Turn `state:none level:must` words in the requirement search into filters on Enter.
- Save search-and-filter views per repository. This upgrades the browser database: an older spec17 served on the same port can then no longer load its reviewed marks (releases up to 0.5.0 offer no reset; clear the site's data).
- Offer to reset the browser database when it cannot be used (made by a newer spec17, incomplete or unreadable). Nothing is deleted before you confirm.
- Never make a Dashboard or Changes block taller than its content: a dragged height is now a limit.
- Say in Settings what CodeGraph is, with a link to its project.

### Fixed

- Dashboard: a late or failed answer no longer replaces a newer one (open requirement, source preview, blame, changes, commits and modules; saved views changed while storage was still answering).
- "Open in" links of the VS Code family and Zed now work for paths containing `#`, `?` or `%`.
- Test filter chips no longer break for a module named `tagged`, `untagged` or `changed`.
- Selected and hovered navigation items and buttons reach 4.5:1 text contrast in both themes; their tints are fainter.
- Marking or clearing a requirement as reviewed no longer overwrites marks saved from another tab.
- Collapsing or expanding a table group no longer overwrites groups another tab saved.

## 0.5.0

- Report a skill that is in no skills folder as information, not a warning: clients with MCP Skills support, such as Claude Code (`/spec17:spec17`), load it from the spec17 server. It no longer shows a banner or a badge, or opens Settings on a first run.
- Add a `.gitignore` to the installed skill folder so the on-disk copy stays out of git; it is not served as an MCP skill resource.
- Start the requirement graph with requirements of the same ID prefix together in one block; linked requirements stay together, in the block of their most common prefix.
- Colour the requirement graph by ID prefix, put graph labels closer to their own node, and open graphs sooner when most nodes are unlinked.
- Fix the requirement graph spreading off the canvas after dragging a node, and keep requirements added by a rescan with their prefix.
- Have the agent skill prefer updating an existing requirement, while it stays small, over adding one for behaviour that is not really new.
- Add worked examples to the agent skill. Its description now also covers duplicate tests, a branch's effect on requirements and spec17 setup, and excludes standalone test writing, Git merge conflicts and general requirements advice.
- Explain in the skill how to complete results cut off by row or text limits, work with the CLI alone, and recover from a missing binary or MCP server, a rejected argument or an invalid `spec17.json`; document more `spec17.json` and language profile fields.
- Drop the stronger-model requirement from the skill's conflict review, and have it report a pair as unclear when source, callers or tests are unavailable.

## 0.4.0

- Keep agent reviews read-only and report separately what the code implements, what the tests assert, and which tests ran.
- Require a concrete example of incompatible behavior before the agent classifies two requirements as conflicting.
- Explain how to investigate unknown requirement IDs, missing tests, and unavailable CodeGraph results.
- Include separate skill references for tools, configuration, and conflict review in local and global installs and through MCP.
- Apply the repository license to the bundled skill in place of the separate MIT license.
- Revise the quickstart, CLI and dashboard guide, requirement and test-tag examples, and MCP setup instructions.
- Refresh dashboard screenshots in light and dark themes and let readers open them at a larger size.

## 0.3.0

- Detect priority and effort hints in requirements, show them as pills and filter by them.
- Add a graph of references between requirements, with circular references highlighted.
- Recognize requirement tags in comments attached to tests, reported apart from invalid tests.
- Improve test detection across languages, including Swift.
- Expose the embedded agent skill through the MCP Skills extension.
- Organize `SKILL.md` around the question the agent needs to answer.
- Rework the requirement filters: one value per click or several with a modifier key, and no fields with nothing to choose.
- Use the same filter toolbar on the Tests page, and hide its preview until a test is selected.
- Link requirement notes on Changes to the file's diff, and show longer requirement previews.
- Configure test detection in language profiles instead of code. **Breaking:** a `spec17.json` profile that relied on `@` lines attaching to a test must now set `annotation`.
- Read test ranges and names from CodeGraph only while the index holds the file's current content.
- Scan large test suites faster.
- Replace the developer evaluation agreement with the Spec17 Source-Available License.

## 0.2.0

- Redesign dashboard navigation, with a Documents view and health-focused Settings.
- Remember reviewed requirements and collapsed groups per project.
- Add agent-friendly documentation in Markdown and `llms.txt` formats.

## 0.1.0

- Initial release: deterministic requirements, test and source citation analysis through a CLI, MCP server and web dashboard.
- Detect project layouts and common specification formats; configure language profiles for mixed projects.
- Trace changes to requirements and inspect related tests, code and module dependencies with optional CodeGraph integration.
- Install the agent skill and connect over HTTP or stdio MCP; ship the dashboard in the release binary.

Requirement links and test tags are evidence for review; they do not prove implementation or passing tests.
