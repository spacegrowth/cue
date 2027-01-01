//! A Desk's lead on another machine (#1719, docs/reviews/remote-lead.md). The Desk stays on this Mac: its folder, its
//! items' copies, landing, holds and the Inbox; only the lead runs there, in the Desk's clone on that machine
//! (`DeskSpace::lead_machine`). Picked in New Desk or the Desk's settings ("Lead runs on").
//!
//! Its machine is asked once a minute whether it's there and has room (fit.rs's ask, over Cue's link). Once it's off
//! (no answer, or a nearly full disk: landing/health.rs), a stand-in lead starts on this Mac in the Desk's folder, is
//! sent the away lead's last reply as its hand-off and runs the Desk. Once the machine answers with room again, the
//! lead there is made the lead again, sent the stand-in's last reply as its hand-off; the stand-in is told it no
//! longer runs the Desk. The stand-in is saved with the Desk (`DeskSpace::stand_in`), so a restart still hands back.
//! Nothing here changes a Desk whose lead runs where its folder is.

use crate::desk::hub::core::desk::{decide, shown_name, Effects};
use crate::desk::hub::landing::health;
use crate::desk::hub::prelude::*;
use crate::desk::model::StandIn;

/// How often a lead's machine is asked whether it's there.
pub(crate) const ASK_EVERY: u64 = 60 * 1000;
/// The most of a lead's last reply sent on as a hand-off.
const NOTE_MOST: usize = 4000;

/// The machine Desk `desk`'s lead runs on: "" for where its folder is (a Desk made for a folder on another machine
/// has its lead there, #1020, and no other place for it).
pub(crate) fn lead_machine(st: &Store, desk: &str) -> String {
    st.desk.spaces.get(desk).filter(|d| d.machine.is_empty()).map(|d| d.lead_machine.clone()).unwrap_or_default()
}

/// Desk `desk`'s stand-in lead, while its lead's machine is away.
pub(crate) fn stand_in<'a>(st: &'a Store, desk: &str) -> Option<&'a StandIn> {
    st.desk.spaces.get(desk).and_then(|d| d.stand_in.as_ref())
}

/// Whether `sid` is Desk `desk`'s lead whose machine is away (a stand-in runs the Desk for it).
pub(crate) fn is_away(h: &Hub, desk: &str, sid: &str) -> bool {
    h.read(|st| stand_in(st, desk).is_some_and(|s| s.away == sid))
}

/// What lead `lead` of Desk `desk` reads of where it runs, in its Desk block ("" for a lead on this Mac of a Desk
/// whose lead runs here; `lead` "" for one about to start).
pub(crate) fn place_line(st: &Store, desk: &str, lead: &str) -> String {
    let Some(space) = st.desk.spaces.get(desk).filter(|d| d.machine.is_empty()) else { return String::new() };
    if let Some(s) = space.stand_in.as_ref().filter(|s| s.away != lead) {
        let m = health::shown(&s.machine);
        return format!(
            "Where you run: on this Mac, standing in for {}, this Desk's lead on {m}, which is away ({}). Run the Desk as it would. Once {m} is back Cue hands the Desk back by itself and sends it your last reply as your hand-off, so keep each reply's first lines a plain summary of where things stand.",
            s.away_name, s.why
        );
    }
    let on = match st.sessions.get(lead) {
        Some(s) => s.origin.machine.clone(),
        None if lead.is_empty() => space.lead_machine.clone(),
        None => String::new(),
    };
    if on.is_empty() {
        return String::new();
    }
    let m = health::shown(&on);
    format!(
        "Where you run: on {m}. This Desk's folder, its items' copies, landing and the Inbox are on this Mac, where Cue runs them for you; new sessions start where this Desk's settings say, not where you run. Should {m} go offline or its disk fill, a stand-in lead takes over on this Mac and hands the Desk back to you when {m} returns."
    )
}

