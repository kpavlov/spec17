---
title: CLI and dashboard reference
linkTitle: Usage
weight: 10
description: Run spec17 commands to see requirements, tagged tests, code references and Git changes.
---

## Review requirement changes

When a requirement changes, see what else to review. spec17 compares the working tree with `HEAD`, another Git ref or a single commit, and lists:

- requirements whose spec text was added, edited or removed, with the earlier and current versions where they exist
- requirements whose tagged tests or citing code changed
- the changed files, with the requirements they may affect

```sh
spec17 changes --ref main             # changed files and requirements, relative to main
spec17 status --changed-kind spec     # requirements whose own text changed since HEAD
spec17 diff                           # diffs of the changed spec files
```

In the dashboard, open **Changes** and switch the requirements section from **List** to **Diff** to compare each changed requirement with its earlier version: the text word by word, and level, priority, effort, marks and file as old → new. Select a requirement to open it with a diff preview for the compared scope. Select a change note to open the file at the changed line. Use the **Changed** filter to show requirements whose text, citing code, or tagged tests changed, or `changed:text` in the search box.

A change to a test or code does not show that a requirement is met: review it and run your tests.

![The Changes page listing recent commits and the requirements that may be affected](../img/changes.png)

## Dashboard

Run `spec17` or `spec17 serve` to open the dashboard at `http://127.0.0.1:7411/`. The server accepts local connections only. For shared computers, see [stdio setup](../agents/#stdio-or-http).

You can also [open the dashboard in a compatible MCP client](../agents/#open-the-dashboard-in-an-mcp-client).

Open **Requirements** and select an ID to see its tests and code citations. Use the filters to narrow the list. Hold Shift, Ctrl, or Command while clicking to select multiple values in a filter. Copy the URL to link directly to a view or requirement, such as `/requirements/API-02`.

![Requirement API-02 with its tagged test, code citation, and edited spec text](../img/requirements.png)

Open **Tests** to browse detected test cases and their tags.

![Detected tests and filters](../img/tests.png)

To follow references between requirements, switch **Requirements** to **Graph**. Arrows show references and highlighted rings mark cycles. Select a node to see its details.

![Requirements graph showing references and a highlighted cycle](../img/requirements-graph.png)

## CodeGraph

spec17 can read a [CodeGraph](https://github.com/colbymchenry/codegraph) index to link tests to the code they call and find declarations to review.

- **Overlap** lists declarations cited by multiple requirements. Review the requirements to determine whether they agree.
- **Uncovered** lists declarations with no detected requirement evidence. Review the code to determine whether it needs a requirement.

If an index is missing, the report and dashboard label these checks as unavailable. The `overlap` and `uncovered` commands and tools, including the corresponding `status` flags, return `no .codegraph index here`. If CodeGraph is installed, run `spec17 doctor --fix` or use **Settings** to create or refresh the index.

![Potential overlap between requirements](../img/overlap.png)

![Declarations with no detected requirement evidence](../img/uncovered.png)

## CLI reference

Run spec17 from your project or pass `--root DIR`. By default, spec17 searches the current directory and its parents for specs, then falls back to the nearest Git work tree. Use `--json` for machine-readable results and `spec17 COMMAND --help` for command options.

Where the text output names a requirement, it shows the start of its text, ending in `…` when there is more. The default `status` summary lists IDs only. A terminal that supports color gets colored output (`--version` stays plain); piped output, `NO_COLOR` and `--json` stay plain.

| Command | Use it to |
| --- | --- |
| `spec17 report` | Summarize tagged test coverage and problems across the project. |
| `spec17 status` | Summarize each spec or filter requirements by state with flags such as `--missing` or `--issues`. |
| `spec17 status --changed [REF]` | List requirements touched by changes relative to a Git ref. The default is `HEAD`. |
| `spec17 trace ID` | Look up a requirement's text, tagged tests, code citations, and related code. |
| `spec17 changes` | See changed files and the requirements they touch. With `--json`, each requirement whose spec text changed includes its `before` and `after` versions. |
| `--changed-kind spec,test,src` | On `status` or `changes`, keep only requirements whose own spec text (`spec`), tagged tests (`test`) or citing code (`src` or `code`) changed. |
| `spec17 diff [PATH]` | See the diff of the changed spec files, or of one file, with the ID and start of the text of each requirement a hunk touches. |
| `spec17 history` | List commits on your branch that are absent from the base branch. |
| `spec17 overlap` | Find declarations cited by multiple requirements. Requires [CodeGraph](#codegraph). |
| `spec17 uncovered` | Find declarations with no detected requirement evidence. Requires [CodeGraph](#codegraph). |
| `spec17 doctor` | Check project setup. Add `--fix` to create or refresh the CodeGraph index when needed. |
| `spec17 install`, `spec17 uninstall` | Manage the [agent skill and MCP entries](../agents/). |

### Server options

| Option | Effect |
| --- | --- |
| `spec17 serve --port N` | Change the port for the dashboard and MCP server. |
| `spec17 serve --no-open` | Start the server without opening a browser. |
| `spec17 serve --ui-port N` | Put the dashboard on a separate port. The main port serves only `/mcp`. |

## Build from source

See [build prerequisites and installation](../quickstart/#build-from-source) or the [release instructions](https://github.com/kpavlov/spec17/blob/main/CONTRIBUTING.md#releases) for packaging and publishing.
