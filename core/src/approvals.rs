//! Reviews of requirements: `.spec17/reviews/*.json`, one append-only file per review (approve, reject, unapprove or comment).
//! A record is a claim, not proof: anyone with a shell can write one. A record signed with an SSH key (`<record>.json.sig`) and checked against signers
//! that git trusts outside the repo (`gpg.ssh.allowedSignersFile`) is evidence that key holder signed exactly that wording.
use crate::report::Analysis;
use crate::scan::{Project, digest, hex, id_key, sorted_ids};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DIR: &str = ".spec17/reviews";
/// The `ssh-keygen -Y` namespace: a signature made for anything else does not verify.
const NAMESPACE: &str = "spec17-review";
/// What `Approval::signature` and `Review::signature` say: `verified` (valid, and the signer is trusted), `unverified` (signed, but nothing to check it against), `unsigned`, `invalid`.
pub const SIGNATURES: [&str; 4] = ["verified", "unverified", "unsigned", "invalid"];
/// Every decision a record can hold; unapprove withdraws an approval or a rejection (the requirement is `unapproved` again), a comment decides nothing.
pub const DECISIONS: [&str; 4] = ["approve", "reject", "unapprove", "comment"];
fn decision_error(bad: &str) -> String {
    format!("decision: {bad} is not {}", DECISIONS.join(", "))
}
/// How a decision reads in text: an unapprove is a withdrawal; the JSON keeps `unapprove`.
fn verb(decision: &str) -> &str {
    if decision == "unapprove" {
        "withdrew"
    } else {
        decision
    }
}

/// What the `approval` filter takes: a state, or `signed` (the deciding record carries a good signature, `verified` or `unverified`: the `signature` filter tells which), or `commented`.
pub const APPROVAL_VALUES: [&str; 6] = [
    "approved",
    "changed",
    "rejected",
    "unapproved",
    "signed",
    "commented",
];

