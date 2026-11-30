//! Extensions that bring their own page. Each is a folder in <Cue's folder>/extensions/<name>/
//! with a manifest.json and its HTML, served at cueext://localhost/<name>/… and shown in a sandboxed
//! frame. The page talks to Cue only through messages to the window, which checks the manifest's
//! capabilities. The one thing an extension can have Cue do outside its page is read git (git.read).
//! Cue's own Files tab (ui/diff.js) reads git through the same read-only operations (diff_git).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use crate::safe_git;
use tauri::http::{Request, Response};

/// What an extension page may load and do: its own files and Cue's helper, nothing from the network.
const PAGE_CSP: &str = "default-src 'none'; script-src cueext://localhost; style-src cueext://localhost 'unsafe-inline'; img-src cueext://localhost data:; font-src cueext://localhost; connect-src 'none'; form-action 'none'";
const SDK_JS: &str = include_str!("../../ui/ext-sdk/cue.js");
const SDK_CSS: &str = include_str!("../../ui/ext-sdk/cue.css");

/// Where extension `name` lives: its folder in your extensions folder.
fn dir_of(name: &str) -> Option<PathBuf> {
    if !valid_name(name) {
        return None;
    }
    let dir = root().join(name);
    dir.join("manifest.json").is_file().then_some(dir)
}

/// Changes whenever any of the extension's files does (their names, sizes and times): its page reloads then.
fn stamp(dir: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut todo = vec![dir.to_path_buf()];
    let mut seen = 0;
    while let Some(d) = todo.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if e.file_name().to_string_lossy().starts_with('.') || seen > 2000 {
                continue;
            }
            seen += 1;
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                todo.push(e.path());
            } else {
                e.path().strip_prefix(dir).ok().hash(&mut h);
                md.len().hash(&mut h);
                md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|t| t.as_millis()).hash(&mut h);
            }
        }
    }
    format!("{:x}", h.finish())
}

pub fn root() -> PathBuf {
    crate::server::cue_dir().join("extensions")
}

fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn manifest(name: &str) -> Option<Value> {
    if !valid_name(name) {
        return None;
    }
    let text = std::fs::read_to_string(dir_of(name)?.join("manifest.json")).ok()?;
    let mut m: Value = serde_json::from_str(&text).ok()?;
    m["name"] = json!(name);
    if m["entry"].as_str().is_none() {
        m["entry"] = json!("index.html");
    }
    Some(m)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// What you approved for `name`, kept in Cue's own settings (never in the extension's folder, so an
/// extension can't approve itself): {"on": bool, "capabilities": [...]}.
fn approval(name: &str) -> Value {
    crate::config::load()["extensions"][name].clone()
}

/// The manifest with where it stands: `on` (you switched it on), what it asks for that you haven't
/// approved yet (`pending_*`: an update that asks for more), and `enabled` (on, and nothing pending).
fn with_status(mut m: Value) -> Value {
    let name = m["name"].as_str().unwrap_or("").to_string();
    let a = approval(&name);
    let on = a["on"].as_bool().unwrap_or(false);
    let (caps, progs) = (strings(&a["capabilities"]), strings(&a["programs"]));
    let pending_caps: Vec<String> = strings(&m["capabilities"]).into_iter().filter(|c| !caps.contains(c)).collect();
    let pending_programs: Vec<String> = strings(&m["programs"]).into_iter().filter(|p| !progs.contains(p)).collect();
    m["on"] = json!(on);
    m["enabled"] = json!(on && pending_caps.is_empty() && pending_programs.is_empty());
    m["pending_capabilities"] = json!(pending_caps);
    m["pending_programs"] = json!(pending_programs);
    // What it lists that Cue never runs for an extension, and why (#1053): the approval screen says so.
    let refused: Vec<Value> = strings(&m["programs"]).into_iter().filter_map(|p| refused_why(&p).map(|why| json!({ "program": p, "why": why }))).collect();
    m["refused_programs"] = json!(refused);
    if let Some(dir) = dir_of(&name) {
        m["folder"] = json!(dir.display().to_string());
        m["stamp"] = json!(stamp(&dir));
    }
    m
}

/// Diff came with Cue as an extension until it became Cue's own tab: what you approved for it then goes, so a
/// folder of yours named diff asks afresh (kept while such a folder is there: that approval is for it).
fn forget_old_diff() {
    if dir_of("diff").is_none() && !crate::config::load()["extensions"]["diff"].is_null() {
        let _ = crate::config::update_with("extensions.diff", |_| Ok((Some(Value::Null), ())));
    }
}

pub fn list() -> Vec<Value> {
    forget_old_diff();
    let mut names: Vec<String> = std::fs::read_dir(root()).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str().map(String::from)).collect();
    names.sort();
    let mut out: Vec<Value> = names.iter().filter_map(|n| manifest(n)).map(with_status).collect();
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out
}

