---
title: Trace requirements to tests and code
seoTitle: Requirements traceability for spec-driven development
description: Trace Markdown requirements to tests and code. Review Git changes, check requirements coverage in GitHub Actions and connect coding assistants over MCP.
---

**spec17** is a requirements traceability tool for spec-driven development. It links Markdown requirements in Git to tagged tests and source comments. Use the CLI, dashboard or a coding assistant over MCP.

[Try the example](quickstart/#try-an-example) · [Scan your repository](quickstart/) · [Download spec17](https://github.com/kpavlov/spec17/releases/latest)

![The Changes view compares requirement wording and highlights added and removed words.](img/changes-diff.png)

## Review a pull request

A pull request raises the retry limit from three attempts to five. Which tests still expect three? Compare your branch with `main`, then trace the changed requirement. Replace `API-02` with the ID from your report.

```sh
spec17 changes --ref main
spec17 trace API-02
```

Read the assertions in the linked tests and run the suite. [Review changes in the dashboard](usage/#review-requirement-changes).

[Set up GitHub Actions](github-actions/) to show changed requirements in the job summary, update a PR comment or fail CI on selected problems.

## How it works

Give a Markdown requirement an ID such as `API-02`. Put `[API-02]` in a test name and `(API-02)` in a source comment. The scanner follows those IDs across local files without an LLM. An optional [CodeGraph index](usage/#codegraph) adds links from tests to the code they call.

![The CLI, dashboard and MCP clients use the same local scanner.](img/overview.svg)

- [Write requirements and link tests](specs/)
- [Compare requirements coverage and code coverage](coverage/)
- Scan [Kiro](kiro/), [GitHub Spec Kit](spec-kit/) or [OpenSpec](openspec/) projects
- [Find your language or test framework](languages/)
- [Connect a coding assistant](agents/)

## Project

See the [changelog](https://github.com/kpavlov/spec17/blob/main/CHANGELOG.md) for recent changes and the [benchmark](https://github.com/kpavlov/spec17/blob/main/README.md#benchmark) for scan times and reproduction steps.

[Report a bug](https://github.com/kpavlov/spec17/issues/new) with a minimal spec, a test snippet, the expected result and the output of `spec17 --version`. To contribute a fix or a language profile, see the [contribution guide](https://github.com/kpavlov/spec17/blob/main/CONTRIBUTING.md).

## Licensing

spec17 is source-available and free for noncommercial use. Qualifying small organizations can also use it free of charge for their own commercial work. [Read the full eligibility conditions](https://github.com/kpavlov/spec17/blob/main/LICENSE).

Organizations of any size can evaluate spec17 internally for 32 consecutive days from first use under the evaluation license.

For a commercial license, [request a quote at info@itstaff.ee](mailto:info@itstaff.ee?subject=spec17%20commercial%20license%20quote).
