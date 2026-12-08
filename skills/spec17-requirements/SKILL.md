---
name: spec17-requirements
description: >
   Use when writing, changing, splitting or retiring requirements (ABC-12) in a spec,
   or preparing them for a human decision: approved wording, "decisions needed",
   before/after of an edited requirement. Not for tracing requirements to tests or code.
license: See LICENSE in the github.com/kpavlov/spec17 repository
metadata:
   version: 0.1.0
   author: Konstantin Pavlov
   tags: sdd, requirements, approvals, specs
---

# Writing requirements with spec17

## Purpose

Draft wording for a person to decide on. Each approve, reject, unapprove or comment writes a review in `.spec17/reviews` with the text and a digest. A requirement can be `approved`, `changed` since the decision, `rejected`, `unapproved` (no decision or withdrawn), or `removed` after approval. Comments leave the state intact. Reviews record decisions on wording. Use the `spec17` skill to trace requirements to tests and code.

## Instructions

1. **Edit the spec before the code.** Find the owning spec with `file`, then `trace id=ABC-12`. Write the requirement first; tests and code follow it.
2. **Keep IDs stable.** Never renumber, reuse or recycle an ID. Retire a requirement by striking it out (`~~...~~`) so its ID stays reserved. Check a new ID against struck bullets and git history (`git log -S "ABC-12" -- <spec-path>`).
3. **Write a concise, testable rule.** Use MUST, SHOULD or MAY and lead with the observable behaviour. Keep the conditions, exceptions and exact details a reviewer or test needs. Cut filler and repeated rationale, cite existing rules by ID, and split independently testable rules. On edits for brevity, preserve the ID, level and acceptance criteria. See [writing requirements](references/writing.md).
4. **Check for conflicts and duplicates** before adding text: `search_requirements` and `trace` for the neighbours, `overlap` for code two requirements cover. Report what they show; they are candidates, not verdicts.
5. **Never weaken, remove or renumber an approved requirement silently.** For an `approved` requirement, propose the new wording first: show the current text, the proposed text, and the tests and citations linked to it (`trace`). Edit only after the user agrees. To raise a question or propose a change to an approved or rejected requirement without touching it, call `review` with `decision=comment` and a note; `trace` lists its `reviews`. To collect the open questions, call `reviews decision=comment current=true` (every comment made on today's wording, with the text it was about); `status approval=commented` lists the requirements that have comments.
6. **Show what changed since the decision.** In `trace`, compare the current wording with `approved_text` after an approval, or with the deciding review's `text` after a rejection. List the linked tests and citations that may need review.
7. **Prepare the decision.** Use `status approval=changed,unapproved` (add `prefix=` or `spec=` for a scope) and the `removed` list in `report`. Give the ID, level, current wording, earlier wording when applicable and linked evidence. For a removed ID, use `trace` to retrieve its recorded wording and history. Ask the user what to decide.
8. **Record the wording the user reviewed.** Use `approve`, `reject` or `unapprove` only on the user's explicit request for named requirements. Submit one ID per `review` call with the digest from the `trace` result they reviewed as `expected_digest`. Use the same guard for a comment about specific wording. On a digest mismatch, fetch `trace` again, show the edit and ask for a decision on the new wording before retrying. `unapprove` returns the requirement to no decision and keeps its history.
9. **Report the write.** MCP agent calls create unsigned records. Use the tool and report its `file` and `ids`. The user can sign via the CLI's `--sign` or use **Approve and sign** in the dashboard. Signed records appear after signing succeeds.

## Limitations

`approved` means a record's digest matches the requirement text now. It says nothing about tests or code. A digest covers the ID, level and wording, not the linked tests: after a `changed` requirement is re-approved, still check its tests and citations.

## References

- [Writing requirements](references/writing.md): format, stable IDs, levels, splitting, Spec Kit `FR-001` and Kiro conventions.
