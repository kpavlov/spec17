---
title: Review OpenSpec changes against tagged tests
linkTitle: OpenSpec
weight: 33
description: Compare an OpenSpec change with its base requirement, find tests that need updating and check how removed requirements affect test tags.
---

Use the OpenSpec preset to trace the current wording of a requirement while a change is in progress. Set this field in `spec17.json`.

```json
{"sdd_style": "openspec"}
```

## Compare the base spec and a change

Give the requirement a unique ID in `openspec/specs/auth/spec.md`.

```md
### Requirement: AUTH-01 Sign in
The system SHALL accept a password.
```

Keep the same ID in `openspec/changes/add-mfa/specs/auth/spec.md` to replace the base wording for this scan.

```md
## MODIFIED Requirements

### Requirement: AUTH-01 Sign in
The system SHALL require a password and a one-time code.
```

## Find outdated assertions

Suppose `tests/test_login.py` still contains this test for your sign-in function.

```python
def test_password_login():
    """[AUTH-01] Allow password login."""
    assert sign_in(password="correct")
```

```sh
spec17 trace AUTH-01
```

The trace shows the two-factor requirement and the password-only test. Review both cases in your suite. A password alone should fail, and a valid password with a valid code should succeed.

## Retire a requirement

A heading under `## REMOVED Requirements` retires the ID. Run `spec17 report` to find tests that still reference retired IDs. The preset skips archived changes, proposals, design notes and task lists. See [OpenSpec file matching](../specs/#sdd-format-presets).
