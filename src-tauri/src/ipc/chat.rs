//! The chat of a session: its box (sending, interrupting, commands), steps and log, search.

use super::{blocking, with_hub};
use crate::db;
use crate::commands;
use crate::model;
use crate::logs::transcript;
use crate::logs::steps;
use crate::logs::live;
use crate::logs::archive;
use crate::terminal::go_to::go_to;
use crate::hub::Hub;
pub(crate) use crate::hub::{codex_sessions_dir, pi_sessions_dir, steps_path};
use std::sync::Arc;
use tauri::State;

/// The chats open in Cue's window (`chats`: session, scrolled to its newest) and whether it's in front of you
/// (`front`): what you're reading isn't notified, and a chat you open takes back what was (#799).
#[tauri::command]
pub(crate) async fn chats_open(hub: State<'_, Arc<Hub>>, chats: Vec<(String, bool)>, front: bool) -> Result<(), String> {
    let seen = crate::notify::open_chats("main", chats, Some(front));
    with_hub(&hub, move |h| h.chats_seen(&seen)).await
}

/// The chat's ⋯ menu: Compact (typed into the session; opens no window).
#[tauri::command]
pub(crate) async fn session_command(hub: State<'_, Arc<Hub>>, session_id: String, action: String) -> Result<String, String> {
    with_hub(&hub, move |h| h.session_command(&session_id, &action)).await?
}

/// The "/" menu for a session's box. Claude Code: the commands it has enabled for the folder, read
/// from it once and kept a week. Pi: its own commands plus what its extension reported when it
/// connected. Codex: its own commands. `list` is null while a list is read for the first time, and
/// `reading` is true while a newer one than `list` is on its way: ask again shortly either way. `fresh`:
/// Refresh was pressed: every kept Claude Code list is read again (shown until the new one's in); a Pi
/// session is asked for its list again.
#[tauri::command]
pub(crate) async fn session_commands(hub: State<'_, Arc<Hub>>, session_id: String, fresh: Option<bool>) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| commands_of(h, &session_id, fresh == Some(true))).await
}

/// What session_commands answers with.
pub(crate) fn commands_of(hub: &Hub, session_id: &str, fresh: bool) -> serde_json::Value {
    let mut v = listed(hub, session_id, fresh);
    add_claude_screens(hub, session_id, &mut v);
    // Hosted: its agent's own commands that open a terminal, or that it doesn't have (hub/terminal_only.rs).
    if let Some(o) = hub.hosted_origin(session_id) {
        let claude = o.harness == "claude";
        for c in v["list"].as_array_mut().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or_default().to_string();
            if o.harness == "codex" && mark_codex(hub, session_id, &name, c) {
                continue;
            }
            if o.harness == "pi" && crate::hub::PI_RUNS.contains(&name.as_str()) {
                // Pi's own requests, which Cue makes for it (hub/pi_commands.rs): its models listed while it runs.
                c["kind"] = "cue".into();
                if name == "model" {
                    c["desc"] = "Switch Pi's model for what follows".into();
                    c["args"] = serde_json::json!(hub.pi_models_running(session_id).unwrap_or_default());
                }
                if name == "name" {
                    c["desc"] = "Rename this session, in Cue and in Pi".into();
                    c["hint"] = "<name>".into();
                }
                continue;
            }
            if name == "mcp" && claude {
                // Cue's own MCP servers list (ui/chat/mcp_live.js), which headless Claude Code doesn't have.
                c["kind"] = "cue".into();
                c["desc"] = "Your MCP servers: which are connected or need signing in, and which this session runs with".into();
                continue;
            }
            match hub.own_command(session_id, &name, &format!("/{name}")) {
                Some(crate::hub::Own::Terminal { .. }) => c["kind"] = "terminal".into(),
                Some(crate::hub::Own::NotHosted) => c["kind"] = "unavailable".into(),
                None => {}
            }
        }
        // A hosted Pi's or Codex's menu offers only what works: its own commands Cue refuses are left out (#1681, #1713).
        if o.harness == "pi" || o.harness == "codex" {
            if let Some(list) = v["list"].as_array_mut() {
                list.retain(|c| c["kind"] != "unavailable");
            }
        }
    }
    v
}

