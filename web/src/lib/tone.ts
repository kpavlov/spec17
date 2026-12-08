// One vocabulary for "how it stands": a tone is set with data-tone="…" on any element (app.css turns it into --tone), so pills, dots, badges,
// row edges and sections all colour the same way.
export type Tone = "info" | "plum" | "blue" | "celery" | "cyan" | "teal" | "orange" | "red" | "indigo" | "brown" | "ok" | "warn" | "bad" | "accent" | "muted";

export const requirementLevelTone: Record<string, Tone> = { MUST: "plum", SHALL: "plum", SHOULD: "blue", MAY: "celery" };
// (WEB-57) metadata colors are hints, not evidence states
// P0 hottest, then by number; anything else (a custom pattern's value) stays muted
export const priorityTone = (priority: string): Tone => {
  const n = /^P(\d+)$/i.exec(priority)?.[1];
  return n === undefined ? "muted" : (["red", "orange", "blue"] as Tone[])[+n] ?? "indigo";
};
export const effortTone = (effort: string): Tone => ({ XXXS: "cyan", XXS: "cyan", XS: "cyan", S: "teal", M: "blue", L: "orange", XL: "red", XXL: "red", XXXL: "red" })[effort.toUpperCase()] as Tone ?? "muted";

// what the scanner saw per requirement state; (WEB-64) each has its own colour and its own icon shape
export const stateTone: Record<string, Tone> = { tested: "cyan", "src-only": "orange", none: "red", manual: "teal", later: "indigo", ref: "brown", unknown: "muted", deleted: "red" };
// a flask, not a check mark, for a tagged test: the scanner does not know that it passes
export const stateIcon = { tested: "tests", "src-only": "code", none: "alert", manual: "person", later: "clock", ref: "book", unknown: "question", deleted: "trash" } as const;
// a check mark in the spec is the author's claim; the verdict says what the scanner found behind it. Text before " — " is the accessible name
const VERDICTS: Record<string, string> = {
  "NO-TEST": "Marked done, no tagged test — the spec line has a check mark, but no test carries its [ID] tag (NO-TEST)",
  "NO-LINK": "Marked done, tests not linked to code — the CodeGraph index shows no link from its tagged tests to application code (NO-LINK)",
  ok: "Marked done, tests linked to code — the CodeGraph index links its tagged tests to application code; run the suite to know they pass",
  unchecked: "Marked done, links not checked — it has a tagged test; without a usable CodeGraph index, test-to-code links are not checked",
};
export const verdictMark = (verdict: string) => {
  const unproven = verdict === "NO-TEST" || verdict === "NO-LINK";
  return { title: VERDICTS[verdict] ?? `Marked done — ${verdict}`, icon: unproven ? "check-alert" : "check", tone: unproven ? "orange" : verdict === "ok" ? "celery" : "muted" } as const;
};
// the row edge shows only the states that carry a verdict
export const edgeTone = (state: string): Tone | undefined => (["orange", "red"].includes(stateTone[state]) ? stateTone[state] : undefined);
// setup and doctor statuses
export const levelTone = (level: string): Tone => (level === "ok" || level === "warn" || level === "info" ? level : "bad");
// what happened to a file: read like a diff (added green, deleted red); the requirement pages keep red and amber for the requirement state
export const changeTone = (change: string): Tone => ({ added: "ok", deleted: "bad", renamed: "blue" } as Record<string, Tone>)[change] ?? "accent";

// shown wherever a requirement state appears: filters, badges, tooltips (what the scanner saw, not that anything passes)
export const stateLabel = (state: string) => (state === "tested" ? "tagged test" : state);
export const STATE_HINT: Record<string, string> = {
  all: "Every requirement",
  none: "No test tag and no source citation",
  "src-only": "Cited in source, no test tag",
  tested: "A test carries its [ID] tag (run the suite to know it passes)",
  manual: "Checked by a person",
  later: "Marked later or deferred",
  ref: "Reference document, never due",
};

