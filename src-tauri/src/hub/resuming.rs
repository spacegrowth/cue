//! Resuming and ending a session: a parked or closed one brought back (hosted by Cue, here or on its machine), and
//! Close. The window's commands are in ipc/sessions.rs and ipc/hosted.rs.

use super::Hub;
use crate::db;
use crate::logs::live;
use crate::model::Origin;
use crate::terminal::focus;
use std::sync::Arc;

/// What Resume says when the session was running again already: it only left Parked, and `message` wasn't sent.
pub(crate) const ALREADY_RUNNING: &str = "It's already running";

pub(crate) fn resume_parked_session(h: &Arc<Hub>, session_id: &str, message: &str) -> Result<String, String> {
    let p = h.parked(session_id).ok_or("it isn't parked any more")?;
    // Running again already (you resumed it in a terminal yourself): a second agent would share its
    // conversation. It's live, so it just leaves Parked. The registry read fresh: the list Cue keeps is
    // a tick old, so a session parked a moment ago (Restart, after an MCP change) would still be on it.
    live::refresh();
    if p.session.origin.machine.is_empty() && live::claude().iter().any(|q| q.session_id == session_id) {
        h.take_parked(session_id);
        return Ok(ALREADY_RUNNING.into());
    }
    resume_record(h, p, message)
}

pub(crate) const CLOSED_DAYS: u64 = 30;

pub(crate) const CLOSED_MAX: usize = 30;

/// A closed session's saved record, if it can be brought back: ended, not live again, an agent Cue resumes.
pub(crate) fn closed_record(h: &Hub, session_id: &str) -> Result<crate::sessions::Parked, String> {
    if h.session_origin(session_id).is_some() || live::claude().iter().any(|q| q.session_id == session_id) {
        return Err("it's running again".into());
    }
    let (ended_ms, session) = db::ended_session(session_id).ok_or("Cue has no record of that session")?;
    focus::resume_line_for(&session.origin.harness, &session.origin.cwd, session_id)?;
    Ok(crate::sessions::Parked { parked_ms: ended_ms, session })
}

/// The work behind Resume, for a parked or a closed session: hosted by Cue, here or on its machine. One that ran in a
/// terminal comes back hosted too, its conversation picked up by its id.
pub(crate) fn resume_record(h: &Hub, mut p: crate::sessions::Parked, message: &str) -> Result<String, String> {
    let o = &p.session.origin;
    // A hosted one's messages it hadn't read when it was ended: its host let them go with it, so they go again (#1361).
    let unread: Vec<crate::model::Exchange> = if o.hosted { p.session.thread.iter().filter(|e| e.role == "you" && e.pending).cloned().collect() } else { vec![] };
    if !o.hosted {
        p.session.origin = Origin { session_id: o.session_id.clone(), harness: o.harness.clone(), cwd: o.cwd.clone(), transcript_path: o.transcript_path.clone(), machine: o.machine.clone(), hosted: true, ..Default::default() };
        let had_chat = !p.session.thread.is_empty();
        find_conversation(&mut p.session.origin, had_chat)?;
    }
    resume_hosted(h, p, &unread, message)
}

/// A terminal session's Claude Code conversation on this Mac, where it really is: its saved path when that's there, else found by its
/// id under Claude's projects (an old terminal session saved without a path, or one whose folder changed after it
/// started), resumed from the folder Claude keeps it under. Err when it's gone and there was a chat: resuming
/// would start it empty under the old name.
fn find_conversation(o: &mut Origin, had_chat: bool) -> Result<(), String> {
    if o.harness != "claude" || !o.machine.is_empty() || std::path::Path::new(&o.transcript_path).is_file() {
        return Ok(());
    }
    let sid = o.session_id.clone();
    let expected = live::claude_transcript_path(&o.cwd, &sid);
    if expected.is_file() {
        o.transcript_path = expected.to_string_lossy().into_owned();
        return Ok(());
    }
    let file = format!("{sid}.jsonl");
    let found = std::fs::read_dir(live::claude_projects_dir()).ok().and_then(|dirs| dirs.flatten().map(|d| d.path().join(&file)).find(|p| p.is_file()));
    let Some(path) = found else {
        return if had_chat { Err("Claude Code no longer has its conversation, so it would start empty".into()) } else { Ok(()) };
    };
    // Claude resumes a conversation from the folder it keeps it under: the saved folder if that's the one, else the
    // first folder the conversation itself says it ran in that is.
    let kept_under = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let is_it = |cwd: &str| std::path::Path::new(cwd).is_dir() && live::claude_transcript_path(cwd, &sid) == path;
    if !is_it(&o.cwd) {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let said = text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?.get("cwd")?.as_str().map(str::to_string));
        if let Some(cwd) = said.into_iter().find(|c| is_it(c)) {
            o.cwd = cwd;
        } else {
            eprintln!("cue: resume {sid}: its conversation is under {kept_under}, no folder found for it; resumed from {}", o.cwd);
        }
    }
    o.transcript_path = path.to_string_lossy().into_owned();
    Ok(())
}

