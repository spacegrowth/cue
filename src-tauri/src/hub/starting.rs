//! Starting a session: + New (hosted by Cue, here or on a machine), and the new sessions Cue starts itself (a Desk's
//! lead, a hand-off's next session, a fork: `StartOpts::fork_of`). The window's commands are in ipc/sessions.rs and
//! ipc/hosted.rs.

use super::{Hub, HostedStart};
use crate::hosted::{Agent, Start};
use crate::logs::live;
use crate::model::{self, Origin};
use crate::terminal::focus;
use std::sync::Arc;

/// The work behind "+ New session": `agent` started hosted in `cwd`. Blocking: it waits for the agent to start.
pub(crate) fn start_session(h: &Arc<Hub>, agent: &str, cwd: &str, message: &str, name: &str) -> Result<serde_json::Value, String> {
    start_session_with(h, agent, cwd, message, name, &StartOpts::default())
}

/// What + New session can choose beyond the folder: where it runs (None: Settings' default), how much it
/// may do without asking, and any extra flags.
#[derive(Default)]
pub(crate) struct StartOpts {
    /// Ignored: every session starts hosted. Kept until the window stops sending it.
    #[allow(dead_code)]
    pub tmux: Option<bool>,
    pub perm: String,
    pub extra: String,
    /// A machine from + New → Machine to run it on (empty: this Mac): hosted by cue-host there.
    pub machine: String,
    /// The MCP servers it runs with (a Claude Code session on this Mac): written as its selection
    /// (logs/mcp.rs) under the id Cue picks, and passed as `--mcp-config <file> --strict-mcp-config`.
    /// None: whatever its folder has on.
    pub mcp: Option<Vec<String>>,
    /// Images with the first message (pasted or dropped into its box): saved, their paths typed after it.
    pub images: Vec<model::Upload>,
    /// Ignored: every session starts hosted by Cue, with no terminal. Kept until its callers stop setting it.
    #[allow(dead_code)]
    pub hosted: bool,
    /// You said you trust the folder (Cue asked, as Claude Code's terminal would: `trusted` below).
    pub trust: bool,
    /// The project whose Desk it starts as the lead of (desk/): it starts with the Desk's instructions. "" for any
    /// other.
    pub desk_lead: String,
    /// The Claude Code session it starts as a fork of (Fork): its conversation copied under the new id
    /// (`--resume <it> --fork-session`), its MCP selection with it. "" for a new conversation.
    pub fork_of: String,
    /// The folder on this Mac of the project a session on a machine works for (a Desk item's, #1257), whose allowed
    /// commands go with it (machine_rules.rs). "": found from the session (its Desk), as on a restart.
    pub rules_from: String,
}

pub(crate) fn start_session_with(h: &Arc<Hub>, agent: &str, cwd: &str, message: &str, name: &str, opts: &StartOpts) -> Result<serde_json::Value, String> {
    // Every session Cue starts is hosted, here or on a machine (cue-host there): no terminal.
    let hosted = Agent::named(agent).ok_or("Cue starts Claude Code, Pi and Codex")?;
    let saved = crate::uploads::save(&opts.images)?;
    if !opts.machine.is_empty() {
        return start_hosted(h, hosted, cwd.trim(), message, name, opts, &saved);
    }
    let dir = cwd.trim();
    let dir = if let Some(rest) = dir.strip_prefix("~") { format!("{}{rest}", std::env::var("HOME").unwrap_or_default()) } else { dir.to_string() };
    if !std::path::Path::new(&dir).is_dir() {
        return Err(format!("{dir} isn't a folder"));
    }
    start_hosted(h, hosted, &dir, message, name, opts, &saved)
}

