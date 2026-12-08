<script lang="ts">
  import { untrack } from "svelte";
  import PaneHead from "$lib/ui/PaneHead.svelte";
  import Markdown from "$lib/ui/Markdown.svelte";
  import Who from "$lib/ui/Who.svelte";
  import RequirementBadges from "$lib/requirements/RequirementBadges.svelte";
  import ViewSwitch from "$lib/layout/ViewSwitch.svelte";
  import DiffView from "$lib/views/DiffView.svelte";
  import ReqDiff from "$lib/views/ReqDiff.svelte";
  import { preview, setView } from "$lib/layout/layout.svelte";
  import { nav, u, doc, filter, plainReq } from "$lib/nav.svelte";
  import { data, blameKey, wantBlame } from "$lib/data.svelte";
  import { review } from "$lib/review";
  import { reviewTone, reviewLabel, reviewTitle } from "$lib/tone";
  import HelpPill from "$lib/ui/HelpPill.svelte";
  import { plain } from "$lib/store";

  // the trace of the selected requirement; `float` is the card beside the Overlap page, outside a split
  let { float = false }: { float?: boolean } = $props();
  const route = $derived(nav.route);
  const trace = $derived(data.trace);
  const current = $derived(route.id && trace?.data?.id?.toUpperCase() === route.id.toUpperCase());
  const byId = $derived(data.byId);
  const commits = $derived(data.commits);
  const blame = $derived(data.blame);
  const gen = $derived(data.gen);
  // (WEB-25) the preview of a changed item shows the diff when the remembered view is "diff", or (WEB-77) when the URL asks;
  // a pick drops what the URL asked for and is remembered
  const shown = $derived(route.diff ? "diff" : preview.view);
  const pick = (v: string) => { setView(v); if (route.diff) filter({ diff: undefined }); };
  const diffOn = (changed: boolean) => changed && shown === "diff";
  // the changed files behind a requirement: its spec file when the bullet was edited, and its tests and citing sources that changed
  const reqFiles = (t: any, kinds: string[] = []) => [...new Set<string>([...(kinds.includes("spec") && t.spec ? [t.spec.file] : []), ...(t.tests ?? []).map((x: any) => x.file), ...(t.source_cites ?? []).map((x: any) => x.file)].filter(Boolean))];
  // (WEB-77) what `changes` says about this requirement in the compared scope: its two sides, and the files noted for it
  const changed = $derived<any>(data.view?.requirements.find((r: any) => r.id === trace?.data?.id));
  const sides = $derived(!!(changed?.before || changed?.after));
  const diffFiles = (t: any) => {
    const inView = new Set((data.view?.files ?? []).map((f: any) => f.path));
    const all = new Set<string>([...reqFiles(t, changed?.changed), ...(changed?.notes ?? []).map((n: any) => n.file)]);
    // its spec is compared as a requirement, not as a file
    return [...all].filter((f) => inView.has(f) && !(sides && f === t.spec?.file));
  };
  const against = $derived(data.scope.commit ? `in commit ${data.scope.commit.slice(0, 7)}` : `against ${data.scope.ref || "HEAD"}`);
  // (WEB-84, WEB-88) approve, reject, withdraw a decision on, or comment on the open requirement; a wording differing from the approved one shows as a diff
  let busy = $state(false);
  let outcome = $state("");
  let note = $state("");
  async function act(decision: "approve" | "reject" | "unapprove" | "comment", sign = false) {
    if (!current || busy || !trace?.data?.digest) return;
    const selected = route.id;
    const { id, digest, spec, approved_text, reviews } = trace.data;
    const text = plain(spec?.text ?? approved_text ?? reviews?.findLast((r: any) => r.decision !== "comment")?.text ?? "");
    busy = true;
    const result = await review(id, decision, `${id}\n\n${text}`, digest, { sign, note: decision === "comment" ? note : "" });
    if (route.id === selected) {
      outcome = result;
      if (decision === "comment" && !result) note = "";
    }
    busy = false;
  }
  $effect(() => { void route.id; outcome = ""; note = ""; });
  $effect(() => { void data.gen; const t = data.trace?.data?.tests; if (t?.length) untrack(() => wantBlame(t)); });
</script>

