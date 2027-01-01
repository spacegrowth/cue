//! Where a Desk runs, changed by its lead (#2106) as every other setting is (desk/hub/lead/lands.rs saves it at once,
//! with Undo): `LANDS: project folder -> <folder>` (#1987, core/project_folder.rs), `LANDS: lands on -> <machine>`
//! (#1020, landing/lands_on.rs) and `LANDS: lead runs on -> <machine> [in <folder there>]` (#1719, lead_place.rs).
//! A folder that isn't there or isn't a repository, and a machine Cue doesn't know or can't reach, is refused with why.
//! A move of the lead waits for its turn to end (`desk_lead_move`); the new lead is sent the last one's last reply and
//! any message that waited for it, and the lead chat's Show earlier reaches the one before.

use crate::desk::hub::landing::health;
use crate::desk::hub::prelude::*;

/// How often a lead at work is looked at again before it's moved, and how long that's waited for at most.
const MOVE_AGAIN_MS: u64 = 2000;
const MOVE_GIVE_UP_MS: u64 = 30 * 60_000;

fn plain(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `to` names this Mac.
fn here(to: &str) -> bool {
    matches!(plain(to).as_str(), "this mac" | "mac" | "here" | "this machine" | "local")
}

/// Whether session `s` is in a turn (or compacting), or has a message it hasn't answered yet (one sent as its last
/// turn ended): a lead isn't moved then, so its answer goes with it as its hand-off.
fn at_work(s: &crate::sessions::Session) -> bool {
    !matches!(s.state.as_str(), "" | "idle" | "waiting" | "stopped") || s.compacting_ms > 0 || s.thread.last().is_some_and(|e| e.role == "you")
}

impl Hub {
    /// `LANDS: part -> to` for Desk `desk`, when `part` is one of these: what would be saved (its `kind`) and the change
    /// in words, or why not. Looks at the disk and Cue's machines: never with the store held.
    pub(crate) fn desk_place_propose(&self, desk: &str, part: &str, to: &str) -> Option<Result<(Value, String), String>> {
        match plain(part).as_str() {
            "project folder" | "folder" | "the project folder" | "desk folder" => Some(self.folder_propose(desk, to)),
            "lands on" | "work lands on" | "landing machine" | "land on" => Some(self.lands_on_propose(desk, to)),
            "lead runs on" | "lead machine" | "lead on" | "the lead runs on" => Some(self.lead_on_propose(desk, to)),
            _ => None,
        }
    }

    /// The machine `to` names, one of Cue's and answering: ("" for this Mac, its name as said), or why not.
    fn machine_named(&self, to: &str) -> Result<(String, String), String> {
        if here(to) {
            return Ok((String::new(), "this Mac".into()));
        }
        let t = plain(to);
        let m = crate::machines::list().into_iter().find(|m| plain(&m.name) == t || (!m.label.is_empty() && plain(&m.label) == t)).map(|m| m.name).ok_or(format!("Cue has no machine called {}", to.trim()))?;
        let shown = health::shown(&m);
        if let Some(why) = self.read(|st| health::off(st, &m).filter(|o| matches!(o.kind, health::ANSWER | health::HERE)).map(|o| o.why.clone())) {
            return Err(format!("{shown} isn't answering ({why})"));
        }
        Ok((m, shown))
    }

    /// `project folder -> <folder>`: a repository on this Mac, for a Desk whose folder is here.
    fn folder_propose(&self, desk: &str, to: &str) -> Result<(Value, String), String> {
        let space = self.read(|st| st.desk.spaces.get(desk).cloned()).ok_or("this Desk is its project's own, with no folder of its own to change")?;
        if !space.machine.is_empty() {
            return Err(format!("this Desk's folder is on {}: only one on this Mac can be changed", health::shown(&space.machine)));
        }
        let dir = crate::desk::hub::lead::folder_here(to)?;
        if !std::path::Path::new(&dir).ancestors().any(|d| d.join(".git").exists()) {
            return Err(format!("{} isn't a repository", to.trim()));
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let shown = match dir.strip_prefix(&home) { Some(rest) if !home.is_empty() => format!("~{rest}"), _ => dir.clone() };
        Ok((json!({ "kind": "folder", "folder": dir }), format!("project folder → {shown}")))
    }

    /// `lands on -> <machine> | this Mac`: a machine this Desk has a folder on.
    fn lands_on_propose(&self, desk: &str, to: &str) -> Result<(Value, String), String> {
        let (m, shown) = self.machine_named(to)?;
        if !m.is_empty() && self.read(|st| crate::desk::hub::landing::lands_on::folder_on(st, desk, &m)).is_none() {
            return Err(format!("this Desk has no folder on {shown} yet: add it first: LANDS: add machine -> {shown} in <folder there>"));
        }
        Ok((json!({ "kind": "lands_on", "machine": m }), format!("lands on → {shown}")))
    }

    /// `lead runs on -> <machine> [in <folder there>] | this Mac`, for a Desk whose folder is on this Mac.
    fn lead_on_propose(&self, desk: &str, to: &str) -> Result<(Value, String), String> {
        let space = self.read(|st| st.desk.spaces.get(desk).cloned()).ok_or("this Desk's lead runs where its project's sessions are")?;
        if !space.machine.is_empty() {
            return Err(format!("this Desk's folder is on {}, so its lead runs there", health::shown(&space.machine)));
        }
        let (name, at) = to.split_once(" in ").map_or((to, ""), |(n, f)| (n, f.trim()));
        let (m, shown) = self.machine_named(name)?;
        let folder = if m.is_empty() {
            String::new()
        } else if !at.is_empty() {
            crate::desk::machine_pref::clean_folder(at)?
        } else {
            self.read(|st| crate::desk::hub::landing::remote_item::desk_folder_on(st, desk, &m)).ok_or(format!("give the folder of this project's copy on {shown}: LANDS: lead runs on -> {shown} in <folder there>"))?
        };
        Ok((json!({ "kind": "lead_machine", "machine": m, "folder": folder }), format!("lead runs on → {shown}")))
    }

    /// One of these saved, as its screen saves it; None for another kind. The lead's own move follows its turn
    /// (`desk_lead_move`, from desk_lands_apply).
    pub(crate) fn desk_place_save(&self, desk: &str, kind: &str, set: &Value) -> Option<Result<(), String>> {
        let s = |k: &str| set[k].as_str().unwrap_or_default().to_string();
        Some(match kind {
            "folder" => self.desk_set_folder(desk, &s("folder")).map(drop),
            "lands_on" => {
                let has = |m: &str| self.read(|st| crate::desk::hub::landing::lands_on::folder_on(st, desk, m).is_some());
                crate::desk::machine_pref::save_lands_on(desk, Some(&s("machine")), has).map(drop)
            }
            "lead_machine" => super::lead_place::prepare(self, desk, &s("machine"), &s("folder")),
            _ => return None,
        })
    }

    /// Desk `desk`'s lead moved to where its settings now say, once its turn ends: a new lead there, sent the last
    /// one's last reply, then `said` (Cue's line about the change) and any message kept for the last one. `back`: the
    /// machine it ran on, put back in its settings if the move fails. `trust`: the folder there you said yes to
    /// trusting for this move (lead_trust.rs), None when you weren't asked.
    pub(crate) fn desk_lead_move(&self, desk: &str, said: Option<String>, back: String, trust: Option<String>) {
        let m = Move { desk: desk.to_string(), said, back, trust, since: now_ms() };
        self.later(0, move |h| lead_move_try(h, m));
    }

    /// Where Desk `desk` runs, as its lead's block says it (#2106): only what isn't as usual, as the block keeps to
    /// (a busy Desk's block has a size it keeps under): work landing on another machine than its folder's, a lead on
    /// another machine (with the Desk's folder here), an install wait other than the usual, and crew work committed
    /// by Cue right away or by the user. "" when all are as usual; each is a LANDS: line in desk:landing.
    pub(crate) fn desk_place_line(&self, desk: &str, lands: &crate::desk::lands::Lands) -> String {
        let (folder, on, usual_on, lead) = self.read(|st| {
            let folder = st.desk.spaces.get(desk).map(|d| d.folder.clone()).unwrap_or_default();
            (folder, crate::desk::hub::landing::lands_on::lands_on(st, desk), crate::desk::hub::landing::lands_on::default_lands_on(st, desk), super::lead_place::lead_machine(st, desk))
        });
        let mut parts = Vec::new();
        if !lead.is_empty() {
            parts.push(format!("project folder: {folder} · lead runs on: {}", health::shown(&lead)));
        }
        if on != usual_on {
            parts.push(format!("lands on: {}", health::shown(&on)));
        }
        if lands.install_wait != crate::desk::lands::INSTALL_WAIT_DEFAULT {
            parts.push(format!("install after: {} min", lands.install_wait));
        }
        match lands.crew.review {
            "commit" => parts.push("who commits: Cue, right away".into()),
            "never" => parts.push("who commits: I do".into()),
            _ => {}
        }
        if parts.is_empty() {
            return String::new();
        }
        format!("Where it runs (LANDS: to change): {}\n", parts.join(" · "))
    }
}

/// A move of a Desk's lead under way: Cue's line about it (sent once it has moved), the machine it ran on (put back
/// in Lead runs on if it fails), the folder there you said yes to trusting (`trust`, lead_trust.rs), and since when.
struct Move {
    desk: String,
    said: Option<String>,
    back: String,
    trust: Option<String>,
    since: u64,
}

/// Move `m` of lead `lead` to `machine` goes ahead on your yes to trusting its folder there: Claude Code's own trust
/// of that folder is marked too (hub/machine_trust.rs), so the new lead isn't asked again. Only for a Claude Code
/// lead (Codex and Pi have no such trust for Cue to ask about); if it can't be marked, the new lead asks as usual.
fn agent_trusts_for_move(h: &Hub, m: &Move, machine: &str, lead: Option<&str>) {
    let Some(dir) = &m.trust else { return };
    let harness = lead.and_then(|l| h.session_origin(l)).map(|o| o.harness).unwrap_or_default();
    if machine.is_empty() || !(harness.is_empty() || harness == "claude") {
        return;
    }
    if let Err(e) = h.machine_trust_for_move(machine, dir) {
        eprintln!("cue: desk: {}'s lead's folder wasn't marked trusted on {machine}: {e}", m.desk);
    }
}

/// One look at the Desk's lead: at work, looked at again a moment later (up to `MOVE_GIVE_UP_MS`); free, moved. Only
/// a lead that moved is told it's done; one that didn't stays where it was, with Lead runs on, told why once.
fn lead_move_try(h: &Arc<Hub>, m: Move) {
    let (lead, busy, machine) = h.read(|st| {
        let lead = st.desk.lead_sid(&m.desk).map(str::to_string);
        let busy = lead.as_deref().and_then(|l| st.sessions.get(l)).is_some_and(at_work);
        (lead, busy, super::lead_place::lead_machine(st, &m.desk))
    });
    if busy && now_ms().saturating_sub(m.since) < MOVE_GIVE_UP_MS {
        h.later(MOVE_AGAIN_MS, move |h| lead_move_try(h, m));
        return;
    }
    // Its message kept for it (sent while it worked): it goes to the lead that runs the Desk from now.
    let kept = if busy { None } else { lead.as_deref().and_then(|l| h.write(|st| st.sessions.take_held(l))) };
    if !busy {
        agent_trusts_for_move(h, &m, &machine, lead.as_deref());
    }
    let moved = if busy { Err("its lead stayed at work for half an hour".to_string()) } else { super::lead_place::desk_set_lead_machine(h, &m.desk, &machine, "", m.trust.is_some()) };
    let to = match moved {
        Ok(v) => {
            let to = v["sid"].as_str().map(str::to_string).or(lead);
            if let (Some(to), Some(s)) = (&to, &m.said) {
                if let Err(e) = h.tell(to, s, crate::sessions::Kind::Saved) {
                    eprintln!("cue: desk: {}'s lead wasn't told its move was saved: {e}", m.desk);
                }
            }
            to
        }
        Err(e) => {
            lead_move_failed(h, &m, &machine, lead.as_deref(), &e);
            lead
        }
    };
    if m.trust.is_some() {
        h.desk_lead_trust_used(&m.desk);
    }
    let Some(to) = to else { return };
    if let Some(k) = kept {
        let text = crate::desk::without_block(&k.text).trim().to_string();
        let sent = if k.cue { h.tell(&to, &text, crate::sessions::Kind::Desk).map(drop) } else { super::desk_send_with(h, &m.desk, &text).map(drop) };
        if let Err(e) = sent {
            eprintln!("cue: desk: a message kept for {}'s last lead didn't reach the new one: {e}", m.desk);
        }
    }
    h.changed();
}

/// Move `m` to `machine` didn't happen (`e`): Lead runs on back to where lead `lead` still runs, and the lead told
/// why, never that it's done. A folder there not trusted yet (hub/starting.rs UNTRUSTED): you're asked, and it moves
/// on your yes (lead_trust.rs).
fn lead_move_failed(h: &Arc<Hub>, m: &Move, machine: &str, lead: Option<&str>, e: &str) {
    if let Some(space) = h.read(|st| st.desk.spaces.get(&m.desk).cloned()) {
        if let Err(e) = h.desk_put_space(crate::desk::model::DeskSpace { lead_machine: m.back.clone(), ..space }) {
            eprintln!("cue: desk: {}'s Lead runs on wasn't put back: {e}", m.desk);
        }
    }
    h.changed();
    let (to, here) = (health::shown(machine), health::shown(&m.back));
    let words = match e.strip_prefix(crate::hub::UNTRUSTED).filter(|_| m.trust.is_none()) {
        Some(dir) => {
            h.desk_lead_trust_ask(&m.desk, machine, "", dir, m.said.clone());
            format!("Your move to {to} waits for the user's yes: Claude Code hasn't been trusted in {dir} there, and Cue asked them in your chat. You stay on {here} until then, and Lead runs on says so; don't trust it or ask again yourself.")
        }
        None => format!("Couldn't move this Desk's lead to {to} ({e}): it stays on {here}, and Lead runs on says so."),
    };
    if let Some(l) = lead {
        if let Err(e) = h.tell(l, &words, crate::sessions::Kind::Answer) {
            eprintln!("cue: desk: {}'s lead wasn't told its move didn't happen: {e}", m.desk);
        }
    }
}