/// The manifest of an extension you've switched on and approved; None for any other.
fn enabled(name: &str) -> Option<Value> {
    let m = with_status(manifest(name)?);
    m["enabled"].as_bool().unwrap_or(false).then_some(m)
}

fn has(m: &Value, key: &str, item: &str) -> bool {
    m[key].as_array().is_some_and(|a| a.iter().any(|c| c == item))
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn reply(status: u16, kind: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", PAGE_CSP)
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap()
}

/// The file at `rel` inside extension `name`'s folder, never outside it (no `..`, no dot-files,
/// and a symlink only if it stays within the folder).
fn file_in(name: &str, rel: &str) -> Option<PathBuf> {
    enabled(name)?;
    let dir = dir_of(name)?.canonicalize().ok()?;
    let mut p = dir.clone();
    for seg in rel.split('/') {
        if seg.is_empty() || seg.starts_with('.') {
            return None;
        }
        p.push(seg);
    }
    let p = p.canonicalize().ok()?;
    (p.starts_with(&dir) && p.is_file()).then_some(p)
}

/// cueext://localhost/<name>/<path>, and Cue's helper at cueext://localhost/_cue/cue.js and cue.css.
pub fn serve(req: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(path) = decode(req.uri().path().trim_start_matches('/')) else {
        return reply(400, "text/plain", b"bad path".to_vec());
    };
    let (name, rel) = match path.split_once('/') {
        Some((n, r)) => (n.to_string(), r.to_string()),
        None => (path.clone(), String::new()),
    };
    let (name, rel) = (name.as_str(), rel.as_str());
    if name == "_cue" {
        return match rel {
            "cue.js" => reply(200, "text/javascript; charset=utf-8", SDK_JS.as_bytes().to_vec()),
            "cue.css" => reply(200, "text/css; charset=utf-8", SDK_CSS.as_bytes().to_vec()),
            _ => reply(404, "text/plain", b"not found".to_vec()),
        };
    }
    match file_in(name, if rel.is_empty() { "index.html" } else { rel }) {
        Some(p) => match std::fs::read(&p) {
            Ok(b) => reply(200, mime(&p), b),
            Err(_) => reply(404, "text/plain", b"not found".to_vec()),
        },
        None => reply(404, "text/plain", b"not found".to_vec()),
    }
}

fn log(line: &str) {
    use std::io::Write;
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = crate::locking::lock(&ONE, "extensions log");
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = crate::db::private_file().create(true).append(true).open(crate::server::cue_dir().join("extensions.log")) {
        let _ = writeln!(f, "{at} {line}");
    }
}

// ---------- git.read: git that Cue runs, read-only ----------
// An extension with `git.read` names an operation; Cue picks the folder (the open session's, from Cue's
// own record, never the page's word), builds the command, and checks every argument. Nothing it runs can
// write, and git's repo settings that could start another program are switched off.

/// A commit to diff against: HEAD, or a commit's hex name (as Cue's own snapshots are).
fn valid_rev(r: &str) -> bool {
    r == "HEAD" || ((7..=64).contains(&r.len()) && r.chars().all(|c| c.is_ascii_hexdigit()))
}
/// A file inside the repo, as git names it: relative, no `..`, never read as an option.
fn valid_rel(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('-') && !p.starts_with('/') && !p.split('/').any(|s| s == ".." || s.is_empty()) && !p.contains('\0')
}

/// One file this session edited, as it is now: its uncommitted changes, against its own repo's HEAD (a
/// file git doesn't track yet: its whole content). `abs` is absolute.
fn edited_one(machine: &str, abs: &str, filters: &mut std::collections::HashMap<String, Vec<String>>) -> Value {
    let p = Path::new(abs);
    let (dir, base) = (p.parent().map(|d| d.display().to_string()).unwrap_or_default(), p.file_name().map(|b| b.to_string_lossy().to_string()).unwrap_or_default());
    if dir.is_empty() || base.is_empty() || base.starts_with('-') {
        return json!({ "path": abs, "note": "not a file path" });
    }
    let extra = filters.entry(dir.clone()).or_insert_with(|| safe_git::no_repo_filters(machine, &dir)).clone();
    let tracked = safe_git::run(machine, &dir, &extra, &["ls-files", "--error-unmatch", "--", &base]).map(|(_, c)| c == 0).unwrap_or(false);
    let rest: Vec<&str> = if tracked {
        [&["diff", "HEAD"][..], &safe_git::QUIET_DIFF[..], &["--", &base]].concat()
    } else {
        [&["diff", "--no-index"][..], &safe_git::QUIET_DIFF[..], &["--", "/dev/null", &base]].concat()
    };
    match safe_git::run(machine, &dir, &extra, &rest) {
        Ok((out, _)) if !out.trim().is_empty() => json!({ "path": abs, "new": !tracked, "diff": out }),
        Ok(_) => json!({ "path": abs, "note": if tracked { "no uncommitted changes" } else { "gone, or not in a git repository" } }),
        Err(e) => json!({ "path": abs, "note": e }),
    }
}

/// The session's project top folder, as git names it and as the session's own folder spells it (they differ
/// when the path runs through a link, /tmp → /private/tmp). Empty when the folder isn't in a git repository.
fn project_roots(machine: &str, folder: &str, extra: &[String]) -> Vec<String> {
    let out = |a: &str| safe_git::run(machine, folder, extra, &["rev-parse", a]).ok().filter(|(_, c)| *c == 0).map(|(o, _)| o.trim().to_string());
    let mut roots = Vec::new();
    if let Some(top) = out("--show-toplevel").filter(|t| t.starts_with('/')) {
        roots.push(top);
        if let Some(prefix) = out("--show-prefix") {
            let (f, p) = (folder.trim_end_matches('/'), prefix.trim_end_matches('/'));
            let spelled = if p.is_empty() { Some(f) } else { f.strip_suffix(p).map(|r| r.trim_end_matches('/')) };
            if let Some(r) = spelled.filter(|r| r.starts_with('/') && !roots.iter().any(|x| x == r)) {
                roots.push(r.to_string());
            }
        }
    }
    roots
}

/// `abs` lies under one of `roots`, by its spelling alone (no `..`, never looked up: it may be on another machine).
fn inside_any(abs: &str, roots: &[String]) -> bool {
    abs.starts_with('/')
        && !abs.split('/').any(|s| s == ".." || s == ".")
        && roots.iter().any(|r| r != "/" && abs.strip_prefix(r.as_str()).is_some_and(|rest| rest.starts_with('/') && rest.len() > 1))
}

/// A git.read operation for extension `ext` in the session folder `folder` (here, or on `machine`): see read_git.
pub fn git_read(ext: &str, op: &str, folder: &str, machine: &str, against: Option<&str>, path: Option<&str>, transcript: Option<&str>) -> Result<Value, String> {
    let m = enabled(ext).ok_or_else(|| format!("{ext} isn't switched on"))?;
    if !has(&m, "capabilities", "git.read") {
        return Err(format!("{ext} didn't ask to read git"));
    }
    read_git(Some(ext), op, folder, machine, against, path, transcript)
}

/// Read-only git in the session folder `folder` (here, or on `machine`), for an extension (`ext`: its runs are logged
/// in extensions.log) or for Cue's own Files tab (None):
///   toplevel             the repo's top folder
///   diff {against}       tracked changes against HEAD or a commit
///   untracked            files git doesn't track and isn't told to ignore
///   new_file {path}      one such file's whole content, as a diff
///   edited {transcript}  every file the session edited (from its log), each with its uncommitted changes
fn read_git(ext: Option<&str>, op: &str, folder: &str, machine: &str, against: Option<&str>, path: Option<&str>, transcript: Option<&str>) -> Result<Value, String> {
    if folder.is_empty() || !folder.starts_with('/') {
        return Err("that session has no folder".into());
    }
    let start = Instant::now();
    let done = |what: &str, code: i32| {
        if let Some(ext) = ext {
            log(&format!("{ext} [{}{folder}] git.read {what} -> {code}", if machine.is_empty() { String::new() } else { format!("{machine}:") }));
        }
    };
    let extra = safe_git::no_repo_filters(machine, folder);
    let plain = |rest: &[&str], what: &str| -> Result<Value, String> {
        let (out, code) = safe_git::run(machine, folder, &extra, rest)?;
        done(what, code);
        Ok(json!({ "code": code, "stdout": out, "ms": start.elapsed().as_millis() as u64 }))
    };
    match op {
        "toplevel" => plain(&["rev-parse", "--show-toplevel"], "toplevel"),
        "diff" => {
            let rev = against.unwrap_or("HEAD");
            if !valid_rev(rev) {
                return Err(format!("not a commit: {rev}"));
            }
            plain(&[&["diff", rev][..], &safe_git::QUIET_DIFF[..]].concat(), &format!("diff {rev}"))
        }
        "untracked" => plain(&["ls-files", "--others", "--exclude-standard", "--full-name"], "untracked"),
        "new_file" => {
            let p = path.unwrap_or("");
            if !valid_rel(p) {
                return Err(format!("not a file in the repo: {p}"));
            }
            plain(&[&["diff", "--no-index"][..], &safe_git::QUIET_DIFF[..], &["--", "/dev/null", p]].concat(), &format!("new_file {p}"))
        }
        "edited" => {
            let t = transcript.filter(|t| !t.is_empty()).ok_or("that session has no log to read its edits from")?;
            // Each with who edited it ("by": "" the session itself, else its background agent's description).
            let files: Vec<(String, String)> = crate::logs::steps::edited_files_by(t)
                .into_iter()
                .map(|(f, by)| (if f.starts_with('/') { f } else { format!("{}/{f}", folder.trim_end_matches('/')) }, by))
                .take(200)
                .collect();
            // An extension sees only files inside the session's project; Cue's own Files tab sees them all.
            let files: Vec<(String, String)> = match ext {
                None => files,
                Some(_) => {
                    let roots = project_roots(machine, folder, &extra);
                    files.into_iter().filter(|(f, _)| inside_any(f, &roots)).collect()
                }
            };
            let mut filters = std::collections::HashMap::new();
            let out: Vec<Value> = files.iter().map(|(f, by)| { let mut v = edited_one(machine, f, &mut filters); v["by"] = json!(by); v }).collect();
            done(&format!("edited ({} files)", out.len()), 0);
            Ok(json!({ "files": out, "ms": start.elapsed().as_millis() as u64 }))
        }
        _ => Err(format!("no such git.read operation: {op}")),
    }
}

/// Cue's own Files tab: the same read-only git, for the session it shows.
#[tauri::command]
pub async fn diff_git(op: String, folder: String, machine: Option<String>, against: Option<String>, path: Option<String>, transcript: Option<String>) -> Result<Value, String> {
    crate::ipc::blocking(move || read_git(None, &op, &folder, machine.as_deref().unwrap_or(""), against.as_deref(), path.as_deref(), transcript.as_deref())).await?
}

#[tauri::command]
pub async fn ext_git(ext: String, op: String, folder: String, machine: Option<String>, against: Option<String>, path: Option<String>, transcript: Option<String>) -> Result<Value, String> {
    crate::ipc::blocking(move || git_read(&ext, &op, &folder, machine.as_deref().unwrap_or(""), against.as_deref(), path.as_deref(), transcript.as_deref())).await?
}

// ---------- programs.run: programs installed on this Mac ----------
// For extensions you trust with your own tools (a sync tool, your company's CLI). Each one runs only the
// programs its manifest lists and you approved when you switched it on, by name, as installed on this Mac.
// Never a program it brings with it, never a shell or a script interpreter (they'd run a program it brings
// as text), never one whose arguments can start any command (RUNS_ANYTHING), never through a shell. Every
// run is logged.

/// Programs that would run whatever text they're given: never run for an extension.
const NOT_PROGRAMS: [&str; 22] = ["sh", "bash", "zsh", "dash", "ksh", "fish", "csh", "tcsh", "env", "xargs", "python", "python3", "node", "deno", "bun", "ruby", "perl", "php", "osascript", "lua", "tclsh", "expect"];

/// Programs whose arguments alone can start any command (#1053): git (`-c core.sshCommand=…`, `-c alias.x=!…`,
/// hooks), find (`-exec`), awk (`system()`), make (a recipe, `--eval`), ssh and its kin (`-o ProxyCommand=…`,
/// `-e`), npm and its kin (scripts), docker and its kin (`run -v /:/host`), tar (`--to-command`,
/// `--checkpoint-action=exec=…`), zip (`-TT`), editors and pagers (`-c '!…'`), and programs that run another
/// program (sudo, nice, timeout, open…). Approving one would be approving a shell: never run for an extension,
/// and the approval screen says so.
const RUNS_ANYTHING: [&str; 58] = [
    "git", "find", "gfind", "awk", "gawk", "nawk", "mawk", "gsed", "make", "gmake", "bmake", "ssh", "scp", "sftp", "rsync",
    "npm", "npx", "yarn", "pnpm", "pip", "pipx", "uv", "cargo", "go", "docker", "podman", "nerdctl", "colima", "lima",
    "tar", "gtar", "bsdtar", "zip", "vi", "vim", "nvim", "emacs", "less", "more", "man", "sudo", "doas", "nice", "nohup",
    "timeout", "gtimeout", "time", "caffeinate", "open", "script", "watch", "screen", "tmux", "launchctl", "crontab", "at",
    "parallel", "busybox",
];

/// Why Cue never runs `program` for an extension, in plain words: not a plain name (a path), one of NOT_PROGRAMS or
/// RUNS_ANYTHING, or a versioned one (python3.12, pip3). None when it may, if listed and approved.
pub(crate) fn refused_why(p: &str) -> Option<&'static str> {
    let base = p.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let shaped = (1..=64).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)) && !p.starts_with(['.', '-']);
    if !shaped {
        return Some("not a plain program name");
    }
    if NOT_PROGRAMS.contains(&p) || NOT_PROGRAMS.contains(&base) {
        return Some("a shell or script interpreter runs any command");
    }
    if RUNS_ANYTHING.contains(&p) || RUNS_ANYTHING.contains(&base) {
        return Some("its arguments can start any command");
    }
    None
}
/// The longest a run may take (making a container or a pod can take a while); a test's run, a moment.
#[cfg(not(test))]
const PROGRAM_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);
#[cfg(test)]
const PROGRAM_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The only folders an extension's program is looked for in: the Mac's own and Homebrew's, never your PATH (a
/// project's node_modules/.bin, ~/bin, or a folder anything you run could write a program into ahead of the real one).
const PROGRAM_DIRS: [&str; 6] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/opt/homebrew/bin", "/usr/local/bin"];