/// A hosted Codex's command `name` (`c`, as listed) when Cue runs it for Codex (#1713): /model with Codex's own list,
/// and the requests Cue makes of it (hub/codex_commands.rs). False: not one of those, left as it is.
fn mark_codex(hub: &Hub, session_id: &str, name: &str, c: &mut serde_json::Value) -> bool {
    if name == "model" {
        c["kind"] = "cue".into();
        c["desc"] = "Choose the model for subsequent turns".into();
        c["hint"] = "<model>".into();
        match hub.codex_models(session_id) {
            Ok(models) => c["args"] = serde_json::json!(models),
            Err(e) => c["desc"] = format!("Couldn't load Codex models: {e}").into(),
        }
        return true;
    }
    if !crate::hub::CODEX_RUNS.contains(&name) {
        return false;
    }
    c["kind"] = "cue".into();
    if name == "rename" {
        c["desc"] = "Rename this session, in Cue and in Codex".into();
        c["hint"] = "<name>".into();
    }
    true
}

/// Claude Code's own screens (`/login`, `/config`…) put in a Claude session's list, which comes from its headless
/// mode and so leaves them out. In its terminal they're Claude's; hosted, the loop above marks them as opening one.
fn add_claude_screens(hub: &Hub, session_id: &str, v: &mut serde_json::Value) {
    if hub.session_origin(session_id).is_none_or(|o| o.harness != "claude") {
        return;
    }
    let Some(list) = v["list"].as_array_mut() else { return };
    for (name, desc) in crate::hub::claude_screens(&hub.reported_terminal_only(session_id)) {
        if !list.iter().any(|c| c["name"] == name.as_str()) {
            list.push(serde_json::json!(commands::Cmd { name, kind: "command".into(), desc, hint: String::new(), args: vec![] }));
        }
    }
}

/// The session's commands, as its agent has them.
fn listed(hub: &Hub, session_id: &str, fresh: bool) -> serde_json::Value {
    if fresh {
        commands::reread_all();
    }
    let done = |list: Option<Vec<commands::Cmd>>| serde_json::json!({ "list": list, "reading": false });
    // A hosted Pi on another machine: asked over its RPC, at first and on Refresh, off this request; what it had
    // (else Pi's built-ins) meanwhile, read again shortly.
    if (fresh || hub.agent_commands(session_id).is_none()) && hub.pi_ask_commands_soon(session_id, fresh) {
        return serde_json::json!({ "list": hub.agent_commands(session_id).unwrap_or_else(|| commands::for_pi(&[])), "reading": true });
    }
    // A session that reported its commands (Pi): those, or a fresh set once it answers.
    if hub.agent_commands(session_id).is_some() && fresh && hub.ask_agent_commands(session_id) {
        return done(None);
    }
    if let Some(list) = hub.agent_commands(session_id) {
        return done(Some(list));
    }
    let (cwd, machine) = match hub.session_origin(session_id) {
        Some(o) if o.harness == "claude" => (o.cwd, o.machine),
        Some(o) if o.harness == "codex" => return done(Some(commands::for_codex())),
        Some(o) if o.harness == "pi" => return done(Some(commands::for_pi(&[]))),
        Some(_) => return done(Some(vec![])),
        None => match live::claude().into_iter().find(|q| q.session_id == session_id) {
            Some(q) => (q.cwd, String::new()),
            None => return done(Some(vec![])),
        },
    };
    let list = commands::for_folder(&cwd, &machine);
    serde_json::json!({ "list": list, "reading": commands::reading(&cwd, &machine) })
}

/// The models to pick from in + New: what Claude Code offers on the machine the session starts on
/// (`machine` empty or absent: this Mac), read in your home folder there (the list is Claude Code's, not
/// a folder's). The window keeps it until you press Reload (`fresh`), which asks again. `models` is null
/// while it's read for the first time, and `reading` true while a newer list is on its way: ask again
/// shortly either way. `agent` "pi": Pi's models there instead (#1680), read at once, with
/// the model a Pi you pick none for starts on there (`start`: Pi's own default, else the newest ChatGPT one, else the
/// first it lists; null when none: #1709) and why it couldn't be read (`error`).
#[tauri::command]
pub(crate) async fn models_list(fresh: bool, machine: Option<String>, agent: Option<String>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let machine = machine.unwrap_or_default();
        if agent.as_deref() == Some("pi") {
            use crate::hosted::pi_models;
            return match pi_models::listed(&machine, fresh) {
                Ok(l) => serde_json::json!({ "models": l, "reading": false, "start": pi_models::start_pick(&l), "error": null }),
                Err(e) => serde_json::json!({ "models": [], "reading": false, "start": null, "error": e }),
            };
        }
        // Codex's own list there (#1713), from its app server, read at once; `start` is Codex's default.
        if agent.as_deref() == Some("codex") {
            return match crate::hosted::codex_models::listed(&machine, fresh) {
                Ok(l) => serde_json::json!({ "start": l.iter().find(|m| m.default).map(|m| m.value.clone()), "models": l, "reading": false, "error": null }),
                Err(e) => serde_json::json!({ "models": [], "reading": false, "start": null, "error": e }),
            };
        }
        let home = commands::home_folder(&machine);
        let models = commands::models_for(&home, &machine, fresh);
        serde_json::json!({ "models": models, "reading": commands::reading(&home, &machine) })
    })
    .await
}

