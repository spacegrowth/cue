//! A project's Desk lead in the hub (desk/, desk/hub/core/desk.rs): which session it is, how a message reaches it, what it's
//! told before each one (`desk_summary`), and the new items it's told of to route.

use crate::desk::hub::core::desk::{routable, shown, shown_name};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Waiting};
use super::block;

/// How `desk_summary` names a project's held route answers (`routes_held`, #248) for `desk_told`: this, then the project.
pub(crate) const ROUTES_HELD: &str = "routes:";

/// How a failed start of a new session for an item begins its `route_failed` (the error follows in brackets).
const NEW_SESSION: &str = "a new session";

/// How a message reaches a project's lead (`desk_claim`).
pub(crate) enum DeskClaim {
    /// Live: sent to it.
    Send(String),
    /// Parked: resumed with it.
    Resume(String),
    /// Being started or resumed by another message: held, and sent once it's up. Its outcome: the lead's id, or
    /// why it wasn't sent (disconnected: the start gave up without a word).
    Wait(std::sync::mpsc::Receiver<Result<String, String>>),
}

impl Hub {
    /// What a session starting is told beyond your words: the lead's instructions, if it leads a Desk.
    pub(crate) fn desk_skill(&self, sid: &str) -> Option<&'static str> {
        self.read(|st| st.desk.lead_of(sid)).map(|_| crate::desk::LEAD_SKILL)
    }

    /// `project`'s lead as the window shows it: { sid, name, state: live | parked | ended }, or null.
    pub(crate) fn desk_lead_view(st: &Store, project: &str) -> Value {
        let Some(l) = st.desk.lead.get(project) else { return Value::Null };
        let parked = st.parked.iter().find(|p| p.session.origin.session_id == l.sid).map(|p| &p.session);
        let (state, name) = match (st.sessions.get(&l.sid), parked) {
            (Some(s), _) => ("live", shown_name(s)),
            (None, Some(s)) => ("parked", shown_name(s)),
            (None, None) => ("ended", l.name.clone()),
        };
        // Handing off (#841): from its old lead's note till the new lead's first turn ends; forgotten after 15 minutes.
        let handoff = st.desk.run.handing.get(project).filter(|h| now_ms().saturating_sub(h.2) < 15 * 60_000).map(|(from, to, since)| json!({ "from": from, "to": to, "since_ms": since }));
        let mut v = json!({ "sid": l.sid, "name": if name.is_empty() { l.name.clone() } else { name }, "state": state });
        if let Some(h) = handoff {
            v["handoff"] = h;
        }
        v
    }

    /// How your words (`text`) reach `project`'s lead, decided in one step so two at once never resume it
    /// twice: sent to it while it's live (paused is live: a message starts it again); resumed with it when it's
    /// parked. Resume claims the project until `desk_claim_done`; words that come meanwhile (or while a lead starts
    /// or changes) are held, and sent then (Wait). An error when there's no lead, or it has ended.
    pub(crate) fn desk_claim(&self, project: &str, text: &str, said: crate::sessions::Said) -> Result<DeskClaim, String> {
        // A closed Desk's lead isn't woken (#1144): a New Desk on its folder opens it again.
        if crate::desk::hub::core::close::is_closed(project) {
            return Err("the Desk is closed".into());
        }
        self.write(|st| {
            if let Some(held) = st.desk.run.starting.get_mut(project) {
                let (reply, outcome) = std::sync::mpsc::channel();
                held.push(Waiting { text: text.to_string(), said, reply });
                return Ok(DeskClaim::Wait(outcome));
            }
            let sid = st.desk.lead_sid(project).map(str::to_string).ok_or("no lead")?;
            if st.sessions.get(&sid).is_some() {
                return Ok(DeskClaim::Send(sid));
            }
            if !st.parked.iter().any(|p| p.session.origin.session_id == sid) {
                return Err("lead ended".into());
            }
            st.desk.run.starting.insert(project.to_string(), vec![]);
            Ok(DeskClaim::Resume(sid))
        })
    }

    /// A new lead for `project` is starting: messages that come meanwhile wait for it (until `desk_claim_done`).
    /// An error when one is starting or resuming already.
    pub(crate) fn desk_claim_start(&self, project: &str) -> Result<(), String> {
        self.write(|st| {
            if project.starts_with("desk-") && !st.desk.spaces.contains_key(project) { return Err("no such Desk".into()); }
            if st.desk.run.starting.contains_key(project) {
                return Err(format!("{}'s lead is starting already", st.desk.name_of(project)));
            }
            st.desk.run.starting.insert(project.to_string(), vec![]);
            Ok(())
        })
    }

    /// The start or resume `desk_claim` allowed is over: the project is let go, and the messages held meanwhile
    /// handed back to be sent.
    pub(crate) fn desk_claim_done(&self, project: &str) -> Vec<Waiting> {
        self.write(|st| {
            st.desk.run.lead_claims.retain(|_, desk| desk != project);
            st.desk.run.starting.remove(project)
        }).unwrap_or_default()
    }

    /// How many messages wait on `project`'s lead starting.
    #[cfg(test)]
    pub(crate) fn desk_held(&self, project: &str) -> usize {
        self.read(|st| st.desk.run.starting.get(project).map_or(0, Vec::len))
    }

    /// Session `sid` is starting as `project`'s lead: kept before it starts, so it starts with its instructions.
    pub(crate) fn desk_lead_starting(&self, project: &str, sid: &str, name: &str) {
        self.desk_put_lead(project, sid, name);
    }

    /// `project`'s lead, if it has one.
    pub(crate) fn desk_lead(&self, project: &str) -> Option<crate::desk::Lead> {
        self.read(|st| st.desk.lead.get(project).cloned())
    }

    /// `project`'s lead's session, if it has one.
    pub(crate) fn desk_lead_sid(&self, project: &str) -> Option<String> {
        self.read(|st| st.desk.lead_sid(project).map(str::to_string))
    }

    /// Session `sid` as a lead for `project`: the name it goes by and where it is ("live", "parked", or "ended": in
    /// Cue's record of closed sessions). An error when it's none of those, another project's, or runs another
    /// project's Desk already (a session's lines count for one Desk).
    pub(crate) fn desk_lead_candidate(&self, project: &str, sid: &str) -> Result<(String, &'static str), String> {
        let found = self.read(|st| {
            let live = st.sessions.get(sid).map(|s| (s.project.clone(), shown_name(s), "live"));
            live.or_else(|| st.parked.iter().find(|p| p.session.origin.session_id == sid).map(|p| (p.session.project.clone(), shown_name(&p.session), "parked")))
        });
        let (of, name, state) = match found {
            Some(f) => f,
            None => crate::db::ended_session(sid).map(|(_, s)| (s.project.clone(), shown_name(&s), "ended")).ok_or("no such session")?,
        };
        if of != self.read(|st| st.desk.project_of(project).to_string()) {
            return Err(format!("{name} isn't a session of {}", self.desk_name(project)));
        }
        if let Some(other) = self.read(|st| st.desk.lead_of(sid)).filter(|p| p != project) {
            return Err(format!("{name} already runs {}'s Desk", self.desk_name(&other)));
        }
        Ok((name, state))
    }

    /// A name for a new lead of `project` no open or parked session goes by: "<project>-lead", else "-lead-2"…
    pub(crate) fn desk_lead_name(&self, project: &str) -> String {
        self.free_name(&format!("{}-lead", self.read(|st| st.desk.name_of(project).to_string())))
    }

    /// Every name an open or parked session goes by on the Desk and Board.
    pub(crate) fn names_taken(&self) -> Vec<String> {
        self.read(|st| st.sessions.iter().chain(st.parked.iter().map(|p| &p.session)).map(shown_name).collect())
    }

    /// `base`, else "<base>-2"…: the first no open or parked session goes by.
    fn free_name(&self, base: &str) -> String {
        let taken = self.names_taken();
        (1..).map(|n| if n == 1 { base.to_string() } else { format!("{base}-{n}") }).find(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n))).unwrap_or(base.to_string())
    }

    /// An item the lead gave to a new session (`ROUTE: #id -> new`): a hosted Claude started in the project's folder,
    /// named "<project>-<id>", that holds it and is sent it. If it can't start, the item says why (and the lead is told).
    pub(crate) fn desk_start_new(self: &Arc<Self>, s: crate::desk::hub::core::desk::NewStart) {
        let s = &s;
        let ready = |st: &Store| start_ready(st, s);
        // Claimed as starting since it was sent off (`DeskRun::new_starts`, #656): let go here when it won't start,
        // else once its session has it or couldn't start.
        if !self.write(|st| ready(st) || { st.desk.run.new_starts.remove(&s.id); false }) { return; }
        let name = self.free_name(&format!("{}-{}", self.read(|st| st.desk.name_of(&s.project).to_string()), s.id));
        // On a machine (the lead's `on:`, your choice on the item, or the Desk's setting: desk/hub/landing/remote_item.rs
        // `start_place`, #597): it starts in the Desk's clone there, from the latest main (`desk_remote_starts`).
        // Picked and claimed in one step (#661): two items starting at once on a Desk that spreads over several
        // machines count each other, so they go to different ones. Only to a place that can do it (#1021): each place
        // is asked what it has first, when Cue hasn't asked it lately.
        let named = self.read(|st| st.desk.item(&s.id).filter(|i| i.start_on.is_none()).and_then(|i| i.on_machine.as_ref()).map(|o| o.machine.clone()));
        self.desk_learn_fit(&s.project, named.as_deref(), false);
        let (place, full) = self.write(|st| {
            crate::desk::hub::landing::fit::on_moved(st, &s.id, now_ms());
            claim_place(st, s)
        });
        if let Some(fx) = full {
            return self.desk_done(fx);
        }
        let on = place.clone().ok().flatten();
        let dir = self.new_start_dir(s, &place, &on);
        // Its folder is one a session of the project already works in, or the one the lead named on a machine: trusted,
        // as you trust it there.
        // Its model (#620): the lead's on the route, else the Desk's default, else Claude Code's pick. Kept on the item,
        // so its card says what it started on.
        let asked = self.read(|st| st.desk.item(&s.id).map(|i| i.model.clone()).unwrap_or_default());
        let model = if asked.is_empty() { crate::desk::model_pick::default_of(&s.project) } else { asked };
        let opts = crate::hub::StartOpts { trust: true, machine: on.as_ref().map(|o| o.machine.clone()).unwrap_or_default(), extra: crate::desk::model_pick::flag(&model), ..Default::default() };
        let agent = self.session_origin(&s.by_sid).and_then(|o| crate::hosted::Agent::named(&o.harness)).unwrap_or(crate::hosted::Agent::Claude);
        let started = dir.and_then(|dir| crate::hub::start_hosted(self, agent, &dir, "", &name, &opts, &[]));
        // Moved off a holder (#364): its hand-off note goes with it, one written since it took the item.
        let moved = self.read(|st| st.desk.item(&s.id).and_then(|it| crate::desk::hub::core::desk::moved_from_of(st, it)));
        let note = moved.as_ref().and_then(|(sid, from, _)| sid.as_deref().and_then(crate::db::handoff).filter(|k| !k.note.is_empty() && k.note_ms >= *from)).map(|k| k.note).unwrap_or_default();
        let last = moved.map(|(_, _, last)| last).unwrap_or_default();
        // Started there: that machine's folder is remembered for the Desk's next item on it.
        if let (Some(o), Ok(_)) = (&on, &started) {
            crate::desk::machine_pref::remember(&s.project, &o.machine, &o.folder);
        }
        let sid = started.and_then(|v| v["session_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| "it started without a session id".to_string()));
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            // Held by its session from here (or not started): the claim goes in the same step, so the item never
            // reads as neither (#656).
            st.desk.run.new_starts.remove(&s.id);
            st.desk.run.start_machine.remove(&s.id);
            if !ready(st) { return fx; }
            // Kept off a place that can't do it (#1021): the lead hears why, unless its route said so.
            if crate::desk::hub::landing::fit::start_note(st, &s.id, now) {
                fx.items.push(s.id.clone());
            }
            let handoff = st.desk.item(&s.id).map(|it| crate::desk::hub::core::desk::handoff_words(it, &note, &last)).unwrap_or_default();
            if let (Ok(_), Some(it)) = (&sid, st.desk.item_mut(&s.id)) {
                it.model = if model.is_empty() { crate::desk::model_pick::DEFAULT.into() } else { model.clone() };
            }
            let given = sid.and_then(|sid| crate::desk::hub::core::desk::give_started(st, &s.id, &sid, (&s.by, &s.by_sid, &s.why), &handoff, now, &mut fx).map(|_| sid));
            match given {
                // Until its first turn ends, a route of the item to new finds it in this one (#656).
                Ok(sid) => _ = st.desk.run.started_for.insert(s.id.clone(), (sid, now)),
                Err(e) => start_failed(st, s, &e, now, &mut fx),
            }
            fx
        });
        self.desk_done(fx);
    }

    /// The folder new start `s` begins in: `place`'s error if it can't, its own copy in the Desk's clone on machine `on`,
    /// the repository it was routed to, else the Desk's folder.
    fn new_start_dir(&self, s: &crate::desk::hub::core::desk::NewStart, place: &Result<Option<crate::desk::copies::OnMachine>, String>, on: &Option<crate::desk::copies::OnMachine>) -> Result<String, String> {
        // Routed to another repository on this Mac (#635): it starts there.
        let in_repo = self.read(|st| st.desk.item(&s.id).and_then(|i| i.in_repo.as_ref()).map(|r| r.repo.clone()));
        match (place, on, in_repo) {
            (Err(e), _, _) => Err(e.clone()),
            // Where it starts, its copy and where it may edit agree, or it doesn't start (#1126).
            (_, Some(o), Some(repo)) => Err(format!("it was routed to {repo} on this Mac, and was to start on {}", crate::machines::display_name(&o.machine))),
            (_, None, Some(repo)) => self.in_repo_start_dir(&s.id, &repo),
            // Its folder there not made yet (#664): the project downloaded into it first, from its online home.
            // A Desk made on another machine has no folder here (#1020): only a folder that isn't there needs one.
            (_, Some(o), _) => crate::desk::hub::landing::remote_setup::ensure(&o.machine, &o.folder, &self.desk_folder(&s.project).unwrap_or_default())
                // A copy of its own there (#679), so items on one machine never mix their work.
                .and_then(|_| self.remote_start_dir(&s.project, &s.id, &o.machine, &o.folder)),
            _ => {
                let local = self.desk_folder(&s.project).ok_or_else(|| format!("no folder known for {}", s.project))?;
                // Its Desk lands on another machine (#1020): a copy of its own here too, cut from that machine's main as
                // Cue sent it here, and sent there at its DONE.
                if self.read(|st| crate::desk::hub::landing::lands_on::lands_elsewhere(st, &s.project)) {
                    return self.remote_start_dir(&s.project, &s.id, "", &local);
                }
                Ok(local)
            }
        }
    }

    /// The folder a new session for item `id`, routed to repository `repo` (its main checkout, #635), starts in: that
    /// checkout, once it's still a repository's main checkout here and the item holds no copy of another (#1126).
    /// Err: why it doesn't start, as the item and its lead are told.
    pub(crate) fn in_repo_start_dir(&self, id: &str, repo: &str) -> Result<String, String> {
        match crate::desk::hub::landing::main_line::main_checkout(repo) {
            Some((main, _)) if crate::desk::hub::landing::main_line::same_dir(&main, repo) => {}
            Some(_) => return Err(format!("{repo} isn't its repository's main checkout any more, so Cue can't make its copy there")),
            None => return Err(format!("{repo} isn't a git repository on this Mac any more")),
        }
        let tree = self.read(|st| st.desk.item(id).and_then(|i| i.tree.clone()));
        if let Some(t) = tree.filter(|t| !crate::desk::hub::landing::main_line::same_dir(&t.repo, repo)) {
            return Err(format!("it holds a copy of {} ({}), not of {repo}: its session would work in one repository and start in another", t.repo, t.path));
        }
        Ok(repo.to_string())
    }

    /// The folder a new lead of `project` starts in: the repository of a session of the project on this Mac (live,
    /// then parked), the project's own repository first: a folder you put in the project is another repository,
    /// whose sessions go by its own name.
    pub(crate) fn desk_folder(&self, project: &str) -> Option<String> {
        if let Some((folder, machine)) = self.read(|st| st.desk.spaces.get(project).map(|d| (d.folder.clone(), d.machine.clone()))) {
            // Made for a folder on another machine (#1020): none here, and that one is never looked at here.
            return machine.is_empty().then_some(folder);
        }
        let cwds: Vec<String> = self.read(|st| {
            let live = st.sessions.iter().map(|s| &s.origin);
            let parked = st.parked.iter().map(|p| &p.session.origin);
            live.chain(parked).filter(|o| o.machine.is_empty() && !o.cwd.is_empty()).cloned().collect::<Vec<_>>()
        })
        .into_iter()
        .filter(|o| crate::hub::crew_log::project_shown_for(o) == project)
        .map(|o| o.cwd)
        .collect();
        let cwd = folder_first(cwds, project)?;
        Some(crate::logs::repos::repo_root(&cwd).map(|r| r.to_string_lossy().into_owned()).unwrap_or(cwd))
    }

    /// The folder a loop the lead drafts for `project` runs in (#583), on this Mac: the one its line names (`folder`,
    /// "~/" for your home; its repository's main checkout when it's in one), else the project's Desk or sessions'
    /// (`desk_folder`), else a Desk by that name, else a repository by that name that a Desk or a session here works
    /// in: a folder you put into another project still goes by its own name.
    pub(crate) fn loop_folder(&self, project: &str, folder: &str) -> Option<String> {
        let at_root = |cwd: String| crate::logs::repos::repo_root(&cwd).map(|r| r.to_string_lossy().into_owned()).unwrap_or(cwd);
        if !folder.is_empty() {
            let home = std::env::var("HOME").unwrap_or_default();
            let f = match folder.strip_prefix("~/") {
                Some(rest) if !home.is_empty() => format!("{}/{rest}", home.trim_end_matches('/')),
                _ => folder.to_string(),
            };
            let f = f.trim_end_matches('/').to_string();
            return (f.starts_with('/') && std::path::Path::new(&f).is_dir()).then(|| at_root(f));
        }
        if let Some(f) = self.desk_folder(project) {
            return Some(f);
        }
        let (spaces, cwds) = self.read(|st| {
            let spaces: Vec<(String, String)> = st.desk.spaces.values().filter(|d| !d.folder.is_empty()).map(|d| (d.name.clone(), d.folder.clone())).collect();
            let live = st.sessions.iter().map(|s| &s.origin);
            let parked = st.parked.iter().map(|p| &p.session.origin);
            let cwds: Vec<String> = live.chain(parked).filter(|o| o.machine.is_empty() && !o.cwd.is_empty()).map(|o| o.cwd.clone()).collect();
            (spaces, cwds)
        });
        if let Some((_, f)) = spaces.iter().find(|(name, _)| name == project) {
            return Some(f.clone());
        }
        spaces.into_iter().map(|(_, f)| f).chain(cwds).find(|cwd| crate::model::own_project(cwd, "") == project).map(at_root)
    }

    /// What the lead is told before each message of yours: the project's items, who holds them, and the sessions it
    /// can hand work to, in one `<desk …>…</desk>` block (no `</desk>` inside it: the window strips the block by it).
    /// The whole block with the rules, as a lead not sent one yet reads it; nothing is noted as sent (`desk_block` is
    /// what messages carry). `lead`: the session told (left out of the sessions listed; "" for one not started yet).
    /// `with_skill`: how a lead works (for a session just made the lead: it has no such system prompt).
    /// With the routes it couldn't make that it's told of: `desk_told` once the message has reached it.
    pub(crate) fn desk_summary(&self, project: &str, lead: &str, with_skill: bool) -> (String, Vec<(String, String)>) {
        let now = now_ms();
        let lands = self.lands_for(project, lead);
        let (body, failed) = self.read(|st| {
            let p = block_parts(st, project, lead, &lands, &[], now);
            (format!("{}{}", block::whole(&p.lines), p.notes), p.failed)
        });
        (wrapped(&self.read(|st| block_open(st, project, "")), &body, Some(with_skill), lead), failed)
    }

    /// The Desk block message `text` to lead `lead` of `project` carries (#818): the whole block with the rules to a
    /// lead not sent one yet, after a hand-off, a compaction or a restart (`first`: always); the whole block every
    /// FULL_EVERY messages or when it asked; else only the lines that changed since the last one it was sent. Items
    /// `text` names (#<id>) are added in full. `going`: the message goes now (sent while it's at work is kept for its
    /// turn's end instead, and built again then: hub/send.rs `desk_fresh_held`), so it's noted as what the lead has.
    pub(crate) fn desk_block(&self, project: &str, lead: &str, text: &str, first: bool, going: bool) -> (String, Vec<(String, String)>) {
        let now = now_ms();
        let lands = self.lands_for(project, lead);
        let about = about_ids(text);
        let (open, body, failed, rules) = self.write(|st| {
            let p = block_parts(st, project, lead, &lands, &about, now);
            let compacted = st.sessions.get(lead).map_or(0, |s| s.compacted_ms);
            let sent = st.desk.run.blocks.get(project);
            let kind = if first { block::Kind::First } else { block::kind_for(sent, lead, compacted) };
            let mut quiet = false;
            let body = match (kind, sent) {
                (block::Kind::Changes, Some(s)) => {
                    let ops = block::diff(&s.base, &p.lines);
                    let said = block::changes(&s.base, &p.lines, &ops);
                    quiet = said == block::NOTHING;
                    format!("{CHANGES_HEAD}\n{said}")
                }
                _ => block::whole(&p.lines),
            };
            // Kept for its turn's end: built again as it goes, from what the lead has now.
            let busy = st.sessions.state(lead).as_deref() == Some("working") || st.sessions.compacting_since(lead) > 0;
            if going || !busy {
                let s = st.desk.run.blocks.entry(project.to_string()).or_default();
                match kind {
                    block::Kind::First => *s = block::Sent { sid: lead.to_string(), base: p.lines.clone(), rules_at: now, ..Default::default() },
                    block::Kind::Whole => (s.base, s.since_full, s.full_next) = (p.lines.clone(), 0, false),
                    block::Kind::Changes => (s.base, s.since_full) = (p.lines.clone(), s.since_full + 1),
                }
                // Nothing changed and nothing to add about an item: no block at all (#820). One kept for the lead's
                // turn end keeps its block, so it's made fresh as it goes (hub/send.rs `desk_fresh_held`).
                if quiet && p.notes.trim().is_empty() {
                    return (String::new(), String::new(), p.failed, false);
                }
            }
            let open = block_open(st, project, if kind == block::Kind::Changes { "changes" } else { "" });
            (open, format!("{body}{}", p.notes), p.failed, kind == block::Kind::First)
        });
        if open.is_empty() {
            return (String::new(), failed);
        }
        (wrapped(&open, &body, rules.then_some(first), lead), failed)
    }

    /// The lead asked for its whole Desk block (SHOW: desk): its next message carries it.
    pub(crate) fn desk_block_whole_next(st: &mut Store, project: &str) {
        st.desk.run.blocks.entry(project.to_string()).or_default().full_next = true;
    }

    /// How `project` lands and where its new sessions start, for its lead's block ("" for one not started yet).
    fn lands_for(&self, project: &str, lead: &str) -> String {
        if lead.is_empty() { String::new() } else { format!("{}\n{}", self.desk_lands_line(project).trim_end(), crate::desk::model_pick::lead_line(project)) }
    }

    /// The short, visible hand-off for the successor. The full routing context travels separately in the Desk block.
    pub(crate) fn desk_handoff_words(&self, project: &str, sid: &str, name: &str) -> String {
        self.read(|st| {
            let desk = st.desk.name_of(project);
            let lead = st.sessions.get(sid).map(shown_name).filter(|s| !s.is_empty()).unwrap_or_else(|| name.to_string());
            let intro = format!("{lead} now runs {desk}'s Desk.");
            let mut needing_route = st.desk.items.iter()
                .filter(|i| i.project == project && i.state == "new" && i.holder.is_none());
            let titles: Vec<_> = needing_route.by_ref().take(3)
                .map(|i| i.title.split_whitespace().collect::<Vec<_>>().join(" "))
                .map(|title| {
                    let mut chars = title.chars();
                    let mut short: String = chars.by_ref().take(64).collect();
                    if chars.next().is_some() {
                        short.push('…');
                    }
                    short
                })
                .collect();
            if titles.is_empty() {
                return format!("{intro} Nothing needs routing.");
            }
            let more = needing_route.count();
            let mut words = format!("{intro} Please route {}.", titles.join(", "));
            if more > 0 {
                words.push_str(&format!(" {more} more to route."));
            }
            words
        })
    }
}

