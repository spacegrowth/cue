//! Crew for a Pi or Codex session (#1711). Neither has an Agent tool, so a lead of theirs asks Cue for a member with a
//! line of its reply (`CREW: <name> | <what to do>`), and Cue starts the member as a session of its own: the same agent,
//! in the lead's folder (on its machine), on the lead's model. The member is a row in its lead's crew like a Claude
//! teammate (sessions/team.rs, `session` set), so the crew drawer, Review, Diff, Commit and the Loops page take it as
//! they are. Its step is its session's (sessions/crew_members.rs); when its turn ends its reply goes to its lead as a
//! message, and its turn is its lead's, not a card of yours. `CREW TO: <name> | <message>` tells it more;
//! `CREW STOP: <name>` (or its Stop in the drawer) stops it. Claude sessions keep their Agent tool: nothing here runs
//! for them, but for a Desk's lead.
//! A Desk's lead of any agent (#1864) asks for a member for one quick check: read-only (its brief says so, and Cue's
//! guard refuses its changes), on a light model (`crew_model`), at most DESK_LEAD_AT_ONCE at once, stopped past
//! DESK_CREW_MS. It's never one of the Desk's routable sessions (desk/hub/core/desk.rs `routable`).

use crate::hosted::Agent;
use crate::hub::*;
use crate::sessions::crew_members::CALL;
use crate::sessions::team::{add_files, back_at_work, Teammate};
use crate::sessions::Kind;

/// The most members of one lead at work at once, when its Desk doesn't say.
const AT_ONCE: u32 = 4;

/// The most members of a Desk's lead at work at once: its quick checks, not the Desk's crew setting.
const DESK_LEAD_AT_ONCE: usize = 2;

/// How long a Desk lead's member may work before Cue stops it.
pub(crate) const DESK_CREW_MS: u64 = 10 * 60_000;

/// What heads crew news told a Desk lead again after its turn ended on an API error before it answered (#2043).
const CREW_AGAIN: &str = "Sent again: your turn ended on an error before you answered this.";

/// The light model a Claude Desk lead's member runs on unless the lead asks for another.
const DESK_CREW_MODEL: &str = "haiku";

/// The longest name a member takes.
const NAME_MAX: usize = 40;

/// Per lead: the members its last CREW and CREW TO lines name that Cue is still starting or telling (off the turn's
/// thread). A loop's round counts them at work, so its check never runs between a lead's turn and its crew starting.
static PENDING: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// The members lead `sid`'s crew lines name that Cue hasn't carried out yet, each once.
pub(crate) fn crew_pending(sid: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for (_, n) in crate::locking::lock(&PENDING, "crew pending").iter().filter(|(l, _)| l == sid) {
        if !names.iter().any(|m| m.eq_ignore_ascii_case(n)) {
            names.push(n.clone());
        }
    }
    names
}

/// One line of lead `sid`'s naming `name`: pending (`on`, one entry per line), or carried out (that line's entry
/// goes, so a second batch naming the same member keeps it pending until that batch is carried out too).
fn set_pending(sid: &str, name: &str, on: bool) {
    let mut p = crate::locking::lock(&PENDING, "crew pending");
    if on {
        p.push((sid.to_string(), name.to_string()));
    } else if let Some(i) = p.iter().position(|(l, n)| l == sid && n.eq_ignore_ascii_case(name)) {
        p.remove(i);
    }
}

/// One of a lead's crew lines.
#[derive(Debug, PartialEq)]
pub(crate) enum CrewLine {
    /// `CREW: <name> | <what to do>`: a new member (or more for one that finished). A trailing ` | model: <name>`
    /// asks for its model.
    Start { name: String, what: String, model: Option<String> },
    /// `CREW TO: <name> | <message>`.
    To { name: String, text: String },
    /// `CREW STOP: <name>`.
    Stop { name: String },
}

/// Whether a session of `harness` asks for crew with lines: Pi and Codex. Claude Code has its Agent tool.
pub(crate) fn takes_crew_lines(harness: &str) -> bool {
    matches!(harness, "pi" | "codex")
}

