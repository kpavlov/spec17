---
title: Markdown requirements and test tags
linkTitle: Specs and tests
weight: 20
seoTitle: Link Markdown requirements to automated tests
description: Write Markdown requirements with unique IDs, link them to tests and source comments, and configure scanning for Kiro, Spec Kit or OpenSpec.
---

## Link a requirement to a test and code

Write a requirement with an ID in Markdown.

```md
- **GRT-01** MUST greet a person by name.
```

Put the same ID in square brackets in the test. This is the test tag.

```python
def test_greets_by_name():
    """[GRT-01] greets by name"""
    assert greet("Ada") == "Hello, Ada!"
```

In the source code, cite the ID in a comment such as `# (GRT-01)`. Run `spec17 trace GRT-01` to see the requirement, test tag, and source citation together. For a complete project, [try the runnable example](../quickstart/#try-an-example).

## Tests and citations

See [language and framework examples](../languages/) for test file names, declarations and tags.

- **Test tag.** Put `[ABC-12]` or `[ABC-12, ABC-14]` in the test title, name, or documentation attribute. For example, use Swift's `@Test("[ABC-12] opens the file")`, Rust's `#[doc = "[ABC-12]"]` above `#[test]`, or a Python docstring. A tag in a comment attached to or inside a detected test also links the test to the requirement. spec17 looks in test folders and files named like tests, such as `test_*.py`, `*_test.go`, and `*.test.ts`.
- **Source citation.** Put the ID on the same line as the language's comment marker, as in `// (ABC-12)` or Svelte's `<!-- (ABC-12) -->`. Parentheses are optional.

### Problems in the report

| Result | What spec17 found |
| --- | --- |
| `unknown` | A test tag refers to an ID with no definition. |
| `retired` | A test tag refers to a retired ID. |
| `comment-only` | All tags for the ID are in comments outside detected tests. |
| `disabled` | All detected references for the ID are on disabled tests. |
| `no-assert` | spec17 found no direct assertion in the tagged tests. Check whether a helper makes the assertion. |
| `comment-tagged` | A comment with the ID is attached to a detected test. The report lists these separately for review. A Rust test target with `harness = false` in `Cargo.toml` counts as one test at its crate-level `fn main`. Tags and assertions can come from anywhere in that file. |

A dangling citation is a test tag or source citation for an undefined ID with an active or configured retired prefix. Check it for a typo or a reference to a retired requirement.

## States

| State | Meaning |
| --- | --- |
| `tested` | spec17 found a test tag for the ID. Tags in standalone comments or disabled tests can count toward this state. See [Problems in the report](#problems-in-the-report). |
| `src-only` | Source code cites the ID and no test carries it. |
| `none` | No test tag or source citation was found. |
| `manual` | The requirement is marked for manual verification. |
| `later` | The requirement is deferred. |
| `ref` | The item is a reference document and is never due. |

For a requirement marked done, the report adds a verdict based on tagged tests and CodeGraph links.

| Verdict | Meaning |
| --- | --- |
| `NO-TEST` | No tagged test was found. |
| `NO-LINK` | The index shows no link from its tests to application code. |
| `ok` | The index shows a link from its tests to application code. |
| `unchecked` | No usable CodeGraph index is available. |

These states reflect tags and citations. Review the assertions and run your tests to check the behavior.

## Requirement IDs

Use an ID such as `ABC-12`, `REQ_001`, `AC-1.2` or `REQ-AUTH-01`. Start with a prefix of 2 to 10 uppercase letters or digits, beginning with a letter, optionally followed by up to two more such parts. Follow it with a hyphen or underscore and 1 to 5 digits, with optional dotted number parts. spec17 treats a nonbreaking hyphen (U+2011) as `-`.

spec17 excludes common tokens that resemble IDs, such as `UTF-8`, `ISO-8601`, and `RFC-2119`. It accepts IDs such as `HTTP-01` and `RFC-1`.

Use `MUST`, `SHOULD`, `MAY`, or `SHALL` as the requirement level. Headings and paragraphs also accept lowercase `shall`.

## Requirement styles

You can mix these formats in the same project. spec17 detects spec folders automatically. To read only one tool's files, see [SDD format presets](#sdd-format-presets).

### Bullets

Start a bullet or numbered item with the ID and put the level on the same line. The ID can be bold, in backticks, or plain, with an optional colon. The requirement ends at a blank line or the next bullet, heading, or table row.

```md
- **STY-01** MUST — classic bold bullet.
* STY-02: The system SHALL accept a star bullet.
1. `STY-03` SHOULD: numbered, backtick ID.
- **STY-04:** MAY wrap
  onto a second line.
```

### Tables

Put the ID in the first cell and the level anywhere in the row.

```md
| ID | Level | Text |
|---|---|---|
| STY-05 | MUST | in a table row |
```

### GitHub Spec Kit

spec17 reads functional and nonfunctional requirements from Spec Kit’s Markdown bullets. Spec Kit uses `[NEEDS CLARIFICATION: …]` for an open question in the spec. When present, spec17 displays the marker as part of the requirement text. See the [Spec Kit template](https://github.com/github/spec-kit/blob/main/templates/spec-template.md).

```md
- **FR-001**: System MUST allow users to sign in.
- **FR-002**: System MUST authenticate users via [NEEDS CLARIFICATION: Which sign-in methods are required?].
- **NFR-001**: Pages SHOULD load within 2 seconds.
```

### Headings

Start a heading with the ID. The requirement can use a level anywhere in the block and ends at the next heading or the start of another requirement. Lines such as `**Covers:**` can reference other requirements without defining them.

```md
### HDG-1: Input directory from a property
**Covers:** B-1

When the application starts with `importer.input-dir` set, the importer shall use that path.

### RUL-1
**Covers:** project-wide
**MUST NOT** add a batch framework.
```

### Paragraphs

Start the paragraph with a bold ID and put the level anywhere in the block. Dotted IDs sort numerically, so `PAR-1.2` comes before `PAR-1.10`.

```md
**PAR-1.1** Happy path
WHEN the input directory has CSV files
THEN the batch job executes
SHALL read all `*.csv` files
```

### OpenSpec

spec17 reads `### Requirement: ID name` headings in OpenSpec files, usually under `openspec/specs/*/spec.md`. A `#### Scenario` heading ends the requirement text that spec17 captures.

```md
### Requirement: UIX-01 Serve the page
The system SHALL serve an HTML page at `GET /`.

#### Scenario: Page loads
- **WHEN** a user requests `GET /`
- **THEN** the response status is `200 OK`
```

In `openspec/changes/<name>/specs/`, spec17 uses the change's version of an ID in place of the base version. It retires IDs under `## REMOVED Requirements` and skips archived changes and task lists. A requirement heading without an ID appears as a spec issue. Add an ID to include it in the scan.

### Kiro and other unnumbered specs

Headings such as Kiro's `### Requirement 1` appear as spec issues because they have no requirement ID. With `"sdd_style": "kiro"`, put the ID in the heading in `.kiro/specs/login/requirements.md`. For example, the following requirement includes its acceptance criteria.

```md
### REQ-001: Sign in

#### Acceptance Criteria

1. WHEN a user enters valid credentials, the system SHALL open the dashboard.
```

Run `spec17 trace REQ-001` to check which text and tests the scanner found.

### Superpowers

Put requirements in `docs/superpowers/specs/`. spec17 skips `docs/superpowers/plans/`.

### No specs folder

If spec17 finds no requirement lines in its usual spec locations, it looks for them in other Markdown files. A requirement in a design note can use the same heading format.

```md
### FBK-1: Startup
The service shall start in under a second.
```

If the report shows zero requirements, use `spec17 doctor` to see where spec17 looked.

### Reference documents

A link such as `[ADR-0003](decisions/0003-x.md)` identifies a reference document. It appears as `ref` and is excluded from due requirements.

### Lines that are not requirements

| Line | Why it is skipped |
| --- | --- |
| `- ISO-8601 MUST — a date format` | spec17 excludes common tokens such as `ISO-8601`. |
| `- **B-1** MUST read the input directory.` | The prefix needs at least two characters. |
| `See STY-01 for details.` | The line refers to an ID without opening a requirement. |
| `- **STY-01** is referenced here without a level.` | The bullet lacks a level. If the ID is defined elsewhere, it is a reference to it; otherwise it is a spec issue, unless `default_level` is set in `spec17.json`: then it counts with that level. |

## SDD format presets

A repository that uses Kiro, GitHub Spec Kit or OpenSpec can set `sdd_style` in `spec17.json`. spec17 then reads requirements only from that tool's files and only in that tool's line syntax, so other Markdown that looks like a requirement is not counted. Leave it out to keep the general detection described on this page.

```json
{
  "sdd_style": "openspec"
}
```

| `sdd_style` | Files read | Requirement lines |
| --- | --- | --- |
| [`kiro`](../kiro/) | `.kiro/specs/*/requirements.md` | Headings: `### REQ-001: Title` or `### Requirement: REQ-001 Title`, with `SHALL`/`shall` or another level in the heading or below it |
| [`speckit`](../spec-kit/) | `specs/*/spec.md`, `.specify/specs/*/spec.md` | List items: `- **FR-001**: System MUST …` |
| [`openspec`](../openspec/) | `openspec/specs/*/spec.md`, `openspec/changes/*/specs/*/spec.md` | `### Requirement: ABC-12 name` headings |

`*` is one folder. The names are case-sensitive. Omit `sdd_style` or set it to `null` for general discovery and parsing. Other values are config errors.

- **Kiro.** A heading with no level of its own includes its subsections, such as `#### Acceptance Criteria`. `design.md`, `tasks.md` and bugfix files are not read.
- **Spec Kit.** Success criteria such as `SC-001` usually name no level, so they are spec issues unless `default_level` is set. Plans, tasks, research, checklists and templates are not read.
- **OpenSpec.** A change's requirement replaces the base one and `## REMOVED Requirements` retires it. `openspec/changes/archive/`, proposals, tasks and designs are not read.

**Use unique IDs across the repository.** Add an ID to unnamed [Kiro](#kiro-and-other-unnumbered-specs) and [OpenSpec](#openspec) headings. If two [Spec Kit](#github-spec-kit) features both use `FR-001`, give them distinct IDs such as `AUTH-FR-001` and `BILLING-FR-001` and update their test tags. spec17 reports missing or repeated IDs.

**Precedence.** With `specs` set, that file or folder (all its Markdown) replaces the preset's files, and the preset's line syntax still applies. A `specs` path that does not exist, or a preset with no matching file, gives no requirements: spec17 never falls back to other Markdown. `.aiignore`, `.spec17ignore` and the symlink rules apply as usual. `default_level`, `priority`, `effort` and `retired_prefixes` work as without a preset.

**Reference documents** are unaffected: links and decision folders still give `ref` items, but a requirement line in a decision folder defines nothing under a preset unless `specs` explicitly includes that folder or file.

**Detection.** `spec17 doctor` (also `spec_doctor` and the dashboard's Settings) reports the tools whose files it finds: a `.kiro/specs/*/requirements.md`; `openspec/config.yaml` or an OpenSpec spec file; `.specify/feature.json`, `.specify/memory/constitution.md` or Spec Kit templates and scripts under `.specify/`. It only suggests a value. Nothing changes what is scanned, or writes `spec17.json`, until you set it.

Sources for the formats: [Kiro feature specs and EARS](https://kiro.dev/docs/specs/feature-specs/) and [Quick Spec](https://kiro.dev/docs/specs/quick-spec/), the [Spec Kit quickstart](https://github.github.com/spec-kit/quickstart) and [spec template](https://github.com/github/spec-kit/blob/main/templates/spec-template.md), and [OpenSpec concepts](https://github.com/Fission-AI/OpenSpec/blob/main/docs/concepts.md).

## Priority and effort

- **Priority** accepts a `P` followed by digits, as in `[P1]`, `(P2)`, or `(Priority: P1)`.
- **Effort** accepts an uppercase T-shirt size such as `[M]` or `(XL)`, or a labeled estimate such as `[effort: 3 points]`, `(size: M)`, or `[estimate: 2 days]`.

Put whitespace before each hint and place hints before any ending mark such as `(manual)`. Hints inside inline code are ignored. spec17 keeps hints in the requirement text and also reports them as separate fields. With the default patterns, labeled hints take precedence over unlabeled hints.

To use a different format, set `priority` or `effort` in `spec17.json` to an ordered list of regular expressions. Each expression must capture the value in group 1. spec17 uses the first matching pattern and its first match in the text.

## Marks

- End a bullet with `(manual)` to mark it for manual verification, or `(later)` or `(deferred)` to defer it.
- Strike through a bullet, as in `- ~~**ABC-12** MUST …~~`, to retire the ID.
- Add a check mark (`✅`, `✔`, `☑`, or `✳`) to mark a requirement done. spec17 shows which tests and code references it found for that ID. See [States](#states).

## Configuration

spec17 detects the project layout by default. Put `spec17.json` at the project root to override the paths or file extensions it scans. Set only the fields you need to change.

```json
{
  "specs": "docs/specs",
  "tests": ["Tests"],
  "src": ["Sources"],
  "ext": ["swift"]
}
```

| Other field | Use it to |
| --- | --- |
| `sdd_style` | Read only Kiro, Spec Kit or OpenSpec requirements: see [SDD format presets](#sdd-format-presets). |
| `default_level` | Give `MUST`, `SHOULD`, `MAY` or `SHALL` to a requirement line that names no level, when text follows the ID. Unset, such a line is a spec issue. Opt-in: a bullet like `- **FIX-12** fixed a crash` then counts too. Empty or blank counts as unset; any other value is a config error. Only a generic `docs/` and the repo-wide fallback need a line with a real level to be found; a dedicated folder such as `specs/` or `requirements/` is found by its name. Elsewhere, use a requirements file name directly in the repo root or `docs/`, or name the file in `specs`. |
| `retired_prefixes` | Keep reporting dangling references after retiring an entire ID prefix. |
| `codegraph` | Set the index path. The default is `.codegraph/codegraph.db`. |
| `infra_paths` | Set path prefixes under any source folder that `uncovered` treats as infrastructure. |
| `priority`, `effort` | Override the patterns for [requirement hints](#priority-and-effort). |
| `profiles` | Override language detection rules or add a language. |

To exclude files from the scan, list them in `.aiignore` or `.spec17ignore` using Git ignore syntax. spec17 follows symlinks only within the project root or directories listed in `ALLOWED_PATHS`. Use the platform's path list separator, such as `:` on macOS and Linux.

### Language profiles

To change a built-in profile, add an entry to `profiles` with its name and the fields you want to replace. For example, `{"name": "rust", "assert": ["assert!", "panic!"]}` replaces Rust's assertion patterns. To add a language, use a new name and supply the file extensions and comment markers in `ext` and `comment`.

| Field | What it matches |
| --- | --- |
| `test` | Project-relative paths of test files. |
| `case` | The line that opens a test case. |
| `decl` | A declaration. Capture group 1 must contain its name. |
| `assert`, `off` | Assertions and markers for disabled tests, respectively. |
| `annotation` | Lines that attach to the declaration below, such as `@Test` or `#[test]`. A comment tag above the annotation can still belong to the test. |

Each regex field accepts one string or an ordered list of strings. spec17 uses the first pattern that matches. Unknown profile fields cause an error. If you have an older configuration, move top-level pattern fields into `profiles` and rename `test_files` to `test`.

By default, spec17 uses braces to find the end of a test body. For other languages, choose the rule that matches the syntax.

| Field | Where the body ends |
| --- | --- |
| `block_indent` | The first line with the same or less indentation than the declaration, as in Python. |
| `block_open` and `block_close` | Where nesting returns to zero, as with Ruby's `do` and `end`. |
| `block_end` | The first matching line, such as Visual Basic's `End Sub`. |
| `block_fence` | The closing occurrence of the opening delimiter, such as SQL's `$tag$`. |

Set `block_open` and `block_close` together. Use `block_indent` on its own. See examples in the [built-in language profiles](https://github.com/kpavlov/spec17/blob/main/core/resources/profiles.toml) and [sample configuration](https://github.com/kpavlov/spec17/blob/main/spec17.example.json).
