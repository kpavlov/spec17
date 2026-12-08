import { test } from "node:test";
import assert from "node:assert/strict";
import { format, parse } from "../src/lib/router.ts";
import { APPROVALS, approvalIcon, approvalTone, approvalState, approvalValues, approvalTitle, reviewTone, reviewTitle, reviewLabel } from "../src/lib/tone.ts";
import { parseQuery, readValues, writeValues } from "../src/lib/requirements/filters.ts";
import { viewQuery, viewRoute } from "../src/lib/requirements/views.ts";

// [WEB-83] Each state has a tone the contrast audit already covers; status rows and change records both give the state.
test("approval states have tones, and a record or a bare state reads the same", () => {
  assert.deepEqual(APPROVALS.map((s) => approvalTone[s]), ["ok", "warn", "bad", "muted", "muted", "ok", "accent"]);
  assert.equal(approvalState({ state: "changed" }), "changed");
  assert.equal(approvalState("approved"), "approved");
  assert.equal(approvalState(undefined), undefined);
  assert.deepEqual(Object.keys(approvalIcon), ["approved", "changed", "rejected", "removed"]);
  assert.equal(new Set(Object.values(approvalIcon)).size, 4);
});

// [WEB-83] The tooltip says who recorded the decision and how, as the record claims it.
test("the approval tooltip names the signer and the sign-off", () => {
  const mcp = { state: "approved", by: "Ada", via: "mcp", at: "2026-01-02T03:04:05Z", signoff: { method: "mcp", client: { name: "claude-code", version: "2.1" } } };
  assert.match(approvalTitle(mcp), /^Approval: approved — .*Recorded by Ada via mcp \(claude-code 2\.1\) at 2026-01-02T03:04:05Z$/);
  assert.match(approvalTitle({ state: "approved", by: "Ada", via: "cli", at: "t" }), /via cli at t$/);
  // the signature, as the deciding record reports it
  const signed = { state: "approved", by: "Ada", via: "cli", at: "t", signature: "verified", signer: "ada@example.test" };
  assert.match(approvalTitle(signed), /\. Signature: verified as ada@example\.test — Signed by a key that git's gpg\.ssh\.allowedSignersFile trusts$/);
  assert.match(approvalTitle({ ...signed, signature: "unsigned", signer: "" }), /\. Signature: unsigned — Not signed/);
  // no decision recorded: nothing to attribute
  assert.equal(approvalTitle({ state: "unapproved", at: "", by: "", via: "" }), "Approval: unapproved — No review recorded");
  assert.equal(approvalTitle("changed"), "Approval: changed — Reads differently than when it was approved");
});

// [WEB-86] The search key takes the states; the URL and a saved view keep the facet.
test("approval is a search key, a link parameter and part of a saved view", () => {
  const choices = { approval: APPROVALS, state: ["none"] };
  assert.deepEqual(parseQuery("approval:Changed approval:unapproved text", choices), { picked: [["approval", "changed"], ["approval", "unapproved"]], rest: "text" });
  assert.deepEqual(parseQuery("approval:maybe", choices), { picked: [], rest: "approval:maybe" });
  assert.deepEqual(parseQuery("approval:Signed approval:commented", choices).picked, [["approval", "signed"], ["approval", "commented"]]);
  const route = { tab: "requirements", approval: writeValues(["changed", "rejected", "signed", "commented"]) };
  assert.deepEqual(readValues(parse(new URL(format(route), "http://localhost")).approval), ["changed", "rejected", "signed", "commented"]);
  assert.deepEqual(viewQuery({ approval: "changed", state: "all" }), { approval: "changed" });
});

// [WEB-88] A review's tooltip names who, how and the signature, and says when it was about earlier wording.
test("a review has a tone per decision and its tooltip flags earlier wording", () => {
  assert.deepEqual(["approve", "reject", "unapprove", "comment"].map((d) => reviewTone[d]), ["ok", "bad", "muted", "accent"]);
  assert.deepEqual(["approve", "unapprove"].map(reviewLabel), ["approve", "withdrew"]);
  const r = { decision: "comment", by: "Ada", via: "mcp", at: "2026-01-02T03:04:05Z", note: "why?", signature: "unsigned", signoff: { method: "mcp", client: { name: "claude-code" } }, current: true };
  assert.match(reviewTitle(r), /^Recorded by Ada via mcp \(claude-code\) at 2026-01-02T03:04:05Z\. Signature: unsigned — Not signed/);
  assert.doesNotMatch(reviewTitle(r), /earlier wording/);
  assert.match(reviewTitle({ ...r, current: false }), /\. It was about earlier wording$/);
});

// [WEB-86] A row answers to its state plus signed (verified or unverified) and commented; the comments facet is gone, and a saved view that still holds it (or `reviewed`) loads without it.
test("approval values are a set per row, and stale saved keys are ignored", () => {
  const rec = (state, signature) => ({ state, signature });
  assert.deepEqual(approvalValues({ state: "tested", approval: rec("approved", "verified"), comments: 2 }), ["approved", "signed", "commented"]);
  assert.deepEqual(approvalValues({ state: "tested", approval: "approved", approval_details: rec("approved", "verified") }), ["approved", "signed"]);
  assert.deepEqual(approvalValues({ state: "tested", approval: rec("rejected", "unverified") }), ["rejected", "signed"]);
  assert.deepEqual([rec("approved", "unsigned"), rec("approved", "invalid"), "changed"].map((approval) => approvalValues({ state: "none", approval })), [["approved"], ["approved"], ["changed"]]);
  assert.deepEqual([approvalValues({ state: "none", comments: 1 }), approvalValues({ state: "ref", approval: rec("approved", "verified"), comments: 1 })], [[null, "commented"], []]);
  assert.equal(parse(new URL("http://localhost/requirements?comments=1")).comments, undefined);
  assert.deepEqual(viewRoute({ state: "none", reviewed: "0", comments: "1" }), { state: "none", level: undefined, priority: undefined, effort: undefined, approval: undefined, q: undefined, changed: undefined });
});
