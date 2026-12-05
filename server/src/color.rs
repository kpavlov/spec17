//! Colour for the CLI's text (API-26). Only wraps parts of finished text in escape codes, never changes a character,
//! so MCP and the renderers in `core` know nothing about it. Paint only when the output stream supports colour.
use anstyle::{AnsiColor, Style};

const RED: Style = AnsiColor::Red.on_default().bold();
const GREEN: Style = AnsiColor::Green.on_default();
const YELLOW: Style = AnsiColor::Yellow.on_default().bold();
const CYAN: Style = AnsiColor::Cyan.on_default();
const BOLD: Style = Style::new().bold();
const DIM: Style = Style::new().dimmed();

fn wrap(s: &str, style: Style) -> String {
    format!("{style}{s}{style:#}")
}

/// What happened to a file or a requirement's line: `added`, `removed`, `tag added`, `reached by a test`, …
fn action_style(action: &str) -> Style {
    if action.ends_with("added") { GREEN }
    else if action.ends_with("removed") || action == "deleted" { RED }
    else if action == "reached by a test" { DIM }
    else { YELLOW }
}

/// `  modified unstaged  spec  specs/a.md`, a changed file of `changes`.
fn file_row(l: &str) -> Option<String> {
    let rest = l.strip_prefix("  ")?;
    let (change, rest) = rest.split_once(' ')?;
    if !["added", "modified", "deleted", "renamed"].contains(&change) { return None; }
    let stage = rest.split_whitespace().next().filter(|s| ["staged", "unstaged", "both", "untracked", "committed"].contains(s))?;
    Some(format!("  {} {}", wrap(change, action_style(change)), rest.replacen(stage, &wrap(stage, DIM), 1)))
}

/// `    src citation added: path`, why `changes` lists a requirement.
fn note_row(l: &str) -> Option<String> {
    let (note, file) = l.strip_prefix("    ")?.split_once(": ")?;
    let (role, action) = note.split_once(' ').filter(|(r, _)| ["spec", "test", "src"].contains(r))?;
    Some(format!("    {role} {}: {file}", wrap(action, action_style(action))))
}

/// `DEM-01`, `REQ_003.2`: capitals, `-` or `_`, ending in a digit.
fn is_id(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_uppercase()) && t.ends_with(|c: char| c.is_ascii_digit()) && t.contains(['-', '_'])
        && t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "-_.".contains(c))
}

/// `path/file.rs:12`, `path:3-9`, or a URL.
fn is_location(t: &str) -> bool {
    t.starts_with("http://") || t.starts_with("https://") || t.rsplit_once(':').is_some_and(|(f, n)| !f.is_empty() && n.starts_with(|c: char| c.is_ascii_digit()))
}

/// Colours the run of IDs, verdicts and locations a line opens with; returns it and the untouched rest (the text).
fn opening(l: &str) -> (String, &str) {
    let (mut out, mut rest) = (String::new(), l);
    loop {
        let word = rest.trim_start_matches(' ');
        out += &rest[..rest.len() - word.len()];
        let t = &word[..word.find(' ').unwrap_or(word.len())];
        let bare = t.trim_end_matches([':', ',']);
        let style = if is_id(bare) { BOLD }
            else if is_location(bare) { CYAN }
            else if ["NO-TEST", "NO-LINK", "UNLINKED"].contains(&t) { RED }
            else if ["test:", "cite:", "*"].contains(&t) { DIM }
            else if t == "issue:" || t == "setup" { YELLOW }
            else if ["MUST", "SHOULD", "MAY", "SHALL", "dashboard", "mcp", "workspace", "skill", "next"].contains(&t) { BOLD }
            else { return (out, word) };
        out += &wrap(t, style);
        rest = &word[t.len()..];
    }
}

/// `abc1234 2026-01-31 author  subject`, a commit of `history`.
fn commit_row(l: &str) -> Option<String> {
    let (sha, rest) = l.split_once(' ').filter(|(s, _)| s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit()))?;
    let (date, rest) = rest.split_once(' ').filter(|(d, _)| d.len() == 10 && d.as_bytes()[4] == b'-')?;
    Some(format!("{} {} {rest}", wrap(sha, YELLOW), wrap(date, DIM)))
}