/// The crew lines of a reply `text`: each at a line's start (after a list mark or bold), outside code blocks. A
/// placeholder (`<name>`) is none.
pub(crate) fn crew_lines(text: &str) -> Vec<CrewLine> {
    let mut out = vec![];
    let mut code = false;
    for raw in text.lines() {
        let l = raw.trim();
        if l.starts_with("```") {
            code = !code;
            continue;
        }
        if code {
            continue;
        }
        let l = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).unwrap_or(l).trim_start();
        let l = if l.starts_with("**") { l.replacen("**", "", 2) } else { l.to_string() };
        let l = l.trim_start_matches('`');
        let pair = |rest: &str| rest.split_once('|').map(|(n, t)| (name_of(n), t.trim().trim_end_matches('`').trim().to_string()));
        let line = if let Some(rest) = l.strip_prefix("CREW STOP:") {
            let n = name_of(rest.split('|').next().unwrap_or(""));
            Some(CrewLine::Stop { name: n })
        } else if let Some(rest) = l.strip_prefix("CREW TO:") {
            pair(rest).map(|(name, text)| CrewLine::To { name, text })
        } else if let Some(rest) = l.strip_prefix("CREW:") {
            pair(rest).map(|(name, what)| {
                let (what, model) = model_apart(&what);
                CrewLine::Start { name, what, model }
            })
        } else {
            None
        };
        let Some(line) = line else { continue };
        let (name, words) = match &line {
            CrewLine::Start { name, what, .. } => (name, what.as_str()),
            CrewLine::To { name, text } => (name, text.as_str()),
            CrewLine::Stop { name } => (name, "-"),
        };
        if name.is_empty() || name.contains(['<', '>']) || name.chars().count() > NAME_MAX || words.is_empty() || words.starts_with('<') {
            continue;
        }
        out.push(line);
    }
    out
}

/// A member's name as written: trimmed of spaces, quotes and backticks.
fn name_of(s: &str) -> String {
    s.trim().trim_matches(|c| matches!(c, '`' | '"' | '\'' | '*')).trim().to_string()
}

/// What a new member is told first: its part, from whom, and that its last message is its report.
fn brief(name: &str, lead: &str, what: &str) -> String {
    format!(
        "You're crew member \"{name}\" of the session \"{lead}\", started by Cue to do one part of its work. Your part:\n\n{what}\n\nDo only your part, in your own files; don't commit. When you're done, end your turn with a short report: what you did, the files you changed, anything left open. Cue sends your last message to your lead, and its answers come to you as messages."
    )
}

/// A start line's part and the model it asks for: a trailing ` | model: <name>` taken off.
fn model_apart(what: &str) -> (String, Option<String>) {
    match what.rsplit_once('|').map(|(w, m)| (w, m.trim())) {
        Some((w, m)) if m.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("model:")) => {
            let m = m[6..].trim().trim_matches('`').trim();
            (w.trim().to_string(), (!m.is_empty() && !m.contains(['<', '>'])).then(|| m.to_string()))
        }
        _ => (what.to_string(), None),
    }
}

/// The model a new member starts on: the one its lead asked for, else for a Claude Desk lead the light one, else its
/// lead's own ("" for none: the agent picks).
pub(crate) fn crew_model(harness: &str, desk_lead: bool, lead_model: &str, asked: Option<&str>) -> String {
    match asked.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => m.to_string(),
        None if desk_lead && harness == "claude" => DESK_CREW_MODEL.to_string(),
        None => lead_model.to_string(),
    }
}

/// Whether a Desk lead's member started at `started_ms` has run past its time by `now`.
pub(crate) fn over_time(now: u64, started_ms: u64) -> bool {
    started_ms > 0 && now.saturating_sub(started_ms) >= DESK_CREW_MS
}

/// What a Desk lead's new member is told first: one quick check, read-only, short report. `rule`: the Desk's Ask me
/// before line ("" for none).
fn desk_brief(name: &str, lead: &str, what: &str, rule: &str) -> String {
    let mins = DESK_CREW_MS / 60_000;
    let rule = if rule.trim().is_empty() { String::new() } else { format!("\n\n{}", rule.trim()) };
    format!(
        "You're crew member \"{name}\" of the Desk lead \"{lead}\", started by Cue for one quick check:\n\n{what}\n\nYou only read and report: Cue refuses your edits in the project, commits, merges, pushes, releases, deletes, installs, builds and tests. Anything that should change goes in your report, and the lead files an item for it. You have about {mins} minutes. End your turn with a report of at most a few lines: Cue sends it to the lead and it wakes the lead, so keep it short.{rule}"
    )
}

