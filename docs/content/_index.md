---
title: Requirements traceability for spec-driven development
description: Review Markdown requirement changes in Git, trace them to tests and code, and find requirements with no linked tests.
---

Your coding agent says the feature is ready. What changed in the spec, and which tests should you review? **spec17** helps spec-driven teams review Markdown requirement changes in Git, follow links to tests and code, and find requirements with no linked tests.

[Review requirement changes](usage/#review-requirement-changes) · [Run your first scan](quickstart/)

![spec17 scans project files and an optional CodeGraph index. The CLI, dashboard and MCP clients use the same scanner.](img/overview.svg)

The scan runs locally without an LLM. To link a test to a requirement, add its ID to the test, such as `[API-02]` in the test name. spec17 calls this a test tag. Test results still come from your test runner. An optional [CodeGraph index](usage/#codegraph) adds links from tests to the code they call.

![The Changes view in Diff mode: an edited requirement with removed and added words, and two added requirements](img/changes-diff.png)

## Documentation

- [Browse the CLI and dashboard reference](usage/)
- [Write Markdown requirements and link tests](specs/)
- [Scan Kiro, GitHub Spec Kit or OpenSpec projects](specs/#sdd-format-presets)
- [Check requirements in GitHub Actions](usage/#check-requirements-in-ci)
- [Connect a coding assistant over MCP](agents/)

![spec17 Changes view showing recent commits and the requirements they may affect](img/changes.png)