/// `specs/a   1/3 tested | src-only: … | none: …`, a spec file of the `status` summary.
fn summary_row(l: &str) -> Option<String> {
    let (name, rest) = l.split_once(' ').filter(|(n, _)| !n.is_empty() && *n != "TOTAL")?;
    let counts = rest.trim_start_matches(' ');
    counts.split_once(" tested").filter(|(n, _)| n.split_once('/').is_some_and(|(a, b)| a.parse::<usize>().is_ok() && b.parse::<usize>().is_ok()))?;
    let counts_len = counts.len();
    let counts = counts.replace("src-only:", &wrap("src-only:", YELLOW)).replace("none:", &wrap("none:", RED));
    // the padding after the name, plus the space `split_once` took
    let pad = " ".repeat(l.len() - name.len() - counts_len);
    Some(format!("{}{pad}{counts}", wrap(name, CYAN)))
}

/// `  file.rs  97 lines: Name:1-20`, a file of `uncovered`.
fn unit_file_row(l: &str) -> Option<String> {
    let (file, rest) = l.strip_prefix("  ")?.split_once("  ").filter(|(f, _)| !f.is_empty() && !f.starts_with(' '))?;
    rest.split_once(" lines: ").filter(|(n, _)| n.parse::<usize>().is_ok())?;
    Some(format!("  {}  {rest}", wrap(file, CYAN)))
}

/// `ID state    file:line [flags]  text`, a requirement of `changes` and of a `status` listing. The text stays plain.
fn requirement_row(l: &str) -> Option<String> {
    let (id, rest) = l.split_once(' ').filter(|(id, _)| is_id(id))?;
    let state = rest.split_whitespace().next()?;
    let style = match state {
        "tested" => GREEN,
        "src-only" => YELLOW,
        "none" | "deleted" => RED,
        "manual" => CYAN,
        "later" | "ref" | "unknown" => DIM,
        _ => return None,
    };
    let rest = rest.strip_prefix(state)?;
    let after = rest.trim_start_matches(' ');
    let pad = &rest[..rest.len() - after.len()];
    let (head, text) = after.split_at(after.find("  ").unwrap_or(after.len()));
    let (location, flags) = head.split_at(head.find(" [").unwrap_or(head.len()));
    let flags: String = flags.split_inclusive(']').map(|f| {
        let flag = f.trim_start();
        let style = if flag.contains("NO-") { RED } else { YELLOW };
        format!("{}{}", &f[..f.len() - flag.len()], wrap(flag, style))
    }).collect();
    Some(format!("{} {}{pad}{}{flags}{text}", wrap(id, BOLD), wrap(state, style), wrap(location, CYAN)))
}

fn line(l: &str) -> String {
    if let Some(row) = requirement_row(l).or_else(|| file_row(l)).or_else(|| note_row(l)).or_else(|| commit_row(l)).or_else(|| summary_row(l)).or_else(|| unit_file_row(l)) {
        return row;
    }
    let t = l.trim_start();
    if t.starts_with("-> ") || t.starts_with("next:") || t.starts_with("next ") || t.starts_with("… ") || t.starts_with("Evidence, not truth") {
        return wrap(l, DIM);
    }
    if t.starts_with("note:") || l.contains(" cite IDs not in specs: ") || l.starts_with("spec issues (") {
        return wrap(l, YELLOW);
    }
    if l == "SDD STATUS" || l == "spec17 doctor" || l.starts_with("spec17 ") || l.starts_with("TOTAL ") || l.starts_with("changes in ")
        // headers of `trace`, `history`, `overlap` and `uncovered`
        || ["tests:", "linked from:", "  cites:"].contains(&l) || l.starts_with("source cites (") || l.starts_with("related code (")
        || l.contains(" declarations are covered by ") || l.contains(" have no requirement (") || l.contains("; ") && l.ends_with(" files uncommitted")
    {
        return wrap(l, BOLD);
    }
    // report sections: `[title] 3` is a finding, `[title] none` is not
    if l.starts_with('[') && let Some((title, rest)) = l.split_once("] ") {
        return format!("{} {}", wrap(&format!("{title}]"), BOLD), wrap(rest, if rest == "none" { GREEN } else { YELLOW }));
    }
    // doctor checks
    for (tag, style) in [("ok  ", GREEN), ("info", CYAN), ("warn", YELLOW), ("FAIL", RED)] {
        if let Some(rest) = l.strip_prefix("  ").and_then(|x| x.strip_prefix(tag)).filter(|x| x.starts_with("  ")) {
            return format!("  {}{rest}", wrap(tag, style));
        }
    }
    let (head, rest) = opening(l);
    // verdict words. ponytail: matched anywhere, so a requirement text that quotes one is coloured too
    head + &["NO-TEST", "NO-LINK", "NO TEST", "UNLINKED"].iter().fold(rest.to_string(), |l, w| l.replace(w, &wrap(w, RED)))
}

