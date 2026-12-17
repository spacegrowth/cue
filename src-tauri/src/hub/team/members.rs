//! Crew for a Pi or Codex session (#1711). Neither has an Agent tool, so a lead of theirs asks Cue for a member with a
//! line of its reply (`CREW: <name> | <what to do>`), and Cue starts the member as a session of its own: the same agent,
//! in the lead's folder (on its machine), on the lead's model. The member is a row in its lead's crew like a Claude
//! teammate (sessions/team.rs, `session` set), so the crew drawer, Review, Diff, Commit and the Loops page take it as
//! they are. Its step is its session's (sessions/crew_members.rs); when its turn ends its reply goes to its lead as a
//! message, and its turn is its lead's, not a card of yours. `CREW TO: <name> | <message>` tells it more;
//! `CREW STOP: <name>` (or its Stop in the drawer) stops it. Claude sessions keep their Agent tool: nothing here runs
//! for them.

use crate::hosted::Agent;
use crate::hub::*;
use crate::sessions::crew_members::CALL;
use crate::sessions::team::{add_files, back_at_work, Teammate};
use crate::sessions::Kind;

/// The most members of one lead at work at once, when its Desk doesn't say.
const AT_ONCE: u32 = 4;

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
    /// `CREW: <name> | <what to do>`: a new member (or more for one that finished).
    Start { name: String, what: String },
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
            pair(rest).map(|(name, what)| CrewLine::Start { name, what })
        } else {
            None
        };
        let Some(line) = line else { continue };
        let (name, words) = match &line {
            CrewLine::Start { name, what } => (name, what.as_str()),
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
    /// start waits for its agent to come up), and what was refused told back to it. A Pi or Codex session's only.
    pub(in crate::hub) fn crew_lines_said(&self, origin: &Origin, texts: &[&str]) {
        if !takes_crew_lines(&origin.harness) {
            return;
        }
        let lines: Vec<CrewLine> = texts.iter().filter(|t| t.contains("CREW")).flat_map(|t| crew_lines(t)).collect();
        if lines.is_empty() {
            return;
        }
        let lead = origin.clone();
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
                    let r = h.crew_line(&lead, l).err();
                    if let Some(n) = name {
                        set_pending(&lead.session_id, &n, false);
                    }
                    r
                })
                .collect();
            if refused.is_empty() {
                return;
            }
            if let Err(e) = h.tell_lead(&lead.session_id, &format!("(Cue) {}", refused.join("\n"))) {
                eprintln!("cue: crew: couldn't tell {} what was refused: {e}", lead.session_id);
            }
        });
    }

    /// Cue's crew news `text` to lead `lead`: when it leads a loop, the loop takes it as Cue's (its turn stays the
    /// round's, as a Claude lead's teammate's news is), never as you writing to it.
    fn tell_lead(&self, lead: &str, text: &str) -> Result<String, String> {
        self.loops_cue_tells(lead, text);
        self.tell(lead, text, Kind::Crew)
    }

    /// One crew line of lead `lead`'s carried out: what was done, or why not (said back to it).
    fn crew_line(self: &Arc<Self>, lead: &Origin, line: CrewLine) -> Result<String, String> {
        let sid = lead.session_id.as_str();
        let named = |name: &str| self.read(|st| st.sessions.team(sid)).into_iter().find(|t| !t.session.is_empty() && t.in_team() && t.name.eq_ignore_ascii_case(name));
        match line {
            CrewLine::Start { name, what } => match named(&name) {
                Some(t) if t.working() => Err(format!("Refused: CREW: {name}: it's at work already. Tell it more with CREW TO: {name} | <message>.")),
                // One that finished takes the new part with what it knows: as a message.
                Some(t) => self.crew_message(sid, &t, &what),
                None => self.crew_start(lead, &name, &what),
            },
            CrewLine::To { name, text } => match named(&name) {
                Some(t) => self.crew_message(sid, &t, &text),
                None => Err(format!("Refused: CREW TO: {name}: no crew member of yours is named that. Start one with CREW: {name} | <what to do>.")),
            },
            CrewLine::Stop { name } => match named(&name) {
                Some(t) => self.crew_stop(sid, &t, false),
                None => Err(format!("Refused: CREW STOP: {name}: no crew member of yours is named that.")),
            },
        }
    }

    /// A new member `name` of lead `lead`, to do `what`: started as a session of its own, a row in the lead's crew.
    fn crew_start(self: &Arc<Self>, lead: &Origin, name: &str, what: &str) -> Result<String, String> {
        let sid = lead.session_id.as_str();
        let crew = self.read(|st| super::crew_set::crew_now(st, sid));
        if crew.mode == "off" {
            return Err(format!("Refused: CREW: {name}: Crew is off for this session, so start no members; do it yourself."));
        }
        let at_once = crew.at_once.unwrap_or(AT_ONCE).max(1) as usize;
        if self.read(|st| st.sessions.team(sid)).iter().filter(|t| !t.session.is_empty() && t.working()).count() >= at_once {
            return Err(format!("Refused: CREW: {name}: {at_once} crew members are at work already. Start it when one finishes."));
        }
        let agent = Agent::named(&lead.harness).ok_or("Cue starts crew for Pi and Codex")?;
        // On the lead's model (a Claude teammate runs on its lead's too).
        let model = (!lead.transcript_path.is_empty()).then(|| crate::steps::model_of(&lead.transcript_path)).flatten().unwrap_or_default();
        let opts = crate::hub::StartOpts { trust: true, machine: lead.machine.clone(), extra: crate::desk::model_pick::flag(&model), ..Default::default() };
        let lead_name = self.session_name(sid);
        let lead_name = if lead_name.trim().is_empty() { "your lead".to_string() } else { lead_name };
        let started = crate::hub::start_hosted(self, agent, &lead.cwd, &brief(name, &lead_name, what), name, &opts, &[]).map_err(|e| format!("Refused: CREW: {name}: Cue couldn't start it: {e}"))?;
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
        self.set_teammate(lead, &t.call, |m| {
            let now = now_ms();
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
            let _ = self.tell_lead(lead, &format!("(Cue) Your crew member {} was stopped by the user. Start it again with CREW TO: {} | <message> if its part is still needed.", t.name, t.name));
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
        let was_working = t.working();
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
            if let Err(e) = self.tell_lead(&lead, &words) {
                eprintln!("cue: crew: couldn't send {}'s reply to its lead: {e}", t.name);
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

    /// Session `sid` ended: a member of it at work stopped, as it won't report.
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
    }
}

#[cfg(test)]
mod tests {
    use super::{crew_lines, CrewLine};

    fn start(name: &str, what: &str) -> CrewLine {
        CrewLine::Start { name: name.into(), what: what.into() }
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