/// + New session, hosted: `agent` started by Cue in `dir` with no terminal, its first message (and images)
/// handed to it once it's up. Its id is known when it has started (Cue's pick, or Codex's), so the session is in
/// Active at once.
pub(crate) fn start_hosted(h: &Arc<Hub>, agent: Agent, dir: &str, message: &str, name: &str, opts: &StartOpts, saved: &[crate::uploads::Saved]) -> Result<serde_json::Value, String> {
    // A Codex fork opens as a copy of its conversation (`thread/fork`); Claude Code and Pi fork by their arguments.
    let start = match Start::fresh() {
        Start::New(id) if agent == Agent::Codex && !opts.fork_of.is_empty() => Start::Fork { id, from: opts.fork_of.clone() },
        fresh => fresh,
    };
    let sid = start.session_id().to_string();
    let (mut args, model) = model_apart(agent, flag_words(&opts.extra)?);
    fork_selection(agent, opts, &sid, &mut args)?;
    let (dir, transcript_path, machine_trusts) = where_it_runs(agent, dir, opts, &sid, &mut args)?;
    trusted_or_asked(agent, opts, &dir, machine_trusts)?;
    if agent == Agent::Claude {
        super::mcp::new_session(&opts.machine, &dir, &sid, &opts.fork_of, opts.mcp.as_deref())?;
    }
    let origin = Origin { session_id: sid.clone(), harness: agent.program().into(), cwd: dir, transcript_path, hosted: true, machine: opts.machine.clone(), ..Default::default() };
    let fork_from = name_and_fork(agent, &origin, opts, name, &mut args);
    pi_model(agent, opts, &mut args)?;
    if agent == Agent::Claude && !opts.machine.is_empty() && !opts.rules_from.is_empty() {
        super::machine_rules::add_settings(&mut args, &super::machine_rules::for_machine(Some(std::path::Path::new(&opts.rules_from))).allow);
    }
    let origin = run_started(h, &origin, start, opts, HostedStart { permissions: opts.perm.clone(), args, model }, fork_from.as_deref(), name)?;
    let sid = origin.session_id.clone();
    let on_machine = (agent == Agent::Claude && !opts.machine.is_empty()).then(|| origin.clone());
    first_message(h, origin, name, message, saved)?;
    // On a machine, whether Claude Code there trusts the folder (machine_trust.rs): read once it has started.
    if let Some(o) = on_machine {
        h.later(0, move |h| h.machine_trust_check(&o));
    }
    let where_ = if opts.machine.is_empty() { "runs in Cue".to_string() } else { format!("runs in Cue on {}", crate::machines::display_name(&opts.machine)) };
    Ok(serde_json::json!({ "session_id": sid, "detail": format!("Started {}, {where_}", agent.name()) }))
}

/// A fork's MCP selection: Claude Code keeps a copy of its own (unless one was picked for it), passed in `args`.
/// Nothing for a new conversation.
fn fork_selection(agent: Agent, opts: &StartOpts, sid: &str, args: &mut Vec<String>) -> Result<(), String> {
    // Pi and Codex have no MCP selection of Cue's to copy.
    if opts.fork_of.is_empty() || agent != Agent::Claude {
        return Ok(());
    }
    let (was, now) = (crate::logs::mcp::selection_path(&opts.fork_of), crate::logs::mcp::selection_path(sid));
    if opts.machine.is_empty() && opts.mcp.is_none() && was.exists() && std::fs::copy(&was, &now).is_ok() {
        args.extend(crate::logs::mcp::flags_for(&now));
    }
    Ok(())
}

/// The folder it runs in and the conversation file Cue can name for it now: on this Mac with any MCP selection
/// written and passed in `args`, or on a machine (then also whether it's inside the folder you trust there).
fn where_it_runs(agent: Agent, dir: &str, opts: &StartOpts, sid: &str, args: &mut Vec<String>) -> Result<(String, String, bool), String> {
    if !opts.machine.is_empty() {
        return on_machine(&opts.machine, agent, dir, sid);
    }
    // An MCP selection is Claude Code's (Pi has no MCP servers of its own), and this Mac's: a machine's agent
    // has the servers set up there.
    if let Some(names) = opts.mcp.as_ref().filter(|_| agent == Agent::Claude) {
        let path = crate::logs::mcp::selection_path(sid);
        crate::logs::mcp::write_selection(&path, &crate::logs::mcp::definitions(dir), names)?;
        args.extend(crate::logs::mcp::flags_for(&path));
    }
    // Claude Code's conversation is a file Cue can name now; Pi's is named by Pi when it starts.
    Ok((dir.to_string(), if agent == Agent::Claude { live::claude_transcript_path(dir, sid).to_string_lossy().into_owned() } else { String::new() }, false))
}