/// The first line of a reply, short.
fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

/// `path` relative to `folder` when it's inside it.
fn relative(path: &str, folder: &str) -> String {
    let folder = folder.trim_end_matches('/');
    path.strip_prefix(folder).and_then(|r| r.strip_prefix('/')).map(str::to_string).unwrap_or_else(|| path.to_string())
}

impl Hub {
    /// Session `origin`'s turn ended having written `texts`: each crew line in them carried out, off this thread (a
    /// start waits for its agent to come up), and what was refused told back to it. A Pi or Codex session's, or a
    /// Desk lead's of any agent.
    pub(in crate::hub) fn crew_lines_said(&self, origin: &Origin, texts: &[&str]) {
        if !takes_crew_lines(&origin.harness) && self.read(|st| st.desk.lead_of(&origin.session_id).is_none()) {
            return;
        }
        let lines: Vec<CrewLine> = texts.iter().filter(|t| t.contains("CREW")).flat_map(|t| crew_lines(t)).collect();
        // One this turn had carried out already, read again (#2073), starts nobody again.
        let lines = self.fresh_lines(&origin.session_id, "crew", lines, |l| format!("{l:?}"));
        if lines.is_empty() {
            return;
        }
        let lead = origin.clone();
        // Asked while answering you (#2027): each member's report, or its stop, comes back to your chat.
        let reqs = self.read(|st| st.sessions.turn_reqs(&origin.session_id));
        for l in &lines {
            if let CrewLine::Start { name, .. } | CrewLine::To { name, .. } = l {
                set_pending(&lead.session_id, name, true);
            }
        }
        self.later(0, move |h| {
            let refused: Vec<String> = lines
                .into_iter()
                .filter_map(|l| {
                    let name = match &l {
                        CrewLine::Start { name, .. } | CrewLine::To { name, .. } => Some(name.clone()),
                        CrewLine::Stop { .. } => None,
                    };
                    // At work already: its next report is of what it was doing (#2027), not what this asks.
                    let busy = name.as_deref().is_some_and(|n| h.read(|st| st.sessions.team(&lead.session_id).iter().any(|t| t.name.eq_ignore_ascii_case(n) && t.working())));
                    let stop = if let CrewLine::Stop { name } = &l { Some(name.clone()) } else { None };
                    let r = h.crew_line(&lead, l).err();
                    if let Some(n) = &name {
                        set_pending(&lead.session_id, n, false);
                    }
                    if r.is_none() {
                        h.crew_asked(&lead.session_id, name.as_deref(), stop.as_deref(), &reqs, busy);
                    }
                    r
                })
                .collect();
            h.asked_save();
            if refused.is_empty() {
                return;
            }
            let words = format!("(Cue) {}", refused.join("\n"));
            h.tag_words(&words, &reqs);
            if let Err(e) = h.tell_lead(&lead.session_id, &words, None) {
                eprintln!("cue: crew: couldn't tell {} what was refused: {e}", lead.session_id);
            }
        });
    }

    /// Cue's crew news `text` to lead `lead`: when it leads a loop, the loop takes it as Cue's (its turn stays the
    /// round's, as a Claude lead's teammate's news is), never as you writing to it. News of member `about` (its report,
    /// its stop) carries what the lead asked it for you (#2027), so the lead's answer to it is your chat's.
    pub(super) fn tell_lead(&self, lead: &str, text: &str, about: Option<(&str, bool)>) -> Result<String, String> {
        if let Some((name, report)) = about {
            if self.write(|st| crate::desk::hub::turn::for_you::crew_answered(st, &crate::desk::hub::turn::for_you::crew_key(lead, name), text, report)) {
                self.asked_save();
            }
        }
        self.loops_cue_tells(lead, text);
        self.tell(lead, text, Kind::Crew)
    }

