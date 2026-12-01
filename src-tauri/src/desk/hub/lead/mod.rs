//! A Desk's lead: picking one (a session of the project, or a new hosted one Cue starts), a new Desk with its lead,
//! taking the Desk on (sent the Desk with how a lead works), resuming a parked or ended one with it, and the lead
//! a hand-off carried on in. Writing to the lead: send.rs. The window's commands are in ipc/desk.rs.

mod send;
pub(crate) mod feed;
pub(crate) mod run;
mod item_lines;
pub(crate) mod block;
pub(crate) mod handoff;
pub(crate) mod cleanup;
pub(crate) mod checks;
pub(crate) mod lands;
pub(crate) mod stop_lead;
pub(crate) mod fits;

pub(crate) use send::{desk_send_cue, desk_send_images, desk_send_now, desk_send_with, held_yours_first, take_back_yours, DeskStart};
use send::desk_message;
use crate::hub::{Hub, StartOpts};
use std::sync::Arc;

/// `project`'s lead handed off (desk/hub/lead/handoff.rs): session `sid`, which carries on from its note, leads the Desk
/// from now, and is sent it with how a lead works (kept in Cue while it reads the note).
pub(crate) fn lead_carried_on(h: &Arc<Hub>, project: &str, sid: &str, name: &str) -> Result<(), String> {
    h.desk_put_lead(project, sid, name);
    let words = h.desk_handoff_words(project, sid, name);
    let (summary, failed) = h.desk_block(project, sid, &words, true, true);
    h.tell(sid, &desk_message(&summary, &words), crate::sessions::Kind::HandOff)?;
    h.desk_told(&failed);
    Ok(())
}

/// What a lead is told when it takes the Desk on.
fn hello(project: &str) -> String {
    format!("You run {project}'s Desk now. Say so in one line, then hand out anything not given out yet.")
}

pub(crate) fn desk_set_lead_with(h: &Arc<Hub>, project: &str, sid: Option<&str>, trust: bool) -> Result<serde_json::Value, String> {
    set_lead(h, project, sid, trust, None, crate::hosted::Agent::Claude)
}

pub(crate) fn desk_start_named(h: &Arc<Hub>, folder: &str, trust: bool, name: Option<&str>) -> Result<serde_json::Value, String> {
    desk_start_with_agent(h, folder, trust, name, crate::hosted::Agent::Claude)
}

/// Desk `id`'s default model set to `model` when one is picked (New Desk's Model, #1192): its lead starts on it, and
/// so do its new sessions. None (or "default" on a new Desk) keeps what it has: Claude Code's pick on a new one.
fn pick_model(id: &str, model: Option<&str>) -> Result<(), String> {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => crate::desk::model_pick::set_default(id, m).map(drop),
        None => Ok(()),
    }
}

/// The flag a new lead of Desk `project` starts with: the Desk's default model (#1192), else (Claude Code on Default)
/// the model the lead before it ran on (#1226), else none.
fn lead_model_flag(h: &Hub, project: &str, agent: crate::hosted::Agent) -> String {
    let model = if agent == crate::hosted::Agent::Claude { h.desk_start_model(project, "") } else { crate::desk::model_pick::default_of(project) };
    crate::desk::model_pick::flag(&model)
}

/// A new Desk for `folder` on `machine` (#1020; "" for this Mac), its lead started there. A Desk made on another
/// machine lands there unless you pick another machine in How work lands; its folder is never looked at here.
pub(crate) fn desk_start_on(h: &Arc<Hub>, machine: &str, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent) -> Result<serde_json::Value, String> {
    desk_start_on_model(h, machine, folder, trust, name, agent, None)
}

