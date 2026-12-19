---
title: Install spec17 and scan a project
linkTitle: Quickstart
weight: 5
seoTitle: Get started with requirements traceability
description: Install spec17 on macOS, Linux or Windows. Scan a sample Git project, find a missing test tag and see how adding a test changes the report.
---

Scan a local project to see which requirements have tagged tests or code references. If you don't have a project to scan, install spec17 and [try the example](#try-an-example).

## 1. Install spec17

Install with [Homebrew](https://brew.sh/). Prebuilt releases are available for Apple Silicon Macs and for Linux on arm64 and x86_64.

```sh
brew tap kpavlov/spec17 https://github.com/kpavlov/spec17
brew install kpavlov/spec17/spec17
spec17 --version
```

For standalone binaries and SHA-256 checksums, open the [latest release](https://github.com/kpavlov/spec17/releases/latest). On Windows x64, download the ZIP ending in `-windows-x86_64.zip`, extract `spec17.exe` and add its folder to `PATH`. Run `spec17 --version` to check the installation.

For Intel Macs and other systems without a prebuilt release, see [Build from source](#build-from-source).

## 2. Scan a project

If you use Kiro, GitHub Spec Kit or OpenSpec, run `spec17 doctor` to see which [format preset](../specs/#sdd-format-presets) it detects. Set `sdd_style` in `spec17.json` to apply the preset.

From the project root, run the report.

```sh
spec17 report
```

The report summarizes tagged test coverage and lists items to review. For example, a requirement listed as `src-only` has a code citation but no tagged test. See [how requirements coverage differs from code coverage](../coverage/).

If the report shows zero requirements, run `spec17 doctor` to check where spec17 looked. Make sure the project uses a [supported requirement format](../specs/#requirement-styles).

## 3. Open the dashboard

On your own computer, run this command from the project root.

```sh
spec17
```

The dashboard opens at `http://127.0.0.1:7411/`. Select a requirement in **Requirements** to see its references. Stop the server with Ctrl+C.

On a shared computer, use `spec17 report` or configure an assistant with [stdio](../agents/#stdio-or-http). The browser dashboard accepts local connections without a login.

![Requirements view showing the tagged test and code citation for API-02](../img/requirements.png)

## 4. Review a requirement change

In a Git repository with a committed spec, make a small edit to a Markdown requirement and leave the edit uncommitted. Open **Changes** in the dashboard and switch the requirements list to **Diff** to compare the wording. Select a requirement to see its test and code references.

For a branch comparison or the CLI equivalent, see [Review requirement changes](../usage/#review-requirement-changes). To include the report in pull requests, [set up GitHub Actions](../github-actions/).

## Try an example

After installing spec17, run this example in Bash, Zsh or Git Bash. It creates a temporary Git repository with two requirements and one tagged test. You don't need Python to scan the files.

```sh
cd "$(mktemp -d)" && mkdir -p specs src tests && {
git init -q
cat > specs/greeter.md <<'EXAMPLE'
# Greeter

- **GRT-01** MUST — greet a person by name.
- **GRT-02** SHOULD — greet the world when no name is given.
EXAMPLE
cat > src/greeter.py <<'EXAMPLE'
def greet(name=None):
    # (GRT-01) greet by name
    return f"Hello, {name or 'world'}!"
EXAMPLE
cat > tests/test_greeter.py <<'EXAMPLE'
from src.greeter import greet

def test_greets_by_name():
    """[GRT-01] greets by name"""
    assert greet("Ada") == "Hello, Ada!"
EXAMPLE
git add specs src tests
git -c user.name=Example -c user.email=example@example.org commit -qm "Add greeter"
spec17 report
}
```

The report counts **one of two requirements** as tested (50%) and lists `GRT-02` under **unimplemented** because it has neither a test tag nor a code citation.

Trace `GRT-01` to see the test and code citation, then list requirements that still need a tagged test.

```sh
spec17 trace GRT-01
spec17 status --missing
```

<details>
<summary>Example output</summary>

<pre><code>$ spec17 report
<span style="font-weight:bold">SDD STATUS</span>
specs: 1 files, 2 requirements | due 2: tested 1 (50%), src-only 0, none 1 | manual 0 | later 0 | retired 0
problems: unimplemented 1 | untested 0 | unproven done 0 | later but built 0 | invalid tests 0 | spec issues 0 | dangling citations 0 | specs to compare 0 | total 1
<span style="font-weight:bold;color:var(--warn)">note: no CodeGraph index, so test-to-code links and uncovered code are not checked</span>

<span style="font-weight:bold">[unimplemented: due, no test and no code]</span> <span style="font-weight:bold;color:var(--warn)">1</span>
  <span style="font-weight:bold">GRT-02</span> <span style="color:var(--info)">specs/greeter.md:4</span>  greet the world when no name is given.
<span style="color:var(--muted)">  -&gt; spec17 status --missing</span>

<span style="font-weight:bold">[untested: due, cited in code but no test]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[check-marked done without proof]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[marked later but already has tests or code]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[invalid tests]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[comment-tagged]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[specs to compare: code covered by 2+ requirements that do not cite each other]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[spec issues]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[dangling citations (ID in no spec)]</span> <span style="color:var(--ok)">none</span>

<span style="font-weight:bold">[code with no requirement]</span> <span style="font-weight:bold;color:var(--warn)">not checked (no CodeGraph index)</span>
<span style="color:var(--muted)">  -&gt; spec17 status --uncovered [PATH]; triage per SKILL.md before writing requirements</span>

$ spec17 trace GRT-01
<span style="font-weight:bold">GRT-01</span> <span style="font-weight:bold">MUST</span> <span style="color:var(--info)">specs/greeter.md:3</span>
  greet a person by name.
<span style="font-weight:bold">tests:</span>
  <span style="color:var(--info)">tests/test_greeter.py:4</span>  """[GRT-01] greets by name"""
<span style="font-weight:bold">source cites (file:line  declaration):</span>
  <span style="color:var(--info)">src/greeter.py:2</span>  greet  # (GRT-01) greet by name
<span style="font-weight:bold">related code (types the tests name; * = also cites the ID):</span>
  none found
<span style="color:var(--muted)">next: codegraph explore "greet"</span>

$ spec17 status --missing
<span style="font-weight:bold">GRT-02</span> <span style="font-weight:bold;color:var(--bad)">none</span>     <span style="color:var(--info)">specs/greeter.md:4</span>  greet the world when no name is given.
<span style="font-weight:bold">TOTAL 1/2 tested (50%) | src-only 0 | none 1 | manual 0 | later 0 (0 with tests/code)</span>
</code></pre>

</details>

### Add the missing test

In the same terminal, run the check that CI will use.

```sh
spec17 report --fail-on unimplemented
```

The command exits with status `1` because `GRT-02` has no tagged test or source citation. Add a test for the default greeting and repeat the check.

```sh
cat >> tests/test_greeter.py <<'EXAMPLE'

def test_default_greeting():
    """[GRT-02] greets the world"""
    assert greet() == "Hello, world!"
EXAMPLE
spec17 report --fail-on unimplemented
spec17 changes
```

The report now shows `tested 2 (100%)` and exits with status `0`. `spec17 changes` links the new test to `GRT-02`. Run your test suite to check the greeting itself.

## Connect an AI coding assistant {#4-connect-an-ai-coding-assistant}

To ask your assistant which requirements have no linked tests, [connect it over MCP](../agents/).

## Other installation options

Update an existing Homebrew installation with `brew update && brew upgrade spec17`.

For the rolling development build on Apple Silicon, install `kpavlov/spec17/spec17-dev`. Both formulas install a command named `spec17`, so uninstall one before installing the other.

## Build from source

You need Git, Make, Rust, Node.js, and pnpm to build spec17.

```sh
git clone https://github.com/kpavlov/spec17
cd spec17
make install
```

`make install` installs the command in `~/.cargo/bin`. Add that directory to your `PATH` if your shell can't find `spec17`. To build the default branch with Homebrew, run `brew install --HEAD kpavlov/spec17/spec17`.