/// Session `sid`'s last reply, as a hand-off (cut to `NOTE_MOST`); "" when it has none.
fn last_reply(st: &Store, sid: &str) -> String {
    let Some(s) = st.sessions.get(sid) else { return String::new() };
    // Its own words, not a question it put to you (hub/asks.rs notes those as "asked: …").
    let text = s.thread.iter().rev().find(|e| e.role == "agent" && !e.text.trim().is_empty() && !e.text.starts_with("asked: ")).map(|e| e.text.trim().to_string()).unwrap_or_default();
    if text.chars().count() > NOTE_MOST { format!("{}…", text.chars().take(NOTE_MOST).collect::<String>()) } else { text }
}

/// `intro`, then `reply` as the hand-off it is (or that there was none).
fn handoff_note(intro: &str, reply: &str) -> String {
    if reply.is_empty() { format!("{intro} It left no reply to hand off from: read the Desk block.") } else { format!("{intro} Its last reply, as its hand-off:\n\n{reply}") }
}

/// The lead's Desk folder must be on this Mac, and `machine` one of Cue's: the lead of Desk `desk` runs there from now,
/// in its clone at `folder` (the one the Desk knows when "", downloaded first when it isn't there yet). "" puts it back
/// where the Desk's folder is.
pub(crate) fn prepare(h: &Hub, desk: &str, machine: &str, folder: &str) -> Result<(), String> {
    let machine = machine.trim();
    let space = h.read(|st| st.desk.spaces.get(desk).cloned()).ok_or("no such Desk")?;
    if !space.machine.is_empty() {
        return Err(format!("this Desk's folder is on {}, so its lead runs there", health::shown(&space.machine)));
    }
    if machine.is_empty() {
        return h.desk_put_space(crate::desk::model::DeskSpace { lead_machine: String::new(), ..space });
    }
    let m = crate::machines::get(machine).ok_or_else(|| format!("Cue has no machine called {machine}"))?;
    let shown = health::shown(&m.name);
    let known = h.read(|st| crate::desk::hub::landing::remote_item::desk_folder_on(st, desk, &m.name));
    let folder = match folder.trim() {
        "" => known.ok_or_else(|| format!("give the folder of this project's copy on {shown}, where its lead will run"))?,
        f => crate::desk::machine_pref::clean_folder(f)?,
    };
    crate::desk::hub::landing::remote_setup::ensure(&m.name, &folder, &space.folder)?;
    crate::desk::machine_pref::remember(desk, &m.name, &folder);
    h.desk_put_space(crate::desk::model::DeskSpace { lead_machine: m.name.clone(), ..space })
}

/// `r`, with new Desk `id` taken back out when it failed: no Desk is left behind without a lead.
pub(super) fn put_back_on_err<T>(h: &Hub, id: &str, r: Result<T, String>) -> Result<T, String> {
    r.inspect_err(|_| {
        if let Err(e) = h.desk_delete(id) {
            eprintln!("cue: desk: a new Desk whose lead couldn't be placed stays: {e}");
        }
    })
}