/// Off the window's thread: finding the tab runs AppleScript over every terminal window, and waits on
/// macOS's Automation consent dialog the first time.
#[tauri::command]
pub(crate) async fn focus_session(hub: State<'_, Arc<Hub>>, id: String) -> Result<String, String> {
    with_hub(&hub, move |h| go_to(h, &h.get(&id).ok_or("no such item")?.origin)).await?
}

/// A choice of the dialog in a session's terminal, picked on its card `id` (`n` from 1): its number pressed there.
#[tauri::command]
pub(crate) async fn choose_option(hub: State<'_, Arc<Hub>>, id: String, n: usize) -> Result<String, String> {
    with_hub(&hub, move |h| crate::terminal::choose::choose(h, &id, n)).await?
}

/// Cancel on your message (under id `id`, else saying `text`) still on its way to session `session_id` (#1790): never
/// sent, it leaves the chat, and its words and pictures come back for the box. "too late: …" when the session has it.
#[tauri::command]
pub(crate) async fn cancel_send(hub: State<'_, Arc<Hub>>, session_id: String, text: String, id: Option<String>) -> Result<crate::hub::TakenBack, String> {
    with_hub(&hub, move |h| h.cancel_send(&session_id, &text, id.as_deref().unwrap_or(""))).await?
}

/// Dismiss on your message (under id `id`, else saying `text`) to session `session_id` that says it didn't go (#2196):
/// out of its chat, nothing sent and nothing put back (it may still sit in the agent's box). Err when none says so.
#[tauri::command]
pub(crate) async fn dismiss_unsent(hub: State<'_, Arc<Hub>>, session_id: String, text: String, id: Option<String>) -> Result<(), String> {
    with_hub(&hub, move |h| h.dismiss_unsent(&session_id, &text, id.as_deref().unwrap_or(""))).await?
}

/// Edit or Cancel on your message `id` queued in Claude Code session `session_id` (#2023): Claude Code drops it, and its
/// words and pictures come back (Edit puts them in the box). "too late: …" when it was already read.
#[tauri::command]
pub(crate) async fn take_back_queued(hub: State<'_, Arc<Hub>>, session_id: String, id: String) -> Result<crate::hub::TakenBack, String> {
    with_hub(&hub, move |h| h.take_back_queued(&session_id, &id)).await?
}

#[tauri::command]
pub(crate) async fn send_to_session(hub: State<'_, Arc<Hub>>, session_id: String, text: String, images: Option<Vec<model::Upload>>, now: Option<bool>, kind: Option<String>, pressed_ms: Option<u64>, own: Option<String>) -> Result<String, String> {
    // When Send was pressed, for timing sends on a Mac that turned it on (send_timing.rs).
    if let Some(ms) = pressed_ms {
        crate::send_timing::pressed(&session_id, ms);
    }
    let images = images.unwrap_or_default();
    let now = now.unwrap_or(false);
    // Words Cue wrote for a click of yours (a background agent's Resume or Stop: "nudge"): Cue's, of the kind the
    // window says (one Cue doesn't know is a notice), not yours (#836, #837).
    if let Some(kind) = kind.filter(|_| images.is_empty()) {
        let kind = crate::sessions::Kind::named(&kind);
        return with_hub(&hub, move |h| h.tell_now(&session_id, &text, now, kind)).await?;
    }
    // Yours from a box: a hosted lead's Team switch says its piece (hub/team/out.rs).
    with_hub(&hub, move |h| {
        // The words you typed, when the window put some around them ("About #12 (…): …"): Edit gives back just those (#2040).
        own.iter().for_each(|w| h.you_wrapped(&text, w));
        h.send_yours(&session_id, &text, &images, now)
    })
    .await?
}

/// "Send now" on a queued message: stop the current turn so the agent reads it straight away.
#[tauri::command]
pub(crate) async fn send_queued_now(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| h.send_queued_now(&session_id)).await?
}

