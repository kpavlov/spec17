---
title: CLI and dashboard reference
linkTitle: Usage
weight: 10
description: Run spec17 commands to see requirements, tagged tests, code references and Git changes.
---

## Review requirement changes

When a requirement changes, see what else to review. spec17 compares the working tree with `HEAD`, another Git ref or a single commit, and lists:

- requirements whose spec text was added, edited or removed, with the earlier and current versions where they exist
- requirements whose tagged tests or citing code changed
- the changed files, with the requirements they may affect

```sh
spec17 changes --ref main             # changed files and requirements, relative to main
spec17 status --changed-kind spec     # requirements whose own text changed since HEAD
spec17 diff                           # diffs of the changed spec files
```

In the dashboard, open **Changes** and switch the requirements section from **List** to **Diff** to compare each changed requirement with its earlier version: the text word by word, and level, priority, effort, marks and file as old → new. Select a requirement to open it with a diff preview for the compared scope. Select a change note to open the file at the changed line. Use the **Changed** filter to show requirements whose text, citing code, or tagged tests changed, or `changed:text` in the search box.

![The Changes view in Diff mode: an edited requirement with removed and added words, and two added requirements](../img/changes-diff.png)

A change to a test or code does not show that a requirement is met: review it and run your tests.

![The Changes page listing recent commits and the requirements that may be affected](../img/changes.png)

## Review requirements

Reviews are optional. A team can agree on the wording in its usual pull request review and use Spec17 to inspect the requirement changes and trace their tests and code. A wording digest ignores prose rewrapping and preserves spaces and tabs inside backtick code spans in the parsed requirement. Older review records are compared using the wording saved with them. Use review records when you want the decision on a specific requirement revision to travel with the repository. Review records cover the wording they pin. When a shared definition or a linked requirement changes, use the trace links to decide which requirements need another look.

Record what a person decided on the wording of a requirement: **approve** it, **reject** it (you do not accept this wording: it withdraws an approval or turns down a proposal), **unapprove** it (withdraw an approval or a rejection: it is as if never decided) or **comment** (a question or a proposed change). Each review is a file in `.spec17/reviews/`, with the digest, level and text of every requirement it names, who reviewed, how and when. Commit the folder to share the reviews. The latest approve, reject or unapprove sets the state: `approved`, `rejected`, `changed` (edited since that review, so a new one is due), `unapproved` (no decision: never reviewed, or withdrawn; the dashboard and text output show nothing for it, JSON keeps `"unapproved"`) or `removed` (approved, then deleted from the specs in the working tree; committing the deletion acknowledges it, and only the history remains). A record's `commit` is HEAD when it was written, which may not hold the reviewed wording yet; the record keeps that wording itself. A comment changes no state; it needs a note, and `trace` lists every review of a requirement oldest first, marking those of an earlier wording. `status`, `trace`, `changes` and `report` show the state; without records they print what they did before.

Use an ID from your project in place of `AAA-01`. Inspect the requirement and its review history before recording a decision.

```sh
spec17 status --approval changed,unapproved
spec17 trace AAA-01
spec17 reviews AAA-01
```

Choose the command that matches your decision.

```sh
spec17 approve AAA-01 --note "Reviewed with product"
spec17 reject AAA-01 --note "Specify the retry limit"
spec17 unapprove AAA-01
spec17 comment AAA-01 --note "Does this cover retries?"
```

To list comments on the current wording, run `spec17 reviews --decision comment --current`. To approve every changed or unapproved requirement after reviewing the full list, run `spec17 approve --changed`.

Review one requirement at a time in the dashboard preview. **Approve**, **Reject**, **Withdraw decision** and **Comment** write unsigned records. Use **Approve and sign** for a signed approval. From a staged or historical diff, switch to **Actual** to review the working-tree wording. If the wording changed since the preview loaded, reopen the requirement before recording a review.

Withdrawing a decision returns the requirement to **Not set** and takes it out of `spec17 check-approvals`. If an approved requirement appears as `removed` before its deletion is committed, you can withdraw that decision with `spec17 unapprove ID`. Its history stays available through `spec17 trace ID` and `spec17 reviews ID`. The **Requirements** and **Changes** toolbars' **Approval** filter includes **Signed** (verified or unverified), **Commented** and **Not set** (no decision). Multiple choices match any selected value.

An unsigned record is a claim, not proof. It says a decision was recorded; it does not say a person made it, that the requirement is implemented, or that a test passes. Files in `.spec17/reviews/` can be written, edited or deleted by anyone who can write the repo, an agent with a shell included.

## Sign reviews

Run these commands from the repository root. The example uses an existing SSH key at `~/.ssh/id_ed25519` and its matching public key. Substitute your key paths, Git email and a requirement ID from your project.

Spec17 uses `ssh-keygen` and your Git signing settings. A verified signature shows which trusted key signed the record. Any process with access to the private key or an unlocked SSH agent can sign. If you want to confirm each use of the key, use a security key that requires a touch or an SSH agent that prompts for approval.