/// The `approval` values a requirement answers to (a set): its state (`unapproved` without a record), then `signed` and `commented`. (SCAN-50)
pub fn approval_values(a: Option<&Approval>, comments: usize) -> Vec<&str> {
    let signed = a.is_some_and(|a| matches!(a.signature.as_str(), "verified" | "unverified"));
    [
        Some(a.map_or("unapproved", |a| a.state.as_str())),
        signed.then_some("signed"),
        (comments > 0).then_some("commented"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// How a review came about: the interface (`cli`, `dashboard` or `mcp`: a label, not a proof of who is behind it), what it knows of the sign-off, and whether to sign it (the CLI only).
#[derive(Default)]
pub struct Gate {
    pub via: &'static str,
    pub signoff: serde_json::Value,
    pub sign: bool,
}

/// What a review pinned for one requirement.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Entry {
    pub digest: String,
    pub level: String,
    pub text: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Record {
    schema: u32,
    /// Version of the digest recipe (`scan::digest`).
    canonical: u32,
    decision: String,
    by: String,
    /// The principal in the signers file (`git config user.email`); only on a record that was signed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    signer: String,
    via: String,
    at: String,
    #[serde(default)]
    commit: String,
    #[serde(default)]
    note: String,
    /// What the interface knows of the decision (`method`, and per interface a terminal flag or the MCP client).
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    signoff: serde_json::Value,
    requirements: BTreeMap<String, Entry>,
    /// Original JSON input for signature verification, including lazy history checks.
    #[serde(skip)]
    bytes: Vec<u8>,
    /// The file name, set on load.
    #[serde(skip)]
    file: String,
    /// One of `SIGNATURES`: set on load for a record that decides some requirement, for any other when a history first shows it.
    #[serde(skip)]
    sig: OnceCell<&'static str>,
}

/// The records of a repo, oldest first, and why some file was not used.
#[derive(Default)]
pub struct Approvals {
    records: Vec<Record>,
    pub notes: Vec<String>,
    /// ID -> index of the latest approve, reject or unapprove record that names it (a comment decides nothing).
    latest: HashMap<String, usize>,
    /// ID -> how many comments name it.
    comments: HashMap<String, usize>,
    /// The records folder, and the signers file to check signatures against (set when some record is signed).
    dir: PathBuf,
    trust: Option<Result<PathBuf, String>>,
    /// IDs the committed specs still define in spec files the working tree changed: a deletion not yet committed. `None` outside git. (SCAN-45)
    uncommitted: OnceCell<Option<HashSet<String>>>,
}

impl Approvals {
    // (SCAN-45)
    pub fn load(p: &Project) -> Approvals {
        let mut a = Approvals::default();
        let Ok(rd) = std::fs::read_dir(p.root.join(DIR)) else {
            return a;
        };
        let mut found = vec![];
        for name in rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".json"))
        {
            let read = || -> Result<Record, String> {
                if !p.confined(&format!("{DIR}/{name}")) {
                    return Err("outside the repo".into());
                }
                let bytes =
                    std::fs::read(p.root.join(DIR).join(&name)).map_err(|e| e.to_string())?;
                let mut r: Record = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                if r.schema != 1 {
                    return Err(format!("unknown schema {}", r.schema));
                }
                // (SCAN-44) a digest made by another recipe cannot be compared with this one
                if !matches!(r.canonical, 1 | 2) {
                    return Err(format!("unknown canonical {}", r.canonical));
                }
                if !DECISIONS.contains(&r.decision.as_str()) {
                    return Err(format!("unknown decision {}", r.decision));
                }
                if r.canonical == 1 {
                    for (id, e) in &mut r.requirements {
                        if e.digest != crate::scan::wording_digest(id, &e.level, &e.text, 1) {
                            return Err(format!("{id}: digest differs from recorded wording"));
                        }
                        e.digest = crate::scan::wording_digest(id, &e.level, &e.text, 2);
                    }
                }
                if !r.signer.is_empty() {
                    r.bytes = bytes;
                }
                Ok(r)
            };
            match read() {
                Ok(r) => found.push((r.at.clone(), name.clone(), Record { file: name, ..r })),
                Err(why) => a.notes.push(format!("not checked: {name}: {why}")),
            }
        }
        found.sort_by(|x, y| (&x.0, &x.1).cmp(&(&y.0, &y.1)));
        a.records = found.into_iter().map(|f| f.2).collect();
        for (i, r) in a.records.iter().enumerate() {
            for id in r.requirements.keys() {
                if r.decision == "comment" {
                    *a.comments.entry(id.clone()).or_default() += 1
                } else {
                    a.latest.insert(id.clone(), i);
                }
            }
        }
        // (SCAN-48) what needs no ssh-keygen is settled now
        a.dir = p.root.join(DIR);
        for r in &a.records {
            let sig = format!("{}.sig", r.file);
            if !a.dir.join(&sig).exists() {
                let _ = r.sig.set("unsigned");
            } else if r.signer.is_empty() || !p.confined(&format!("{DIR}/{sig}")) {
                let _ = r.sig.set("invalid");
            }
        }
        if a.records.iter().any(|r| r.sig.get().is_none()) {
            let trust = trusted_signers(p);
            if let Err(why) = &trust {
                a.notes.push(format!("signatures not verified: {why}"));
            }
            a.trust = Some(trust);
        }
        // ssh-keygen runs once per record, so only the records that decide a state are checked here; the rest when a history shows them
        for i in a.latest.values().copied().collect::<BTreeSet<_>>() {
            if a.records[i].sig.get().is_some() {
                continue;
            }
            let sig = a.verify(&a.records[i]).unwrap_or_else(|why| {
                a.notes.push(format!("signatures not verified: {why}"));
                "unverified"
            });
            let _ = a.records[i].sig.set(sig);
        }
        a.notes.sort();
        a.notes.dedup();
        a
    }

    /// The signature status of a record, checked the first time it is asked for. shortcut: a check that cannot run here leaves no note (the deciding records gave one), fine while the folder holds one signers file.
    fn signature(&self, r: &Record) -> &'static str {
        r.sig.get_or_init(|| self.verify(r).unwrap_or("unverified"))
    }

    /// `verified` or `invalid` from ssh-keygen; `unverified` with no signers file to trust. `Err`: ssh-keygen could not run.
    fn verify(&self, r: &Record) -> Result<&'static str, String> {
        let Some(Ok(trust)) = &self.trust else {
            return Ok("unverified");
        };
        let sig = self.dir.join(format!("{}.sig", r.file));
        Ok(if ssh_verify(trust, &r.signer, &sig, &r.bytes, &r.at)? {
            "verified"
        } else {
            "invalid"
        })
    }
}