fn idle_route(st: &Store, s: &crate::sessions::Session) -> bool {
    matches!(s.state.as_str(), "" | "idle" | "waiting")
        && !crate::desk::hub::stall::stall::still_at_it(st, &s.origin.session_id)
        && s.compacting_ms == 0
        && s.running.is_empty()
        && s.held.is_none()
        && s.queued.is_none()
        && !s.thread.last().is_some_and(|e| e.role == "you" && e.pending)
}

/// `tokens` of context as the Desk says it: "142k".
pub(crate) fn context_k(tokens: u64) -> String {
    format!("{}k", (tokens + 500) / 1000)
}

/// A session whose cache ran out takes no new work from this size up (docs/desk-routing-merged.md, rule 17): waking it
/// writes its whole context to the cache again.
pub(crate) const COLD_NEW_WORK_MAX: u64 = 60_000;

/// Show the size when a pending hand-off could affect a routing decision, or (`route`: a session the lead routes
/// to) when it is too big to wake cold for new work. No minutes counting down (#818): they changed every block.
/// `idle`: a route at its prompt (#995): its size always, and when its cache has run out, so the lead weighs waking it
/// against a new session by the numbers the Desk shows ("142k"; "30k, cache expired").
fn context_note(st: &Store, sid: &str, route: bool, idle: bool, now: u64) -> String {
    let Some(v) = st.insight.get(sid) else { return String::new() };
    let (tokens, until) = (v["tokens"].as_u64().unwrap_or(0), v["until_ms"].as_u64().unwrap_or(0));
    if !crate::hub::cache_tick::desk_will_hand_off(st, sid, v, now) {
        if route && cold_no_new_work(st, sid, now) {
            return format!(", {}, cold: no new work", context_k(tokens));
        }
        if !(route && idle && tokens > 0) {
            return String::new();
        }
        return match until {
            u if u > 0 && u <= now => format!(", {}, cache expired", context_k(tokens)),
            _ => format!(", {}", context_k(tokens)),
        };
    }
    format!(", {}, Cue will hand off when its cache runs out", context_k(tokens))
}

