---
title: Requirements coverage vs. code coverage
linkTitle: Coverage
weight: 12
description: Compare tagged requirements with executed lines of code. Find missing test links and choose which coverage checks to run in CI.
---

**Requirements coverage** in spec17 measures the share of due requirements linked to tests by ID. **Code coverage** measures which lines, branches or functions a test run executes. A project can score highly on one and poorly on the other.

## Read the two reports together

Suppose a retry policy has two requirements. A test exercises the retry loop and checks the attempt limit. It never checks the delay between attempts. A line coverage report can still show that the code calculating the delay ran.

Use the requirement IDs to build a small traceability matrix for review.

| Requirement | Source reference | Tagged test | What to review |
| --- | --- | --- | --- |
| `NET-01` Limit retries | `retry.ts` | `retry.test.ts` | Does the assertion match the current limit? |
| `NET-02` Wait between attempts | `retry.ts` | None | Is there a test that checks the delay? |

With both requirements due, the tagged test coverage is 50%. If a test already checks the delay, add `[NET-02]` to it. Otherwise write the missing assertion and run the test.

## Find missing test links

```sh
spec17 report
spec17 status --missing
spec17 trace NET-02
```

Replace `NET-02` with an ID from your project. Check the linked code and search for existing tests before adding a tag. Review [invalid test tags](../specs/#problems-in-the-report) separately.

For a runnable example, [add a missing test in the Quickstart](../quickstart/#add-the-missing-test). To flag missing links on pull requests, [configure GitHub Actions](../github-actions/#choose-when-to-fail-ci).
