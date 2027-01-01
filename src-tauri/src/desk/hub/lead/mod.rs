//! A Desk's lead: picking one (a session of the project, or a new hosted one Cue starts), a new Desk with its lead,
//! taking the Desk on (sent the Desk with how a lead works), resuming a parked or ended one with it, and the lead
//! a hand-off carried on in. Writing to the lead: send.rs. The window's commands are in ipc/desk.rs.

mod send;
mod ask_offer;
pub(crate) mod feed;
pub(crate) mod run;
pub(crate) mod new_start;
pub(crate) mod start_there;
pub(crate) mod work_names;
mod item_lines;
pub(crate) mod block;
pub(crate) mod handoff;
pub(crate) mod cleanup;
pub(crate) mod checks;
pub(crate) mod lands;
pub(crate) mod machine_add;
pub(crate) mod stop_lead;
pub(crate) mod fits;
pub(crate) mod inbox;
pub(crate) mod inbox_rule;
pub(crate) mod notify;
pub(crate) mod desk_done;
pub(crate) mod desk_stand;
pub(crate) mod desk_when;
mod desk_tell_pick;
pub(crate) mod risk_inbox;
pub(crate) mod lead_place;
pub(crate) mod lands_place;
pub(crate) mod lead_trust;
pub(crate) mod lead_guard;
mod lead_shell;

pub(crate) use send::{desk_send_cue, desk_send_images, desk_send_now, desk_send_with, held_yours_first, take_back_yours, DeskStart};
use send::desk_message;
use crate::hub::{Hub, StartOpts};
use std::sync::Arc;

/// `project`'s lead handed off (desk/hub/lead/handoff.rs): session `sid`, which carries on from its note, leads the Desk
/// from now, and is sent it with how a lead works (kept in Cue while it reads the note).
pub(crate) fn lead_carried_on(h: &Arc<Hub>, project: &str, sid: &str, name: &str) -> Result<(), String> {
    hello_keep(project, None);
    h.desk_put_lead(project, sid, name);
    let words = h.desk_handoff_words(project, sid, name);
    let (summary, failed) = h.desk_block(project, sid, &words, true, true);
    h.tell(sid, &desk_message(&summary, &words), crate::sessions::Kind::HandOff)?;
    h.desk_told(&failed);
    Ok(())
}

/// A new Desk's hello (#1263), kept from the moment its first lead is told it: the window shows it in the lead's chat
/// at once, as the lead's, until the lead's own first reply (the same words) is there. Forgotten when another lead
/// takes the Desk on.
fn hellos() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static HELLOS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    HELLOS.get_or_init(Default::default)
}

/// Desk `project`'s hello while its first lead hasn't been replaced (desk_view's `hello`), else None.
pub(crate) fn hello_shown(project: &str) -> Option<String> {
    crate::locking::lock(hellos(), "desk: new Desk hellos").get(project).cloned()
}

fn hello_keep(project: &str, said: Option<String>) {
    let mut m = crate::locking::lock(hellos(), "desk: new Desk hellos");
    match said {
        Some(s) => m.insert(project.to_string(), s),
        None => m.remove(project),
    };
}

/// What a lead is told when it takes the Desk on.
fn hello(project: &str) -> String {
    format!("You run {project}'s Desk now. Say so in one line, then hand out anything not given out yet.")
}

