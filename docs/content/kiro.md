---
title: Trace Kiro requirements to tests
linkTitle: Kiro
weight: 31
description: Add IDs to Kiro requirement headings, include acceptance criteria in traces and link Python tests to the requirement.
---

Use the Kiro preset to read `.kiro/specs/*/requirements.md`. Design notes, task lists and bugfix files stay outside the scan.

## Give the requirement a stable ID

In `.kiro/specs/login/requirements.md`, replace a numbered heading such as `### Requirement 1` with an ID and a title. Keep the ID when you reorder the requirements.

```md
### AUTH-01: Reject expired codes

#### Acceptance Criteria

1. WHEN a code has expired, the system SHALL reject it.
2. WHEN the user requests another code, the system SHALL send a new one.
```

Set `sdd_style` in the project’s `spec17.json`.

```json
{"sdd_style": "kiro"}
```

## Check the acceptance criteria

Add the ID to the tests for this requirement. This example in `tests/test_login.py` assumes your project provides `accepts` and the `expired_code` fixture.

```python
def test_expired_code(expired_code):
    """[AUTH-01] Reject an expired code."""
    assert not accepts(expired_code)
```

```sh
spec17 trace AUTH-01
```

The trace includes both criteria and the tagged test. The test only checks rejection. Look for a separate assertion that a new code is sent. The [coverage report](../coverage/) counts the requirement once, regardless of how many criteria it contains.