/// Stop or Send again on a message a hosted session is slow to start for or read (#1343): `again` closes it and starts
/// it afresh with what it hadn't read; otherwise it is closed and those messages are marked not sent.
#[tauri::command]
pub(crate) async fn slow_send(hub: State<'_, Arc<Hub>>, session_id: String, again: bool) -> Result<(), String> {
    with_hub(&hub, move |h| if again { h.send_slow_again(&session_id) } else { h.stop_slow(&session_id) }).await?
}

/// Stop a working session mid-turn (the Stop button, Esc twice).
#[tauri::command]
pub(crate) async fn interrupt_session(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| h.interrupt(&session_id)).await?
}

/// Search everything Cue has logged: session names, your messages, the agents' replies (ended sessions too).
#[tauri::command]
pub(crate) async fn search(q: String) -> Result<Vec<serde_json::Value>, String> {
    blocking(move || search_all(&q)).await
}

/// Search, as the window's: Cue's own sessions and messages, then Claude Code's older sessions by name.
pub(crate) fn search_all(q: &str) -> Vec<serde_json::Value> {
    let mut out = db::search(q, 60);
    out.extend(archive::find(q, &db::known_session_ids(), 20));
    out
}

/// What a live session did, step by step (the chat's step lines), from its transcript. `version`: what
/// the caller has; unchanged, only the version comes back. Claude Code sessions only for now.
#[tauri::command]
pub(crate) async fn session_steps(hub: State<'_, Arc<Hub>>, session_id: String, version: Option<u64>) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| steps_for(&h, &session_id, version.unwrap_or(0))).await
}

/// A session's turns older than its steps feed keeps (`session_steps` said `partial`): those that started before
/// `before_ms` (the feed's first turn) and went on at or after `from_ms` (the first message its chat shows), read
/// from its whole log. A chat showing replies from before a restart gets their steps back this way.
#[tauri::command]
pub(crate) async fn session_steps_before(hub: State<'_, Arc<Hub>>, session_id: String, from_ms: u64, before_ms: u64) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| steps_path(&h, &session_id).map(|p| steps::steps_before(&p, from_ms, before_ms)).unwrap_or_else(|| serde_json::json!([]))).await
}

/// A session's background work, all of it (the Background tab's Show earlier): read from its whole
/// transcript, each without its steps or output.
#[tauri::command]
pub(crate) async fn session_bg_history(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| steps_path(&h, &session_id).map(|p| steps::history(&p)).unwrap_or_else(|| serde_json::json!([]))).await
}

/// One piece of a session's earlier background work in full, from its history.
#[tauri::command]
pub(crate) async fn session_bg_helper(hub: State<'_, Arc<Hub>>, session_id: String, id: String) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| steps_path(&h, &session_id).map(|p| steps::history_helper(&p, &id)).unwrap_or(serde_json::Value::Null)).await
}

/// Opened steps: each one's full command or path and its output or diff.
#[tauri::command]
pub(crate) async fn step_detail(hub: State<'_, Arc<Hub>>, session_id: String, ids: Vec<String>) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| step_detail_for(&h, &session_id, &ids)).await
}

pub(crate) fn steps_for(h: &Hub, session_id: &str, version: u64) -> serde_json::Value {
    match steps_path(h, session_id) {
        Some(path) => {
            let mut v = steps::steps(&path, version);
            // Claude Code's cost isn't in its transcript: it's what its status line last said.
            if let (Some(meta), Some(cost)) = (v.get_mut("meta").filter(|m| m.is_object() && m["cost"].is_null()), h.session_cost(session_id)) {
                meta["cost"] = serde_json::json!(cost);
            }
            v
        }
        None => serde_json::json!({ "version": 0, "turns": [] }),
    }
}

pub(crate) fn step_detail_for(h: &Hub, session_id: &str, ids: &[String]) -> serde_json::Value {
    let ids: Vec<String> = ids.iter().take(60).cloned().collect();
    steps_path(h, session_id).map(|path| steps::detail(&path, &ids)).unwrap_or_else(|| serde_json::json!({}))
}

/// A session's MCP servers: every scope, with what it called through each (logs/mcp.rs).
#[tauri::command]
pub(crate) async fn mcp_for(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| mcp_for_session(&h, &session_id)).await?
}

/// Turn a server on or off for the session's folder; the fresh list comes back. The session has to
/// be restarted (mcp_restart) for Claude Code to notice.
#[tauri::command]
pub(crate) async fn mcp_set(hub: State<'_, Arc<Hub>>, session_id: String, name: String, on: bool) -> Result<serde_json::Value, String> {
    with_hub(&hub, move |h| mcp_set_for(&h, &session_id, &name, on)).await?
}

