//! What changed: the working tree against a git ref, or one commit, down to the requirement lines the diff hits, and the commits
//! that are not on a base branch. Evidence of edits, not of "done". Needs git; without it these say "not checked".
use crate::approvals::Approval;
use crate::report::{Analysis, Row, chars};
use crate::scan::{Project, Spec, id_key};
use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, rc::Rc, sync::LazyLock};

static HUNK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@").unwrap());
static HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@").unwrap());

/// The longest diff `file_diff` returns.
pub const DIFF_LINES: usize = 3000;

#[derive(Debug, Default, Clone)]
pub struct ChangeOpts {
    /// The git ref the working tree is compared with (HEAD when empty).
    pub reference: String,
    /// Explain this one commit (against its first parent) instead of the working tree.
    pub commit: String,
    /// Only what is staged (the index against `reference`).
    pub staged: bool,
    pub no_untracked: bool,
    /// Leave out changes that only touch whitespace.
    pub ignore_whitespace: bool,
    /// Also files `.aiignore`, `.spec17ignore` and `.agents` hide. Files git ignores are never listed.
    pub show_ignored: bool,
    /// Also files spec17 does not scan (kind `other`: lockfiles, UI code, …).
    pub show_all: bool,
    /// Only requirements whose spec, test or src lines changed (any of those given; `kinds`); being reached by a test does not count. Empty: all.
    pub kinds: Vec<String>,
}

// (SCAN-42)
/// The change kinds a filter names: `spec`, `test`, `src` (`code` is the same as `src`), each once, in that order.
pub fn kinds(names: &[String]) -> Result<Vec<String>, String> {
    let names: Vec<String> = names.iter().flat_map(|n| n.split(',')).map(|n| n.trim().to_ascii_lowercase()).filter(|n| !n.is_empty()).map(|n| if n == "code" { "src".into() } else { n }).collect();
    if let Some(bad) = names.iter().find(|n| !["spec", "test", "src"].contains(&n.as_str())) {
        return Err(format!("{bad}: expected spec, test or src"));
    }
    Ok(["spec", "test", "src"].into_iter().filter(|k| names.iter().any(|n| n == k)).map(String::from).collect())
}

impl ChangeOpts {
    /// What the diff is against: the ref, or the first parent of an explained commit.
    fn base(&self) -> String {
        if self.commit.is_empty() { self.reference().to_string() } else { format!("{}^", self.commit) }
    }

    /// Where a file that is gone may be read to see what it held: the base, and for an explained commit the commit itself (an added file).
    fn seen_at(&self) -> Vec<String> {
        if self.commit.is_empty() { vec![self.base()] } else { vec![self.base(), self.commit.clone()] }
    }

    fn reference(&self) -> &str {
        if self.reference.is_empty() { "HEAD" } else { &self.reference }
    }
}

/// A ref or sha that cannot be taken for a git option.
fn safe(r: &str) -> Result<&str, String> {
    if r.starts_with('-') || r.chars().any(|c| c.is_control() || c.is_whitespace()) { Err(format!("{r}: not a git ref")) } else { Ok(r) }
}

/// `git diff` (or `git show` for a commit) arguments; the caller adds paths after the final `--`.
fn diff_args(o: &ChangeOpts, extra: &[&str]) -> Result<Vec<String>, String> {
    let mut a: Vec<String> = if o.commit.is_empty() { vec!["diff".into()] } else { ["show", "--format=", "--first-parent", "-m"].map(String::from).to_vec() };
    // paths relative to the project (it may be a subfolder) and a/ b/ prefixes whatever the user's git config says
    a.extend(["--no-color", "--no-ext-diff", "-M", "--relative", "--src-prefix=a/", "--dst-prefix=b/"].map(String::from));
    a.extend(extra.iter().map(|s| s.to_string()));
    if o.commit.is_empty() {
        if o.staged {
            a.push("--cached".into());
        }
        a.push(safe(o.reference())?.into());
    } else {
        a.push(safe(&o.commit)?.into());
    }
    a.push("--".into());
    Ok(a)
}

