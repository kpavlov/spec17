---
title: MCP setup for coding assistants
linkTitle: Agents
weight: 30
seoTitle: Requirements traceability MCP server for coding assistants
description: Connect a coding assistant to spec17 over stdio or HTTP. Trace requirements to tests, inspect Git changes and review code references.
---

Connect your coding assistant to a local spec17 MCP server to search a project’s requirements, tests, and source references. The bundled skills show the assistant how to find tagged tests and source citations and prepare requirement changes for review.

## stdio or HTTP

- **stdio.** The client starts spec17 for the project. Use this on shared computers.
- **HTTP.** You start spec17 and leave it running while the client connects. Use this to share a running server with your browser dashboard.

> [!WARNING]
> **Use stdio on shared computers.** The HTTP server accepts local connections without a login. Other local users and processes can read project data and modify files through MCP using the permissions of the account that started spec17.

## Connect a client

### stdio

Configure your client to launch spec17 without a listening port.

```json
{"mcpServers": {"spec17-stdio": {"type": "stdio", "command": "spec17", "args": ["--stdio-mcp", "--no-http-mcp", "--no-ui"]}}}
```

If the client starts outside the project, add `"--root", "/path/to/repo"` to `args`. If it can't find spec17 on its `PATH`, use the absolute path to the executable.

For Codex, register the stdio server with its own configuration command:

```sh
codex mcp add spec17 -- spec17 --stdio-mcp --no-http-mcp --no-ui --root /path/to/repo
```

Use the absolute path to `spec17` if Codex cannot find it on its `PATH`.

For Claude Code, run this from the project directory:

```sh
claude mcp add --transport stdio spec17 -- spec17 --stdio-mcp --no-http-mcp --no-ui --root /path/to/repo
```

For OpenCode, add this to the project's `opencode.json` (or `opencode.jsonc`):

```json
{
  "mcp": {
    "servers": {
      "spec17": {
        "type": "local",
        "command": ["spec17", "--stdio-mcp", "--no-http-mcp", "--no-ui", "--root", "/path/to/repo"]
      }
    }
  }
}
```

OpenCode v1 places `spec17` directly under `mcp`, without the `servers` object. Merge the entry into any existing configuration. As with Codex, use the absolute path to the executable if the client cannot find it.

### HTTP

From the project root, run `spec17 install` if your client reads `.mcp.json`, then run `spec17` and leave it running. For manual setup, use the running server's MCP URL.

```json
{"mcpServers": {"spec17": {"type": "http", "url": "http://127.0.0.1:7411/mcp"}}}
```

Each server opens one project. To serve several projects, start a server on a different port for each and use the same port for `install`, `serve`, and the client entry.

### Try a request

**Review a branch**

```text
Compare this branch with main. List changed requirements and link to
their tagged tests and source citations. Flag assertions that still
expect the previous behavior.
```

**Find missing test tags**

```text
Find MUST requirements with no tagged tests. Look for existing tests
that exercise each behavior before suggesting a new test.
```

**Check one requirement** (replace `API-02` with an ID from your project)

```text
Trace API-02. Show what the code does, what the tests assert and
which acceptance criteria still need review. Cite files and lines.
```

## Install the skill and an MCP entry

`spec17 install` places two skills, [`spec17`](https://github.com/kpavlov/spec17/tree/main/skills/spec17) for tracing requirements to tests and code, and [`spec17-requirements`](https://github.com/kpavlov/spec17/tree/main/skills/spec17-requirements) for drafting requirements and preparing them for review, in `.agents/skills/` with a `.gitignore` in each folder. It adds an HTTP entry to `.mcp.json`, preserves other MCP entries and leaves invalid JSON files untouched. Use the dashboard's **Settings** to manage the skills and either transport separately in the project or your home directory.

| Command | Effect |
| --- | --- |
| `spec17 install --global` | Install the skill and HTTP entry in your home directory. |
| `spec17 install --codegraph` | Add only the CodeGraph server entry to the project. |
| `spec17 uninstall` | Remove the project skill and HTTP entry. |
| `spec17 uninstall --global` | Remove the global skill. To remove the global HTTP entry, run `spec17 uninstall --global --only mcp`. |

## Open the dashboard in an MCP client

If your client supports MCP Apps, ask it to call the `dashboard` tool. Pass a `view` argument to open a specific page, such as `{"view": "requirements/API-02"}`. The release binary includes the app for both HTTP and stdio.

## Load the skill over MCP

Clients that support the [MCP Skills extension](https://modelcontextprotocol.io/extensions/skills/overview) can load the skill over either transport. The server exposes `skill://spec17/SKILL.md` and `skill://spec17-requirements/SKILL.md`, with their references under `skill://<name>/references/`. These clients, such as Claude Code (`/spec17:spec17`), don't need a copy on disk, so `spec17 doctor` reports a missing one as information. For other clients, `spec17 install` writes the copy.

## Tools

| Task | Tools |
| --- | --- |
| Inspect requirements and tests | `report`, `status`, `trace`, `reviews`, `search_requirements`, `search_tests` |
| Inspect Git changes | `changes`, `diff`, `history`, `commits`, `blame` |
| Inspect code | `search_modules`, `file`, `source`, `overlap`, `uncovered` |
| Check setup or open the dashboard | `doctor`, `install_status`, `dashboard` |
| Change setup | `codegraph`, `install`, `uninstall`, `module` |
| Record reviews | `review` |

Only the tools under **Change setup** and `review` can write files. `review` writes unsigned records labelled with the interface (below). For terminal commands, see the [CLI reference](../usage/).

## Review over MCP

`review` writes an unsigned record immediately with the MCP client's name and version. Ask the agent explicitly to `approve`, `reject` or `unapprove` named requirements. `unapprove` withdraws a decision and keeps it in history. For a review of one requirement, pass the `trace` digest as `expected_digest` to reject a write if the wording has changed. An agent can `comment` with a note to question existing wording or propose a change. For signing, use the CLI's `--sign` option or **Approve and sign** in the dashboard.

Use `reviews` to read the wording pinned by each record. `reviews decision=comment current=true` keeps comments on the current wording. `status approval=commented` lists requirements with comments, and `status approval=signed` matches decisions with verified or unverified signatures. Use the `signature` filter for a specific signature status. Teams using signed reviews can set `verify=true` on `status` to list rejected or changed requirements and approvals without a verified signature. Use `approval=unapproved` to find requirements with no decision, including withdrawals.

## Resources

- `spec17://report`, `spec17://status`, `spec17://changes`, `spec17://uncovered`, and `spec17://overlap` return text. Append `.json` for structured output. Schemas are available at `spec17://schemas/<name>`.
- `spec17://modules` returns modules, CodeGraph symbols, and dependencies as JSON.
- `spec17://tests` returns detected test cases and their tags as JSON.