{#if trace || !float}
  <aside class:float class:stale={trace && route.id && trace.data?.id?.toUpperCase() !== route.id.toUpperCase()}>
    {#if !trace || !current}
      <p class="muted empty">Loading requirement…</p>
    {:else}
    {@const sp = trace.data?.spec}
    {@const dfiles = diffFiles(trace.data)}
    <PaneHead title={trace.data.id} close={u(route.tab === "requirements" ? plainReq(route) : { ...route, id: undefined })}><RequirementBadges level={sp?.level} state={byId.get(trace.data.id)?.state} priority={sp?.priority} effort={sp?.effort} approval={trace.data.approval} comments={byId.get(trace.data.id)?.comments} /></PaneHead>
    {@const ap = trace.data.approval?.state}
    {#if trace.data.approved_text}<ReqDiff rows={[{ id: trace.data.id, before: { text: trace.data.approved_text }, after: sp && { text: sp.text } }]} link={false} />{/if}
    {#if trace.data.digest}
      {#if diffOn(sides || dfiles.length > 0) && (data.scope.staged || data.scope.commit)}
        <p><button type="button" onclick={() => pick("actual")}>Show actual wording to review</button></p>
      {:else}
        <p class="approve">
          {#if sp && ap !== "approved"}<button type="button" disabled={busy} onclick={() => act("approve")}>Approve</button>{/if}
          {#if sp && (ap !== "approved" || trace.data.approval?.signature !== "verified")}<button type="button" disabled={busy} onclick={() => act("approve", true)}>Approve and sign</button>{/if}
          {#if (sp || ap === "removed") && ap !== "rejected"}<button type="button" disabled={busy} onclick={() => act("reject")}>Reject</button>{/if}
          {#if ap === "approved" || ap === "changed" || ap === "rejected"}<button type="button" disabled={busy} onclick={() => act("unapprove")}>Withdraw decision</button>{/if}
          <span class="note-line" data-tone="bad" role="status">{outcome}</span>
        </p>
        <p class="approve"><textarea rows="2" aria-label="Comment" placeholder="Comment, question or proposed change…" bind:value={note} disabled={busy}></textarea> <button type="button" disabled={busy || !note.trim()} onclick={() => act("comment")}>Comment</button></p>
      {/if}
    {/if}
    {#if trace.data.reviews?.length}
      <h3 class="preview-section">Reviews ({trace.data.reviews.length})</h3>
      <ul class="refs">{#each [...trace.data.reviews].reverse() as r}<li><HelpPill label={reviewLabel(r.decision)} title={reviewTitle(r)} tone={reviewTone[r.decision]} /> {r.by} <span class="muted">via {r.via} · {r.at.slice(0, 10)} · {r.signature}{r.current ? "" : " · earlier wording"}</span>{#if r.note}<br />{r.note}{/if}</li>{/each}</ul>
    {/if}
    {#if sides || dfiles.length}<p><ViewSwitch n={dfiles.length} value={shown} onpick={pick} /></p>{/if}
    {#if diffOn(sides || dfiles.length > 0)}
      {#if sides}<ReqDiff rows={[changed]} link={false} />{:else}<p class="muted">No change to its spec text.</p>{/if}
      {#if dfiles.length}<DiffView paths={dfiles} {gen} scope={data.scope} href={(p) => u({ tab: "code", path: p })} />{/if}
      <p class="muted note">What changed {against} in this requirement and in the files noted for it. Evidence of edits, not that it is done.</p>
    {:else}
    {#if sp}
      <p class="muted mono nowrap"><a href={u(doc(sp.file, trace.data.id))}>{sp.file}:{sp.line}</a></p>
      <Who commit={commits[trace.data.id]} note />
      <Markdown source={sp.text} />
    {:else}<p class="muted">{trace.data.reviews?.length ? "No longer in the specs." : "Not in any spec: cited only in tests or code."}</p>{/if}
    {#if trace.data.tests?.length}
      <h3 class="preview-section">Tests ({trace.data.tests.length})</h3>
      <ul class="refs">{#each trace.data.tests as t}<li><a class="mono nowrap" href={u({ tab: "code", path: t.file, line: t.line })}>{t.file}:{t.line}</a> {t.text} <Who commit={blame[blameKey(t.file, t.line)]} /></li>{/each}</ul>
    {/if}
    {#if trace.data.source_cites?.length}
      <h3 class="preview-section">Code citations ({trace.data.source_cites.length})</h3>
      <ul class="refs">{#each trace.data.source_cites as c}<li><a class="mono nowrap" href={u({ tab: "code", path: c.file, line: c.line })}>{c.file}:{c.line}</a> <code>{c.decl}</code></li>{/each}</ul>
    {/if}
    {#if trace.data.related?.length}
      <h3 class="preview-section">Related code ({trace.data.related_total})</h3>
      <ul class="refs">{#each trace.data.related as r}<li><a class="mono nowrap" href={u({ tab: "code", path: r.file, line: r.line })}>{r.file}:{r.line}</a> <span class="muted">{r.types.join(", ")}{r.cites ? " · cites it" : ""}</span></li>{/each}</ul>
    {/if}
    <details class="plain"><summary class="muted">plain text</summary><pre>{trace.text}</pre></details>
    <p class="muted note">Evidence, not truth.</p>
    {/if}
    {/if}
  </aside>
{/if}

<style>
  .approve { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .approve [role="status"] { margin: 0; color: var(--tone); }
  .approve textarea { flex: 1 1 16em; font: inherit; }
</style>
