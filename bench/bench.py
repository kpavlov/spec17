#!/usr/bin/env python3
"""Time spec17 on a generated repo, at several git revisions: a before/after baseline.

    python3 bench/bench.py                      # main vs HEAD
    python3 bench/bench.py e7d83fd HEAD .       # any revs; `.` is the working tree, uncommitted changes included
    python3 bench/bench.py --scale 4 --runs 20  # a bigger repo, more runs
    python3 bench/bench.py --json               # one JSON document on stdout (progress goes to stderr)

Each rev is built once (release, UI not built) into target/bench/bin and cached by commit; `.` is rebuilt every time.
The repo is generated deterministically into target/bench/repo-<scale>: bullets only, so every rev reads it the same way,
with non-ASCII spec text (the em dash of a normal bullet, Cyrillic, CJK). Each command is a full load (`Analysis::load`),
timed twice: without a CodeGraph index, and, if `codegraph` is on PATH, on a copy of the repo indexed by it
(target/bench/repo-<scale>-codegraph; indexing is not timed). Outputs are compared across revs: a speed-up must not change them.
Stdlib only.

`--sdd` instead times one build (the only rev given, default `.`) with `sdd_style` unset against each preset on the same
generated repo: only `spec17.json` differs. Workload `same` has no requirement line outside the preset's files, so both
settings must find the same IDs; `noise` adds look-alikes in designs, tasks, other spec folders and docs, which only the
unset setting reads. The IDs are checked before timing.
"""
import argparse, hashlib, json, os, shutil, statistics, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BENCH = ROOT / "target" / "bench"
COMMANDS = [["report"], ["status", "--all"], ["trace", "GEN-0001"]]


def generate(scale: int) -> Path:
    repo = BENCH / f"repo-{scale}"
    if (repo / ".done").exists():
        return repo
    shutil.rmtree(repo, ignore_errors=True)
    n_specs, per_spec, n_src, n_tests, n_docs = 40 * scale, 50, 400 * scale, 100 * scale, 100 * scale
    w = lambda rel, text: ((repo / rel).parent.mkdir(parents=True, exist_ok=True), (repo / rel).write_text(text, encoding="utf-8"))
    w("Cargo.toml", '[package]\nname = "gen"\nversion = "0.1.0"\nedition = "2021"\n')
    w("README.md", "# gen\n\nA generated repo for timing spec17.\n")
    ids = [f"GEN-{i:04d}" for i in range(1, n_specs * per_spec + 1)]
    for s in range(n_specs):
        lines = [f"# Spec {s}", "", "Требования — 要件 — exigences.", ""]
        for k in range(per_spec):
            i = s * per_spec + k
            level = ["MUST", "SHOULD", "MAY"][i % 3]
            mark = " (later)" if i % 17 == 0 else ""
            lines.append(f"- **{ids[i]}** {level} — handle case {i}: café, naïve, 日本語, see `cfg.{i}`{mark}.")
            if i % 5 == 0:
                lines.append(f"  The wrapped line of {ids[i]} cites {ids[(i + 1) % len(ids)]}.")
        w(f"specs/{s:03d}-area.md", "\n".join(lines) + "\n")
    for f in range(n_src):
        body = [f"//! Module {f} — generated."]
        for k in range(20):
            i = (f * 20 + k) % len(ids)
            body += [f"// ({ids[i]}) why this exists — ошибка обработана", f"pub fn f{f}_{k}(x: u32) -> u32 {{", "    let y = x + 1; // plain comment", "    y * 2", "}", ""]
        w(f"src/m{f:04d}.rs", "\n".join(body))
    for f in range(n_tests):
        body = [f"use gen::*;", ""]
        for k in range(10):
            i = (f * 10 + k) % len(ids)
            body += [f'#[doc = "[{ids[i]}]"]', "#[test]", f"fn t{f}_{k}() {{", f"    assert_eq!(f0_0({k}), {2 * (k + 1)});", "}", ""]
        w(f"tests/t{f:04d}.rs", "\n".join(body))
    for f in range(n_docs):
        w(f"docs/guide/{f:03d}.md", f"# Guide {f}\n\nProse that mentions {ids[f % len(ids)]} in passing — and [a link](../guide/{(f + 1) % n_docs:03d}.md).\n" * 20)
    (repo / ".done").write_text("")
    return repo