/// Claude Code in a folder it isn't trusted in: an error that asks you (UNTRUSTED), or trusted now if you said so.
/// Never asked in a folder inside the one you trust on its machine (`machine_trusts`, machines/settings.rs).
fn trusted_or_asked(agent: Agent, opts: &StartOpts, dir: &str, machine_trusts: bool) -> Result<(), String> {
    if agent == Agent::Claude && !machine_trusts && !trusted(&opts.machine, dir) {
        if !opts.trust {
            return Err(format!("{UNTRUSTED}{dir}"));
        }
        trust(&opts.machine, dir)?;
    }
    Ok(())
}

/// Its name and fork in `args`. A fork copies the first written conversation it comes from (a fork not yet written
/// is followed back), and has its name for Claude Code's own list too (/resume), as a fork in a terminal had it.
/// The conversation it forks from, if it's a fork.
fn name_and_fork(agent: Agent, origin: &Origin, opts: &StartOpts, name: &str, args: &mut Vec<String>) -> Option<String> {
    // Codex takes neither on its line: a fork opens as a copy of its conversation (Start::Fork, `thread/fork`), and its
    // name (a new one's or a fork's) goes as Codex's own `thread/name/set` once it's open (first_message).
    if agent == Agent::Codex {
        return None;
    }
    // Pi writes a fork's conversation as it starts (`--fork <id>`, under the new `--session-id`), so there's never an
    // unwritten fork to follow back or note.
    if agent == Agent::Pi && !opts.fork_of.is_empty() {
        args.extend(["--fork".to_string(), opts.fork_of.clone()]);
        if !name.trim().is_empty() {
            args.extend(["--name".to_string(), name.trim().to_string()]);
        }
        return None;
    }
    let fork_from = (!opts.fork_of.is_empty()).then(|| super::hosted::fork_source(origin, opts.fork_of.clone()));
    if let Some(from) = &fork_from {
        args.extend(["--resume".to_string(), from.clone(), "--fork-session".to_string(), "-n".to_string(), name.to_string()]);
    } else if matches!(agent, Agent::Claude | Agent::Pi) && !name.trim().is_empty() {
        // Its name in the agent's own list from the start, as + New in a terminal gave it (`claude -n`, `pi --name`).
        args.extend([if agent == Agent::Pi { "--name" } else { "-n" }.to_string(), name.trim().to_string()]);
    }
    fork_from
}

/// A Pi with no model picked (+ New's Model row, its flags, the Desk's) starts on the one `start_model` gives: Pi's own
/// default unless that's a Claude model (#1680, #1709). Err: no model to start on where it runs, saying how to set Pi up.
fn pi_model(agent: Agent, opts: &StartOpts, args: &mut Vec<String>) -> Result<(), String> {
    if agent != Agent::Pi || crate::hosted::pi_models::picked(args) {
        return Ok(());
    }
    let m = crate::hosted::pi_models::start_model(&opts.machine)?;
    args.extend(["--model".to_string(), m]);
    Ok(())
}