/// A path as git prints it: quoted with C escapes when it holds a quote, backslash, tab, newline or other control byte.
pub(crate) fn unquote(s: &str) -> String {
    let Some(q) = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else { return s.to_string() };
    let (b, mut out, mut i) = (q.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] != b'\\' || i + 1 == b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        if b[i].is_ascii_digit() {
            let n = b[i..].iter().take(3).take_while(|c| (b'0'..=b'7').contains(c)).count();
            out.push(u8::from_str_radix(&q[i..i + n], 8).unwrap_or(0));
            i += n;
            continue;
        }
        out.push(match b[i] { b'a' => 7, b'b' => 8, b'f' => 12, b'n' => b'\n', b'r' => b'\r', b't' => b'\t', b'v' => 11, c => c });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ───────────────────────────── hunks ─────────────────────────────

/// One `-U0` hunk: where it lands in the new file, and the lines it removes and adds.
#[derive(Debug, Clone)]
pub struct Hunk {
    pub header: String,
    pub new_start: i64,
    pub new_len: i64,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

// (SCAN-16)
/// {new path: hunks} of a `-U0` diff. A deleted file is keyed by its old path. Lines inside a hunk are counted, so a removed line that
/// starts with `-- ` is not mistaken for a file header.
pub fn parse_hunks(diff: &str) -> IndexMap<String, Vec<Hunk>> {
    let (mut out, mut old, mut new): (IndexMap<String, Vec<Hunk>>, Option<String>, Option<String>) = (IndexMap::new(), None, None);
    let (mut rem_o, mut rem_n) = (0i64, 0i64);
    let mut cur: Option<(String, usize)> = None;
    for line in diff.lines() {
        if rem_o > 0 || rem_n > 0 {
            if let Some((p, k)) = &cur {
                let h = &mut out.get_mut(p).unwrap()[*k];
                if let Some(t) = line.strip_prefix('-') && rem_o > 0 {
                    rem_o -= 1;
                    h.removed.push(t.to_string());
                    continue;
                } else if let Some(t) = line.strip_prefix('+') && rem_n > 0 {
                    rem_n -= 1;
                    h.added.push(t.to_string());
                    continue;
                } else if line.starts_with('\\') {
                    continue;
                }
            }
            (rem_o, rem_n) = (0, 0);
        }
        if line.starts_with("diff ") {
            (old, new) = (None, None);
        } else if let Some(p) = line.strip_prefix("--- ") {
            old = unquote(p.trim_end()).strip_prefix("a/").map(str::to_owned);
        } else if let Some(p) = line.strip_prefix("+++ ") {
            new = unquote(p.trim_end()).strip_prefix("b/").map(str::to_owned);
        } else if let Some(m) = HUNK.captures(line) && let Some(path) = new.clone().or(old.clone()) {
            let num = |i: usize, d: i64| m.get(i).map_or(d, |x| x.as_str().parse().unwrap_or(d));
            (rem_o, rem_n) = (num(2, 1), num(4, 1));
            let v = out.entry(path.clone()).or_default();
            v.push(Hunk { header: line.to_string(), new_start: num(3, 0), new_len: rem_n, removed: vec![], added: vec![] });
            cur = Some((path, v.len() - 1));
        }
    }
    out
}

// ───────────────────────────── files ─────────────────────────────

#[derive(Debug, Clone)]
pub struct FileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub change: &'static str,
    pub stage: &'static str,
}

impl Project {
    fn run(&self, args: Vec<String>) -> Result<String, String> {
        self.git(&args.iter().map(String::as_str).collect::<Vec<_>>())
    }

    // (SCAN-10) git lists a symlink wherever it points; only one that stays inside is read
    fn untracked_text(&self, rel: &str) -> Option<String> {
        if !self.confined(rel) { return None; }
        std::fs::read_to_string(self.root.join(rel)).ok()
    }

    fn has_head(&self) -> bool {
        self.git(&["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
    }

    /// What `HEAD` stands for: before the first commit, git's empty tree.
    fn head_base(&self) -> Result<String, String> {
        if self.has_head() { return Ok("HEAD".into()); }
        // no stdin: the hash of an empty tree, whatever the repo's hash algorithm
        Ok(self.git(&["hash-object", "-t", "tree", "--stdin"])?.trim().to_string())
    }

    fn diff_args(&self, o: &ChangeOpts, extra: &[&str]) -> Result<Vec<String>, String> {
        if o.commit.is_empty() && o.reference() == "HEAD" {
            return diff_args(&ChangeOpts { reference: self.head_base()?, ..o.clone() }, extra);
        }
        diff_args(o, extra)
    }

    fn patch_hunks(&self, o: &ChangeOpts) -> Result<IndexMap<String, Vec<Hunk>>, String> {
        let mut extra = vec!["-U0"];
        if o.ignore_whitespace {
            extra.push("-w");
        }
        Ok(parse_hunks(&self.run(self.diff_args(o, &extra)?)?))
    }

    /// A rename across a preset's places: only one of its sides defines requirements (SCAN-55).
    fn crossed(&self, f: &FileChange) -> bool {
        self.cfg.sdd_style.is_some() && f.old_path.as_deref().is_some_and(|old| self.defines(old) != self.defines(&f.path))
    }

    // (SCAN-18)
    /// Every file the diff lists, as `change` (added, modified, deleted, renamed) and `stage` (staged, unstaged, both, untracked, or
    /// committed: the change is in HEAD or in the explained commit and the working tree has nothing to add). Hidden by the ignore files
    /// unless `show_ignored`; git-ignored files never appear.
    pub fn file_changes(&self, o: &ChangeOpts) -> Result<Vec<FileChange>, String> {
        let patch = if o.ignore_whitespace { Some(self.patch_hunks(o)?) } else { None };
        self.list_changes(o, patch.as_ref())
    }

    /// `file_changes` with the `-U0` hunks already parsed (`patch`, needed for `ignore_whitespace`), so a caller that wants both runs git once.
    fn list_changes(&self, o: &ChangeOpts, patch: Option<&IndexMap<String, Vec<Hunk>>>) -> Result<Vec<FileChange>, String> {
        let names = self.run(self.diff_args(o, &["--name-status"])?)?;
        let kept: Option<HashSet<&String>> = patch.filter(|_| o.ignore_whitespace).map(|p| p.keys().collect());
        let set = |a: &[&str]| self.git(a).unwrap_or_default().lines().map(unquote).collect::<HashSet<String>>();
        let (cached, unstaged) = if o.commit.is_empty() { (set(&["diff", "--cached", "--name-only", "--relative", &self.head_base()?, "--"]), set(&["diff", "--name-only", "--relative", "--"])) } else { Default::default() };
        let mut out = vec![];
        for l in names.lines() {
            let mut it = l.split('\t');
            let (Some(code), Some(first)) = (it.next(), it.next()) else { continue };
            let (old_path, path) = match it.next() {
                Some(n) if code.starts_with('R') || code.starts_with('C') => (Some(unquote(first)), unquote(n)),
                _ => (None, unquote(first)),
            };
            let change = match code.as_bytes()[0] { b'A' | b'C' => "added", b'D' => "deleted", b'R' => "renamed", _ => "modified" };
            if change == "modified" && kept.as_ref().is_some_and(|k| !k.contains(&path)) {
                continue;
            }
            let stage = if !o.commit.is_empty() { "committed" } else {
                match (cached.contains(&path), unstaged.contains(&path)) { (true, true) => "both", (true, false) => "staged", (false, true) => "unstaged", _ => "committed" }
            };
            out.push(FileChange { path, old_path, change, stage });
        }
        if o.commit.is_empty() && !o.staged && !o.no_untracked {
            for p in self.git(&["ls-files", "--others", "--exclude-standard"])?.lines() {
                out.push(FileChange { path: unquote(p), old_path: None, change: "added", stage: "untracked" });
            }
        }
        out.retain(|f| o.show_ignored || !self.ignored(&f.path));
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// `out` (the `-U0` hunks of the diff) plus one hunk of additions per untracked file, without what the ignore files hide.
    fn hunks(&self, o: &ChangeOpts, files: &[FileChange], mut out: IndexMap<String, Vec<Hunk>>) -> Result<IndexMap<String, Vec<Hunk>>, String> {
        for f in files.iter().filter(|f| f.stage == "untracked") {
            let added: Vec<String> = self.untracked_text(&f.path).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default();
            out.insert(f.path.clone(), vec![Hunk { header: format!("@@ -0,0 +1,{} @@", added.len()), new_start: 1, new_len: added.len() as i64, removed: vec![], added }]);
        }
        out.retain(|p, _| o.show_ignored || !self.ignored(p));
        Ok(out)
    }

    // (WEB-66)
    /// The checked-out branch; `None` on a detached HEAD or outside a git work tree.
    pub fn branch(&self) -> Option<String> {
        self.git(&["branch", "--show-current"]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    // (SCAN-20)
    /// The commits of `head` (HEAD) that are not on `base` (the first of main, master, origin/main, origin/master that exists when
    /// empty), newest first. Without a base, or when `head` is on it, the last `limit` commits of `head` (`on_base`).
    pub fn history(&self, base: &str, head: &str, limit: usize) -> Result<History, String> {
        let head = if head.is_empty() { "HEAD" } else { safe(head)? };
        if head == "HEAD" && !self.has_head() {
            let uncommitted = self.file_changes(&ChangeOpts::default())?.len();
            return Ok(History { base: None, head: head.into(), on_base: true, uncommitted, commits: vec![] });
        }
        let exists = |r: &str| self.git(&["rev-parse", "--verify", "-q", &format!("{r}^{{commit}}")]).is_ok();
        let base = if base.is_empty() { ["main", "master", "origin/main", "origin/master"].into_iter().find(|r| exists(r)).map(str::to_owned) } else { Some(safe(base)?.to_string()) };
        let list = |range: &str| -> Result<Vec<Commit>, String> {
            let lim = limit.to_string();
            Ok(self.git(&["log", "--format=%H%x1f%h%x1f%an%x1f%aI%x1f%s", "-n", &lim, range, "--"])?.lines().filter_map(|l| {
                let f: Vec<&str> = l.split('\u{1f}').collect();
                (f.len() == 5).then(|| Commit { sha: f[0].into(), short: f[1].into(), author: f[2].into(), date: f[3].into(), subject: f[4].into() })
            }).collect())
        };
        let mut commits = match &base { Some(b) => list(&format!("{b}..{head}"))?, None => vec![] };
        let on_base = commits.is_empty();
        if on_base {
            commits = list(head)?;
        }
        let uncommitted = if head == "HEAD" { self.file_changes(&ChangeOpts::default()).map_or(0, |f| f.len()) } else { 0 };
        Ok(History { base, head: head.into(), on_base, uncommitted, commits })
    }
}

/// `YYYY-MM-DD` (UTC) of a unix time.
fn ymd(t: i64) -> String {
    let z = t.div_euclid(86400) + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

// ───────────────────────────── what a hunk touches ─────────────────────────────

/// The last line of the `{ }` unit that starts at 1-based line `n`; `None` when there is no such unit (a language without braces).
/// Braces in string and char literals and in `//` comments do not count.
fn unit_end(ls: &[String], n: usize) -> Option<usize> {
    static LIT: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    // ponytail: per line, so a multi-line string with braces still miscounts; a real lexer if that shows up
    let lit = LIT.get_or_init(|| Regex::new(r#""(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)'|//.*"#).unwrap());
    let (mut depth, mut opened) = (0i32, false);
    for (k, l) in ls.iter().enumerate().skip(n - 1).take(400) {
        let l = lit.replace_all(l, "");
        depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
        opened = opened || l.contains('{');
        if depth < 0 || (opened && depth == 0) {
            return Some(k + 1);
        }
    }
    None
}

/// Where a requirement is touched: `role` spec (its bullet), test (a `[ID]` tag, with the test it tags) or src (a `// (ID)` citation,
/// with the code it sits on), and what the hunk did to it.
#[derive(Debug, Clone)]
pub struct Note {
    pub id: String,
    pub role: &'static str,
    pub action: &'static str,
    pub file: String,
    /// Where the touched bullet, tag or citation is on the new side (WEB-75); none for one that is gone or only reached by a test.
    pub line: Option<usize>,
    /// The removed bullet, for a requirement that is gone.
    text: Option<String>,
}

/// The distinct roles (spec, test, src, in that order) of the notes of one requirement.
pub fn roles_of<'a>(notes: impl Iterator<Item = &'a Note> + Clone, id: &str) -> Vec<String> {
    ["spec", "test", "src"].into_iter().filter(|r| notes.clone().any(|n| n.id == id && n.role == *r)).map(String::from).collect()
}

/// Which of spec, test and src a file is for the scanner. A file that is gone is judged by its path.
struct Kinds<'a> {
    p: &'a Project,
    specs: HashSet<String>,
    tests: HashSet<String>,
    src: HashSet<String>,
}

impl<'a> Kinds<'a> {
    fn of(p: &'a Project) -> Self {
        Kinds { p, specs: p.spec_files().iter().cloned().collect(), tests: p.test_files().iter().cloned().collect(), src: p.src_files().iter().cloned().collect() }
    }

    /// `at`: the refs a file that is gone is read at, to see whether it held requirements.
    fn roles(&self, f: &str, at: &[String]) -> Vec<&'static str> {
        let gone = !self.p.root.join(f).exists();
        let under = |d: &str| d == "." || f == d || f.starts_with(&format!("{d}/"));
        let ext = f.rsplit_once('.').is_some_and(|(_, x)| self.p.cfg.ext.iter().any(|y| y == x));
        let test = gone && ext && self.p.is_test_path(f);
        // (SCAN-55) with a preset the path alone says whether a gone file held requirements: its old content never does.
        let deleted_spec = gone && if self.p.cfg.sdd_style.is_some() {
            self.p.defines(f) || (f.ends_with(".md") && self.p.spec_paths().into_iter().any(|d| self.p.is_doc_dir(d) && under(d)))
        } else {
            f.ends_with(".md") && (self.p.spec_paths().into_iter().any(under) || at.iter().any(|r| self.p.git(&["show", &format!("{r}:./{f}")]).is_ok_and(|t| crate::scan::holds_requirement(&t, &self.p.cfg.default_level))))
        };
        [
            ("spec", self.specs.contains(f) || deleted_spec),
            ("test", self.tests.contains(f) || test),
            ("src", self.src.contains(f) || (gone && ext && !test && self.p.cfg.src.iter().any(|d| under(d)))),
        ].into_iter().filter(|(_, yes)| *yes).map(|(r, _)| r).collect()
    }

    /// `roles` of the new path, plus spec for a rename out of a preset's places: its old side held requirements (SCAN-55).
    fn of_change(&self, f: &FileChange, at: &[String]) -> Vec<&'static str> {
        let mut r = self.roles(&f.path, at);
        if !r.contains(&"spec") && self.p.cfg.sdd_style.is_some() && f.old_path.as_deref().is_some_and(|old| self.p.defines(old)) {
            r.insert(0, "spec");
        }
        r
    }
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ChangedFile {
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    /// What happened to it: added | modified | deleted | renamed
    pub change: String,
    /// Where: staged | unstaged | both (staged, then edited again) | untracked | committed (in the compared commits, nothing more in the working tree)
    pub stage: String,
    /// spec | test | src | other (a file spec17 does not scan)
    pub kind: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ReqNote {
    /// spec | test | src
    pub role: String,
    /// spec: added, edited, removed; test: tag added, changed, tag removed; src: citation added, changed, citation removed
    pub action: String,
    pub file: String,
    /// The first line in `file` this note is about: the bullet, tag or citation. None for a removed one, or a file only reached by a test.
    pub line: Option<usize>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct ReqChange {
    pub id: String,
    /// The requirement's bullet was removed and no spec defines it now.
    pub deleted: bool,
    /// The scanner's state now; `deleted` for a removed bullet, `unknown` for an ID only tests or code mention.
    pub state: String,
    pub level: String,
    pub text: String,
    pub priority: Option<String>,
    pub effort: Option<String>,
    pub file: String,
    pub line: usize,
    /// The approval state; only when the repo holds approval records.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<String>,
    /// The deciding record, including its signature, as on a status row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_details: Option<Approval>,
    /// How many comments name it; only when there are some.
    #[serde(skip_serializing_if = "crate::report::is_zero", default)]
    pub comments: usize,
    /// How it is touched: spec, test, src.
    pub changed: Vec<String>,
    pub notes: Vec<ReqNote>,
    /// The requirement as its spec reads on the base side, when its spec lines changed; none for an added one.
    pub before: Option<Spec>,
    /// The same on the new side (the working tree, the index with `staged`, or the explained commit); none for a removed one.
    pub after: Option<Spec>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct Changes {
    /// The ref the working tree is compared with; empty when one commit is explained.
    pub reference: String,
    pub commit: Option<String>,
    pub staged_only: bool,
    pub untracked: bool,
    pub files: Vec<ChangedFile>,
    /// Requirements the changes touch, down to the lines: a hunk in the bullet, in a test that carries its tag or in code its
    /// citation sits on (or the whole file when the language has no braces). Not proof they changed.
    pub requirements: Vec<ReqChange>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct HunkInfo {
    /// The `@@` line of the unified diff, or the rename target for a preset scope change.
    pub header: String,
    pub requirements: Vec<HunkReq>,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct HunkReq {
    pub id: String,
    pub role: String,
    pub action: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub change: String,
    pub stage: String,
    pub diff: String,
    /// What each hunk of `diff` touches.
    pub hunks: Vec<HunkInfo>,
}

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct Commit {
    pub sha: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct History {
    /// The branch the commits are not on; none when the repo has no main or master.
    pub base: Option<String>,
    pub head: String,
    /// There are no commits beyond the base: `commits` is the recent history of `head`.
    pub on_base: bool,
    /// Files with uncommitted changes (the working tree against HEAD).
    pub uncommitted: usize,
    /// Committed, newest first.
    pub commits: Vec<Commit>,
}

impl Analysis {
    /// The new-side text of a file: the working tree, the index (`staged`), or the explained commit.
    fn new_lines(&self, o: &ChangeOpts, f: &str) -> Rc<Vec<String>> {
        if o.commit.is_empty() && !o.staged {
            return if self.p.confined(f) { self.p.lines(f) } else { Default::default() };
        }
        Rc::new(self.p.git(&["show", &format!("{}:./{f}", o.commit)]).map(|t| crate::scan::clean(&t).lines().map(str::to_owned).collect()).unwrap_or_default())
    }

    /// The base-side text of a file, what the diff is against: the ref, or the first parent of an explained commit. Empty when the file is new.
    fn old_lines(&self, o: &ChangeOpts, f: &str) -> Vec<String> {
        self.p.git(&["show", &format!("{}:./{f}", o.base())]).map(|t| crate::scan::clean(&t).lines().map(str::to_owned).collect()).unwrap_or_default()
    }

    // (SCAN-45)
    /// The IDs HEAD's version of the spec files changed in the working tree defines; `None` outside git or before the first commit.
    pub(crate) fn head_spec_ids(&self) -> Option<HashSet<String>> {
        if !self.p.has_head() { return None; }
        let o = ChangeOpts::default();
        let files = self.p.file_changes(&o).ok()?;
        Some(self.spec_sides(&o, &files, &Kinds::of(&self.p))[0].keys().cloned().collect())
    }

    // (SCAN-41)
    /// {id: requirement} of the base side and of the new side of the changed spec files, taken together so a moved bullet keeps its pair.
    fn spec_sides(&self, o: &ChangeOpts, files: &[FileChange], kinds: &Kinds) -> [HashMap<String, Spec>; 2] {
        let mut sides: [HashMap<String, Spec>; 2] = Default::default();
        let mut weak_ids: [HashSet<String>; 2] = Default::default();
        let mut add = |side: usize, file: &str, ls: &[String]| {
            let gone = crate::scan::removed_lines(ls);
            for (i, l) in ls.iter().enumerate().filter(|(i, _)| !gone[*i]) {
                let Some(m) = self.p.line.head.captures(l).filter(|m| crate::scan::is_id(&m[1])) else { continue };
                if let Ok(s) = self.p.spec_at(file, ls, i + 1, &m) {
                    // ponytail: first definition wins, an OpenSpec change over its base as in `specs`; unchanged files are not read.
                    // (SCAN-51) A level-less line is a reference to a definition elsewhere, and an explicit one replaces it.
                    let (delta, weak) = (|p: &str| p.starts_with("openspec/changes/"), self.p.defaulted(ls, i + 1, &m));
                    let take = match sides[side].get(&s.id) {
                        None => true,
                        Some(_) if weak => false,
                        Some(was) => weak_ids[side].contains(&s.id) || (delta(&s.file) && !delta(&was.file)),
                    };
                    if take {
                        if weak { weak_ids[side].insert(s.id.clone()); } else { weak_ids[side].remove(&s.id); }
                        sides[side].insert(s.id.clone(), s);
                    }
                }
            }
        };
        for f in files.iter().filter(|f| kinds.of_change(f, &o.seen_at()).contains(&"spec")) {
            let old = f.old_path.as_deref().unwrap_or(&f.path);
            if self.p.defines(old) { add(0, old, &self.old_lines(o, old)); }
            if self.p.defines(&f.path) { add(1, &f.path, &self.new_lines(o, &f.path)); }
        }
        sides
    }

    /// The text of a removed bullet line: what follows the ID, minus the level that opens it.
    fn bullet_text(&self, line: &str) -> String {
        let rest = self.p.line.head.captures(line).map_or(line, |m| m.get(2).map_or(line, |r| r.as_str()));
        let lv = self.p.line.level.find(rest).map_or("", |m| m.as_str());
        chars(&crate::scan::lead(rest, lv), 160)
    }

    fn mentions(&self, file: &str, role: &str, line: &str) -> Vec<String> {
        match role {
            "spec" if self.p.defines(file) => self.p.line.head.captures(line).map(|m| m[1].to_string()).filter(|i| crate::scan::is_id(i)).into_iter().collect(),
            "spec" => vec![],
            "test" => self.p.tagged(line),
            _ => self.p.lang(file).comment_of(line).map(|c| self.p.rx.mention.captures_iter(c).map(|m| m[1].to_string()).filter(|i| crate::scan::is_id(i)).collect()).unwrap_or_default(),
        }
    }

    /// (id, first line, last line) of each requirement a line of the new side mentions: a bullet with its wrapped lines, or the
    /// tagged test / cited code unit (the whole file when it has no braces).
    fn units(&self, file: &str, role: &str, ls: &[String]) -> Vec<(String, usize, usize)> {
        let mut out = vec![];
        for (i, l) in ls.iter().enumerate() {
            let n = i + 1;
            for id in self.mentions(file, role, l) {
                let end = if role == "spec" {
                    if self.p.cfg.sdd_style.is_some() && self.p.line.head.captures(l).is_some_and(|m| self.p.spec_at(file, ls, n, &m).is_err()) {
                        continue;
                    }
                    self.p.line.block_end(ls, n)
                } else {
                    unit_end(ls, n).unwrap_or(ls.len())
                };
                out.push((id, n, end));
            }
        }
        out
    }

    // (SCAN-32)
    /// What each hunk of `file` does to the requirements it touches, per role of the file. `old` is the file on the base side: a
    /// requirement whose bullet, tagged test or cited code reads the same there once whitespace and wrapping are collapsed is not changed.
    fn hunk_notes(&self, file: &str, hs: &[Hunk], ls: &[String], old: &[String], roles: &[&'static str]) -> Vec<Vec<Note>> {
        let mut out: Vec<Vec<Note>> = vec![vec![]; hs.len()];
        // per ID, the words of all its units in order
        let sigs = |units: &[(String, usize, usize)], ls: &[String]| {
            let mut m: HashMap<String, String> = HashMap::new();
            for (id, a, b) in units {
                let e = m.entry(id.clone()).or_default();
                for w in ls[a - 1..*b].iter().flat_map(|l| l.split_whitespace()) {
                    e.push_str(w);
                    e.push(' ');
                }
                e.push('\n');
            }
            m
        };
        for &role in roles {
            let units = self.units(file, role, ls);
            let old_units = self.units(file, role, old);
            let (now, before) = (sigs(&units, ls), sigs(&old_units, old));
            let preset_spec = role == "spec" && self.p.cfg.sdd_style.is_some();
            let present: HashSet<&str> = units.iter().map(|u| u.0.as_str()).collect();
            let (added, changed, removed) = match role { "spec" => ("added", "edited", "removed"), "test" => ("tag added", "changed", "tag removed"), _ => ("citation added", "changed", "citation removed") };
            for (k, h) in hs.iter().enumerate() {
                let (lo, hi) = (h.new_start, h.new_start + h.new_len.max(1) - 1);
                let gone: IndexMap<String, String> = if preset_spec {
                    let start = HUNK.captures(&h.header).and_then(|m| m[1].parse::<i64>().ok()).unwrap_or(0);
                    let end = start + h.removed.len() as i64;
                    old_units.iter().filter(|(_, a, b)| if h.removed.is_empty() { (*a as i64) <= start && start < (*b as i64) } else { (*a as i64) < end && (*b as i64) >= start })
                        .map(|(id, a, _)| (id.clone(), old[*a - 1].trim().to_string())).collect()
                } else {
                    h.removed.iter().flat_map(|l| self.mentions(file, role, l).into_iter().map(|id| (id, l.trim().to_string()))).collect()
                };
                for (id, a, b) in &units {
                    let (a, b) = (*a as i64, *b as i64);
                    // a pure deletion (no new lines) sits between two lines: it touches only a unit that spans both
                    if (h.new_len > 0 && a <= hi && b >= lo) || (h.new_len == 0 && a <= h.new_start && b > h.new_start) {
                        let fresh = if preset_spec { !before.contains_key(id) } else { h.new_len > 0 && a >= lo && a <= hi && !gone.contains_key(id) };
                        if !fresh && before.get(id) == now.get(id) {
                            continue;
                        }
                        // (WEB-75) a new tag is itself; an edit belongs to the nearest tag above it, as a unit without braces runs to the end of the file
                        let line = if fresh { a } else { units.iter().filter(|u| u.0 == *id && (u.1 as i64) <= lo && u.2 as i64 >= lo).map(|u| u.1 as i64).max().unwrap_or(a) };
                        out[k].push(Note { id: id.clone(), role, action: if fresh { added } else { changed }, file: file.into(), line: Some(line as usize), text: None });
                    }
                }
                for (id, text) in gone.into_iter().filter(|(id, _)| !present.contains(id.as_str())) {
                    out[k].push(Note { id, role, action: removed, file: file.into(), line: None, text: Some(text) });
                }
            }
        }
        out
    }

    /// (SCAN-55) A rename across preset boundaries adds or removes every accepted requirement, even without content edits.
    fn crossed_notes(&self, o: &ChangeOpts, f: &FileChange) -> Vec<Note> {
        let added = self.p.defines(&f.path);
        let ls = if added { self.new_lines(o, &f.path).to_vec() } else { self.old_lines(o, f.old_path.as_deref().unwrap_or(&f.path)) };
        let gone = crate::scan::removed_lines(&ls);
        ls.iter().enumerate().filter(|(i, _)| !gone[*i]).filter_map(|(i, l)| {
            let m = self.p.line.head.captures(l).filter(|m| crate::scan::is_id(&m[1]))?;
            self.p.spec_at(&f.path, &ls, i + 1, &m).ok()?;
            let (action, line, text) = if added { ("added", Some(i + 1), None) } else { ("removed", None, Some(l.trim().to_string())) };
            Some(Note { id: m[1].to_string(), role: "spec", action, file: f.path.clone(), line, text })
        }).collect()
    }

    fn notes_of(&self, o: &ChangeOpts, files: &[FileChange], kinds: &Kinds, patch: IndexMap<String, Vec<Hunk>>) -> Result<Vec<Note>, String> {
        let mut out: Vec<Note> = files.iter().filter(|f| self.p.crossed(f)).flat_map(|f| self.crossed_notes(o, f)).collect();
        for (f, hs) in self.p.hunks(o, files, patch)? {
            let mut roles = kinds.roles(&f, &o.seen_at());
            let change = files.iter().find(|x| x.path == f);
            if change.is_some_and(|f| self.p.crossed(f)) {
                roles.retain(|r| *r != "spec");
            }
            if !roles.is_empty() {
                let old = self.old_lines(o, change.and_then(|x| x.old_path.as_deref()).unwrap_or(&f));
                out.extend(self.hunk_notes(&f, &hs, &self.new_lines(o, &f), &old, &roles).into_iter().flatten());
            }
        }
        Ok(out)
    }

    /// The notes of a change set (what `status changed` maps to requirements).
    pub(crate) fn change_notes(&self, o: &ChangeOpts) -> Result<Vec<Note>, String> {
        let patch = self.p.patch_hunks(o)?;
        let files = self.p.list_changes(o, Some(&patch))?;
        self.notes_of(o, &files, &Kinds::of(&self.p), patch)
    }

    // (SCAN-30)
    /// Per line of `file` (index = line - 1): the commit that last changed it and its author time; `None` for a line not committed yet.
    /// By `git blame --line-porcelain`: a header is `<sha> <orig> <final> [<count>]`, the content line starts with a tab.
    fn blame_lines(&self, file: &str) -> Result<Vec<Option<(Rc<Commit>, i64)>>, String> {
        let out = self.p.git(&["blame", "--line-porcelain", "--", file])?;
        let (mut by, mut order, mut cur): (HashMap<&str, (Commit, i64)>, Vec<&str>, &str) = Default::default();
        for l in out.lines() {
            let sha = l.split(' ').next().unwrap_or("");
            // SHA-1 or SHA-256 object ids
            if !l.starts_with('\t') && matches!(sha.len(), 40 | 64) && l.as_bytes().get(sha.len()) == Some(&b' ') && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                cur = sha;
                by.entry(cur).or_insert_with(|| (Commit { sha: cur.into(), short: cur[..7].into(), author: String::new(), date: String::new(), subject: String::new() }, 0));
                order.push(cur);
            } else if let Some((c, t)) = by.get_mut(cur) {
                if let Some(a) = l.strip_prefix("author ") {
                    c.author = a.into();
                } else if let Some(m) = l.strip_prefix("summary ") {
                    c.subject = m.into();
                } else if let Some(x) = l.strip_prefix("author-time ") {
                    *t = x.parse().unwrap_or(0);
                    c.date = ymd(*t);
                }
            }
        }
        let by: HashMap<&str, (Rc<Commit>, i64)> = by.into_iter().map(|(h, (c, t))| (h, (Rc::new(c), t))).collect();
        Ok(order.into_iter().map(|h| (!h.bytes().all(|b| b == b'0')).then(|| by[h].clone())).collect())
    }

    // (SCAN-30)
    /// {requirement ID: the newest commit that touched its lines}, by `git blame` of each spec file. A requirement with a line not
    /// committed yet, or in a file git does not know, is left out: it has no commit to review.
    pub fn blame_commits(&self) -> Result<IndexMap<String, Commit>, String> {
        if !self.p.has_head() {
            // no first commit yet: nothing to attribute; outside git: an error, so it reads as not checked
            return self.p.git(&["rev-parse", "--git-dir"]).map(|_| IndexMap::new());
        }
        let mut by_file: IndexMap<&str, Vec<&crate::scan::Spec>> = IndexMap::new();
        for s in self.s.values().filter(|s| s.mark != "ref") {
            by_file.entry(s.file.as_str()).or_default().push(s);
        }
        // blame fails on a file git does not know, and one new spec must not take the others' commits with it
        let tracked = self.p.git(&["ls-files", "-z"])?;
        let tracked: HashSet<&str> = tracked.split('\0').collect();
        let mut out = IndexMap::new();
        for (file, specs) in by_file.into_iter().filter(|(f, _)| tracked.contains(f)) {
            let lines = self.blame_lines(file)?;
            for s in specs {
                let span: Option<Vec<_>> = lines.get(s.line - 1..s.end.min(lines.len())).unwrap_or_default().iter().map(|l| l.as_ref()).collect();
                if let Some(c) = span.and_then(|v| v.into_iter().max_by_key(|(_, t)| *t)) {
                    out.insert(s.id.clone(), (*c.0).clone());
                }
            }
        }
        Ok(out)
    }

    // (SCAN-31)
    /// {line: the commit that last changed it} for the given lines of a scanned spec, test or source file. A line not committed yet is left out.
    /// ponytail: one line is what a test reference has (its tag or name line), so an edit to the test body elsewhere is not seen.
    pub fn blame_at(&self, path: &str, lines: &[usize]) -> Result<IndexMap<usize, Commit>, String> {
        if ![self.p.spec_files(), self.p.test_files(), self.p.src_files()].iter().any(|fs| fs.iter().any(|f| f == path)) {
            return Err(format!("{path}: not a scanned file"));
        }
        let all = self.blame_lines(path)?;
        Ok(lines.iter().filter_map(|&n| Some((n, (*all.get(n.checked_sub(1)?)?.as_ref()?.0).clone()))).collect())
    }

    // (SCAN-20)
    /// `Project::history` without the commits that change no file the filters in `o` show (whitespace, ignored, unscanned), as `changes` lists them.
    pub fn history(&self, base: &str, head: &str, limit: usize, o: &ChangeOpts) -> Result<History, String> {
        let mut h = self.p.history(base, head, limit)?;
        let kinds = Kinds::of(&self.p);
        let shows = |f: &FileChange, sha: &str| (o.show_ignored || !self.p.ignored(&f.path)) && (o.show_all || !kinds.of_change(f, &[format!("{sha}^"), sha.to_string()]).is_empty());
        if o.ignore_whitespace {
            // `--name-status` does not honour `-w`, so this needs a patch per commit
            h.commits.retain(|c| {
                let o = ChangeOpts { commit: c.sha.clone(), ..o.clone() };
                self.p.file_changes(&o).is_ok_and(|fs| fs.iter().any(|f| shows(f, &c.sha)))
            });
        } else if !h.commits.is_empty() {
            // one `git log` for all of them
            let mut a = vec!["log", "--no-walk=unsorted", "--format=%x1e%H", "--diff-merges=first-parent", "--name-status", "-M", "--relative"];
            a.extend(h.commits.iter().map(|c| c.sha.as_str()));
            a.push("--");
            let log = self.p.git(&a)?;
            let kept: HashSet<&str> = log.split('\u{1e}').filter_map(|block| {
                let mut ls = block.lines();
                let sha = ls.next()?;
                ls.filter_map(|l| {
                    let mut names = l.split_once('\t')?.1.split('\t').map(unquote);
                    let first = names.next()?;
                    let (old_path, path) = match names.next() { Some(n) => (Some(first), n), None => (None, first) };
                    Some(FileChange { path, old_path, change: "modified", stage: "committed" })
                }).any(|f| shows(&f, sha)).then_some(sha)
            }).collect();
            h.commits.retain(|c| kept.contains(c.sha.as_str()));
        }
        Ok(h)
    }

    // (SCAN-18)
    /// What the working tree (or one commit) changed: the files, and the requirements the changed lines touch.
    pub fn changes(&self, o: &ChangeOpts) -> Result<Changes, String> {
        let patch = self.p.patch_hunks(o)?;
        let (files, kinds) = (self.p.list_changes(o, Some(&patch))?, Kinds::of(&self.p));
        let mut notes = self.notes_of(o, &files, &kinds, patch)?;
        // (SCAN-22) a changed source file that a requirement's tagged tests reach in the index: it may be affected though nothing there cites it
        if let Some(links) = &self.links {
            for f in files.iter().filter(|f| kinds.roles(&f.path, &o.seen_at()).contains(&"src")) {
                let mut reached: Vec<&String> = links.iter().filter(|(_, fs)| fs.contains(&f.path)).map(|(id, _)| id).collect();
                reached.sort_by_key(|i| id_key(i));
                for id in reached {
                    if !notes.iter().any(|n| n.id == *id && n.file == f.path) {
                        notes.push(Note { id: id.clone(), role: "src", action: "reached by a test", file: f.path.clone(), line: None, text: None });
                    }
                }
            }
        }
        let mut by_id: HashMap<&str, Vec<&Note>> = HashMap::new();
        for n in &notes {
            by_id.entry(n.id.as_str()).or_default().push(n);
        }
        let mut ids: Vec<&str> = by_id.keys().copied().collect();
        ids.sort_by_key(|i| id_key(i));
        // (SCAN-42) its own lines changed in one of the kinds asked for
        if !o.kinds.is_empty() {
            ids.retain(|id| by_id[id].iter().any(|n| n.action != "reached by a test" && o.kinds.iter().any(|k| k == n.role)));
        }
        let [mut before, mut after] = self.spec_sides(o, &files, &kinds);
        let requirements = ids.into_iter().map(|id| {
            let mine = &by_id[id];
            let mut seen = HashSet::new();
            let notes = mine.iter().filter(|n| seen.insert((n.role, n.action, &n.file))).map(|n| ReqNote { role: n.role.into(), action: n.action.into(), file: n.file.clone(), line: n.line }).collect();
            let changed = roles_of(mine.iter().copied(), id);
            // only a requirement whose spec lines changed carries its two sides
            let (before, after) = if changed.iter().any(|r| r == "spec") { (before.remove(id), after.remove(id)) } else { (None, None) };
            if self.s.contains_key(id) {
                let Row { state, level, text, priority, effort, file, line, approval, comments, .. } = self.requirement_row(id);
                return ReqChange { id: id.into(), deleted: false, state, level, text, priority, effort, file, line, approval: approval.as_ref().map(|a| a.state.clone()), approval_details: approval, comments, changed, notes, before, after };
            }
            let gone = mine.iter().find(|n| n.role == "spec" && n.action == "removed");
            let approval = self.approval(id);
            ReqChange {
                id: id.into(), deleted: gone.is_some(), state: if gone.is_some() { "deleted" } else { "unknown" }.into(), level: String::new(),
                text: gone.and_then(|n| n.text.as_deref()).map(|t| self.bullet_text(t)).unwrap_or_default(), priority: None, effort: None, file: gone.map(|n| n.file.clone()).unwrap_or_default(), line: 0, approval: approval.as_ref().map(|a| a.state.clone()), approval_details: approval, comments: self.comments(id), changed, notes, before, after,
            }
        }).collect();
        let files = files.into_iter().filter_map(|f| {
            let r = kinds.of_change(&f, &o.seen_at());
            let kind = ["spec", "test", "src"].into_iter().find(|k| r.contains(k)).unwrap_or("other");
            (o.show_all || kind != "other").then(|| ChangedFile { path: f.path, old_path: f.old_path, change: f.change.into(), stage: f.stage.into(), kind: kind.into() })
        }).collect();
        Ok(Changes { reference: if o.commit.is_empty() { o.reference().into() } else { String::new() }, commit: (!o.commit.is_empty()).then(|| o.commit.clone()), staged_only: o.staged && o.commit.is_empty(), untracked: o.commit.is_empty() && !o.staged && !o.no_untracked, files, requirements })
    }

    // (SCAN-19)
    /// The unified diff of one file `file_changes` lists (a rename shows both paths), cut at `DIFF_LINES` lines, and what each of its
    /// hunks touches. Any other path is refused, so the diff cannot be used to read other files.
    pub fn file_diff(&self, path: &str, o: &ChangeOpts) -> Result<FileDiff, String> {
        self.file_diff_in(path, o, &self.p.file_changes(o)?)
    }

    /// `file_diff` with the file listing of `o` already in hand, for a caller that diffs many files of one change set.
    pub fn file_diff_in(&self, path: &str, o: &ChangeOpts, files: &[FileChange]) -> Result<FileDiff, String> {
        let kinds = Kinds::of(&self.p);
        let f = files.iter().find(|f| f.path == path && (o.show_all || !kinds.of_change(f, &o.seen_at()).is_empty())).ok_or_else(|| format!("{path}: not a changed file"))?.clone();
        let paths: Vec<String> = f.old_path.iter().cloned().chain([f.path.clone()]).collect();
        let text = if f.stage == "untracked" {
            match self.p.untracked_text(path) {
                Some(t) => format!("--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{} @@\n{}", t.lines().count(), t.lines().map(|l| format!("+{l}\n")).collect::<String>()),
                None => format!("Binary or unreadable file {path}\n"),
            }
        } else {
            let mut a = self.p.diff_args(o, if o.ignore_whitespace { &["-w"] } else { &[] })?;
            a.extend(paths.clone());
            self.p.run(a)?
        };
        // the same file at -U0 says what each hunk touches; a context hunk takes the notes of the -U0 hunks that start inside it
        let mut z = self.p.diff_args(o, if o.ignore_whitespace { &["-U0", "-w"] } else { &["-U0"] })?;
        z.extend(paths);
        let zero = if f.stage == "untracked" { self.p.hunks(o, std::slice::from_ref(&f), IndexMap::new())?.shift_remove(path).unwrap_or_default() } else { parse_hunks(&self.p.run(z)?).shift_remove(path).unwrap_or_default() };
        let mut roles = kinds.roles(path, &o.seen_at());
        let crossed = self.p.crossed(&f);
        if crossed { roles.retain(|r| *r != "spec"); }
        let notes = if roles.is_empty() { vec![vec![]; zero.len()] } else { self.hunk_notes(path, &zero, &self.new_lines(o, path), &self.old_lines(o, f.old_path.as_deref().unwrap_or(path)), &roles) };
        let mut hunks: Vec<(i64, i64, HunkInfo)> = text.lines().filter(|l| l.starts_with("@@")).filter_map(|l| {
            let m = HEADER.captures(l)?;
            let (s, n): (i64, i64) = (m[1].parse().ok()?, m.get(2).map_or(1, |x| x.as_str().parse().unwrap_or(1)));
            Some((s, s + n.max(1), HunkInfo { header: l.to_string(), requirements: vec![] }))
        }).collect();
        for (h, ns) in zero.iter().zip(notes) {
            if let Some((.., info)) = hunks.iter_mut().find(|(s, e, _)| h.new_start >= *s && h.new_start <= *e) {
                for n in ns {
                    if !info.requirements.iter().any(|r| r.id == n.id && r.role == n.role && r.action == n.action) {
                        info.requirements.push(HunkReq { id: n.id, role: n.role.into(), action: n.action.into() });
                    }
                }
            }
        }
        let more = text.lines().count().saturating_sub(DIFF_LINES);
        let mut diff: String = text.lines().take(DIFF_LINES).map(|l| format!("{l}\n")).collect();
        if more > 0 {
            diff += &format!("… {more} more lines\n");
        }
        let mut hunks: Vec<HunkInfo> = hunks.into_iter().map(|h| h.2).collect();
        // Scope changes belong to the rename itself, including when Git has no content hunk.
        if crossed && let Some(header) = text.lines().find(|l| l.starts_with("rename to ")) {
            let mut seen = HashSet::new();
            let requirements = self.crossed_notes(o, &f).into_iter().filter(|n| seen.insert(n.id.clone()))
                .map(|n| HunkReq { id: n.id, role: n.role.into(), action: n.action.into() }).collect();
            hunks.insert(0, HunkInfo { header: header.into(), requirements });
        }
        Ok(FileDiff { path: f.path, old_path: f.old_path, change: f.change.into(), stage: f.stage.into(), diff, hunks })
    }
}

// ───────────────────────────── text ─────────────────────────────

impl Changes {
    pub fn text(&self) -> String {
        let what = match &self.commit {
            Some(c) => format!("commit {c}"),
            None => format!("{} ({})", self.reference, if self.staged_only { "staged" } else if self.untracked { "staged, unstaged and untracked" } else { "staged and unstaged" }),
        };
        let mut out = format!("changes in {what}: {} files, {} requirements touched\n", self.files.len(), self.requirements.len());
        for f in &self.files {
            out += &format!("  {:<8} {:<9} {:<5} {}{}\n", f.change, f.stage, f.kind, f.path, f.old_path.as_ref().map_or(String::new(), |o| format!(" (from {o})")));
        }
        for r in &self.requirements {
            let approval = r.approval.as_ref().filter(|a| !matches!(a.as_str(), "approved" | "unapproved")).map_or(String::new(), |a| format!(" [approval: {a}]"));
            out += &format!("{} {:<8} {}:{} [changed: {}]{approval}  {}\n", r.id, r.state, r.file, r.line, r.changed.join(","), chars(&r.text, 100));
            for n in &r.notes {
                out += &format!("    {} {}: {}\n", n.role, n.action, n.file);
            }
        }
        out += "Evidence, not truth: a changed line may touch a requirement; it does not say the requirement is done.\n";
        out
    }
}

impl FileDiff {
    /// The diff, with a line under each hunk header per requirement it touches: what happened, and what it says.
    pub fn text(&self, a: &Analysis) -> String {
        let mut out = String::new();
        for l in self.diff.lines() {
            out += l;
            out.push('\n');
            if let Some(h) = self.hunks.iter().find(|h| h.header == l && !h.requirements.is_empty()) {
                let mut by: IndexMap<&str, Vec<String>> = IndexMap::new();
                for r in &h.requirements {
                    by.entry(&r.id).or_default().push(format!("{} {}", r.role, r.action));
                }
                for (id, what) in by {
                    out += &format!("  ↳ {id} {}{}\n", what.join(", "), a.snippet(id));
                }
            }
        }
        out
    }
}

impl History {
    pub fn text(&self) -> String {
        let mut out = match (&self.base, self.on_base) {
            (Some(b), false) => format!("{} commits on {} that are not on {b}; {} files uncommitted\n", self.commits.len(), self.head, self.uncommitted),
            (b, _) => format!("{} is on {}: recent commits; {} files uncommitted\n", self.head, b.as_deref().unwrap_or("(no main or master found)"), self.uncommitted),
        };
        for c in &self.commits {
            out += &format!("{} {} {}  {}\n", c.short, c.date.get(..10).unwrap_or(&c.date), c.author, c.subject);
        }
        out
    }
}
