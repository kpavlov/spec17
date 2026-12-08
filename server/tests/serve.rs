use serde_json::{Value, json};
use std::{path::Path, process::{Command, Stdio}, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[cfg(unix)]
#[doc = "[API-29]"]
#[tokio::test]
async fn a_pending_signature_does_not_publish_a_review() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let root = std::env::temp_dir().join(format!("spec17-pending-signature-{}", std::process::id()));
    fs::create_dir_all(root.join("specs")).unwrap();
    fs::write(root.join("specs/01.md"), "- **DEM\x2D01** MUST — first.\n").unwrap();
    let key = root.join("key");
    fs::write(&key, "").unwrap();
    for args in [&["init", "-q"][..], &["config", "user.email", "test@example.test"], &["config", "user.signingkey", key.to_str().unwrap()]] {
        assert!(Command::new("git").current_dir(&root).args(args).status().unwrap().success());
    }

    let signer = root.join("ssh-keygen");
    fs::write(&signer, "#!/bin/sh\nprintf 'signing\\n' >&2\nread proceed\nexit 1\n").unwrap();
    fs::set_permissions(&signer, fs::Permissions::from_mode(0o700)).unwrap();
    let mut paths = vec![root.clone()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_spec17"))
        .env("PATH", std::env::join_paths(paths).unwrap())
        .arg("--root").arg(&root).args(["approve", "DEM\x2D01", "--sign"])
        .stdin(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
    let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
    let marker = tokio::time::timeout(Duration::from_secs(5), stderr.next_line()).await.unwrap().unwrap();
    assert_eq!(marker.as_deref(), Some("signing"));
    let reviews = root.join(".spec17/reviews");
    assert!(!fs::read_dir(&reviews).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|ext| ext == "json")));
    drop(child.stdin.take());
    assert!(!tokio::time::timeout(Duration::from_secs(5), child.wait()).await.unwrap().unwrap().success());
    assert_eq!(fs::read_dir(reviews).unwrap().count(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[doc = "[API-22]"]
#[doc = "[API-23]"]
#[tokio::test]
async fn independent_stdio_sessions_use_the_same_tools_and_exit_on_eof() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/test-data/nospecs");
    let session = |serve: bool| {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_spec17"));
        command.arg("--root").arg(&root);
        if serve {
            command.arg("serve");
        }
        command.args(["--stdio-mcp", "--no-http-mcp", "--no-ui"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        async move {
            let mut child = command.spawn().unwrap();
            let mut stdin = child.stdin.take().unwrap();
            let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
            let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1"}
            }});
            stdin.write_all(format!("{init}\n").as_bytes()).await.unwrap();
            let response: Value = serde_json::from_str(&stdout.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(response["result"]["protocolVersion"], "2025-03-26");
            let notification = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
            let report = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"report","arguments":{}}});
            stdin.write_all(format!("{notification}\n{report}\n").as_bytes()).await.unwrap();
            let response: Value = serde_json::from_str(&stdout.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(response["id"], 2);
            assert!(response["result"]["structuredContent"].is_object(), "{response}");
            drop(stdin);
            assert!(stdout.next_line().await.unwrap().is_none());
            let output = child.wait_with_output().await.unwrap();
            let diagnostics = String::from_utf8(output.stderr).unwrap();
            assert!(output.status.success(), "{diagnostics}");
            assert!(diagnostics.is_empty(), "{diagnostics}");
        }
    };
    tokio::time::timeout(Duration::from_secs(10), async { tokio::join!(session(false), session(true)); }).await.unwrap();
}

