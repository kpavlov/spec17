# Writing requirements

Read this when you draft or change a requirement. spec17 reads the formats below; layout details are in the `spec17` skill's `references/config.md`.

## Format

One requirement per bullet, with an ID, a level and the rule:

```markdown
- **BILL-12** MUST — refuse a refund above the remaining balance.
```

- The ID is a prefix, a dash and a number (`BILL-12`). Numbers are not reused; gaps are fine.
- The level is MUST, SHOULD or MAY. MUST is a rule the product breaks if it fails; SHOULD is a default with a reason to differ; MAY is permitted behaviour.
- A wrapped continuation line belongs to the bullet. A trailing `(later)` defers it, `(manual)` marks it as checked by a person.
- Priority and effort hints (`[P1]`, `[M]`) are part of the text and of its digest: editing one is an edit of the requirement.

## Stable IDs

- Never renumber to close a gap or to reorder. The ID is what tests, citations and approval records name.
- Retire with strike-through (`- ~~**BILL-12** MUST — ...~~`) or a removed section, never by deleting the bullet: a deleted bullet shows as `removed` after approval and leaves tests with a dangling citation.
- A replacement gets a new ID. Say in the new text which one it replaces.

## Concise, testable wording

Lead with the action and its observable result. Use one sentence for a simple rule. Add a sentence when a condition, exception or failure needs room.

- Keep the actor when it matters, the trigger, scope, limits, exceptions and failure behaviour. Preserve exact labels, fields and messages when they are part of the contract.
- Cut filler such as “the system should be able to”. Move rationale and design details to supporting docs. Reference an existing rule by ID when restating it would add no detail.
- Split rules that can pass or fail independently. Keep a condition or exception with its rule when it defines the expected result.
- Replace vague terms such as “fast” with a measurable limit or observable result. When tightening existing text, check the rewrite against every acceptance criterion and preserve the ID, level and markers such as `(manual)`.

For example, “The system shall check that a refund does not exceed the remaining balance. If it does, the system shall refuse it and must leave the balance as it was” can read:

```markdown
- **BILL-12** MUST — Reject a refund above the remaining balance and leave the balance unchanged.
```

## Spec Kit and Kiro

- Spec Kit: `- **FR-001**: System MUST ...` and success criteria `SC-001`. Keep the numbering Spec Kit generated; add new IDs at the end.
- Kiro: acceptance criteria under a requirement (`WHEN ... THEN the system SHALL ...`). `SHALL` counts as MUST; keep one criterion per ID when it needs its own test.
- OpenSpec: requirements under `### Requirement:` headings with `#### Scenario:`; retired ones go under `## REMOVED Requirements`.

## Before the user decides

For each requirement you propose to add or change, give the user: the ID and level, the current text, the proposed text, the tests and citations linked to it (`trace`), and any neighbour that overlaps or may conflict (`overlap`, `search_requirements`). Mark what you checked and what you did not.
