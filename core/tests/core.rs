use rusqlite::Connection;
use spec17_core::{Analysis, approvals::Gate, StatusOpts, codegraph::{Graph, GraphError}, scan::Project};
use std::{fs, path::{Path, PathBuf}};

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A tiny repo that exercises every state and issue kind.
fn fixture(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("spec17-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["swift"]}"#);
    write(&d, "specs/01-demo.md", "\
- **DEM-01** MUST — tested thing.
- **DEM-02** MUST — only cited in src.
- **DEM-03** SHOULD — tagged only in a comment.
- **DEM-04** MAY — checked by a person (manual)
- **DEM-05** MUST — built already (later)
- **DEM-06** MUST — first definition.
- **DEM-06** MUST — second definition.
- **DEM-07** has no level.
- ✅ **DEM-08** MUST — marked done without tests.
- **DEM-09** MUST — wraps
  onto a second line (later)
- ~~**DEM-10** MUST — retired.~~
- **DEM-11** MAY — nothing at all.
");
    write(&d, "tests/DemoTests.swift", "\
@Test(\"[DEM\x2D01] works\") func a() {
    #expect(true)
}

@Test(\"[DEM\x2D05] built already\") func b() {
    let x = 1
}
@Test(\"[DEM\x2D99] unknown\") func c() {
    #expect(true)
}
@Test(\"[DEM\x2D10] retired\") func e() {
    #expect(true)
}
// [DEM\x2D03] only in a comment
");
    write(&d, "src/Demo.swift", "\
/// (DEM-02) the rule
struct Demo {
    func run() {}
}
// DEM-98 typo
");
    d
}

#[doc = "[SCAN-40]"]
#[test]
fn priority_and_effort_metadata() {
    let d = fixture("metadata");
    write(&d, "specs/01-demo.md", "\
- **DEM-01** MUST — [P12] first (effort: XL) (manual)\n\
- **DEM-02** SHOULD — [P2] second [M].\n\
- **DEM-03** MAY — no priority; XP1 and P2x are not hints. [estimate: 3 days]\n\
- **DEM-04** MUST — (Priority: P1) (size: XL).\n\
- **DEM-05** MUST — [P3] (S).\n\
- **DEM-06** MUST — [effort: 5 points] and (L).\n\
- **DEM-07** MUST — (effort: invalid] [unknown] and ordinary text.\n\
- **DEM-08** MUST — P3 [M] (Priority: P1) (effort: 5 points).\n\
- **DEM-09** MUST — (effort:   ) [M].\n\
- **DEM-10** MUST — (effort:  ) (effort: XL).\n\
- **DEM-11** MUST — p95 latency under 200 ms; P95 and (p95) too.\n\
- **DEM-12** MUST — list the requirement(s) and file(s) [s] (m).\n\
- **DEM-13** MUST — speak HTTP/2 and P2P (P2P) [P2x].\n\
- **DEM-14** MUST — a hint in code: `[P1]` `(effort: M)` `[M]`.\n\
- **DEM-15** MUST — call f(P1) and x[M].\n\
- **DEM-16** SHOULD — fit the layout. [P2] [M] (manual)\n\
- **DEM-17** MUST — mismatched [P2) (M] brackets.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let one = &a.s["DEM-01"];
    assert_eq!((one.priority.as_deref(), one.effort.as_deref(), one.mark.as_str()), (Some("P12"), Some("XL"), "manual"));
    assert_eq!(a.s["DEM-02"].priority.as_deref(), Some("P2"));
    assert_eq!(a.s["DEM-02"].effort.as_deref(), Some("M"));
    assert_eq!(a.s["DEM-03"].priority, None);
    assert_eq!(a.s["DEM-03"].effort.as_deref(), Some("3 days"));
    assert_eq!((a.s["DEM-04"].priority.as_deref(), a.s["DEM-04"].effort.as_deref()), (Some("P1"), Some("XL")));
    assert_eq!(a.s["DEM-05"].effort.as_deref(), Some("S"));
    assert_eq!(a.s["DEM-06"].effort.as_deref(), Some("5 points"));
    assert_eq!(a.s["DEM-07"].effort, None);
    assert_eq!((a.s["DEM-08"].priority.as_deref(), a.s["DEM-08"].effort.as_deref()), (Some("P1"), Some("5 points")));
    assert_eq!(a.s["DEM-09"].effort.as_deref(), Some("M"));
    assert_eq!(a.s["DEM-10"].effort.as_deref(), Some("XL"));
    for id in ["DEM-11", "DEM-12", "DEM-13", "DEM-14", "DEM-15", "DEM-17"] {
        assert_eq!((a.s[id].priority.as_deref(), a.s[id].effort.as_deref()), (None, None), "{id}");
    }
    let last = &a.s["DEM-16"];
    assert_eq!((last.priority.as_deref(), last.effort.as_deref(), last.mark.as_str()), (Some("P2"), Some("M"), "manual"));
    let rows = a.status(&StatusOpts { all: true, ..Default::default() }).unwrap();
    let json = serde_json::to_value(&rows).unwrap();
    let row = json["rows"].as_array().unwrap().iter().find(|r| r["id"] == "DEM-01").unwrap();
    assert_eq!(row["priority"], "P12");
    assert_eq!(row["effort"], "XL");
    let trace = serde_json::to_value(a.trace("DEM-01").unwrap()).unwrap();
    assert_eq!(trace["spec"]["priority"], "P12");
    assert_eq!(trace["spec"]["effort"], "XL");
}
#[doc = "[SCAN-40]"]
#[test]
fn hint_patterns_come_from_spec17_json() {
    let d = fixture("hints_custom");
    write(&d, "spec17.json", r#"{"priority": ["\\*\\*(P[0-9]+)\\*\\*"]}"#);
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — **P1** first [P2] [M].\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.s["DEM-01"].priority.as_deref(), a.s["DEM-01"].effort.as_deref()), (Some("P1"), Some("M")));
    for (name, patterns, expected) in [("hints_bad_regex", r#"["("]"#, "bad regex"), ("hints_no_group", r#"["P1"]"#, "capture group 1")] {
        let d = fixture(name);
        write(&d, "spec17.json", &format!(r#"{{"effort": {patterns}}}"#));
        write(&d, "specs/01-demo.md", "- **DEM-01** MUST — first.\n");
        let err = Analysis::load(Some(&d)).err().expect(name);
        assert!(err.contains(expected), "{name}: {err}");
    }
}

#[doc = "[SCAN-01, SCAN-02, SCAN-03, SCAN-04]"]
#[test]
fn states_and_issues() {
    let a = Analysis::load(Some(&fixture("states"))).unwrap();
    let st = |i: &str| a.state[i].as_str();
    assert_eq!((st("DEM-01"), st("DEM-02"), st("DEM-03"), st("DEM-04"), st("DEM-05")), ("tested", "src-only", "tested", "manual", "later"));
    assert_eq!(a.s["DEM-09"].mark, "later");
    assert_eq!(a.s["DEM-09"].text, "wraps onto a second line (later)");
    assert!(!a.s.contains_key("DEM-07") && !a.s.contains_key("DEM-10"));
    assert!(a.issues.iter().any(|x| x.to_string().starts_with("DEM-06 is defined twice")));
    assert!(a.issues.iter().any(|x| x.id == "DEM-07" && x.uncounted));
    assert_eq!(a.verdict("DEM-08"), "NO-TEST");
    assert!(a.built("DEM-05"));
}

#[doc = "[SCAN-05]"]
#[test]
fn same_tree_same_text() {
    let d = fixture("determinism");
    let text = || {
        let a = Analysis::load(Some(&d)).unwrap();
        (a.report().text(&a, 12), a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().text(&StatusOpts { all: true, ..Default::default() }))
    };
    let first = text();
    assert_eq!(first, text());
    assert_eq!(first, text());
}

#[doc = "[SCAN-06]"]
#[test]
fn config_comes_from_spec17_json_or_defaults() {
    let a = Analysis::load(Some(&fixture("config"))).unwrap();
    assert_eq!((a.p.cfg.tests.clone(), a.p.cfg.src.clone(), a.p.cfg.ext.clone()), (vec!["tests".to_string()], vec!["src".to_string()], vec!["swift".to_string()]));

    let bare = std::env::temp_dir().join(format!("spec17-{}-bare", std::process::id()));
    let _ = fs::remove_dir_all(&bare);
    write(&bare, "specs/01-a.md", "- **AAA-01** MUST — one.\n");
    let a = Analysis::load(Some(&bare)).unwrap();
    assert_eq!(a.p.cfg.specs, "specs");
    assert!(a.p.cfg.ext.is_empty() && a.p.cfg.src.is_empty()); // nothing to detect from

    write(&bare, "spec17.json", r#"{"profiles": [{"name": "swift", "case": "("}]}"#);
    let err = Analysis::load(Some(&bare)).err().expect("a bad case regex is an error");
    assert!(err.contains("bad regex"), "{err}");

    write(&bare, "spec17.json", "{not json");
    let err = Analysis::load(Some(&bare)).err().expect("a broken spec17.json is an error");
    assert!(err.contains("spec17.json"), "{err}");
}

#[doc = "[GRAPH-03]"]
#[test]
fn a_missing_index_is_not_checked_not_an_error() {
    let d = fixture("noindex");
    assert!(Graph::open(&d.join(".codegraph/codegraph.db")).unwrap().is_none());
    let a = Analysis::load(Some(&d)).unwrap();
    let r = a.report();
    assert!(!r.index);
    assert!(r.text(&a, 12).contains("not checked"), "{}", r.text(&a, 12));
}

#[doc = "[SCAN-07]"]
#[test]
fn report_problems() {
    let a = Analysis::load(Some(&fixture("report"))).unwrap();
    let r = a.report();
    assert_eq!(r.unimplemented, ["DEM-06", "DEM-08", "DEM-11"]);
    assert_eq!(r.untested, ["DEM-02"]);
    assert_eq!(r.built, ["DEM-05"]);
    assert_eq!(r.dangling_tests, ["DEM-10", "DEM-99"]); // a retired ID is a leftover too
    assert_eq!(r.dangling_sources, ["DEM-98"]);
    let bad = |k: &str| r.invalid_tests[k].iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
    assert_eq!(bad("unknown"), ["DEM-99"]);
    assert_eq!(bad("retired"), ["DEM-10"]);
    assert_eq!(bad("no-assert"), ["DEM-05"]);
    assert_eq!(bad("comment-only"), ["DEM-03"]);
    assert!(!r.index); // no CodeGraph index: reported as not checked, never an error
    assert!(r.text(&a, 12).contains("[code with no requirement] not checked"));
}

#[doc = "[SCAN-08]"]
#[test]
fn status_listing_and_trace() {
    let a = Analysis::load(Some(&fixture("status"))).unwrap();
    let o = StatusOpts { missing: true, effort: "low".into(), ..Default::default() };
    let rows = a.status(&o).unwrap().rows;
    assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["DEM-02", "DEM-06", "DEM-08", "DEM-11"]);
    assert!(a.status(&StatusOpts { prefix: Some("NOPE".into()), ..Default::default() }).is_err());
    let t = a.trace("dem-02").unwrap();
    assert_eq!(t.source_cites[0].decl, "Demo");
    assert!(a.trace("ZZZ-1").is_none());
}

#[doc = "[WEB-47]"]
#[test]
fn requirement_rows_include_defined_references() {
    let d = std::env::temp_dir().join(format!("spec17-{}-requirement-references", std::process::id()));
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — see DEM-02, DEM-02, DEM-01 and DEM-99.\n- **DEM-02** MUST — another requirement.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let rows = a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().rows;
    assert_eq!(rows.iter().find(|r| r.id == "DEM-01").unwrap().references, ["DEM-01", "DEM-02"]);
    assert!(rows.iter().find(|r| r.id == "DEM-02").unwrap().references.is_empty());
}

#[doc = "[SCAN-29]"]
#[test]
fn a_citation_above_a_doc_comment_belongs_to_the_declaration_below() {
    let d = std::env::temp_dir().join(format!("spec17-{}-enclosing", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["rs"]}"#);
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — a.\n- **DEM-02** MUST — b.\n- **DEM-03** MUST — c.\n- **DEM-04** MUST — d.\n");
    write(&d, "src/lib.rs", "\
fn before() {}

// (DEM-01)
/// Doc of the next one.
#[inline]
pub fn after() {}

fn body() {
    let x = 1;
    // (DEM-02) mid-body: not above a declaration
    let y = 2;
}

/// Doc comment.
// (DEM-03) after the doc, above the declaration
fn third() {}

fn last() {
    let z = 3; // (DEM-04) trailing
}
");
    let a = Analysis::load(Some(&d)).unwrap();
    let decl = |id: &str| a.trace(id).unwrap().source_cites[0].decl.clone();
    assert_eq!([decl("DEM-01"), decl("DEM-02"), decl("DEM-03"), decl("DEM-04")], ["after", "body", "third", "last"]);
}

#[doc = "[SCAN-33]"]
#[test]
fn each_file_reads_with_its_own_profile() {
    let d = std::env::temp_dir().join(format!("spec17-{}-mixed", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["rs","py"]}"#);
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — a.\n- **DEM-02** MUST — b.\n- **DEM-03** MUST — c.\n- **DEM-04** MUST — d.\n");
    write(&d, "tests/a.rs", "#[doc = \"[DEM\x2D01]\"]\n#[test]\nfn a() {\n    assert!(true);\n}\n");
    write(&d, "tests/test_b.py", "# [DEM\x2D02]\ndef test_b():\n    assert 1 == 1\n\ndef test_c():\n    \"\"\"[DEM\x2D03]\"\"\"\n    assert 1 == 1\n");
    write(&d, "src/lib.rs", "pub fn f() {} // (DEM\x2D04) #[not a comment here]\n");
    write(&d, "src/c.py", "def g():  # (DEM\x2D04)\n    pass\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let r = a.report();
    let bad = |k: &str| r.invalid_tests[k].iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
    assert!(bad("comment-only").is_empty()); // the Python comment is attached to the test
    assert!(bad("no-assert").is_empty()); // a Python `assert` counts in a .py file
    let mut decls: Vec<String> = a.trace("DEM-04").unwrap().source_cites.iter().map(|c| c.decl.clone()).collect();
    decls.sort();
    assert_eq!(decls, ["f", "g"]);
}

#[doc = "[SCAN-39]"]
#[test]
fn svelte_citations_work_without_project_configuration() {
    let d = scratch("svelte-profile");
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — a.\n- **DEM-02** MUST — b.\n");
    write(&d, "src/App.svelte", "<script>\n// (DEM\x2D01)\nconst value = 1;\n</script>\n<!-- (DEM\x2D02) -->\n<p>{value}</p>\n");
    let a = Analysis::load(Some(&d)).unwrap();
    for id in ["DEM-01", "DEM-02"] {
        assert_eq!(a.trace(id).unwrap().source_cites[0].r.file, "src/App.svelte");
    }
}

#[doc = "[SCAN-07]"]
#[test]
fn rust_matches_alone_is_not_an_assertion() {
    let d = scratch("rust-matches");
    write(&d, "SPEC.md", "- **DEM-01** MUST — a.\n- **DEM-02** MUST — b.\n");
    write(&d, "tests/example.rs", "#[doc = \"[DEM\x2D01]\"]\n#[test]\nfn a() { matches!(1, 1); }\n#[doc = \"[DEM\x2D02]\"]\n#[test]\nfn b() { assert!(matches!(1, 1)); }\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.report().invalid_tests["no-assert"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
}

#[doc = "[SCAN-35]"]
#[test]
fn attached_comment_tags_are_assessed_with_the_test() {
    let d = scratch("comment-tags");
    write(&d, "spec17.json", r#"{"tests":["Tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n- DEM-03 MUST — c.\n");
    write(&d, "Tests/ExampleTests.swift", "// [DEM\x2D01, DEM\x2D02]\n@MainActor\nfunc testExample() {\n    XCTAssertTrue(true)\n}\n\n// [DEM\x2D03]\n\nfunc testOther() {}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let r = a.report();
    assert_eq!(r.invalid_tests["comment-only"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-03"]);
    assert!(r.invalid_tests["no-assert"].is_empty());
    assert_eq!(a.tests_view().modules[0].files[0].tests[0].ids, ["DEM-01", "DEM-02"]);
    let schema = serde_json::to_value(schemars::schema_for!(spec17_core::modules::TestCase)).unwrap();
    assert!(!schema["required"].as_array().unwrap().iter().any(|field| field == "qualified"));
}

#[doc = "[SCAN-35]"]
#[test]
fn comment_tags_use_their_own_test_for_disabled_and_assertion_checks() {
    let d = scratch("python-comment-tags");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — disabled.\n- DEM-02 MUST — no assertion.\n- DEM-03 MUST — orphan.\n");
    write(&d, "tests/test_example.py", "@pytest.mark.skip\n# [DEM\x2D01]\ndef test_skipped():\n    assert True\n\n# [DEM\x2D02]\ndef test_without_assertion():\n    pass\n\n# [DEM\x2D03]\n\nvalue = 1\n\ndef test_other():\n    assert True\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    let ids = |kind: &str| report.invalid_tests[kind].iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids("disabled"), ["DEM-01"]);
    assert_eq!(ids("no-assert"), ["DEM-02"]);
    assert_eq!(ids("comment-only"), ["DEM-03"]);
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!(cases[0].ids, ["DEM-01"]);
    assert_eq!(cases[1].ids, ["DEM-02"]);
    assert!(cases[2].ids.is_empty());
}

#[doc = "[API-09]"]
#[test]
fn fields_left_out_when_empty_are_not_required_by_the_schema() {
    for (name, schema) in [("Approval", schemars::schema_for!(spec17_core::approvals::Approval)), ("Review", schemars::schema_for!(spec17_core::approvals::Review))] {
        let required = schema.get("required").and_then(|r| r.as_array()).expect("required fields");
        assert_eq!(required.iter().any(|r| r == "signature"), name == "Review", "{name}.signature");
        for f in ["signoff", "signer"] {
            assert!(!required.iter().any(|r| r == f), "{name}.{f} is required: {required:?}");
        }
    }
}

#[doc = "[SCAN-35]"]
#[test]
fn a_test_marker_inside_a_multiline_fixture_string_does_not_cut_the_test() {
    let d = scratch("python-fixture-string");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/test_example.py", "def test_outer(inner):\n    # [DEM\x2D01]\n    inner.makepyfile(\n        \"\"\"\n        def test_one(x):\n            pass\n        \"\"\"\n    )\n    assert inner.ok\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert!(report.invalid_tests.get("no-assert").is_none_or(|v| v.is_empty()));
    assert_eq!(a.tests_view().modules[0].files[0].tests.len(), 1);
}

#[doc = "[SCAN-35]"]
#[test]
fn triple_quotes_in_comments_and_literals_do_not_hide_tests() {
    let d = scratch("quoted-markers");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py","ts"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n- DEM-03 MUST — c.\n");
    write(&d, "tests/test_example.py", concat!(r#"# Example delimiter: """
def test_first():
    # "#, "[DEM\x2D01]", r#"
    assert True  # """
    text = '"""'

def test_second():
    # "#, "[DEM\x2D02]", r#"
    text = '''
"""
def test_fake():
    pass
'''
    assert text
"#));
    write(&d, "tests/a.test.ts", "const quotes = '\"\"\"';\ntest('real', () => {\n  // [DEM\x2D03]\n  expect(true).toBe(true);\n});\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert_eq!(report.comment_tagged.len(), 3, "{:?}", report.invalid_tests);
    assert!(report.invalid_tests.values().all(Vec::is_empty));
}

#[doc = "[SCAN-35]"]
#[test]
fn escaped_newlines_in_ordinary_strings_do_not_hide_tests() {
    let d = scratch("continued-string");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
    write(&d, "tests/test_example.py", concat!(r#"value = 'prefix\
"""'
def test_first():
    # "#, "[DEM\x2D01]", r#"
    assert True

value = "prefix\
'''"
def test_second():
    # "#, "[DEM\x2D02]", r#"
    assert True
"#));
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert_eq!(report.comment_tagged.len(), 2, "{:?}", report.invalid_tests);
    assert!(report.invalid_tests.values().all(Vec::is_empty));
}

#[doc = "[SCAN-35]"]
#[test]
fn regex_parentheses_do_not_extend_call_test_into_helper() {
    let d = scratch("call-regex");
    write(&d, "spec17.json", r#"{"tests":["test"],"ext":["js"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "test/a.test.js", "test('example', { timeout: 1 }, () => {\n  // [DEM\x2D01]\n  const pattern = /\\(/;\n});\nfunction helper() {\n  expect(true).toBe(true);\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert_eq!(report.invalid_tests["no-assert"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
    assert_eq!(report.comment_tagged.len(), 1);
}

#[doc = "[SCAN-35]"]
#[test]
fn an_options_object_before_the_callback_is_not_the_test_body() {
    let d = scratch("ts-options-object");
    write(&d, "spec17.json", r#"{"tests":["test"],"ext":["ts"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "test/a.test.ts", "test(\"packs\", { timeout: 1 }, () => {\n  // [DEM\x2D01]\n  run({\n    cwd: \".\",\n  });\n  expect(1).toBe(1);\n});\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert!(report.invalid_tests.get("comment-only").is_none_or(|v| v.is_empty()));
    assert!(report.invalid_tests.get("no-assert").is_none_or(|v| v.is_empty()));
    assert_eq!(report.comment_tagged.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
}

#[doc = "[SCAN-35]"]
#[test]
fn comment_tag_inside_a_test_belongs_to_that_test() {
    let d = scratch("body-comment-tag");
    write(&d, "spec17.json", r#"{"tests":["Tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "Tests/ExampleTests.swift", "func testExample() {\n    // [DEM\x2D01]\n    XCTAssertTrue(true)\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report();
    assert!(report.invalid_tests["comment-only"].is_empty());
    assert!(report.invalid_tests["no-assert"].is_empty());
    assert_eq!(a.tests_view().modules[0].files[0].tests[0].ids, ["DEM-01"]);
}

#[doc = "[SCAN-35]"]
#[test]
fn rust_doc_tag_counts_above_and_below_the_test_attribute() {
    let d = scratch("rust-doc-tag-order");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["rs"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
    write(&d, "tests/a.rs", "#[doc = \"[DEM\x2D01]\"]\n#[test]\nfn above() {\n    assert!(true);\n}\n\n#[test]\n#[doc = \"[DEM\x2D02]\"]\nfn below() {\n    assert!(true);\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().invalid_tests["comment-only"].is_empty());
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!(cases.iter().map(|c| (c.name.as_str(), c.ids.join(","))).collect::<Vec<_>>(), [("above", "DEM\x2D01".to_string()), ("below", "DEM\x2D02".to_string())]);
}

#[doc = "[SCAN-36]"]
#[test]
fn report_distinguishes_attached_and_orphan_comment_tags() {
    let d = scratch("comment-tag-state");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
    write(&d, "tests/test_a.py", "# [DEM\x2D01]\ndef test_a():\n    assert True\n\n# [DEM\x2D02]\n\nvalue = 1\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let r = a.report();
    assert_eq!(r.comment_tagged.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
    assert_eq!(r.invalid_tests["comment-only"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-02"]);
    assert!(r.text(&a, 12).contains("comment-tagged"));
}

#[doc = "[SCAN-35]"]
#[test]
fn non_brace_test_bodies_end_before_following_code() {
    for (ext, first, second) in [
        ("rb", "it 'first' do\n  # [DEM\x2D01]\nend\n", "it 'second' do\n  # [DEM\x2D02]\n  expect(true)\nend\n"),
        ("lua", "it('first', function()\n  -- [DEM\x2D01]\nend)\n", "it('second', function()\n  -- [DEM\x2D02]\n  assert(true)\nend)\n"),
        ("vb", "<Test>\nSub first()\n  ' [DEM\x2D01]\nEnd Sub\n", "<Test>\nSub second()\n  ' [DEM\x2D02]\n  Assert.IsTrue(True)\nEnd Sub\n"),
        ("pas", "procedure TestFirst;\nbegin\n  // [DEM\x2D01]\nend;\n", "procedure TestSecond;\nbegin\n  // [DEM\x2D02]\n  AssertTrue(true);\nend;\n"),
        ("erl", "first_test() ->\n  % [DEM\x2D01]\n  ok.\n", "second_test() ->\n  % [DEM\x2D02]\n  ?assert(true).\n"),
        ("py", "def test_first():\n  # [DEM\x2D01]\n  x = 1\n", "def test_second():\n  # [DEM\x2D02]\n  assert True\n"),
        ("sql", "CREATE FUNCTION test_first() RETURNS void AS $$\n  -- [DEM\x2D01]\n  SELECT 1;\n$$ LANGUAGE SQL;\n","CREATE FUNCTION test_second() RETURNS void AS $$\n  -- [DEM\x2D02]\n  SELECT ok(true);\n$$ LANGUAGE SQL;\n"),
    ] {
        let d = scratch(&format!("body-{ext}"));
        write(&d, "spec17.json", &format!(r#"{{"tests":["tests"],"ext":["{ext}"]}}"#));
        write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
        write(&d, &format!("tests/test_example.{ext}"), &format!("{first}\n{second}"));
        let a = Analysis::load(Some(&d)).unwrap();
        let cases = &a.tests_view().modules[0].files[0].tests;
        assert_eq!(cases.len(), 2, "{ext}");
        assert_eq!(cases[0].ids, ["DEM-01"], "{ext}");
        assert_eq!(cases[1].ids, ["DEM-02"], "{ext}");
        assert_eq!(a.report().invalid_tests["no-assert"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"], "{ext}");
    }
}

#[doc = "[SCAN-35]"]
#[test]
fn spec17_json_describes_how_a_body_ends_without_braces() {
    let d = scratch("block-profile");
    write(&d, "spec17.json", r##"{"tests":["tests"],"ext":["toy"],"profiles":[{"name":"toy","ext":["toy"],"comment":["#"],"decl":"^\\s*test\\s+(\\w+)","assert":"check","off":"skip!",
        "test":"(^|/)tests/","case":"\\btest\\s","annotation":"^\\s*~","block_open":"\\bdo\\b","block_close":"\\bdone\\b"}]}"##);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n- DEM-03 MUST — c.\n");
    // `test q` in a string and `test r` in a trailing comment are no cases; the `~slow` annotation carries the tag above it to `test c`
    write(&d, "tests/a.toy", "test a do\n  if x do # [DEM\x2D01]\n  done\n  say \"test q do done\"\ndone\n\ntest b do\n  # [DEM\x2D02]\n  check # test r do\ndone\n\n# [DEM\x2D03]\n~slow\ntest c do\n  check\ndone\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!(cases.len(), 3);
    assert_eq!((cases[0].ids.clone(), cases[1].ids.clone(), cases[2].ids.clone()), (vec!["DEM-01".to_string()], vec!["DEM-02".to_string()], vec!["DEM-03".to_string()]));
    assert_eq!(a.report().invalid_tests["no-assert"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
    // a pattern that does not compile is an error when the repo is opened
    write(&d, "spec17.json", r#"{"profiles":[{"name":"toy","ext":["toy"],"block_open":"(","block_close":"x"}]}"#);
    assert!(Analysis::load(Some(&d)).err().expect("bad block_open").contains("bad regex"));
    // so are fields that cannot work together: indentation excludes nesting, and a level that opens must close
    write(&d, "spec17.json", r#"{"profiles":[{"name":"toy","ext":["toy"],"block_indent":true,"block_end":"^end"}]}"#);
    assert!(Analysis::load(Some(&d)).err().expect("indent with end").contains("block_indent cannot be combined"));
    write(&d, "spec17.json", r#"{"profiles":[{"name":"toy","ext":["toy"],"block_open":"do"}]}"#);
    assert!(Analysis::load(Some(&d)).err().expect("open without close").contains("go together"));
    write(&d, "spec17.json", r#"{"profiles":[{"name":"python","block_open":"do","block_close":"done"}]}"#);
    assert!(Analysis::load(Some(&d)).err().expect("built-in indent profile plus nesting").contains("block_indent cannot be combined"));
}

#[doc = "[SCAN-35]"]
#[test]
fn test_boundaries_ignore_literals_and_nested_blocks() {
    for (ext, text) in [
        ("swift", "func testFirst() {\n  // [DEM\x2D01]\n  let s = \"}\"\n  /* } */\n  XCTAssertTrue(true)\n}\n\n// [DEM\x2D02]\n\nfunc helper() {}\n"),
        ("swift", "@MainActor @Test func first() {\n  // [DEM\x2D01]\n  #expect(true)\n}\n\n// [DEM\x2D02]\n\nfunc helper() {}\n"),
        ("js", "it('first', () => {\n  const s = 'a} // b';\n  // [DEM\x2D01]\n  expect(true);\n});\n\n// [DEM\x2D02]\n\nfoo();\n"),
        ("rs", "#[test]\nfn first<'a>(x: &'a str) {\n    let c = '}';\n    // [DEM\x2D01]\n    assert!(true);\n}\n\n// [DEM\x2D02]\n\nfn helper() {}\n"),
        ("sql", "CREATE FUNCTION test_first() RETURNS void AS $body$\n  -- [DEM\x2D01]\n  SELECT ok(true);\n$body$ LANGUAGE SQL;\n\n-- [DEM\x2D02]\n\nSELECT 1;\n"),
        ("sql", "CREATE PROCEDURE test_first AS\nBEGIN\n  -- [DEM\x2D01]\n  SELECT CASE WHEN 1=1 THEN 1 ELSE 0 END;\n  EXEC tSQLt.AssertEquals 1, 1;\nEND;\n\n-- [DEM\x2D02]\n\nSELECT 1;\n"),
        ("rb", "it 'first' do\nif true\nend\n  # [DEM\x2D01]\n  expect(true)\nend\n\n# [DEM\x2D02]\n\nputs 'outside'\n"),
        ("lua", "it('first', function()\nif true then\nend\n  -- [DEM\x2D01]\n  assert(true)\nend)\n\n-- [DEM\x2D02]\n\nprint('outside')\n"),
        ("pas", "procedure TestFirst;\nbegin\nbegin\nend;\n  // [DEM\x2D01]\n  AssertTrue(true);\nend;\n\n// [DEM\x2D02]\n\nprocedure helper;\n"),
    ] {
        let d = scratch(&format!("nested-{ext}"));
        write(&d, "spec17.json", &format!(r#"{{"tests":["tests"],"ext":["{ext}"]}}"#));
        write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
        write(&d, &format!("tests/test_example.{ext}"), text);
        let a = Analysis::load(Some(&d)).unwrap();
        let cases = &a.tests_view().modules[0].files[0].tests;
        assert_eq!(cases[0].ids, ["DEM-01"], "{ext}");
        let r = a.report();
        assert!(r.invalid_tests["no-assert"].is_empty(), "{ext}");
        assert_eq!(r.invalid_tests["comment-only"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-02"], "{ext}");
    }
}

#[doc = "[SCAN-35]"]
#[test]
fn a_body_that_never_balances_ends_at_the_next_tests_header() {
    let d = scratch("unbalanced-body");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["rb"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
    // the `unless` of the first test is never closed, so its nesting never returns to 0
    write(&d, "tests/example_spec.rb", "it 'first' do\n  unless foo\n  # [DEM\x2D01]\nend\n\n# a note\nit 'second' do\n  # [DEM\x2D02]\n  expect(true)\nend\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!((cases[0].ids.clone(), cases[1].ids.clone()), (vec!["DEM-01".to_string()], vec!["DEM-02".to_string()]));
    assert!(a.report().invalid_tests["comment-only"].is_empty());
    // the first body stops before the second test's assertion
    assert_eq!(a.report().invalid_tests["no-assert"].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["DEM-01"]);
}

#[doc = "[SCAN-35]"]
#[test]
fn a_ruby_case_expression_closes_its_own_end() {
    let d = scratch("ruby-case-expr");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["rb"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/example_spec.rb", "# [DEM\x2D01]\nit 'maps' do\n  y = case z\n  when 1 then 2\n  end\n  expect(y).to eq(2)\nend\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().invalid_tests["no-assert"].is_empty());
}

#[doc = "[SCAN-35]"]
#[test]
fn markers_of_one_declaration_are_one_test() {
    let d = scratch("swift-two-markers");
    write(&d, "spec17.json", r#"{"tests":["Tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "Tests/ExampleTests.swift", "// [DEM\x2D01]\n@Test\n@MainActor\nfunc testOne() { #expect(true) }\n\n@Test func testTwo() { #expect(true) }\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let names: Vec<_> = a.tests_view().modules[0].files[0].tests.iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, ["testOne", "testTwo"]);
}

#[doc = "[SCAN-35]"]
#[test]
fn a_python_body_runs_past_a_wrapped_signature_and_comments() {
    let d = scratch("python-wrapped-def");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/test_example.py", "# [DEM\x2D01]\ndef test_wrapped(\n    a,\n):\n    x = a\n# a note\n    assert x\n\nvalue = 1\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().invalid_tests["no-assert"].is_empty());
}

#[doc = "[SCAN-35]"]
#[test]
fn a_python_multiline_string_does_not_end_the_body() {
    let d = scratch("python-multiline-string");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["py"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/test_example.py", "# [DEM\x2D01]\ndef test_text():\n    x = \"\"\"\nflush left\n\"\"\"\n    assert x\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().invalid_tests["no-assert"].is_empty());
}

#[doc = "[SCAN-35]"]
#[test]
fn a_one_line_test_above_is_not_the_next_tests_header() {
    let d = scratch("swift-one-liners");
    write(&d, "spec17.json", r#"{"tests":["Tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "Tests/ExampleTests.swift", "@Test func a() { #expect(true) } // [DEM\x2D01]\n@Test func b() { #expect(true) }\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!((cases[0].ids.len(), cases[1].ids.len()), (1, 0));
}

#[doc = "[SCAN-35]"]
#[test]
fn a_brace_in_a_test_callbacks_parameters_is_not_its_body() {
    let d = scratch("ts-default-brace");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["ts"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/a.test.ts", "// [DEM\x2D01]\nit(\"works\", (ctx = {}) => {\n  const x = 1;\n  expect(x).toBe(1);\n});\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().invalid_tests["no-assert"].is_empty());
}

#[doc = "[SCAN-37]"]
#[test]
fn swift_backticked_test_names_are_detected() {
    let d = scratch("swift-backticks");
    write(&d, "spec17.json", r#"{"tests":["Tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "Tests/ExampleTests.swift", "// [DEM\x2D01]\n@objc(testWorks) func `test does work`() { XCTAssertTrue(true) }\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].name, "test does work");
    assert_eq!(cases[0].ids, ["DEM-01"]);
}

#[doc = "[SCAN-38]"]
#[test]
fn example_profile_configuration_loads() {
    let d = scratch("example-config");
    write(&d, "spec17.json", include_str!("../../spec17.example.json"));
    assert!(Project::open(Some(&d)).is_ok());
}

#[doc = "[SCAN-34]"]
#[test]
fn profile_patterns_accept_ordered_lists_and_validate_every_entry() {
    let d = scratch("profile-pattern-lists");
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n- DEM-02 MUST — b.\n");
    let config = r#"{"profiles":[{"name":"example","ext":["xyz"],"comment":["//"],"decl":["^fn (a)","^fn (\\w+)"],"assert":["unmatched!","check!"],"off":["NEVER_SKIP","SKIP"],"test":["^other/","^tests/"],"case":["^CASE$","^OTHER$"],"annotation":["^NOPE","^@"]}]}"#;
    write(&d, "spec17.json", config);
    write(&d, "src/app.xyz", "fn app() {}\n");
    write(&d, "tests/example.xyz", "// [DEM\x2D01]\nCASE\nfn alpha() {\n check!(true)\n}\n\n@SKIP\n// [DEM\x2D02]\nOTHER\nfn beta() {\n check!(true)\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cases = &a.tests_view().modules[0].files[0].tests;
    assert_eq!(cases.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["a", "beta"]);
    assert_eq!(cases[0].ids, ["DEM-01"]);
    assert_eq!(a.report().invalid_tests["disabled"][0].id, "DEM-02");
    assert!(a.report().invalid_tests["no-assert"].is_empty());
    write(&d, "spec17.json", &config.replace("\"check!\"", "\"(\""));
    assert!(Analysis::load(Some(&d)).err().unwrap().contains("bad regex"));
}

#[doc = "[SCAN-34]"]
#[test]
fn spec17_json_adds_and_merges_profiles() {
    let d = std::env::temp_dir().join(format!("spec17-{}-profiles", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "specs/01-demo.md", "- **DEM-01** MUST — a.\n- **DEM-02** MUST — b.\n- **DEM-03** MUST — c.\n- **DEM-04** MUST — d.\n");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["rs","as","sql","pgt"],"profiles":[
        {"name":"actionscript","ext":["as"],"comment":["//"],"decl":"^\\s*(?:public\\s+)?function\\s+(\\w+)"},
        {"name":"rust","assert":"check!"}]}"#);
    write(&d, "src/a.as", "public function f():void {} // (DEM\x2D01)\n");
    write(&d, "src/b.sql", "CREATE OR REPLACE FUNCTION h() -- (DEM\x2D04)\n");
    write(&d, "tests/b_test.sql", "-- [DEM\x2D04]\nCREATE FUNCTION test_h() RETURNS SETOF TEXT AS $$\n  SELECT ok(h());\n$$ LANGUAGE sql;\n");
    write(&d, "tests/d.pgt", "CREATE FUNCTION test_d() RETURNS SETOF TEXT AS $$ SELECT ok(true); $$ LANGUAGE sql;\n");
    write(&d, "tests/c_test.sql", "-- [DEM\x2D04]\nCREATE PROCEDURE [Orders].[test saves order] AS\n  EXEC tSQLt.AssertEquals 1, 1;\n");
    write(&d, "src/lib.rs", "pub fn g() {} // (DEM\x2D02)\n");
    write(&d, "tests/a.rs", "#[doc = \"[DEM\x2D03]\"]\n#[test]\nfn a() {\n    check!(true);\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let cite = |id: &str| a.trace(id).unwrap().source_cites.iter().map(|c| c.decl.clone()).collect::<Vec<_>>();
    assert_eq!(cite("DEM-01"), ["f"]); // a new ecosystem (Flash ActionScript has no built-in profile)
    assert_eq!(cite("DEM-04"), ["h"]); // SQL has one
    assert_eq!(cite("DEM-02"), ["g"]); // the merged Rust profile keeps its `//` and its `decl`
    assert!(a.report().invalid_tests["no-assert"].is_empty()); // and takes the `assert` it was given
    let sql = a.tests_view().modules.iter().flat_map(|m| &m.files).find(|f| f.file == "tests/b_test.sql").map(|f| f.tests.iter().map(|c| (c.name.clone(), c.ids.clone())).collect::<Vec<_>>());
    assert_eq!(sql, Some(vec![("test_h".to_string(), vec!["DEM-04".to_string()])])); // a pgTAP test case
    assert_eq!(a.tests_view().modules.iter().flat_map(|m| &m.files).find(|f| f.file == "tests/c_test.sql").map(|f| f.tests.len()), Some(1)); // a tSQLt one, schema in brackets
    assert_eq!(a.tests_view().modules.iter().flat_map(|m| &m.files).find(|f| f.file == "tests/d.pgt").map(|f| f.tests[0].name.clone()), Some("test_d".into())); // no profile knows `.pgt`: the dominant one (SQL) reads it

    write(&d, "spec17.json", r#"{"comment":["//"]}"#);
    let err = Analysis::load(Some(&d)).err().expect("a retired field is an error");
    assert!(err.contains("`comment` moved into `profiles`"), "{err}");
    write(&d, "spec17.json", r#"{"test_files":"x"}"#);
    let err = Analysis::load(Some(&d)).err().expect("a retired field is an error");
    assert!(err.contains("`test_files` moved into `profiles`") && err.contains(r#""test": …"#), "{err}");
    write(&d, "spec17.json", r#"{"profiles":[{"name":"rust","inline":false}]}"#);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.p.cfg.tests, ["tests"]); // a bool turned off: Rust tests no longer live in `src` too
    write(&d, "spec17.json", r#"{"profiles":[{"name":"rust","inline":false,"asert":"x"}]}"#);
    let err = Analysis::load(Some(&d)).err().expect("an unknown profile field is an error");
    assert!(err.contains("profile rust") && err.contains("asert"), "{err}");
    write(&d, "spec17.json", r#"{"profiles":[{"name":"rust","decl":"^fn \\w+"}]}"#);
    let err = Analysis::load(Some(&d)).err().expect("a decl without group 1 is an error");
    assert!(err.contains("profile rust") && err.contains("capture group 1"), "{err}");
    // the `test` of a second same-named entry is checked too, also where `src` and `tests` are listed by hand
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"profiles":[{"name":"rust","inline":false},{"name":"rust","test":"("}]}"#);
    let err = Analysis::load(Some(&d)).err().expect("a bad test regex is an error");
    assert!(err.contains("profile rust") && err.contains("bad regex"), "{err}");
}

/// A minimal CodeGraph index: the tagged test calls `Demo.run`.
fn index(d: &Path, with_edges_kind: bool) {
    fs::create_dir_all(d.join(".codegraph")).unwrap();
    let c = Connection::open(d.join(".codegraph/codegraph.db")).unwrap();
    c.execute_batch(&format!("
        create table nodes(id text primary key, kind text, name text, qualified_name text, file_path text, start_line int, end_line int, visibility text);
        create table edges(id integer primary key, source text, target text, {});
        create virtual table nodes_fts using fts5(name, qualified_name, content='nodes', content_rowid='rowid');
        create table schema_versions(version int, applied_at int, description text);
        create table files(path text primary key, content_hash text not null);
        insert into schema_versions values (11, 0, 'x');
        insert into nodes values ('t1','function','a','a','tests/DemoTests.swift',1,3,null),
                                 ('n1','struct','Demo','Demo','src/Demo.swift',2,4,'internal'),
                                 ('n2','method','run','Demo::run','src/Demo.swift',3,3,'internal');
        {}
        insert into nodes_fts(rowid, name, qualified_name) select rowid, name, qualified_name from nodes;
    ", if with_edges_kind { "kind text" } else { "other text" },
        if with_edges_kind { "insert into edges(source,target,kind) values ('t1','n2','calls'),('n2','n1','references');" } else { "" })).unwrap();
}

/// Records `rel` in the fixture index with the SHA-256 of its current content, as CodeGraph does when it reads the file.
fn stamp(d: &Path, rel: &str) {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(fs::read(d.join(rel)).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute("insert or replace into files values (?1, ?2)", [rel, &hash]).unwrap();
}

#[doc = "[SCAN-35]"]
#[test]
fn indexed_test_boundaries_are_shared_and_stale_indexes_fall_back() {
    let d = scratch("indexed-test-boundaries");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    let test = "func testExample() {\n  let text = #\"a \" } b\"#\n  // [DEM\x2D01]\n  XCTAssertTrue(true)\n}\n";
    write(&d, "tests/DemoTests.swift", test);
    index(&d, true);
    let c = Connection::open(d.join(".codegraph/codegraph.db")).unwrap();
    c.execute_batch("delete from nodes; insert into nodes values ('t','method','testExample','testExample','tests/DemoTests.swift',1,5,null);").unwrap();
    drop(c);
    let ids = |d: &Path| Analysis::load(Some(d)).unwrap().tests_view().modules[0].files[0].tests[0].ids.clone();
    let qualified = |d: &Path| Analysis::load(Some(d)).unwrap().tests_view().modules[0].files[0].tests[0].qualified.clone();
    assert!(qualified(&d).is_empty());
    // an index with no record of the file is not trusted: the lexer reads the raw string wrong, so the tag is a comment only
    assert!(ids(&d).is_empty());
    stamp(&d, "tests/DemoTests.swift");
    assert_eq!(qualified(&d), "testExample");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.tests_view().modules[0].files[0].tests[0].ids, ["DEM-01"]);
    assert!(a.report().invalid_tests["comment-only"].is_empty());
    assert!(a.report().invalid_tests["no-assert"].is_empty());
    drop(a);
    // a clock decides nothing: the same content in a much newer file is still what the index read
    let file = fs::OpenOptions::new().write(true).open(d.join("tests/DemoTests.swift")).unwrap();
    file.set_times(fs::FileTimes::new().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600))).unwrap();
    assert_eq!(ids(&d), ["DEM-01"]);
    // changed content is stale, however old the file looks
    write(&d, "tests/DemoTests.swift", &format!("{test}\n"));
    file.set_times(fs::FileTimes::new().set_modified(std::time::SystemTime::UNIX_EPOCH)).unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.tests_view().modules[0].files[0].tests[0].ids.is_empty());
    assert_eq!(a.report().invalid_tests["comment-only"][0].id, "DEM-01");
    drop(a);
    assert!(qualified(&d).is_empty(), "a stale index names no declaration either");
    // fresh again, but the range is no function or method of the index
    stamp(&d, "tests/DemoTests.swift");
    assert_eq!(ids(&d), ["DEM-01"]);
    let c = Connection::open(d.join(".codegraph/codegraph.db")).unwrap();
    c.execute_batch("update nodes set kind='class' where id='t'").unwrap();
    drop(c);
    assert!(ids(&d).is_empty());
}

#[doc = "[GRAPH-01, GRAPH-04]"]
#[test]
fn codegraph_links_tests_to_code() {
    let d = fixture("graph");
    index(&d, true);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.graph.as_ref().unwrap().version, Some(11));
    assert_eq!(a.links.as_ref().unwrap()["DEM-01"].iter().collect::<Vec<_>>(), ["src/Demo.swift"]);
    assert_eq!(a.verdict("DEM-01"), "ok");
    // a tag on the line above the test function (Rust's `#[doc = "[ID]"]`) links too: `b` starts one line below DEM-05's tag
    // and code in a second src dir links too, shown repo-relative (the first src dir's prefix is dropped)
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src","lib"],"ext":["swift"]}"#);
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("insert into nodes values ('t2','function','b','b','tests/DemoTests.swift',5,6,null), ('n3','function','c','c','lib/Other.swift',1,1,null); insert into edges(source,target,kind) values ('t2','n2','calls'), ('t2','n3','calls');").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.links.as_ref().unwrap()["DEM-05"].iter().collect::<Vec<_>>(), ["lib/Other.swift", "src/Demo.swift"]);
    assert_eq!(a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().rows.iter().find(|r| r.id == "DEM-05").unwrap().graph, ["lib/Other.swift", "Demo.swift"]);
    // a dir that is both src and tests (Rust's inline tests): its file is linked and its calls are followed to `d` in src/Deep.swift
    write(&d, "spec17.json", r#"{"tests":["tests","lib"],"src":["src","lib"],"ext":["swift"]}"#);
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("insert into nodes values ('n4','function','d','d','src/Deep.swift',1,1,null); insert into edges(source,target,kind) values ('n3','n4','calls');").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.links.as_ref().unwrap()["DEM-05"].iter().collect::<Vec<_>>(), ["lib/Other.swift", "src/Deep.swift", "src/Demo.swift"]);
}

#[test]
fn a_citation_covers_a_unit_from_four_lines_above_to_its_last_line() {
    let d = scratch("uncovered-bounds");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    // each unit is lines 10..=12 of its file, and cites on one line around it
    let cases = [("A", 5, false), ("B", 6, true), ("C", 12, true), ("D", 13, false)];
    for (name, line, _) in cases {
        write(&d, &format!("src/{name}.swift"), &format!("{}// DEM\x2D01\n", "\n".repeat(line - 1)));
    }
    index(&d, true);
    let c = Connection::open(d.join(".codegraph/codegraph.db")).unwrap();
    c.execute_batch("delete from nodes; delete from edges;").unwrap();
    for (name, ..) in cases {
        c.execute("insert into nodes values (?1,'struct',?1,?1,?2,10,12,'internal')", [name, &format!("src/{name}.swift")]).unwrap();
    }
    drop(c);
    let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
    let mut files: Vec<_> = u.files.iter().map(|f| f.file.as_str()).collect();
    files.sort();
    assert_eq!(files, ["A.swift", "D.swift"]);
    // nothing outlives a load: an edited citation and a re-indexed range both show on the next one
    write(&d, "src/A.swift", &format!("{}// DEM\x2D01\n", "\n".repeat(9)));
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute("update nodes set start_line=20, end_line=22 where id='B'", []).unwrap();
    let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
    let mut files: Vec<_> = u.files.iter().map(|f| f.file.as_str()).collect();
    files.sort();
    assert_eq!(files, ["B.swift", "D.swift"]);
}

#[doc = "[GRAPH-02]"]
#[test]
fn codegraph_schema_drift_is_an_error_not_a_panic() {
    let d = fixture("drift");
    index(&d, false);
    match Graph::open(&d.join(".codegraph/codegraph.db")) {
        Err(GraphError::SchemaDrift(m)) => assert!(m.contains("edges lacks kind")),
        other => panic!("{:?}", other.map(|_| ())),
    }
    let a = Analysis::load(Some(&d)).unwrap(); // the rest still works
    assert!(a.graph.is_none() && a.graph_note.unwrap().contains("schema not supported"));
}

#[doc = "[SCAN-09]"]
#[test]
fn every_profile_compiles() {
    for p in spec17_core::detect::PROFILES.iter() {
        for rx in [&p.decl, &p.assert, &p.off, &p.test, &p.case].into_iter().flatten() {
            regex::Regex::new(rx).unwrap_or_else(|e| panic!("{}: {rx}: {e}", p.name));
        }
        assert!(p.decl.iter().all(|s| s.contains('(')), "{}: decl needs a name group", p.name);
    }
    // spec_format.toml: group 1 of a requirement line is the ID, so the patterns may not capture
    let f = &*spec17_core::scan::FORMAT;
    for rx in [&f.level, &f.block_level, &f.done, &f.removed, &f.unnamed].into_iter().chain(&f.id).chain(&f.line).chain(&f.block) {
        let r = regex::Regex::new(rx).unwrap_or_else(|e| panic!("spec_format.toml: {rx}: {e}"));
        assert_eq!(r.captures_len(), 1, "spec_format.toml: {rx} needs (?:...) groups");
    }
}

#[doc = "[SCAN-09]"]
#[test]
fn layout_is_detected_when_spec17_json_is_missing() {
    use spec17_core::detect::{PROFILES, layout, spec_dir};
    let d = std::env::temp_dir().join(format!("spec17-{}-detect", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "docs/specs/01-a.md", "- **AAA-01** MUST — one.\n");
    write(&d, "docs/guide.md", "no requirements here\n");
    write(&d, "pkg/mod.py", "# (AAA-01)\ndef f(): pass\n");
    write(&d, "tests/test_mod.py", "# [AAA\x2D01]\ndef test_f():\n    assert True\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let c = &a.p.cfg;
    assert_eq!((c.specs.as_str(), c.src.clone(), c.tests.clone(), c.ext.clone(), a.p.lang("pkg/mod.py").comment.clone()), ("docs/specs", vec!["pkg".to_string()], vec!["tests".to_string()], vec!["py".to_string()], vec!["#".to_string()]));
    assert_eq!(a.s.len(), 1);
    assert!(a.c.contains_key("AAA-01"));

    // spec folders: a generic docs/ counts only with a requirement bullet; Ruby's spec/ holds tests, not specs
    let allow = |p: &Path| spec17_core::detect::allow_list(p);
    let e = std::env::temp_dir().join(format!("spec17-{}-detect2", std::process::id()));
    let _ = fs::remove_dir_all(&e);
    write(&e, "docs/guide.md", "prose\n");
    write(&e, "spec/a_spec.rb", "describe 1\n");
    assert_eq!(spec_dir(&e, &allow(&e)), None);
    write(&e, "openspec/specs/auth/spec.md", "- **AUT-01** MUST — x.\n");
    assert_eq!(spec_dir(&e, &allow(&e)).as_deref(), Some("openspec/specs"));

    // ecosystems, from file lists alone
    let l = |fs: &[&str]| { let v: Vec<String> = fs.iter().map(|s| s.to_string()).collect(); layout(&PROFILES, &v).map(|l| (l.profile.name.as_str(), l.src, l.tests)) };
    let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(l(&["RunSolo/RunSolo/A.swift", "RunSolo/RunSoloTests/ATests.swift"]), Some(("swift", s(&["RunSolo"]), s(&["RunSolo/RunSoloTests"]))));
    assert_eq!(l(&["Sources/App/A.swift", "Tests/AppTests/ATests.swift"]), Some(("swift", s(&["Sources"]), s(&["Tests"]))));
    assert_eq!(l(&["core/src/a.rs", "core/tests/t.rs", "server/src/b.rs", "web/src/x.ts"]), Some(("rust", s(&["core/src", "server/src"]), s(&["core/src", "core/tests", "server/src"]))));
    assert_eq!(l(&["cmd/x/main.go", "internal/a.go", "internal/a_test.go"]), Some(("go", s(&["cmd", "internal"]), vec![])));
    assert_eq!(l(&["src/main/java/A.java", "src/test/java/ATest.java"]), Some(("jvm", s(&["src/main"]), s(&["src/test"]))));
    assert_eq!(l(&["web/src/a.ts", "web/src/a.test.ts", "web/e2e/b.ts", "web/node_modules/x/y.js"]), Some(("typescript", s(&["web/src"]), s(&["web/e2e"]))));
    assert_eq!(l(&["lib/a.rb", "spec/a_spec.rb", ".hidden/x.rb"]), Some(("ruby", s(&["lib"]), s(&["spec"]))));
    assert_eq!(l(&["lib/a.dart", "test/a_test.dart"]), Some(("dart", s(&["lib"]), s(&["test"]))));
    assert_eq!(l(&["R/a.R", "tests/testthat/test-a.R"]), Some(("r", s(&["R"]), s(&["tests"]))));
    assert_eq!(l(&["README.md"]), None);

    // colocated tests (Go, TS) are told apart from sources by name, so a citation in a test is not a source citation
    let g = std::env::temp_dir().join(format!("spec17-{}-detect3", std::process::id()));
    let _ = fs::remove_dir_all(&g);
    write(&g, "specs/01.md", "- **GOO-01** MUST — x.\n");
    write(&g, "internal/a.go", "package a\n// (GOO-01)\nfunc A() {}\n");
    write(&g, "internal/a_test.go", "package a\n// [GOO\x2D01]\nfunc TestA(t *testing.T) {\n\tt.Fatal(1)\n}\n");
    let a = Analysis::load(Some(&g)).unwrap();
    assert_eq!((a.p.src_files().to_vec(), a.p.test_files().to_vec()), (vec!["internal/a.go".to_string()], vec!["internal/a_test.go".to_string()]));
    assert_eq!(a.state["GOO-01"], "tested");
}

#[cfg(unix)]
#[doc = "[SCAN-11]"]
#[test]
fn lenient_spec_formats() {
    let d = std::env::temp_dir().join(format!("spec17-{}-lenient", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "specs/a.md", "\
- LEN-01 MUST — plain.
* **LEN-02**: The system SHALL do it.
1. `LEN-03` SHOULD: numbered.
- **LEN-04:** MAY wrap
  onto a line (manual)
| ID | Level | Text |
|---|---|---|
| LEN-05 | MUST | in a table |
- LEN-06 has no level.
");
    let a = Analysis::load(Some(&d)).unwrap();
    let got: Vec<(&str, &str, &str)> = a.s.values().map(|s| (s.id.as_str(), s.level.as_str(), s.text.as_str())).collect();
    assert_eq!(got, [("LEN-01", "MUST", "plain."), ("LEN-02", "SHALL", "The system SHALL do it."), ("LEN-03", "SHOULD", "numbered."), ("LEN-04", "MAY", "wrap onto a line (manual)"), ("LEN-05", "MUST", "in a table")]);
    assert_eq!(a.s["LEN-04"].mark, "manual");
    assert!(a.issues.iter().any(|x| x.id == "LEN-06" && x.uncounted));
}

#[doc = "[SCAN-24]"]
#[test]
fn multipart_lookalikes_are_neither_requirements_nor_evidence() {
    let d = scratch("multipart-lookalikes");
    let tokens = "CHECK-ISO-8601, X509-RSA-2048, AES-GCM-256";
    write(&d, "REQUIREMENTS.md", &format!("- **AES-01** MUST support {tokens}.\n- **CHECK-ISO-8601** MUST parse dates.\n- **X509-RSA-2048** key\n- **AES-GCM-256** cipher\n- **REQ-HTTP-2** valid ID\n"));
    write(&d, "tests/KeyTests.swift", &format!("@Test(\"[{tokens}, REQ-HTTP-2] keys\") func keys() {{\n    #expect(true)\n}}\n"));
    write(&d, "src/Key.swift", &format!("// ({tokens}, REQ-HTTP-2)\nstruct Key {{}}\n"));
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"default_level":"MAY"}"#);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().collect::<Vec<_>>(), ["AES-01", "REQ-HTTP-2"]);
    assert!(a.issues.is_empty(), "{:?}", a.issues);
    assert!(a.trace("AES-01").unwrap().cites.is_empty());
    assert!(a.t.contains_key("REQ-HTTP-2") && a.c.contains_key("REQ-HTTP-2"));
    for token in tokens.split(", ") {
        assert!(a.trace(token).is_none(), "{token}");
    }
}

#[doc = "[SCAN-51]"]
#[test]
fn a_level_less_line_counts_only_with_a_default_level_and_some_text() {
    let reqs = "# Requirements\n\n- **REQ-AUTH-01** A visitor can register with an email.\n- **REQ-AUTH-02**: Emails are unique.\n- **REQ-AUTH-02** Mentioned again, without a level.\n- **REQ-AUTH-03** - Is mentioned first.\n- **REQ-AUTH-03** SHOULD — then defined.\n- **REQ-AUTH-04**\n- **FIX-12** fixed a crash\n- **REQ-AUTH-05** MUSTARD is a condiment\n- **REQ-AUTH-06** one (later) two\n- **REQ-AUTH-06** MUST — two.\n";
    let d = scratch("default-level");
    write(&d, "docs/requirements.md", reqs);
    let levels = |a: &Analysis| a.s.values().map(|s| (s.id.clone(), s.level.clone())).collect::<Vec<_>>();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(levels(&a), [("REQ-AUTH-03".into(), "SHOULD".into()), ("REQ-AUTH-06".into(), "MUST".into())]); // without the setting only a line with a level counts
    assert!(a.issues.iter().any(|x| x.id == "REQ-AUTH-01" && x.uncounted));
    write(&d, "spec17.json", r#"{"default_level": "must"}"#);
    let a = Analysis::load(Some(&d)).unwrap();
    // a level-less repeat of a defined ID is a reference, an explicit definition replaces a level-less one, an ID with no text is no requirement
    let must = |i: &str| (i.to_string(), "MUST".to_string());
    assert_eq!(levels(&a), [must("REQ-AUTH-01"), must("REQ-AUTH-02"), ("REQ-AUTH-03".into(), "SHOULD".into()), must("FIX-12"), must("REQ-AUTH-05"), must("REQ-AUTH-06")]);
    assert_eq!(a.s["REQ-AUTH-05"].text, "MUSTARD is a condiment"); // a level is a whole word
    assert!(a.issues.iter().all(|x| x.id != "REQ-AUTH-06"), "{:?}", a.issues); // the replaced line's diagnostics go with it
    assert_eq!(a.issues.iter().filter(|x| x.uncounted).map(|x| x.id.as_str()).collect::<Vec<_>>(), ["REQ-AUTH-04"]);
    write(&d, "spec17.json", r#"{"default_level": " may "}"#);
    assert_eq!(levels(&Analysis::load(Some(&d)).unwrap())[0].1, "MAY");
    write(&d, "spec17.json", r#"{"default_level": "very "}"#);
    assert!(Analysis::load(Some(&d)).is_err_and(|e| e.contains("default_level") && e.contains(r#""very ""#)), "the value as written");
}

#[doc = "[SCAN-51]"]
#[test]
fn changes_read_level_less_lines_as_the_scan_does() {
    use spec17_core::ChangeOpts;
    let d = scratch("changes-default-level");
    write(&d, "spec17.json", r#"{"default_level":"must"}"#);
    write(&d, "specs/a.md", "- **AAA-01** mentioned first\n- **AAA-01** SHOULD — defined.\n");
    git_in(&d, &["init", "-q"]);
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "base"]);
    write(&d, "specs/a.md", "- **AAA-01** mentioned first\n- **AAA-01** SHOULD — defined, reworded.\n");
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    let r = c.requirements.iter().find(|r| r.id == "AAA-01").unwrap();
    let side = |s: &Option<spec17_core::scan::Spec>| s.as_ref().map(|s| (s.level.clone(), s.text.clone()));
    assert_eq!(side(&r.before), Some(("SHOULD".into(), "defined.".into())));
    assert_eq!(side(&r.after), Some(("SHOULD".into(), "defined, reworded.".into())));
    // a deleted file that held only level-less lines is a spec change with the setting, and unseen without it
    for (cfg, kinds) in [(r#"{"default_level":"must"}"#, vec!["spec"]), ("{}", vec![])] {
        let d = scratch("deleted-level-less");
        write(&d, "spec17.json", cfg);
        write(&d, "docs/behaviour.md", "- **AAA-01** one thing\n");
        write(&d, "README.md", "hello\n");
        git_in(&d, &["init", "-q"]);
        git_in(&d, &["add", "."]);
        git_in(&d, &["commit", "-qm", "base"]);
        git_in(&d, &["rm", "-q", "docs/behaviour.md"]);
        let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
        assert_eq!(c.files.iter().map(|f| f.kind.as_str()).collect::<Vec<_>>(), kinds, "{cfg}");
    }
}

/// A small repo of `core/test-data` (see its README).
fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test-data").join(name)
}

#[doc = "[SCAN-23, SCAN-24, SCAN-25]"]
#[test]
fn every_requirement_style_of_the_test_data_parses() {
    let a = Analysis::load(Some(&data("styles"))).unwrap();
    let got: Vec<(&str, &str)> = a.s.values().map(|s| (s.id.as_str(), s.level.as_str())).collect();
    assert_eq!(got, [
        ("STY-01", "MUST"), ("STY-02", "SHALL"), ("STY-03", "SHOULD"), ("STY-04", "MAY"), ("STY-05", "MUST"), ("HTTP-01", "MUST"),
        ("HDG-1", "SHALL"), ("HDG-2", "SHALL"), ("RUL-1", "MUST"),
        ("REQ-AUTH-01", "MUST"), ("REQ_AUTH_02", "SHOULD"), ("PAY-CARD-VISA-3", "MAY"),
        ("PAR-1.1", "SHALL"), ("PAR-1.2", "SHALL"), ("PAR-1.10", "SHALL"),
        ("FR-001", "MUST"), ("FR-002", "MUST"), ("NFR-001", "SHOULD"),
        ("REQ_001", "MUST"), ("REQ_002", "SHOULD"), ("REQ_003.1", "MUST"), ("REQ_003.2", "MAY"),
        ("UNI-01", "MUST"), ("UNI-02", "MUST"), ("UNI-03", "SHOULD"),
    ]);
    // the negatives (A1 table rows, B-1, **Covers:**, UTF-8, ISO-8601, TLS-1.3, a level-less mention of STY-01) raise nothing
    assert!(a.issues.is_empty(), "{:?}", a.issues);
    assert_eq!(a.s["HDG-1"].text, "Input directory from a property **Covers:** B-1 When the application starts with `importer.input-dir` set, the importer shall use that path.");
    assert_eq!(a.s["PAR-1.1"].text, "Happy path WHEN the input directory has CSV files THEN the batch job executes SHALL read all `*.csv` files");
    assert!(a.s["UNI-01"].text.contains("первая строка") && a.s["UNI-01"].text.contains("日本語, café"));
    assert!(a.s["UNI-02"].done);
    // new ID forms trace end to end: test tags and source citations, a pasted non-breaking hyphen too
    let state = |i: &str| a.state[i].as_str();
    assert_eq!([state("REQ_001"), state("PAR-1.2"), state("FR-001"), state("HDG-1"), state("UNI-03"), state("REQ_002"), state("REQ_003.1"), state("REQ_003.2"), state("REQ-AUTH-01"), state("REQ_AUTH_02"), state("PAY-CARD-VISA-3")], ["tested", "tested", "tested", "src-only", "src-only", "none", "tested", "none", "tested", "none", "src-only"]);
    assert!(!a.t.contains_key("UTF-8"));
    let r = a.report();
    assert!(r.invalid_tests.values().all(Vec::is_empty), "{:?}", r.invalid_tests);
    assert_eq!(spec17_core::scan::sorted_ids(a.s.keys().filter(|i| i.starts_with("PAR"))), ["PAR-1.1", "PAR-1.2", "PAR-1.10"]);
    assert_eq!(spec17_core::scan::ranges(["FR-001", "FR-002", "REQ_001", "REQ_002", "SEC-4"]), "FR-001..002,REQ_001..002,SEC-04");
    assert_eq!(spec17_core::scan::ranges(["PAR-1.1", "PAR-1.2", "HDG-1"]), "PAR-1.1..2,HDG-01");
    assert_eq!(spec17_core::scan::sorted_ids(a.s.keys().filter(|i| i.starts_with("REQ_003"))), ["REQ_003.1", "REQ_003.2"]);
    assert_eq!(spec17_core::scan::ranges(["REQ_003.1", "REQ_003.2"]), "REQ_003.1..2");
    assert_eq!((a.s["HDG-1"].line, a.s["HDG-1"].end), (3, 6)); // a heading runs to the next heading, trailing blank lines left out
    // a heading with an ID but no level is reported, not counted
    let d = scratch("blocks");
    write(&d, "specs/a.md", "### DEM\x2D1: no level here\n\nJust prose.\n");
    let un: Vec<String> = Analysis::load(Some(&d)).unwrap().issues.iter().filter(|x| x.uncounted).map(|x| x.id.clone()).collect();
    assert_eq!(un, ["DEM-1"]);
}

#[doc = "[SCAN-26, SCAN-27]"]
#[test]
fn openspec_superpowers_kiro_and_fallback_layouts() {
    // spec/ and OpenSpec together; a change modifies, adds and removes; archive/ and tasks.md are not specs
    let a = Analysis::load(Some(&data("openspec"))).unwrap();
    assert_eq!(a.s.keys().collect::<Vec<_>>(), ["CRT-01", "UIX-01", "UIX-03"]);
    assert_eq!(a.s["UIX-01"].file, "openspec/changes/add-chart/specs/ui/spec.md");
    assert!(a.s["UIX-01"].text.ends_with("with a chart canvas."));
    assert_eq!(a.p.retired(), ["UIX-02"]);
    let issues: Vec<String> = a.issues.iter().map(|x| x.to_string()).collect();
    assert_eq!(issues, ["Requirement: Filter form without an ID openspec/specs/ui/spec.md:18 is a requirement without an ID, so no test can cite it; it is not counted"]);

    // Superpowers: design docs next to specs/, never plans/
    let a = Analysis::load(Some(&data("superpowers"))).unwrap();
    assert_eq!(a.s.keys().collect::<Vec<_>>(), ["MAN-01", "SUP-01"]);
    assert_eq!(a.p.cfg.specs, "specs");

    // Kiro numbers its requirements but gives them no ID
    let a = Analysis::load(Some(&data("kiro"))).unwrap();
    assert!(a.s.is_empty());
    assert!(a.issues.iter().any(|x| x.id == "Requirement 1" && x.uncounted), "{:?}", a.issues);

    // a struck bullet retires only that line: a live definition elsewhere still counts (tests on it are flagged)
    let d = scratch("struck");
    write(&d, "specs/a.md", "- **DEM-01** MUST — live.\n");
    write(&d, "specs/b.md", "- ~~**DEM-01** MUST — old wording.~~\n");
    assert!(Analysis::load(Some(&d)).unwrap().s.contains_key("DEM-01"));

    // a spec folder that a symlink takes out of the repo is not read (SCAN-10)
    #[cfg(unix)]
    {
        let (d, out) = (scratch("os-link"), scratch("os-out"));
        write(&d, "specs/a.md", "- **DEM-01** MUST — in.\n");
        write(&out, "specs/x.md", "- **DEM-02** MUST — outside.\n");
        fs::create_dir_all(d.join("openspec/changes")).unwrap();
        std::os::unix::fs::symlink(&out, d.join("openspec/changes/x")).unwrap();
        assert_eq!(Analysis::load(Some(&d)).unwrap().s.keys().collect::<Vec<_>>(), ["DEM-01"]);
    }

    // no spec folder: any markdown with a requirement, a heading block with its level further down too
    let a = Analysis::load(Some(&data("fallback"))).unwrap();
    assert_eq!(a.s.values().map(|s| (s.id.as_str(), s.file.as_str())).collect::<Vec<_>>(), [("FBK-1", "notes/design.md")]);

    // change polling reads no spec file, yet lists every file `open` reads the requirements from
    for name in ["styles", "openspec", "superpowers", "kiro", "fallback"] {
        let (full, unread) = (Project::open(Some(&data(name))).unwrap(), Project::open_unread(Some(&data(name))).unwrap());
        assert!(full.spec_files().iter().all(|f| unread.spec_files().contains(f)), "{name}: {:?} vs {:?}", full.spec_files(), unread.spec_files());
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("spec17-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[doc = "[SCAN-12]"]
#[test]
fn specs_in_a_single_file_or_anywhere() {
    let one = scratch("onefile");
    write(&one, "SPEC.md", "- REQ-0001 MUST — one.\n");
    let a = Analysis::load(Some(&one)).unwrap();
    assert_eq!(a.s.keys().collect::<Vec<_>>(), ["REQ-0001"]);
    assert_eq!(a.s["REQ-0001"].file, "SPEC.md");

    let named = scratch("namedfile");
    write(&named, "spec17.json", r#"{"specs":"design/all.md"}"#);
    write(&named, "design/all.md", "1. NAM-01 SHALL do it.\n");
    assert_eq!(Analysis::load(Some(&named)).unwrap().s["NAM-01"].file, "design/all.md");

    let any = scratch("anymd");
    write(&any, "notes/deep/a.md", "- **ANY-01** MUST — somewhere.\n");
    let a = Analysis::load(Some(&any)).unwrap();
    assert_eq!(a.s["ANY-01"].file, "notes/deep/a.md");
}

#[doc = "[SCAN-13]"]
#[test]
fn linked_docs_and_adrs_are_reference_docs() {
    let d = scratch("adr");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "docs/arch/drivers.md", "\
The fold ([state-machine.md](state-machine.md)) decides nothing; see
[ADR\x2D0003](../../decisions/0003-patterns.md) \u{a7}5 and [ADR\x2D0009](../../decisions/0009-gone.md).
Also [site](https://example.com/ADR\x2D0004.md).
");
    write(&d, "docs/arch/state-machine.md", "# Fold\n");
    write(&d, "decisions/0003-patterns.md", "# Architectural patterns\n");
    write(&d, "decisions/0007-other.md", "# Other\n");
    write(&d, "src/A.kt", "// (ADR-0003) the driver\nclass A\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().collect::<Vec<_>>(), ["ADR-0003", "ADR-0007"]);
    let adr = &a.s["ADR-0003"];
    assert_eq!((adr.file.as_str(), adr.level.as_str(), adr.text.as_str(), a.state["ADR-0003"].as_str()), ("decisions/0003-patterns.md", "DOC", "Architectural patterns", "ref"));
    assert!(a.issues.iter().any(|x| x.id == "ADR-0009" && x.msg.contains("does not exist")), "{:?}", a.issues);
    let r = a.report();
    assert_eq!((r.requirements, r.refs, r.due), (0, 2, 0));
    let t = a.trace("ADR-0003").unwrap();
    assert_eq!((t.linked_from.len(), t.source_cites.len()), (1, 1));
    assert_eq!(t.linked_from[0].file, "docs/arch/drivers.md");
}

#[doc = "[SCAN-14, GRAPH-05]"]
#[test]
fn modules_and_test_cases() {
    let d = scratch("modules");
    write(&d, "spec17.json", r#"{"specs":"SPEC.md","src":["a/src","b/src","web/src"],"tests":["a/tests","b/src"],"ext":["rs","ts"],"profiles":[{"name":"typescript","test":"\\.test\\.ts$"}]}"#);
    write(&d, "SPEC.md", "- MOD-01 MUST — x.\n");
    for m in ["a", "b"] {
        write(&d, &format!("{m}/Cargo.toml"), "[package]\n");
        write(&d, &format!("{m}/src/lib.rs"), "pub fn f() {}\n");
    }
    // unit tests inline in `src`: source that declares a test; a marker in a string is not a test
    write(&d, "b/src/lib.rs", "pub fn f() {}\n#[test]\nfn inline() {}\nconst S: &str = \"#[test]\\nfn fake() {}\";\n");
    write(&d, "web/package.json", "{}\n");
    write(&d, "a/tests/t.rs", "#[doc = \"[MOD\x2D01]\"]\n#[test]\nfn works() {\n    assert!(true);\n}\n\n#[test]\nfn plain() {}\n");
    write(&d, "web/src/x.test.ts", "describe('x', () => {\n  it('does x', () => {});\n});\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let t = a.tests_view();
    assert_eq!(t.total, 4);
    let names = |m: &str| t.modules.iter().find(|x| x.module == m).unwrap().files[0].tests.iter().map(|c| (c.name.clone(), c.line, c.ids.clone())).collect::<Vec<_>>();
    assert_eq!(names("a"), [("works".to_string(), 2, vec!["MOD-01".to_string()]), ("plain".to_string(), 7, vec![])]);
    assert_eq!(names("b"), [("inline".to_string(), 2, vec![])]);
    assert_eq!(names("web"), [("does x".to_string(), 2, vec![])]);

    let m = a.modules_view();
    assert!(!m.index && m.note.unwrap().contains("no CodeGraph index"));
    let by = |p: &str| m.modules.iter().find(|x| x.path == p).unwrap();
    assert_eq!((by("a").manifest.as_deref(), by("a").src_files, by("a").test_files, by("a").tests), (Some("Cargo.toml"), 1, 1, 2));
    assert_eq!((by("b").src_files, by("b").test_files, by("b").tests), (1, 0, 1));
    assert_eq!((by("web").manifest.as_deref(), by("web").languages.clone()), (Some("package.json"), vec!["typescript".to_string()]));

    // with an index: symbols per module and the dependency between modules
    fs::create_dir_all(d.join(".codegraph")).unwrap();
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("
        create table nodes(id text primary key, kind text, name text, qualified_name text, file_path text, start_line int, end_line int, visibility text);
        create table edges(id integer primary key, source text, target text, kind text);
        create table schema_versions(version int, applied_at int, description text);
        create table files(path text primary key, content_hash text not null);
        insert into schema_versions values (11, 0, 'x');
        insert into nodes values ('a1','function','f','a::f','a/src/lib.rs',1,1,null), ('b1','function','f','b::f','b/src/lib.rs',1,1,null),
                                 ('w1','function','works','a::works','a/tests/t.rs',3,5,null);
        insert into edges(source,target,kind) values ('a1','b1','calls'), ('w1','a1','calls');
    ").unwrap();
    stamp(&d, "a/tests/t.rs"); // the index read this file: its declaration names count
    let m = Analysis::load(Some(&d)).unwrap().modules_view();
    assert!(m.index);
    let a = m.modules.iter().find(|x| x.path == "a").unwrap();
    assert_eq!((a.symbols["function"], a.depends_on.iter().map(|x| (x.module.as_str(), x.edges)).collect::<Vec<_>>()), (2, vec![("b", 1)]));
    let q = Analysis::load(Some(&d)).unwrap().tests_view();
    assert_eq!(q.modules.iter().find(|x| x.module == "a").unwrap().files[0].tests[0].qualified, "a::works");
}

#[doc = "[SCAN-10]"]
#[test]
fn symlinks_are_followed_only_inside_root_or_allowed_paths() {
    let d = std::env::temp_dir().join(format!("spec17-{}-links", std::process::id()));
    let out = std::env::temp_dir().join(format!("spec17-{}-links-out", std::process::id()));
    let ok = std::env::temp_dir().join(format!("spec17-{}-links-ok", std::process::id()));
    for x in [&d, &out, &ok] {
        let _ = fs::remove_dir_all(x);
    }
    write(&d, "specs/01.md", "- **LNK-01** MUST — x.\n");
    write(&d, "src/a.py", "# (LNK-01)\n");
    write(&d, "real/b.py", "# (LNK-01)\n");
    write(&out, "c.py", "# (LNK-01)\n");
    write(&ok, "e.py", "# (LNK-01)\n");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["py"]}"#);
    let (inside, outside, allowed) = (d.join("src/inside"), d.join("src/outside"), d.join("src/allowed"));
    std::os::unix::fs::symlink(d.join("real"), &inside).unwrap();
    std::os::unix::fs::symlink(&out, &outside).unwrap();
    std::os::unix::fs::symlink(&ok, &allowed).unwrap();
    std::os::unix::fs::symlink(out.join("c.py"), d.join("src/file.py")).unwrap(); // a file link, too
    let files = || Analysis::load(Some(&d)).unwrap().p.src_files().to_vec();
    unsafe { std::env::remove_var("ALLOWED_PATHS") };
    assert_eq!(files(), ["src/a.py", "src/inside/b.py"]);
    unsafe { std::env::set_var("ALLOWED_PATHS", std::env::join_paths([&ok]).unwrap()) };
    assert_eq!(files(), ["src/a.py", "src/allowed/e.py", "src/inside/b.py"]);
    unsafe { std::env::remove_var("ALLOWED_PATHS") };
}

#[doc = "[SCAN-15]"]
#[test]
fn ignore_files_and_agents_are_left_out() {
    let d = scratch("ignored");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- AAA-01 MUST — one.\n");
    write(&d, ".aiignore", "# generated\nsrc/gen/\n");
    write(&d, ".spec17ignore", "src/skip.kt\n*.tmp.kt\n!src/keep.tmp.kt\n");
    for f in ["src/a.kt", "src/skip.kt", "src/x.tmp.kt", "src/keep.tmp.kt", "src/gen/g.kt", "src/.agents/s.kt"] {
        write(&d, f, "class X\n");
    }
    let p = spec17_core::scan::Project::open(Some(&d)).unwrap();
    assert_eq!(p.src_files(), ["src/a.kt", "src/keep.tmp.kt"]);
    for hidden in ["src/skip.kt", "src/gen/g.kt", ".agents/skills/spec17/SKILL.md", "src/.agents"] {
        assert!(p.ignored(hidden), "{hidden}");
    }
    assert!(!p.ignored("src/a.kt") && !p.ignored("src/keep.tmp.kt"));
}

#[doc = "[SCAN-16]"]
#[test]
fn hunks_map_to_changed_lines() {
    let h = spec17_core::changes::parse_hunks("--- a/specs/a.md\n+++ b/specs/a.md\n@@ -1,0 +2,3 @@\n+x\n+y\n+z\n@@ -9 +11 @@\n-old\n+new\n--- a/gone.rs\n+++ /dev/null\n@@ -5,2 +4,0 @@\n-a\n-b\n");
    let a = &h["specs/a.md"];
    assert_eq!((a[0].new_start, a[0].new_len, a[0].added.len()), (2, 3, 3));
    assert_eq!((a[1].new_start, a[1].removed.as_slice(), a[1].added.as_slice()), (11, ["old".to_string()].as_slice(), ["new".to_string()].as_slice()));
    // a deleted file is keyed by its old path, and a pure deletion has no new lines
    assert_eq!((h["gone.rs"][0].new_start, h["gone.rs"][0].new_len, h["gone.rs"][0].removed.len()), (4, 0, 2));
}

#[doc = "[SCAN-21]"]
#[test]
fn config_paths_cannot_leave_the_repo() {
    let d = std::env::temp_dir().join(format!("spec17-{}-confined", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "specs/01-a.md", "- **AAA-01** MUST — one.\n");
    for (field, value) in [("src", r#"["../outside"]"#), ("tests", r#"["/etc"]"#), ("codegraph", r#""../x.db""#), ("specs", r#""../specs""#)] {
        write(&d, "spec17.json", &format!(r#"{{"{field}": {value}}}"#));
        let err = Analysis::load(Some(&d)).err().unwrap_or_else(|| panic!("{field} outside the repo must be refused"));
        assert!(err.contains(field) && err.contains("outside the repo"), "{err}");
    }
    write(&d, "spec17.json", r#"{"src": ["src"], "tests": ["missing/tests"]}"#); // inside, even if absent: doctor says "not found"
    assert!(Analysis::load(Some(&d)).is_ok());
}

#[doc = "[SCAN-17]"]
#[test]
fn consecutive_ids_print_as_a_range() {
    assert_eq!(spec17_core::scan::ranges(["DOC-01", "DOC-02", "DOC-03", "DOC-07", "SEC-4"]), "DOC-01..03,DOC-07,SEC-04");
}

/// Lines of the body that starts at line 1 of `ls`, read with the profile of `file`'s extension.
fn body_len(file: &str, ls: &[String]) -> usize {
    // `fixture` rebuilds its folder on every call, so tests that run side by side each need their own
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let a = Analysis::load(Some(&fixture(&format!("body-lang-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))))).unwrap();
    spec17_core::scan::body(ls, 1, 200, a.p.lang(file)).len()
}

#[doc = "[SCAN-08]"]
#[test]
fn a_tests_body_stops_at_its_closing_brace() {
    let ls: Vec<String> = ["@Test(\"[A-1]\")", "func f() {", "  x()", "}", "other"].iter().map(|s| s.to_string()).collect();
    assert_eq!(body_len("a.swift", &ls), 4);
}

#[doc = "[SCAN-35]"]
#[test]
fn test_body_ignores_braces_in_rust_raw_strings_and_comments() {
    let ls: Vec<String> = ["fn test_example() {", "  let x = r##\"first \" }", "  { second\"##;", "  /* }", "  { */", "  assert!(true);", "}", "after"].into_iter().map(str::to_string).collect();
    assert_eq!(body_len("a.rs", &ls), 7);
}

#[doc = "[SCAN-35]"]
#[test]
fn test_body_reads_quotes_and_comments_by_profile() {
    let lines = |ls: &[&str]| ls.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    // a single-quoted JavaScript string is a string, whatever it holds; `//` inside it is no comment and `}` does not close the test
    assert_eq!(body_len("a.js", &lines(&["it('x', () => {", "  const s = 'a} // b'; const t = 'it\\'s }';", "  expect(s);", "});", "after"])), 4);
    // a `#` comment with an odd quote does not swallow the lines below it
    assert_eq!(body_len("a.py", &lines(&["def f():", "  # it's \"odd", "  x = {", "  }", "  assert x", "after"])), 4);
    // Rust: a lifetime is not a string, a char literal is
    assert_eq!(body_len("a.rs", &lines(&["fn f<'a>(x: &'a str) {", "  let c = '}'; let d = '\\'';", "}", "after"])), 3);
}

#[doc = "[SCAN-35]"]
#[test]
fn test_body_ignores_braces_in_multiline_quoted_strings() {
    let ls: Vec<String> = ["func testExample() {", "  let x = \"\"\"", "  a \" }", "  \"\"\"", "  XCTAssertTrue(true)", "}", "after"].into_iter().map(str::to_string).collect();
    assert_eq!(body_len("a.swift", &ls), 6);
}

#[doc = "[SCAN-18, SCAN-19]"]
#[test]
fn changes_split_staged_unstaged_and_untracked() {
    use spec17_core::ChangeOpts;
    let d = scratch("changes");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n- **AAA-02** MUST — two.\n");
    write(&d, "src/a.kt", "// (AAA-01)\nclass A\n");
    write(&d, "src/b.kt", "// (AAA-02)\nclass B\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "src/a.kt", "// (AAA-01)\nclass A2\n"); // staged below
    git(&["add", "src/a.kt"]);
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n- **AAA-02** MUST — two, edited.\n"); // unstaged
    write(&d, "src/c.kt", "// (AAA-01)\nclass C\n"); // untracked
    let changes = |o: ChangeOpts| Analysis::load(Some(&d)).unwrap().changes(&o).unwrap();
    let states = |c: &spec17_core::Changes| c.files.iter().map(|f| format!("{}:{}:{}:{}", f.path, f.change, f.stage, f.kind)).collect::<Vec<_>>();
    let all = changes(ChangeOpts::default());
    assert_eq!(states(&all), ["specs/a.md:modified:unstaged:spec", "src/a.kt:modified:staged:src", "src/c.kt:added:untracked:src"]);
    assert_eq!(all.requirements.iter().map(|r| (r.id.as_str(), r.changed.join(","))).collect::<Vec<_>>(), [("AAA-01", "src".to_string()), ("AAA-02", "spec".to_string())]);
    let tracked = changes(ChangeOpts { no_untracked: true, ..Default::default() });
    assert_eq!(states(&tracked), ["specs/a.md:modified:unstaged:spec", "src/a.kt:modified:staged:src"]);
    let staged = changes(ChangeOpts { staged: true, ..Default::default() });
    assert_eq!(states(&staged), ["src/a.kt:modified:staged:src"]);
    assert_eq!(staged.requirements.len(), 1);
    let a = Analysis::load(Some(&d)).unwrap();
    let o = ChangeOpts::default();
    let c = a.file_diff("src/c.kt", &o).unwrap();
    assert!(c.change == "added" && c.diff.contains("+class C") && c.diff.contains("@@ -0,0 +1,2 @@"), "{}", c.diff);
    assert!(a.file_diff("src/a.kt", &o).unwrap().diff.contains("+class A2"));
    assert!(a.file_diff("src/b.kt", &o).is_err() && a.file_diff("../x", &o).is_err());
    // status takes the same switches
    let o = StatusOpts { staged: true, ..Default::default() };
    assert_eq!(Analysis::load(Some(&d)).unwrap().status(&o).unwrap().rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["AAA-01"]);
    let o = StatusOpts { changed: Some("HEAD".into()), no_untracked: true, ..Default::default() };
    assert_eq!(Analysis::load(Some(&d)).unwrap().status(&o).unwrap().rows.len(), 2);
}

#[doc = "[SCAN-22]"]
#[test]
fn changes_list_requirements_whose_tests_reach_a_changed_file() {
    use spec17_core::ChangeOpts;
    let d = fixture("reach");
    index(&d, true);
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    // the test tagged DEM-01 calls Demo.run; the edit is far from the DEM-02 citation
    write(&d, "src/Demo.swift", "/// (DEM-02) the rule\nstruct Demo {\n    func run() { print(1) }\n}\n// DEM-98 typo\n");
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts { no_untracked: true, ..Default::default() }).unwrap();
    let r = c.requirements.iter().find(|r| r.id == "DEM-01").expect("DEM-01 is reached by its test");
    assert!(r.notes.iter().any(|n| n.role == "src" && n.action == "reached by a test" && n.file == "src/Demo.swift"), "{:?}", r.notes);
    // without an index nothing is reached
    fs::remove_dir_all(d.join(".codegraph")).unwrap();
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts { no_untracked: true, ..Default::default() }).unwrap();
    assert!(c.requirements.iter().all(|r| r.id != "DEM-01"));
}

#[doc = "[SCAN-18, SCAN-19, SCAN-20]"]
#[test]
fn changes_by_ref_commit_rename_delete_whitespace_and_history() {
    use spec17_core::ChangeOpts;
    let d = scratch("changes2");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, ".spec17ignore", "hidden/\n");
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n- **AAA-02** MUST — two [P2] [M].\n- **AAA-03** MUST — three.\n");
    write(&d, "tests/AT.kt", "// [AAA\x2D01]\nfun t1() {\n    check(1)\n}\n\n// [AAA\x2D02]\nfun t2() {\n    check(2)\n}\n");
    write(&d, "src/old.kt", "// (AAA-01)\nfun f() {\n    1\n}\n");
    write(&d, "notes.txt", "n\n");
    write(&d, "hidden/h.kt", "x\n");
    let git = |a: &[&str]| {
        let r = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap();
        assert!(r.status.success(), "{a:?}");
        String::from_utf8_lossy(&r.stdout).trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    git(&["checkout", "-qb", "feature"]);
    // commit 1: edit the AAA-02 test only, drop AAA-03, rename old.kt
    write(&d, "tests/AT.kt", "// [AAA\x2D01]\nfun t1() {\n    check(1)\n}\n\n// [AAA\x2D02]\nfun t2() {\n    check(22)\n}\n");
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n- **AAA-02** MUST — two [P2] [M].\n");
    git(&["mv", "src/old.kt", "src/new.kt"]);
    write(&d, "notes.txt", "n2\n");
    write(&d, "hidden/h.kt", "y\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "work"]);
    let sha = git(&["rev-parse", "HEAD"]);
    // working tree: whitespace-only edit
    write(&d, "src/new.kt", "// (AAA-01)\nfun f() {\n      1\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let ids = |c: &spec17_core::Changes| c.requirements.iter().map(|r| format!("{}:{}", r.id, r.changed.join("+"))).collect::<Vec<_>>();
    let paths = |c: &spec17_core::Changes| c.files.iter().map(|f| format!("{}:{}:{}", f.path, f.change, f.stage)).collect::<Vec<_>>();

    // against HEAD: only the whitespace edit; ignoring whitespace leaves nothing
    let head = a.changes(&ChangeOpts::default()).unwrap();
    assert_eq!(paths(&head), ["src/new.kt:modified:unstaged"]);
    assert!(a.changes(&ChangeOpts { ignore_whitespace: true, ..Default::default() }).unwrap().files.is_empty());

    // against main: committed + working tree; renames, deleted requirement, one test touched (not the other)
    let o = ChangeOpts { reference: "main".into(), ..Default::default() };
    let c = a.changes(&o).unwrap();
    assert_eq!(paths(&c), ["specs/a.md:modified:committed", "src/new.kt:renamed:unstaged", "tests/AT.kt:modified:committed"]);
    assert_eq!(c.files[1].old_path.as_deref(), Some("src/old.kt"));
    // (the whitespace-only edit of the renamed cited function is no change: SCAN-32)
    assert_eq!(ids(&c), ["AAA-02:test", "AAA-03:spec"], "{c:?}");
    let changed = c.requirements.iter().find(|r| r.id == "AAA-02").unwrap();
    assert_eq!((changed.priority.as_deref(), changed.effort.as_deref()), (Some("P2"), Some("M")));
    let gone = c.requirements.iter().find(|r| r.id == "AAA-03").unwrap();
    assert!(gone.deleted && gone.state == "deleted" && gone.text.contains("three"), "{gone:?}");
    assert!(c.text().contains("(from src/old.kt)"));
    // show_ignored and show_all widen the list
    let wide = a.changes(&ChangeOpts { show_ignored: true, show_all: true, ..o.clone() }).unwrap();
    assert!(paths(&wide).contains(&"hidden/h.kt:modified:committed".to_string()) && paths(&wide).contains(&"notes.txt:modified:committed".to_string()), "{:?}", paths(&wide));
    assert!(!paths(&c).iter().any(|p| p.starts_with("notes.txt") || p.starts_with("hidden")));

    // the diff of the test file says which requirement each hunk touches
    let fd = a.file_diff("tests/AT.kt", &o).unwrap();
    assert!(fd.diff.contains("+    check(22)") && fd.hunks.len() == 1, "{}", fd.diff);
    assert_eq!(fd.hunks[0].requirements.iter().map(|r| format!("{}:{}", r.id, r.role)).collect::<Vec<_>>(), ["AAA-02:test"]);
    assert!(fd.text(&a).contains("↳ AAA-02 test changed"), "{}", fd.text(&a));
    assert!(a.file_diff("src/new.kt", &o).unwrap().diff.contains("rename from src/old.kt"));
    assert!(a.file_diff("notes.txt", &o).is_err(), "an unlisted (non-scanned) file is refused");

    // one commit explained
    let one = a.changes(&ChangeOpts { commit: sha.clone(), ..Default::default() }).unwrap();
    assert_eq!(one.commit.as_deref(), Some(sha.as_str()));
    assert_eq!(ids(&one), ["AAA-02:test", "AAA-03:spec"]);
    assert!(one.files.iter().all(|f| f.stage == "committed"));
    assert!(a.changes(&ChangeOpts { commit: "--output=x".into(), ..Default::default() }).is_err());

    // history: the branch commit is not on main
    let h = a.p.history("", "", 10).unwrap();
    assert_eq!((h.base.as_deref(), h.on_base, h.commits.len(), h.commits[0].subject.as_str()), (Some("main"), false, 1, "work"));
    assert_eq!(h.uncommitted, 1);
    // the filters apply: the branch commit touches scanned files, so it stays
    let h = a.history("", "", 10, &ChangeOpts::default()).unwrap();
    assert_eq!(h.commits.len(), 1);
    git(&["checkout", "-qf", "main"]);
    let h = Analysis::load(Some(&d)).unwrap().p.history("", "", 10).unwrap();
    assert!(h.on_base && h.commits[0].subject == "base");
}

#[doc = "[SCAN-20]"]
#[test]
fn history_leaves_out_commits_the_filters_hide() {
    use spec17_core::ChangeOpts;
    let d = scratch("history_filters");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n");
    write(&d, "notes.txt", "n\n");
    let git = |a: &[&str]| {
        let r = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap();
        assert!(r.status.success(), "{a:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    git(&["checkout", "-qb", "feature"]);
    write(&d, "notes.txt", "n2\n");
    git(&["commit", "-qam", "notes only"]);
    write(&d, "specs/a.md", "- **AAA-01** MUST — one!\n");
    git(&["commit", "-qam", "spec"]);
    let a = Analysis::load(Some(&d)).unwrap();
    let subjects = |o: &ChangeOpts| a.history("", "", 10, o).unwrap().commits.into_iter().map(|c| c.subject).collect::<Vec<_>>();
    assert_eq!(subjects(&ChangeOpts::default()), ["spec"]);
    assert_eq!(subjects(&ChangeOpts { show_all: true, ..Default::default() }), ["spec", "notes only"]);
}

#[doc = "[SCAN-18]"]
#[test]
fn braces_in_strings_do_not_stretch_a_unit() {
    use spec17_core::ChangeOpts;
    let d = scratch("braces");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n- **AAA-02** MUST — two.\n");
    // the first test opens a brace inside a string and never closes it in code
    let t = |b: &str| format!("// [AAA\\x2D01]\nfun t1() {{\n    check(\"{{\")  // {{\n}}\n\n// [AAA\\x2D02]\nfun t2() {{\n    check({b})\n}}\n").replace("\\x2D", "-");
    write(&d, "tests/AT.kt", &t("1"));
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "tests/AT.kt", &t("2"));
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    assert_eq!(c.requirements.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["AAA-02"], "{c:?}");
}

#[doc = "[SCAN-28, GRAPH-06]"]
#[test]
fn a_repo_with_no_specs_still_opens_and_lists_its_sources_and_tests() {
    let a = Analysis::load(Some(&data("nospecs"))).unwrap();
    let r = a.report();
    assert_eq!((r.requirements, r.spec_files, r.refs), (0, 0, 0));
    assert!(a.p.spec_files().is_empty() && a.p.spec_paths().is_empty());
    // no filter: nothing to list is not an error; a filter that matches nothing still is
    assert!(a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().rows.is_empty());
    assert!(a.status(&StatusOpts { prefix: Some("NOPE".into()), ..Default::default() }).is_err());
    assert!(a.changes(&Default::default()).is_ok());
    assert!(r.text(&a, 12).contains("note: no specs found"));
    let m = a.modules_view();
    let src = m.modules.iter().find(|x| x.sources == ["src/greeter.py"]).expect("the source file is listed");
    assert_eq!(src.src_files, 1);
    assert_eq!((m.modules.iter().map(|x| x.test_files).sum::<usize>(), m.modules.iter().map(|x| x.tests).sum::<usize>()), (1, 1));
    assert_eq!(a.tests_view().total, 1);
}

#[doc = "[SCAN-28]"]
#[test]
fn a_configured_specs_path_that_is_missing_counts_as_no_specs() {
    let d = std::env::temp_dir().join(format!("spec17-{}-nospec-cfg", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    write(&d, "spec17.json", r#"{"specs":"nothing-here"}"#);
    write(&d, "src/a.py", "def a():\n    pass\n");
    assert_eq!(Analysis::load(Some(&d)).unwrap().report().requirements, 0);
}

#[doc = "[SCAN-30, SCAN-31]"]
#[test]
fn a_requirement_names_the_newest_commit_that_touched_it() {
    let d = scratch("blame");
    write(&d, "specs/01-a.md", "- **BLM-01** MUST — one.\n- **BLM-02** MUST — two.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=Ann Author", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "one"]);
    write(&d, "specs/01-a.md", "- **BLM-01** MUST — one.\n- **BLM-02** MUST — two, edited.\n");
    git(&["commit", "-qam", "two"]);
    let a = Analysis::load(Some(&d)).unwrap();
    let c = a.blame_commits().unwrap();
    assert!(c["BLM-01"].sha.len() == 40 && c["BLM-01"].sha != c["BLM-02"].sha, "{c:?}");
    assert_eq!((c["BLM-02"].author.as_str(), c["BLM-02"].subject.as_str(), c["BLM-02"].date.len()), ("Ann Author", "two", 10), "{c:?}");
    let b = a.blame_at("specs/01-a.md", &[1, 2, 9]).unwrap();
    assert!(b[&1].subject == "one" && b[&2].subject == "two" && !b.contains_key(&9), "{b:?}");
    assert!(a.blame_at("/etc/passwd", &[1]).is_err());
    write(&d, "specs/01-a.md", "- **BLM-01** MUST — one, uncommitted.\n- **BLM-02** MUST — two, edited.\n");
    let c = Analysis::load(Some(&d)).unwrap().blame_commits().unwrap();
    assert!(!c.contains_key("BLM-01") && c.contains_key("BLM-02"), "{c:?}");
}

// the repo's git setup must not decide what spec17 sees: a project in a subfolder, non-ASCII names, a user's diff settings
#[doc = "[SCAN-18, SCAN-30]"]
#[test]
fn changes_and_blame_work_from_a_subfolder_with_non_ascii_names_and_custom_diff_settings() {
    let top = scratch("git-shapes");
    let d = top.join("sub");
    write(&d, "specs/ü.md", "- **GIT-01** MUST — one.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&top).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    git(&["config", "diff.noprefix", "true"]);
    write(&d, "specs/ü.md", "- **GIT-01** MUST — one, edited.\n");
    let ids = |o: &spec17_core::ChangeOpts| Analysis::load(Some(&d)).unwrap().changes(o).unwrap().requirements.into_iter().map(|r| (r.id, r.before.is_some())).collect::<Vec<_>>();
    assert_eq!(ids(&Default::default()), [("GIT-01".to_string(), true)]);
    git(&["add", "."]);
    assert_eq!(ids(&spec17_core::ChangeOpts { staged: true, ..Default::default() }), [("GIT-01".to_string(), true)]);
    git(&["commit", "-qm", "edit"]);
    assert_eq!(ids(&spec17_core::ChangeOpts { commit: "HEAD".into(), ..Default::default() }), [("GIT-01".to_string(), true)]);
    write(&d, "specs/new.md", "- **GIT-02** MUST — not committed.\n");
    let c = Analysis::load(Some(&d)).unwrap().blame_commits().unwrap();
    assert!(c.contains_key("GIT-01") && !c.contains_key("GIT-02"), "{c:?}");
}

#[doc = "[SCAN-32]"]
#[test]
fn a_requirement_changes_only_when_its_text_differs_from_the_base() {
    use spec17_core::ChangeOpts;
    let d = scratch("realchange");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **REA-01** MUST — one long\n  wrapped bullet.\n- **REA-02** MUST — two.\n- **REA-03** MUST — three.\n");
    write(&d, "src/a.kt", "// (REA-03)\nfun f() {\n    1\n}\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    // REA-01: rewrapped only; REA-02: really edited; REA-03: its cited code re-indented only
    write(&d, "specs/a.md", "- **REA-01** MUST — one long wrapped\n  bullet.\n- **REA-02** MUST — two, edited.\n- **REA-03** MUST — three.\n");
    write(&d, "src/a.kt", "// (REA-03)\nfun f() {\n        1\n}\n");
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    assert_eq!(c.requirements.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["REA-02"], "{c:?}");
    write(&d, "src/a.kt", "// (REA-03)\nfun f() {\n    2\n}\n");
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    assert_eq!(c.requirements.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["REA-02", "REA-03"], "{c:?}");
}

#[doc = "[SCAN-18]"]
#[test]
fn a_change_note_names_the_line_of_the_exact_test() {
    use spec17_core::ChangeOpts;
    let d = scratch("noteline");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **NLN-01** MUST — one.\n");
    let one = "// [NLN\\x2D01]\nfun t1() {\n    check(1)\n}\n".replace("\\x2D", "-");
    write(&d, "tests/AT.kt", &one);
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "tests/AT.kt", &format!("{one}\n{}", one.replace("t1", "t2")));
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    let lines: Vec<_> = c.requirements[0].notes.iter().map(|n| (n.action.as_str(), n.line)).collect();
    assert_eq!(lines, [("tag added", Some(6))], "{c:?}");

    // without braces a unit runs to the end of the file: an edit still belongs to the nearest tag above it
    let d = scratch("noteline-py");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["py"]}"#);
    write(&d, "specs/a.md", "- **NLN-01** MUST — one.\n");
    let py = |b: &str| format!("# [NLN\\x2D01]\ndef test_one():\n    assert 1\n\n# [NLN\\x2D01]\ndef test_two():\n    assert {b}\n").replace("\\x2D", "-");
    write(&d, "tests/a_test.py", &py("2"));
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "tests/a_test.py", &py("3"));
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    let lines: Vec<_> = c.requirements[0].notes.iter().map(|n| (n.action.as_str(), n.line)).collect();
    assert_eq!(lines, [("changed", Some(5))], "{c:?}");
}

#[doc = "[SCAN-41]"]
#[test]
fn a_changed_requirement_carries_its_old_and_new_model() {
    use spec17_core::ChangeOpts;
    let d = scratch("sides");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **SID-01** MUST — one\n  wrapped.\n- **SID-02** MAY — gone.\n- **SID-04** MAY — moves.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "specs/a.md", "- **SID-01** SHOULD — uno\n  wrapped.\n- **SID-03** MUST — new.\n");
    write(&d, "specs/b.md", "- **SID-04** MAY — moves.\n");
    let sides = |o: &ChangeOpts| -> Vec<String> {
        let show = |s: &Option<spec17_core::scan::Spec>| s.as_ref().map_or("-".into(), |s| format!("{} {} {}", s.file, s.level, s.text));
        Analysis::load(Some(&d)).unwrap().changes(o).unwrap().requirements.iter().map(|r| format!("{}: {} | {}", r.id, show(&r.before), show(&r.after))).collect()
    };
    let want = [
        "SID-01: specs/a.md MUST one wrapped. | specs/a.md SHOULD uno wrapped.",
        "SID-02: specs/a.md MAY gone. | -",
        "SID-03: - | specs/a.md MUST new.",
        "SID-04: specs/a.md MAY moves. | specs/b.md MAY moves.",
    ];
    assert_eq!(sides(&ChangeOpts::default()), want);
    // staged: the new side is the index, not the later edit in the working tree
    git(&["add", "."]);
    write(&d, "specs/a.md", "- **SID-01** MAY — later.\n  wrapped.\n- **SID-03** MUST — new.\n");
    assert_eq!(sides(&ChangeOpts { staged: true, ..Default::default() }), want);
    // an explained commit: both sides come from git, whatever the working tree says
    git(&["commit", "-qm", "y"]);
    assert_eq!(sides(&ChangeOpts { commit: "HEAD".into(), ..Default::default() }), want);
}

#[doc = "[SCAN-42]"]
#[test]
fn changes_and_status_filter_requirements_by_what_changed() {
    use spec17_core::{ChangeOpts, StatusOpts};
    let d = scratch("kinds");
    write(&d, "spec17.json", r#"{"src":["src"],"tests":["tests"],"ext":["kt"]}"#);
    write(&d, "specs/a.md", "- **KND-01** MUST — one.\n- **KND-02** MUST — two.\n- **KND-03** MUST — three.\n");
    let test = |b: &str| format!("// [KND\\x2D02]\nfun t() {{\n    check({b})\n}}\n").replace("\\x2D", "-");
    let src = |b: &str| format!("// (KND\\x2D03)\nfun f() {{\n    return {b}\n}}\n").replace("\\x2D", "-");
    write(&d, "tests/AT.kt", &test("1"));
    write(&d, "src/A.kt", &src("1"));
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    write(&d, "specs/a.md", "- **KND-01** MUST — one, edited.\n- **KND-02** MUST — two.\n- **KND-03** MUST — three.\n");
    write(&d, "tests/AT.kt", &test("2"));
    write(&d, "src/A.kt", &src("2"));
    let a = Analysis::load(Some(&d)).unwrap();
    let kinds = |k: &str| spec17_core::changes::kinds(&[k.to_string()]).unwrap();
    let changes = |k: &str| a.changes(&ChangeOpts { kinds: kinds(k), ..Default::default() }).unwrap().requirements.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    let status = |k: &str| a.status(&StatusOpts { changed_kind: kinds(k), ..Default::default() }).unwrap().rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(changes(""), ["KND-01", "KND-02", "KND-03"]);
    assert_eq!(changes("spec"), ["KND-01"]);
    assert_eq!(changes("test,code"), ["KND-02", "KND-03"]);
    // a kind alone implies the working tree against HEAD
    assert_eq!(status("spec"), ["KND-01"]);
    assert_eq!(status("src"), ["KND-03"]);
    assert!(spec17_core::changes::kinds(&["docs".into()]).is_err());
}

#[doc = "[SCAN-43]"]
#[test]
fn text_output_follows_a_listed_id_with_its_spec_text() {
    let d = fixture("snippets");
    let long = "word ".repeat(40);
    write(&d, "specs/a.md", &format!("- **DEM\x2D01** MUST — {long}\n- **DEM\x2D02** MUST — short, see DEM\x2D01.\n"));
    write(&d, "tests/DemoTests.swift", "@Test(\"[DEM\x2D99] unknown\") func a() {\n    #expect(true)\n}\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let report = a.report().text(&a, 12);
    assert!(report.contains("  DEM\x2D02 specs/a.md:2  short, see DEM\x2D01.\n"), "{report}");
    let cut = spec17_core::report::chars(&a.s["DEM\x2D01"].text, 100);
    assert!(cut.ends_with("word…") && cut.chars().count() <= 101, "{cut}");
    assert!(report.contains(&format!("  DEM\x2D01 specs/a.md:1  {cut}\n")), "{report}");
    // an ID in no spec has no text to show
    assert!(report.contains("    DEM\x2D99 tests/DemoTests.swift:1\n"), "{report}");
    let trace = a.trace("DEM\x2D02").unwrap().text(&a);
    assert!(trace.contains(&format!("  cites:\n    DEM\x2D01  {cut}\n")), "{trace}");
    // an issue with no ID keeps its words in order
    write(&d, "specs/b.md", "### Requirement: no id\nIt SHALL work.\n");
    let o = StatusOpts { issues: true, ..Default::default() };
    let issues = Analysis::load(Some(&d)).unwrap().status(&o).unwrap().text(&o);
    assert!(issues.contains("(not counted)  issue: Requirement"), "{issues}");
}

#[cfg(unix)]
#[doc = "[SCAN-10, SCAN-18]"]
#[test]
fn a_repo_without_commits_lists_changes_and_reads_no_outside_symlink() {
    let d = scratch("unborn");
    let outside = scratch("unborn-outside.txt");
    fs::write(&outside, "TOPSECRET\n").unwrap();
    write(&d, "specs/a.md", "- **AAA-01** MUST — one.\n");
    write(&d, "src/a.py", "x = 1\n");
    std::os::unix::fs::symlink(&outside, d.join("src/leak.py")).unwrap();
    for args in [&["init", "-q"][..], &["add", "specs"]] {
        assert!(std::process::Command::new("git").args(args).current_dir(&d).status().unwrap().success());
    }
    let a = Analysis::load(Some(&d)).unwrap();
    let o = spec17_core::changes::ChangeOpts { show_all: true, ..Default::default() };
    let c = a.changes(&o).unwrap();
    assert!(c.files.iter().any(|f| f.path == "specs/a.md" && f.stage == "staged"));
    assert!(!a.file_diff("src/leak.py", &o).unwrap().diff.contains("TOPSECRET"));
    assert!(a.file_diff("specs/a.md", &o).unwrap().diff.contains("AAA-01"));
    assert!(a.history("", "", 50, &o).unwrap().commits.is_empty());
    assert!(a.blame_commits().unwrap().is_empty());
}

#[doc = "[API-12]"]
#[test]
fn an_unreadable_ignore_file_is_left_alone() {
    let d = scratch("ignore-bytes");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join(".spec17ignore"), b"# caf\xe9\n/keep/\n").unwrap();
    assert!(spec17_core::detect::Ignore::set_module_hidden(&d, "x", true, || true).is_err());
    assert_eq!(fs::read(d.join(".spec17ignore")).unwrap(), b"# caf\xe9\n/keep/\n");
}

#[doc = "[GRAPH-07]"]
#[test]
fn uncovered_checks_every_source_folder() {
    let d = scratch("uncovered-dirs");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src","lib"],"ext":["swift"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "src/Demo.swift", "\n\n\n\n");
    write(&d, "lib/Other.swift", "\n\n\n\n");
    index(&d, true);
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("insert into nodes values ('o1','struct','Other','Other','lib/Other.swift',1,3,'internal');").unwrap();
    for f in ["src/Demo.swift", "lib/Other.swift"] {
        stamp(&d, f);
    }
    let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
    let mut files: Vec<_> = u.files.iter().map(|f| f.file.clone()).collect();
    files.sort();
    assert_eq!(files, ["lib/Other.swift", "src/Demo.swift"]);
}

#[doc = "[GRAPH-07]"]
#[test]
fn uncovered_ignores_hidden_files_and_lookalike_folders() {
    let d = scratch("uncovered-literal");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src","app_code"],"ext":["swift"]}"#);
    write(&d, ".spec17ignore", "/src/hidden/\n");
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "src/Demo.swift", "\n\n\n\n");
    index(&d, true);
    // `_` is no wildcard and case counts: AppXCode is not app_code
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("
        insert into nodes values ('h1','struct','Hid','Hid','src/hidden/helper.rs',1,3,'internal'),
                                 ('w1','struct','Wrong','Wrong','AppXCode/wrong.rs',1,3,'internal'),
                                 ('c1','struct','Case','Case','SRC/case.rs',1,3,'internal');").unwrap();
    stamp(&d, "src/Demo.swift");
    let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
    assert_eq!(u.files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["src/Demo.swift"]);
}

/// git in `d`, as the tests commit with it.
fn git_in(d: &Path, a: &[&str]) -> String {
    let r = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(d).output().unwrap();
    assert!(r.status.success(), "{a:?}: {}", String::from_utf8_lossy(&r.stderr));
    String::from_utf8_lossy(&r.stdout).trim().to_string()
}

#[doc = "[SCAN-18, SCAN-20]"]
#[cfg(unix)] // Windows rejects these names
#[test]
fn changes_and_history_keep_files_whose_names_git_quotes() {
    use spec17_core::ChangeOpts;
    let d = scratch("quoted-names");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["kt"]}"#);
    let names = ["specs/a\"b.md", "specs/c\td.md"];
    for n in names {
        write(&d, n, "- **AAA-01** MUST — one.\n");
    }
    write(&d, "specs/plain.md", "- **AAA-02** MUST — two.\n");
    git_in(&d, &["init", "-q"]);
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "base"]);
    for n in names {
        write(&d, n, "- **AAA-01** MUST — one, edited.\n");
    }
    write(&d, "specs/new\"one.md", "- **AAA-03** MUST — three.\n"); // untracked
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    let mut files: Vec<_> = c.files.iter().map(|f| format!("{}:{}", f.path, f.kind)).collect();
    files.sort();
    assert_eq!(files, ["specs/a\"b.md:spec", "specs/c\td.md:spec", "specs/new\"one.md:spec"]);
    assert!(c.requirements.iter().any(|r| r.id == "AAA-01" && r.changed == ["spec"]));
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "edit"]);
    let h = Analysis::load(Some(&d)).unwrap().history("", "", 5, &ChangeOpts::default()).unwrap();
    assert_eq!(h.commits.len(), 2, "both commits touch a spec");
}

#[doc = "[SCAN-18, SCAN-20]"]
#[test]
fn deleting_the_last_spec_is_a_spec_change() {
    use spec17_core::ChangeOpts;
    for (name, spec) in [("last-spec-file", "SPEC.md"), ("last-spec-folder-file", "specs/a.md")] {
        let d = scratch(name);
        write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["kt"]}"#);
        write(&d, spec, "- **AAA-01** MUST — one.\n");
        write(&d, "src/a.kt", "// (AAA-01)\nclass A\n");
        git_in(&d, &["init", "-q"]);
        git_in(&d, &["add", "."]);
        git_in(&d, &["commit", "-qm", "base"]);
        git_in(&d, &["rm", "-q", spec]);
        let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
        assert_eq!(c.files.iter().map(|f| (f.path.as_str(), f.kind.as_str())).collect::<Vec<_>>(), [(spec, "spec")], "{name}");
        assert!(c.requirements.iter().any(|r| r.id == "AAA-01" && r.deleted), "{name}");
        git_in(&d, &["commit", "-qm", "drop"]);
        let h = Analysis::load(Some(&d)).unwrap().history("", "", 5, &ChangeOpts::default()).unwrap();
        assert_eq!(h.commits.len(), 2, "{name}: the deleting commit is listed");
    }
}

#[doc = "[SCAN-30]"]
#[test]
fn blame_attributes_commits_in_sha256_repos() {
    let d = scratch("sha256-blame");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["kt"]}"#);
    write(&d, "SPEC.md", "- **AAA-01** MUST — one.\n");
    git_in(&d, &["init", "-q", "--object-format=sha256"]);
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "base"]);
    let c = Analysis::load(Some(&d)).unwrap().blame_commits().unwrap();
    assert_eq!(c["AAA-01"].sha, git_in(&d, &["rev-parse", "HEAD"]));
}

#[doc = "[GRAPH-07]"]
#[test]
fn overlap_pairs_need_two_specs_unless_asked() {
    let d = scratch("overlap-specs");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src"],"ext":["swift"]}"#);
    write(&d, "specs/a.md", "- **AAA-01** MUST — a.\n- **AAA-02** MUST — b.\n");
    write(&d, "specs/b.md", "- **BBB-01** MUST — c.\n");
    write(&d, "src/Demo.swift", "\nstruct Demo {\n  // (AAA-01) (AAA-02)\n}\n");
    index(&d, true);
    stamp(&d, "src/Demo.swift");
    let rows = |same: bool| Analysis::load(Some(&d)).unwrap().overlap("", same).unwrap().unwrap();
    assert!(rows(false).is_empty(), "one spec twice is no cross-spec overlap");
    assert_eq!(rows(true)[0].pairs.len(), 1);
    write(&d, "src/Demo.swift", "\nstruct Demo {\n  // (AAA-01) (BBB-01)\n}\n");
    let r = rows(false);
    assert_eq!((r.len(), r[0].pairs.len()), (1, 1));
}

#[doc = "[SCAN-18, SCAN-20]"]
#[test]
fn deleting_a_spec_found_by_content_is_a_spec_change() {
    use spec17_core::ChangeOpts;
    let cases = [
        ("custom", r#"{"specs":"custom"}"#, "custom/behaviour.md"),
        ("docs", "{}", "docs/behaviour.md"),
        ("openspec", "{}", "openspec/changes/add/specs/ui/spec.md"),
    ];
    for (name, cfg, spec) in cases {
        let d = scratch(&format!("deleted-{name}"));
        write(&d, "spec17.json", cfg);
        write(&d, spec, "- **AAA-01** MUST — one.\n");
        write(&d, "README.md", "hello\n");
        git_in(&d, &["init", "-q"]);
        git_in(&d, &["add", "."]);
        git_in(&d, &["commit", "-qm", "base"]);
        git_in(&d, &["rm", "-q", spec]);
        let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
        assert_eq!(c.files.iter().map(|f| (f.path.as_str(), f.kind.as_str())).collect::<Vec<_>>(), [(spec, "spec")], "{name}");
        git_in(&d, &["commit", "-qm", "drop"]);
        let h = Analysis::load(Some(&d)).unwrap().history("", "", 5, &ChangeOpts::default()).unwrap();
        assert_eq!(h.commits.len(), 2, "{name}");
    }
}

#[doc = "[SCAN-18, SCAN-19]"]
#[cfg(unix)]
#[test]
fn backslashes_and_glob_characters_in_names_stay_literal() {
    use spec17_core::ChangeOpts;
    let d = scratch("literal-names");
    write(&d, "spec17.json", "{}");
    for n in ["specs/a\\b.md", "specs/a[1].md", "specs/a1.md"] {
        write(&d, n, "- **AAA-01** MUST — one.\n");
    }
    git_in(&d, &["init", "-q"]);
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "base"]);
    for n in ["specs/a\\b.md", "specs/a[1].md"] {
        write(&d, n, "- **AAA-01** MUST — one, edited.\n");
    }
    write(&d, "specs/a1.md", "- **AAA-01** MUST — one, other.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let c = a.changes(&ChangeOpts::default()).unwrap();
    assert!(c.files.iter().any(|f| f.path == "specs/a\\b.md" && f.kind == "spec"), "{:?}", c.files);
    let diff = a.file_diff("specs/a[1].md", &ChangeOpts::default()).unwrap().diff;
    assert!(diff.contains("one, edited") && !diff.contains("one, other"), "{diff}");
}

#[doc = "[GRAPH-07]"]
#[test]
fn uncovered_accepts_a_source_folder_with_a_trailing_slash() {
    for (tag, src) in [("uncovered-slash", r#"["src/"]"#), ("uncovered-slash-twice", r#"["src","src/"]"#)] {
        let d = scratch(tag);
        write(&d, "spec17.json", &format!(r#"{{"tests":["tests"],"src":{src},"ext":["swift"]}}"#));
        write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
        write(&d, "src/Demo.swift", "\n\n\n\n");
        index(&d, true);
        stamp(&d, "src/Demo.swift");
        let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
        assert_eq!(u.files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["Demo.swift"], "{src}");
    }
}

#[doc = "[SCAN-30]"]
#[test]
fn commit_lookup_needs_git_but_not_a_first_commit() {
    let d = scratch("blame-no-git");
    write(&d, "spec17.json", "{}");
    write(&d, "SPEC.md", "- **AAA-01** MUST — one.\n");
    assert!(Analysis::load(Some(&d)).unwrap().blame_commits().is_err(), "outside git: not checked");
    git_in(&d, &["init", "-q"]);
    assert!(Analysis::load(Some(&d)).unwrap().blame_commits().unwrap().is_empty(), "no commit yet: nothing to attribute");
}

#[doc = "[GRAPH-07]"]
#[test]
fn uncovered_infra_paths_match_below_any_source_folder() {
    let d = scratch("uncovered-infra");
    write(&d, "spec17.json", r#"{"tests":["tests"],"src":["src","src/ui"],"ext":["swift"],"infra_paths":["ui/"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "src/Demo.swift", "\n\n\n\n");
    index(&d, true);
    Connection::open(d.join(".codegraph/codegraph.db")).unwrap().execute_batch("
        insert into nodes values ('b1','struct','Btn','Btn','src/ui/controls/Btn.swift',1,3,'internal');").unwrap();
    stamp(&d, "src/Demo.swift");
    let u = Analysis::load(Some(&d)).unwrap().uncovered("", 5, 1).unwrap().unwrap();
    assert_eq!((u.files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), u.skipped.infra), (vec!["src/Demo.swift"], 1));
}

// ───────────────────────────── approvals ─────────────────────────────

/// A repo with two specs files and no records.
fn approvals_repo(name: &str) -> PathBuf {
    let d = scratch(name);
    write(&d, "spec17.json", "{}");
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing\n  wrapped over two lines.\n- **DEM-02** SHOULD — second thing.\n");
    d
}

fn state(d: &Path, id: &str) -> String {
    Analysis::load(Some(d)).unwrap().approval(id).map_or("none".into(), |a| a.state)
}

fn by(via: &'static str) -> Gate {
    Gate { via, signoff: Default::default(), sign: false }
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[doc = "[SCAN-44]"]
#[test]
fn digest_survives_rewrap_move_and_reorder_but_not_an_edit() {
    let d = approvals_repo("digest");
    let digest = |d: &Path, id: &str| spec17_core::scan::digest(&Analysis::load(Some(d)).unwrap().s[id]);
    let first = digest(&d, "DEM-01");
    // pinned: a scanner change that alters these turns every approval `changed`, so it needs a new `canonical` (SCAN-44)
    write(&d, "specs/03.md", "| ID | Level | Text |\n|---|---|---|\n| DEM-03 | MUST | a table row [P1] [S] (manual) |\n\n### DEM-04: heading block\n\nThe system SHALL keep it.\n");
    let pinned = [first.as_str(), &digest(&d, "DEM-03"), &digest(&d, "DEM-04")].map(|s| s[7..19].to_string());
    assert_eq!(pinned, ["e2a34dbafb19", "daba71cd8a8d", "466f0062ec67"]);
    fs::remove_file(d.join("specs/03.md")).unwrap();
    write(&d, "specs/01.md", "- **DEM-02** SHOULD — second thing.\n- **DEM-01** MUST — first   thing wrapped\n  over two lines.\n");
    assert_eq!(digest(&d, "DEM-01"), first, "rewrap and reorder");
    write(&d, "specs/01.md", "- **DEM-02** SHOULD — second thing.\n");
    write(&d, "specs/other/02.md", "- ✅ **DEM-01** MUST — first thing wrapped over two lines.\n");
    assert_eq!(digest(&d, "DEM-01"), first, "moved to another file, check mark ignored");
    write(&d, "specs/other/02.md", "- **DEM-01** MUST — first thing, changed.\n");
    assert_ne!(digest(&d, "DEM-01"), first, "wording");
    write(&d, "specs/other/02.md", "- **DEM-01** SHOULD — first thing wrapped over two lines.\n");
    assert_ne!(digest(&d, "DEM-01"), first, "level");
}

#[doc = "[SCAN-44, SCAN-45]"]
#[test]
fn literal_spacing_changes_current_and_legacy_reviews() {
    use sha2::{Digest, Sha256};
    let d = approvals_repo("literal-spacing");
    let text = "Use `a  b` and ``x `  y``.";
    write(&d, "specs/01.md", &format!("- **DEM-01** MUST — {text}\n"));
    let a = Analysis::load(Some(&d)).unwrap();
    let w = a.review(&ids(&["DEM-01"]), false, "approve", &by("cli"), "").unwrap();
    let path = d.join(w.file);
    let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(record["canonical"], 2);
    for version in [2, 1] {
        if version == 1 {
            let hash = Sha256::digest(b"spec17-req-v1\0DEM-01\0MUST\0Use `a b` and ``x ` y``.");
            record["canonical"] = 1.into();
            record["requirements"]["DEM-01"]["digest"] = format!("sha256:{}", spec17_core::scan::hex(hash)).into();
            fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        }
        for (wording, current) in [("Use  `a  b`\n  and ``x `  y``.", true), ("Use `a\n b` and ``x `  y``.", true), ("Use `a\n  b` and ``x `  y``.", false), ("Use `a b` and ``x `  y``.", false), ("Use `a  b` and ``x `\ty``.", false)] {
            write(&d, "specs/01.md", &format!("- **DEM-01** MUST — {wording}\n"));
            let a = Analysis::load(Some(&d)).unwrap();
            assert_eq!(a.approval("DEM-01").unwrap().state, if current { "approved" } else { "changed" });
            assert_eq!(a.reviews("DEM-01")[0].current, current);
            assert_eq!(a.approved_text("DEM-01").is_some(), !current);
        }
    }
}

#[doc = "[SCAN-45, SCAN-47]"]
#[test]
fn approve_edit_reject_walks_the_states() {
    let d = approvals_repo("approve-states");
    assert_eq!(state(&d, "DEM-01"), "none", "no records: no state");
    let a = Analysis::load(Some(&d)).unwrap();
    let w = a.review(&ids(&["dem-01"]), false, "approve", &by("cli"), "baseline").unwrap();
    assert!(w.file.starts_with(".spec17/reviews/") && w.file.ends_with(".json") && d.join(&w.file).is_file());
    assert_eq!((state(&d, "DEM-01"), state(&d, "DEM-02")), ("approved".into(), "unapproved".into()));
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing, edited.\n- **DEM-02** SHOULD — second thing.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.approval("DEM-01").unwrap().state, "changed");
    assert_eq!(a.approved_text("DEM-01").as_deref(), Some("first thing wrapped over two lines."));
    let t = a.trace("DEM-01").unwrap();
    assert!(t.text(&a).contains("approval: changed (by "), "{}", t.text(&a));
    // the reviews follow each other even within one second
    a.review(&ids(&["DEM-01"]), false, "reject", &by("cli"), "").unwrap();
    assert_eq!(state(&d, "DEM-01"), "rejected");
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&[], true, "approve", &by("dashboard"), "").unwrap();
    assert_eq!((state(&d, "DEM-01"), state(&d, "DEM-02")), ("rejected".into(), "approved".into()), "--changed leaves a rejected one for an explicit review");
    Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &by("cli"), "").unwrap();
    assert_eq!(state(&d, "DEM-01"), "approved");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.review(&[], true, "approve", &by("cli"), "").unwrap_err(), "nothing to approve");
    assert!(a.review(&ids(&["NOPE-01"]), false, "approve", &by("cli"), "").unwrap_err().contains("not in specs"));
    let st = a.status(&StatusOpts { approval: vec!["approved".into()], ..Default::default() }).unwrap();
    assert_eq!(st.rows.len(), 2);
    assert!(a.status(&StatusOpts { approval: vec!["bogus".into()], ..Default::default() }).is_err());
    assert!(a.review(&ids(&["DEM-01"]), true, "reject", &by("cli"), "").is_err() && a.review(&ids(&["DEM-01"]), false, "maybe", &by("cli"), "").is_err());
}

#[doc = "[SCAN-45, SCAN-47]"]
#[test]
fn reject_turns_down_a_proposal_and_an_edit_asks_for_a_new_review() {
    let d = approvals_repo("reject");
    Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-02"]), false, "reject", &by("cli"), "no").unwrap();
    assert_eq!((state(&d, "DEM-01"), state(&d, "DEM-02")), ("unapproved".into(), "rejected".into()), "an unapproved requirement can be rejected");
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing\n  wrapped over two lines.\n- **DEM-02** SHOULD — second thing, reworded.\n");
    assert_eq!(state(&d, "DEM-02"), "changed", "the wording changed since the rejection");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.approved_text("DEM-02"), None, "only an approval pins text worth showing");
    assert!(a.status(&StatusOpts { verify: true, ..Default::default() }).unwrap().rows.iter().any(|r| r.id == "DEM-02"));
}

#[doc = "[SCAN-49]"]
#[test]
fn a_comment_needs_a_note_keeps_the_state_and_joins_the_history() {
    let d = approvals_repo("comment");
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&ids(&["DEM-01"]), false, "approve", &by("cli"), "ok").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.review(&ids(&["DEM-01"]), false, "comment", &by("cli"), "  ").unwrap_err(), "a comment needs a note");
    a.review(&ids(&["DEM-01", "DEM-02"]), false, "comment", &by("mcp"), " why two lines? ").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.approval("DEM-01").unwrap().state.as_str(), a.approval("DEM-02").unwrap().state.as_str()), ("approved", "unapproved"), "a comment decides nothing");
    assert_eq!((a.comments("DEM-01"), a.comments("DEM-02"), a.comments("DEM-99")), (1, 1, 0));
    let rows = a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().rows;
    assert!(rows.iter().all(|r| r.comments == 1) && serde_json::to_string(&rows[0]).unwrap().contains("\"comments\":1"));
    let t = a.trace("DEM-01").unwrap();
    assert_eq!(t.reviews.iter().map(|r| (r.decision.as_str(), r.note.as_str(), r.current)).collect::<Vec<_>>(), [("approve", "ok", true), ("comment", "why two lines?", true)]);
    let text = t.text(&a);
    assert!(text.contains("approve by ") && text.contains("via cli (unsigned): ok\n") && text.contains("comment by ") && text.contains("via mcp (unsigned): why two lines?\n") && !text.contains("earlier wording"), "{text}");
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing, edited.\n- **DEM-02** SHOULD — second thing.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let t = a.trace("DEM-01").unwrap();
    assert!(t.reviews.iter().all(|r| !r.current), "both reviews are of the earlier wording");
    assert!(t.text(&a).contains("(earlier wording)\n"));
    assert!(a.trace("DEM-02").unwrap().reviews[0].current);
    // none: no comments key, no history
    let d = approvals_repo("comment-none");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(!serde_json::to_string(&a.status(&StatusOpts { all: true, ..Default::default() }).unwrap().rows[0]).unwrap().contains("comments"));
}

#[doc = "[SCAN-50]"]
#[test]
fn the_approval_filter_matches_any_of_state_signed_and_commented() {
    let d = approvals_repo("commented");
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&ids(&["DEM-01"]), false, "comment", &by("cli"), "why?").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&ids(&["DEM-02"]), false, "reject", &by("cli"), "").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    let list = |v: &[&str]| a.status(&StatusOpts { approval: ids(v), ..Default::default() }).unwrap().rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!((list(&["commented"]), list(&["rejected"]), list(&["signed"])), (ids(&["DEM-01"]), ids(&["DEM-02"]), Vec::<String>::new()), "unsigned records are not signed");
    assert_eq!(list(&["rejected", "commented"]), ids(&["DEM-01", "DEM-02"]), "any of the values");
    assert_eq!(list(&["unapproved"]), ids(&["DEM-01"]), "a comment leaves the state unapproved");
    assert!(a.status(&StatusOpts { approval: ids(&["commented"]), ..Default::default() }).unwrap().listing, "a filter makes it a listing");
    let bad = a.status(&StatusOpts { approval: ids(&["maybe"]), ..Default::default() }).unwrap_err();
    assert!(bad.contains("signed, commented"), "{bad}");
}

#[doc = "[API-31]"]
#[test]
fn reviews_list_every_review_with_the_wording_it_was_made_on() {
    let d = approvals_repo("review-list");
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&ids(&["DEM-01", "DEM-02"]), false, "approve", &by("cli"), "").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    a.review(&ids(&["DEM-01"]), false, "comment", &by("mcp"), "why?").unwrap();
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing, edited.\n- **DEM-02** SHOULD — second thing.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let all = a.review_list(None, &[], false).unwrap();
    assert_eq!(all.iter().map(|r| (r.id.as_str(), r.decision.as_str(), r.current)).collect::<Vec<_>>(), [("DEM-01", "approve", false), ("DEM-02", "approve", true), ("DEM-01", "comment", false)]);
    assert!(all[0].level == "MUST" && all[0].text.starts_with("first thing") && !all[0].text.contains("edited"), "the wording of the record, not the spec now");
    let pick = |id: Option<&str>, d: &[&str], c| a.review_list(id, &d.iter().map(|s| s.to_string()).collect::<Vec<_>>(), c).unwrap().len();
    assert_eq!((pick(Some("dem-01"), &[], false), pick(None, &["comment"], false), pick(None, &["comment", "reject"], false), pick(None, &[], true), pick(None, &["comment"], true)), (2, 1, 1, 1, 0));
    assert!(a.review_list(None, &["maybe".into()], false).is_err());
}

#[doc = "[SCAN-45, SCAN-46]"]
#[test]
fn removed_requirement_is_listed_in_the_report() {
    let d = approvals_repo("approve-removed");
    Analysis::load(Some(&d)).unwrap().review(&[], true, "approve", &by("cli"), "").unwrap();
    write(&d, "specs/01.md", "- **DEM-02** SHOULD — second thing.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    let r = a.report();
    let sum = r.approvals.as_ref().unwrap();
    assert_eq!((sum.approved, sum.removed.len()), (1, 1));
    assert_eq!(sum.removed[0].id, "DEM-01");
    let text = r.text(&a, 12);
    assert!(text.contains("approvals: approved 1 | changed 0 | no decision 0 | rejected 0 | removed 1\n  signatures of approved: verified 0 | unverified 0 | unsigned 1 | invalid 0\n  removed after approval: DEM-01 first thing wrapped over two lines.\n"), "{text}");
    assert_eq!(a.approval("DEM-01").unwrap().state, "removed");
    assert_eq!(a.trace("DEM-01").unwrap().approval.unwrap().state, "removed");
    // rejecting a removed requirement is allowed
    a.review(&ids(&["DEM-01"]), false, "reject", &by("cli"), "").unwrap();
    assert!(Analysis::load(Some(&d)).unwrap().report().approvals.unwrap().removed.is_empty());
}

#[doc = "[SCAN-45, SCAN-47, SCAN-49]"]
#[test]
fn unapprove_withdraws_an_approval_or_a_rejection_and_clears_a_removed_one() {
    let d = approvals_repo("unapprove");
    let go = |id: &str, decision: &str| Analysis::load(Some(&d)).unwrap().review(&ids(&[id]), false, decision, &by("cli"), "");
    go("DEM-01", "approve").unwrap();
    go("DEM-02", "reject").unwrap();
    Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "comment", &by("cli"), "why?").unwrap();
    assert!(go("DEM-01", "unapprove").is_ok() && go("DEM-02", "unapprove").is_ok());
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.approval("DEM-01").unwrap().state.as_str(), a.approval("DEM-02").unwrap().state.as_str()), ("unapproved", "unapproved"), "as if never decided");
    assert_eq!(a.comments("DEM-01"), 1, "the comment stays");
    assert_eq!(a.review_list(None, &ids(&["unapprove"]), false).unwrap().len(), 2);
    assert!(a.trace("DEM-01").unwrap().text(&a).contains("withdrew by "));
    assert!(serde_json::to_string(&a.reviews("DEM-01")).unwrap().contains("\"decision\":\"unapprove\""));
    assert_eq!(go("DEM-01", "unapprove").unwrap_err(), "DEM-01: nothing to withdraw");
    assert!(go("DEM-01", "maybe").unwrap_err().ends_with("is not approve, reject, unapprove, comment"));
    // the withdrawn requirement is approved again by a later decision
    go("DEM-01", "approve").unwrap();
    assert_eq!(state(&d, "DEM-01"), "approved");
    // a removed requirement is cleared from the removed list
    write(&d, "specs/01.md", "- **DEM-02** SHOULD — second thing.\n");
    assert_eq!(Analysis::load(Some(&d)).unwrap().report().approvals.unwrap().removed.len(), 1);
    go("DEM-01", "unapprove").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.report().approvals.unwrap().removed.is_empty() && a.approval("DEM-01").is_none());
    let trace = a.trace("DEM-01").unwrap();
    assert!(trace.spec.is_none() && trace.approval.is_none());
    assert_eq!(trace.reviews.last().unwrap().decision, "unapprove");
    assert!(trace.text(&a).contains("not in specs (review history recorded)"));
}

#[doc = "[SCAN-45]"]
#[test]
fn records_merge_by_time_not_by_file_name_and_broken_ones_are_notes() {
    let d = approvals_repo("approve-merge");
    let a = Analysis::load(Some(&d)).unwrap();
    let e = spec17_core::scan::digest(&a.s["DEM-01"]);
    let rec = |decision: &str, at: &str| format!(r#"{{"schema":1,"canonical":2,"decision":"{decision}","by":"x","via":"cli","at":"{at}","requirements":{{"DEM-01":{{"digest":"{e}","level":"MUST","text":"t"}}}}}}"#);
    // the later decision has the earlier file name
    write(&d, ".spec17/reviews/a.json", &rec("reject", "2026-01-02T00:00:00Z"));
    write(&d, ".spec17/reviews/z.json", &rec("approve", "2026-01-01T00:00:00Z"));
    assert_eq!(state(&d, "DEM-01"), "rejected");
    write(&d, ".spec17/reviews/b.json", "{ not json");
    write(&d, ".spec17/reviews/c.json", &rec("approve", "2026-01-01T00:00:00Z").replace("\"schema\":1", "\"schema\":9"));
    write(&d, ".spec17/reviews/d.json", &rec("maybe", "2026-01-01T00:00:00Z"));
    write(&d, ".spec17/reviews/e.json", &rec("approve", "2026-01-03T00:00:00Z").replace("\"canonical\":2", "\"canonical\":3"));
    write(&d, ".spec17/reviews/readme.txt", "ignored");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.approval("DEM-01").unwrap().state, "rejected", "a digest of another recipe decides nothing");
    assert_eq!(a.approvals.notes.len(), 4, "{:?}", a.approvals.notes);
    assert!(a.approvals.notes.iter().any(|n| n == "not checked: e.json: unknown canonical 3"), "{:?}", a.approvals.notes);
    assert!(a.approvals.notes.iter().all(|n| n.starts_with("not checked: ")));
    assert!(a.report().text(&a, 12).contains("note: not checked: b.json: "));
}

#[doc = "[SCAN-46]"]
#[test]
fn without_records_every_output_is_as_before() {
    let d = approvals_repo("approve-none");
    let (text, json) = {
        let a = Analysis::load(Some(&d)).unwrap();
        (a.report().text(&a, 12), serde_json::to_string(&a.report()).unwrap())
    };
    fs::create_dir_all(d.join(".spec17/reviews")).unwrap(); // an empty folder is no record
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.report().text(&a, 12), text);
    assert!(!text.contains("approvals:") && !json.contains("approval"));
    let st = a.status(&StatusOpts { all: true, ..Default::default() }).unwrap();
    assert!(st.rows.iter().all(|r| r.approval.is_none()) && !st.text(&StatusOpts::default()).contains("[approval"));
    assert!(!serde_json::to_string(&a.trace("DEM-01").unwrap()).unwrap().contains("approval"));
    // `unapproved` still lists everything
    assert_eq!(a.status(&StatusOpts { approval: vec!["unapproved".into()], ..Default::default() }).unwrap().rows.len(), 2);
}

#[doc = "[SCAN-45]"]
#[test]
fn the_signoff_is_kept_and_named_in_the_trace() {
    let d = approvals_repo("signoff");
    let a = Analysis::load(Some(&d)).unwrap();
    let signoff = serde_json::json!({"method": "mcp", "client": {"name": "claude-test", "version": "9.1"}});
    a.review(&ids(&["DEM-01"]), false, "approve", &Gate { via: "mcp", signoff: signoff.clone(), sign: false }, "").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    let ap = a.approval("DEM-01").unwrap();
    assert_eq!((ap.state.as_str(), ap.via.as_str(), ap.signoff.clone()), ("approved", "mcp", signoff));
    assert_eq!(ap.how(), "via mcp (claude-test 9.1)");
    assert!(a.trace("DEM-01").unwrap().text(&a).contains("via mcp (claude-test 9.1)"));
    // a record without a sign-off falls back to the interface name
    a.review(&ids(&["DEM-02"]), false, "approve", &by("cli"), "").unwrap();
    assert_eq!(Analysis::load(Some(&d)).unwrap().approval("DEM-02").unwrap().how(), "via cli");
}

// ───────────────────────────── approval signatures ─────────────────────────────

/// A git repo with two specs, a throwaway ed25519 key and every git setting the signing and the check read (set here, never taken from the developer's global config). `None` without ssh-keygen.
fn signing_repo(name: &str) -> Option<(PathBuf, PathBuf)> {
    let (d, keys) = (approvals_repo(name), scratch(&format!("{name}-keys")));
    fs::create_dir_all(&keys).unwrap();
    let key = keys.join("k");
    let made = std::process::Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", "t", "-f"]).arg(&key).status().is_ok_and(|s| s.success());
    if !made { return None; }
    git_in(&d, &["init", "-q"]);
    for (k, v) in [("user.name", "Ada"), ("user.email", "ada@example.test"), ("user.signingkey", key.to_str().unwrap()), ("gpg.ssh.allowedSignersFile", keys.join("allowed").to_str().unwrap())] {
        git_in(&d, &["config", k, v]);
    }
    fs::write(keys.join("allowed"), format!("ada@example.test {}", fs::read_to_string(keys.join("k.pub")).unwrap())).unwrap();
    Some((d, keys))
}

fn signature(d: &Path, id: &str) -> String {
    Analysis::load(Some(d)).unwrap().approval(id).unwrap().signature
}

#[doc = "[SCAN-46, SCAN-48, SCAN-50, API-29]"]
#[test]
fn a_signature_is_verified_only_against_a_trusted_signers_file() {
    let Some((d, keys)) = signing_repo("sig") else { return };
    git_in(&d, &["add", "specs/01.md"]);
    git_in(&d, &["commit", "-qm", "base"]);
    write(&d, "specs/01.md", "- **DEM-01** MUST — first thing wrapped over two lines.\n- **DEM-02** SHOULD — revised.\n");
    let sign = Gate { via: "cli", signoff: Default::default(), sign: true };
    Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &by("mcp"), "").unwrap();
    assert_eq!(signature(&d, "DEM-01"), "unsigned");

    let w = Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-02"]), false, "approve", &sign, "").unwrap();
    assert!(w.signed && d.join(format!("{}.sig", w.file)).is_file());
    let a = Analysis::load(Some(&d)).unwrap();
    let ap = a.approval("DEM-02").unwrap();
    assert_eq!((ap.signature.as_str(), ap.signer.as_str()), ("verified", "ada@example.test"));
    let changes = a.changes(&spec17_core::ChangeOpts::default()).unwrap();
    let changed = changes.requirements.iter().find(|r| r.id == "DEM-02").unwrap();
    assert_eq!(changed.approval.as_deref(), Some("approved"));
    assert_eq!(changed.approval_details.as_ref().unwrap().signature, "verified");
    assert!(a.trace("DEM-02").unwrap().text(&a).contains("verified as ada@example.test"));
    let sum = a.report().approvals.unwrap();
    assert_eq!((sum.signatures["verified"], sum.signatures["unsigned"], sum.signatures["invalid"]), (1, 1, 0));
    assert!(a.report().approvals.unwrap().text().contains("signatures of approved: verified 1 | unverified 0 | unsigned 1 | invalid 0"));
    let list = |o: StatusOpts| a.status(&o).unwrap().rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(list(StatusOpts { signature: vec!["verified".into()], ..Default::default() }), ["DEM-02"]);
    assert_eq!(list(StatusOpts { verify: true, ..Default::default() }), ["DEM-01"], "an approved requirement without a verified signature fails verification");
    assert!(a.status(&StatusOpts { signature: vec!["bogus".into()], ..Default::default() }).is_err());
    // (SCAN-50) signed: the deciding record is signed, whatever the trust list says
    let signed = |d: &Path| { let a = Analysis::load(Some(d)).unwrap(); a.status(&StatusOpts { approval: vec!["signed".into()], ..Default::default() }).unwrap().rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>() };
    assert_eq!(signed(&d), ["DEM-02"]);

    // a signed comment verifies like any record, and does not take the deciding signature away
    let comment = Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-02"]), false, "comment", &sign, "signed question").unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.reviews("DEM-02").last().unwrap().signature.as_str(), a.approval("DEM-02").unwrap().signature.as_str()), ("verified", "verified"));

    let comment_path = d.join(comment.file);
    let original_comment = fs::read_to_string(&comment_path).unwrap();
    fs::write(&comment_path, original_comment.replace("signed question", "different question")).unwrap();
    let snapshot = Analysis::load(Some(&d)).unwrap();
    fs::write(&comment_path, original_comment).unwrap();
    let historical = snapshot.reviews("DEM-02").pop().unwrap();
    assert_eq!((historical.note.as_str(), historical.signature.as_str()), ("different question", "invalid"));

    // the record edited after signing
    let path = d.join(&w.file);
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, original.replace("\"note\": \"\"", "\"note\": \"x\"")).unwrap();
    assert_eq!((signature(&d, "DEM-02"), signed(&d).len()), ("invalid".into(), 0), "invalid is not signed");
    fs::write(&path, &original).unwrap();
    assert_eq!(signature(&d, "DEM-02"), "verified");

    // a signer the list does not name for that principal
    let list_file = keys.join("allowed");
    let ours = fs::read_to_string(&list_file).unwrap();
    fs::write(&list_file, ours.replace("ada@example.test", "bob@example.test")).unwrap();
    assert_eq!(signature(&d, "DEM-02"), "invalid");
    fs::write(&list_file, &ours).unwrap();

    // a list inside the repo is no trust anchor; none at all trusts nothing
    fs::copy(&list_file, d.join("allowed")).unwrap();
    git_in(&d, &["config", "gpg.ssh.allowedSignersFile", d.join("allowed").to_str().unwrap()]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.approval("DEM-02").unwrap().signature.as_str(), signed(&d)), ("unverified", vec!["DEM-02".to_string()]), "unverified counts as signed");
    assert!(a.approvals.notes.iter().any(|n| n.contains("inside the repo")), "{:?}", a.approvals.notes);
    git_in(&d, &["config", "gpg.ssh.allowedSignersFile", ""]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.approval("DEM-02").unwrap().signature, "unverified");
    assert!(a.approvals.notes.iter().any(|n| n.contains("is not set")), "{:?}", a.approvals.notes);
}

#[doc = "[API-29]"]
#[test]
fn a_signing_that_fails_leaves_no_record() {
    let Some((d, keys)) = signing_repo("sig-fail") else { return };
    let sign = Gate { via: "cli", signoff: Default::default(), sign: true };
    let files = || fs::read_dir(d.join(".spec17/reviews")).map_or(0, |r| r.count());
    git_in(&d, &["config", "user.signingkey", keys.join("missing").to_str().unwrap()]);
    assert!(Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &sign, "").unwrap_err().contains("not a key file"));
    fs::write(keys.join("bad"), "not a key\n").unwrap();
    git_in(&d, &["config", "user.signingkey", keys.join("bad").to_str().unwrap()]);
    assert!(Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &sign, "").unwrap_err().contains("nothing was recorded"));
    git_in(&d, &["config", "user.signingkey", keys.join("k").to_str().unwrap()]);
    git_in(&d, &["config", "user.email", ""]);
    assert!(Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &sign, "").unwrap_err().contains("user.email"));
    assert_eq!(files(), 0, "no record, no signature");
}

#[doc = "[SCAN-48]"]
#[test]
fn a_retired_key_still_verifies_what_it_signed_before() {
    let Some((d, keys)) = signing_repo("sig-retired") else { return };
    let sign = Gate { via: "cli", signoff: Default::default(), sign: true };
    Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-01"]), false, "approve", &sign, "").unwrap();
    let utc = || std::process::Command::new("date").args(["-u", "+%Y%m%d%H%M%SZ"]).output().unwrap().stdout;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let retired = String::from_utf8(utc()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    // the key stopped being valid after the review and before now: the review stays verified
    let key = fs::read_to_string(keys.join("k.pub")).unwrap();
    fs::write(keys.join("allowed"), format!("ada@example.test valid-before=\"{}\" {key}", retired.trim())).unwrap();
    assert_eq!(signature(&d, "DEM-01"), "verified");
    // a key that only became valid after the review does not vouch for it
    fs::write(keys.join("allowed"), format!("ada@example.test valid-after=\"{}\" {key}", retired.trim())).unwrap();
    assert_eq!(signature(&d, "DEM-01"), "invalid");
}

#[doc = "[SCAN-45, SCAN-46]"]
#[test]
fn a_removal_is_acknowledged_once_its_deletion_is_committed() {
    let d = approvals_repo("removed-committed");
    git_in(&d, &["init", "-q"]);
    git_in(&d, &["add", "."]);
    git_in(&d, &["commit", "-qm", "base"]);
    Analysis::load(Some(&d)).unwrap().review(&[], true, "approve", &by("cli"), "").unwrap();
    write(&d, "specs/01.md", "- **DEM-02** SHOULD — second thing.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.approval("DEM-01").unwrap().state.as_str(), a.report().approvals.unwrap().removed.len()), ("removed", 1), "deleted in the working tree only");
    git_in(&d, &["commit", "-qam", "drop DEM-01"]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.approval("DEM-01").is_none() && a.report().approvals.unwrap().removed.is_empty(), "the committed deletion is the acknowledgement");
    assert_eq!(a.trace("DEM-01").unwrap().reviews.len(), 1, "the history stays");
    assert!(a.review(&ids(&["DEM-01"]), false, "unapprove", &by("cli"), "").is_err(), "nothing left to withdraw");
}

#[doc = "[SCAN-47]"]
#[test]
fn a_record_from_the_future_stops_the_next_one() {
    let d = approvals_repo("future");
    let a = Analysis::load(Some(&d)).unwrap();
    let e = spec17_core::scan::digest(&a.s["DEM-01"]);
    write(&d, ".spec17/reviews/x.json", &format!(r#"{{"schema":1,"canonical":2,"decision":"approve","by":"x","via":"cli","at":"2999-01-01T00:00:00Z","requirements":{{"DEM-01":{{"digest":"{e}","level":"MUST","text":"t"}}}}}}"#));
    let err = Analysis::load(Some(&d)).unwrap().review(&ids(&["DEM-02"]), false, "approve", &by("cli"), "").unwrap_err();
    assert!(err.contains("x.json is dated 2999-01-01T00:00:00Z") && err.contains("Nothing was recorded"), "{err}");
    assert_eq!(fs::read_dir(d.join(".spec17/reviews")).unwrap().count(), 1);
}

/// A writable copy of `test-data/presets/<style>` with `sdd_style` set.
fn preset(name: &str, style: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        for e in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let dst = to.join(e.file_name());
            if e.path().is_dir() { copy(&e.path(), &dst) } else { fs::create_dir_all(to).unwrap(); fs::copy(e.path(), dst).unwrap(); }
        }
    }
    let d = scratch(name);
    copy(&data(&format!("presets/{style}")), &d);
    write(&d, "spec17.json", &format!(r#"{{"sdd_style":"{style}"}}"#));
    d
}

fn found(d: &Path) -> Vec<String> {
    let a = Analysis::load(Some(d)).unwrap();
    let mut v: Vec<String> = a.s.values().filter(|s| s.mark != "ref").map(|s| format!("{} {}", s.id, s.file)).collect();
    v.sort();
    v
}

#[doc = "[SCAN-52]"]
#[test]
fn sdd_style_takes_three_names_and_refuses_the_rest() {
    let d = scratch("style-config");
    for name in ["kiro", "speckit", "openspec"] {
        write(&d, "spec17.json", &format!(r#"{{"sdd_style":"{name}","default_level":"may","retired_prefixes":["OLD"]}}"#));
        let cfg = spec17_core::config::Config::load(&d).unwrap();
        assert_eq!((cfg.sdd_style.unwrap().name(), cfg.default_level.as_str(), cfg.retired_prefixes.len()), (name, "MAY", 1));
    }
    for json in [r#"{}"#, r#"{"sdd_style":null}"#] {
        write(&d, "spec17.json", json);
        assert!(spec17_core::config::Config::load(&d).unwrap().sdd_style.is_none());
    }
    for bad in [r#""Kiro""#, r#""spec-kit""#, "3", r#"["kiro"]"#] {
        write(&d, "spec17.json", &format!(r#"{{"sdd_style":{bad}}}"#));
        let err = spec17_core::config::Config::load(&d).unwrap_err();
        for part in ["sdd_style", "kiro", "speckit", "openspec"] {
            assert!(err.contains(part), "{bad}: {err}");
        }
        assert!(Analysis::load(Some(&d)).is_err());
    }
}

#[doc = "[SCAN-53, SCAN-54, SCAN-56]"]
#[test]
fn each_preset_reads_only_its_own_files_and_lines() {
    let req = ".kiro/specs/login/requirements.md";
    let d = preset("style-kiro", "kiro");
    assert_eq!(found(&d), [format!("REQ-001 {req}"), format!("REQ-002 {req}")]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.s["REQ-001"].level.as_str(), a.s["REQ-001"].line), ("SHALL", 5));
    assert!(a.s["REQ-001"].text.contains("Acceptance Criteria"), "{}", a.s["REQ-001"].text);
    assert_eq!(a.issues.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["Requirement 1"]);
    assert_eq!(a.s["ADR-0001"].mark, "ref");

    let (auth, billing) = ("specs/001-auth/spec.md", ".specify/specs/002-billing/spec.md");
    let d = preset("style-speckit", "speckit");
    assert_eq!(found(&d), [format!("FR-001 {auth}"), format!("FR-002 {auth}"), format!("FR-101 {billing}"), format!("NFR-001 {auth}")]);
    let a = Analysis::load(Some(&d)).unwrap();
    let mut issues: Vec<&str> = a.issues.iter().map(|i| i.id.as_str()).collect();
    issues.sort();
    assert_eq!(issues, ["FR-001", "GON-01", "SC-001"]); // repeated ID, missing link, no level
    assert_eq!(a.s["ADR-0001"].mark, "ref");
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","default_level":"SHOULD"}"#);
    assert_eq!(Analysis::load(Some(&d)).unwrap().s["SC-001"].level, "SHOULD");

    let (base, change) = ("openspec/specs/auth/spec.md", "openspec/changes/add-mfa/specs/auth/spec.md");
    let d = preset("style-openspec", "openspec");
    assert_eq!(found(&d), [format!("UIX-01 {change}"), format!("UIX-02 {change}")]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.p.retired(), ["UIX-03"]);
    assert_eq!(a.issues.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["Requirement: Session expiry"]);
    assert_eq!(a.p.spec_files().iter().filter(|f| f.ends_with("spec.md")).collect::<Vec<_>>(), [change, base]);
    write(&d, change, "");
    assert_eq!(Analysis::load(Some(&d)).unwrap().s["UIX-01"].text, "Sign in The system SHALL accept a password."); // the scenario is not part of it

    // one preset never takes another tool's files, and finding nothing is not a reason to look elsewhere
    write(&d, "spec17.json", r#"{"sdd_style":"kiro"}"#);
    write(&d, "specs/loose.md", "- **SPX-08** MUST — general bullet.\n");
    assert_eq!(found(&d), Vec::<String>::new());
    // without a style the same repo reads as before: look-alikes included
    write(&d, "spec17.json", "{}");
    assert!(found(&d).iter().any(|x| x.starts_with("SPX-08 ")) && found(&d).iter().any(|x| x.starts_with("ONO-01 ")), "{:?}", found(&d));
}

#[doc = "[SCAN-53]"]
#[test]
fn explicit_specs_override_the_presets_places_but_not_its_lines() {
    let d = preset("style-explicit", "speckit");
    write(&d, "reqs/a.md", "- **EXP-01** MUST — listed. [P2] [M]\n- **EXP-02** level from the default.\n\n### EXP-03 heading MUST not count\n");
    write(&d, "reqs/sub/b.md", "- **EXP-04** MUST — nested.\n");
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"reqs","default_level":"MAY"}"#);
    assert_eq!(found(&d), ["EXP-01 reqs/a.md", "EXP-02 reqs/a.md", "EXP-04 reqs/sub/b.md"]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!((a.s["EXP-01"].priority.as_deref(), a.s["EXP-01"].effort.as_deref(), a.s["EXP-02"].level.as_str()), (Some("P2"), Some("M"), "MAY"));
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"./reqs/sub/b.md"}"#);
    assert_eq!(found(&d), ["EXP-04 reqs/sub/b.md"]);
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"nope"}"#);
    assert_eq!(found(&d), Vec::<String>::new());
    // an ADR folder named by `specs` does define
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"docs/adr"}"#);
    assert_eq!(found(&d), ["SPX-07 docs/adr/0001-storage.md"]);
}

#[doc = "[SCAN-53]"]
#[test]
fn a_preset_repo_is_found_from_a_folder_below_it() {
    let d = preset("style-nested", "openspec");
    let here = std::env::current_dir().unwrap();
    // The nested config does not select a style, and `openspec/` has a `specs/` folder of its own.
    write(&d, "openspec/spec17.json", "{}");
    std::env::set_current_dir(d.join("openspec")).unwrap();
    let p = spec17_core::scan::Project::open(None);
    std::env::set_current_dir(here).unwrap();
    assert_eq!(p.unwrap().root, d.canonicalize().unwrap());
    assert_eq!(spec17_core::scan::Project::open(Some(&d.join("openspec"))).unwrap().root, d.join("openspec").canonicalize().unwrap());
}

#[doc = "[SCAN-53, API-08]"]
#[test]
fn polling_lists_the_same_spec_files_as_a_full_open() {
    for style in ["kiro", "speckit", "openspec"] {
        let d = preset(&format!("style-poll-{style}"), style);
        let open = |read| { let p = if read { spec17_core::scan::Project::open(Some(&d)) } else { spec17_core::scan::Project::open_unread(Some(&d)) }; p.unwrap().spec_files().to_vec() };
        assert_eq!(open(true), open(false), "{style}");
    }
}

#[cfg(unix)]
#[doc = "[SCAN-53, SCAN-10, SCAN-15]"]
#[test]
fn preset_places_stay_confined_and_ignored() {
    let d = scratch("style-confined");
    let out = scratch("style-confined-out");
    write(&d, "spec17.json", r#"{"sdd_style":"kiro"}"#);
    for f in ["in", "hidden", "also"] {
        write(&d, &format!(".kiro/specs/{f}/requirements.md"), &format!("### {}-01: MUST x\n", f.to_uppercase()));
    }
    write(&d, ".aiignore", ".kiro/specs/hidden/\n");
    write(&d, ".spec17ignore", ".kiro/specs/also/requirements.md\n");
    write(&out, "requirements.md", "### OUT-01: MUST x\n");
    std::os::unix::fs::symlink(&out, d.join(".kiro/specs/linked")).unwrap();
    fs::create_dir_all(d.join(".kiro/specs/file")).unwrap();
    std::os::unix::fs::symlink(out.join("requirements.md"), d.join(".kiro/specs/file/requirements.md")).unwrap();
    let ids = || Analysis::load(Some(&d)).unwrap().s.keys().cloned().collect::<Vec<_>>();
    assert_eq!(ids(), ["IN-01"]);
    // the whole starting folder linked out of the repo is not walked
    fs::rename(d.join(".kiro"), out.join("kiro")).unwrap();
    std::os::unix::fs::symlink(out.join("kiro"), d.join(".kiro")).unwrap();
    assert!(ids().is_empty(), "{:?}", ids());
}

#[doc = "[SCAN-55]"]
#[test]
fn preset_changes_follow_the_same_places_in_history() {
    use spec17_core::ChangeOpts;
    let d = scratch("style-changes");
    let spec = |f: &str| format!("openspec/specs/{f}/spec.md");
    let body = |id: &str, t: &str| format!("### Requirement: {id} name\nThe system SHALL {t}.\n");
    write(&d, "spec17.json", r#"{"sdd_style":"openspec"}"#);
    write(&d, &spec("edit"), &body("CHG-01", "a"));
    write(&d, &spec("gone"), &body("CHG-02", "b"));
    write(&d, &spec("out"), &format!("{}{}", "Background prose.\n".repeat(10), body("CHG-03", "c")));
    write(&d, &spec("keep"), &body("CHG-04", "d"));
    write(&d, &spec("pure"), &body("CHG-12", "pure rename"));
    let filler = "Background prose that keeps the rename recognisable.\n".repeat(6);
    write(&d, "docs/in.md", &format!("{filler}\n{}\n{}", body("CHG-05", "e"), body("CHG-09", "i"))); // CHG-09 is dropped on the way in
    write(&d, "docs/unrelated.md", &body("CHG-06", "f"));
    write(&d, &spec(".draft"), &body("CHG-10", "hidden"));
    write(&d, &spec("build"), &body("CHG-11", "skipped"));
    write(&d, "openspec/changes/x/specs/a/spec.md", &body("CHG-07", "g"));
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    write(&d, &spec("edit"), &body("CHG-01", "a, edited"));
    fs::remove_dir_all(d.join("openspec/specs/gone")).unwrap(); // the final file of its folder
    fs::remove_dir_all(d.join("openspec/changes")).unwrap(); // the last active change
    fs::remove_file(d.join("docs/unrelated.md")).unwrap();
    git(&["mv", &spec("out"), "docs/out.md"]); // out of the preset
    git(&["mv", &spec("pure"), "docs/pure.md"]);
    write(&d, "docs/out.md", &format!("{}{}", "Background prose.\n".repeat(10), body("CHG-03", "c, edited")));
    git(&["add", "docs/out.md"]);
    fs::remove_file(d.join(spec(".draft"))).unwrap();
    fs::remove_file(d.join(spec("build"))).unwrap();
    fs::create_dir_all(d.join("openspec/specs/kept")).unwrap();
    git(&["mv", &spec("keep"), &spec("kept")]); // within it
    fs::create_dir_all(d.join("openspec/specs/in")).unwrap();
    git(&["mv", "docs/in.md", &spec("in")]); // into it
    write(&d, &spec("in"), &format!("{filler}\n{}", body("CHG-05", "e, edited")));
    git(&["add", &spec("in")]);
    write(&d, &spec("new"), &body("CHG-08", "h")); // untracked
    let summary = |o: &ChangeOpts| {
        let c = Analysis::load(Some(&d)).unwrap().changes(o).unwrap();
        c.requirements.iter().map(|r| format!("{} {}{}", r.id, r.notes[0].action, if r.deleted { " deleted" } else { "" })).collect::<Vec<_>>()
    };
    let expected = ["CHG-01 edited", "CHG-02 removed deleted", "CHG-03 removed deleted", "CHG-05 added", "CHG-07 removed deleted", "CHG-08 added", "CHG-12 removed deleted"];
    assert_eq!(summary(&ChangeOpts::default()), expected);
    let c = Analysis::load(Some(&d)).unwrap().changes(&ChangeOpts::default()).unwrap();
    let side = |id: &str| { let r = c.requirements.iter().find(|r| r.id == id).unwrap(); (r.before.is_some(), r.after.is_some()) };
    assert_eq!((side("CHG-01"), side("CHG-03"), side("CHG-05")), ((true, true), (true, false), (false, true)));
    assert!(c.files.iter().any(|f| f.path == "docs/out.md" && f.kind == "spec"));
    assert!(c.files.iter().all(|f| f.path != "docs/unrelated.md"), "{:?}", c.files);
    let diff = Analysis::load(Some(&d)).unwrap().file_diff(&spec("in"), &ChangeOpts::default()).unwrap();
    let hunks: Vec<_> = diff.hunks.iter().flat_map(|h| &h.requirements).map(|r| (r.id.as_str(), r.action.as_str())).collect();
    assert_eq!(hunks, [("CHG-05", "added")]);
    let diff = Analysis::load(Some(&d)).unwrap().file_diff("docs/out.md", &ChangeOpts::default()).unwrap();
    let hunks: Vec<_> = diff.hunks.iter().flat_map(|h| &h.requirements).map(|r| (r.id.as_str(), r.action.as_str())).collect();
    assert_eq!(hunks, [("CHG-03", "removed")]);
    let diff = Analysis::load(Some(&d)).unwrap().file_diff("docs/pure.md", &ChangeOpts::default()).unwrap();
    assert_eq!(diff.hunks.len(), 1);
    assert_eq!(diff.hunks[0].header, "rename to docs/pure.md");
    assert_eq!((diff.hunks[0].requirements[0].id.as_str(), diff.hunks[0].requirements[0].action.as_str()), ("CHG-12", "removed"));
    git(&["add", "-A"]);
    assert_eq!(summary(&ChangeOpts { staged: true, ..Default::default() }), expected);
    git(&["commit", "-qm", "work"]);
    assert_eq!(summary(&ChangeOpts { commit: "HEAD".into(), ..Default::default() }), expected);
    assert_eq!(summary(&ChangeOpts { reference: "HEAD^".into(), ..Default::default() }), expected);
}


#[doc = "[SCAN-53, SCAN-55]"]
#[test]
fn preset_diff_respects_explicit_paths_and_requirement_levels() {
    use spec17_core::ChangeOpts;
    let d = scratch("preset-diff-explicit");
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"./reqs/a.md"}"#);
    write(&d, "reqs/a.md", "- **EXP-01** MUST do x.\n- **EXP-02** level-less.\n- **EXP-03** MUST do z.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    write(&d, "reqs/a.md", "- **EXP-01** MUST do y.\n- **EXP-03** level-less now.\n- **EXP-04** level-less.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().map(String::as_str).collect::<Vec<_>>(), ["EXP-01"]);
    let changes = a.changes(&ChangeOpts::default()).unwrap();
    assert_eq!(changes.requirements.iter().map(|r| (r.id.as_str(), r.notes[0].action.as_str())).collect::<Vec<_>>(), [("EXP-01", "edited"), ("EXP-03", "removed")]);
    let diff = a.file_diff("reqs/a.md", &ChangeOpts::default()).unwrap();
    let mut notes: Vec<_> = diff.hunks.iter().flat_map(|h| &h.requirements).map(|r| (r.id.as_str(), r.action.as_str())).collect();
    notes.sort();
    assert_eq!(notes, [("EXP-01", "edited"), ("EXP-03", "removed")]);
}


#[doc = "[SCAN-54]"]
#[test]
fn kiro_subsections_respect_valid_ids_and_levels() {
    let d = scratch("kiro-subsections");
    write(&d, "spec17.json", r#"{"sdd_style":"kiro"}"#);
    write(&d, ".kiro/specs/auth/requirements.md", "### REQ-01: Encoding\n#### UTF-8 compatibility\nThe system SHALL accept Unicode.\n\n### MUST-01: Sign in\n#### Acceptance Criteria\nThe system SHALL accept a password.\n\n### REQ-02: Sign out\nThe system MUST sign out.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().map(String::as_str).collect::<Vec<_>>(), ["REQ-01", "MUST-01", "REQ-02"]);
    assert_eq!(a.s["MUST-01"].level, "SHALL");
    assert!(a.s["REQ-01"].text.contains("accept Unicode"));
}

#[doc = "[SCAN-55]"]
#[test]
fn preset_diff_detects_loss_of_acceptance_from_insertions() {
    let d = scratch("preset-diff-insert");
    let file = "openspec/specs/auth/spec.md";
    write(&d, "spec17.json", r#"{"sdd_style":"openspec"}"#);
    write(&d, file, "### Requirement: REQ-01 Sign in\nThe system SHALL accept a password.\n\n### Requirement: REQ-02 Sign out\nThe system SHALL sign out.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]); git(&["add", "."]); git(&["commit", "-qm", "base"]);
    write(&d, file, "### Requirement: REQ-01 Sign in\n### Context\nThe system SHALL accept a password.\n\n### Requirement: REQ-02 Sign out\nThe system SHALL sign out.\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().map(String::as_str).collect::<Vec<_>>(), ["REQ-02"]);
    let c = a.changes(&Default::default()).unwrap();
    assert_eq!(c.requirements.iter().map(|r| (r.id.as_str(), r.notes[0].action.as_str())).collect::<Vec<_>>(), [("REQ-01", "removed")]);
    let diff = a.file_diff(file, &Default::default()).unwrap();
    assert_eq!(diff.hunks.iter().flat_map(|h| &h.requirements).map(|r| (r.id.as_str(), r.action.as_str())).collect::<Vec<_>>(), [("REQ-01", "removed")]);
}

#[doc = "[SCAN-53, SCAN-55]"]
#[test]
fn preset_directory_override_only_recognizes_markdown_descendants() {
    let d = scratch("preset-directory-file-types");
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"reqs"}"#);
    write(&d, "reqs/a.txt", "- **EXP-01** MUST x.\n");
    write(&d, "outside.txt", "- **EXP-02** MUST y.\n");
    write(&d, "reqs/a.md", "- **EXP-03** MUST z.\n");
    let git = |a: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).current_dir(&d).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]); git(&["add", "."]); git(&["commit", "-qm", "base"]);
    git(&["mv", "reqs/a.txt", "a.txt"]); git(&["mv", "outside.txt", "reqs/b.txt"]);
    let a = Analysis::load(Some(&d)).unwrap();
    assert_eq!(a.s.keys().map(String::as_str).collect::<Vec<_>>(), ["EXP-03"]);
    assert!(a.changes(&Default::default()).unwrap().requirements.is_empty());
    write(&d, "spec17.json", r#"{"sdd_style":"speckit","specs":"a.txt"}"#);
    assert_eq!(Analysis::load(Some(&d)).unwrap().s.keys().map(String::as_str).collect::<Vec<_>>(), ["EXP-01"]);
    git(&["add", "."]); git(&["commit", "-qm", "file override"]);
    fs::remove_file(d.join("a.txt")).unwrap();
    let c = Analysis::load(Some(&d)).unwrap().changes(&Default::default()).unwrap();
    assert_eq!(c.requirements.iter().map(|r| (r.id.as_str(), r.notes[0].action.as_str())).collect::<Vec<_>>(), [("EXP-01", "removed")]);
}

#[doc = "[SCAN-57]"]
#[test]
fn a_target_without_a_harness_is_one_test() {
    let d = scratch("no-harness");
    write(&d, "spec17.json", r#"{"tests":["crate/tests"],"ext":["rs"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    let body = "/*\n/* nested */\nfn main() {}\n*/\nconst TEXT: &[u8] = br#\"\"\nfn main() {}\n\"#;\n#[ignore]\nfn helper() {\n    assert!(true);\n}\nfn main() {\n    // [DEM\x2D01]\n    helper();\n}\n";
    for (file, path) in [
        ("crate/tests/ext.rs", ""),
        ("crate/tests/ext/main.rs", ""),
        ("crate/tests/custom.rs", "path = \"tests/./custom.rs\"\n"),
    ] {
        write(&d, "crate/Cargo.toml", &format!("[[test]]\nname = \"ext\"\nharness = false\n{path}"));
        write(&d, file, body);
        let a = Analysis::load(Some(&d)).unwrap();
        let report = a.report();
        assert!(report.invalid_tests["comment-only"].is_empty(), "{file}");
        assert!(report.invalid_tests["no-assert"].is_empty(), "{file}");
        assert!(report.invalid_tests["disabled"].is_empty(), "{file}");
        let cases = &a.tests_view().modules[0].files[0].tests;
        assert_eq!(cases.len(), 1);
        assert_eq!((cases[0].name.as_str(), cases[0].line), ("main", 12));
        assert_eq!(cases[0].ids, ["DEM-01"]);
        fs::remove_file(d.join(file)).unwrap();
    }

    // A comment or string that looks like main cannot make the file a test.
    write(&d, "crate/Cargo.toml", "[[test]]\nname = \"ext\"\nharness = false\n");
    write(&d, "crate/tests/ext.rs", "/*\nfn main() {}\n*/\nconst TEXT: &str = \"\nfn main() {}\n\";\n// [DEM\x2D01]\n");
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.tests_view().modules.is_empty());
    assert_eq!(a.report().invalid_tests["comment-only"].len(), 1);

    // Nor can one in a macro's input, whatever its delimiter.
    for (open, close) in [("(", ");"), ("[", "];"), ("{", "}")] {
        write(&d, "crate/tests/ext.rs", &format!("make! {open}\nfn main() {{}}\n{close}\n// [DEM\x2D01]\n"));
        assert!(Analysis::load(Some(&d)).unwrap().tests_view().modules.is_empty(), "{open}");
        write(&d, "crate/tests/ext.rs", &format!("make! {open} '(', \"[\" {close}\n#[allow(unused)]\nfn main() {{\n    // [DEM\x2D01]\n}}\n"));
        assert_eq!(Analysis::load(Some(&d)).unwrap().tests_view().modules[0].files[0].tests[0].line, 3, "{open}");
    }

    write(&d, "crate/tests/ext.rs", body);
    write(&d, "crate/Cargo.toml", "[[test]]\nname = \"ext\"\n");
    assert_eq!(Analysis::load(Some(&d)).unwrap().report().invalid_tests["comment-only"].len(), 1);
}

#[doc = "[SCAN-57]"]
#[test]
fn the_manifests_that_decide_a_test_are_listed_unless_ignored() {
    let d = scratch("manifests");
    write(&d, "spec17.json", r#"{"tests":["a/tests","b/tests"],"ext":["rs"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    for f in ["Cargo.toml", "a/Cargo.toml", "b/Cargo.toml", "c/Cargo.toml", "a/tests/one.rs", "a/tests/two.rs", "b/tests/one.rs"] {
        write(&d, f, "");
    }
    write(&d, ".spec17ignore", "b/Cargo.toml\n");
    let listed = spec17_core::scan::Project::open(Some(&d)).unwrap().cargo_manifests();
    assert_eq!(listed.iter().map(String::as_str).collect::<Vec<_>>(), ["a/Cargo.toml"]);
}

#[cfg(unix)]
#[doc = "[SCAN-57]"]
#[test]
fn a_manifest_symlink_cannot_enable_a_test_from_outside_the_repo() {
    let d = scratch("no-harness-symlink");
    let outside = scratch("no-harness-outside");
    write(&d, "spec17.json", r#"{"tests":["tests"],"ext":["rs"]}"#);
    write(&d, "SPEC.md", "- DEM-01 MUST — a.\n");
    write(&d, "tests/ext.rs", "// [DEM\x2D01]\nfn main() { assert!(true); }\n");
    write(&outside, "Cargo.toml", "[[test]]\nname = \"ext\"\nharness = false\n");
    std::os::unix::fs::symlink(outside.join("Cargo.toml"), d.join("Cargo.toml")).unwrap();
    let a = Analysis::load(Some(&d)).unwrap();
    assert!(a.p.cargo_manifests().is_empty());
    assert!(a.tests_view().modules.is_empty());
    assert_eq!(a.report().invalid_tests["comment-only"].len(), 1);
}