/// Session `sid`'s cache ran out and it's too big to wake for new work (COLD_NEW_WORK_MAX). Codex logs say no cache
/// time (0): never called cold.
fn cold_no_new_work(st: &Store, sid: &str, now: u64) -> bool {
    let Some(v) = st.insight.get(sid) else { return false };
    let (tokens, until) = (v["tokens"].as_u64().unwrap_or(0), v["until_ms"].as_u64().unwrap_or(0));
    until > 0 && until <= now && tokens >= COLD_NEW_WORK_MAX && !crate::hub::cache_tick::desk_will_hand_off(st, sid, v, now)
}

/// How many of a session's finished items its route names, and how many of each one's files.
const FINISHED_SHOWN: usize = 2;
const FINISHED_FILES: usize = 3;

/// The last items session `sid` finished on Desk `project` (#995), newest first, with their files: what it already
/// knows, for the lead to reuse it on work near those files rather than start a new session.
/// `, did #12 "Fix the header" (ui/a.js, ui/b.css +1 more), #9 "Logo"`; "" when none.
fn finished_note(st: &Store, project: &str, sid: &str) -> String {
    let mut done: Vec<&DeskItem> = st.desk.items.iter()
        .filter(|i| i.project == project && matches!(i.state.as_str(), "done" | "to_check" | "finishing"))
        .filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid)))
        .collect();
    done.sort_by_key(|i| std::cmp::Reverse(i.done_at.unwrap_or(i.updated)));
    let shown: Vec<String> = done.into_iter().take(FINISHED_SHOWN).map(|i| {
        let title: String = i.title.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'");
        let mut chars = title.chars();
        let mut short: String = chars.by_ref().take(60).collect();
        if chars.next().is_some() {
            short.push('…');
        }
        let mut one = format!("#{} \"{short}\"", i.id);
        if !i.files.is_empty() {
            let more = i.files.len().saturating_sub(FINISHED_FILES);
            let more = if more > 0 { format!(" +{more} more") } else { String::new() };
            one.push_str(&format!(" ({}{more})", i.files.iter().take(FINISHED_FILES).cloned().collect::<Vec<_>>().join(", ")));
        }
        one
    }).collect();
    if shown.is_empty() { String::new() } else { format!(", did {}", shown.join(", ")) }
}