    /// Desk lead `lead`'s turn is ending on an API error (#2043): the crew news it took in (a member's report, its
    /// stop), never answered, each with the requests of yours it carried. News already told again isn't, so an error
    /// that keeps coming tells it once more, not on and on.
    pub(crate) fn crew_news_taken(&self, lead: &str) -> Vec<(String, Vec<u64>)> {
        if self.read(|st| st.desk.lead_of(lead).is_none()) {
            return Vec::new();
        }
        let took = self.read(|st| st.sessions.turn_took_in(lead));
        took.into_iter().filter(|e| e.cue && e.kind == Kind::Crew.as_str() && !e.text.contains(CREW_AGAIN)).map(|e| (e.text, e.reqs)).collect()
    }

    /// `crew_news_taken`'s news told lead `lead` again once its error is noted: still carrying your requests, so its
    /// answer is your chat's. Not to a lead left limited: its turn carries on after the limit with that news in it.
    pub(crate) fn crew_news_again(&self, lead: &str, news: Vec<(String, Vec<u64>)>) {
        if news.is_empty() || self.read(|st| st.sessions.state(lead).as_deref() == Some("limited")) {
            return;
        }
        for (text, reqs) in news {
            let text = format!("(Cue) {CREW_AGAIN}\n\n{}", text.strip_prefix("(Cue) ").unwrap_or(&text));
            self.write(|st| st.sessions.tag_words(&text, &reqs));
            if let Err(e) = self.tell(lead, &text, Kind::Crew) {
                eprintln!("cue: crew: couldn't tell {lead} its crew news again: {e}");
            }
        }
    }

    /// One crew line of lead `lead`'s carried out: what was done, or why not (said back to it).
    fn crew_line(self: &Arc<Self>, lead: &Origin, line: CrewLine) -> Result<String, String> {
        let sid = lead.session_id.as_str();
        // One whose session Cue closed after its report (crew_close.rs) isn't named: the lead's next CREW starts a new one.
        let named = |name: &str| self.read(|st| st.sessions.team(sid).into_iter().find(|t| !t.session.is_empty() && t.in_team() && t.name.eq_ignore_ascii_case(name) && (t.working() || st.sessions.state(&t.session).is_some())));
        match line {
            CrewLine::Start { name, what, model } => match named(&name) {
                Some(t) if t.working() => Err(format!("Refused: CREW: {name}: it's at work already. Tell it more with CREW TO: {name} | <message>.")),
                // One that finished takes the new part with what it knows: as a message.
                Some(t) => {
                    self.desk_room(sid, &t, &format!("CREW: {name}"))?;
                    self.crew_message(sid, &t, &what)
                }
                None => self.crew_start(lead, &name, &what, model.as_deref()),
            },
            CrewLine::To { name, text } => match named(&name) {
                Some(t) => {
                    self.desk_room(sid, &t, &format!("CREW TO: {name}"))?;
                    self.crew_message(sid, &t, &text)
                }
                None => Err(format!("Refused: CREW TO: {name}: no crew member of yours is named that. Start one with CREW: {name} | <what to do>.")),
            },
            CrewLine::Stop { name } => match named(&name) {
                Some(t) => self.crew_stop(sid, &t, false),
                None => Err(format!("Refused: CREW STOP: {name}: no crew member of yours is named that.")),
            },
        }
    }

    /// Whether a Desk lead `lead`'s member `t` may be set to work again: refused (as `said`, the line's head) when it
    /// isn't at work and DESK_LEAD_AT_ONCE are already. A member at work, or another lead's, always may.
    fn desk_room(&self, lead: &str, t: &Teammate, said: &str) -> Result<(), String> {
        if t.working() || self.read(|st| st.desk.lead_of(lead).is_none()) {
            return Ok(());
        }
        if self.read(|st| st.sessions.team(lead)).iter().filter(|m| !m.session.is_empty() && m.working()).count() >= DESK_LEAD_AT_ONCE {
            return Err(format!("Refused: {said}: {DESK_LEAD_AT_ONCE} crew members are at work already. Start it when one finishes."));
        }
        Ok(())
    }