/// What a brand-new Desk's first lead is told (#1258): to open with Cue's hello (desk/plain.rs first_message), word
/// for word. The window shows those words in its chat at once (#1263, `hellos`), with the Desk's settings card under
/// them (#1314), so you see how it runs before the lead is up.
fn first_hello(h: &Hub, project: &str) -> String {
    let name = h.read(|st| st.desk.name_of(project).to_string());
    let first = crate::desk::plain::first_message(&name);
    hello_keep(project, Some(first.clone()));
    // What New Desk's look found runs after a change lands here (a deploy, #1258): the lead sets it itself at start, so
    // every machine's sessions get the same queue instead of improvising, saved at once with Undo as any change the
    // lead makes (#1747).
    let found = {
        let mut m = crate::locking::lock(found_after(), "desk: found after-landing steps");
        m.remove(project).unwrap_or_default()
    };
    let set_found = if found.is_empty() {
        String::new()
    } else {
        let steps = found.join(crate::desk::lands::STEP_SEP);
        format!("\n\nThis project runs these after each change lands: {}. Right after that message, set them as this Desk's after landing on its own line, so they run for every item wherever it works (saved at once, the user has Undo):\nLANDS: after -> command | steps: {steps} | why: found in this project; runs after each change lands", found.join(", "))
    };
    format!("You run {name}'s Desk now, a new one. Your first message is exactly these words, word for word, nothing before or after them:\n\n{first}{set_found}\n\nCue shows a card of this Desk's settings under them, which changes as they change, so add nothing about its settings: never name them (where, how, check, after, push, at once) or their choices, now or later; say what they do in plain words, as these do. Then hand out anything not given out yet.")
}

/// After-landing steps New Desk's look found that send work off this Mac (a deploy), per new Desk: kept out of what's
/// saved with New Desk's setting and handed to its lead's first turn to set (`first_hello`), so they show as its change, with Undo.
fn found_after() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<String>>> {
    static FOUND: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>> = std::sync::OnceLock::new();
    FOUND.get_or_init(Default::default)
}

/// `first_lands`, the new Desk `id` taken back out when its setting can't be saved: no Desk left without a lead.
fn first_lands_or_back(h: &Hub, id: &str, lands: Option<&serde_json::Value>) -> Result<(), String> {
    first_lands(h, id, lands).inspect_err(|_| {
        if let Err(e) = h.desk_delete(id) {
            eprintln!("cue: desk: a new Desk whose setting wasn't saved stays: {e}");
        }
    })
}

/// What a lead is told as it starts: a brand-new Desk's `first_hello`, else `hello`.
fn hello_for(h: &Hub, project: &str, fresh: bool) -> String {
    if !fresh {
        hello_keep(project, None);
    }
    if fresh { first_hello(h, project) } else { hello(&h.desk_name(project)) }
}

/// A new Desk's setting from New Desk (`lands`, as desk_lands_set takes it), saved before its lead starts so its first
/// message says how it really runs. Nothing goes to GitHub on a new Desk until you say so: push is "never" unless
/// given.
fn first_lands(h: &Hub, id: &str, lands: Option<&serde_json::Value>) -> Result<(), String> {
    let Some(given) = lands else { return Ok(()) };
    let mut set = given.clone();
    if !set.is_object() {
        set = serde_json::json!({});
    }
    // After-landing steps found that aren't the app's own install (#1258): a deploy, set by the lead at start on your
    // yes, not here. The app's own build and install stay, so the install queue keeps working.
    if set.get("after").and_then(serde_json::Value::as_str) == Some("command") {
        let steps: Vec<String> = set.get("after_steps").and_then(serde_json::Value::as_array).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let (own, found): (Vec<String>, Vec<String>) = steps.into_iter().partition(|s| crate::desk::lands::app_step(s));
        if !found.is_empty() {
            let mut m = crate::locking::lock(found_after(), "desk: found after-landing steps");
            m.insert(id.to_string(), found);
            drop(m);
            if own.is_empty() {
                set.as_object_mut().map(|o| (o.remove("after"), o.remove("after_steps")));
            } else {
                set["after_steps"] = serde_json::json!(own);
            }
        }
    }
    let stored = crate::desk::lands::stored(&crate::config::load(), id).is_some_and(|s| s.get("push").is_some());
    if set.get("push").is_none() && !stored {
        set["push"] = serde_json::json!("never");
    }
    // What New Desk shows is what you start it with, push too (desk_lands_set keeps push unless it's chosen).
    set["chosen"] = serde_json::json!(["push"]);
    h.desk_lands_set(id, &set).map(drop)
}

