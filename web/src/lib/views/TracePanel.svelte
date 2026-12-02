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

  // the trace of the selected requirement; `float` is the card beside the Overlap page, outside a split
  let { float = false }: { float?: boolean } = $props();
  const route = $derived(nav.route);
  const trace = $derived(data.trace);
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
  $effect(() => { void data.gen; const t = data.trace?.data?.tests; if (t?.length) untrack(() => wantBlame(t)); });
</script>

{#if trace || !float}
  <aside class:float class:stale={trace && route.id && trace.data?.id?.toUpperCase() !== route.id.toUpperCase()}>
    {#if !trace || !route.id}
      <p class="muted empty">Loading requirement…</p>
    {:else}
    {@const sp = trace.data?.spec}
    <PaneHead title={trace.data.id} close={u(route.tab === "requirements" ? plainReq(route) : { ...route, id: undefined })}><RequirementBadges level={sp?.level} state={byId.get(trace.data.id)?.state} priority={sp?.priority} effort={sp?.effort} /></PaneHead>
    {@const dfiles = diffFiles(trace.data)}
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
    {:else}<p class="muted">Not in any spec: cited only in tests or code.</p>{/if}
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