    /// A new member `name` of lead `lead`, to do `what`: started as a session of its own, a row in the lead's crew.
    fn crew_start(self: &Arc<Self>, lead: &Origin, name: &str, what: &str, asked: Option<&str>) -> Result<String, String> {
        let sid = lead.session_id.as_str();
        // A Desk's lead: its quick checks, whatever the Desk's crew settings or its own say.
        let desk = self.read(|st| st.desk.lead_of(sid));
        let at_once = match &desk {
            Some(_) => DESK_LEAD_AT_ONCE,
            None => {
                let crew = self.read(|st| super::crew_set::crew_now(st, sid));
                if crew.mode == "off" {
                    return Err(format!("Refused: CREW: {name}: Crew is off for this session, so start no members; do it yourself."));
                }
                crew.at_once.unwrap_or(AT_ONCE).max(1) as usize
            }
        };
        if self.read(|st| st.sessions.team(sid)).iter().filter(|t| !t.session.is_empty() && t.working()).count() >= at_once {
            return Err(format!("Refused: CREW: {name}: {at_once} crew members are at work already. Start it when one finishes."));
        }
        let agent = Agent::named(&lead.harness).ok_or("Cue starts crew for Pi, Codex and Claude Code")?;
        // On the lead's model (a Claude teammate runs on its lead's too), a Claude Desk lead's on a light one.
        let lead_model = (!lead.transcript_path.is_empty()).then(|| crate::steps::model_of(&lead.transcript_path)).flatten().unwrap_or_default();
        let model = crew_model(&lead.harness, desk.is_some(), &lead_model, asked);
        let opts = crate::hub::StartOpts { trust: true, machine: lead.machine.clone(), extra: crate::desk::model_pick::flag(&model), ..Default::default() };
        let lead_name = self.session_name(sid);
        let lead_name = if lead_name.trim().is_empty() { "your lead".to_string() } else { lead_name };
        let first = match &desk {
            Some(d) => desk_brief(name, &lead_name, what, &self.read(|st| crate::desk::one_way::ask_first(&crate::desk::one_way::kinds(st.desk.project_of(d))))),
            None => brief(name, &lead_name, what),
        };
        let started = crate::hub::start_hosted(self, agent, &lead.cwd, &first, name, &opts, &[]).map_err(|e| format!("Refused: CREW: {name}: Cue couldn't start it: {e}"))?;
        let member = started["session_id"].as_str().unwrap_or_default().to_string();
        let now = now_ms();
        self.write(|st| {
            st.sessions.set_driven_by(&member, &format!("its lead ({lead_name})"));
            st.sessions.add_member(sid, Teammate {
                call: format!("{CALL}{member}"),
                agent_id: member.clone(),
                session: member.clone(),
                name: name.to_string(),
                asked: what.to_string(),
                what: first_line(what),
                state: "working".into(),
                step: "Starting".into(),
                step_ms: now,
                started_ms: now,
                ..Default::default()
            });
        });
        self.changed();
        Ok(format!("Started crew member {name}"))
    }

    /// `text` from lead `lead` to its member `t`: at work again (kept for its turn's end if it's at work).
    fn crew_message(&self, lead: &str, t: &Teammate, text: &str) -> Result<String, String> {
        self.tell(&t.session, text, Kind::Crew).map_err(|e| format!("Refused: CREW TO: {}: {e}", t.name))?;
        // A Desk lead's member gets its time again for the new work (`over_time` counts from its start).
        let desk_lead = self.read(|st| st.desk.lead_of(lead).is_some());
        self.set_teammate(lead, &t.call, |m| {
            let now = now_ms();
            if desk_lead && !m.working() {
                m.started_ms = now;
            }
            back_at_work(m, now);
            m.step = "Message from its lead".into();
            m.step_ms = now;
        });
        Ok(format!("Sent to {}", t.name))
    }