/// Desk `desk`'s settings, Lead runs on: its lead from now on `machine` ("" for this Mac) in its clone at `folder`
/// there. A lead not there already is replaced by a new one there, sent the last one's last reply as its hand-off;
/// a stand-in running ends. `{sid}`: the Desk's lead.
pub(crate) fn desk_set_lead_machine(h: &Arc<Hub>, desk: &str, machine: &str, folder: &str, trust: bool) -> Result<Value, String> {
    let machine = machine.trim();
    let before = h.read(|st| st.desk.spaces.get(desk).cloned()).ok_or("no such Desk")?;
    prepare(h, desk, machine, folder)?;
    h.desk_put_space(crate::desk::model::DeskSpace { stand_in: None, ..h.read(|st| st.desk.spaces.get(desk).cloned()).unwrap_or(before.clone()) })?;
    let lead = h.desk_lead_sid(desk);
    let origin = lead.as_deref().and_then(|l| h.session_origin(l));
    if let (Some(sid), Some(o)) = (&lead, &origin) {
        if o.machine == machine {
            return Ok(json!({ "sid": sid }));
        }
    }
    let agent = origin.as_ref().and_then(|o| crate::hosted::Agent::named(&o.harness)).unwrap_or(crate::hosted::Agent::Claude);
    let reply = lead.as_deref().map(|l| h.read(|st| last_reply(st, l))).unwrap_or_default();
    let r = super::set_lead(h, desk, None, trust, None, agent, false);
    let Ok(v) = r else {
        // The lead stays where it was, and so does the setting.
        h.desk_put_space(before)?;
        return r;
    };
    if let (Some(new), Some(old)) = (v["sid"].as_str(), lead.as_deref()) {
        let name = h.read(|st| st.sessions.get(old).map(shown_name)).unwrap_or_default();
        let place = if machine.is_empty() { "this Mac".to_string() } else { health::shown(machine) };
        let note = handoff_note(&format!("You take over this Desk from {name}, its lead before you: the Desk's lead runs on {place} from now."), &reply);
        if let Err(e) = h.tell(new, &note, crate::sessions::Kind::HandOff) {
            eprintln!("cue: desk: {desk}'s new lead wasn't sent its hand-off: {e}");
        }
    }
    Ok(v)
}

impl Hub {
    /// Where a new lead of Desk `desk` starts when it runs on another machine: that machine and the folder of the
    /// Desk's clone there (downloaded first when it isn't there yet). None: where the Desk's folder is, as before, and
    /// so while a stand-in runs.
    pub(crate) fn desk_lead_start_place(&self, desk: &str) -> Result<Option<(String, String)>, String> {
        let (m, folder, here, away) = self.read(|st| {
            let m = lead_machine(st, desk);
            let folder = crate::desk::hub::landing::remote_item::desk_folder_on(st, desk, &m);
            (m, folder, st.desk.spaces.get(desk).map(|d| d.folder.clone()).unwrap_or_default(), stand_in(st, desk).is_some())
        });
        if m.is_empty() || away {
            return Ok(None);
        }
        let folder = folder.ok_or_else(|| format!("Cue doesn't know the folder of this project's copy on {}: pick it in the Desk's settings, Lead runs on", health::shown(&m)))?;
        crate::desk::hub::landing::remote_setup::ensure(&m, &folder, &here)?;
        Ok(Some((m, folder)))
    }

    /// From the finishing tick: each Desk whose lead runs on another machine asks it once a minute whether it's there;
    /// a stand-in starts here once it's off, and hands back once it's back. The slow parts run off the tick.
    pub(crate) fn desk_lead_place_tick(&self) {
        // A question about trusting a lead's folder on a machine, open before a restart, asked again (lead_trust.rs).
        self.desk_lead_trust_tick();
        let now = now_ms();
        let (asks, outs, backs) = self.write(|st| {
            let (mut asks, mut outs, mut backs) = (Vec::new(), Vec::new(), Vec::new());
            let desks: Vec<String> = st.desk.spaces.keys().filter(|d| !lead_machine(st, d).is_empty() || stand_in(st, d).is_some()).cloned().collect();
            for desk in desks {
                if st.desk.run.lead_moving.contains(&desk) || crate::desk::hub::core::close::is_closed(&desk) {
                    continue;
                }
                let m = lead_machine(st, &desk);
                match stand_in(st, &desk) {
                    // Back once it answers with room; a stand-in whose machine isn't the lead's any more just ends.
                    Some(s) if health::off(st, &s.machine).is_none() || s.machine != m => backs.push(desk),
                    Some(_) => {}
                    None => {
                        let Some(lead) = st.desk.lead_sid(&desk).map(str::to_string) else { continue };
                        // Not there (started here by hand, or starting): nothing to stand in for.
                        if st.sessions.get(&lead).is_none_or(|s| s.origin.machine != m) {
                            continue;
                        }
                        match health::off(st, &m).filter(|o| o.kind != health::START && o.kind != health::HERE) {
                            Some(o) => outs.push((desk, lead, m, o.why.clone())),
                            None if now.saturating_sub(st.desk.run.lead_asked.get(&desk).copied().unwrap_or(0)) >= ASK_EVERY => {
                                st.desk.run.lead_asked.insert(desk.clone(), now);
                                asks.push((m.clone(), crate::desk::hub::landing::remote_item::desk_folder_on(st, &desk, &m)));
                            }
                            None => {}
                        }
                    }
                }
            }
            for d in outs.iter().map(|o| &o.0).chain(backs.iter()) {
                st.desk.run.lead_moving.insert(d.clone());
            }
            (asks, outs, backs)
        });
        for (m, folder) in asks {
            self.later(0, move |h| h.desk_lead_machine_ask(&m, folder.as_deref()));
        }
        for (desk, lead, m, why) in outs {
            self.later(0, move |h| h.desk_stand_in(&desk, &lead, &m, &why));
        }
        for desk in backs {
            self.later(0, move |h| h.desk_hand_back(&desk));
        }
    }