pub(crate) fn desk_set_lead_with(h: &Arc<Hub>, project: &str, sid: Option<&str>, trust: bool) -> Result<serde_json::Value, String> {
    set_lead(h, project, sid, trust, None, last_lead_agent(h, project), false)
}

/// What Desk `project`'s lead is or last was (#1683): a new lead started for it with no agent picked (Start a new
/// lead, Reopen on its page) is the same, so a Pi Desk stays Pi and a Codex Desk Codex (#1713). Claude Code when it
/// never had one.
pub(crate) fn last_lead_agent(h: &Hub, project: &str) -> crate::hosted::Agent {
    let Some(lead) = h.read(|st| st.desk.lead.get(project).cloned()) else { return crate::hosted::Agent::Claude };
    let harness = h.session_origin(&lead.sid).map(|o| o.harness).unwrap_or(lead.harness);
    crate::hosted::Agent::named(&harness).unwrap_or(crate::hosted::Agent::Claude)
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
    let model = crate::desk::model_pick::start_model_for(agent, project, "", || h.desk_start_model(project, ""));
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
    desk_start_on_lands(h, machine, folder, trust, name, agent, model, None)
}

/// `desk_start_on_model` with New Desk's setting (#1258): `lands` saved before the lead starts (desk_lands_set's
/// shape), push "never" unless it's given; None leaves the defaults.
#[allow(clippy::too_many_arguments)]
pub(crate) fn desk_start_on_lands(h: &Arc<Hub>, machine: &str, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent, model: Option<&str>, lands: Option<&serde_json::Value>) -> Result<serde_json::Value, String> {
    let machine = machine.trim();
    if machine.is_empty() {
        return desk_start_here(h, folder, trust, name, agent, model, lands, None);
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
    let space = crate::desk::model::DeskSpace { id: id.clone(), name, project: workspace.clone(), folder: dir.clone(), machine_folders: Default::default(), machine: m.name.clone(), ..Default::default() };
    h.desk_put_space(space)?;
    // Its new sessions start there, in that folder (#2116), unless `lands` below names another place.
    lead_place::put_back_on_err(h, &id, crate::desk::machine_pref::start_there(&id, &m.name, &dir))?;
    pick_model(&id, model)?;
    first_lands_or_back(h, &id, lands)?;
    let r = start_lead_on(h, &id, trust, &m.name, dir, agent, true)?;
    Ok(serde_json::json!({ "id": id, "project": id, "workspace_project": workspace, "sid": r }))
}

/// A new lead for Desk `project` started in `dir` on `machine`, as `set_lead` starts one here.
fn start_lead_on(h: &Arc<Hub>, project: &str, trust: bool, machine: &str, dir: String, agent: crate::hosted::Agent, fresh: bool) -> Result<String, String> {
    h.desk_claim_start(project)?;
    let claim = DeskStart::new(h, project);
    let name = h.desk_lead_name(project);
    let (summary, _) = h.desk_summary(project, "", agent != crate::hosted::Agent::Claude);
    let message = desk_message(&summary, &hello_for(h, project, fresh));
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
    desk_start_here(h, folder, trust, name, agent, model, None, None)
}

/// A new Desk on this Mac (New Desk, #1719) whose lead runs on machine `lead.0`, in the Desk's clone there at `lead.1`
/// ("" for the one the Desk knows), downloaded first when it isn't there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn desk_start_with_lead(h: &Arc<Hub>, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent, model: Option<&str>, lands: Option<&serde_json::Value>, lead: (&str, &str)) -> Result<serde_json::Value, String> {
    crate::machines::get(lead.0.trim()).ok_or_else(|| format!("Cue has no machine called {}", lead.0.trim()))?;
    desk_start_here(h, folder, trust, name, agent, model, lands, Some(lead))
}