/// A folder's MCP servers before any session runs there (the + New session form): the folder's config
/// alone, no transcript. "~" stands for home.
#[tauri::command]
pub(crate) async fn mcp_for_folder(cwd: String) -> Result<serde_json::Value, String> {
    let cwd = expand_home(&cwd);
    blocking(move || crate::logs::mcp::for_new_session(&cwd)).await
}

/// Turn a server on or off for a folder (the + New session form): the session started there next loads it.
#[tauri::command]
pub(crate) async fn mcp_set_folder(cwd: String, name: String, on: bool) -> Result<serde_json::Value, String> {
    let cwd = expand_home(&cwd);
    blocking(move || { crate::logs::mcp::set_enabled(&cwd, &name, on)?; Ok(crate::logs::mcp::for_new_session(&cwd)) }).await?
}

/// New Desk's recent folders (#1192): of `folders` (paths on this Mac, `~` for home), the ones still there and not in
/// a temp folder ($TMPDIR, /tmp, /private/tmp), in their order. Never asked for another machine's paths.
#[tauri::command]
pub(crate) async fn folders_existing(folders: Vec<String>) -> Result<Vec<String>, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    blocking(move || still_here(&folders, &home, &std::env::temp_dir().to_string_lossy())).await
}

pub(crate) fn still_here(folders: &[String], home: &str, tmp: &str) -> Vec<String> {
    let tmp = tmp.trim_end_matches('/');
    // /tmp and /var on macOS are /private's: a folder is in a temp one by either name.
    let under = |p: &str, top: &str| !top.is_empty() && (p == top || p.starts_with(&format!("{top}/")));
    let temp = |p: &str| ["/tmp", "/private/tmp", tmp, tmp.strip_prefix("/private").unwrap_or(tmp), &format!("/private{tmp}")].iter().any(|t| under(p, t));
    folders.iter().filter(|f| {
        let full = match f.strip_prefix('~') { Some(rest) if !home.is_empty() => format!("{home}{rest}"), _ => f.to_string() };
        full.starts_with('/') && !temp(&full) && std::path::Path::new(&full).is_dir()
    }).cloned().collect()
}

/// + New's Folder field, as you type a path on this Mac: the folders in what you've typed so far whose name starts
/// with the rest ("~/development/cue-m": cue-mac, cue-mini), in the form you typed them ("~" kept). A hidden one
/// only when you typed its dot. Never for another machine's paths (those aren't on this Mac).
#[tauri::command]
pub(crate) async fn folders_under(typed: String) -> Result<Vec<String>, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    blocking(move || subfolders(&typed, &home, 12)).await
}

/// The project a folder belongs to (+ New's Project line): {name, own, how: "put"|"repo-says"|"repo"|
/// "folder", key (where putting it in a project keeps it)}. On another machine, by the folders you put in alone.
#[tauri::command]
pub(crate) async fn project_for_folder(folder: String, machine: Option<String>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let m = machine.unwrap_or_default();
        let folder = folder.trim().trim_end_matches('/').to_string();
        let folder = match (m.is_empty(), folder.strip_prefix('~'), std::env::var("HOME")) {
            (true, Some(rest), Ok(home)) => format!("{home}{rest}"),
            _ => folder,
        };
        if !folder.starts_with('/') {
            return Err("that isn't a folder".to_string());
        }
        if m.is_empty() {
            crate::logs::repos::first_look(&folder);
        }
        let (name, how) = crate::model::project_how(&folder, &m);
        Ok(serde_json::json!({ "name": name, "own": crate::model::own_project(&folder, &m), "how": how, "key": crate::model::put_key(&folder, &m) }))
    })
    .await?
}

pub(crate) fn subfolders(typed: &str, home: &str, most: usize) -> Vec<String> {
    let typed = typed.trim();
    let Some(cut) = typed.rfind('/') else { return vec![] };
    if !(typed.starts_with('/') || typed.starts_with("~/")) {
        return vec![];
    }
    let (dir, part) = typed.split_at(cut + 1);
    let real = match dir.strip_prefix('~') { Some(rest) => format!("{home}{rest}"), None => dir.to_string() };
    let part = part.to_lowercase();
    let mut names: Vec<String> = std::fs::read_dir(&real).into_iter().flatten().filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok().map(|n| (n, e.path())))
        .filter(|(n, _)| n.to_lowercase().starts_with(&part) && (part.starts_with('.') || !n.starts_with('.')))
        .filter(|(_, p)| p.is_dir())
        .map(|(n, _)| n)
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.into_iter().take(most).map(|n| format!("{dir}{n}")).collect()
}