/// `desk_start_on` with the model picked in New Desk (#1192), None for none: the lead starts on it and the Desk keeps
/// it as its default.
pub(crate) fn desk_start_on_model(h: &Arc<Hub>, machine: &str, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent, model: Option<&str>) -> Result<serde_json::Value, String> {
    let machine = machine.trim();
    if machine.is_empty() {
        return desk_start_with_agent_model(h, folder, trust, name, agent, model);
    }
    let m = crate::machines::get(machine).ok_or_else(|| format!("Cue has no machine called {machine}"))?;
    let shown = crate::machines::display_name(&m.name);
    let folder = crate::desk::machine_pref::clean_folder(folder)?;
    // The project's top folder there: a Desk is made for a repository.
    let probe = format!("cd {} 2>/dev/null && git rev-parse --show-toplevel 2>/dev/null", crate::machines::remote_dir(&folder));
    let top = crate::safe_git::on_machine(&m.name, &probe).map_err(|e| format!("{shown} didn't answer ({e})"))?;
    let dir = top.lines().next().map(str::trim).filter(|t| t.starts_with('/')).map(str::to_string).ok_or_else(|| format!("{folder} on {shown} isn't a copy of a project"))?;
    let workspace = dir.rsplit('/').next().unwrap_or(&dir).to_string();
    let name = name.unwrap_or(&workspace).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 80 {
        return Err("a Desk needs a name of 1–80 characters".into());
    }
    let id = format!("desk-{}", crate::focus::new_session_id());
    let space = crate::desk::model::DeskSpace { id: id.clone(), name, project: workspace, folder: dir.clone(), machine_folders: Default::default(), machine: m.name.clone() };
    h.desk_put_space(space)?;
    // Its sessions there start in that folder too.
    crate::desk::machine_pref::remember(&id, &m.name, &dir);
    pick_model(&id, model)?;
    let r = start_lead_on(h, &id, trust, &m.name, dir, agent)?;
    Ok(serde_json::json!({ "id": id, "project": id, "sid": r }))
}