STYLES = ["kiro", "speckit", "openspec"]


def generate_sdd(scale: int, style: str, noise: bool) -> tuple[Path, list]:
    """One repo per style and workload: 40×scale features of 25 requirements, sources, tests and Markdown around them."""
    repo = BENCH / f"sdd-{style}-{'noise' if noise else 'same'}-{scale}"
    n_features, per_feature, n_src, n_tests, n_docs = 40 * scale, 25, 200 * scale, 50 * scale, 100 * scale
    ids = [f"GEN-{i:04d}" for i in range(1, n_features * per_feature + 1)]
    if (repo / ".done").exists():
        return repo, ids
    shutil.rmtree(repo, ignore_errors=True)
    w = lambda rel, text: ((repo / rel).parent.mkdir(parents=True, exist_ok=True), (repo / rel).write_text(text, encoding="utf-8"))
    w("Cargo.toml", '[package]\nname = "gen"\nversion = "0.1.0"\nedition = "2021"\n')
    fake = 0

    def prose(title):
        nonlocal fake
        text = f"# {title}\n\n" + "Prose about the design — trade-offs, sequence and data.\n\n" * 20
        if noise:
            for _ in range(5):
                fake += 1
                text += f"- **NOI-{fake:05d}** MUST — a plausible line that defines no requirement.\n"
        return text

    for f in range(n_features):
        mine = ids[f * per_feature:(f + 1) * per_feature]
        name = f"{f:03d}-feature"
        if style == "kiro":
            base, spec = f".kiro/specs/{name}", "requirements.md"
            body = "".join(f"### {i}: Case {i}\n\nWHEN case {i} happens THE SYSTEM SHALL handle it.\n\n" for i in mine)
        elif style == "speckit":
            base, spec = f"specs/{name}", "spec.md"
            body = "## Requirements\n\n" + "".join(f"- **{i}**: System MUST handle case {i}.\n" for i in mine)
        else:
            base, spec = f"openspec/specs/{name}", "spec.md"
            body = "## Requirements\n\n" + "".join(f"### Requirement: {i} Case\nThe system SHALL handle case {i}.\n\n#### Scenario: it happens\n- **WHEN** it does\n- **THEN** it is handled\n\n" for i in mine)
        w(f"{base}/{spec}", f"# {name}\n\n{body}")
        side = f"openspec/changes/change-{name}" if style == "openspec" else base
        for doc in ["design.md", "tasks.md", "plan.md"]:
            w(f"{side}/{doc}", prose(f"{doc} of {name}"))
        if style == "openspec":
            w(f"openspec/changes/archive/2026-01-01-{name}/specs/{name}/spec.md", f"### Requirement: OLD-{f:04d} archived\nThe system SHALL be gone.\n")
    for f in range(n_docs):
        w(f"docs/specs/{f:03d}.md", prose(f"Note {f}"))
        w(f"docs/guide/{f:03d}.md", f"# Guide {f}\n\nMentions {ids[f % len(ids)]} — and [a link](../guide/{(f + 1) % n_docs:03d}.md).\n" * 20)
    for f in range(n_src):
        body = [f"//! Module {f}."]
        for k in range(10):
            i = (f * 10 + k) % len(ids)
            body += [f"// ({ids[i]})", f"pub fn f{f}_{k}(x: u32) -> u32 {{", "    x * 2", "}", ""]
        w(f"src/m{f:04d}.rs", "\n".join(body))
    for f in range(n_tests):
        body = ["use gen::*;", ""]
        for k in range(10):
            i = (f * 10 + k) % len(ids)
            body += [f'#[doc = "[{ids[i]}]"]', "#[test]", f"fn t{f}_{k}() {{", f"    assert_eq!(f0_0({k}), {2 * k});", "}", ""]
        w(f"tests/t{f:04d}.rs", "\n".join(body))
    (repo / ".done").write_text("")
    return repo, ids