fn expand_home(p: &str) -> String {
    let p = p.trim().trim_end_matches('/');
    match (p.strip_prefix("~"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

/// Restart a session so Claude Code loads its MCP servers again: parked, then resumed at once.
#[tauri::command]
pub(crate) async fn mcp_restart(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| mcp_restart_session(&h, &session_id)).await?
}

/// The folder a session's MCP config is read from: on this Mac only.
fn mcp_cwd(h: &Hub, session_id: &str) -> Result<model::Origin, String> {
    let o = h.session_origin(session_id).ok_or("Cue has no record of that session")?;
    if !o.machine.is_empty() {
        return Err("on another machine: change it there".into());
    }
    if o.harness != "claude" {
        return Err("only Claude Code sessions have MCP servers Cue can read".into());
    }
    if o.cwd.is_empty() {
        return Err("Cue doesn't know which folder it runs in".into());
    }
    Ok(o)
}

pub(crate) fn mcp_for_session(h: &Hub, session_id: &str) -> Result<serde_json::Value, String> {
    let o = mcp_cwd(h, session_id)?;
    let path = if o.transcript_path.is_empty() { steps_path(h, session_id).unwrap_or_default() } else { o.transcript_path.clone() };
    // With what the running session really has from each (connected, waiting for sign-in, failed).
    let v = crate::logs::mcp::for_session_id(&o.cwd, &path, session_id);
    Ok(crate::logs::mcp::with_live(v, &path, crate::live::started_ms(session_id)))
}

pub(crate) fn mcp_set_for(h: &Hub, session_id: &str, name: &str, on: bool) -> Result<serde_json::Value, String> {
    let o = mcp_cwd(h, session_id)?;
    crate::logs::mcp::set_enabled(&o.cwd, name, on)?;
    mcp_for_session(h, session_id)
}

/// Park, then resume right away: the same session (`claude --resume`), its conversation kept, with
/// the MCP servers as the config now says. Not mid-turn.
pub(crate) fn mcp_restart_session(h: &Arc<Hub>, session_id: &str) -> Result<String, String> {
    mcp_cwd(h, session_id)?;
    restart_with(h, session_id, true)
}

/// ⋯ → Restart session: stop its agent and resume the same conversation, so it picks up what it reads
/// only when it starts (new skills, MCP servers, settings). The same steps, and the same cover over its
/// pane, as a restart for its MCP servers. Any agent Cue can stop and resume, on this Mac or a machine.
#[tauri::command]
pub(crate) async fn restart_session(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| restart_session_now(&h, &session_id)).await?
}

/// What restart_session does (it waits on the agent: call it off the main thread).
pub(crate) fn restart_session_now(h: &Arc<Hub>, session_id: &str) -> Result<String, String> {
    let o = h.session_origin(session_id).ok_or("Cue has no record of that session")?;
    if !["claude", "codex", "pi"].contains(&o.harness.as_str()) || o.cwd.is_empty() {
        return Err("Cue can't stop and resume this one".to_string());
    }
    restart_with(h, session_id, false)
}

/// Stop a session and resume it, keeping any MCP servers it's pinned to (Claude Code on this Mac).
fn restart_with(h: &Arc<Hub>, session_id: &str, mcp: bool) -> Result<String, String> {
    if h.session_record(session_id).is_some_and(|s| s.state == "working") {
        return Err("it's mid-turn; try when it's idle".into());
    }
    let servers = crate::logs::mcp::read_selection(&crate::logs::mcp::selection_path(session_id)).map(|m| m.keys().cloned().collect());
    // What it starts with may have changed (that's often why it's restarted): its "/" commands are read again.
    if let Some(o) = h.session_origin(session_id) {
        crate::commands::reread(&o.cwd, &o.machine);
    }
    h.restart_begin(session_id, servers, mcp);
    let res = super::sessions::park(h, session_id).and_then(|_| {
        h.restart_step(session_id, "start");
        super::sessions::resume_parked_session(h, session_id, "")
    });
    if let Err(e) = &res {
        h.restart_end(session_id, Some(e));
        return res;
    }
    h.restart_step(session_id, "load");
    restart_ends_when_running(h.clone(), session_id.to_string());
    res
}

/// Its pane stays covered until its agent is running again: in Claude Code's list of running sessions
/// on this Mac, checked a few times a second, for 20 s at most. One on a machine isn't in that list: its
/// restart ends as soon as it's started there.
fn restart_ends_when_running(h: Arc<Hub>, session_id: String) {
    let here = h.session_origin(&session_id).is_some_and(|o| o.machine.is_empty() && o.harness == "claude");
    std::thread::spawn(move || {
        if here {
            crate::clock::within(20_000, 300, || live::listed_now(&session_id));
        }
        h.restart_end(&session_id, None);
    });
}

/// Run a session with just these MCP servers: its selection written (logs/mcp.rs), then restarted
/// with `--mcp-config <file> --strict-mcp-config`. The choice sticks: every later resume passes it too.
#[tauri::command]
pub(crate) async fn mcp_apply(hub: State<'_, Arc<Hub>>, session_id: String, names: Vec<String>) -> Result<String, String> {
    with_hub(&hub, move |h| mcp_apply_for(&h, &session_id, names)).await?
}

/// Back to the folder's servers: its selection dropped, then restarted without the flags.
#[tauri::command]
pub(crate) async fn mcp_apply_clear(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| mcp_apply_clear_for(&h, &session_id)).await?
}

