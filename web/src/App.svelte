<script lang="ts">
  import { untrack } from "svelte";
  import { call, embedded, onToolInput, read, watch } from "$lib/transport";
  import { parse } from "$lib/router";
  import { nav, navigate, plainReq, DOCS as docs } from "$lib/nav.svelte";
  import { data, load, loadCount, ALL_ROWS } from "$lib/data.svelte";
  import { setupState, loadSetup } from "$lib/setup.svelte";
  import { filters, states, facets, facetShortcuts, clearReqFilters, selected, options, actionable, openFilterMenu } from "$lib/requirements/filterState.svelte";
  import { writeValues } from "$lib/requirements/filters";
  import { stored, save } from "$lib/store";
  import { db, deleteDb } from "$lib/db.svelte";
  import { storeViews } from "$lib/requirements/viewStore.svelte";
  import Header from "$lib/layout/Header.svelte";
  import Sidebar from "$lib/layout/Sidebar.svelte";
  import Palette, { togglePalette } from "$lib/layout/Palette.svelte";
  import Settings from "./views/Settings.svelte";
  import Dashboard from "./views/Dashboard.svelte";
  import Documents from "./views/Documents.svelte";
  import Requirements from "./views/Requirements.svelte";
  import Code from "./views/Code.svelte";
  import Modules from "./views/Modules.svelte";
  import Tests from "./views/Tests.svelte";
  import Changes from "./views/Changes.svelte";
  import Overlap from "./views/Overlap.svelte";
  import Uncovered from "./views/Uncovered.svelte";

  const route = $derived(nav.route);
  const inDocs = $derived(nav.inDocs);

  // MCP Apps host: the `dashboard` tool's `view` ("requirements/DOC-25?state=none") picks the page
  onToolInput((a) => typeof a.view === "string" && navigate(parse(new URL(a.view.replace(/^\/?/, "/"), location.href))));

  $effect(() => {
    const onpop = () => nav.popped();
    // same-origin links navigate in place; modified clicks keep the browser's own behaviour (new tab, download)
    const onclick = (e: MouseEvent) => {
      const a = (e.target as HTMLElement).closest<HTMLAnchorElement>("a[href^='/']");
      if (!a || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || (a.target && a.target !== "_self")) return;
      e.preventDefault();
      navigate(nav.route.view === "docs" && a.dataset.id ? { ...nav.route, id: a.dataset.id } : parse(new URL(a.href)));
    };
    window.addEventListener("popstate", onpop);
    document.addEventListener("click", onclick);
    return () => { window.removeEventListener("popstate", onpop); document.removeEventListener("click", onclick); };
  });

  $effect(() => {
    document.title = ["spec17", route.tab, route.id ?? route.file ?? route.path].filter(Boolean).join(" · ");
  });

  // setup banner: hidden per browser until its message changes
  let dismissed = $state(stored("spec17.banner"));
  const dismiss = (m: string) => { dismissed = m; save("spec17.banner", m); };
  const setup = $derived(setupState.setup);

  // (WEB-72) offered only: nothing is deleted before the user agrees
  let resetNote = $state("");
  async function resetStorage() {
    if (!confirm("Reset spec17's browser storage for this address?\n\nThis deletes the collapsed groups and saved views of every repository opened here. The saved views this tab holds are stored again. Your files are not touched.")) return;
    try {
      await deleteDb(() => (resetNote = "Close the other spec17 tabs to finish the reset."));
      storeViews();
      resetNote = "";
    } catch (e: any) { resetNote = `The reset failed (${e?.message ?? e}). Clear this site's data in the browser instead.`; }
  }
  let rail = $state(false);

  // keyboard: `/` focuses the filter (opening the requirements list first), filter shortcuts, Esc closes the trace panel (↑/↓ on the lists: DataTable)
  $effect(() => {
    const onkey = (e: KeyboardEvent) => {
      const route = nav.route;
      const onReqs = route.tab === "requirements" || route.tab === "changes";
      const t = e.target as HTMLElement;
      // (WEB-69) before anything else: it works from a text field too
      if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") { e.preventDefault(); togglePalette(); return; }
      // the open palette is modal: it has every other key, Escape included
      if (document.querySelector("dialog[open]")) return;
      // an open popover (the filter menu, a tooltip) takes Escape; nothing behind it closes
      if (e.key === "Escape" && document.querySelector(":popover-open")) return;
      if (t.closest("input, select, textarea, .gutter, .seg") || e.metaKey || e.ctrlKey || e.altKey) { if (e.key === "Escape") (t as HTMLElement).blur(); return; }
      if (e.key === "/") {
        e.preventDefault();
        if (nav.inDocs || !onReqs) navigate({ tab: "requirements" });
        queueMicrotask(() => document.querySelector<HTMLInputElement>("input[name=filter]")?.focus());
      } else if (onReqs && e.key.toLowerCase() === "f" && filters.hasFilters) {
        e.preventDefault(); openFilterMenu();
      } else if (onReqs && document.querySelector(".req-toolbar .filter-toggle") && /^[0-7slpeacm]$/i.test(e.key)) {
        const k = e.key.toLowerCase();
        const field = facets.find((key) => facetShortcuts[key].toLowerCase() === k);
        if (k === "0") navigate({ ...route, ...clearReqFilters });
        else if (field) {
          const choices = options(field);
          if (!actionable(field, choices)) return;
          const values = selected(field);
          const index = values.length ? choices.findIndex((choice) => choice.key === JSON.stringify(values[0])) : 0;
          const next = choices[(index + (e.shiftKey ? -1 : 1) + choices.length) % choices.length];
          navigate({ ...route, [field]: next.key ? writeValues([JSON.parse(next.key)]) : undefined });
        }
        else if (filters.stateKeys.includes(states[+k - 1])) navigate({ ...route, state: states[+k - 1] === "all" ? undefined : states[+k - 1] });
      } else if (e.key === "Escape" && route.id && (route.tab === "requirements" || route.tab === "overlap")) navigate(route.tab === "requirements" ? plainReq(route) : { ...route, id: undefined });
      else if (e.key === "Escape" && route.path && route.tab === "tests") navigate({ ...route, path: undefined, line: undefined });
    };
    document.addEventListener("keydown", onkey);
    return () => document.removeEventListener("keydown", onkey);
  });

  // each view loads what its URL names
  let traceReq = 0;
  $effect(() => {
    const id = route.id, n = ++traceReq;
    void data.rows; // a refresh replaces the rows and must reload the open trace
    if (!id || inDocs) { data.trace = null; return; }
    const started = loadCount(); // a failure from before a newer load says nothing about it
    // the previous trace stays (dimmed) until the new one lands, so the preview pane never collapses and reopens
    call("trace", { id }).then((r) => { if (n !== traceReq) return; data.trace = r; document.querySelector(".split .preview")?.scrollTo(0, 0); }).catch((e) => { if (n !== traceReq || started !== loadCount()) return; data.trace = null; data.error = e.message; });
  });

  // (WEB-89) the spec list, the open document and the open source are asked again after every load; the old content stays until the answer lands
  let listReq = 0;
  $effect(() => {
    if (!inDocs) return;
    void data.gen;
    const n = ++listReq, started = loadCount();
    call("file").then((r) => { if (n === listReq) data.specFiles = r.data.files; }).catch((e) => { if (n === listReq && started === loadCount()) data.error = e.message; });
  });

  // each selection takes a token (also when the file is already loaded), so a slower earlier response cannot replace it
  let docReq = 0;
  const listed = $derived(data.specFiles !== null);
  $effect(() => {
    if (!inDocs || !listed) return;
    void data.gen;
    const f = data.docFile, n = ++docReq, started = loadCount();
    if (!f) { data.specLoaded = data.specMd = ""; return; }
    call("file", { name: f }).then((r) => {
      if (n !== docReq) return;
      const opened = f !== data.specLoaded;
      data.specLoaded = f;
      data.specMd = r.data.markdown;
      if (opened) document.querySelector(".doc")?.scrollTo(0, 0);
    }).catch((e) => { if (n !== docReq) return; data.specLoaded = data.specMd = ""; if (started === loadCount()) data.error = e.message; });
  });

  let srcReq = 0;
  // derived: a new route with the same path (a line click) must not ask for the file again
  const srcPath = $derived(route.tab === "code" || route.tab === "tests" ? route.path : undefined);
  // a failed request is asked again on a line click; a loaded file is not
  let srcFailed = "";
  let srcRetry = $state(0);
  $effect(() => {
    const path = srcPath, n = ++srcReq, started = loadCount();
    srcFailed = "";
    void data.gen;
    void srcRetry;
    // an unchanged file is not assigned, so a reload does not highlight it again
    if (path) call("source", { path }).then((r) => { if (n !== srcReq) return; if (data.code?.path !== r.data.path || data.code?.text !== r.data.text) data.code = r.data; }).catch((e) => { if (n !== srcReq) return; srcFailed = path; data.code = null; if (started === loadCount()) data.error = e.message; });
  });
  $effect(() => {
    void route.line;
    if (srcFailed && srcFailed === srcPath) untrack(() => srcRetry++);
  });

  // fetched once per load generation, when its tab is open
  const fetched: Record<string, number> = {};
  const fetchOnce = (key: string, get: () => Promise<void>) => {
    if (fetched[key] === data.gen) return;
    fetched[key] = data.gen;
    get().catch((e) => { fetched[key] = -1; data.error = e.message; });
  };
  $effect(() => {
    if (route.tab === "overlap") fetchOnce("overlap", () => call("overlap").then((r) => void (data.overlap = r.data.rows)));
    if (route.tab === "tests" || route.tab === "requirements" || route.tab === "changes" || (route.tab === "modules" && route.module)) fetchOnce("tests", () => read("spec17://tests").then((r) => void (data.tests = r)));
    if (route.tab === "uncovered") fetchOnce("uncovered", () => call("uncovered").then((r) => void (data.uncovered = r.data)));
  });

  // a slower answer for an earlier scope (or load) must not replace a newer one
  let changesReq = 0;
  // (WEB-77) a requirement opened from the Changes page keeps the scope compared there
  const wantsScope = $derived(route.tab === "changes" || (route.tab === "requirements" && !data.defaultScope));
  $effect(() => {
    if (!wantsScope) return;
    void data.gen;
    const scope = data.scope, n = ++changesReq;
    if (route.tab === "changes") call("history", { ignore_whitespace: scope.ignore_whitespace, show_ignored: scope.show_ignored, show_all: scope.show_all }).then((r) => { if (n === changesReq) data.history = r.data; }).catch(() => { if (n === changesReq) data.history = null; });
    if (data.defaultScope) return;
    call("changes", scope).then((r) => { if (n === changesReq) data.custom = r.data; }).catch(() => { if (n === changesReq) data.custom = null; });
  });

  // scroll to what the URL points at once it is rendered (the lists scroll their own selection: DataTable); (WEB-89) once per target, so a refresh of the content leaves the reader where they are
  let scrolled = "";
  $effect(() => {
    void [data.specMd, data.code, data.report, route.id, route.line];
    queueMicrotask(() => {
      const { tab, id, line } = nav.route;
      const target = tab === "code" ? (line ? `L${line}:${data.code?.path}` : "") : nav.inDocs && id ? `${id}:${data.specLoaded}` : "";
      const el = tab === "code" ? document.getElementById(`L${line}`) : target ? document.querySelector(`article a[data-id="${CSS.escape(id!)}"]`) : null;
      if (!target) scrolled = "";
      if (!el || target === scrolled) return;
      scrolled = target;
      el.scrollIntoView({ block: "center" });
    });
  });

  // (WEB-27) the first run lands on Setup: nothing to scan and nothing installed, or a failed check; never inside a host that picks the view
  Promise.allSettled([load(), loadSetup()]).then(() => {
    const first = data.report && data.report.requirements + data.report.refs === 0 && setupState.setup?.suggestions.length;
    if (!embedded && nav.route.tab === "dashboard" && (first || setupState.checks.some((k) => k.level === "fail"))) navigate({ tab: "settings" }, true);
  });
  // the server pushes `resources/updated` when the repo changes; one notification per subscribed resource arrives for one change
  let reloadTimer: ReturnType<typeof setTimeout> | undefined;
  // throttled: the first push reloads at once, a burst after it collapses into one trailing reload at most every 2 s
  let lastLoad = 0;
  let pushing = false; // the push stream is open; not `data.up`, which a load or a poll also sets
  $effect(() => watch(["spec17://report", "spec17://status", "spec17://changes"], () => {
    clearTimeout(reloadTimer);
    reloadTimer = setTimeout(() => { lastLoad = Date.now(); load().catch(() => {}); }, Math.max(0, lastLoad + 2000 - Date.now()));
  }, (s) => (data.up = pushing = s)));
  // fallback when no push arrives (embedded host, a dropped stream, a proxy that buffers): every 30 s, reload only if something changed
  $effect(() => {
    const t = setInterval(async () => {
      if (document.hidden) return;
      try {
        // (WEB-82) with push, the report alone is a cheap check for what push misses; without it, an edit of a requirement's
        // text or of a diff must show too, so compare the rows and the changes
        const full = !pushing;
        const [r, s, c] = await Promise.all([call("report", { limit: 1000 }), full ? call("status", ALL_ROWS) : null, full ? call("changes").then((x) => x.data, () => null) : null]);
        const seen = untrack(() => JSON.stringify(full ? [data.report, data.rows, data.changes ?? null] : [data.report]));
        if (JSON.stringify(full ? [r.data, s!.data.rows, c] : [r.data]) !== seen) await load();
        data.up = true;
      } catch { data.up = false; /* the next tick retries */ }
    }, 30_000);
    return () => clearInterval(t);
  });