/// Of the folders of a project's sessions (in order), the first in the repository named for `project`, else the first.
pub(crate) fn folder_first(cwds: Vec<String>, project: &str) -> Option<String> {
    let own = cwds.iter().position(|c| crate::model::own_project(c, "") == project).unwrap_or(0);
    cwds.into_iter().nth(own)
}

/// Whether new start `s` still goes: its item is on its Desk, not done, and waits on nothing.
fn start_ready(st: &Store, s: &crate::desk::hub::core::desk::NewStart) -> bool {
    st.desk.item(&s.id).is_some_and(|i| i.project == s.project && i.state != "done" && i.after.is_none())
}

/// Where new start `s` goes (`start_place`), claimed for it in the same step. A machine with its number of the Desk's
/// items at work already (#711, Desk settings): it waits for room there, with the Effects of that wait (Some), and
/// doesn't start now.
fn claim_place(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart) -> (Result<Option<crate::desk::copies::OnMachine>, String>, Option<crate::desk::hub::core::desk::Effects>) {
    let place = st.desk.item(&s.id).map(|i| crate::desk::hub::landing::remote_item::start_place(st, i)).unwrap_or(Ok(None));
    // Every slot taken where it would start (#798, that machine's at once): it waits for one. Your own Start now
    // asked first already (#712).
    let at = place.as_ref().ok().map(|p| p.as_ref().map(|o| o.machine.clone()).unwrap_or_default());
    if s.by != "You" && at.is_some_and(|m| !crate::desk::hub::turn::slots::free_on(st, &s.project, &m, &s.id)) {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        st.desk.run.new_starts.remove(&s.id);
        if start_ready(st, s) {
            room_wait(st, s, now_ms(), &mut fx);
            if let Some(it) = st.desk.item_mut(&s.id).filter(|i| i.room_wait) {
                it.slot_wait = true;
            }
        }
        return (place, Some(fx));
    }
    if let Ok(p) = &place {
        let m = p.as_ref().map(|o| o.machine.clone()).unwrap_or_default();
        let slot = st.desk.item(&s.id).is_some_and(|i| crate::desk::hub::landing::remote_item::takes_slot(i, &m));
        if slot && !crate::desk::hub::landing::remote_item::has_room(st, &s.project, &m) {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            st.desk.run.new_starts.remove(&s.id);
            if start_ready(st, s) {
                room_wait(st, s, now_ms(), &mut fx);
            }
            return (place, Some(fx));
        }
        st.desk.run.start_machine.insert(s.id.clone(), m);
    }
    (place, None)
}