def bench_sdd(binary: Path, scale: int, runs: int) -> list:
    rows = []
    for style in STYLES:
        for noise in [False, True]:
            plain, want = generate_sdd(scale, style, noise)
            repos = {False: plain}
            if shutil.which("codegraph"):
                (plain / "spec17.json").write_text("{}")
                repos[True] = index(plain)
            for graph, repo in repos.items():
                found = {}
                for setting in ["unset", style]:
                    (repo / "spec17.json").write_text("{}" if setting == "unset" else json.dumps({"sdd_style": setting}))
                    argv = [str(binary), "--root", str(repo), "--json", "status", "--all"]
                    listed = json.loads(subprocess.run(argv, check=True, capture_output=True).stdout)["rows"]
                    listed = [r for r in listed if r["state"] != "ref"]
                    found[setting] = {r["id"] for r in listed}
                    for cmd in COMMANDS:
                        ts, h = run(binary, repo, cmd, runs)
                        rows.append({"style": style, "workload": "noise" if noise else "same", "codegraph": graph, "sdd_style": setting, "command": " ".join(cmd), "requirements": len(listed), "spec_files": len({r["file"] for r in listed}), "files": sum(p.is_file() for p in plain.rglob("*")), "median_ms": round(statistics.median(ts), 1), "stdev_ms": round(statistics.pstdev(ts), 1), "output": h})
                (repo / "spec17.json").unlink()
                assert found[style] == set(want), f"{style}: the preset found {len(found[style])} IDs, expected {len(want)}"
                assert found["unset"] >= set(want) and (noise or found["unset"] == set(want)), f"{style}: unset found {len(found['unset'])} IDs"
    return rows


def index(repo: Path) -> Path:
    """A copy of the generated repo with a CodeGraph index, so the plain one stays without."""
    dst = repo.with_name(repo.name + "-codegraph")
    if not (dst / ".indexed").exists():
        shutil.rmtree(dst, ignore_errors=True)
        shutil.copytree(repo, dst)
        subprocess.run(["codegraph", "init", "-y", str(dst)], check=True, stdout=sys.stderr)
        (dst / ".indexed").write_text("")
    return dst


def sha(rev: str) -> str:
    return subprocess.run(["git", "rev-parse", "--short", rev], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def build(rev: str) -> Path:
    env = {**os.environ, "SKIP_WEB_BUILD": "1", "CARGO_TARGET_DIR": str(BENCH / "target")}
    out = BENCH / "bin"
    out.mkdir(parents=True, exist_ok=True)
    if rev == ".":
        # the repo's own target/: its files are older than the exported revs' builds, so the shared dir would look fresh
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "spec17"], cwd=ROOT, env={**os.environ, "SKIP_WEB_BUILD": "1"}, check=True)
        shutil.copy2(ROOT / "target" / "release" / "spec17", out / "spec17-worktree")
        return out / "spec17-worktree"
    else:
        dst = out / f"spec17-{sha(rev)}"
        if dst.exists():
            return dst
        # an exported tree, not a worktree: nothing is written to .git. `-m` dates the files now: the shared target dir must
        # see them as newer than the last rev's build, or cargo reuses its spec17-core
        src = BENCH / f"src-{sha(rev)}"
        shutil.rmtree(src, ignore_errors=True)
        src.mkdir(parents=True)
        archive = subprocess.run(["git", "archive", rev], cwd=ROOT, check=True, capture_output=True).stdout
        subprocess.run(["tar", "-xm", "--exclude", ".mcp.json", "--exclude", ".claude", "-C", str(src)], input=archive, check=True)
        try:
            subprocess.run(["cargo", "build", "-q", "--release", "-p", "spec17"], cwd=src, env=env, check=True)
        finally:
            shutil.rmtree(src, ignore_errors=True)
    shutil.copy2(BENCH / "target" / "release" / "spec17", dst)
    return dst