/// The agent started hosted, a Desk's lead noted as starting first and as its member under the id it ended up
/// with; a fork kept as one. What it runs as (Codex picks its own id).
fn run_started(h: &Arc<Hub>, origin: &Origin, start: Start, opts: &StartOpts, with: HostedStart, fork_from: Option<&str>, name: &str) -> Result<Origin, String> {
    let sid = &origin.session_id;
    if !opts.desk_lead.is_empty() {
        h.desk_lead_starting(&opts.desk_lead, sid, name);
    }
    let started = h.run_hosted(origin, start, &with);
    let origin = match started {
        Ok(origin) => origin,
        Err(e) => {
            if !opts.desk_lead.is_empty() { let _ = h.desk_set_member(&opts.desk_lead, sid, false); }
            return Err(e);
        }
    };
    // A fork is kept as one only once it has started: a start that failed leaves nothing behind.
    if let Some(from) = fork_from {
        super::hosted::note_fork(sid, from, name);
    }
    if !opts.desk_lead.is_empty() && origin.session_id != *sid {
        // Codex assigns its own ID when the thread opens. Replace the provisional lead and membership before
        // recording or messaging the session, so the Desk points to the session that actually exists.
        h.desk_put_lead(&opts.desk_lead, &origin.session_id, name);
        h.desk_set_member(&opts.desk_lead, sid, false)?;
    }
    Ok(origin)
}

/// The started session in Active under its name, and its first message (and images) handed to it.
fn first_message(h: &Arc<Hub>, origin: Origin, name: &str, message: &str, saved: &[crate::uploads::Saved]) -> Result<(), String> {
    let sid = origin.session_id.clone();
    let codex = origin.harness == "codex";
    h.started(origin, "", &[]);
    // Codex takes no name on its command line (Claude Code's `-n`, Pi's `--name`): it's given + New's name (or a
    // fork's) here, once, now that its thread is open, the way a rename gives it one, without a rename's Desk side
    // effect. A name it didn't take shows in the chat's rename notice (`name_new_told`); the session starts anyway.
    if codex && !name.trim().is_empty() {
        if let Err(e) = h.name_new_told(&sid, name) {
            eprintln!("cue: Codex {sid} didn't take its name: {e}");
        }
    } else {
        h.name_new(&sid, name);
    }
    if !message.trim().is_empty() || !saved.is_empty() {
        // Under its typing gate (no lock held here): a reply sent meanwhile waits for this one.
        h.send_to_hosted(&sid, message, saved, false)?;
    }
    Ok(())
}

/// What + New is told when Claude Code hasn't been trusted in a folder: the window asks you, and starts it again with
/// `trust` if you say so. Followed by the folder.
pub(crate) const UNTRUSTED: &str = "untrusted folder: ";

/// Whether Claude Code may be hosted in `dir` (on `machine`) without asking. In its terminal Claude Code asks "Do you
/// trust the files in this folder?" before it runs anything there (a folder's own settings can run commands); hosted,
/// it never asks, so Cue does: a folder you trusted in Claude Code on this Mac, or once in Cue (`hosted.trusted`).
fn trusted(machine: &str, dir: &str) -> bool {
    trusted_with(&crate::config::load(), machine, dir, || focus::claude_trusts(dir))
}

/// `trusted`, from Settings `c` and whether Claude Code trusts the folder on this Mac (asked only for one here).
fn trusted_with(c: &serde_json::Value, machine: &str, dir: &str, claude_trusts: impl FnOnce() -> bool) -> bool {
    (machine.is_empty() && claude_trusts()) || trusted_list(c).contains(&trust_key(machine, dir))
}

/// You trust `dir` (on `machine`) for hosting: kept in Settings (`hosted.trusted`).
fn trust(machine: &str, dir: &str) -> Result<(), String> {
    let key = trust_key(machine, dir);
    crate::config::update_with("hosted.trusted", |c| {
        let mut all = trusted_list(c);
        if !all.contains(&key) {
            all.push(key);
        }
        Ok((Some(serde_json::json!(all)), ()))
    })
}