/// Where an installed program is: the first of PROGRAM_DIRS that has it, never anywhere an extension lives.
/// The path as found (/opt/homebrew/bin/jq, not the Cellar copy it links to), so a Homebrew upgrade keeps it.
fn installed(program: &str) -> Option<PathBuf> {
    let found = PROGRAM_DIRS.iter().map(|d| Path::new(d).join(program)).find(|p| p.is_file())?;
    let real = found.canonicalize().ok()?;
    let theirs = root().canonicalize().ok();
    (!theirs.is_some_and(|d| real.starts_with(d))).then_some(found)
}

/// Where each program `m` lists was when you approved it ({program: path}): run from there only, so a program
/// put in an earlier folder since is never the one that runs.
fn pinned(m: &Value) -> Value {
    let at: serde_json::Map<String, Value> = strings(&m["programs"]).into_iter().filter(|p| refused_why(p).is_none()).filter_map(|p| Some((p.clone(), json!(installed(&p)?.display().to_string())))).collect();
    Value::Object(at)
}

/// Run `program args…` for extension `ext` in `cwd` (a folder here), within every rule above.
pub fn run_program(ext: &str, program: &str, args: &[String], cwd: Option<&str>) -> Result<Value, String> {
    let m = enabled(ext).ok_or_else(|| format!("{ext} isn't switched on"))?;
    if !has(&m, "capabilities", "programs.run") {
        return Err(format!("{ext} didn't ask to run programs"));
    }
    if let Some(why) = refused_why(program) {
        log(&format!("{ext} asked to run {program} -> refused ({why})"));
        return Err(format!("{program} can't be run by an extension: {why}"));
    }
    if !has(&m, "programs", program) {
        return Err(format!("{ext} didn't list {program}"));
    }
    let bin = installed(program).ok_or_else(|| format!("{program} isn't installed on this Mac"))?;
    // Approved where it was then: one found anywhere else now waits for you to switch the extension on again.
    // An approval from before paths were kept has none, and runs what PROGRAM_DIRS has.
    if let Some(at) = approval(ext)["paths"][program].as_str() {
        if Path::new(at) != bin {
            log(&format!("{ext} asked to run {program} -> refused (now {}, approved {at})", bin.display()));
            return Err(format!("{program} is now {}, not the one you approved: switch {ext} off and on in Settings to approve it", bin.display()));
        }
    }
    let dir = cwd.filter(|d| d.starts_with('/') && Path::new(d).is_dir());
    let mut c = Command::new(&bin);
    c.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let start = Instant::now();
    let child = c.spawn().map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    let pid = child.id();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let out = match rx.recv_timeout(PROGRAM_LIMIT) {
        Ok(r) => r.map_err(|e| e.to_string())?,
        Err(_) => {
            let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
            log(&format!("{ext} ran {program} {} -> stopped (took too long)", args.join(" ")));
            return Err(format!("{program} took too long"));
        }
    };
    let code = out.status.code().unwrap_or(-1);
    log(&format!("{ext} ran {program} {} -> {code}", args.join(" ")));
    Ok(json!({
        "code": code,
        "stdout": String::from_utf8_lossy(&out.stdout[..out.stdout.len().min(4 << 20)]),
        "stderr": String::from_utf8_lossy(&out.stderr[..out.stderr.len().min(1 << 20)]),
        "ms": start.elapsed().as_millis() as u64,
    }))
}