pub(crate) fn mcp_apply_for(h: &Arc<Hub>, session_id: &str, names: Vec<String>) -> Result<String, String> {
    let o = mcp_cwd(h, session_id)?;
    if h.session_record(session_id).is_some_and(|s| s.state == "working") {
        return Err("it's mid-turn; try when it's idle".into());
    }
    let path = crate::logs::mcp::selection_path(session_id);
    let before = std::fs::read(&path).ok();
    let n = crate::logs::mcp::write_selection(&path, &crate::logs::mcp::definitions(&o.cwd), &names)?;
    // Not restarted (it couldn't be parked): the selection it had stays.
    if let Err(e) = turn_on_picked(h, &o, &names).and_then(|()| mcp_restart_session(h, session_id)) {
        let _ = match before { Some(b) => std::fs::write(&path, b), None => std::fs::remove_file(&path) };
        return Err(e);
    }
    Ok(match n {
        0 => "Restarted with no MCP servers".into(),
        1 => "Restarted with 1 MCP server".into(),
        n => format!("Restarted with {n} MCP servers"),
    })
}

/// `names`, picked for session `o`, on for it even where its project has one off (Claude Code would leave it out): a
/// hosted one is given its own switches as it starts; a terminal's only follows the project's, whose other sessions
/// keep it off.
fn turn_on_picked(h: &Hub, o: &model::Origin, names: &[String]) -> Result<(), String> {
    if o.hosted {
        return names.iter().try_for_each(|n| crate::hosted::claude_mcp::set(&o.session_id, n, true));
    }
    crate::logs::mcp::turn_on_picked(&o.cwd, names)?.iter().try_for_each(|n| h.mcp_others_keep(o, n, false))
}

pub(crate) fn mcp_apply_clear_for(h: &Arc<Hub>, session_id: &str) -> Result<String, String> {
    let o = mcp_cwd(h, session_id)?;
    if h.session_record(session_id).is_some_and(|s| s.state == "working") {
        return Err("it's mid-turn; try when it's idle".into());
    }
    let path = crate::logs::mcp::selection_path(session_id);
    let before = std::fs::read(&path).ok();
    if before.is_some() {
        std::fs::remove_file(&path).map_err(|e| format!("Couldn't remove {}: {e}", path.display()))?;
    }
    if o.hosted {
        use crate::hosted::claude_mcp::{keep, project};
        keep(session_id, project(&o.machine, &crate::logs::mcp::shared_folder(&o.machine, &o.cwd)))?;
    }
    if let Err(e) = mcp_restart_session(h, session_id) {
        if let Some(b) = before {
            let _ = std::fs::write(&path, b);
        }
        return Err(e);
    }
    Ok("Restarted with its folder's MCP servers".into())
}

/// A session's whole conversation as Cue logged it (search opens it, scrolled to the message you found).
#[tauri::command]
pub(crate) async fn session_log(session_id: String) -> Result<Vec<serde_json::Value>, String> {
    blocking(move || db::session_log(&session_id)).await
}

/// Earlier than Cue's log goes (a session from before Cue, or resumed): the conversation from the
/// session's Claude Code transcript, Pi log or Codex rollout (where its steps come from), the `limit` messages before
/// `before_ms`. Only when you ask for it. A session with no such file has nothing earlier (an empty page); a read that
/// failed is an error, so the chat doesn't take it for the start of the conversation.
#[tauri::command]
pub(crate) async fn transcript_page(hub: State<'_, Arc<Hub>>, session_id: String, before_ms: u64, limit: Option<usize>) -> Result<Vec<serde_json::Value>, String> {
    with_hub(&hub, move |h| transcript_page_of(transcript::find_claude(&session_id).or_else(|| steps_path(h, &session_id)), before_ms, limit)).await?
}