/// A new lead for Desk `project` started in `dir` on `machine`, as `set_lead` starts one here.
fn start_lead_on(h: &Arc<Hub>, project: &str, trust: bool, machine: &str, dir: String, agent: crate::hosted::Agent) -> Result<String, String> {
    h.desk_claim_start(project)?;
    let claim = DeskStart::new(h, project);
    let name = h.desk_lead_name(project);
    let (summary, _) = h.desk_summary(project, "", agent != crate::hosted::Agent::Claude);
    let message = desk_message(&summary, &hello(&h.desk_name(project)));
    let opts = StartOpts { trust, desk_lead: project.to_string(), machine: machine.to_string(), extra: lead_model_flag(h, project, agent), ..Default::default() };
    h.cue_says(&message, crate::sessions::Kind::HandOff);
    let started = crate::hub::start_hosted(h, agent, &dir, &message, &name, &opts, &[]).and_then(|v| v["session_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| "it started without a session id".into()));
    match &started {
        Ok(sid) => drop(claim.done(Ok(sid.clone()))),
        Err(_) => claim.back(),
    }
    started
}

pub(crate) fn desk_start_with_agent(h: &Arc<Hub>, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent) -> Result<serde_json::Value, String> {
    desk_start_with_agent_model(h, folder, trust, name, agent, None)
}

/// `desk_start_with_agent` with the model picked in New Desk (#1192), None for none.
pub(crate) fn desk_start_with_agent_model(h: &Arc<Hub>, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent, model: Option<&str>) -> Result<serde_json::Value, String> {
    let dir = expand_home(folder);
    if dir.is_empty() || !std::path::Path::new(&dir).is_dir() {
        return Err(format!("no such folder: {}", folder.trim()));
    }
    let dir = std::fs::canonicalize(&dir).map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    // Always a new Desk (#1183), even with a closed one on this folder: that one opens again only by its Reopen.
    let workspace = crate::model::project_at(&dir, "");
    let name = name.unwrap_or(&workspace).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 80 {
        return Err("a Desk needs a name of 1–80 characters".into());
    }
    let id = format!("desk-{}", crate::focus::new_session_id());
    let space = crate::desk::model::DeskSpace { id: id.clone(), name, project: workspace, folder: dir.clone(), machine_folders: Default::default(), machine: String::new() };
    h.desk_put_space(space)?;
    pick_model(&id, model)?;
    let result = set_lead(h, &id, None, trust, Some(dir), agent);
    let r = result?;
    Ok(serde_json::json!({ "id": id, "project": id, "sid": r["sid"] }))
}

/// Closed Desk `id` opened again (#1144), by New Desk's "Reopen <name>" on its folder (#1183): its items, chats and
/// settings as they were, its name kept, its lead back, here or on its machine. Its model stays its own unless `model`
/// is picked (#1192: `desk_reopen_closed_model`).
pub(crate) fn desk_reopen_closed(h: &Arc<Hub>, id: &str, trust: bool, agent: crate::hosted::Agent) -> Result<serde_json::Value, String> {
    desk_reopen_closed_model(h, id, trust, agent, None)
}

/// `desk_reopen_closed` with the model picked in New Desk (#1192), None to keep the Desk's own.
pub(crate) fn desk_reopen_closed_model(h: &Arc<Hub>, id: &str, trust: bool, agent: crate::hosted::Agent, model: Option<&str>) -> Result<serde_json::Value, String> {
    if !crate::desk::hub::core::close::is_closed(id) {
        return Err("that Desk isn't closed".into());
    }
    pick_model(id, model)?;
    let (folder, machine) = h.read(|st| st.desk.spaces.get(id).map(|d| (d.folder.clone(), d.machine.clone()))).unwrap_or_default();
    if machine.is_empty() {
        return reopen(h, id, trust, (!folder.is_empty()).then_some(folder), agent);
    }
    h.desk_reopen(id)?;
    let r = start_lead_on(h, id, trust, &machine, folder, agent)?;
    Ok(serde_json::json!({ "id": id, "project": id, "sid": r }))
}

/// Closed Desk `id` opened again (#1144): its pause lifted, and its last lead resumed with the Desk when it can be,
/// else a new one started in `dir`.
fn reopen(h: &Arc<Hub>, id: &str, trust: bool, dir: Option<String>, agent: crate::hosted::Agent) -> Result<serde_json::Value, String> {
    h.desk_reopen(id)?;
    let last = h.desk_lead_sid(id).filter(|sid| h.desk_lead_candidate(id, sid).is_ok());
    let r = match last.as_deref() {
        Some(sid) => set_lead(h, id, Some(sid), trust, None, agent).or_else(|_| set_lead(h, id, None, trust, dir, agent)),
        None => set_lead(h, id, None, trust, dir, agent),
    }?;
    Ok(serde_json::json!({ "id": id, "project": id, "sid": r["sid"] }))
}

fn expand_home(p: &str) -> String {
    let p = p.trim().trim_end_matches('/');
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

/// `desk_set_lead_with`, a new lead started in `dir` when given (else in a folder of the project's sessions).
fn set_lead(h: &Arc<Hub>, project: &str, sid: Option<&str>, trust: bool, dir: Option<String>, agent: crate::hosted::Agent) -> Result<serde_json::Value, String> {
    if project.trim().is_empty() {
        return Err("no project".into());
    }
    let picked = match sid {
        None => None,
        Some(sid) => {
            let (name, state) = h.desk_lead_candidate(project, sid)?;
            if h.desk_lead_sid(project).as_deref() == Some(sid) && state == "live" {
                return Ok(serde_json::json!({ "sid": sid }));
            }
            Some((sid, name, state))
        }
    };
    // Any change of lead claims the project first, and only then reads the lead it replaces: one change (or start,
    // or resume) at a time, so a change that fails never puts back a lead another one has replaced since.
    h.desk_claim_start(project)?;
    let claim = DeskStart::new(h, project);
    if let Some((sid, _, _)) = &picked {
        h.desk_claim_lead(project, sid)?;
    }
    let before = h.desk_lead(project);
    let made = match &picked {
        None => {
            let name = h.desk_lead_name(project);
            start(h, project, &name, trust, dir.clone(), agent).map(|sid| (sid, name))
        }
        Some((sid, name, state)) => take_on(h, project, sid, name, state).map(|_| (sid.to_string(), name.clone())),
    };
    match &made {
        Ok((sid, _)) => drop(claim.done(Ok(sid.clone()))),
        // It didn't come up, or wasn't told: the Desk keeps the lead it had, and the messages held meanwhile go to it.
        Err(_) => {
            h.desk_put_back_lead(project, before.clone());
            claim.back();
        }
    }
    let (sid, name) = made?;
    // The lead it replaces keeps what it holds, and is told it no longer runs the Desk.
    if let Some(old) = before.map(|l| l.sid).filter(|old| *old != sid && h.session_origin(old).is_some()) {
        let words = format!("You no longer run {}'s Desk: {name} does now. Keep on with the items you hold.", h.desk_name(project));
        if let Err(e) = h.tell(&old, &words, crate::sessions::Kind::Desk) {
            eprintln!("cue: desk: {project}'s last lead wasn't told it was replaced: {e}");
        }
    }
    Ok(serde_json::json!({ "sid": sid }))
}

/// Session `sid` (`name`, `state`: live, parked or ended) made `project`'s lead and sent the Desk with how a lead
/// works; a parked or ended one is resumed with it.
fn take_on(h: &Arc<Hub>, project: &str, sid: &str, name: &str, state: &str) -> Result<(), String> {
    h.desk_put_lead(project, sid, name);
    let hi = hello(&h.desk_name(project));
    let (summary, failed) = h.desk_block(project, sid, &hi, true, true);
    let message = desk_message(&summary, &hi);
    // Cue's hello, not your words (#836).
    h.cue_says(&message, crate::sessions::Kind::HandOff);
    match state {
        "live" => {
            h.tell(sid, &message, crate::sessions::Kind::HandOff)?;
        }
        "parked" => {
            resume(h, sid, &message)?;
        }
        _ => {
            let record = crate::hub::closed_record(h, sid)?;
            crate::hub::resume_record(h, record, &message)?;
        }
    }
    h.desk_told(&failed);
    Ok(())
}

/// Parked lead `sid` resumed with `message`; sent to it instead when it was running again already (Resume then only
/// takes it off Parked). Its id.
pub(super) fn resume(h: &Arc<Hub>, sid: &str, message: &str) -> Result<String, String> {
    match crate::hub::resume_parked_session(h, sid, message) {
        Ok(r) if r == crate::hub::ALREADY_RUNNING => h.tell(sid, message, crate::sessions::Kind::HandOff).map(|_| sid.to_string()),
        Ok(_) => Ok(sid.to_string()),
        Err(e) => Err(e),
    }
}

/// A new hosted lead for `project` named `name`, started in the project's folder with the Desk and a hello
/// (its instructions come with its system prompt): its id.
fn start(h: &Arc<Hub>, project: &str, name: &str, trust: bool, dir: Option<String>, agent: crate::hosted::Agent) -> Result<String, String> {
    let dir = dir.or_else(|| h.desk_folder(project)).ok_or_else(|| format!("no folder known for {project}: start a session there first"))?;
    // Claude receives the Desk instructions as a system prompt; other agents need them in the first message.
    let (summary, _) = h.desk_summary(project, "", agent != crate::hosted::Agent::Claude);
    let message = desk_message(&summary, &hello(&h.desk_name(project)));
    // On the Desk's default model (#1192), as its new sessions start.
    let opts = StartOpts { trust, desk_lead: project.to_string(), extra: lead_model_flag(h, project, agent), ..Default::default() };
    h.cue_says(&message, crate::sessions::Kind::HandOff);
    let started = crate::hub::start_hosted(h, agent, &dir, &message, name, &opts, &[])?;
    started["session_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| "it started without a session id".into())
}