</script>

<Header />
<Palette />

<div class="shell" class:rail>
<Sidebar bind:collapsed={rail} />
<div class="content">
{#if data.error}<p class="error">{data.error}</p>{/if}
{#if setup && setup.suggestions.length && route.tab !== "settings" && dismissed !== setup.suggestions[0]}
  <p class="banner">
    <span>spec17 is not fully set up for this repo: {setup.suggestions[0]}</span>
    <span class="grow"></span>
    <a class="tab" href="/settings">Open Settings</a>
    <button aria-label="dismiss" title="Hide until the message changes" onclick={() => dismiss(setup!.suggestions[0])}>✕</button>
  </p>
{/if}

{#if db.broken}
  <p class="banner" role="alert">
    <span>{resetNote || `The browser storage for collapsed groups and saved views cannot be used (${db.broken}), so changes to them may not be kept. Resetting it deletes what it holds.`}</span>
    <span class="grow"></span>
    <button onclick={resetStorage}>Reset storage…</button>
  </p>
{/if}

<main>
  {#if route.tab === "settings"}
    <Settings />
  {:else if !data.report}
    {#if data.error}<p class="muted">The scan failed (see above). <a href="/settings">Settings</a> shows what is missing.</p>{:else}<p class="muted">Scanning…</p>{/if}
  {:else if route.tab === "dashboard"}
    <Dashboard />
  {:else if inDocs}
    <Documents />
  {:else if route.tab === "requirements"}
    <Requirements />
  {:else if route.tab === "code"}
    <Code />
  {:else if route.tab === "modules"}
    <Modules />
  {:else if route.tab === "tests"}
    <Tests />
  {:else if route.tab === "changes"}
    <Changes />
  {:else if route.tab === "overlap"}
    <Overlap />
  {:else if route.tab === "uncovered"}
    <Uncovered />
  {/if}
</main>

<footer class="muted">
  Evidence, not truth: tags and citations do not prove a requirement is implemented or its test passes.
  <div>Copyright &copy; 2026 Konstantin Pavlov, <a href="https://itstaff.ee">Staff OÜ</a>. All rights reserved. · <a href={docs} target="_blank" rel="noopener noreferrer">Documentation</a> · <a href="https://github.com/kpavlov/spec17/issues" target="_blank" rel="noopener noreferrer">Feedback</a></div>
</footer>
</div>
</div>

<style>
  .shell { display: grid; grid-template-columns: 12.5rem minmax(0, 1fr); min-height: calc(100dvh - var(--header-h)); }
  .shell.rail { grid-template-columns: 3.5rem minmax(0, 1fr); }
  /* the footer sits at the bottom of a short page and below a long one */
  .content { min-width: 0; display: flex; flex-direction: column; }
  .content > main { flex: 1; }
  main { padding: var(--gutter); max-width: 100%; overflow-x: clip; }
  footer { padding: 14px 16px; text-align: center; font-size: var(--text-meta); line-height: var(--leading-tight); color: var(--muted); }
  footer a { color: inherit; }
  .error { margin: 12px var(--gutter); padding: 10px 14px; border: 1px solid var(--bad); background: color-mix(in srgb, var(--bad) 10%, var(--card)); color: var(--bad); border-radius: var(--radius); }
  .banner { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin: 0; padding: 8px var(--gutter); background: color-mix(in srgb, var(--warn) 13%, var(--bg)); border-bottom: 1px solid color-mix(in srgb, var(--warn) 35%, var(--line)); font-size: var(--text-sm); }
  @media (max-width: 48rem) { .shell, .shell.rail { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; } }
</style>
