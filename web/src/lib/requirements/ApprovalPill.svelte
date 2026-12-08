<script lang="ts">
  import HelpPill from "$lib/ui/HelpPill.svelte";
  import { approvalIcon, approvalTone, approvalTitle, approvalState, type ApprovalRecord } from "$lib/tone";

  // the one approval pill (approved, changed, …): same look and tooltip on every page; unapproved is no decision, so no pill
  let { approval }: { approval: ApprovalRecord | string } = $props();
  const state = $derived(approvalState(approval)!);
  const icon = $derived(approvalIcon[state as keyof typeof approvalIcon]);
  const verified = $derived(typeof approval !== "string" && approval.signature === "verified");
</script>

{#if icon}<HelpPill label={state} {icon} mark={verified ? "✓" : undefined} title={approvalTitle(approval)} tone={approvalTone[state]} />{/if}