    /// Lead machine `m` asked whether it's there and has room: it's off, or back, for its Desks (health.rs).
    fn desk_lead_machine_ask(&self, m: &str, folder: Option<&str>) {
        let now = now_ms();
        let script = crate::desk::hub::landing::fit::ask_script(folder, &[]);
        let said = match crate::desk::hub::landing::lands_on::run_at(m, &script, crate::desk::hub::landing::fit::ASK_LIMIT) {
            Ok(s) => {
                let free = crate::desk::hub::landing::fit::read_said(&s, &[], now).free_kb;
                self.write(|st| health::answered(st, m, free, now))
            }
            Err(e) => {
                self.look_here_now();
                self.write(|st| health::no_answer(st, m, &e, now))
            }
        };
        if said {
            self.desk_health_said();
        }
    }

    /// Desk `desk`'s lead `away` on `m` is away (`why`): a stand-in lead starts on this Mac in the Desk's folder and runs
    /// the Desk, sent `away`'s last reply as its hand-off.
    fn desk_stand_in(self: &Arc<Self>, desk: &str, away: &str, m: &str, why: &str) {
        let now = now_ms();
        let (space, away_name, dir, agent, reply) = self.read(|st| {
            let o = st.sessions.get(away);
            let agent = o.and_then(|s| crate::hosted::Agent::named(&s.origin.harness)).unwrap_or(crate::hosted::Agent::Claude);
            (st.desk.spaces.get(desk).cloned(), o.map(shown_name).unwrap_or_default(), crate::desk::hub::core::view::desk_folder(st, desk), agent, last_reply(st, away))
        });
        let Some(space) = space else { return self.lead_moved(desk) };
        let rec = StandIn { away: away.into(), away_name: away_name.clone(), machine: m.into(), why: why.into(), sid: String::new(), at: now };
        if let Err(e) = self.desk_put_space(crate::desk::model::DeskSpace { stand_in: Some(rec.clone()), ..space.clone() }) {
            eprintln!("cue: desk: {desk}'s stand-in wasn't saved: {e}");
            return self.lead_moved(desk);
        }
        let shown = health::shown(m);
        match super::set_lead(self, desk, None, true, (!dir.is_empty()).then_some(dir), agent, false) {
            Ok(v) => {
                let sid = v["sid"].as_str().unwrap_or_default().to_string();
                let _ = self.desk_put_space(crate::desk::model::DeskSpace { stand_in: Some(StandIn { sid: sid.clone(), ..rec }), ..space });
                let name = self.read(|st| st.sessions.get(&sid).map(shown_name)).unwrap_or_default();
                let note = handoff_note(&format!("You stand in for {away_name}, this Desk's lead on {shown}, which is away ({why}). Cue hands the Desk back once {shown} returns."), &reply);
                if let Err(e) = self.tell(&sid, &note, crate::sessions::Kind::HandOff) {
                    eprintln!("cue: desk: {desk}'s stand-in wasn't sent its hand-off: {e}");
                }
                self.lead_place_note(desk, &format!("Started {name} on this Mac to stand in for {away_name} while {shown} is away"), why);
            }
            Err(e) => {
                let _ = self.desk_put_space(space);
                self.lead_place_note(desk, &format!("Couldn't start a stand-in lead on this Mac while {shown} is away"), &e);
            }
        }
        self.lead_moved(desk);
    }