#[doc = "[API-09]"]
#[doc = "[API-22]"]
#[doc = "[API-24]"]
#[tokio::test]
async fn stdio_answers_2026_07_28_without_initialize() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/test-data/nospecs");
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_spec17")).arg("--root").arg(&root)
        .args(["--stdio-mcp", "--no-http-mcp", "--no-ui"]).stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
    let meta = json!({"io.modelcontextprotocol/protocolVersion":"2026-07-28", "io.modelcontextprotocol/clientInfo":{"name":"test","version":"1"}, "io.modelcontextprotocol/clientCapabilities":{}});
    let mut ask = async |method: &str, mut params: Value| -> Value {
        params["_meta"] = meta.clone();
        let request = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        stdin.write_all(format!("{request}\n").as_bytes()).await.unwrap();
        let line = tokio::time::timeout(Duration::from_secs(10), stdout.next_line()).await.unwrap().unwrap().unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    };
    let discover = ask("server/discover", json!({})).await;
    assert!(discover["supportedVersions"].as_array().unwrap().contains(&json!("2026-07-28")), "{discover}");
    assert_eq!(discover["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "spec17", "{discover}");
    let report = ask("tools/call", json!({"name":"report","arguments":{}})).await;
    assert_eq!(report["resultType"], "complete", "{report}");
    assert!(report["structuredContent"].is_object(), "{report}");
    let json: Value = serde_json::from_str(report["content"][1]["text"].as_str().unwrap()).unwrap();
    assert_eq!(json, report["structuredContent"]);
    for result in [&report, &ask("tools/list", json!({})).await, &ask("resources/read", json!({"uri":"spec17://report"})).await] {
        assert_eq!(result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "spec17", "{result}");
    }
}

#[doc = "[SETUP-13]"]
#[test]
fn cli_install_defaults_to_http_in_both_scopes() {
    let home = std::env::temp_dir().join(format!("spec17-install-home-{}", std::process::id()));
    let root = home.join("repo");
    std::fs::create_dir_all(root.join("specs")).unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_spec17")).env("HOME", &home)
            .arg("--root").arg(&root).arg("install").args(args).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    };
    run(&["--port", "7421"]);
    run(&["--global", "--port", "7422"]);
    for (scope, port) in [(&root, 7421), (&home, 7422)] {
        let config: Value = serde_json::from_slice(&std::fs::read(scope.join(".mcp.json")).unwrap()).unwrap();
        assert_eq!(config["mcpServers"]["spec17"], json!({"type":"http", "url":format!("http://127.0.0.1:{port}/mcp")}));
        assert!(scope.join(".agents/skills/spec17/SKILL.md").is_file());
    }
    std::fs::remove_dir_all(home).unwrap();
}

#[doc = "[API-23]"]
#[test]
fn stdio_failure_is_silent() {
    let missing = std::env::temp_dir().join(format!("spec17-no-repo-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_spec17")).arg("--root").arg(&missing).args(["--stdio-mcp", "--no-http-mcp", "--no-ui"]).stdin(Stdio::null()).output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
}
#[test]
#[doc = "[API-26]"]
fn redirected_output_preserves_escape_sequences_in_file_contents() {
    use std::{fs, process::Command};

    let root = std::env::temp_dir().join(format!("spec17-output-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("specs")).unwrap();
    let spec = root.join("specs/a.md");
    fs::write(&spec, "- **ABC-01** MUST — first.\n").unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(&root).output().unwrap().status.success());
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "first"]);
    let content = "a\x1b[31mred\x1b[0m word";
    fs::write(&spec, format!("- **ABC-01** MUST — {content}.\n")).unwrap();
    for no_color in [false, true] {
        for args in [&["diff"][..], &["diff", "specs/a.md"], &["status", "--all"]] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_spec17"));
            command.arg("--root").arg(&root).args(args).env_remove("NO_COLOR").env_remove("CLICOLOR_FORCE");
            if no_color { command.env("NO_COLOR", "1"); }
            let output = command.output().unwrap();
            assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
            assert!(String::from_utf8_lossy(&output.stdout).contains(content), "{args:?}: {:?}", output.stdout);
        }
    }
    fs::remove_dir_all(root).unwrap();
}
