<script lang="ts">
  import Pill from "$lib/ui/Pill.svelte";
  import RequirementBadges from "$lib/requirements/RequirementBadges.svelte";
  import { changeTone } from "$lib/tone";
  import { wordDiff } from "$lib/wordDiff";
  import { u, changedReq } from "$lib/nav.svelte";

  // (WEB-76) each requirement as it was and as it is (`before`/`after` of `changes`), field by field; only what differs, and the text
  // `link` off where the pane already names the requirement
  let { rows, link = true }: { rows: any[]; link?: boolean } = $props();
  const FIELDS = [["level", "level"], ["priority", "priority"], ["effort", "effort"], ["mark", "mark"], ["done", "check mark"], ["file", "file"]] as const;
  const BADGE = ["level", "priority", "effort"];
  const show = (v: unknown) => (v === true ? "checked" : v ? String(v) : "");
  const kind = (r: any) => (!r.before ? "added" : !r.after ? "removed" : "edited");
  // an added or removed requirement lists every field it has; the file is context there, not a change
  const changed = (r: any) => FIELDS.filter(([f]) => show(r.before?.[f]) !== show(r.after?.[f]) && (f !== "file" || (r.before && r.after)));
</script>

{#snippet value(field: string, v: unknown)}
  {#if !show(v)}<span class="muted">none</span>
  {:else if BADGE.includes(field)}<RequirementBadges {...{ [field]: v }} />
  {:else}{show(v)}{/if}
{/snippet}

{#each rows as r (r.id)}
  <article id="reqdiff-{r.id}">
    <h4 class="mono">{#if link}{#if r.after}<a href={u(changedReq(r.id))}>{r.id}</a>{:else}{r.id}{/if} {/if}<Pill tone={changeTone(kind(r) === "removed" ? "deleted" : kind(r))}>{kind(r)}</Pill></h4>
    <dl>
      {#each changed(r) as [field, label]}
        <dt class="muted">{label}</dt>
        <dd>{#if r.before}<del>{@render value(field, r.before[field])}</del>{/if}{#if r.before && r.after}{" → "}{/if}{#if r.after}<ins>{@render value(field, r.after[field])}</ins>{/if}</dd>
      {/each}
      <dt class="muted">text</dt>
      <dd class="text">{#each wordDiff(r.before?.text ?? "", r.after?.text ?? "") as p}{#if p.k}<svelte:element this={p.k}>{p.t}</svelte:element>{:else}{p.t}{/if}{/each}</dd>
    </dl>
  </article>
{/each}

<style>
  article { scroll-margin-top: var(--header-h); border: 1px solid var(--line); border-radius: var(--radius); background: var(--card); padding: 8px 12px; margin: 8px 0; }
  h4 { margin: 0 0 6px; }
  dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 12px; margin: 0; }
  dd { margin: 0; }
  .text { overflow-wrap: anywhere; line-height: 1.55; max-width: var(--measure); }
  ins { text-decoration: none; background: var(--diff-add); }
  del { background: var(--diff-del); }
  /* (WEB-80) forced colors drop the tint, so only there added words are underlined */
  @media (forced-colors: active) { ins { text-decoration: underline; } }
</style>
