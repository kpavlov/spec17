# spec17

**Requirements traceability for spec-driven development.** A pull request changes how retries should work. Which tests cover the new wording, and what code should you review? spec17 connects Markdown requirements to tagged tests, source citations, and Git changes so you can answer those questions before you merge.

**[Try the sample project](https://spec17.dev/quickstart/#try-an-example)** · [Scan your own repository](#quickstart) · [Project website and docs](https://spec17.dev/)

![spec17 scans project files and an optional CodeGraph index. The CLI, dashboard, and MCP clients use the same scanner.](docs/static/img/overview.svg)

[![build](https://github.com/kpavlov/spec17/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/kpavlov/spec17/actions/workflows/build.yml) [![Ask DeepWiki](https://deepwiki.com/badge.svg)](https://deepwiki.com/kpavlov/spec17)

![Changes view in Diff mode: an edited requirement with removed and added words, and two added requirements](docs/static/img/changes-diff-light.png)

## Quickstart

Install a prebuilt release with Homebrew on an Apple Silicon Mac or on Linux (arm64 or x86_64). For other platforms, see [Build from source](https://spec17.dev/quickstart/#build-from-source).

```sh
brew tap kpavlov/spec17 https://github.com/kpavlov/spec17
brew install kpavlov/spec17/spec17
spec17 --version
```

From a project with Markdown requirements, run the report to see which requirements have tagged tests or source citations.

```sh
spec17 report
```

Run `spec17` to open the dashboard. Select a requirement to see its references, or open **Changes** to review an edit against Git. Follow the [Quickstart](https://spec17.dev/quickstart/) for a walkthrough, or [try the sample project](https://spec17.dev/quickstart/#try-an-example) and see why one of its two requirements is flagged.

## What spec17 does

- **Compare requirements in Git.** See what changed in the working tree, in staged changes, or in a commit. Review wording side by side and see which requirements are affected by changes to tests or code.
- **Find the tests and code for a requirement.** Follow a Markdown requirement ID to tests tagged with that ID, source comments that cite it, and related docs.
- **Spot missing or stale links.** Find requirements without tagged tests, references to unknown or retired IDs, and tags on disabled tests. Run your test suite to see what passes.
- **Record review decisions in Git.** Approve, reject, withdraw a decision, or comment on the wording. See when the wording has changed since review. If your team signs reviews, use `spec17 check-approvals` to check them.
- **Follow dependencies.** Graph links between requirements and spot cycles. With a [CodeGraph index](https://spec17.dev/usage/#codegraph), follow tests to the code they call and find code with no detected requirement links.
- **Scan the repository you already have.** spec17 detects spec and test locations and reads Markdown formats including GitHub Spec Kit and OpenSpec. Use [configuration and ignore rules](https://spec17.dev/specs/#configuration) to adjust what it scans.
- **Work in the CLI, dashboard, or your coding assistant.** Get text or JSON from the CLI, save filtered views and share requirement links in the dashboard, or query the project over [MCP](https://spec17.dev/agents/). All three use the same local scanner, which runs without an LLM.

## Documentation

The full documentation is published at [spec17.dev](https://spec17.dev/).

- [Install spec17 and scan a sample project](https://spec17.dev/quickstart/)
- [Look up CLI commands, dashboard options, and CodeGraph setup](https://spec17.dev/usage/)
- [Write requirements, tag tests, and configure the scanner](https://spec17.dev/specs/)
- [Connect an MCP client and look up its tools and resources](https://spec17.dev/agents/)

## Develop

To build spec17, install stable Rust, Node.js, and the pnpm version pinned in `web/package.json`. The release binary embeds the dashboard and runs without these build tools. Development commands scan this repository by default.

```sh
make dev                      # Vite HMR + Rust server on :7411, opens the browser
make run                      # release binary with the UI embedded, serves on :7411
make build                    # target/release/spec17
make install                  # cargo install into ~/.cargo/bin (make uninstall to remove)
make report                   # text report
make test                     # cargo tests
make all                      # clean build, web and Rust checks, and interface smoke tests
make bench                    # compare scan times at main and HEAD
make docs                     # build the Hugo site in docs/ into docs/public (Hugo >= 0.146)
make site                     # preview the docs at localhost:1313
make dev ROOT=/path/to/repo PORT=7500 OPEN=0
```

Without `make`:

```sh
(cd web && pnpm install --frozen-lockfile && pnpm run build)
SKIP_WEB_BUILD=1 cargo install --path server --locked   # or: cargo build --release, then target/release/spec17
```

`SKIP_WEB_BUILD=1` reuses an existing build in `web/dist`. Debug builds serve the dashboard through Vite at `localhost:5173`.

To work in [Docker Sandboxes](https://docs.docker.com/ai/sandboxes/), install and sign in to `sbx`, then run `make claude`, `make codex`, or `make opencode`. The kit installs the published spec17 0.11.0 Linux binary and registers its stdio MCP server inside the sandbox. The workspace is shared with the host. Existing sandboxes retain their kit; remove the corresponding sandbox with `sbx env rm --env-arg agent=codex ./sbxenv.yaml` (or the chosen agent) to rebuild it after changes.

- `core/` contains the scanner and reports.
- `server/` contains the CLI and MCP server.
- `web/` contains the Svelte dashboard.
- `skills/` contains the bundled agent skill.
- `docs/` contains the Hugo site for spec17.dev.
- `bench/` contains the benchmark script.

The Hugo site and dashboard share [design tokens](docs/static/tokens.css). Purple marks interactive accents and focus. Inline code inherits the surrounding text or link color, and syntax highlighting uses its own palette. When changing the palette, check text contrast and keyboard focus in both light and dark themes. The standalone overview SVG carries a copy of the tokens it uses so it also renders on GitHub.

## Benchmark

`make bench` compares CLI wall time across Git revisions using the same generated repository. Each invocation includes a full scan.

```sh
make bench                                      # main vs HEAD, scale 1, 10 runs
make bench REVS="main HEAD ." SCALE=4 RUNS=20   # `.` is the working tree, uncommitted changes included
make bench JSON=1                               # one JSON document instead of a Markdown table (for scripts and agents)
python3 bench/bench.py --help
```

The first revision is the baseline. Compare the median times and check the output hashes to confirm that the results still match. The benchmark uses release builds, Python's standard library, and bullet specs. It times each command without a CodeGraph index and, if `codegraph` is on your PATH, again on an indexed copy of the repository. Indexing time is not measured.

Example for spec17 0.13.0, from `make bench REVS=HEAD SCALE=4 RUNS=10` on one M4 Max Mac. The project had 8,000 requirements, 1,600 source files, 400 test files, and 400 docs. Times are in milliseconds.

Without a CodeGraph index:

| command | median | min | stdev |
|---|--:|--:|--:|
| `report` | 118.6 | 117.5 | 1.3 |
| `status --all` | 151.0 | 150.1 | 0.9 |
| `trace GEN-0001` | 116.6 | 115.0 | 1.6 |

With a CodeGraph index (CodeGraph 1.6.2; 38,000 nodes and 36,000 edges):

| command | median | min | stdev |
|---|--:|--:|--:|
| `report` | 203.3 | 201.4 | 4.7 |
| `status --all` | 170.8 | 167.6 | 1.9 |
| `trace GEN-0001` | 134.9 | 133.4 | 0.7 |

The generated code has a simple call graph (only tests call functions, all the same one), so a real repository may behave differently.

On that machine, runs varied by a few percent between sessions. Treat differences under about 3% as noise for this workload.