/// The work behind Close. Blocking: it ends a process and closes a tab.
pub(crate) fn end_session(h: &Arc<Hub>, session_id: &str) -> Result<String, String> {
    let session_id = session_id.to_string();
    {
        h.closable(&session_id)?;
        // A brand-new Codex's marker (#1713) goes with it: nothing of it is left to ask. The mode it was started with
        // stays: a closed session can be reopened (it goes only when the session is deleted, `purge`).
        crate::hosted::forget_codex_new(&session_id);
        // Its machine can't be reached: nothing to end there now; it's taken out of Cue.
        if h.unreachable(&session_id) {
            // A hosted one's log copy (its ssh here) ends with it.
            h.stop_log_copy(&session_id);
            h.forget(&session_id);
            return Ok("Removed from Cue (its machine can't be reached)".into());
        }
        end_and_close(h, &session_id)
    }
}

/// End a session's agent and close its tab.
fn end_and_close(h: &Hub, session_id: &str) -> Result<String, String> {
    let origin = h.live_origin(session_id).ok_or("that session is gone")?;
    if origin.hosted {
        return close_hosted(h, origin);
    }
    // On this Mac, the agent's process. On a machine, there is no pid here (it runs there): its
    // pane is ended on the machine instead.
    if origin.machine.is_empty() {
        let pid = origin.agent_pid.or_else(|| live::claude().into_iter().find(|q| q.session_id == session_id).map(|q| q.pid)).unwrap_or(0);
        focus::end_agent(pid)?;
    } else {
        focus::end_machine_agent(&origin)?;
    }
    Ok(match focus::close_tab(&origin) {
        Ok(t) => format!("Closed its {t}"),
        // Many tabs close by themselves when the agent they run exits.
        Err(e) if e.contains("is gone") || e.contains("couldn't find") => "Ended it; its tab closed with it".into(),
        Err(e) => format!("Ended it ({e})"),
    })
}

/// Close, for a hosted session: its Claude closed (its conversation kept), then its end, as a terminal
/// session's SessionEnd hook reports it.
pub(crate) fn close_hosted(h: &Hub, origin: Origin) -> Result<String, String> {
    h.close_agent(&origin.session_id);
    h.event(origin, "ended", String::new(), vec![], "");
    Ok("Closed it".into())
}

/// Resume a parked or closed hosted session: hosted again, on the model it last used and its MCP
/// selection, its record back. `unread`, the messages of yours it hadn't read when it was ended (⋯ → Restart session
/// parks and resumes it), go to it first, in order, once each: ending it let its host's inbox go, so nothing else
/// brings them, and the first turn it starts would be taken for theirs (#1361). Then `message` (Resume & send).
pub(crate) fn resume_hosted(h: &Hub, p: crate::sessions::Parked, unread: &[crate::model::Exchange], message: &str) -> Result<String, String> {
    let o = Origin { agent_pid: None, ..p.session.origin.clone() };
    let sid = o.session_id.clone();
    let shown = crate::machines::display_name(&o.machine);
    // It ran on a machine and runs on this Mac now: one conversation, never two copies of it on two machines.
    if !o.machine.is_empty() && live::claude().iter().any(|q| q.session_id == sid) {
        return Err(format!("it's running on this Mac already, so it wasn't started on {shown} too"));
    }
    let woken = h.resume_hosted_as(&o).map_err(|e| where_it_ran(&o.machine, e))?;
    // A closed Desk's lead brought back opens its Desk again (#1218): only once it runs, so one that couldn't start
    // (its machine away) leaves the Desk closed and what it held back still held.
    h.desk_reopen_led_by(&sid);
    // One still kept for it goes before what you send with Resume, as before anything you send (send.rs `kept_first`).
    let kept = p.session.held.is_some();
    h.unparked(p, woken, if kept { "" } else { message.trim() });
    h.send_unread_again(&sid, unread);
    if kept && !message.trim().is_empty() {
        h.send_to_session(&sid, message.trim(), &[], false)?;
    } else if !message.trim().is_empty() {
        h.hosted_for(&sid).send(&sid, message.trim())?;
    }
    Ok(if o.machine.is_empty() { "Resumed, hosted in Cue".into() } else { format!("Resumed, hosted in Cue on {shown}") })
}

/// Why a session didn't start on `machine`, where it ran ("" for this Mac: `e` as it is), naming that machine (#2093):
/// it can't be reached, or what went wrong there.
fn where_it_ran(machine: &str, e: String) -> String {
    if machine.is_empty() {
        return e;
    }
    let name = crate::machines::display_name(machine);
    if crate::machines::listing::out_of_reach(&e) { format!("can't reach {name}, where it ran, so nothing was started ({e})") } else { format!("on {name}, where it ran: {e}") }
}