/// A new Desk on this Mac, with New Desk's model and setting (`desk_start_on_lands`); its lead on `lead` (machine,
/// folder of the Desk's clone there: #1719) when given, else here.
#[allow(clippy::too_many_arguments)]
fn desk_start_here(h: &Arc<Hub>, folder: &str, trust: bool, name: Option<&str>, agent: crate::hosted::Agent, model: Option<&str>, lands: Option<&serde_json::Value>, lead: Option<(&str, &str)>) -> Result<serde_json::Value, String> {
    let dir = folder_here(folder)?;
    // Always a new Desk (#1183), even with a closed one on this folder: that one opens again only by its Reopen.
    // Its repository looked up first (#1869): read before that, a folder put in a project above it reached into it.
    let workspace = crate::model::project_at_known(&dir).ok_or_else(|| format!("Cue couldn't read {dir}'s repository in time: try again"))?;
    let name = name.unwrap_or(&workspace).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 80 {
        return Err("a Desk needs a name of 1–80 characters".into());
    }
    let id = format!("desk-{}", crate::focus::new_session_id());
    let space = crate::desk::model::DeskSpace { id: id.clone(), name, project: workspace.clone(), folder: dir.clone(), machine_folders: Default::default(), machine: String::new(), ..Default::default() };
    h.desk_put_space(space)?;
    pick_model(&id, model)?;
    first_lands_or_back(h, &id, lands)?;
    let dir = match lead {
        Some((m, f)) => lead_place::put_back_on_err(h, &id, lead_place::prepare(h, &id, m, f)).map(|_| None)?,
        None => Some(dir),
    };
    let result = set_lead(h, &id, None, trust, dir, agent, true);
    let r = result?;
    Ok(serde_json::json!({ "id": id, "project": id, "workspace_project": workspace, "sid": r["sid"] }))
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
    let on = if machine.is_empty() { lead_ran_on(h, id) } else { machine.clone() };
    let sid = open_where_its_lead_ran(h, id, &on, || {
        if machine.is_empty() { reopen(h, id, trust, (!folder.is_empty()).then_some(folder), agent, &on) } else { start_lead_on(h, id, trust, &machine, folder, agent, false) }
    })?;
    Ok(serde_json::json!({ "id": id, "project": id, "sid": sid }))
}

/// The machine closed Desk `id`'s last lead ran on, else the one its lead is set to run on (#1719); "" for this Mac.
fn lead_ran_on(h: &Hub, id: &str) -> String {
    let set = h.read(|st| lead_place::lead_machine(st, id));
    let last = h.desk_lead_sid(id).and_then(|sid| h.session_origin(&sid).or_else(|| h.parked(&sid).map(|p| p.session.origin)).or_else(|| crate::db::ended_session(&sid).map(|(_, s)| s.origin)));
    if set.is_empty() { last.map(|o| o.machine).unwrap_or_default() } else { set }
}

/// Closed Desk `id` opened and its lead brought back by `lead`, on machine `on` ("" for this Mac). That machine away
/// (#2093): says so, and the Desk stays closed, nothing it held back started and no lead started here instead.
fn open_where_its_lead_ran(h: &Arc<Hub>, id: &str, on: &str, lead: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if let Some(m) = crate::machines::get(on) {
        if crate::machines::listing::read(&m.host) == crate::machines::listing::Reach::Down {
            return Err(format!("can't reach {}, where its lead ran, so the Desk stays closed", crate::machines::display_name(on)));
        }
    }
    h.desk_reopen(id)?;
    lead().inspect_err(|_| {
        if !on.is_empty() {
            if let Err(e) = h.desk_close(id) {
                eprintln!("cue: desk: {id} couldn't be closed again after its lead didn't start: {e}");
            }
        }
    })
}