def run(binary: Path, repo: Path, cmd: list, runs: int):
    argv = [str(binary), "--root", str(repo), *cmd]
    out = subprocess.run(argv, capture_output=True).stdout  # warm-up: file cache, page cache
    times = []
    for _ in range(runs):
        t = time.perf_counter()
        subprocess.run(argv, capture_output=True)
        times.append((time.perf_counter() - t) * 1000)
    return times, hashlib.sha256(out).hexdigest()[:12]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("revs", nargs="*", default=["main", "HEAD"])
    ap.add_argument("--scale", type=int, default=1, help="repo size: 1 = 2,000 requirements, 400 source and 100 test files")
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--json", action="store_true", help="print one JSON document instead of the Markdown table")
    ap.add_argument("--sdd", action="store_true", help="compare `sdd_style` unset with each preset, on one build")
    a = ap.parse_args()
    if a.sdd:
        rev = "." if a.revs == ["main", "HEAD"] else a.revs[0]
        rows = bench_sdd(build(rev), a.scale, a.runs)
        if a.json:
            print(json.dumps({"rev": rev, "scale": a.scale, "runs": a.runs, "unit": "ms", "results": rows}, indent=2))
            return
        print(f"`{rev}`, scale {a.scale}, {a.runs} warm runs, median wall time (ms).\n")
        print("| style | workload | CodeGraph | command | files | requirements unset → preset | spec files unset → preset | unset | preset | change |")
        print("|---|---|---|---|--:|--:|--:|--:|--:|--:|")
        for u, p in ((x, y) for x in rows if x["sdd_style"] == "unset" for y in rows if y["sdd_style"] != "unset" and all(x[k] == y[k] for k in ["style", "workload", "codegraph", "command"])):
            print(f"| {u['style']} | {u['workload']} | {'yes' if u['codegraph'] else 'no'} | {u['command']} | {u['files']} | {u['requirements']} → {p['requirements']} | {u['spec_files']} → {p['spec_files']} | {u['median_ms']} | {p['median_ms']} | {(p['median_ms'] / u['median_ms'] - 1) * 100:+.1f}% |")
        return
    repo = generate(a.scale)
    print(f"repo: {repo}", file=sys.stderr)
    repos = {False: repo}
    if shutil.which("codegraph"):
        repos[True] = index(repo)
    else:
        print("codegraph is not on PATH: skipping the indexed runs", file=sys.stderr)
    bins = {}
    for rev in a.revs:
        print(f"building {rev} …", file=sys.stderr)
        bins[rev] = build(rev)
    revs = [{"rev": r, "commit": "worktree" if r == "." else sha(r)} for r in bins]
    rows = []
    for graph, root in repos.items():
        for cmd in COMMANDS:
            for rev, binary in bins.items():
                ts, h = run(binary, root, cmd, a.runs)
                rows.append({"command": " ".join(cmd), "codegraph": graph, "rev": rev, "median_ms": round(statistics.median(ts), 1), "min_ms": round(min(ts), 1), "stdev_ms": round(statistics.pstdev(ts), 1), "output": h})
    base = a.revs[0]
    for r in rows:  # change of the median against the first rev, the baseline: negative is faster
        b = next(x for x in rows if (x["command"], x["codegraph"], x["rev"]) == (r["command"], r["codegraph"], base))
        r["vs_baseline_pct"] = round((r["median_ms"] / b["median_ms"] - 1) * 100, 1)
    label = lambda r: r["command"] + (" (CodeGraph)" if r["codegraph"] else "")
    differs = sorted({label(r) for r in rows if any(label(x) == label(r) and x["output"] != r["output"] for x in rows)})
    if a.json:
        print(json.dumps({"baseline": base, "revs": revs, "scale": a.scale, "runs": a.runs, "unit": "ms", "results": rows, "same_output": not differs, "output_differs": differs}, indent=2))
        return
    print(f"Baseline `{base}`; scale {a.scale}, {a.runs} runs, wall time per command (ms). Revs: " + ", ".join(f"`{r['rev']}` = {r['commit']}" for r in revs) + ".\n")
    for graph in repos:
        print(("\nWith" if graph else "Without") + " a CodeGraph index:\n")
        print("| command | rev | median | min | stdev | vs baseline | output |")
        print("|---|---|--:|--:|--:|--:|---|")
        for r in rows:
            if r["codegraph"] == graph:
                print(f"| {r['command']} | {r['rev']} | {r['median_ms']} | {r['min_ms']} | {r['stdev_ms']} | {r['vs_baseline_pct']:+.1f}% | {r['output']} |")
    print("\nOutput: " + ("same for every rev." if not differs else "DIFFERS for " + ", ".join(differs) + "."))


if __name__ == "__main__":
    main()