/// The signers file git names, if it can vouch: outside the repo (a list the repo carries could be rewritten along with the records).
fn trusted_signers(p: &Project) -> Result<PathBuf, String> {
    let named = p
        .git(&[
            "config",
            "--type=path",
            "--get",
            "gpg.ssh.allowedSignersFile",
        ])
        .unwrap_or_default();
    let file = p.root.join(named.trim());
    if named.trim().is_empty() {
        return Err("gpg.ssh.allowedSignersFile is not set in git config".into());
    }
    let (file, root) = (
        file.canonicalize()
            .map_err(|e| format!("{}: {e}", file.display()))?,
        p.root.canonicalize().map_err(|e| e.to_string())?,
    );
    if file.starts_with(&root) {
        return Err(format!(
            "{} is inside the repo, so it is not a trust anchor",
            file.display()
        ));
    }
    Ok(file)
}

/// Whether `sig` is a valid signature of `record` by a key that `trust` lists for `signer`. `Err`: ssh-keygen could not run.
/// The key's `valid-after`/`valid-before` are checked at the record's own `at` (signed with it), so retiring a key does not turn its past reviews invalid.
fn ssh_verify(
    trust: &Path,
    signer: &str,
    sig: &Path,
    record: &[u8],
    at: &str,
) -> Result<bool, String> {
    let when = format!("verify-time={}", at.replace(['-', ':', 'T'], "")); // 2026-12-08T18:49:01Z -> 20261208184901Z
    let mut child = Command::new("ssh-keygen")
        .args(["-Y", "verify", "-O", &when, "-f"])
        .arg(trust)
        .args(["-I", signer, "-n", NAMESPACE, "-s"])
        .arg(sig)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ssh-keygen: {e}"))?;
    let sent = child.stdin.take().expect("piped stdin").write_all(record);
    let status = child.wait().map_err(|e| format!("ssh-keygen: {e}"))?;
    if !status.success() {
        return Ok(false);
    }
    sent.map_err(|e| format!("ssh-keygen stdin: {e}"))?;
    Ok(true)
}

/// The key file `git config user.signingkey` names. shortcut: a path only (a literal key or a GPG id is refused), upgrade when someone needs `key::`.
fn signing_key(p: &Project) -> Result<String, String> {
    let key = p
        .git(&["config", "--type=path", "--get", "user.signingkey"])
        .unwrap_or_default()
        .trim()
        .to_string();
    if key.is_empty() {
        return Err("--sign: user.signingkey is not set in git config".into());
    }
    if !Path::new(&key).is_file() {
        return Err(format!("--sign: user.signingkey {key:?} is not a key file"));
    }
    Ok(key)
}

/// The state of one requirement, and the record that decided it.
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct Approval {
    /// approved | changed | rejected | unapproved | removed
    pub state: String,
    pub at: String,
    pub by: String,
    pub via: String,
    /// How the decision was signed off, as the record carries it: a claim, not proof.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub signoff: serde_json::Value,
    /// verified | unverified | unsigned | invalid: of the deciding record; none when no record names the requirement.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
    /// Who signed, as the record claims; `verified` says the key behind it is trusted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signer: String,
}