    /// Member `t` of lead `lead` stopped: its turn, if it's at work (its session stays, parked at its prompt). `yours`:
    /// you stopped it from the crew drawer, so its lead is told.
    pub(in crate::hub) fn crew_stop(&self, lead: &str, t: &Teammate, yours: bool) -> Result<String, String> {
        if !t.working() {
            return Ok(format!("{} isn't at work", t.name));
        }
        if self.read(|st| st.sessions.state(&t.session).as_deref() == Some("working")) {
            self.interrupt(&t.session)?;
        }
        let by = if yours { "by you" } else { "by its lead" };
        self.set_teammate(lead, &t.call, |m| {
            m.state = "stopped".into();
            m.step.clear();
            m.ended_ms = now_ms();
            m.summary = format!("Stopped {by}");
        });
        if yours {
            let _ = self.tell_lead(lead, &format!("(Cue) Your crew member {} was stopped by the user. Start it again with CREW TO: {} | <message> if its part is still needed.", t.name, t.name), Some((&t.name, false)));
        }
        Ok(format!("Stopped {}", t.name))
    }

    /// One of the crew drawer's buttons on member `t` that's a session of its own: stop, Resume and Send fixes go
    /// straight to it; None for the ones that work as a Claude teammate's (Review, Diff, Commit, Set aside).
    pub(in crate::hub) fn crew_member_action(&self, lead: &str, t: &Teammate, action: &str) -> Option<Result<String, String>> {
        if t.session.is_empty() {
            return None;
        }
        Some(match action {
            "stop" => self.crew_stop(lead, t, true),
            "resume" => self.crew_message(lead, t, "(Cue) Carry on with your part, and end your turn with your report when it's done.").map(|_| format!("Asked {} to carry on", t.name)),
            "fixes" => {
                let findings = if t.findings.is_empty() { "(the review listed none: check your work against what you were asked)".to_string() } else { t.findings.join("\n") };
                let r = self.crew_message(lead, t, &format!("Your work's review found these; fix them in your files, then end your turn with your report:\n{findings}"));
                self.set_teammate(lead, &t.call, |m| m.fix_rounds += 1);
                r.map(|_| format!("Sent the fixes to {}", t.name))
            }
            _ => return None,
        })
    }

    /// Session `origin`'s turn ended with `reply`: when it's a member at work in a lead's crew, its row is done (its
    /// files read off its log), its reply goes to its lead, and its review follows as a Claude teammate's does. The
    /// words for who its turn is for ("its lead (…)"); None when it's no member.
    pub(in crate::hub) fn crew_member_turn_ended(&self, origin: &Origin, reply: &str) -> Option<String> {
        let (lead, t) = self.read(|st| st.sessions.crew_lead_of(&origin.session_id))?;
        if !t.in_team() {
            return None;
        }
        let lead_origin = self.session_origin(&lead);
        let folder = lead_origin.as_ref().map(|o| o.cwd.clone()).unwrap_or_else(|| origin.cwd.clone());
        let files: Vec<String> = if origin.transcript_path.is_empty() { vec![] } else { crate::steps::edited_files_by(&origin.transcript_path).into_iter().map(|(f, _)| relative(&f, &folder)).collect() };
        // Or told more while at work, for a question of yours (#2027): the turn the kept message started is its answer.
        let was_working = t.working() || self.read(|st| st.desk.asked_for.open.get(&crate::desk::hub::turn::for_you::crew_key(&lead, &t.name)).is_some_and(|a| !a.skip));
        let now = now_ms();
        self.write(|st| st.sessions.with_teammate(&lead, &t.call, |m| {
            if m.working() {
                m.state = "done".into();
            }
            m.step.clear();
            m.quiet.clear();
            m.ended_ms = now;
            let line = first_line(reply);
            if !line.is_empty() && m.state != "stopped" {
                m.summary = line;
            }
            add_files(m, files, false);
        }));
        self.changed();
        let lead_name = self.session_name(&lead);
        if was_working {
            let words = format!("(Cue) Your crew member {name} finished. Its reply:\n\n{reply}\n\n(Tell it more with CREW TO: {name} | <message>; stop it with CREW STOP: {name}.)", name = t.name, reply = reply.trim());
            match self.tell_lead(&lead, &words, Some((&t.name, true))) {
                // A Desk lead's member is done with once its report reached its lead: its session closes (#1954).
                Ok(_) if self.read(|st| st.desk.lead_of(&lead).is_some()) => {
                    let (sid, name) = (origin.session_id.clone(), t.name.clone());
                    self.later(super::crew_close::CLOSE_AFTER_MS, move |h| h.close_crew_session(&sid, &name));
                }
                Ok(_) => {}
                Err(e) => eprintln!("cue: crew: couldn't send {}'s reply to its lead: {e}", t.name),
            }
            self.loops_mates_done(&lead);
            if let Some(o) = lead_origin {
                let call = t.call.clone();
                let lead = lead.clone();
                self.later(0, move |h| h.review_on_finish(&lead, &o, &call));
            }
        }
        Some(format!("its lead ({})", if lead_name.trim().is_empty() { "a session" } else { lead_name.trim() }))
    }