    /// Desk `desk`'s lead's machine is back: the lead there runs the Desk again, sent the stand-in's last reply as its
    /// hand-off (a new lead there when it's gone); the stand-in is told it no longer runs the Desk.
    fn desk_hand_back(self: &Arc<Self>, desk: &str) {
        let Some((space, s)) = self.read(|st| st.desk.spaces.get(desk).and_then(|d| Some((d.clone(), d.stand_in.clone()?)))) else { return self.lead_moved(desk) };
        let (stand_name, reply, agent) = self.read(|st| {
            let o = st.sessions.get(&s.sid);
            (o.map(shown_name).unwrap_or_default(), last_reply(st, &s.sid), o.and_then(|x| crate::hosted::Agent::named(&x.origin.harness)).unwrap_or(crate::hosted::Agent::Claude))
        });
        let shown = health::shown(&s.machine);
        let let_go = |h: &Hub| {
            let now = h.read(|st| st.desk.spaces.get(desk).cloned()).unwrap_or_else(|| space.clone());
            if let Err(e) = h.desk_put_space(crate::desk::model::DeskSpace { stand_in: None, ..now }) {
                eprintln!("cue: desk: {desk}'s stand-in wasn't let go: {e}");
            }
        };
        // Its machine isn't the lead's any more (Lead runs on changed): the stand-in's job just ends.
        if space.lead_machine != s.machine {
            let_go(self);
            return self.lead_moved(desk);
        }
        // The lead there first, the stand-in still noted (so it's taken as the Desk's own, and isn't told twice); a new
        // lead there when it's gone, the stand-in let go first so it starts there.
        let back = super::set_lead(self, desk, Some(&s.away), true, None, agent, false).inspect(|_| let_go(self)).or_else(|_| {
            let_go(self);
            super::set_lead(self, desk, None, true, None, agent, false)
        });
        match back {
            Ok(v) => {
                let sid = v["sid"].as_str().unwrap_or_default().to_string();
                let name = self.read(|st| st.sessions.get(&sid).map(shown_name)).unwrap_or_default();
                let since = (now_ms().saturating_sub(s.at) / 60_000).max(1);
                let note = handoff_note(&format!("{shown} is back. While it was away ({}), {stand_name} ran this Desk on this Mac for {since} min.", s.why), &reply);
                if let Err(e) = self.tell(&sid, &note, crate::sessions::Kind::HandOff) {
                    eprintln!("cue: desk: {desk}'s lead wasn't sent the stand-in's hand-off: {e}");
                }
                self.lead_place_note(desk, &format!("Handed the Desk back to {name} on {shown}"), &format!("{shown} is back; {stand_name} stood in on this Mac"));
            }
            Err(e) => self.lead_place_note(desk, &format!("Couldn't hand the Desk back to {} on {shown}: {stand_name} goes on running it here", s.away_name), &e),
        }
        self.lead_moved(desk);
    }

    fn lead_moved(&self, desk: &str) {
        self.write(|st| st.desk.run.lead_moving.remove(desk));
    }

    /// A step by Cue on Desk `desk` about where its lead runs: nothing to undo.
    fn lead_place_note(&self, desk: &str, text: &str, why: &str) {
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            decide(st, desk, None, "Cue", "", text, why, now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
            }
            fx
        });
        self.desk_done(fx);
    }
}