```sh
git config user.signingkey ~/.ssh/id_ed25519                    # a key file (with the agent holding it, the .pub file)
git config user.email you@example.com                           # the principal in the signers file
git config gpg.ssh.allowedSignersFile ~/.config/git/allowed_signers   # who is trusted: outside the repo
mkdir -p ~/.config/git
echo "you@example.com $(cat ~/.ssh/id_ed25519.pub)" >> ~/.config/git/allowed_signers

spec17 approve AAA-01 --sign     # writes the record and <record>.json.sig
spec17 check-approvals           # lists exceptions to verified approval
spec17 status --signature verified
```

The CLI also accepts `--sign` on `reject`, `unapprove` and `comment`. To add a signed approval for wording that already has an unsigned approval, use **Approve and sign** or run `spec17 approve ID --sign`. The signed review appears once signing succeeds. The MCP signing restriction is intended to keep ordinary agent requests from triggering a key prompt. Access to the signing key determines who can sign.

`spec17 check-approvals` is optional. It lists rejected or changed requirements and approvals without a verified signature, exiting 1 when it lists any. Requirements with no recorded decision, including withdrawals, are omitted. An empty list means the check found no such exceptions. Use `spec17 status --approval unapproved` to see which requirements have no decision, and run tests separately to check implementation.

Approval icons identify the decision. In Requirements, Changes and the preview, hover or focus the icon to see its signature details. Review history shows the signature on each record. Its status is `verified` for a valid signature from a key listed for that signer, `unsigned` when no signature exists, and `invalid` if verification fails. It is `unverified` when the trusted signers file or `ssh-keygen` is unavailable. The signers file must be outside the repo. Verification depends on each reader's local Git configuration.

A key is checked at the record's stated signing time, which is part of the signed data. For routine key rotation, retain the old public key with a `valid-before` date so earlier reviews can still verify. An entry can start with `you@example.com valid-before="20271231Z" ssh-ed25519 AAAA…`. Removing the key from the signer list makes its reviews invalid. If a key is compromised, the record's own timestamp cannot establish that it was signed before the compromise. Use an `ssh-keygen` that supports UTC times for `-Y verify -O verify-time`. Builds without this support report failed checks as `invalid`.

Records have filenames based on their timestamp and content hash. After merging branches, Spec17 picks the latest decision for each ID by recorded time and uses the filename to break ties. If that decision concerns earlier wording, the current requirement shows as `changed` even if an older decision covered it. Review the merged wording if branches made competing decisions. Spec17 refuses to write while a record is dated more than a day ahead of the local clock.

### Protect the records on GitHub

Protect the review history if you use it for formal sign-off. A valid signature covers a single record. If a later rejection is deleted, the tool can display the earlier approval again.