fn trusted_list(c: &serde_json::Value) -> Vec<String> {
    c.pointer("/hosted/trusted").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

/// How a folder is kept in the list: its path, after its machine's name on a machine.
fn trust_key(machine: &str, dir: &str) -> String {
    let dir = dir.trim_end_matches('/');
    if machine.is_empty() { dir.to_string() } else { format!("{machine}:{dir}") }
}

/// A session's folder on machine `name` (`dir` as you typed it: `~` is your home there), as its full path there, and
/// for Claude Code the copy on this Mac of where its conversation will be (machines/log_mirror.rs: copied as it's written,
/// so the chat reads it as it would a local one), and whether its real path is inside the folder you trust there (told
/// in the same trip). Says so when the folder isn't there.
fn on_machine(name: &str, agent: Agent, dir: &str, sid: &str) -> Result<(String, String, bool), String> {
    let m = crate::machines::get(name).ok_or(format!("{name} isn't one of your machines (+ New → Machine)"))?;
    let root = crate::machines::settings::trusted_root_line(&m);
    let said = crate::machines::run(&m.host, &format!("cd {} 2>/dev/null || {{ echo NODIR; exit 0; }}; pwd; pwd -P; printf '%s\\n' \"${{CLAUDE_CONFIG_DIR:-$HOME/.claude}}\"; {root}", crate::machines::remote_dir(dir)))?;
    let l: Vec<&str> = said.lines().map(str::trim).collect();
    if l.first() == Some(&"NODIR") || l.len() < 3 {
        return Err(format!("{dir} isn't a folder on {}", m.name));
    }
    let transcript = if agent == Agent::Claude { crate::machines::log_mirror::local_copy(&m, &format!("{}/projects/{}/{sid}.jsonl", l[2], live::claude_project_folder(l[1]))) } else { String::new() };
    let trusts = l.get(3).is_some_and(|root| crate::machines::settings::within(root, l[1]));
    Ok((l[0].to_string(), transcript, trusts))
}

/// Codex takes its model in what Cue sends it, not as an argument: `--model x` / `-m x` taken out of + New's flags
/// for it (the rest, its own settings as `-c key=value`, go on its command line). Other agents keep theirs.
fn model_apart(agent: Agent, words: Vec<String>) -> (Vec<String>, Option<String>) {
    if agent != Agent::Codex {
        return (words, None);
    }
    let (mut rest, mut model) = (vec![], None);
    let mut it = words.into_iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--model" | "-m" => model = it.next(),
            _ => match w.strip_prefix("--model=") {
                Some(m) => model = Some(m.to_string()),
                None => rest.push(w),
            },
        }
    }
    (rest, model)
}

/// + New's extra flags, as the arguments they are. Taken word by word: a hosted session's Claude gets them
/// as arguments, with no shell to read quotes, so a quoted flag is refused rather than passed in pieces.
/// SHORTCUT: no quoting at all, fine for the flags + New is used with (--model, --effort); read them with a
/// shell-words parser if a quoted value (a system prompt) is ever wanted for a hosted session.
fn flag_words(extra: &str) -> Result<Vec<String>, String> {
    if extra.contains(['"', '\'', '\\']) {
        return Err("a session in Cue takes flags without quotes for now: start it in a terminal for that".into());
    }
    Ok(extra.split_whitespace().map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::{flag_words, trust_key, trusted_with};
    use serde_json::json;

    #[test]
    fn claude_code_is_hosted_without_asking_only_where_you_trusted_the_folder() {
        let none = json!({});
        assert!(trusted_with(&none, "", "/w/app", || true), "trusted in Claude Code on this Mac");
        assert!(!trusted_with(&none, "", "/w/app", || false));
        assert!(!trusted_with(&none, "box", "/w/app", || panic!("Claude Code's own trust here says nothing of a machine")));
        let kept = json!({ "hosted": { "trusted": [trust_key("", "/w/app/"), trust_key("box", "/srv/app")] } });
        assert!(trusted_with(&kept, "", "/w/app", || false), "trusted once in Cue (a trailing / or not)");
        assert!(trusted_with(&kept, "box", "/srv/app", || false));
        assert!(!trusted_with(&kept, "other", "/srv/app", || false), "the same path on another machine is another folder");
        assert!(!trusted_with(&kept, "", "/w/app/sub/../../evil", || false));
    }

    #[test]
    fn flags_are_taken_word_by_word_and_quoted_ones_are_refused() {
        assert_eq!(flag_words(" --model opus  --verbose ").unwrap(), vec!["--model", "opus", "--verbose"]);
        assert!(flag_words("--append-system-prompt 'be brief'").is_err());
    }
}