/// `transcript_page` from the file at `path` (None, or not written yet: the session has none, so nothing earlier).
pub(crate) fn transcript_page_of(path: Option<String>, before_ms: u64, limit: Option<usize>) -> Result<Vec<serde_json::Value>, String> {
    let Some(p) = path else { return Ok(vec![]) };
    // Read once, here, so a file that opens but can't be read (a folder, say) is an error too. A stray byte that isn't
    // UTF-8 is no error: it spoils only its own line, as everywhere a transcript is read (logs/transcript read_from).
    match std::fs::read(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("Couldn't read its conversation file: {e}")),
        Ok(bytes) => Ok(transcript::conversation_in(&p, &String::from_utf8_lossy(&bytes), before_ms, limit.unwrap_or(30).min(200))),
    }
}

/// Earlier messages for the chat, a page at a time as you scroll up: the `limit` before `before_ms`.
#[tauri::command]
pub(crate) async fn session_log_page(session_id: String, before_ms: u64, limit: Option<usize>) -> Result<Vec<serde_json::Value>, String> {
    blocking(move || db::session_log_page(&session_id, before_ms, limit.unwrap_or(30).min(200))).await
}

/// "Go to tab" in the Sessions view: also for a session Cue hasn't heard from (quiet, or Pi that only connected).
#[tauri::command]
pub(crate) async fn focus_live(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| go_to(h, &h.live_origin(&session_id).ok_or("that session is gone")?)).await?
}

/// "By the way": a side question about a Claude Code, Pi or Codex session, answered in a panel in Cue. The session
/// never sees it (Cue asks a copy of its conversation). An answer, or why there isn't one, never nothing.
#[tauri::command]
pub(crate) async fn btw(hub: State<'_, Arc<Hub>>, session_id: String, question: String) -> Result<String, String> {
    with_hub(&hub, move |h| crate::btw::ask_session(h, &session_id, &question)).await?
}

/// "Go to tab" for a session that has no card (a working one).
#[tauri::command]
pub(crate) async fn focus_session_id(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<String, String> {
    with_hub(&hub, move |h| go_to(h, &h.session_origin(&session_id).ok_or("that session is gone")?)).await?
}

#[cfg(test)]
mod subfolders_tests {
    use super::subfolders;

    #[test]
    fn the_folders_in_what_you_typed_that_start_with_the_rest_in_your_own_form() {
        let home = std::env::temp_dir().join(format!("cue-subfolders-{}", std::process::id()));
        for d in ["dev/cue-mini", "dev/cue-mac", "dev/Cue-Old", "dev/release", "dev/.hidden"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        std::fs::write(home.join("dev/cue-notes.txt"), "").unwrap();
        let h = home.to_string_lossy().into_owned();
        assert_eq!(subfolders("~/dev/cue-m", &h, 12), vec!["~/dev/cue-mac", "~/dev/cue-mini"]);
        assert_eq!(subfolders("~/dev/cue", &h, 12), vec!["~/dev/cue-mac", "~/dev/cue-mini", "~/dev/Cue-Old"]);
        assert_eq!(subfolders("~/dev/", &h, 2), vec!["~/dev/cue-mac", "~/dev/cue-mini"]);
        assert_eq!(subfolders("~/dev/.h", &h, 12), vec!["~/dev/.hidden"]);
        assert_eq!(subfolders(&format!("{h}/dev/rel"), &h, 12), vec![format!("{h}/dev/release")]);
        assert!(subfolders("dev/cue", &h, 12).is_empty());
        assert!(subfolders("~/nowhere/x", &h, 12).is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }
}

#[cfg(test)]
mod still_here_tests {
    use super::still_here;

    /// #1192: New Desk's recent folders keep only those still on this Mac, never one in a temp folder.
    #[test]
    fn recent_folders_still_here_and_not_in_a_temp_folder() {
        let home = std::env::temp_dir().join(format!("cue-still-here-{}", std::process::id()));
        std::fs::create_dir_all(home.join("dev/app")).unwrap();
        let h = home.to_string_lossy().into_owned();
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let asked = v(&["~/dev/app", "~/dev/gone", &format!("{h}/dev/app"), "/tmp/x", "/private/tmp", "relative"]);
        assert_eq!(still_here(&asked, &h, "/no-temp-here"), v(&["~/dev/app", &format!("{h}/dev/app")]));
        // In $TMPDIR (here, the folder `home` is in): left out though it's there.
        let tmp = home.parent().unwrap().to_string_lossy().into_owned();
        assert!(still_here(&asked, &h, &tmp).is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