/// New start `s` can't go anywhere now: each place it may start has its number of the Desk's items at work (#711).
/// The item waits queued with no holder and no machine, with the why it was started with, and starts by itself on
/// whichever place has room first (desk/hub/turn/queue.rs `machine_sweep`, #776).
fn room_wait(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) {
    let Some(it) = st.desk.item_mut(&s.id) else { return };
    if it.holder.is_some() {
        return;
    }
    let again = it.room_wait && it.state == "queued";
    (it.state, it.room_wait, it.next_for, it.after) = ("queued".into(), true, None, None);
    it.machine_wait.clear();
    if !s.why.trim().is_empty() {
        it.after_why = s.why.clone();
    }
    it.start_failed.clear();
    if !again {
        it.queued_at = now;
        it.updated = crate::desk::hub::core::desk::secs(now);
    }
    fx.items.push(s.id.clone());
}

/// Cue couldn't start a session for item `s.id` (`e`, why): it shows "couldn't start" with a retry, and the Desk's
/// lead is told now, not with your next message (it may be a while).
pub(crate) fn start_failed(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, e: &str, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) {
    let Some(it) = st.desk.item_mut(&s.id) else { return };
    it.start_failed = e.to_string();
    it.updated = crate::desk::hub::core::desk::secs(now);
    let words = format!("Cue couldn't start a new session for #{} ({}): {e}. It's still {}; ROUTE it to a session, or to new to try again.", it.id, it.title, it.state.replace('_', " "));
    let key = format!("start:{}", it.updated);
    fx.items.push(s.id.clone());
    // A row of its Desk's change feed, saved with the item.
    crate::desk::hub::lead::feed::raise(st, &s.project, &s.id, crate::desk::feed::ChangeKind::RouteFailed, words, &key, now);
}

/// How a block of changes only begins (#818).
const CHANGES_HEAD: &str = "Only what changed since your last Desk block; everything it doesn't name stands as it was, and an item given in one line keeps the done when, you'll see and files it had. SHOW: desk sends it whole, SHOW: #<id> an item in full.";

/// How the lead reads its block (#818): sent with the rules.
const BLOCK_GUIDE: &str = "Your Desk block gives items being routed, at work, finishing or paused in full; every other item is one line \
(number, title, state, holder, after #X), and the item a message is about is added in full. Cold sessions too big for new work that hold \
nothing are counted, not listed. Between whole blocks, a block marked changes=\"only\" carries only the lines that changed; anything it \
doesn't name stands as in the block before, and an item whose details stand is one short line. A message with no block: nothing changed. To see more, write a line of its own: SHOW: #<id> #<id> (those items in full, told at once) \
or SHOW: desk (the whole block, sent at once).";

/// The parts of a Desk block (#818): its lines (compared from block to block), and what goes with each message
/// apart from them (`notes`: routes it couldn't make, and items the message is about in full), with those routes.
struct Parts {
    lines: block::Lines,
    notes: String,
    failed: Vec<(String, String)>,
}

/// A block's lines as they're made.
#[derive(Default)]
struct Out {
    lines: block::Lines,
}

impl Out {
    fn heading(&mut self, key: &str, text: &str) {
        self.line(format!("h|{key}"), text.to_string());
    }
    fn gap(&mut self) {
        let n = self.lines.iter().filter(|(k, _)| k.starts_with("gap|")).count();
        self.line(format!("gap|{n}"), String::new());
    }
    /// A line; a key used already gets a number after it, so keys stay unique.
    fn line(&mut self, key: String, text: String) {
        let mut k = key.clone();
        let mut n = 1;
        while self.lines.iter().any(|(x, _)| *x == k) {
            n += 1;
            k = format!("{key}#{n}");
        }
        self.lines.push((k, text));
    }
    /// Each line of `text` under section `sec`.
    fn text(&mut self, sec: &str, text: &str) {
        for (i, l) in text.lines().enumerate() {
            self.line(format!("{sec}|{i}"), l.to_string());
        }
    }
}