// (WEB-83) a human review of the wording: a record in .spec17/reviews, a claim and not proof. approved is green, a change awaiting a review amber, rejected red
// signed and commented are not states: a row has its state plus these when they hold (the server's `approval` filter)
export const APPROVALS = ["approved", "changed", "rejected", "unapproved", "removed", "signed", "commented"];
export const approvalTone: Record<string, Tone> = { approved: "ok", changed: "warn", rejected: "bad", unapproved: "muted", removed: "muted", signed: "ok", commented: "accent" };
export const approvalIcon = { approved: "check-circle", changed: "rescan", rejected: "x-circle", removed: "trash" } as const;
export const APPROVAL_HINT: Record<string, string> = {
  approved: "Approved as it reads now",
  changed: "Reads differently than when it was approved",
  rejected: "The wording was rejected",
  unapproved: "No review recorded",
  removed: "Approved, then removed from the specs",
  signed: "The deciding record is signed (verified or not: the signature is in its tooltip)",
  commented: "Has comments",
};
// Status rows carry the record in approval, Changes rows carry it in approval_details.
export type ApprovalRecord = { state: string; at?: string; by?: string; via?: string; signature?: string; signer?: string; signoff?: { method?: string; client?: { name?: string; version?: string } } };
// (WEB-83) what a record's signature says: only `verified` is evidence of who decided, the rest are claims
export const SIGNATURE_HINT: Record<string, string> = {
  verified: "Signed by a key that git's gpg.ssh.allowedSignersFile trusts",
  unverified: "Signed, but there is no trusted signers file (or ssh-keygen) to check it with",
  unsigned: "Not signed: a claim anyone who can write the repo could make",
  invalid: "The signature does not check out: the record was edited, or its key is not trusted",
};
export const approvalState = (a?: ApprovalRecord | string): string | undefined => (typeof a === "string" ? a : a?.state);
// (WEB-86) the values a row answers to in the Approval facet: its state, plus signed (verified or unverified) and commented; a reference has none
export const approvalValues = (r: { state?: string; approval?: ApprovalRecord | string; approval_details?: ApprovalRecord; comments?: number }): (string | null)[] => {
  if (r.state === "ref") return []; // a reference is never due a review: not even "Not set"
  const approval = r.approval_details ?? r.approval;
  const signature = typeof approval === "object" ? approval.signature : undefined;
  return [approvalState(approval) ?? null, ...(signature === "verified" || signature === "unverified" ? ["signed"] : []), ...(r.comments ? ["commented"] : [])];
};
// the tooltip: the decision and who recorded it, as the record claims (`via mcp (claude-code 2.1)`) and its signature
type Recorded = Pick<ApprovalRecord, "by" | "via" | "at" | "signature" | "signer" | "signoff">;
const recordedBy = (a: Recorded) => `Recorded by ${a.by} via ${a.signoff?.method || a.via}${a.signoff?.client?.name ? ` (${a.signoff.client.name}${a.signoff.client.version ? " " + a.signoff.client.version : ""})` : ""} at ${a.at}`;
const signedAs = (a: Recorded) => (a.signature ? `Signature: ${a.signature}${a.signer ? ` as ${a.signer}` : ""} — ${SIGNATURE_HINT[a.signature] ?? ""}` : "");
export const approvalTitle = (a: ApprovalRecord | string): string => {
  const state = approvalState(a)!, hint = APPROVAL_HINT[state];
  const by = typeof a === "string" || !a.by ? "" : `. ${recordedBy(a)}`;
  const sig = typeof a === "string" ? "" : a.signature ? `. ${signedAs(a)}` : "";
  return `Approval: ${state}${hint ? " — " + hint : ""}${by}${sig}`;
};
// (WEB-88) one entry of a requirement's review history (`trace.reviews`): approve, reject and unapprove (a withdrawal) pin wording, a comment decides nothing
export type ReviewRecord = Recorded & { decision: string; note: string; current: boolean };
export const reviewTone: Record<string, Tone> = { approve: "ok", reject: "bad", unapprove: "muted", comment: "accent" };
// the record keeps `unapprove`; the history says what it did
export const reviewLabel = (decision: string): string => (decision === "unapprove" ? "withdrew" : decision);
export const reviewTitle = (r: ReviewRecord): string => `${recordedBy(r)}. ${signedAs(r)}${r.current ? "" : ". It was about earlier wording"}`;
