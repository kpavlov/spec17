---
title: Track test coverage for GitHub Spec Kit requirements
linkTitle: GitHub Spec Kit
weight: 32
description: Link Spec Kit functional requirements to tests, resolve repeated FR-001 IDs across features and check for missing tags.
---

The Spec Kit preset reads `specs/*/spec.md` and `.specify/specs/*/spec.md`. Plans, tasks and checklists stay outside the scan. Set the preset in `spec17.json`.

```json
{"sdd_style": "speckit"}
```

## Resolve duplicate IDs across features

If login and billing both start with `FR-001`, give each requirement a project-wide ID. Update the matching test tags and source comments in the same change.

Define the login requirement in `specs/001-login/spec.md`.

```md
- **AUTH-FR-001**: The system MUST reject expired codes.
```

Define the billing requirement in `specs/002-billing/spec.md`.

```md
- **BILL-FR-001**: The system MUST show the invoice total.
```

## Link an existing test

Add the ID to the title of a Jest or Vitest test in `tests/login.test.ts`. This example assumes the project provides `accepts` and `expiredCode`.

```typescript
it("[AUTH-FR-001] rejects expired codes", () => {
  expect(accepts(expiredCode)).toBe(false);
});
```

```sh
spec17 trace AUTH-FR-001
spec17 status --missing
```

The trace should list the login test. With only these two requirements and one test, the missing list includes `BILL-FR-001`.

If a success criterion such as `SC-001` has no level, add one or configure [`default_level`](../specs/#configuration) to assign a level to all eligible lines that omit it.