impl Approval {
    /// Rejected, edited since, or approved but not by a verified signature: what `spec17 check-approvals` lists.
    pub fn fails_verify(&self) -> bool {
        matches!(self.state.as_str(), "changed" | "rejected")
            || (self.state == "approved" && self.signature != "verified")
    }

    pub fn how(&self) -> String {
        how(&self.via, &self.signoff)
    }
}

/// `via mcp (claude-code 2.1)`: the sign-off method, else the interface, and the MCP client when known.
fn how(via: &str, signoff: &serde_json::Value) -> String {
    let method = signoff["method"]
        .as_str()
        .filter(|m| !m.is_empty())
        .unwrap_or(via);
    let client = &signoff["client"];
    match client["name"].as_str() {
        Some(n) => format!(
            "via {method} ({n}{})",
            client["version"]
                .as_str()
                .map_or(String::new(), |v| format!(" {v}"))
        ),
        None => format!("via {method}"),
    }
}

/// One review of a requirement, for its history.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct Review {
    pub id: String,
    /// approve | reject | unapprove | comment
    pub decision: String,
    pub by: String,
    pub via: String,
    pub at: String,
    pub note: String,
    /// One of `SIGNATURES`.
    pub signature: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signer: String,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub signoff: serde_json::Value,
    /// It pinned the wording the requirement has now.
    pub current: bool,
    /// The level and text the review was made on, from the record.
    pub level: String,
    pub text: String,
}