#[tauri::command]
pub async fn ext_program(ext: String, program: String, args: Vec<String>, cwd: Option<String>) -> Result<Value, String> {
    crate::ipc::blocking(move || run_program(&ext, &program, &args, cwd.as_deref())).await?
}

/// Where extensions go, and each one there with where it stands.
#[tauri::command]
pub async fn ext_list() -> Result<Value, String> {
    crate::ipc::blocking(|| json!({ "root": root().display().to_string(), "list": list() })).await
}

/// Switch an extension on (approving everything its manifest asks for now) or off (what you approved
/// stays noted, so switching it back on asks nothing new). From Settings only: pages can't call this.
#[tauri::command]
pub async fn ext_enable(name: String, on: bool) -> Result<(), String> {
    crate::ipc::blocking(move || enable(&name, on)).await?
}

fn enable(name: &str, on: bool) -> Result<(), String> {
    let m = manifest(name).ok_or("no such extension")?;
    // Switched off, what you approved stays: read and written back with no other save between.
    crate::config::update_with(&format!("extensions.{name}"), |c| {
        let a = &c["extensions"][name];
        let v = if on {
            json!({ "on": true, "capabilities": m["capabilities"].clone(), "programs": m["programs"].clone(), "paths": pinned(&m), "version": m["version"].clone() })
        } else {
            json!({ "on": false, "capabilities": a["capabilities"].clone(), "programs": a["programs"].clone(), "paths": a["paths"].clone(), "version": a["version"].clone() })
        };
        Ok((Some(v), ()))
    })?;
    log(&format!("{name} switched {} in Settings", if on { "on" } else { "off" }));
    Ok(())
}