- Add `.spec17/reviews/ @your-org/requirement-owners` to `CODEOWNERS` and require code-owner review on the default branch.
- Require signed commits and forbid force pushes there.
- To enforce additions only on the pull request diff, require CI to fail if `git diff --no-renames --name-status --diff-filter=DMT origin/main...HEAD -- .spec17/reviews/` prints any paths. Disabling rename detection makes a rename appear as a deletion and an addition. Fetch the base ref and its history before running the check.
- Gate CI on requirement coverage and spec issues with `spec17 report --fail-on unimplemented,invalid_tests,spec_issues` (any key of the report's `problems`; exit 1 when one is non-zero), or use the repository's `action.yml` (`uses: kpavlov/spec17@v<version>` with `version:`; it checks the release archive's checksum, runs `doctor` and `report`, with optional `fail-on` and `check-approvals` inputs). The action supports Linux x64 and arm64, macOS arm64, and Windows x64. It writes the JSON report to the job log and formats the job summary with `jq`. These count traceability problems; run your tests separately.
- Teams using signed reviews can also run `spec17 check-approvals` in CI. Configure Git to use an organization-managed signer list outside the checkout. Use the project's approval process to confirm that all in-scope changes and retirements were reviewed.

The action's `summary` input selects comma-separated job summary categories. The default is `changes,problems`; add `coverage`, `codegraph` or `reviews` to include their expandable sections. Use `fetch-depth: 0` on `actions/checkout` to compare pull requests and pushes against their base commits. File links point to the checked-out commit and line numbers when available.

Set `pr-comment: true` to post the same summary on each pull request run. Grant the workflow `pull-requests: write` alongside `contents: read`. The action prints a warning if the workflow token cannot post, including on fork PRs with a read-only token. Commenting is disabled by default and any posting failure leaves the check result intact.

For a release that needs formal sign-off, agree on the requirement changes and sign a Git tag on the accepted commit. Protect the release tag if you rely on it as a long-term reference. The tag signature authenticates the snapshot. The review process establishes its acceptance.

```sh
git tag -s spec/v1.0 -m "approved requirements"
spec17 changes --ref spec/v1.0     # working-tree changes and the requirements they affect
git tag -v spec/v1.0               # check the signature
```

## Dashboard

Run `spec17` or `spec17 serve` to open the dashboard at `http://127.0.0.1:7411/`. The server accepts local connections only. For shared computers, see [stdio setup](../agents/#stdio-or-http).

You can also [open the dashboard in a compatible MCP client](../agents/#open-the-dashboard-in-an-mcp-client).

Open **Requirements** and select an ID to see its tests and code citations. Use the filters to narrow the list. Hold Shift, Ctrl, or Command while clicking to select multiple values in a filter. Copy the URL to link directly to a view or requirement, such as `/requirements/API-02`.

![Requirement API-02 with its tagged test, code citation, and edited spec text](../img/requirements.png)

Open **Tests** to browse detected test cases and their tags.

![Detected tests and filters](../img/tests.png)

To follow references between requirements, switch **Requirements** to **Graph**. Arrows show references and highlighted rings mark cycles. Select a node to see its details.

![Requirements graph showing references and a highlighted cycle](../img/requirements-graph.png)

## CodeGraph

spec17 can read a [CodeGraph](https://github.com/colbymchenry/codegraph) index to link tests to the code they call and find declarations to review.

- **Overlap** lists declarations cited by multiple requirements. Review the requirements to determine whether they agree.
- **Uncovered** lists declarations with no detected requirement evidence. Review the code to determine whether it needs a requirement.

If an index is missing, the report and dashboard label these checks as unavailable. The `overlap` and `uncovered` commands and tools, including the corresponding `status` flags, return `no .codegraph index here`. If CodeGraph is installed, run `spec17 doctor --fix` or use **Settings** to create or refresh the index.

![Potential overlap between requirements](../img/overlap.png)

![Declarations with no detected requirement evidence](../img/uncovered.png)

## CLI reference

Run spec17 from your project or pass `--root DIR`. By default, spec17 searches the current directory and its parents for specs, then falls back to the nearest Git work tree. Use `--json` for machine-readable results and `spec17 COMMAND --help` for command options.

Where the text output names a requirement, it shows the start of its text, ending in `…` when there is more. The default `status` summary lists IDs only. A terminal that supports color gets colored output (`--version` stays plain); piped output, `NO_COLOR` and `--json` stay plain.

| Command | Use it to |
| --- | --- |
| `spec17 report` | Summarize tagged test coverage and problems across the project. `--fail-on KINDS` exits 1 when a named problem kind is non-zero. |
| `spec17 status` | Summarize each spec or filter requirements by state with flags such as `--missing` or `--issues`. |
| `spec17 status --changed [REF]` | List requirements touched by changes relative to a Git ref. The default is `HEAD`. |
| `spec17 trace ID` | Look up a requirement's text, tagged tests, code citations, and related code. |
| `spec17 changes` | See changed files and the requirements they touch. With `--json`, each requirement whose spec text changed includes its `before` and `after` versions. |
| `--changed-kind spec,test,src` | On `status` or `changes`, keep only requirements whose own spec text (`spec`), tagged tests (`test`) or citing code (`src` or `code`) changed. |
| `spec17 diff [PATH]` | See the diff of the changed spec files, or of one file, with the ID and start of the text of each requirement a hunk touches. |
| `spec17 approve IDS`, `spec17 approve --changed` | Approve named requirements or every unapproved or changed requirement. |
| `spec17 reject IDS`, `spec17 unapprove IDS`, `spec17 comment IDS --note N` | Reject the wording, withdraw a decision, or add a comment. See [Review requirements](#review-requirements). |
| `spec17 reviews [ID]` | List the recorded reviews with the wording each was made on. `--decision approve,reject,unapprove,comment` and `--current` narrow them. |
| `spec17 check-approvals` | List rejected or changed requirements and approvals without a verified signature. Exit 1 if any are listed. Requirements with no decision are omitted. |
| `spec17 history` | List commits on your branch that are absent from the base branch. |
| `spec17 overlap` | Find declarations cited by multiple requirements. Requires [CodeGraph](#codegraph). |
| `spec17 uncovered` | Find declarations with no detected requirement evidence. Requires [CodeGraph](#codegraph). |
| `spec17 doctor` | Check project setup. Add `--fix` to create or refresh the CodeGraph index when needed. |
| `spec17 install`, `spec17 uninstall` | Manage the [agent skill and MCP entries](../agents/). |

### Server options

| Option | Effect |
| --- | --- |
| `spec17 serve --port N` | Change the port for the dashboard and MCP server. |
| `spec17 serve --no-open` | Start the server without opening a browser. |
| `spec17 serve --ui-port N` | Put the dashboard on a separate port. The main port serves only `/mcp`. |

## Build from source

See [build prerequisites and installation](../quickstart/#build-from-source) or the [release instructions](https://github.com/kpavlov/spec17/blob/main/CONTRIBUTING.md#releases) for packaging and publishing.
