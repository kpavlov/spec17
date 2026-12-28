//! `spec17 install` / `uninstall`: the skills ship inside the binary and are written to `<base>/skills/<name>/SKILL.md`.
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

const NAME: &str = "spec17";
const STDIO_NAME: &str = "spec17-stdio";
const STDIO_FLAGS: [&str; 3] = ["--stdio-mcp", "--no-http-mcp", "--no-ui"];
const CODEGRAPH: &str = "codegraph";
/// Every file of the skill, by its path inside the skill folder; `SKILL.md` first (SETUP-12).
pub const FILES: [(&str, &str); 4] = [
    ("SKILL.md", include_str!("../../skills/spec17/SKILL.md")),
    ("references/tools.md", include_str!("../../skills/spec17/references/tools.md")),
    ("references/conflicts.md", include_str!("../../skills/spec17/references/conflicts.md")),
    ("references/config.md", include_str!("../../skills/spec17/references/config.md")),
];
/// The second skill: writing and changing requirements (API-30).
pub const REQUIREMENTS_FILES: [(&str, &str); 2] = [
    ("SKILL.md", include_str!("../../skills/spec17-requirements/SKILL.md")),
    ("references/writing.md", include_str!("../../skills/spec17-requirements/references/writing.md")),
];

/// An embedded skill: its folder name and every file, by path inside the folder.
pub struct Skill {
    pub name: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

// (SETUP-17)
pub const SKILLS: [Skill; 2] = [Skill { name: NAME, files: &FILES }, Skill { name: "spec17-requirements", files: &REQUIREMENTS_FILES }];
/// Written beside the skill on disk only, never listed in `FILES` (so never served as a skill resource): ignores the whole folder, itself included, so the installed copy stays out of git (SETUP-15).
const GITIGNORE: (&str, &str) = (".gitignore", "*\n");

/// `<repo>/.agents/skills` or `~/.agents/skills`.
pub fn skills_dir(root: Option<&Path>, global: bool) -> Result<PathBuf, String> {
    if global {
        return Ok(home()?.join(".agents/skills"));
    }
    let base = repo_root(root)?;
    Ok(base.join(".agents/skills"))
}

/// Writes every skill; the `SKILL.md` path of each.
pub fn install(dir: &Path) -> Result<Vec<PathBuf>, String> {
    SKILLS.iter().map(|s| {
        let d = dir.join(s.name);
        for &(path, text) in s.files.iter().chain([&GITIGNORE]) {
            let f = d.join(path);
            let parent = f.parent().unwrap_or(&d);
            if std::fs::read(&f).is_ok_and(|b| b == text.as_bytes()) {
                continue; // unchanged: no write, so a no-op install works in a folder you cannot write
            }
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            std::fs::write(&f, text).map_err(|e| format!("{}: {e}", f.display()))?;
        }
        Ok(d.join("SKILL.md"))
    }).collect()
}

/// Removes only the files we wrote, and the folders that leaves empty: anything else the user put there stays.
/// The `SKILL.md` path of each skill that had a file to remove.
pub fn uninstall(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut gone = vec![];
    for s in &SKILLS {
        let d = dir.join(s.name);
        let mut removed = false;
        for &(path, _) in s.files.iter().chain([&GITIGNORE]) {
            let p = d.join(path);
            match std::fs::remove_file(&p) {
                Ok(()) => removed = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", p.display())),
            }
        }
        if removed {
            let _ = std::fs::remove_dir(d.join("references")); // these fail (and are kept) when they still hold other files
            let _ = std::fs::remove_dir(&d);
            gone.push(d.join("SKILL.md"));
        }
    }
    Ok(gone)
}

pub enum McpChange {
    Created,
    Added,
    Updated,
    Unchanged,
    Removed,
    Absent,
}

fn read_config(f: &Path) -> Result<Option<Map<String, Value>>, String> {
    match std::fs::read_to_string(f) {
        Ok(t) if t.trim().is_empty() => Ok(Some(Map::new())),
        Ok(t) => match serde_json::from_str::<Value>(&t) {
            Ok(Value::Object(m)) => Ok(Some(m)),
            Ok(_) => Err(format!("{}: not a JSON object, left untouched", f.display())),
            Err(e) => Err(format!("{}: {e}; left untouched", f.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", f.display())),
    }
}

fn write_config(f: &Path, m: Map<String, Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&Value::Object(m)).map_err(|e| e.to_string())? + "\n";
    replace_file(f, &text).map_err(|e| format!("{}: {e}", f.display()))
}

// (SETUP-16)
/// Writes beside the file and renames over it, so a failed write leaves the old one. A symlink and the permissions are kept; a
/// dangling symlink is an error, not something to replace.
fn replace_file(f: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let target = resolve(f)?;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(".{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let tmp = PathBuf::from(tmp);
    // exclusive: an existing file or symlink there is neither followed nor, on failure, removed
    let mut t = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let mut write = || {
        if let Ok(m) = std::fs::metadata(&target) {
            // before the content, which may hold tokens; group first, since a chown can clear mode bits
            #[cfg(unix)]
            keep_group(&m, &t)?;
            t.set_permissions(m.permissions())?;
            copy_acl(&target, &t)?;
        }
        t.write_all(text.as_bytes())?;
        t.sync_all()?;
        std::fs::rename(&tmp, &target)
    };
    write().inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })
}

#[cfg(unix)]
fn keep_group(m: &std::fs::Metadata, t: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    // only when it differs: macOS already gives a new file the folder's group, and a needless chown may be refused
    if t.metadata()?.gid() != m.gid() {
        std::os::unix::fs::fchown(t, None, Some(m.gid()))?;
    }
    Ok(())
}

/// Gives the replacement the access ACL of `from` (none if it has none), as the in-place write used to keep it.
#[cfg(target_os = "macos")]
fn copy_acl(from: &Path, t: &std::fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let src = std::fs::File::open(from)?;
    // SAFETY: both descriptors stay open for the call; a null state is allowed
    if unsafe { libc::fcopyfile(src.as_raw_fd(), t.as_raw_fd(), std::ptr::null_mut(), libc::COPYFILE_ACL) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn copy_acl(from: &Path, t: &std::fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    const ACL: &std::ffi::CStr = c"system.posix_acl_access";
    let none = |e: &std::io::Error| matches!(e.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP));
    let src = std::fs::File::open(from)?;
    // SAFETY: the descriptors stay open, the name is NUL-terminated, and each buffer is as long as the size passed
    let size = unsafe { libc::fgetxattr(src.as_raw_fd(), ACL.as_ptr(), std::ptr::null_mut(), 0) };
    if size < 0 {
        let e = std::io::Error::last_os_error();
        if !none(&e) {
            return Err(e);
        }
        // no ACL there: drop one a default ACL of the folder gave the new file
        if unsafe { libc::fremovexattr(t.as_raw_fd(), ACL.as_ptr()) } < 0 {
            let e = std::io::Error::last_os_error();
            if !none(&e) {
                return Err(e);
            }
        }
        return Ok(());
    }
    let mut buf = vec![0u8; size as usize];
    let n = unsafe { libc::fgetxattr(src.as_raw_fd(), ACL.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    if n < 0 || unsafe { libc::fsetxattr(t.as_raw_fd(), ACL.as_ptr(), buf.as_ptr().cast(), n as usize, 0) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

// shortcut: no ACL copy outside macOS and Linux; add one if spec17 is used on a BSD with ACLs
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn copy_acl(_: &Path, _: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

/// Runs `edit` (read, merge, write of `f`) while holding `<f>.lock`, created exclusively, so two installs cannot lose each other's entry.
// shortcut: a process killed mid-edit leaves the lock behind; after 5 s the error names it, and deleting it is the fix.
fn locked<T>(f: &Path, edit: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    // `f` is the resolved target, so two paths through symlinks to one file share the lock
    let mut lock = f.as_os_str().to_owned();
    lock.push(".lock");
    let lock = PathBuf::from(lock);
    for _ in 0..100 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => {
                let r = edit();
                let _ = std::fs::remove_file(&lock);
                return r;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(format!("{}: {e}", lock.display())),
        }
    }
    Err(format!("{}: still locked after 5 s; remove it if no install is running", lock.display()))
}

// (SETUP-01, SETUP-02)
/// Adds `mcpServers.spec17` to `<base>/.mcp.json`, creating the file if needed. Other servers and keys are kept as they are.
pub fn add_mcp(base: &Path, port: u16) -> Result<(PathBuf, McpChange), String> {
    add_server(base, NAME, json!({"type": "http", "url": format!("http://127.0.0.1:{port}/mcp")}), true)
}

// (SETUP-13)
fn add_stdio_mcp(base: &Path, global: bool) -> Result<(PathBuf, McpChange), String> {
    let command = std::env::current_exe().map_err(|e| format!("Locate the spec17 executable: {e}"))?;
    let mut args = STDIO_FLAGS.map(Value::from).to_vec();
    if !global {
        args.extend([json!("--root"), serde_json::to_value(base).map_err(|e| e.to_string())?]);
    }
    let command = serde_json::to_value(&command).map_err(|e| e.to_string())?;
    add_server(base, STDIO_NAME, json!({"type": "stdio", "command": command, "args": args}), true)
}

/// Adds the `codegraph` entry (SETUP-10), as `codegraph install --print-config claude` prints it. One that is already there is the user's: never replaced.
pub fn add_codegraph(base: &Path) -> Result<(PathBuf, McpChange), String> {
    add_server(base, CODEGRAPH, json!({"type": "stdio", "command": "codegraph", "args": ["serve", "--mcp"], "alwaysLoad": true}), false)
}

fn add_server(base: &Path, name: &str, entry: Value, replace: bool) -> Result<(PathBuf, McpChange), String> {
    let f = base.join(".mcp.json");
    let target = resolve(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    // a no-op takes no lock, so it works in a folder this user cannot write; a change rereads under the lock
    if read_config(&target)?.and_then(|m| m.get("mcpServers")?.get(name).cloned()).is_some_and(|v| v == entry || !replace) {
        return Ok((f, McpChange::Unchanged));
    }
    locked(&target, || add_server_locked(&target, name, entry, replace)).map(|(_, change)| (f, change))
}

/// The file `f` stands for, resolved once before anything is read: a symlink to nothing is refused, not followed and recreated.
fn resolve(f: &Path) -> std::io::Result<PathBuf> {
    use std::io::ErrorKind::NotFound;
    // Inspect the file first: another install may create it between filesystem calls.
    match f.symlink_metadata() {
        Ok(m) if m.is_symlink() => f.canonicalize().map_err(|e| {
            if e.kind() == NotFound { std::io::Error::other("a symlink to nothing, left untouched") } else { e }
        }),
        Ok(_) => f.canonicalize(),
        Err(e) if e.kind() == NotFound => {
            let parent = f.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            match parent.canonicalize() {
                Ok(p) => Ok(p.join(f.file_name().unwrap())),
                Err(e) if e.kind() == NotFound => Ok(f.to_path_buf()),
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    }
}

fn add_server_locked(f: &Path, name: &str, entry: Value, replace: bool) -> Result<(PathBuf, McpChange), String> {
    let existing = read_config(f)?;
    let created = existing.is_none();
    let mut m = existing.unwrap_or_default();
    let servers = m.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or_else(|| format!("{}: mcpServers is not an object, left untouched", f.display()))?;
    let change = match servers.get(name) {
        Some(v) if *v == entry || !replace => McpChange::Unchanged,
        Some(_) => McpChange::Updated,
        None if created => McpChange::Created,
        None => McpChange::Added,
    };
    if !matches!(change, McpChange::Unchanged) {
        servers.insert(name.into(), entry);
        write_config(f, m)?;
    }
    Ok((f.to_path_buf(), change))
}

// (SETUP-03)
/// Removes `mcpServers.spec17` and keeps the config file even if there are no servers left.
pub fn remove_mcp(base: &Path) -> Result<(PathBuf, McpChange), String> {
    remove_server(base, NAME)
}

/// Removes the `codegraph` entry (SETUP-10), whatever it holds: the user asked. The rest follows `remove_mcp`.
pub fn remove_codegraph(base: &Path) -> Result<(PathBuf, McpChange), String> {
    remove_server(base, CODEGRAPH)
}

fn remove_server(base: &Path, name: &str) -> Result<(PathBuf, McpChange), String> {
    let f = base.join(".mcp.json");
    let target = resolve(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    if !read_config(&target)?.is_some_and(|m| m.get("mcpServers").and_then(|s| s.get(name)).is_some()) {
        return Ok((f, McpChange::Absent)); // nothing to remove: no lock, as in `add_server`
    }
    let change = locked(&target, || {
        let Some(mut m) = read_config(&target)? else { return Ok(McpChange::Absent) };
        let Some(Value::Object(servers)) = m.get_mut("mcpServers") else { return Ok(McpChange::Absent) };
        if servers.remove(name).is_none() {
            return Ok(McpChange::Absent);
        }
        write_config(&target, m)?;
        Ok(McpChange::Removed)
    })?;
    Ok((f, change))
}

/// The repo root for project installs (`--root`, else the nearest ancestor with specs or a git work tree; else the cwd).
pub fn repo_root(root: Option<&Path>) -> Result<PathBuf, String> {
    spec17_core::scan::Project::open(root).map(|p| p.root).or_else(|_| root.map(Path::to_path_buf).map_or_else(|| std::env::current_dir().map_err(|e| e.to_string()), Ok))
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).ok_or_else(|| "HOME is not set".into())
}

#[derive(Clone, Copy, PartialEq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SkillState {
    Current,
    Outdated,
    Missing,
}

/// `Ok`: an http entry for this port; `Other`: a spec17 entry that points elsewhere; `Outdated`: a stdio launcher in a repo's
/// `.mcp.json` that does not name that repo as its root, so it serves whatever folder the client starts it in. For the `codegraph` entry only `Ok` and `Missing` apply.
#[derive(Clone, Copy, PartialEq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum McpState {
    Ok,
    Other,
    Outdated,
    Missing,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ProjectInstall {
    pub root: PathBuf,
    pub skill: SkillState,
    pub skill_path: PathBuf,
    pub mcp: McpState,
    pub mcp_stdio: McpState,
    pub mcp_details: McpDetails,
    pub mcp_path: PathBuf,
    /// Whether `.mcp.json` has a `codegraph` server (SETUP-10).
    pub codegraph_mcp: McpState,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct GlobalInstall {
    pub skill: SkillState,
    pub skill_path: PathBuf,
    pub mcp: McpState,
    pub mcp_file: McpState,
    pub mcp_stdio: McpState,
    pub mcp_details: McpDetails,
    pub mcp_path: PathBuf,
    pub codegraph_mcp: McpState,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct InstallStatus {
    pub project: ProjectInstall,
    pub global: GlobalInstall,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct McpDetails {
    http_url: Option<String>,
    stdio: Option<StdioLaunch>,
}

#[derive(Serialize, serde::Deserialize, schemars::JsonSchema)]
struct StdioLaunch {
    command: String,
    args: Vec<String>,
}

/// Missing when no skill is there, current when every file of every skill is, else outdated (SETUP-17).
fn skill_state(dir: &Path) -> SkillState {
    if !SKILLS.iter().any(|s| dir.join(s.name).join("SKILL.md").exists()) {
        return SkillState::Missing;
    }
    let current = SKILLS.iter().all(|s| s.files.iter().chain([&GITIGNORE]).all(|(path, text)| std::fs::read_to_string(dir.join(s.name).join(path)).is_ok_and(|t| t == *text)));
    if current { SkillState::Current } else { SkillState::Outdated }
}

fn mcp_state(entry: Option<&Value>, port: u16) -> McpState {
    server_state(entry, |e| e["url"] == format!("http://127.0.0.1:{port}/mcp"))
}

// (SETUP-19)
/// `root`: the repo a project entry must name; none for the global one. A custom command that is no spec17 launcher is left as it is.
fn stdio_state(entry: Option<&Value>, root: Option<&Path>) -> McpState {
    let state = server_state(entry, |e| e["type"] == "stdio" && e["command"].as_str().is_some_and(|s| !s.is_empty()));
    let args: Vec<&str> = entry.and_then(|e| e["args"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect();
    let bound = |root: &Path| args.windows(2).any(|a| a[0] == "--root" && Path::new(a[1]) == root) || args.iter().any(|a| a.strip_prefix("--root=").is_some_and(|r| Path::new(r) == root));
    if state == McpState::Ok && args.contains(&"--stdio-mcp") && root.is_some_and(|r| !bound(r)) { McpState::Outdated } else { state }
}

fn server_state(entry: Option<&Value>, matches: impl FnOnce(&Value) -> bool) -> McpState {
    match entry {
        None => McpState::Missing,
        Some(e) if matches(e) => McpState::Ok,
        Some(_) => McpState::Other,
    }
}

fn configured_servers(config: &Path) -> Map<String, Value> {
    match read_config(config).ok().flatten().and_then(|mut m| m.remove("mcpServers")) {
        Some(Value::Object(servers)) => servers,
        _ => Map::new(),
    }
}

// (SETUP-14)
fn mcp_details(servers: &Map<String, Value>, root: Option<&Path>) -> McpDetails {
    let http_url = servers.get(NAME).and_then(|entry| entry["url"].as_str()).filter(|url| {
        url.strip_prefix("http://127.0.0.1:").and_then(|s| s.strip_suffix("/mcp")).is_some_and(|port| port.parse::<u16>().is_ok())
    }).map(str::to_owned);
    let stdio = servers.get(STDIO_NAME).filter(|entry| entry["type"] == "stdio")
        .and_then(|entry| serde::Deserialize::deserialize(entry).ok()).filter(|launch: &StdioLaunch| {
            let mut args = launch.args.iter().map(String::as_str);
            if launch.command.is_empty() || !args.by_ref().take(STDIO_FLAGS.len()).eq(STDIO_FLAGS) {
                return false;
            }
            match root {
                Some(root) => args.next() == Some("--root") && args.next().map(Path::new) == Some(root) && args.next().is_none(),
                None => args.next().is_none(),
            }
        });
    McpDetails { http_url, stdio }
}

// (SETUP-04, SETUP-12) Read the user-scope entry in ~/.claude.json separately from ~/.mcp.json.
pub fn status(root: Option<&Path>, port: u16) -> Result<InstallStatus, String> {
    let base = repo_root(root)?;
    let home = home()?;
    let pdir = base.join(".agents/skills");
    let gdir = home.join(".agents/skills");
    let (pmcp, gmcp, claude) = (base.join(".mcp.json"), home.join(".mcp.json"), home.join(".claude.json"));
    let (project, global, user) = (configured_servers(&pmcp), configured_servers(&gmcp), configured_servers(&claude));
    Ok(InstallStatus {
        project: ProjectInstall {
            skill: skill_state(&pdir), skill_path: pdir.join(NAME).join("SKILL.md"),
            mcp: mcp_state(project.get(NAME), port), mcp_stdio: stdio_state(project.get(STDIO_NAME), Some(&base)),
            mcp_details: mcp_details(&project, Some(&base)),
            codegraph_mcp: server_state(project.get(CODEGRAPH), |_| true), mcp_path: pmcp, root: base,
        },
        global: GlobalInstall {
            skill: skill_state(&gdir), skill_path: gdir.join(NAME).join("SKILL.md"),
            mcp: mcp_state(user.get(NAME), port), mcp_file: mcp_state(global.get(NAME), port),
            mcp_stdio: stdio_state(global.get(STDIO_NAME), None), mcp_details: mcp_details(&global, None),
            mcp_path: gmcp, codegraph_mcp: server_state(user.get(CODEGRAPH), |_| true),
        },
    })
}

/// One line per thing a person should do after `status`; empty when the agent can already use spec17 here.
pub fn suggestions(st: &InstallStatus) -> Vec<String> {
    use {McpState as M, SkillState as S};
    let (p, g) = (&st.project, &st.global);
    let mut out = vec![];
    if p.skill == S::Outdated || (p.skill == S::Missing && g.skill == S::Outdated) {
        out.push("installed skill is out of date: run `spec17 install`".to_string());
    }
    // a launcher without this root still works for a client started in the repo: Settings offers the update, nothing nags
    if p.mcp_stdio != M::Outdated && ![p.mcp, p.mcp_stdio, g.mcp, g.mcp_file, g.mcp_stdio].contains(&M::Ok) {
        out.push(if p.mcp == M::Other { "the spec17 entry in .mcp.json differs from this server: `spec17 install --port N` updates it" } else { "MCP entry missing: `spec17 install`" }.to_string());
    }
    out
}

/// `install` (`add`) or `uninstall` with `server=codegraph` (SETUP-10): only the CodeGraph entry of the repo's `.mcp.json`; the skill and the spec17 entry are left alone.
pub fn apply_codegraph(root: Option<&Path>, add: bool) -> Result<Vec<String>, String> {
    let base = repo_root(root)?;
    let (f, change) = if add { add_codegraph(&base)? } else { remove_codegraph(&base)? };
    let what = match change {
        McpChange::Created => "created with codegraph",
        McpChange::Added => "added codegraph",
        McpChange::Removed => "removed codegraph",
        McpChange::Absent => "no codegraph entry",
        _ => "codegraph already set, kept as it is",
    };
    Ok(vec![format!("mcp    {} ({what})", f.display())])
}

#[derive(Clone, Copy, PartialEq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallPart {
    Skill,
    Mcp,
}

#[derive(Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum McpTransport {
    #[default]
    Http,
    Stdio,
}

/// Install (`port` = Some) or uninstall; returns one line per change, as the CLI prints them.
// (SETUP-12, SETUP-13)
pub fn apply(root: Option<&Path>, global: bool, port: Option<u16>, only: Option<InstallPart>, transport: McpTransport) -> Result<Vec<String>, String> {
    use McpChange::*;
    let mut out = vec![];
    if only != Some(InstallPart::Mcp) {
        let dir = skills_dir(root, global)?;
        match port {
            Some(_) => out.extend(install(&dir)?.iter().map(|f| format!("skill  {}", f.display()))),
            None => {
                let gone = uninstall(&dir)?;
                out.extend(gone.iter().map(|f| format!("skill  removed {}", f.display())));
                if gone.is_empty() { out.push(format!("skill  not installed in {}", dir.display())); }
            }
        }
    }
    if only == Some(InstallPart::Skill) {
        return Ok(out);
    }
    if global && only.is_none() && port.is_none() {
        out.push("mcp    use `spec17 uninstall --global --only mcp` to remove the HTTP entry from ~/.mcp.json".into());
        return Ok(out);
    }
    let base = if global { home()? } else { repo_root(root)? };
    let (entry, (f, change)) = match (transport, port) {
        (McpTransport::Http, Some(p)) => (NAME, add_mcp(&base, p)?),
        (McpTransport::Http, None) => (NAME, remove_mcp(&base)?),
        (McpTransport::Stdio, Some(_)) => (STDIO_NAME, add_stdio_mcp(&base, global)?),
        (McpTransport::Stdio, None) => (STDIO_NAME, remove_server(&base, STDIO_NAME)?),
    };
    let what = match change {
        Created => "created with",
        Added => "added",
        Updated => "updated",
        Unchanged => "already set",
        Removed => "removed",
        Absent => "no entry for",
    };
    out.push(format!("mcp    {} ({what} {entry})", f.display()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[doc = "[API-17]"]
    #[test]
    fn the_skill_lists_every_tool() {
        let (_, tools) = FILES.iter().find(|(p, _)| *p == "references/tools.md").unwrap();
        for t in crate::ops::tools().iter() {
            assert!(tools.contains(&format!("| `{}` |", t.name)), "skills/spec17/references/tools.md does not list the `{}` tool", t.name);
        }
        for s in &SKILLS {
            for (path, _) in &s.files[1..] {
                assert!(s.files[0].1.contains(&format!("]({path})")), "{}/SKILL.md does not link to {path}", s.name);
            }
        }
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("spec17-skill-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[doc = "[SETUP-01, SETUP-17]"]
    #[test]
    fn embedded_skill_is_the_spec17_skill() {
        assert!(FILES[0].1.starts_with("---\nname: spec17\n"));
        assert!(REQUIREMENTS_FILES[0].1.starts_with("---\nname: spec17-requirements\n"));
        assert!(!FILES[0].1.contains("python3") && !FILES[0].1.contains(".py"), "no Python left in the skill");
    }

    #[doc = "[SETUP-01, SETUP-03, SETUP-17]"]
    #[test]
    fn install_is_idempotent_and_uninstall_keeps_foreign_files() {
        let dir = tmp("a").join(".agents/skills");
        let fs = install(&dir).unwrap();
        let f = fs[0].clone();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), FILES[0].1);
        assert_eq!(std::fs::read_to_string(&fs[1]).unwrap(), REQUIREMENTS_FILES[0].1);
        assert!(dir.join("spec17-requirements/references/writing.md").is_file() && dir.join("spec17-requirements/.gitignore").is_file());
        install(&dir).unwrap();
        let tools = dir.join("spec17/references/tools.md");
        assert_eq!(std::fs::read_to_string(&tools).unwrap(), FILES[1].1);
        std::fs::remove_file(&f).unwrap(); // Retry after the entrypoint was already removed.
        std::fs::write(dir.join("spec17/notes.txt"), "mine").unwrap();
        assert_eq!(uninstall(&dir).unwrap(), fs);
        assert!(!f.exists() && !tools.exists() && !dir.join("spec17/references").exists() && dir.join("spec17/notes.txt").exists());
        assert!(!dir.join("spec17-requirements").exists(), "the second skill's folder is left empty and removed");
        assert!(uninstall(&dir).unwrap().is_empty());
    }

    #[doc = "[SETUP-15]"]
    #[test]
    fn install_adds_a_gitignore_that_is_not_a_skill_file() {
        let dir = tmp("gitignore-a");
        install(&dir).unwrap();
        let ignore = dir.join("spec17/.gitignore");
        assert_eq!(std::fs::read_to_string(&ignore).unwrap(), "*\n");
        assert_eq!(std::fs::read_to_string(dir.join("spec17-requirements/.gitignore")).unwrap(), "*\n");
        assert!(!FILES.iter().any(|(p, _)| *p == ".gitignore"), "the .gitignore must not be served as a skill file");
        std::fs::remove_file(&ignore).unwrap();
        let repo = tmp("gitignore-b");
        std::fs::create_dir_all(repo.join("specs")).unwrap();
        apply(Some(&repo), false, Some(7411), Some(InstallPart::Skill), McpTransport::Http).unwrap();
        std::fs::remove_file(repo.join(".agents/skills/spec17/.gitignore")).unwrap();
        assert!(status(Some(&repo), 7411).unwrap().project.skill == SkillState::Outdated, "an install without the .gitignore is outdated");
    }

    #[doc = "[SETUP-03]"]
    #[test]
    fn uninstall_removes_the_empty_folder() {
        let dir = tmp("b");
        install(&dir).unwrap();
        uninstall(&dir).unwrap();
        assert!(!dir.join("spec17").exists() && !dir.join("spec17-requirements").exists());
    }

    #[doc = "[SETUP-01]"]
    #[test]
    fn mcp_config_is_merged_never_clobbered() {
        let d = tmp("m");
        let (f, c) = add_mcp(&d, 7411).unwrap();
        assert!(matches!(c, McpChange::Created));
        // another server and an unrelated key, in this order
        std::fs::write(&f, r#"{"zeta": 1, "mcpServers": {"codegraph": {"type": "stdio", "command": "codegraph"}}}"#).unwrap();
        assert!(matches!(add_mcp(&d, 7411).unwrap().1, McpChange::Added));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["codegraph"]["command"], "codegraph");
        assert_eq!(v["mcpServers"]["spec17"]["url"], "http://127.0.0.1:7411/mcp");
        assert_eq!(v.as_object().unwrap().keys().next().unwrap(), "zeta", "key order kept");
        assert!(matches!(add_mcp(&d, 7411).unwrap().1, McpChange::Unchanged));
        assert!(matches!(add_mcp(&d, 7500).unwrap().1, McpChange::Updated));
        assert!(matches!(remove_mcp(&d).unwrap().1, McpChange::Removed));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert!(v["mcpServers"].get("spec17").is_none() && v["mcpServers"]["codegraph"].is_object() && v["zeta"] == 1);
        assert!(matches!(remove_mcp(&d).unwrap().1, McpChange::Absent));
    }

    #[doc = "[SETUP-02, SETUP-03]"]
    #[test]
    fn uninstall_keeps_an_empty_config_and_leaves_bad_json_untouched() {
        let d = tmp("n");
        let f = d.join(".mcp.json");
        std::fs::write(&f, "{}").unwrap();
        let (f, _) = add_mcp(&d, 7411).unwrap();
        assert!(matches!(remove_mcp(&d).unwrap().1, McpChange::Removed));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v, json!({"mcpServers": {}}));
        std::fs::write(&f, "{ not json").unwrap();
        assert!(add_mcp(&d, 7411).is_err() && remove_mcp(&d).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "{ not json");
    }

    #[doc = "[SETUP-01, SETUP-03]"]
    #[test]
    fn status_and_suggestions_follow_install() {
        let repo = tmp("s");
        std::fs::create_dir_all(repo.join("specs")).unwrap();
        let st = status(Some(&repo), 7411).unwrap();
        assert!(st.project.skill == SkillState::Missing && st.project.mcp == McpState::Missing);
        assert!(!suggestions(&st).is_empty() || [st.global.mcp, st.global.mcp_file, st.global.mcp_stdio].contains(&McpState::Ok)); // a real global config may already have an entry
        apply(Some(&repo), false, Some(7411), None, McpTransport::Http).unwrap();
        let st = status(Some(&repo), 7411).unwrap();
        assert!(st.project.skill == SkillState::Current && st.project.mcp == McpState::Ok);
        assert!(suggestions(&st).is_empty(), "{:?}", suggestions(&st));
        assert!(status(Some(&repo), 7500).unwrap().project.mcp == McpState::Other);
        std::fs::write(repo.join(".agents/skills/spec17/SKILL.md"), "old").unwrap();
        assert!(status(Some(&repo), 7411).unwrap().project.skill == SkillState::Outdated);
        apply(Some(&repo), false, None, None, McpTransport::Http).unwrap();
        assert!(status(Some(&repo), 7411).unwrap().project.skill == SkillState::Missing);
    }

    #[doc = "[SETUP-14]"]
    #[test]
    fn reports_connection_details_from_installed_entries() {
        let dir = tmp("connection details");
        for global in [false, true] {
            let root = (!global).then_some(dir.as_path());
            let (path, _) = add_mcp(&dir, 7423).unwrap();
            add_stdio_mcp(&dir, global).unwrap();
            let servers = configured_servers(&path);
            let details = mcp_details(&servers, root);
            assert_eq!(details.http_url.as_deref(), Some("http://127.0.0.1:7423/mcp"));
            let stdio = details.stdio.unwrap();
            assert_eq!(Path::new(&stdio.command), std::env::current_exe().unwrap());
            assert_eq!(stdio.args, servers[STDIO_NAME]["args"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect::<Vec<_>>());
        }
        let custom = json!({
            "spec17": {"url": "http://127.0.0.1:7423/mcp?token=secret"},
            "spec17-stdio": {"type":"stdio", "command":"spec17", "args":["--token", "secret"], "env":{"TOKEN":"secret"}},
        });
        let details = mcp_details(custom.as_object().unwrap(), None);
        assert!(details.http_url.is_none() && details.stdio.is_none());
        let missing = mcp_details(&Map::new(), None);
        assert!(missing.http_url.is_none() && missing.stdio.is_none());
    }

    #[doc = "[SETUP-19]"]
    #[test]
    fn a_launcher_that_does_not_name_the_repo_is_outdated_until_installed() {
        let repo = tmp("unbound launcher").canonicalize().unwrap();
        std::fs::create_dir_all(repo.join("specs")).unwrap();
        let state = |args: Value| {
            let v = json!({"mcpServers": {"spec17-stdio": {"type": "stdio", "command": "spec17", "args": args}}});
            std::fs::write(repo.join(".mcp.json"), v.to_string()).unwrap();
            status(Some(&repo), 7411).unwrap().project.mcp_stdio
        };
        let here = repo.to_str().unwrap();
        assert!(state(json!(["--stdio-mcp", "--root", here])) == McpState::Ok);
        assert!(state(json!(["--stdio-mcp", format!("--root={here}")])) == McpState::Ok);
        assert!(state(json!(["my-wrapper.js"])) == McpState::Ok); // custom: not ours to judge
        assert!(state(json!(["--stdio-mcp", "--root", "/elsewhere"])) == McpState::Outdated);
        assert!(state(json!(STDIO_FLAGS)) == McpState::Outdated);
        assert!(suggestions(&status(Some(&repo), 7411).unwrap()).is_empty());
        assert!(stdio_state(Some(&json!({"type": "stdio", "command": "spec17", "args": STDIO_FLAGS})), None) == McpState::Ok); // global
        apply(Some(&repo), false, Some(7411), Some(InstallPart::Mcp), McpTransport::Stdio).unwrap();
        let st = status(Some(&repo), 7411).unwrap().project;
        assert!(st.mcp_stdio == McpState::Ok && st.mcp_details.stdio.is_some());
    }

    #[doc = "[SETUP-01]"]
    #[test]
    fn project_dir_is_the_explicit_root() {
        let root = tmp("c");
        std::fs::create_dir_all(root.join("specs")).unwrap();
        assert_eq!(skills_dir(Some(&root), false).unwrap(), root.canonicalize().unwrap().join(".agents/skills"));
        // no specs folder yet (SCAN-28): still installs where asked
        let bare = tmp("d");
        assert_eq!(skills_dir(Some(&bare), false).unwrap(), bare.canonicalize().unwrap().join(".agents/skills"));
    }

    #[doc = "[SETUP-10]"]
    #[test]
    fn the_codegraph_entry_is_added_beside_the_others_and_never_replaced() {
        let d = tmp("g");
        let f = d.join(".mcp.json");
        let (_, c) = add_codegraph(&d).unwrap();
        assert!(matches!(c, McpChange::Created));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["codegraph"], json!({"type": "stdio", "command": "codegraph", "args": ["serve", "--mcp"], "alwaysLoad": true}));
        assert!(status(Some(&d), 7411).unwrap().project.codegraph_mcp == McpState::Ok);
        // a customised entry and other servers stay as they are
        std::fs::write(&f, r#"{"mcpServers": {"codegraph": {"command": "mine", "env": {"A": "1"}}, "other": {"command": "x"}}}"#).unwrap();
        assert!(matches!(add_codegraph(&d).unwrap().1, McpChange::Unchanged));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!((v["mcpServers"]["codegraph"]["command"].as_str(), v["mcpServers"]["other"]["command"].as_str()), (Some("mine"), Some("x")));
        // the spec17 entry is added by its own install, and does not touch codegraph
        add_mcp(&d, 7411).unwrap();
        assert!(status(Some(&d), 7411).unwrap().project.mcp == McpState::Ok);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["codegraph"]["command"], "mine");
        // invalid JSON is left alone (SETUP-02)
        std::fs::write(&f, "{ nope").unwrap();
        assert!(add_codegraph(&d).is_err() && std::fs::read_to_string(&f).unwrap() == "{ nope");
        assert!(status(Some(&d), 7411).unwrap().project.codegraph_mcp == McpState::Missing);
        assert!(remove_codegraph(&d).is_err() && std::fs::read_to_string(&f).unwrap() == "{ nope");
    }

    #[doc = "[SETUP-10]"]
    #[test]
    fn the_codegraph_entry_is_removed_alone_customised_or_not() {
        let d = tmp("h");
        let f = d.join(".mcp.json");
        assert!(matches!(remove_codegraph(&d).unwrap().1, McpChange::Absent)); // no file, nothing to do
        std::fs::write(&f, r#"{"mcpServers": {"codegraph": {"command": "mine", "env": {"A": "1"}}, "spec17": {"type": "http", "url": "http://127.0.0.1:7411/mcp"}, "other": {"command": "x"}}, "keep": 1}"#).unwrap();
        assert!(matches!(remove_codegraph(&d).unwrap().1, McpChange::Removed));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert!(v["mcpServers"].get("codegraph").is_none() && v["mcpServers"]["other"]["command"] == "x" && v["keep"] == 1);
        assert!(status(Some(&d), 7411).unwrap().project.mcp == McpState::Ok && status(Some(&d), 7411).unwrap().project.codegraph_mcp == McpState::Missing);
        assert!(matches!(remove_codegraph(&d).unwrap().1, McpChange::Absent)); // twice is fine
        // Keep the config file when its last server is removed (SETUP-03).
        std::fs::remove_file(&f).unwrap();
        add_codegraph(&d).unwrap();
        assert!(matches!(remove_codegraph(&d).unwrap().1, McpChange::Removed));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v, json!({"mcpServers": {}}));
    }

    #[cfg(unix)]
    #[doc = "[SETUP-16]"]
    #[test]
    fn config_rewrite_keeps_symlink_and_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let d = tmp("atomic");
        let real = d.join("real.json");
        std::fs::write(&real, "{}").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real, d.join(".mcp.json")).unwrap();
        add_mcp(&d, 7411).unwrap();
        assert!(d.join(".mcp.json").symlink_metadata().unwrap().is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains("spec17"));
        assert_eq!(real.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "no temporary file left");
    }

    #[doc = "[SETUP-16]"]
    #[cfg(unix)]
    #[test]
    fn a_no_op_needs_no_writable_folder() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("readonly");
        add_mcp(&d, 1234).unwrap();
        install(&d).unwrap();
        let paths: Vec<String> = ["", "spec17", "spec17/references"].map(String::from).into_iter().chain(FILES.iter().chain([&GITIGNORE]).map(|(p, _)| format!("spec17/{p}"))).chain(["spec17-requirements", "spec17-requirements/references"].map(String::from)).chain(REQUIREMENTS_FILES.iter().chain([&GITIGNORE]).map(|(p, _)| format!("spec17-requirements/{p}"))).collect();
        let ro = |mode| paths.iter().for_each(|p| std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(mode)).unwrap());
        ro(0o555);
        let (same, absent, skill) = (add_mcp(&d, 1234), remove_codegraph(&d), install(&d));
        ro(0o755);
        assert!(matches!(same.unwrap().1, McpChange::Unchanged) && matches!(absent.unwrap().1, McpChange::Absent));
        skill.unwrap();
    }

    #[doc = "[SETUP-16]"]
    #[cfg(target_os = "macos")]
    #[test]
    fn config_rewrite_keeps_the_acl() {
        let d = tmp("acl");
        let f = d.join(".mcp.json");
        std::fs::write(&f, "{}").unwrap();
        let acl = || String::from_utf8(std::process::Command::new("ls").arg("-le").arg(&f).output().unwrap().stdout).unwrap();
        assert!(std::process::Command::new("chmod").args(["+a", "everyone allow readattr"]).arg(&f).status().unwrap().success());
        add_mcp(&d, 1234).unwrap();
        assert!(acl().contains("everyone allow readattr"), "{}", acl());
    }

    #[doc = "[SETUP-16]"]
    #[cfg(unix)]
    #[test]
    fn config_rewrite_keeps_the_group() {
        use std::os::unix::fs::MetadataExt;
        let ids = String::from_utf8(std::process::Command::new("id").arg("-G").output().unwrap().stdout).unwrap();
        let d = tmp("group");
        let f = d.join(".mcp.json");
        std::fs::write(&f, "{}").unwrap();
        let Some(other) = ids.split_whitespace().filter_map(|g| g.parse::<u32>().ok()).find(|g| *g != f.metadata().unwrap().gid()) else { return }; // one group only: nothing to check
        std::os::unix::fs::chown(&f, None, Some(other)).unwrap();
        add_mcp(&d, 1234).unwrap();
        assert_eq!(f.metadata().unwrap().gid(), other);
    }

    #[doc = "[SETUP-16]"]
    #[test]
    fn concurrent_installs_keep_every_entry() {
        let d = tmp("race");
        for _ in 0..20 {
            let start = std::sync::Barrier::new(8);
            std::thread::scope(|s| {
                for i in 0..8 {
                    let (d, start) = (&d, &start);
                    s.spawn(move || {
                        start.wait();
                        if i % 2 == 0 { add_mcp(d, 1234).unwrap() } else { add_codegraph(d).unwrap() }
                    });
                }
            });
            let f = d.join(".mcp.json");
            let m = read_config(&f).unwrap().unwrap();
            assert!(m["mcpServers"].get(NAME).is_some() && m["mcpServers"].get(CODEGRAPH).is_some(), "{m:?}");
            assert!(std::fs::read_dir(&d).unwrap().all(|e| e.unwrap().file_name() == ".mcp.json"), "no lock or temp file stays");
            std::fs::remove_file(f).unwrap();
        }
    }

    #[doc = "[SETUP-16]"]
    #[cfg(unix)]
    #[test]
    fn installs_through_two_symlinks_to_one_file_keep_every_entry() {
        let d = tmp("shared");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(d.join("shared.json"), "{}").unwrap();
        for p in [&a, &b] {
            std::os::unix::fs::symlink(d.join("shared.json"), p.join(".mcp.json")).unwrap();
        }
        for _ in 0..20 {
            std::thread::scope(|s| {
                s.spawn(|| add_mcp(&a, 1234).unwrap());
                s.spawn(|| add_codegraph(&b).unwrap());
            });
            let m = read_config(&d.join("shared.json")).unwrap().unwrap();
            assert!(m["mcpServers"].get(NAME).is_some() && m["mcpServers"].get(CODEGRAPH).is_some(), "{m:?}");
            std::fs::write(d.join("shared.json"), "{}").unwrap();
        }
    }

    #[doc = "[SETUP-16]"]
    #[cfg(unix)]
    #[test]
    fn a_dangling_mcp_json_symlink_is_not_replaced() {
        let d = tmp("dangling");
        std::os::unix::fs::symlink(d.join("missing.json"), d.join(".mcp.json")).unwrap();
        assert!(add_mcp(&d, 1234).is_err());
        assert!(std::fs::symlink_metadata(d.join(".mcp.json")).unwrap().file_type().is_symlink());
        assert!(!d.join("missing.json").exists());
    }
}