/// The `<desk …>` opening's attributes: which Desk, and (`changes`) a block of changes only.
fn block_open(st: &Store, project: &str, changes: &str) -> String {
    let mut out = match st.desk.spaces.get(project) {
        Some(d) => format!("id=\"{}\" name=\"{}\" project=\"{}\"", project, d.name.replace('"', "'"), d.project.replace('"', "'")),
        None => format!("project=\"{}\"", project.replace('"', "'")),
    };
    if !changes.is_empty() {
        out.push_str(" changes=\"only\"");
    }
    out
}

/// The whole message's block: `<desk {open}>`, `body`, the rules when they go (`rules`: Some, with how a lead works
/// when true: the core alone to lead `lead` when it can open the Desk skills, else them all, #1031), `</desk>`. Cue's
/// own words say your name; the name line goes after that swap, so it says what it means.
fn wrapped(open: &str, body: &str, rules: Option<bool>, lead: &str) -> String {
    let mut text = format!("{open}>\n{body}");
    if let Some(skill) = rules {
        text.push('\n');
        text.push_str(crate::desk::ROUTING_GUIDANCE);
        text.push('\n');
        text.push_str(BLOCK_GUIDE);
        text.push('\n');
        text.push_str("\nAnswer the owner's question or request directly in plain language before any Desk command lines.\n");
        if skill {
            text.push('\n');
            text.push_str(&crate::desk::lead_skills::rules_for(lead));
            text.push('\n');
        }
    }
    let mut said = crate::owner::in_prompt(&text);
    if rules.is_some() {
        // Your name (owner.rs): running leads get it too, and Cue's own words above use it.
        said.push_str(&crate::owner::told_line());
    }
    // Titles and names are anyone's words: none of them may close the block early.
    format!("<desk {}</desk>", said.replace("</desk", "</ desk"))
}

/// The items message `text` is about: the #<id>s it names, in order, a few at most.
fn about_ids(text: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#')) {
        if let Some(id) = w.strip_prefix('#').filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())) {
            if !ids.iter().any(|i| i == id) {
                ids.push(id.to_string());
            }
        }
        if ids.len() >= 6 {
            break;
        }
    }
    ids
}

/// The parts of `project`'s block for lead `lead` (`lands`: how it lands, "" for none), with items `about` in full.
fn block_parts(st: &Store, project: &str, lead: &str, lands: &str, about: &[String], now: u64) -> Parts {
    let mut out = Out::default();
    let mut notes = String::new();
    let mut failed = vec![];
    block_head(st, project, lead, lands, now, &mut out);
    block_items(st, project, about, &mut out, &mut notes, &mut failed);
    block_routes(st, project, lead, &mut out, now);
    let paused = crate::desk::hub::away::pause::pause_block(project, now);
    if let Some(paused) = &paused {
        out.gap();
        out.text("pause", paused);
    }
    if let Some(away) = crate::desk::hub::away::away::away_block(st, project) {
        out.gap();
        out.text("away", &away);
    }
    block_fits(st, project, paused.is_some(), now, &mut out);
    Parts { lines: out.lines, notes, failed }
}

/// The lines that fit the Desk's moment (#1032): the basic ones, and the others only while they apply.
fn block_fits(st: &Store, project: &str, desk_paused: bool, now: u64, out: &mut Out) {
    use crate::desk::hub::lead::fits;
    let items: Vec<DeskItem> = st.desk.items.iter().filter(|i| i.project == project && i.state != "done").map(|i| shown(st, i)).collect();
    let m = fits::moment(st, project, &items, desk_paused, !crate::machines::list().is_empty(), now);
    out.gap();
    out.heading("fits", fits::HEADING);
    for (key, line) in fits::forms(&m) {
        out.line(format!("fits|{key}"), line);
    }
}

/// The block's opening lines: the lead told (its name, its context, how its project lands), and holds on its code.
fn block_head(st: &Store, project: &str, lead: &str, lands: &str, now: u64, out: &mut Out) {
    if !lead.is_empty() {
        let name = st.sessions.get(lead).map(shown_name)
            .or_else(|| st.desk.lead.get(project).filter(|l| l.sid == lead).map(|l| l.name.clone()))
            .unwrap_or_else(|| lead.chars().take(8).collect());
        out.line("head|lead".into(), format!("Desk lead: {name} (you){}", context_note(st, lead, false, false, now)));
        out.text("lands", lands);
        out.gap();
    }
    // Holds on this repository's code, every Desk's (#540): a lead that starts later, or after a compact, sees them.
    if let Some(holds) = crate::desk::holds::summary_line(st, project) {
        out.text("holds", &holds);
    }
}

/// Item `it` (as shown) goes in the block in full (#818): to route, at work, finishing or paused; else one line.
fn in_full(st: &Store, it: &DeskItem) -> bool {
    let to_route = it.state == "new" && it.holder.is_none() && !st.desk.run.new_starts.contains(&it.id);
    to_route || matches!(it.state.as_str(), "working" | "finishing" | "paused" | "needs_resume")
}

/// The block's items: to route, the others open, the parked ones; with the routes it couldn't make (`failed`), told
/// in `notes`, and the items `about` in full there when their line is short.
fn block_items(st: &Store, project: &str, about: &[String], out: &mut Out, notes: &mut String, failed: &mut Vec<(String, String)>) {
    let mut told = vec![];
    let (mut ready, open): (Vec<_>, Vec<_>) = st.desk.items.iter()
        .filter(|i| i.project == project && i.state != "done")
        .map(|i| shown(st, i))
        .partition(|i| i.state == "new" && i.holder.is_none() && !st.desk.run.new_starts.contains(&i.id));
    // In your order (#387): the one you dragged to the top first.
    ready.sort_by_key(crate::desk::hub::turn::act::queue_key);
    out.heading("needs", "Needs routing:");
    if ready.is_empty() {
        out.line("needs|none".into(), "None.".into());
    }
    let mut item = |it: &DeskItem, out: &mut Out| {
        let full = in_full(st, it);
        out.line(format!("it|{}", it.id), item_lines(st, it, full, failed, &mut told));
    };
    for it in &ready {
        item(it, out);
    }
    // Parked (#385, #391): listed apart, so they never read as waiting for a route.
    let (held, open): (Vec<_>, Vec<_>) = open.into_iter().partition(|i| i.state == "held");
    if !open.is_empty() {
        out.gap();
        out.heading("open", "Other open items:");
        for it in &open {
            item(it, out);
        }
    }
    if !held.is_empty() {
        out.gap();
        out.heading("parked", "Parked (the owner starts these themselves; don't ROUTE or START them):");
        for it in &held {
            item(it, out);
        }
    }
    let short: Vec<&DeskItem> = about.iter()
        .filter_map(|id| ready.iter().chain(open.iter()).chain(held.iter()).find(|i| i.id == *id))
        .filter(|i| !in_full(st, i))
        .collect();
    if !short.is_empty() {
        notes.push_str("\nIn full, as this message is about them:\n");
        for it in short {
            notes.push_str(&item_lines(st, it, true, &mut vec![], &mut vec![]));
            notes.push('\n');
        }
    }
    if !told.is_empty() {
        notes.push('\n');
    }
    for line in told {
        notes.push_str(&line);
    }
    // Its routes Cue couldn't make that it couldn't be told of then, as it was asking the user something (#248).
    if let Some(held) = st.desk.run.routes_held.get(project).filter(|h| !h.is_empty()) {
        notes.push_str(held);
        failed.push((format!("{ROUTES_HELD}{project}"), held.clone()));
    }
}

