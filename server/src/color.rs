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

/// `ID state    file:line [flags]  text`, a requirement of `changes` and of a `status` listing. The text stays plain.
fn requirement_row(l: &str) -> Option<String> {
    let (id, rest) = l.split_once(' ').filter(|(id, _)| !id.is_empty() && id.contains('-'))?;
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
    if let Some(row) = requirement_row(l).or_else(|| file_row(l)).or_else(|| note_row(l)) {
        return row;
    }
    let t = l.trim_start();
    if t.starts_with("-> ") || t.starts_with("next:") || t.starts_with("next ") || t.starts_with("… ") || t.starts_with("Evidence, not truth") {
        return wrap(l, DIM);
    }
    if t.starts_with("note:") {
        return wrap(l, YELLOW);
    }
    if l == "SDD STATUS" || l == "spec17 doctor" || l.starts_with("spec17 ") || l.starts_with("TOTAL ") || l.starts_with("changes in ") {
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
    // verdict words. ponytail: matched anywhere, so a requirement text that quotes one is coloured too
    ["NO-TEST", "NO-LINK", "NO TEST", "UNLINKED"].iter().fold(l.to_string(), |l, w| l.replace(w, &wrap(w, RED)))
}

fn lines(text: &str, f: impl Fn(&str) -> String) -> String {
    text.split_inclusive('\n').map(|l| match l.strip_suffix('\n') {
        Some(l) => f(l) + "\n",
        None => f(l),
    }).collect()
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
