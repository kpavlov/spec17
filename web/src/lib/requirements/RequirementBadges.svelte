<script lang="ts">
  import LevelPill from "./LevelPill.svelte";
  import StatePill from "./StatePill.svelte";
  import ApprovalPill from "./ApprovalPill.svelte";
  import HelpPill from "$lib/ui/HelpPill.svelte";
  import { priorityTone, effortTone, type ApprovalRecord } from "$lib/tone";

  // level and evidence state of one requirement (a reference document has no approval state); the same pair on every page that shows it
  let { level, state: evidence, priority, effort, approval, comments = 0, deleted = false }: { level?: string; state?: string; priority?: string | null; effort?: string | null; approval?: ApprovalRecord | string; comments?: number; deleted?: boolean } = $props();
</script>

<div class="metadata" role="group" aria-label="Requirement metadata">
  {#if level}<LevelPill {level} />{/if}
  {#if evidence}<StatePill state={evidence} {deleted} />{/if}
  {#if approval && evidence !== "ref"}<ApprovalPill {approval} />{/if}
  {#if comments}<HelpPill label={`${comments} ${comments === 1 ? "comment" : "comments"}`} title="Comments on this requirement: its history is in the preview" tone="accent" />{/if}
  {#if priority}<HelpPill label={priority} title={`Priority: ${priority} — detected hint`} tone={priorityTone(priority)} />{/if}
  {#if effort}<HelpPill label={effort} title={`Effort: ${effort} — detected hint`} tone={effortTone(effort)} />{/if}
</div>

<style>
  .metadata { display: inline-flex; flex-wrap: wrap; gap: 4px; vertical-align: middle; --badge-padding: 1px 6px; }
</style>