/// Item `id` of `project` in full, as SHOW: #<id> tells the lead (#818); None when it isn't one of the Desk's.
pub(crate) fn item_in_full(st: &Store, project: &str, id: &str) -> Option<String> {
    let it = st.desk.item(id).filter(|i| i.project == project)?;
    let it = shown(st, it);
    Some(item_lines(st, &it, true, &mut vec![], &mut vec![]))
}

/// Session `sid` holds an open item of `project`, or one waits for it.
fn holds_open(st: &Store, project: &str, sid: &str) -> bool {
    st.desk.items.iter().filter(|i| i.project == project && i.state != "done")
        .any(|i| i.holder.as_ref().or(i.next_for.as_ref()).is_some_and(|h| h.sid == sid || h.lead_sid == sid))
}

/// The block's routes: the Desk's sessions with work a line each, then the rest. A session too big to wake cold for
/// new work that holds nothing open is only counted (#818): the lead can't route new work to it (rule 17,
/// docs/desk-routing-merged.md); warm ones, small cold ones and ones holding an item stay listed.
fn block_routes(st: &Store, project: &str, lead: &str, out: &mut Out, now: u64) {
    // Sessions with work (#363) get a line each; the rest of the Desk's, idle with no recent item, under their own heading.
    let work = crate::desk::hub::core::members::with_work(st, project, now);
    let (listed, cold): (Vec<_>, Vec<_>) = routable(st, project).into_iter()
        .filter(|s| s.origin.session_id != lead && st.desk.on_desk(project, &s.origin.session_id))
        .partition(|s| !cold_no_new_work(st, &s.origin.session_id, now) || holds_open(st, project, &s.origin.session_id));
    let (on, older): (Vec<_>, Vec<_>) = listed.into_iter().partition(|s| work.contains(&s.origin.session_id));
    let mut on: Vec<_> = on.into_iter().map(|s| (idle_route(st, s), s)).collect();
    on.sort_by_key(|(idle, _)| !idle);
    out.gap();
    if on.is_empty() && older.is_empty() && cold.is_empty() {
        out.heading("routes", "No Desk sessions available. Use ROUTE: #<id> -> new for a new session.");
    } else {
        out.heading("routes", "Desk routes (or use ROUTE: #<id> -> new):");
    }
    for (_, s) in on {
        out.line(format!("s|{}", s.origin.session_id), format!("- {}", route_of(st, project, s, now)));
    }
    if !older.is_empty() {
        out.heading("older", "Older, idle with no recent item:");
        for s in older {
            out.line(format!("s|{}", s.origin.session_id), format!("- {}", route_of(st, project, s, now)));
        }
    }
    if !cold.is_empty() {
        out.line("cold|count".into(), format!("Also {} cold sessions too big for new work, holding nothing: not listed (no new work for them).", cold.len()));
    }
}

/// The block's routes as plain lines (#995): the feed's new-item messages carry them, so a short message routes by
/// the same list as the block.
pub(crate) fn summary_routes(st: &Store, project: &str, lead: &str, out: &mut String, now: u64) {
    let mut o = Out::default();
    block_routes(st, project, lead, &mut o, now);
    for (_, l) in o.lines.iter().filter(|(_, l)| !l.is_empty()) {
        out.push_str(l);
        out.push('\n');
    }
}

/// One session as a route: its name, its sid's start, its state, and its size when that matters; an idle one, its
/// size and the last items it finished on Desk `project` (#995).
fn route_of(st: &Store, project: &str, s: &crate::sessions::Session, now: u64) -> String {
    let sid = &s.origin.session_id;
    let id: String = sid.chars().take(8).collect();
    let mut r = format!("{} (sid:{id}", shown_name(s));
    if !s.origin.machine.is_empty() {
        r.push_str(&format!(", on {}", crate::machines::display_name(&s.origin.machine)));
    }
    let idle = idle_route(st, s);
    if idle {
        r.push_str(", idle");
    } else if matches!(s.state.as_str(), "waiting" | "stopped") && !s.running.is_empty() {
        // Its tests or build run on (#556): at work, not idle or waiting.
        r.push_str(&format!(", working: {}", s.running));
    } else if matches!(s.state.as_str(), "" | "idle" | "waiting") {
        r.push_str(", work pending");
    } else {
        r.push_str(&format!(", {}", s.state));
    }
    r.push_str(&context_note(st, sid, true, idle, now));
    if idle {
        r.push_str(&finished_note(st, project, sid));
    }
    r.push(')');
    r
}

/// Item `it`'s line in the Desk's block: in full (`full`: with when it's done, what you'll see and its files), else
/// short (#818). With the routes it couldn't make (into `failed`) and what the lead is told of them (into `told`).
fn item_lines(st: &Store, it: &DeskItem, full: bool, failed: &mut Vec<(String, String)>, told: &mut Vec<String>) -> String {
    let mut out = String::new();
    let kind = if it.kind.is_empty() { "no kind yet" } else { &it.kind };
    let status = match (it.stopped, it.loose.is_empty()) {
        (true, false) => "stopped, not committed".into(),
        (true, true) => "stopped".into(),
        _ if !it.waiting.is_empty() => format!("waiting: {}", it.waiting),
        _ if it.state == "held" => match it.held.as_ref().filter(|h| !h.2.is_empty()) {
            Some(h) => format!("parked: {}", h.2),
            None => "parked".into(),
        },
        _ => it.state.replace('_', " "),
    };
    out.push_str(&format!("- #{} {kind}: {} | {status}", it.id, it.title));
    if let Some(h) = &it.holder {
        out.push_str(&format!(" | held by {} ({})", h.name, h.kind));
        if !it.crew.is_empty() {
            out.push_str(&format!(" → {} (crew)", it.crew));
        }
    }
    if let Some(n) = it.next_for.as_ref().filter(|_| it.holder.is_none()) {
        out.push_str(&format!(" | next for {}", n.name));
    }
    // Cue is starting a new session for it (#656): taken, not waiting for a route.
    if it.holder.is_none() && st.desk.run.new_starts.contains(&it.id) {
        out.push_str(" | a new session is starting for it");
    }
    if let Some(a) = &it.after {
        out.push_str(&format!(" | after #{a}"));
    }
    out.push_str(&crate::desk::hub::turn::features::feature_words(st, it));
    if let Some((_, why)) = it.paused.as_ref().filter(|_| it.state == "paused") {
        out.push_str(&if why.is_empty() { " | RESUME it when it should go on".to_string() } else { format!(" | paused: {why}") });
    }
    item_wait(st, it, &mut out);
    item_question(st, it, full, &mut out);
    if full { item_details(it, &mut out) } else { item_short(it, &mut out) }
    item_refused(it, failed, told);
    out
}