impl Review {
    /// `2026-12-08 approve by Ada via cli (verified as ada@x): note (earlier wording)`
    pub fn text(&self) -> String {
        let sig = if self.signer.is_empty() {
            self.signature.clone()
        } else {
            format!("{} as {}", self.signature, self.signer)
        };
        let note = if self.note.is_empty() {
            String::new()
        } else {
            format!(": {}", self.note)
        };
        format!(
            "  {} {} by {} {} ({sig}){note}{}\n",
            self.at.get(..10).unwrap_or(&self.at),
            verb(&self.decision),
            self.by,
            how(&self.via, &self.signoff),
            if self.current {
                ""
            } else {
                " (earlier wording)"
            }
        )
    }
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct Removed {
    pub id: String,
    pub level: String,
    /// The text as it was approved.
    pub text: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ApprovalSummary {
    /// Of the approved requirements, how many hold each signature status (`SIGNATURES`).
    pub signatures: BTreeMap<String, usize>,
    pub approved: usize,
    pub changed: usize,
    pub unapproved: usize,
    pub rejected: usize,
    pub removed: Vec<Removed>,
    pub notes: Vec<String>,
}

impl ApprovalSummary {
    pub fn text(&self) -> String {
        let mut o = format!(
            "approvals: approved {} | changed {} | no decision {} | rejected {} | removed {}\n",
            self.approved,
            self.changed,
            self.unapproved,
            self.rejected,
            self.removed.len()
        );
        if self.approved > 0 {
            o += &format!(
                "  signatures of approved: {}\n",
                SIGNATURES
                    .map(|k| format!("{k} {}", self.signatures[k]))
                    .join(" | ")
            );
        }
        for r in &self.removed {
            o += &format!(
                "  removed after approval: {} {}\n",
                r.id,
                crate::report::chars(&r.text, 100)
            );
        }
        for n in &self.notes {
            o += &format!("note: {n}\n");
        }
        o
    }
}

/// One requirement a decision is about, as it would be recorded.
#[derive(Debug, Clone, Serialize)]
pub struct Pick {
    pub id: String,
    /// The state it has now.
    pub was: String,
    #[serde(flatten)]
    pub entry: Entry,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct Written {
    /// Repo-relative path of the new record.
    pub file: String,
    pub decision: String,
    pub at: String,
    pub by: String,
    pub via: String,
    /// A `.sig` was written beside it (CLI `--sign`).
    pub signed: bool,
    pub ids: Vec<String>,
}

impl Written {
    pub fn text(&self) -> String {
        format!(
            "{} {} requirement{} ({}{}): {}\n  -> {}\n",
            verb(&self.decision),
            self.ids.len(),
            if self.ids.len() == 1 { "" } else { "s" },
            self.via,
            if self.signed {
                ", signed"
            } else {
                ", unsigned"
            },
            crate::scan::ranges(&self.ids),
            self.file
        )
    }
}

impl Analysis {
    // (SCAN-45)
    /// The approval state of `id`; `None` when the repo has no records, or the ID is in no spec and no record names it.
    pub fn approval(&self, id: &str) -> Option<Approval> {
        if self.approvals.records.is_empty() {
            return None;
        }
        let spec = self.s.get(id);
        // (SCAN-45) an unapprove puts it back as if it was never decided
        let Some(r) = self
            .approvals
            .latest
            .get(id)
            .map(|&i| &self.approvals.records[i])
            .filter(|r| r.decision != "unapprove")
        else {
            return spec.map(|_| Approval {
                state: "unapproved".into(),
                at: String::new(),
                by: String::new(),
                via: String::new(),
                signoff: Default::default(),
                signature: String::new(),
                signer: String::new(),
            });
        };
        // (SCAN-45) once its deletion is committed, an approved requirement that is gone needs nothing more: only its history remains
        if spec.is_none() && r.decision == "approve" && !self.removal_pending(id) {
            return None;
        }
        // a reject or an approve pins wording: once it reads differently, a new review is due
        let state = match (spec, r.decision == "approve") {
            (None, true) => "removed",
            (None, false) => "rejected",
            (Some(s), approve)
                if r.requirements
                    .get(id)
                    .is_some_and(|e| e.digest == digest(s)) =>
            {
                if approve {
                    "approved"
                } else {
                    "rejected"
                }
            }
            _ => "changed",
        };
        Some(Approval {
            state: state.into(),
            at: r.at.clone(),
            by: r.by.clone(),
            via: r.via.clone(),
            signoff: r.signoff.clone(),
            signature: self.approvals.signature(r).into(),
            signer: r.signer.clone(),
        })
    }

    /// Whether an ID no spec defines was deleted only in the working tree: HEAD's spec files still define it. Always outside git or before the first commit.
    fn removal_pending(&self, id: &str) -> bool {
        self.approvals
            .uncommitted
            .get_or_init(|| self.head_spec_ids())
            .as_ref()
            .is_none_or(|ids| ids.contains(id))
    }

    /// The text the latest record approved, when it differs from what the spec says now.
    pub fn approved_text(&self, id: &str) -> Option<String> {
        let r = self
            .approvals
            .latest
            .get(id)
            .map(|&i| &self.approvals.records[i])?;
        let e = r.requirements.get(id).filter(|_| r.decision == "approve")?;
        self.s
            .get(id)
            .is_none_or(|s| digest(s) != e.digest)
            .then(|| e.text.clone())
    }

    /// How many comments name `id`.
    pub fn comments(&self, id: &str) -> usize {
        self.approvals.comments.get(id).copied().unwrap_or(0)
    }

    pub(crate) fn removed_review_digest(&self, id: &str) -> Option<String> {
        let r = &self.approvals.records[*self.approvals.latest.get(id)?];
        (r.decision != "unapprove").then(|| r.requirements[id].digest.clone())
    }

    // (SCAN-49) every review that names `id`, oldest first
    pub fn reviews(&self, id: &str) -> Vec<Review> {
        self.all_reviews().filter(|r| r.id == id).collect()
    }

    // (API-31) every review, oldest first (a record's requirements in ID order), narrowed to `id`, `decisions` (any of) and, with `current`, the wording read now
    pub fn review_list(
        &self,
        id: Option<&str>,
        decisions: &[String],
        current: bool,
    ) -> Result<Vec<Review>, String> {
        if let Some(bad) = decisions.iter().find(|d| !DECISIONS.contains(&d.as_str())) {
            return Err(decision_error(bad));
        }
        let id = id.map(str::to_uppercase);
        Ok(self
            .all_reviews()
            .filter(|r| {
                id.as_ref().is_none_or(|i| *i == r.id)
                    && (decisions.is_empty() || decisions.contains(&r.decision))
                    && (!current || r.current)
            })
            .collect())
    }

    fn all_reviews(&self) -> impl Iterator<Item = Review> {
        self.approvals.records.iter().flat_map(move |r| {
            r.requirements.iter().map(move |(id, e)| Review {
                id: id.clone(),
                decision: r.decision.clone(),
                by: r.by.clone(),
                via: r.via.clone(),
                at: r.at.clone(),
                note: r.note.clone(),
                signature: self.approvals.signature(r).into(),
                signer: r.signer.clone(),
                signoff: r.signoff.clone(),
                current: self.s.get(id).is_some_and(|s| digest(s) == e.digest),
                level: e.level.clone(),
                text: e.text.clone(),
            })
        })
    }

    /// Requirements of the specs (not reference docs), in ID order.
    fn reqs(&self) -> Vec<String> {
        sorted_ids(
            self.s
                .iter()
                .filter(|(_, s)| s.mark != "ref")
                .map(|(i, _)| i),
        )
    }

    /// `None` when there is nothing to show: no records and no unreadable file.
    pub fn approval_summary(&self) -> Option<ApprovalSummary> {
        let ap = &self.approvals;
        if ap.records.is_empty() && ap.notes.is_empty() {
            return None;
        }
        let mut sum = ApprovalSummary {
            signatures: SIGNATURES.map(|k| (k.to_string(), 0)).into(),
            approved: 0,
            changed: 0,
            unapproved: 0,
            rejected: 0,
            removed: vec![],
            notes: ap.notes.clone(),
        };
        for id in self.reqs() {
            let (state, sig) = self
                .approval(&id)
                .map_or(("unapproved".into(), String::new()), |a| {
                    (a.state, a.signature)
                });
            match state.as_str() {
                "approved" => {
                    sum.approved += 1;
                    *sum.signatures.entry(sig).or_default() += 1;
                }
                "changed" => sum.changed += 1,
                "rejected" => sum.rejected += 1,
                _ => sum.unapproved += 1,
            }
        }
        let mut gone: Vec<&String> = ap
            .latest
            .iter()
            .filter(|(id, i)| {
                !self.s.contains_key(*id)
                    && ap.records[**i].decision == "approve"
                    && self.removal_pending(id)
            })
            .map(|(id, _)| id)
            .collect();
        gone.sort_by_key(|i| id_key(i));
        sum.removed = gone
            .into_iter()
            .map(|id| {
                let e = &ap.records[ap.latest[id]].requirements[id];
                Removed {
                    id: id.clone(),
                    level: e.level.clone(),
                    text: e.text.clone(),
                }
            })
            .collect();
        Some(sum)
    }

    // (SCAN-47)
    /// What a review of `ids` (and, with `changed_only`, every unapproved or changed requirement) would record. Writes nothing.
    pub fn review_plan(
        &self,
        ids: &[String],
        changed_only: bool,
        decision: &str,
    ) -> Result<Vec<Pick>, String> {
        if !DECISIONS.contains(&decision) {
            return Err(decision_error(decision));
        }
        let mut want: Vec<String> = ids
            .iter()
            .map(|i| i.trim().to_uppercase())
            .filter(|i| !i.is_empty())
            .collect();
        if changed_only {
            if decision != "approve" {
                return Err("changed applies to approve".into());
            }
            want.extend(self.reqs().into_iter().filter(|i| {
                matches!(
                    self.approval(i)
                        .map_or("unapproved".into(), |a| a.state)
                        .as_str(),
                    "unapproved" | "changed"
                )
            }));
        }
        want.sort_by_key(|i| id_key(i));
        want.dedup();
        if want.is_empty() {
            return Err(format!("nothing to {decision}"));
        }
        want.into_iter()
            .map(|id| {
                let was = self
                    .approval(&id)
                    .map_or("unapproved".to_string(), |a| a.state);
                // the wording as it reads now; a removed requirement can only be reviewed as it was last decided
                let entry = match self.s.get(&id) {
                    Some(s) => Entry {
                        digest: digest(s),
                        level: s.level.clone(),
                        text: s.text.clone(),
                    },
                    None if decision != "approve" && was != "unapproved" => {
                        self.approvals.records[self.approvals.latest[&id]].requirements[&id].clone()
                    }
                    None => return Err(format!("{id}: not in specs")),
                };
                // (SCAN-47) only a decision can be withdrawn; a removed ID is cleared from the removed list this way
                if decision == "unapprove"
                    && !matches!(
                        was.as_str(),
                        "approved" | "changed" | "rejected" | "removed"
                    )
                {
                    return Err(format!("{id}: nothing to withdraw"));
                }
                Ok(Pick { id, was, entry })
            })
            .collect()
    }

    /// Write one record for `picks` (from `review_plan`), signed when `gate.sign`: a signing that fails leaves no record.
    pub fn record(
        &self,
        picks: &[Pick],
        decision: &str,
        gate: &Gate,
        note: &str,
    ) -> Result<Written, String> {
        if !self.p.confined(DIR) {
            return Err(format!("{DIR}: outside the repo"));
        }
        let who = |args: &[&str]| {
            self.p
                .git(args)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let (key, signer) = if gate.sign {
            let signer = who(&["config", "user.email"]);
            if signer.is_empty() {
                return Err("--sign: user.email is not set in git config (it names the signer in the signers file)".into());
            }
            (Some(signing_key(&self.p)?), signer)
        } else {
            (None, String::new())
        };
        let latest = self
            .approvals
            .records
            .iter()
            .filter_map(|r| Some((to_secs(&r.at)?, r)))
            .max_by_key(|(s, _)| *s);
        let last = latest.map(|(s, _)| s);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        // (SCAN-47) a record from the future (a wrong clock, or a forged one) would drag every later timestamp past it
        if let Some((s, r)) = latest
            && s > now + 86_400
        {
            return Err(format!(
                "{DIR}/{} is dated {}, more than a day ahead of this clock; fix the clock or that record. Nothing was recorded.",
                r.file, r.at
            ));
        }
        let at = to_utc(last.map_or(now, |l| now.max(l + 1))); // later than every record, so two decisions in a second keep their order
        let by = Some(who(&["config", "user.name"]))
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("USER").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "unknown".into());
        let record = Record {
            schema: 1,
            canonical: 2,
            bytes: Vec::new(),
            decision: decision.into(),
            by: by.clone(),
            signer,
            via: gate.via.into(),
            at: at.clone(),
            commit: who(&["rev-parse", "HEAD"]),
            note: note.into(),
            signoff: gate.signoff.clone(),
            requirements: picks
                .iter()
                .map(|p| (p.id.clone(), p.entry.clone()))
                .collect(),
            file: String::new(),
            sig: OnceCell::new(),
        };
        let body = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())? + "\n";
        let file = format!(
            "{DIR}/{}-{}.json",
            at.replace(['-', ':'], ""),
            &hex(Sha256::digest(&body))[..8]
        );
        let (dir, path) = (self.p.root.join(DIR), self.p.root.join(&file));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{DIR}: {e}"))?;
        publish(&path, body.as_bytes(), key.as_deref())?;
        Ok(Written {
            file,
            decision: decision.into(),
            at,
            by,
            via: gate.via.into(),
            signed: key.is_some(),
            ids: picks.iter().map(|p| p.id.clone()).collect(),
        })
    }

    // (SCAN-49) a comment needs its note and changes no state
    /// `review_plan` then `record`.
    pub fn review(
        &self,
        ids: &[String],
        changed_only: bool,
        decision: &str,
        gate: &Gate,
        note: &str,
    ) -> Result<Written, String> {
        self.review_checked(ids, changed_only, decision, gate, note, None)
    }

    pub fn review_checked(
        &self,
        ids: &[String],
        changed_only: bool,
        decision: &str,
        gate: &Gate,
        note: &str,
        expected_digest: Option<&str>,
    ) -> Result<Written, String> {
        let note = note.trim();
        if decision == "comment" && note.is_empty() {
            return Err("a comment needs a note".into());
        }
        if expected_digest.is_some() && (changed_only || ids.len() != 1) {
            return Err("expected_digest requires one explicit requirement ID".into());
        }
        let picks = self.review_plan(ids, changed_only, decision)?;
        if let Some(expected) = expected_digest
            && picks[0].entry.digest != expected
        {
            return Err(format!(
                "{}: wording changed. Reopen the requirement and review it again.",
                picks[0].id
            ));
        }
        self.record(&picks, decision, gate, note)
    }
}

// (API-29) Put the signature in place first. Readers discover reviews through the JSON file.
fn publish(path: &Path, body: &[u8], key: Option<&str>) -> Result<(), String> {
    let staging = path.with_extension("pending");
    let record = staging.join("review.json");
    let staged_sig = staging.join("review.json.sig");
    let sig = path.with_extension("json.sig");
    let path_error = |e| format!("{}: {e}", path.display());
    std::fs::create_dir(&staging).map_err(path_error)?;
    let result = (|| {
        std::fs::write(&record, body).map_err(path_error)?;
        if let Some(key) = key {
            let signed = Command::new("ssh-keygen")
                .args(["-Y", "sign", "-f", key, "-n", NAMESPACE])
                .arg(&record)
                .stdout(Stdio::null())
                .status();
            if !signed.as_ref().is_ok_and(|s| s.success()) {
                return Err(format!(
                    "--sign: ssh-keygen could not sign with {key} ({}); nothing was recorded",
                    signed.map_or_else(|e| e.to_string(), |s| s.to_string())
                ));
            }
            std::fs::hard_link(&staged_sig, &sig).map_err(path_error)?;
        }
        // A hard link publishes a complete file and refuses to overwrite an existing review.
        if let Err(e) = std::fs::hard_link(&record, path) {
            if key.is_some() {
                let _ = std::fs::remove_file(&sig);
            }
            return Err(path_error(e));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// `2026-12-07T20:10:00Z` from Unix seconds (days to civil date after Howard Hinnant).
fn to_utc(secs: u64) -> String {
    let (z, rem) = ((secs / 86400) as i64 + 719468, secs % 86400);
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    format!(
        "{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        yoe + era * 400 + (m <= 2) as i64,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The inverse of `to_utc`; `None` for any other shape.
fn to_secs(at: &str) -> Option<u64> {
    let n = |r: std::ops::Range<usize>| at.get(r)?.parse::<i64>().ok();
    if at.len() != 20 || !at.ends_with('Z') {
        return None;
    }
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    u64::try_from(days * 86400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[doc = "[SCAN-47]"]
    #[test]
    fn utc_round_trips() {
        for secs in [0, 951_782_400, 1_796_674_200, 4_102_444_799] {
            assert_eq!(to_secs(&to_utc(secs)), Some(secs));
        }
        assert_eq!(to_utc(1_796_674_200), "2026-12-07T20:10:00Z");
        assert_eq!(to_secs("garbage"), None);
    }
}
