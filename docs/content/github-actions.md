---
title: Check requirements in GitHub Actions
linkTitle: GitHub Actions
weight: 15
seoTitle: Check requirements coverage in GitHub Actions
description: Add a requirements report to pull requests, update a PR comment and choose which missing links or invalid test tags fail CI.
---

Save this workflow as `.github/workflows/spec17.yml`. Replace both occurrences of `X.Y.Z` with the [release number](https://github.com/kpavlov/spec17/releases/latest). Keep the `v` prefix on the action tag and omit it from the CLI version.

```yaml
name: spec17
on: pull_request
permissions:
  contents: read

jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: kpavlov/spec17@vX.Y.Z
        with:
          version: "X.Y.Z"
```

Open a pull request and check the **report** job summary for changed requirements and project-wide problems. The job log includes the JSON report.

The action verifies the release archive checksum, runs `doctor` and generates the report. It supports Linux x64 and arm64, macOS arm64 and Windows x64. Full Git history lets it compare pull requests against the merge base and pushes against the previous commit.

## Choose when to fail CI

By default, the job fails when the `unimplemented`, `invalid_tests` or `spec_issues` count is nonzero. To choose other counts, set `fail-on` under `with` alongside `version`. To only report findings, set it to an empty string.

```yaml
fail-on: ""
```

A nonempty `fail-on` needs spec17 0.13.0 or later.

| Problem | When it counts |
| --- | --- |
| `unimplemented` | A due requirement has neither a tagged test nor a source citation. |
| `untested` | Source code cites a due requirement that has no tagged test. |
| `invalid_tests` | The scanner flags a test tag, for example because the ID is unknown. |
| `spec_issues` | The scanner finds a problem in a spec, such as a duplicate ID. |

To catch both kinds of [missing test links](../coverage/), use `fail-on: unimplemented,untested`.

These checks apply to the **whole repository**, including problems that predate the PR. Run the same check locally with [`spec17 report --fail-on`](../usage/#check-requirements-in-ci). Run your test suite separately.

For teams that [sign reviews](../usage/#sign-reviews), set `check-approvals: true` and configure Git’s `gpg.ssh.allowedSignersFile` outside the checkout. This check flags rejected or changed requirements and approvals without a verified signature. It skips requirements with no decision.

## Customize the summary

The default is `summary: changes,problems`. To include tagged-test coverage by spec file, CodeGraph results and review decisions, set the following input.

```yaml
summary: changes,problems,coverage,codegraph,reviews
```

File links point to the checked-out commit and line where available. If the comparison is unavailable, check that `fetch-depth: 0` is set on the checkout step.

## Show what changed in each requirement

Set `requirement-diffs: true` alongside `version`. Each changed requirement gets an expandable section with its text before and after (changed sentences in red and green), any changed level, priority or status mark, and links to the spec, test and source files whose changes touch it. A requirement touched only in tests or code says **text unchanged**.

The sections need `changes` in `summary` and appear in the job summary and the pull request comment. They do not include code diffs, and a changed file does not prove that the requirement is implemented. On large pull requests, the report says how many requirements it left out.

## Post a pull request comment

Set `pr-comment: true` alongside `version` and add `pull-requests: write` alongside `contents: read`. The action updates its previous comment on subsequent runs, including when a check fails. If the token is read-only, as on many fork PRs, the action warns and preserves the check result.