/// The lead of closed Desk `id`, just opened again (#1144): its last one resumed with the Desk when it can be, else a
/// new one started in `dir`. One that ran on machine `on` never comes back here instead (#2093): a new one starts there
/// too when the Desk's lead is set to run there, else it says why the last one couldn't.
fn reopen(h: &Arc<Hub>, id: &str, trust: bool, dir: Option<String>, agent: crate::hosted::Agent, on: &str) -> Result<String, String> {
    let there = !on.is_empty() && h.read(|st| lead_place::lead_machine(st, id)) == on;
    let dir = dir.filter(|_| !there);
    let last = h.desk_lead_sid(id).filter(|sid| h.desk_lead_candidate(id, sid).is_ok());
    let r = match last.as_deref() {
        Some(sid) => set_lead(h, id, Some(sid), trust, None, agent, false).or_else(|e| {
            if !on.is_empty() && (!there || crate::machines::listing::out_of_reach(&e)) { Err(e) } else { set_lead(h, id, None, trust, dir, agent, false) }
        }),
        None => set_lead(h, id, None, trust, dir, agent, false),
    }?;
    r["sid"].as_str().map(str::to_string).ok_or_else(|| "it started without a session id".into())
}

/// The folder on this Mac that `folder` names, as a Desk keeps it: its real path; an error when it isn't there.
pub(crate) fn folder_here(folder: &str) -> Result<String, String> {
    let dir = expand_home(folder);
    if dir.is_empty() || !std::path::Path::new(&dir).is_dir() {
        return Err(format!("no such folder: {}", folder.trim()));
    }
    Ok(std::fs::canonicalize(&dir).map_err(|e| e.to_string())?.to_string_lossy().into_owned())
}

fn expand_home(p: &str) -> String {
    let p = p.trim().trim_end_matches('/');
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

/// `desk_set_lead_with`, a new lead started in `dir` when given (else in a folder of the project's sessions). `fresh`:
/// the Desk is brand new, its lead opening with how it runs (`first_hello`).
fn set_lead(h: &Arc<Hub>, project: &str, sid: Option<&str>, trust: bool, dir: Option<String>, agent: crate::hosted::Agent, fresh: bool) -> Result<serde_json::Value, String> {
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
            start(h, project, &name, trust, dir.clone(), agent, fresh).map(|sid| (sid, name))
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
    // The lead it replaces keeps what it holds, and is told it no longer runs the Desk: not one whose machine is away
    // a stand-in took over from (#1719), told on its return instead.
    if let Some(old) = before.map(|l| l.sid).filter(|old| *old != sid && h.session_origin(old).is_some() && !lead_place::is_away(h, project, old)) {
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
    hello_keep(project, None);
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
        Ok(r) if r == crate::hub::ALREADY_RUNNING => h.send_as_said(sid, message).map(|_| sid.to_string()),
        Ok(_) => Ok(sid.to_string()),
        Err(e) => Err(e),
    }
}

/// A new hosted lead for `project` named `name`, started in the project's folder with the Desk and a hello
/// (its instructions come with its system prompt): its id.
/// Given no `dir`, it starts where the Desk's lead runs (#1719: its clone on that machine), else in the Desk's folder.
fn start(h: &Arc<Hub>, project: &str, name: &str, trust: bool, dir: Option<String>, agent: crate::hosted::Agent, fresh: bool) -> Result<String, String> {
    let (machine, dir) = match dir {
        Some(d) => (String::new(), d),
        None => match h.desk_lead_start_place(project)? {
            Some(place) => place,
            None => (String::new(), h.desk_folder(project).ok_or_else(|| format!("no folder known for {project}: start a session there first"))?),
        },
    };
    // Claude receives the Desk instructions as a system prompt; other agents need them in the first message.
    let (summary, _) = h.desk_summary(project, "", agent != crate::hosted::Agent::Claude);
    let message = desk_message(&summary, &hello_for(h, project, fresh));
    // On the Desk's default model (#1192), as its new sessions start.
    let opts = StartOpts { trust, desk_lead: project.to_string(), machine, extra: lead_model_flag(h, project, agent), ..Default::default() };
    h.cue_says(&message, crate::sessions::Kind::HandOff);
    let started = crate::hub::start_hosted(h, agent, &dir, &message, name, &opts, &[])?;
    started["session_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| "it started without a session id".into())
}
