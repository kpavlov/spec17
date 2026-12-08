// (WEB-84, WEB-88) record a review through the `review` tool, then reload; the one place the dashboard writes reviews
import { call } from "$lib/transport";
import { load } from "$lib/data.svelte";

// `what` is the question's subject, shown in the confirmation (a comment is not confirmed: the person typed it). Returns what the user must read ("" when done or declined).
export async function review(id: string, decision: "approve" | "reject" | "unapprove" | "comment", what: string, expectedDigest: string, { sign = false, note = "" } = {}): Promise<string> {
  const how = sign ? "signed with your git signing key (it may ask for a passphrase or a touch)" : `unsigned. To sign it, ${decision === "approve" ? 'use "Approve and sign", or ' : ""}run \`spec17 ${decision} --sign ID\` in a terminal`;
  if (decision !== "comment" && !confirm(`${{ approve: "Approve", reject: "Reject", unapprove: "Withdraw the decision on" }[decision]} ${what}?\n\nThis records one review in .spec17/reviews, ${how}.`)) return "";
  try {
    await call("review", { ids: [id], decision, expected_digest: expectedDigest, sign, note });
    await load();
    return "";
  } catch (e) {
    return String((e as Error).message ?? e);
  }
}