    /// Session `sid` ended: a member of it at work stopped, as it won't report, and its lead told so (#2027: it may
    /// have been asked something for you).
    pub(in crate::hub) fn crew_member_gone(&self, sid: &str) {
        let Some((lead, t)) = self.read(|st| st.sessions.crew_lead_of(sid)) else { return };
        if !t.working() {
            return;
        }
        self.set_teammate(&lead, &t.call, |m| {
            m.state = "stopped".into();
            m.step.clear();
            m.ended_ms = now_ms();
            m.summary = "Stopped: its session ended".into();
        });
        let words = format!("(Cue) Your crew member {} stopped: its session ended before it reported. Start it again with CREW: {} | <what to do> if its part is still needed.", t.name, t.name);
        if let Err(e) = self.tell_lead(&lead, &words, Some((&t.name, false))) {
            eprintln!("cue: crew: couldn't tell {lead} that {} ended: {e}", t.name);
        }
    }

    /// Each member of a Desk lead's still at work past its time as of `now` (`over_time`): its turn stopped, its row
    /// says so, and its lead is told. Run with the team's quiet check.
    pub(crate) fn crew_overtime_check(&self, now: u64) {
        let over: Vec<(String, Teammate)> = self.read(|st| {
            // Its machine's sleep isn't time it ran (slept.rs).
            let ran_till = |t: &Teammate| t.started_ms + crate::slept::awake_ms(st.sessions.get(&t.session).map_or("", |s| s.origin.machine.as_str()), t.started_ms, now);
            st.desk.lead.values().flat_map(|l| st.sessions.team(&l.sid).into_iter().filter(|t| !t.session.is_empty() && t.working() && over_time(ran_till(t), t.started_ms)).map(|t| (l.sid.clone(), t)).collect::<Vec<_>>()).collect()
        });
        for (lead, t) in over {
            // Its row first: a turn that ends while it's being stopped then sends no "finished" as well.
            self.set_teammate(&lead, &t.call, |m| {
                m.state = "stopped".into();
                m.step.clear();
                m.ended_ms = now;
                m.summary = format!("Stopped: over its {} minutes", DESK_CREW_MS / 60_000);
            });
            if self.read(|st| st.sessions.state(&t.session).as_deref() == Some("working")) {
                if let Err(e) = self.interrupt(&t.session) {
                    eprintln!("cue: crew: couldn't stop {} past its time: {e}", t.name);
                }
            }
            let words = format!("(Cue) Your crew member {} ran past its {} minutes, so Cue stopped it. File an item if the job needs longer.", t.name, DESK_CREW_MS / 60_000);
            if let Err(e) = self.tell_lead(&lead, &words, Some((&t.name, false))) {
                eprintln!("cue: crew: couldn't tell {lead} that {} was stopped: {e}", t.name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{crew_lines, CrewLine};

    fn start(name: &str, what: &str) -> CrewLine {
        CrewLine::Start { name: name.into(), what: what.into(), model: None }
    }

    #[test]
    fn a_start_line_may_ask_for_a_model_at_its_end() {
        assert_eq!(crew_lines("CREW: check | Read src/a.rs and say if it's used. | model: sonnet"), vec![CrewLine::Start { name: "check".into(), what: "Read src/a.rs and say if it's used.".into(), model: Some("sonnet".into()) }]);
        assert_eq!(crew_lines("CREW: check | Look. | Model: sonnet"), vec![CrewLine::Start { name: "check".into(), what: "Look.".into(), model: Some("sonnet".into()) }], "any case");
        assert_eq!(crew_lines("CREW: check | Look at a | b. | model: <name>"), vec![start("check", "Look at a | b.")], "a placeholder is no model");
        assert_eq!(crew_lines("CREW: check | Look at a | b."), vec![start("check", "Look at a | b.")], "a bar in its part stays");
    }

    #[test]
    fn a_claude_desk_leads_member_runs_light_another_leads_on_its_leads_model_and_an_asked_one_wins() {
        use super::crew_model;
        assert_eq!(crew_model("claude", true, "opus", None), "haiku");
        assert_eq!(crew_model("pi", true, "glm-5", None), "glm-5");
        assert_eq!(crew_model("codex", false, "gpt-5", None), "gpt-5");
        assert_eq!(crew_model("claude", true, "opus", Some("sonnet")), "sonnet");
        assert_eq!(crew_model("pi", true, "glm-5", Some(" ")), "glm-5", "a blank ask is none");
    }

    #[test]
    fn a_desk_leads_member_is_over_time_from_ten_minutes_after_it_started() {
        use super::{over_time, DESK_CREW_MS};
        assert_eq!(DESK_CREW_MS, 600_000);
        assert!(!over_time(1_000 + DESK_CREW_MS - 1, 1_000));
        assert!(over_time(1_000 + DESK_CREW_MS, 1_000));
        assert!(!over_time(500, 1_000), "a clock behind: not over");
        assert!(!over_time(DESK_CREW_MS * 5, 0), "no start known: never");
    }

    #[test]
    fn a_desk_leads_member_brief_says_read_only_short_report_and_the_desks_rule() {
        let b = super::desk_brief("survey", "Desk", "Which files use parse()?", "Ask me before: deleting files.");
        for part in ["crew member \"survey\" of the Desk lead \"Desk\"", "Which files use parse()?", "only read and report", "commits, merges, pushes, releases, deletes, installs, builds and tests", "the lead files an item", "about 10 minutes", "at most a few lines", "Ask me before: deleting files."] {
            assert!(b.contains(part), "{part}: {b}");
        }
        assert!(!super::desk_brief("s", "D", "x", "").ends_with("\n\n"));
    }

    #[test]
    fn crew_lines_are_read_at_a_lines_start_outside_code_and_placeholders_are_none() {
        let text = "Splitting this.\nCREW: parser | Build the parser in src/parse.rs.\n- **CREW:** `tests` | Write tests for it.\nCREW TO: parser | Also handle tabs.\nCREW STOP: tests\n```\nCREW: in-code | no\n```\nI said CREW: mid | line\nCREW: <name> | <what to do>\nCREW: lonely\ncrew: lower | no\nCREW STOP: <name>";
        assert_eq!(crew_lines(text), vec![
            start("parser", "Build the parser in src/parse.rs."),
            start("tests", "Write tests for it."),
            CrewLine::To { name: "parser".into(), text: "Also handle tabs.".into() },
            CrewLine::Stop { name: "tests".into() },
        ]);
        assert!(crew_lines(&format!("CREW: {} | x", "n".repeat(41))).is_empty(), "too long a name");
    }

    #[test]
    fn a_members_brief_says_its_part_and_that_its_last_message_is_its_report() {
        let b = super::brief("parser", "Build", "Build the parser.");
        assert!(b.contains("crew member \"parser\"") && b.contains("Build the parser.") && b.contains("don't commit") && b.contains("last message"), "{b}");
    }

    #[test]
    fn a_member_two_batches_name_stays_pending_until_both_are_carried_out() {
        let lead = "lead-pending-two-batches";
        super::set_pending(lead, "alpha", true);
        super::set_pending(lead, "Alpha", true);
        assert_eq!(super::crew_pending(lead), vec!["alpha".to_string()], "named once");
        super::set_pending(lead, "alpha", false);
        assert_eq!(super::crew_pending(lead), vec!["Alpha".to_string()], "the second batch's line (as it named it) is still to come");
        super::set_pending(lead, "alpha", false);
        assert!(super::crew_pending(lead).is_empty());
    }
}