/// Item `it` (as shown) waiting on the user: what it waits on, said (#1136), so the lead can answer it (ANSWER) or
/// bring it to the user without opening the session's chat. Its holder's question or card with its choices, the
/// question its turn ended on, or the lead's own ASK; in its short line cut to a few hundred characters.
fn item_question(st: &Store, it: &DeskItem, full: bool, out: &mut String) {
    if it.state != "needs_you" {
        return;
    }
    let lead = st.desk.lead.get(&it.project).map(|l| l.sid.as_str()).unwrap_or("");
    let (who, text, choices) = match &it.ask {
        Some(a) => {
            let sid = a["sid"].as_str().unwrap_or("");
            let who = if !lead.is_empty() && sid == lead { "your ASK" } else if a["kind"] == "question" { "its session asks" } else { "its session asks to allow" };
            let choices: Vec<&str> = a["choices"].as_array().map(|c| c.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            (who, a["text"].as_str().unwrap_or("").to_string(), choices)
        }
        None => ("its session asks", it.latest.clone(), vec![]),
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return;
    }
    const SHORT: usize = 300;
    let text = if !full && text.chars().count() > SHORT {
        format!("{}… (SHOW: #{} for all of it)", text.chars().take(SHORT).collect::<String>(), it.id)
    } else {
        text
    };
    out.push_str(&format!(" | {who}: \"{text}\""));
    if !choices.is_empty() {
        out.push_str(&format!(" (choices: {})", choices.join(" / ")));
    }
}

/// Item `it`'s own wait, said (#340): with nothing else shown it read as free to start, and was nudged by hand.
/// Waiting for a slot with its session, or next for one (#798); one with no session yet is said as waiting for room.
fn item_wait(st: &Store, it: &DeskItem, out: &mut String) {
    if crate::desk::hub::turn::slots::waits(st, it) && !(it.holder.is_none() && it.room_wait) {
        let m = crate::desk::hub::turn::slots::machine_of(st, it);
        let n = crate::desk::hub::landing::remote_item::machine_cap(st, &it.project, &m).unwrap_or(0);
        let on = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(&m) };
        let to = it.holder.as_ref().or(it.next_for.as_ref()).map_or("a new session".to_string(), |h| h.name.clone());
        out.push_str(&format!(" | waiting for a free slot on {on}, then to {to}: {n} of this Desk's items are at work there, its at once (the user's setting); it starts by itself as one finishes, in queue order"));
    } else if it.state == "queued" && it.holder.is_none() && it.room_wait {
        use crate::desk::hub::landing::remote_item::{machine_cap, start_places};
        let places = start_places(st, it);
        let each: Vec<String> = places.iter().map(|m| {
            let name = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) };
            format!("{name}: {}", machine_cap(st, &it.project, m).unwrap_or(0))
        }).collect();
        let name = crate::desk::hub::landing::remote_item::room_words(st, it).replace("This Mac", "this Mac");
        out.push_str(&format!(" | waiting for room on {name} (the user's setting for this Desk's items at once there: {}): it starts by itself on whichever has room first, picked then", each.join(", ")));
    } else if it.state == "queued" && it.tree_wait {
        out.push_str(&format!(" | {}", crate::desk::hub::landing::trees::copy_wait(st, &it.project, &it.tree_wait_repo)));
    } else if it.state == "working" && it.tree_wait && it.tree.is_none() {
        // At work without a copy (#566): in line for the next free one.
        out.push_str(&format!(" | at work where its holder is, in line for the next free copy of its repository ({}); COPY FIRST puts it first in that line", it.tree_wait_repo));
    }
}

/// Item `it`'s short line, on (#818): only what the lead acts on without asking (SEE: for an item missing a line, a
/// start that failed).
fn item_short(it: &DeskItem, out: &mut String) {
    if it.see.is_empty() {
        out.push_str(" | no you'll see yet");
    }
    if it.done_when.is_empty() {
        out.push_str(" | no done when yet");
    }
    if !it.start_failed.is_empty() {
        out.push_str(&format!(" | couldn't start a new session: {}", it.start_failed));
    }
}

/// Item `it`'s line, on: when it's done and what you'll see, its files, a start that failed.
fn item_details(it: &DeskItem, out: &mut String) {
    if !it.done_when.is_empty() {
        out.push_str(&format!(" | done when: {}", it.done_when));
    }
    // Its plain line for the user (#382); an open one without it, or without its check, is said so, for the lead to SEE: it.
    if !it.see.is_empty() {
        out.push_str(&format!(" | you'll see: {}", it.see));
    } else if it.state != "done" {
        out.push_str(" | no you'll see yet");
    }
    if it.done_when.is_empty() && it.state != "done" {
        out.push_str(" | no done when yet");
    }
    if !it.files.is_empty() {
        // Its own files only (desk/hub/core/desk.rs), and a few of them: the rest as a count.
        let more = it.files.len().saturating_sub(5);
        let more = if more > 0 { format!(" +{more} more") } else { String::new() };
        out.push_str(&format!(" | files: {}{more}", it.files.iter().take(5).cloned().collect::<Vec<_>>().join(", ")));
    }
    if !it.start_failed.is_empty() {
        out.push_str(&format!(" | couldn't start a new session: {}", it.start_failed));
    }
}

/// The routes, queues and reopens Cue couldn't make for item `it` (into `failed`), and what the lead is told of them.
fn item_refused(it: &DeskItem, failed: &mut Vec<(String, String)>, told: &mut Vec<String>) {
    if !it.route_failed.is_empty() {
        failed.push((it.id.clone(), it.route_failed.clone()));
        // Still new only when nobody holds it; else it stays where it is.
        let stays = match &it.holder {
            Some(h) => format!("It stays with {}.", h.name),
            None => "It's still new.".to_string(),
        };
        let why = match it.route_failed.strip_prefix(NEW_SESSION) {
            Some(e) => format!("Cue couldn't start a new session for #{}: {}. {stays}\n", it.id, e.trim().trim_start_matches('(').trim_end_matches(')')),
            None => format!("Cue couldn't route #{} to \"{}\": no session of this project goes by that name. {stays}\n", it.id, it.route_failed),
        };
        told.push(why);
    }
    if !it.after_refused.is_empty() {
        failed.push((it.id.clone(), it.after_refused.clone()));
        told.push(format!("Cue couldn't queue #{} after {}: it started now. If the two would clash (the same files), say how to order them.\n", it.id, it.after_refused));
    }
    if !it.reopen_refused.is_empty() {
        failed.push((it.id.clone(), it.reopen_refused.clone()));
        told.push(format!("Cue didn't reopen #{}: {}.\n", it.id, it.reopen_refused));
    }
}

#[cfg(test)]
mod tests {
    /// The folder a new session of a project starts in: one in the project's own repository before one you put in it.
    #[test]
    fn a_new_session_starts_in_the_projects_own_folder_first() {
        let pick = |c: &[&str], p| super::folder_first(c.iter().map(|s| s.to_string()).collect(), p);
        assert_eq!(pick(&["/nowhere/elsewhere", "/nowhere/app"], "app").as_deref(), Some("/nowhere/app"));
        assert_eq!(pick(&["/nowhere/elsewhere", "/nowhere/more"], "app").as_deref(), Some("/nowhere/elsewhere"));
        assert_eq!(pick(&[], "app"), None);
    }
}