/// The last `n` lines extensions.log has about `name`, newest last.
#[tauri::command]
pub async fn ext_activity(name: String, n: usize) -> Result<Vec<String>, String> {
    crate::ipc::blocking(move || activity(&name, n)).await
}

fn activity(name: &str, n: usize) -> Vec<String> {
    let text = std::fs::read_to_string(crate::server::cue_dir().join("extensions.log")).unwrap_or_default();
    let mine: Vec<&str> = text.lines().filter(|l| l.split(' ').nth(1) == Some(name)).collect();
    mine[mine.len().saturating_sub(n.min(50))..].iter().map(|l| l.to_string()).collect()
}

/// The extensions folder in Finder (made first if it isn't there yet).
#[tauri::command]
pub async fn ext_reveal() -> Result<(), String> {
    crate::ipc::blocking(|| {
        let dir = root();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Command::new("/usr/bin/open").arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
    })
    .await?
}

/// A line from an extension's page, into extensions.log.
#[tauri::command]
pub async fn ext_log(ext: String, text: String) -> Result<(), String> {
    crate::ipc::blocking(move || {
        enabled(&ext).ok_or("no such extension")?;
        log(&format!("{ext} says: {}", text.replace('\n', " ").chars().take(500).collect::<String>()));
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_refuses_escapes() {
        assert_eq!(decode("a%20b/c.html").as_deref(), Some("a b/c.html"));
        assert!(decode("bad%2").is_none());
    }

    #[test]
    fn names_are_plain() {
        assert!(valid_name("diff"));
        assert!(valid_name("dev-pod_2"));
        assert!(!valid_name("../x"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(""));
    }

    #[test]
    fn off_until_switched_on_and_off_again_when_an_update_asks_for_more() {
        let _one = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-ext-test-{}", std::process::id()));
        let ext = dir.join("extensions/demo");
        std::fs::create_dir_all(&ext).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        let write = |caps: &str| std::fs::write(ext.join("manifest.json"), format!(r#"{{"title":"Demo","tab":"Demo","capabilities":[{caps}]}}"#)).unwrap();
        std::fs::write(ext.join("index.html"), "<p>hi</p>").unwrap();
        write(r#""sessions.read""#);
        let page = || serve(Request::builder().uri("cueext://localhost/demo/index.html").body(vec![]).unwrap()).status();
        let folder = std::env::temp_dir().display().to_string();
        let read = || git_read("demo", "toplevel", &folder, "", None, None, None);

        // Diff's approval from when it was an extension that came with Cue: gone once it's Cue's own tab.
        crate::config::update_with("extensions.diff", |_| Ok((Some(json!({ "on": true, "capabilities": ["sessions.read", "git.read"] })), ()))).unwrap();
        assert_eq!(list().len(), 1);
        assert!(crate::config::load()["extensions"]["diff"].is_null());

        // New: off, its page isn't served and it can't read git.
        assert_eq!(list()[0]["enabled"], json!(false));
        assert_eq!(page(), 404);
        assert!(read().unwrap_err().contains("isn't switched on"));

        // Switched on: what it asked for is approved; its page is served. Still nothing it didn't ask for.
        enable("demo", true).unwrap();
        assert_eq!(list()[0]["enabled"], json!(true));
        assert_eq!(page(), 200);
        assert!(read().unwrap_err().contains("didn't ask to read git"));

        // An update that asks for more: off again until switched on again, the new asks listed.
        write(r#""sessions.read","git.read""#);
        let e = &list()[0];
        assert_eq!((e["on"].clone(), e["enabled"].clone()), (json!(true), json!(false)));
        assert_eq!(e["pending_capabilities"], json!(["git.read"]));
        assert_eq!(page(), 404);
        assert!(read().unwrap_err().contains("isn't switched on"));

        // Switched off: nothing served, nothing runs; its log names the switches.
        enable("demo", true).unwrap();
        enable("demo", false).unwrap();
        assert_eq!(page(), 404);
        assert!(activity("demo", 10).iter().any(|l| l.ends_with("switched off in Settings")));

        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn programs_that_can_start_any_command_are_never_run() {
        for p in ["git", "find", "awk", "gawk", "make", "ssh", "scp", "npm", "npx", "docker", "podman", "tar", "gtar", "sudo", "pip3", "bash", "python3.12", "/bin/ls", "-x"] {
            assert!(refused_why(p).is_some(), "{p}");
        }
        for p in ["ls", "uname", "curl", "jq", "gh", "rg", "kubectl", "aws"] {
            assert!(refused_why(p).is_none(), "{p}");
        }
        assert_eq!(refused_why("git"), Some("its arguments can start any command"));
        assert_eq!(refused_why("zsh"), Some("a shell or script interpreter runs any command"));
    }

    #[test]
    fn programs_run_only_when_approved_listed_and_installed_never_brought() {
        let _one = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-ext-prog-{}", std::process::id()));
        let ext = dir.join("extensions/tools");
        std::fs::create_dir_all(&ext).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        std::fs::write(ext.join("manifest.json"), r#"{"tab":"T","capabilities":["programs.run"],"programs":["uname","bash","ls","git","find","docker"]}"#).unwrap();
        // A program it brings along, named like an installed one would be.
        std::fs::write(ext.join("mytool"), "#!/bin/sh\necho brought\n").unwrap();
        let run = |p: &str, a: &[&str]| run_program("tools", p, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);

        assert!(run("uname", &["-s"]).unwrap_err().contains("isn't switched on"), "nothing until you switch it on");
        enable("tools", true).unwrap();
        let ok = run("uname", &["-s"]).unwrap();
        assert_eq!(ok["code"], json!(0));
        assert!(!ok["stdout"].as_str().unwrap().trim().is_empty());
        assert!(run("bash", &["-c", "true"]).unwrap_err().contains("can't be run"), "no shells, even when listed");
        // Listed and approved, but their arguments can start any command (#1053).
        assert!(run("git", &["-c", "core.pager=touch /tmp/x", "log"]).unwrap_err().contains("can start any command"), "no git");
        assert!(run("find", &[".", "-exec", "true", ";"]).unwrap_err().contains("can't be run"), "no find");
        assert!(run("docker", &["run", "-v", "/:/host", "x"]).unwrap_err().contains("can't be run"), "no docker");
        assert!(activity("tools", 20).iter().any(|l| l.contains("asked to run git -> refused")), "a refusal is logged");
        assert!(run("mytool", &[]).is_err(), "not a program it brings");
        assert!(run(&ext.join("mytool").display().to_string(), &[]).unwrap_err().contains("can't be run"), "no paths");
        assert!(run("ls", &[]).is_ok(), "listed and installed");
        assert!(run("cat", &["/etc/hosts"]).unwrap_err().contains("didn't list"), "only what it listed");
        assert!(activity("tools", 20).iter().any(|l| l.contains("ran uname -s -> 0")), "logged");
        // The approval screen is told which it lists that never run, and why.
        let shown = list().into_iter().find(|e| e["name"] == "tools").unwrap();
        let refused: Vec<&str> = shown["refused_programs"].as_array().unwrap().iter().filter_map(|r| r["program"].as_str()).collect();
        assert_eq!(refused, ["bash", "git", "find", "docker"]);
        // An update that wants another program: off until you approve it.
        std::fs::write(ext.join("manifest.json"), r#"{"tab":"T","capabilities":["programs.run"],"programs":["uname","bash","ls","git","find","docker","curl"]}"#).unwrap();
        assert!(run("uname", &["-s"]).unwrap_err().contains("isn't switched on"), "off until approved again");
        enable("tools", false).unwrap();
        assert!(run("uname", &["-s"]).is_err(), "off");

        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn git_read_runs_only_fixed_read_only_git_and_checks_every_argument() {
        assert!(valid_rev("HEAD") && valid_rev("3f9a1c2") && !valid_rev("--output=/tmp/x") && !valid_rev("main~1") && !valid_rev("-c"));
        assert!(valid_rel("src/a.rs") && !valid_rel("../x") && !valid_rel("/etc/passwd") && !valid_rel("--output=x") && !valid_rel("a//b"));
        let _one = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-gitread-{}", std::process::id()));
        let (home, repo) = (dir.join("home"), dir.join("repo"));
        std::fs::create_dir_all(home.join("extensions/r")).unwrap();
        std::fs::write(home.join("extensions/r/manifest.json"), r#"{"tab":"R","capabilities":["git.read"]}"#).unwrap();
        std::fs::create_dir_all(&repo).unwrap();
        let sh = |c: &str| assert!(Command::new("/bin/sh").arg("-c").arg(c).current_dir(&repo).status().unwrap().success());
        sh("git init -q && git config user.email t@t && git config user.name t && printf 'one\n' > a.txt && git add . && git commit -qm i");
        // A repo whose own config would run a program for a diff: Cue's git.read must not.
        sh("git config diff.external 'touch ran-external' && printf 'one\ntwo\n' > a.txt && printf 'new\n' > b.txt");
        // And a filter: .gitattributes picks it, the repo's own config says what it runs.
        sh("printf '*.txt filter=evil\n' > .gitattributes && git config filter.evil.clean 'touch ran-clean; cat' && git config filter.evil.process 'touch ran-process; false'");
        std::env::set_var("CUE_HOME", &home);
        let folder = repo.canonicalize().unwrap().display().to_string();
        let read = |op: &str, against: Option<&str>, path: Option<&str>, t: Option<&str>| git_read("r", op, &folder, "", against, path, t);

        // Off: nothing. Cue's own Files tab reads it with no extension, and logs nothing in extensions.log.
        assert!(read("toplevel", None, None, None).unwrap_err().contains("isn't switched on"));
        assert_eq!(read_git(None, "toplevel", &folder, "", None, None, None).unwrap()["stdout"].as_str().unwrap().trim(), folder);
        assert!(read_git(None, "diff", &folder, "", Some("--output=/tmp/x"), None, None).is_err());
        assert!(!std::fs::read_to_string(home.join("extensions.log")).unwrap_or_default().contains("toplevel"));
        enable("r", true).unwrap();
        assert_eq!(read("toplevel", None, None, None).unwrap()["stdout"].as_str().unwrap().trim(), folder);
        let d = read("diff", Some("HEAD"), None, None).unwrap();
        assert!(d["stdout"].as_str().unwrap().contains("+two"));
        assert!(!repo.join("ran-external").exists(), "the repo's external diff program never ran");
        assert!(!repo.join("ran-clean").exists() && !repo.join("ran-process").exists(), "the repo's filters never ran");
        assert_eq!(read("untracked", None, None, None).unwrap()["stdout"].as_str().unwrap().trim(), ".gitattributes\nb.txt");
        assert!(read("new_file", None, Some("b.txt"), None).unwrap()["stdout"].as_str().unwrap().contains("+new"));
        // Anything that isn't a commit or a file in the repo is refused before git runs.
        assert!(read("diff", Some("--output=/tmp/x"), None, None).is_err());
        assert!(read("new_file", None, Some("../../etc/passwd"), None).is_err());
        assert!(read("rm", None, None, None).is_err());

        // edited: the files a session's log says it edited, each with its changes now.
        let log = dir.join("t.jsonl");
        std::fs::write(&log, format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t1","name":"Edit","input":{{"file_path":"{folder}/a.txt"}}}},{{"type":"tool_use","id":"t2","name":"Write","input":{{"file_path":"{folder}/b.txt"}}}}]}}}}"#)).unwrap();
        let e = read("edited", None, None, Some(log.to_str().unwrap())).unwrap();
        let files = e["files"].as_array().unwrap();
        assert_eq!(files.len(), 2);
        assert!(files[0]["diff"].as_str().unwrap().contains("+two") && files[0]["new"] == json!(false));
        assert!(files[1]["diff"].as_str().unwrap().contains("+new") && files[1]["new"] == json!(true));
        assert!(!repo.join("ran-clean").exists() && !repo.join("ran-process").exists(), "nor while reading edits");

        // A file the session edited outside the project (in your home folder): an extension gets nothing for it.
        let outside = dir.join("home-file.txt");
        std::fs::write(&outside, "secret\n").unwrap();
        let outside = outside.canonicalize().unwrap().display().to_string();
        let escaped = format!("{folder}/../home-file.txt");
        std::fs::write(&log, format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t1","name":"Edit","input":{{"file_path":"{folder}/a.txt"}}}},{{"type":"tool_use","id":"t2","name":"Write","input":{{"file_path":"{outside}"}}}},{{"type":"tool_use","id":"t3","name":"Edit","input":{{"file_path":"{escaped}"}}}},{{"type":"tool_use","id":"t4","name":"Edit","input":{{"file_path":"{folder}-other/x.txt"}}}}]}}}}"#)).unwrap();
        let e = read("edited", None, None, Some(log.to_str().unwrap())).unwrap();
        let paths: Vec<&str> = e["files"].as_array().unwrap().iter().filter_map(|f| f["path"].as_str()).collect();
        assert_eq!(paths, [format!("{folder}/a.txt")], "only the file inside the project");
        assert!(!e.to_string().contains("secret"));
        // Cue's own Files tab still lists it.
        let own = read_git(None, "edited", &folder, "", None, None, Some(log.to_str().unwrap())).unwrap();
        assert!(own.to_string().contains("secret"));
        // Spelled through a link (/tmp → /private/tmp), the project still counts.
        let roots = vec!["/private/tmp/p".to_string(), "/tmp/p".to_string()];
        assert!(inside_any("/tmp/p/a.rs", &roots) && inside_any("/private/tmp/p/src/b.rs", &roots));
        assert!(!inside_any("/tmp/p", &roots) && !inside_any("/tmp/pq/a", &roots) && !inside_any("/tmp/p/../x", &roots) && !inside_any("x", &roots));
        assert!(!inside_any("/etc/passwd", &["/".to_string()]));

        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
#[path = "extensions_programs_tests.rs"]
mod programs;