fn lines(text: &str, f: impl Fn(&str) -> String) -> String {
    text.split_inclusive('\n').map(|l| match l.strip_suffix('\n') {
        Some(l) => f(l) + "\n",
        None => f(l),
    }).collect()
}

pub fn paint_error(text: &str) -> String {
    lines(text, |l| wrap(l, RED))
}

pub fn paint(text: &str) -> String {
    lines(text, line)
}

/// A unified diff, in git's colours.
pub fn paint_diff(text: &str) -> String {
    lines(text, |l| {
        let style = if l.starts_with("+++") || l.starts_with("---") || l.starts_with("diff ") || l.starts_with("index ") { BOLD }
            else if l.starts_with('+') { GREEN }
            else if l.starts_with('-') { AnsiColor::Red.on_default() }
            else if l.starts_with("@@") { CYAN }
            else if l.starts_with("  ↳ ") { YELLOW }
            else { return l.to_string() };
        wrap(l, style)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[doc = "[API-26]"]
    #[test]
    fn changes_rows_are_coloured_by_what_they_say() {
        let text = "changes in HEAD (staged): 1 files, 1 requirements touched\n  added    untracked test  a b.rs\n  deleted  staged    spec  s.md (from t.md)\nDEM\x2D01 tested   s.md:3 [changed: src] [DONE: NO-LINK]  says  NO-TEST [x]\n    src reached by a test: a b.rs\n    test tag removed: a b.rs\nEvidence, not truth: x\n";
        let painted = paint(text);
        assert_eq!(anstream::adapter::strip_str(&painted).to_string(), text);
        for part in [wrap("added", GREEN), wrap("deleted", RED), wrap("DEM\x2D01", BOLD), wrap("tested", GREEN), wrap("[changed: src]", YELLOW), wrap("[DONE: NO-LINK]", RED), wrap("reached by a test", DIM), wrap("tag removed", RED)] {
            assert!(painted.contains(&part), "{part:?} in {painted:?}");
        }
        assert!(painted.contains("  says  NO-TEST [x]\n"), "requirement text stays plain: {painted:?}");
    }

    #[doc = "[API-26]"]
    #[test]
    fn every_command_output_gets_colour_and_keeps_its_text() {
        for (line, part) in [
            ("DEM\x2D01 MUST s.md:3", wrap("s.md:3", CYAN)),
            ("    REQ_01  says DEM\x2D02", wrap("REQ_01", BOLD)),
            ("REQ_01 none     s.md:2  text", wrap("none", RED)),
            ("  tests/a.rs:3  fn a()", wrap("tests/a.rs:3", CYAN)),
            ("abc1234 2026-01-31 Ann  subject", wrap("abc1234", YELLOW)),
            ("specs/a    0/2 tested | none: DEM\x2D01", wrap("none:", RED)),
            ("tests:", wrap("tests:", BOLD)),
            ("TOTAL 1/2 tested (50%)", wrap("TOTAL 1/2 tested (50%)", BOLD)),
            ("  a.rs  97 lines: Row:1-2", wrap("a.rs", CYAN)),
            ("tests cite IDs not in specs: DEM\x2D09", wrap("tests cite IDs not in specs: DEM\x2D09", YELLOW)),
            ("  dashboard http://127.0.0.1:1/", wrap("http://127.0.0.1:1/", CYAN)),
        ] {
            let painted = paint(line);
            assert!(painted.contains(&part), "{part:?} in {painted:?}");
            assert_eq!(anstream::adapter::strip_str(&painted).to_string(), line);
        }
        assert_eq!(paint("  plain words about DEM\x2D01"), "  plain words about DEM\x2D01");
    }

    #[doc = "[API-26]"]
    #[test]
    fn colour_adds_codes_and_keeps_the_text() {
        let text = "SDD STATUS\n[untested] 2\n[spec issues] none\n  FAIL  repo              gone\n  ok    config            fine\nnote: no index\n  -> hint\nX-1 NO-TEST — é\n\nlast";
        let diff = "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n  ↳ X-1 spec modified\n same\n";
        for (plain, painted) in [(text, paint(text)), (diff, paint_diff(diff))] {
            assert_eq!(anstream::adapter::strip_str(&painted).to_string(), plain);
        }
        assert!(paint(text).contains(&wrap("FAIL", RED)));
        assert!(paint_diff(diff).contains(&wrap("+new", GREEN)));
    }
}
