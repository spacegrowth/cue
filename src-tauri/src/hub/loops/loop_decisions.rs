//! A loop's decisions (docs/cue-loops.md §4): the judgment calls its lead made that the goal didn't settle. The
//! lead writes each as one line of its text, `DECISION: what | why: … | files: a.rs, b.rs`, and its teammates do
//! the same (their lines come in the lead's stream under their Agent call, or the lead repeats them as
//! `DECISION (name): …`). Cue reads them off the stream into the run (db `Run::decisions`), newest shown first.
//!
//! You can Keep one (a note for you) or Change it. A change to a running loop waits for the next round (a turn under
//! way is never cut into): that round's message carries it, or, when the check passes with a change waiting, a round
//! of its own does. On a loop that ended and isn't committed it starts a round at once, as Send fixes does; a
//! committed one is left as it is (New loop from this, in the window, starts one with the change).
//!
//! Reversible or one-way (§8.13): each line also says `kind: reversible | one-way` and why, and a one-way one says what
//! it `does:`. One-way (it can't be undone from the loop's folder) is decided before it's acted on: its lead writes the
//! line and ends its turn, and the run stops for you ("decide"): Approve (it goes ahead in the same round), Change (do
//! this instead) or Stop. Reversible ones go ahead and are logged. The loop's setting says which wait for you: one-way
//! ones (the default), every one, or none. Whatever its lead says, Cue counts one-way a decision that touches a
//! sign-off path, a file outside the folder, tests taken out, or a command loop_oneway.rs knows can't be undone, and
//! its own watch on the lead's shell commands stops the run on such a command (every setting): it's never answered
//! for you.
//!
//! Once per trigger: `Claim` keeps a second Change / Send fixes click, a second review or check of one round, and a
//! second pass of the scheduler from doing the same work twice while the first is under way.

use crate::hub::*;
use crate::db::{self, LoopDecision as Decision, Round, Run};
use std::collections::HashSet;
use std::sync::Mutex;

/// One `DECISION:` line as the lead wrote it: what it chose, why, the files it affects, and the teammate it repeats
/// it for ("": its own).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Line {
    pub text: String,
    pub why: String,
    pub files: Vec<String>,
    pub by: String,
    /// "reversible", "one-way", or "" (not said), and why in its words; what a one-way one would do.
    pub kind: String,
    pub kind_why: String,
    pub does: String,
}

/// The `DECISION:` lines in `text` (any case; a list mark or bold around it is fine).
pub(crate) fn decisions_in(text: &str) -> Vec<Line> {
    text.lines().filter_map(decision_line).collect()
}

fn decision_line(line: &str) -> Option<Line> {
    let l = line.trim().trim_start_matches(['-', '*', '>', '`', ' ']).trim();
    let head = l.get(..8)?;
    if !head.eq_ignore_ascii_case("decision") {
        return None;
    }
    let rest = l[8..].trim_start();
    let (by, rest) = match rest.strip_prefix('(') {
        Some(r) => {
            let (name, after) = r.split_once(')')?;
            (name.trim().to_string(), after)
        }
        None => (String::new(), rest),
    };
    let body = rest.trim_start().strip_prefix(':')?.trim().trim_start_matches("**").trim().trim_end_matches(['*', '`']).trim();
    let mut parts = body.split('|').map(str::trim);
    let text = parts.next().unwrap_or("").to_string();
    if text.is_empty() || text.eq_ignore_ascii_case("what you chose") {
        return None;
    }
    let mut out = Line { text, by, ..Default::default() };
    for p in parts {
        let low = p.to_lowercase();
        if low.starts_with("why:") {
            out.why = p[4..].trim().to_string();
        } else if low.starts_with("files:") {
            out.files = p[6..].split([',', ' ']).map(|f| f.trim().trim_matches('`').to_string()).filter(|f| !f.is_empty() && f != "none").collect();
        } else if low.starts_with("kind:") {
            (out.kind, out.kind_why) = kind_of(p[5..].trim());
        } else if low.starts_with("does:") {
            out.does = p[5..].trim().trim_matches('`').trim().to_string();
        }
    }
    Some(out)
}

/// A `kind:` part's words: the kind ("one-way", "reversible", "" when it's neither) and the reason after it.
fn kind_of(s: &str) -> (String, String) {
    let low = s.to_lowercase();
    let (kind, len) = if let Some(w) = ["one-way", "one way", "oneway", "irreversible"].iter().find(|w| low.starts_with(*w)) {
        ("one-way", w.len())
    } else if low.starts_with("reversible") {
        ("reversible", "reversible".len())
    } else {
        return (String::new(), s.to_string());
    };
    let why = s[len..].trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '-' | '—' | '–' | '(')).trim_end_matches(')').trim();
    (kind.to_string(), why.to_string())
}

/// Why Cue counts decision `l` one-way whatever its lead called it ("" it doesn't), in a run in folder `cwd` with
/// sign-off paths `signoff`, `approved` the commands you've approved and it hasn't run yet (`home`: the user's home
/// folder).
pub(crate) fn cue_one_way(l: &Line, cwd: &str, signoff: &[String], approved: &[String], home: &str) -> String {
    if let Some(f) = l.files.iter().find(|f| signoff.iter().any(|g| db::glob_match(g, f))) {
        return format!("it touches a sign-off path ({f})");
    }
    if let Some(f) = l.files.iter().find(|f| super::loop_outside::outside(f, cwd, home).is_some()) {
        return format!("it changes a file outside the loop's folder ({f})");
    }
    let words = format!("{} {}", l.text, l.why).to_lowercase();
    let takes_out = ["delete", "remove", "skip", "drop", "disable"].iter().any(|w| words.contains(w));
    if let Some(f) = l.files.iter().find(|f| takes_out && crate::changes::loops::is_test_file(f)) {
        return format!("it takes tests out ({f})");
    }
    for cmd in super::loop_oneway::commands_in(&l.text, &l.does) {
        if let Some(o) = super::loop_oneway::one_way(&cmd, cwd, home).into_iter().find(|o| !approved.contains(&o.key)) {
            return o.why;
        }
    }
    String::new()
}

/// Whether a decision waits for you before it's acted on, by the loop's setting `mode` ("oneway", "every", "none"; ""
/// is "oneway"): every one Cue counts one-way (`cue`) does, whatever the setting.
pub(crate) fn waits_for_you(mode: &str, kind: &str, cue: &str) -> bool {
    !cue.is_empty()
        || match mode {
            "every" => true,
            "none" => false,
            _ => kind == "one-way",
        }
}

/// A decision that waits for your answer.
pub(super) fn asking(d: &Decision) -> bool {
    d.status == "asking"
}

/// Your answer to a decision that asked, as its lead gets it.
fn answer_line(d: &Decision) -> String {
    let does = if d.does.is_empty() { String::new() } else { format!(" (`{}`)", d.does) };
    if d.status == "changed" {
        format!("- Not that: {}{does}. Do this instead: {}", d.text, d.change)
    } else {
        format!("- Approved: {}{does}. Go ahead with it.", d.text)
    }
}

/// A decision's words compared between lines: lower case, letters and digits only (the lead repeating a
/// teammate's line is the same decision).
fn same_words(s: &str) -> String {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What the lead is told to redo for decision `d`.
pub(crate) fn change_message(d: &Decision) -> String {
    let files = if d.files.is_empty() { String::new() } else { format!(" (files: {})", d.files.join(", ")) };
    format!("You decided {} in round {}; the user wants {} instead. Redo what depended on it{files}, then continue.", d.text, d.round, d.change)
}

/// How the lead's message about an edit of its loop starts.
pub(crate) const EDIT_HEAD: &str = "The user changed this loop:";

/// Run `r`'s edit taken for round `n`: `sent`, dropped; else back with what waits to be told, first.
fn edit_sent(r: &mut Run, n: u32, sent: bool) {
    if r.edited_round != n || r.edited_taken.is_empty() {
        return;
    }
    let taken = std::mem::take(&mut r.edited_taken);
    if !sent {
        let newer = std::mem::take(&mut r.edited);
        r.edited = taken;
        for k in newer {
            if !r.edited.contains(&k) {
                r.edited.push(k);
            }
        }
    }
    r.edited_round = 0;
}

/// What the lead is told of an edit of its loop while it ran: each of `keys` (the fields that changed) as run `r` has
/// it now, in one paragraph.
pub(crate) fn edit_message(r: &Run, keys: &[String]) -> String {
    let said: Vec<String> = keys.iter().filter_map(|k| Some(match k.as_str() {
        "goal" => format!("the goal is now: {}", r.goal.trim_end_matches('.')),
        "done_when" => format!("it's done when: {}", r.done_when.trim_end_matches('.')),
        "check_cmd" if r.check_cmd.is_empty() => "Cue's reviewer judges whether it's done (no check command)".to_string(),
        "check_cmd" => format!("Cue's check is now `{}`", r.check_cmd),
        "max_rounds" => format!("it has up to {} round{}", r.max_rounds, if r.max_rounds == 1 { "" } else { "s" }),
        "time_min" => format!("its time budget is {} minutes", r.time_min),
        "spend_usd" => format!("its spend budget is {}", super::loop_spend::usd(r.spend_usd)),
        "scope" if r.scope.is_empty() => "it may change any file in its folder".to_string(),
        "scope" => format!("change only files under: {}", r.scope.join(", ")),
        "signoff" if r.signoff.is_empty() => "no paths need the user's sign-off".to_string(),
        "signoff" => format!("these paths need the user's sign-off before a commit: {}", r.signoff.join(", ")),
        "on_green" if r.on_green == "commit" => "once it's done, it's committed on its branch".to_string(),
        "on_green" => "once it's done, it waits for the user (no commit)".to_string(),
        "reviewer_model" if r.reviewer_model == "off" => "no reviewer reads its rounds".to_string(),
        "reviewer_model" => "the reviewer changed".to_string(),
        "decide" => match r.decide.as_str() {
            "every" => "every decision now waits for the user before you act on it (write its DECISION line, then end your turn)",
            "none" => "decide everything yourself and carry on; the user reads your DECISION lines afterwards",
            _ => "only one-way decisions wait for the user before you act on them",
        }.to_string(),
        _ => return None,
    })).collect();
    format!("{EDIT_HEAD} {}. Work to this from now on.", said.join("; "))
}

/// A change of yours waiting for its round.
pub(super) fn waiting(d: &Decision) -> bool {
    d.status == "changed" && d.applied_round == 0
}

/// Some work on one thing under way (a run's act, a round's review or check, the scheduler's pass): held while it
/// lasts, so a second trigger for the same thing finds it taken and does nothing. Never waited on.
pub(crate) struct Claim(String);

static CLAIMED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

impl Claim {
    /// `key` claimed, or None when something holds it already.
    pub(crate) fn take(key: String) -> Option<Claim> {
        let mut held = crate::locking::lock(&CLAIMED, "work under way");
        // Built only once it's ours: a Claim dropped here would take the lock again.
        if held.get_or_insert_with(HashSet::new).insert(key.clone()) { Some(Claim(key)) } else { None }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut held = crate::locking::lock(&CLAIMED, "work under way");
        if let Some(set) = held.as_mut() {
            set.remove(&self.0);
        }
    }
}

impl Hub {
    /// Something hosted session `sid` said (`agent`: the teammate's Agent call it came from): each `DECISION:` line
    /// in it is kept on the run it leads, once (a line the lead repeats for a teammate isn't a second decision). One
    /// that waits for you (one-way, or by the loop's setting) asks: the run stops for you once its lead's turn ends,
    /// and when its lead won't stop by itself (it called it reversible, or decides everything) its turn is stopped now.
    pub(crate) fn loop_said(&self, sid: &str, text: &str, agent: Option<&str>) {
        if !text.to_ascii_lowercase().contains("decision") {
            return;
        }
        let lines = decisions_in(text);
        if lines.is_empty() {
            return;
        }
        let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && !r.closed()) else { return };
        let mate = self.loop_mate_name(sid, agent);
        let root = format!("{}/", run.cwd.trim_end_matches('/'));
        let home = std::env::var("HOME").unwrap_or_default();
        let now = now_ms();
        let (mut added, mut cut_in) = (0, false);
        db::update_run(&run.id, |r| {
            for l in lines {
                if r.decisions.iter().any(|d| same_words(&d.text) == same_words(&l.text)) {
                    continue;
                }
                let files: Vec<String> = l.files.iter().map(|f| f.strip_prefix(&root).unwrap_or(f).to_string()).collect();
                let cue = cue_one_way(&Line { files: files.clone(), ..l.clone() }, &r.cwd, &r.signoff, &r.approved, &home);
                let kind = if cue.is_empty() { l.kind.clone() } else { "one-way".to_string() };
                // Only a run at work asks: one that ended keeps the line as said.
                let asks = r.active() && waits_for_you(&r.decide, &kind, &cue);
                // Its lead stops by itself for a one-way one it named (unless it decides everything) and, by the
                // setting, for every one; otherwise Cue stops its turn.
                cut_in |= asks && !(r.decide == "every" || (r.decide != "none" && l.kind == "one-way"));
                let by = if l.by.is_empty() { mate.clone() } else { l.by };
                let id = format!("d{}", r.decisions.len() + 1);
                let status = if asks { "asking" } else { "open" };
                r.decisions.push(Decision { id, text: l.text, why: l.why, files, by, round: r.round, of: r.max_rounds, at_ms: now, status: status.into(), kind, kind_why: l.kind_why, does: l.does, cue, asked: asks, ..Default::default() });
                added += 1;
            }
        });
        if cut_in {
            self.loop_cut_in(&run.id);
        }
        if added > 0 {
            self.loops_changed();
        }
    }

    /// A shell command hosted session `sid` (or a teammate of it: `agent`) runs, as its call is seen: one that can't be
    /// undone from the folder of the loop it leads (loop_oneway.rs) goes through only when you approved that very
    /// command on the run, and that approval is used up by it; anything else (another push, a force-push, a push to
    /// main, the same push a second time) is a one-way decision Cue makes it ask, and its lead's turn is stopped. In
    /// every setting: it's Cue's own stop.
    pub(crate) fn loop_sees_command(&self, sid: &str, cmd: &str, agent: Option<&str>) {
        let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.active()) else { return };
        let home = std::env::var("HOME").unwrap_or_default();
        let hits = super::loop_oneway::one_way(cmd, &run.cwd, &home);
        if hits.is_empty() {
            return;
        }
        let mate = self.loop_mate_name(sid, agent);
        let short: String = if cmd.chars().count() > 120 { cmd.chars().take(119).chain(['…']).collect() } else { cmd.to_string() };
        let now = now_ms();
        let mut asks = false;
        db::update_run(&run.id, |r| {
            // Every part you approved: let through, each approval used up. One you didn't: the whole command asks (and
            // the approvals stay for when it's run as approved).
            let Some(o) = hits.iter().find(|o| !r.approved.contains(&o.key)) else {
                r.approved.retain(|a| !hits.iter().any(|o| o.key == *a));
                return;
            };
            asks = true;
            // Asked already (its lead named it, or ran it twice): one question is enough.
            let known = |d: &Decision| asking(d) && super::loop_oneway::commands_in(&d.text, &d.does).iter().any(|c| super::loop_oneway::one_way(c, &r.cwd, &home).iter().any(|x| x.key == o.key));
            if r.decisions.iter().any(known) {
                return;
            }
            let id = format!("d{}", r.decisions.len() + 1);
            r.decisions.push(Decision {
                id, text: format!("Run `{short}`"), by: mate, round: r.round, of: r.max_rounds, at_ms: now, status: "asking".into(),
                kind: "one-way".into(), kind_why: o.why.clone(), does: cmd.to_string(), cue: o.why.clone(), asked: true, ..Default::default()
            });
        });
        if asks {
            self.loop_cut_in(&run.id);
        }
        self.loops_changed();
    }

    /// The lead of run `id` stopped mid-turn (off this thread), because a decision asks: its turn ends as stopped, and
    /// the run stops for you there (`loop_turn_ended`).
    fn loop_cut_in(&self, id: &str) {
        let id = id.to_string();
        self.later(0, move |h| {
            let Some(run) = db::run(&id).filter(|r| r.status == "working" && r.decisions.iter().any(asking)) else { return };
            if h.read(|st| st.sessions.state(&run.session_id).as_deref() == Some("working")) {
                let _ = h.interrupt(&run.session_id);
            }
        });
    }

    /// The run stops for you on the decisions that ask ("decide"): what it wants to do, and why it waits.
    pub(super) fn loop_stop_decide(&self, run: Run) {
        let asks: Vec<&Decision> = run.decisions.iter().filter(|d| asking(d)).collect();
        let why = match asks.as_slice() {
            [d] if d.kind == "one-way" => format!("A one-way decision waits for you: {}", d.text),
            [d] => format!("A decision waits for you: {}", d.text),
            many => format!("{} decisions wait for you before it acts on them.", many.len()),
        };
        self.loop_stop_as(run, "decide", &why);
    }

    /// Whether a decision of run `id` waits for your answer (read as kept).
    pub(super) fn loop_asking(&self, id: &str) -> bool {
        db::run(id).is_some_and(|r| r.decisions.iter().any(asking))
    }

    /// A stop's files (`files`, the loop's folder's or absolute outside it) that decisions of run `id` name: those
    /// decisions are one-way, Cue's word (`why`), whatever their lead called them.
    pub(super) fn loop_mark_one_way(&self, id: &str, files: &[String], why: &str) {
        let hit = |d: &Decision| d.files.iter().any(|f| files.iter().any(|g| g == f || g.ends_with(&format!("/{f}"))));
        if !db::run(id).is_some_and(|r| r.decisions.iter().any(|d| hit(d) && d.cue.is_empty())) {
            return;
        }
        db::update_run(id, |r| {
            for d in r.decisions.iter_mut().filter(|d| hit(d) && d.cue.is_empty()) {
                d.kind = "one-way".into();
                d.cue = why.to_string();
            }
        });
    }

    /// Keep (or un-keep) or Change (to `text`) decision `did` of run `id`; or, on one that asks, Approve, Change (do
    /// `text` instead) or Stop: what it did, said back.
    pub(crate) fn loop_decide(&self, id: &str, did: &str, act: &str, text: &str) -> Result<String, String> {
        let Some(_acting) = Claim::take(format!("act:{id}")) else { return Ok("Already on it".into()) };
        let run = db::run(id).ok_or("that run is gone")?;
        let d = run.decisions.iter().find(|d| d.id == did).cloned().ok_or("that decision is gone")?;
        if asking(&d) {
            let sid = run.session_id.clone();
            let said = self.loop_answer(run, &d, act, text.trim())?;
            // Your answer, kept in the Inbox under Earlier (hub/inbox.rs).
            self.inbox_decided(id, &sid, &d, act, text.trim());
            self.loops_changed();
            return Ok(said);
        }
        if matches!(act, "approve" | "stop") {
            return Ok(if d.status == "approved" { "Already approved".into() } else { "It isn't waiting for you".into() });
        }
        let said = match act {
            "keep" => {
                db::update_run(id, |r| {
                    if let Some(d) = r.decisions.iter_mut().find(|d| d.id == did && d.status != "changed") {
                        d.status = if d.status == "kept" { "open".into() } else { "kept".into() };
                    }
                });
                if d.status == "kept" { "Marked open again" } else { "Kept" }.to_string()
            }
            "change" => self.loop_change(run, &d, text.trim())?,
            _ => return Err(format!("can't {act} a decision")),
        };
        self.loops_changed();
        Ok(said)
    }

    /// Your answer to decision `d` that asks: Approve (its command kinds let through from now on), Change (do `want`
    /// instead) or Stop (none of it: the run ends here, its changes kept in the folder). Once none asks, its lead gets
    /// the answers and carries on with the same round.
    fn loop_answer(&self, run: Run, d: &Decision, act: &str, want: &str) -> Result<String, String> {
        let home = std::env::var("HOME").unwrap_or_default();
        match act {
            "approve" => {
                // Exactly the commands it names (its `does:`, its backticks), each once: never their kind. One said in words
                // only names none, so its command asks when it's run.
                let keys: Vec<String> = super::loop_oneway::commands_in(&d.text, &d.does).iter().flat_map(|c| super::loop_oneway::one_way(c, &run.cwd, &home)).map(|o| o.key).collect();
                db::update_run(&run.id, |r| {
                    if let Some(x) = r.decisions.iter_mut().find(|x| x.id == d.id) {
                        x.status = "approved".into();
                    }
                    for k in keys {
                        if !r.approved.contains(&k) {
                            r.approved.push(k);
                        }
                    }
                });
            }
            "change" => {
                if want.is_empty() {
                    return Err("Say what you want instead".into());
                }
                db::update_run(&run.id, |r| {
                    if let Some(x) = r.decisions.iter_mut().find(|x| x.id == d.id) {
                        x.status = "changed".into();
                        x.change = want.to_string();
                        x.applied_round = r.round.max(1);
                    }
                });
            }
            "stop" => return Ok(self.loop_answer_stop(run)),
            "keep" => return Err("Approve it, change it, or stop the run first".into()),
            _ => return Err(format!("can't {act} a decision")),
        }
        let did = if act == "approve" { "Approved" } else { "Sent your change" };
        let left = db::run(&run.id).map(|r| r.decisions.iter().filter(|x| asking(x)).count()).unwrap_or(0);
        if left > 0 {
            return Ok(format!("{did}; {left} more wait{} for you", if left == 1 { "s" } else { "" }));
        }
        if !(run.status == "stopped" && run.stop == "decide") {
            return Ok(did.to_string());
        }
        self.loop_carry_on_answered(&run.id)?;
        Ok(format!("{did}: it carries on with round {}", run.round))
    }

    /// Stop, as your answer to a decision that asks: none of it; the run ends here, its changes kept in the folder.
    fn loop_answer_stop(&self, run: Run) -> String {
        db::update_run(&run.id, |r| {
            for x in r.decisions.iter_mut().filter(|x| asking(x)) {
                x.status = "declined".into();
            }
        });
        // Asked mid-turn (its lead not yet stopped): its turn is stopped too.
        if run.status == "working" && self.read(|st| st.sessions.state(&run.session_id).as_deref() == Some("working")) {
            let _ = self.interrupt(&run.session_id);
        }
        if run.needs_you() || run.live() {
            let run = db::run(&run.id).unwrap_or(run);
            self.loop_end_as(run, "aside");
            return "Stopped: it won't do that. Its changes stay in the folder".into();
        }
        "Stopped: it won't do that".into()
    }

    /// Its lead's turn ended (or Cue stopped it) on run `run`: a decision that asks stops the run for you ("decide",
    /// never answered for you); answers you gave before it ended go to it and it carries on with the round. Whether
    /// either did (else the turn ends as it would).
    pub(super) fn loop_asks_or_answered(&self, run: &Run) -> bool {
        if self.loop_asking(&run.id) {
            let kept = db::run(&run.id).map(|k| k.decisions).unwrap_or_else(|| run.decisions.clone());
            self.loop_stop_decide(Run { decisions: kept, ..run.clone() });
            return true;
        }
        if !self.loop_answers_wait(&run.id) {
            return false;
        }
        self.loop_save(run);
        if let Err(e) = self.loop_carry_on_answered(&run.id) {
            eprintln!("cue: couldn't carry on loop run {}: {e}", run.id);
        }
        true
    }

    /// The name of lead `sid`'s teammate whose Agent call is `agent` ("": the lead's own).
    fn loop_mate_name(&self, sid: &str, agent: Option<&str>) -> String {
        agent.and_then(|a| self.read(|st| st.sessions.team(sid)).into_iter().find(|t| t.call == a)).map(|t| t.name).unwrap_or_default()
    }

    /// Whether run `id` has answers of yours its lead hasn't had (you answered before its turn ended).
    pub(super) fn loop_answers_wait(&self, id: &str) -> bool {
        db::run(id).is_some_and(|r| r.decisions.iter().any(|d| d.asked && !d.told && matches!(d.status.as_str(), "approved" | "changed")))
    }

    /// Every decision that asked on run `id` is answered: its lead gets the answers it hasn't had and carries on with
    /// the round it was in (no round of the budget is used).
    pub(super) fn loop_carry_on_answered(&self, id: &str) -> Result<(), String> {
        let mut said = vec![];
        db::update_run(id, |r| {
            for d in r.decisions.iter_mut().filter(|d| d.asked && !d.told && matches!(d.status.as_str(), "approved" | "changed")) {
                d.told = true;
                said.push(answer_line(d));
            }
        });
        let mut run = db::run(id).ok_or("that run is gone")?;
        let answers = said.join("\n");
        let now = now_ms();
        run.status = "working".into();
        run.stop.clear();
        run.why = String::new();
        run.ended_ms = None;
        run.tick_ms = now;
        run.step = "carrying on with your answer".into();
        // Its next turn carries your answers: its words don't become the round's story.
        run.answering = true;
        if let Some(rd) = run.rounds.iter_mut().find(|rd| rd.n == run.round) {
            rd.notes = if rd.notes.is_empty() { answers.clone() } else { format!("{}\n\n{answers}", rd.notes) };
        }
        self.loop_save(&run);
        let msg = format!(
            "The user answered your decision{}:\n\n{answers}\n\nCarry on with round {} of {}: {}. {}",
            if said.len() == 1 { "" } else { "s" }, run.round, run.max_rounds, run.goal, super::runner::end_turn(&run)
        );
        if let Err(e) = self.loop_send(&run, &msg, crate::sessions::Kind::Note) {
            let why = format!("Couldn't send your answer to the lead: {e}");
            self.loop_stop_as(run, "error", &why);
            return Err(e);
        }
        Ok(())
    }

    /// Change: your correction kept on the decision, and sent as the next round (running: at its boundary; ended and
    /// not committed: now). Committed or discarded: nothing is redone here.
    fn loop_change(&self, run: Run, d: &Decision, want: &str) -> Result<String, String> {
        if want.is_empty() {
            return Err("Say what you want instead".into());
        }
        if matches!(run.status.as_str(), "committed" | "discarded") {
            return Ok("Not redone: it's committed. New loop from this starts one with your change".into());
        }
        if run.status == "committing" {
            return Err("it's committing now: change it once that's done".into());
        }
        // A loop that only reports changed nothing to redo: the change goes in with its next run.
        if run.status == "reported" {
            return Ok("Not redone: this run only reported. Its next run starts with your change in mind; New loop from this starts one now".into());
        }
        if d.status == "changed" && d.change == want && (d.applied_round == 0 || d.applied_round == run.round) {
            return Ok("Already sent".into());
        }
        // Where the run stands is read as the change is written, under the same hold: a run that went green meanwhile
        // (its own look for waiting changes came first) takes it now; one still going takes it at its next round, as
        // its green is saved only when no change waits (loop_green). Never lost between the two.
        let mut ended = false;
        db::update_run(&run.id, |r| {
            if let Some(x) = r.decisions.iter_mut().find(|x| x.id == d.id) {
                x.status = "changed".into();
                x.change = want.to_string();
                x.applied_round = 0;
            }
            ended = matches!(r.status.as_str(), "green" | "stopped" | "aside");
        });
        if ended {
            let run = db::run(&run.id).unwrap_or(run);
            self.loop_fixes(run, "")?;
            return Ok("Sent: a round to redo it".into());
        }
        Ok("Will apply next round".into())
    }

    /// Whether a change of yours waits for a round on run `id` (read as kept: the runner's copy may be older).
    pub(super) fn loop_change_waits(&self, id: &str) -> bool {
        db::run(id).is_some_and(|r| r.decisions.iter().any(waiting))
    }

    /// The changes waiting on run `id`, as the lead gets them, marked as sent with round `n`. None: none wait.
    pub(super) fn loop_take_changes(&self, id: &str, n: u32) -> Option<String> {
        let mut said = vec![];
        db::update_run(id, |r| {
            for d in r.decisions.iter_mut().filter(|d| waiting(d)) {
                d.applied_round = n;
                said.push(change_message(d));
            }
        });
        (!said.is_empty()).then(|| said.join("\n\n"))
    }

    /// The next round's message `msg` with the changes waiting on the run added, and those changes (taken for its
    /// round: `loop_send_round` sends it).
    pub(super) fn loop_with_changes(&self, run: &Run, msg: String) -> (String, Option<String>) {
        let edit = self.loop_take_edit(&run.id, run.round);
        let (msg, changes) = match self.loop_take_changes(&run.id, run.round) {
            Some(changes) => (format!("{msg}\n\nAlso, the user changed a decision:\n\n{changes}"), Some(changes)),
            None => (msg, None),
        };
        // Your edit of the loop while it ran (ipc/loops.rs save_live): its lead hears of it once, with this round.
        match edit {
            Some(e) => (format!("{msg}\n\n{e}"), Some(changes.map_or_else(|| e.clone(), |c| format!("{c}\n\n{e}")))),
            None => (msg, changes),
        }
    }

    /// What your edit of run `id`'s loop changed that its lead hasn't been told, as it's told, taken for round `n`
    /// (`loop_send_round` drops it once sent, or puts it back).
    pub(super) fn loop_take_edit(&self, id: &str, n: u32) -> Option<String> {
        let mut said = None;
        db::update_run(id, |r| {
            if r.edited.is_empty() {
                return;
            }
            for k in std::mem::take(&mut r.edited) {
                if !r.edited_taken.contains(&k) {
                    r.edited_taken.push(k);
                }
            }
            r.edited_round = n;
            let keys = r.edited_taken.clone();
            said = Some(edit_message(r, &keys));
        });
        said
    }

    /// The edit taken for round `n` of run `id` reached its lead (`sent`: dropped) or didn't (it waits again).
    fn loop_edit_sent(&self, id: &str, n: u32, sent: bool) {
        db::update_run(id, |r| edit_sent(r, n, sent));
    }

    /// The run's round message `msg` sent to its lead, carrying `changes` (taken for this round). Sent: the changes
    /// go into the round's notes, which say what reached the lead. Not sent: they wait for the next round again.
    pub(super) fn loop_send_round(&self, run: &Run, msg: &str, changes: Option<String>) -> Result<(), String> {
        let (id, n) = (run.id.clone(), run.round);
        if let Err(e) = self.loop_send(run, msg, crate::sessions::Kind::Nudge) {
            if changes.is_some() {
                self.loop_changes_back(&id, |d| d.applied_round == n);
                self.loop_edit_sent(&id, n, false);
            }
            return Err(e);
        }
        if let Some(c) = changes {
            db::update_run(&id, |r| {
                if let Some(rd) = r.rounds.iter_mut().find(|rd| rd.n == n) {
                    rd.notes = if rd.notes.is_empty() { c } else { format!("{}\n\n{c}", rd.notes) };
                }
                edit_sent(r, n, true);
            });
        }
        Ok(())
    }

    /// Changes taken for a round that `back` picks waiting again for the next one.
    fn loop_changes_back(&self, id: &str, back: impl Fn(&Decision) -> bool) {
        db::update_run(id, |r| {
            for d in r.decisions.iter_mut().filter(|d| d.status == "changed" && d.applied_round > 0 && back(d)) {
                d.applied_round = 0;
            }
        });
    }

    /// Cue started again: a change taken for a round whose notes don't carry it never reached the lead (Cue ended
    /// between taking it and sending it): it waits for the next round again.
    pub(super) fn loop_unsent_changes_back(&self, run: &Run) {
        let sent = |d: &Decision| run.rounds.iter().any(|rd| rd.n == d.applied_round && rd.notes.contains(&change_message(d)));
        if run.decisions.iter().any(|d| d.status == "changed" && d.applied_round > 0 && !sent(d)) {
            self.loop_changes_back(&run.id, |d| !sent(d));
        }
        // An edit of its loop taken for a round: told when that round's notes carry it, else it waits again.
        if !run.edited_taken.is_empty() {
            let told = run.rounds.iter().any(|rd| rd.n == run.edited_round && rd.notes.contains(EDIT_HEAD));
            self.loop_edit_sent(&run.id, run.edited_round, told);
        }
    }

    /// The check passes with a change of yours waiting: it goes as a round of its own (one of its budget's; out of
    /// rounds, it stops, and One more round sends it).
    pub(super) fn loop_change_round(&self, mut run: Run) {
        if run.round >= run.max_rounds {
            let why = format!("Used its {} round{}; your change to a decision waits for one more round.", run.max_rounds, if run.max_rounds == 1 { "" } else { "s" });
            return self.loop_stop_as(run, "rounds", &why);
        }
        run.round += 1;
        run.rounds.push(Round { n: run.round, started_ms: now_ms(), ..Default::default() });
        run.status = "working".into();
        run.step = "redoing a decision you changed".into();
        // A run that only reports tests again with the change; it never fixes.
        let head = if run.report { format!("Round {} of {}: test again with the decision you changed.", run.round, run.max_rounds) } else { format!("Round {} of {}: {}.", run.round, run.max_rounds, super::runner::passes(&run)) };
        let (msg, changes) = self.loop_with_changes(&run, head);
        let msg = if run.report { format!("{msg}\n\n{}", super::runner::end_turn(&run)) } else { msg + "\n\nEnd your turn when that's done; Cue runs the check again." };
        self.loop_save(&run);
        if let Err(e) = self.loop_send_round(&run, &msg, changes) {
            let why = format!("Couldn't send round {} to the lead: {e}", run.round);
            self.loop_stop_as(run, "error", &why);
        }
    }

    /// The reviewer's flags on the lead's decisions, kept on them.
    pub(super) fn loop_flag_risky(&self, id: &str, risky: &[(String, String)]) {
        if risky.is_empty() {
            return;
        }
        db::update_run(id, |r| {
            for (did, why) in risky {
                if let Some(d) = r.decisions.iter_mut().find(|d| d.id == *did) {
                    d.risky = why.clone();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_lines_are_read_with_their_why_files_and_teammate() {
        let text = "I looked at the parser.\nDECISION: store dates as UTC | why: the API sends UTC | files: src/date.rs, `src/api.rs`\n- **Decision (beta): name it `slugify` | why: matches the old helper**\nNo decision here.\ndecision: what you chose | why: one short reason";
        let got = decisions_in(text);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0], Line { text: "store dates as UTC".into(), why: "the API sends UTC".into(), files: vec!["src/date.rs".into(), "src/api.rs".into()], ..Default::default() });
        assert_eq!((got[1].text.as_str(), got[1].why.as_str(), got[1].by.as_str()), ("name it `slugify`", "matches the old helper", "beta"));
        assert!(decisions_in("We made a decision: none").is_empty(), "only a line that starts with it");
        assert_eq!(same_words("Name it `slugify`."), same_words("name it slugify"));
    }

    #[test]
    fn a_lines_kind_its_reason_and_what_it_does_are_read() {
        let got = decisions_in("DECISION: push it | why: CI | kind: one-way — the remote can't be unpushed | does: `git push origin x`\nDECISION: rename | kind: Reversible (a rename)\nDECISION: other | kind: maybe");
        assert_eq!((got[0].kind.as_str(), got[0].kind_why.as_str(), got[0].does.as_str()), ("one-way", "the remote can't be unpushed", "git push origin x"));
        assert_eq!((got[1].kind.as_str(), got[1].kind_why.as_str()), ("reversible", "a rename"));
        assert_eq!((got[2].kind.as_str(), got[2].kind_why.as_str()), ("", "maybe"));
    }

    #[test]
    fn cue_counts_one_way_what_its_lead_may_call_reversible_and_the_setting_says_what_asks() {
        let (cwd, home) = ("/w/p", "/h");
        let signoff = crate::db::signoff_default();
        let line = |text: &str, files: &[&str], does: &str| Line { text: text.into(), files: files.iter().map(|f| f.to_string()).collect(), does: does.into(), kind: "reversible".into(), ..Default::default() };
        assert_eq!(cue_one_way(&line("squash", &["migrations/001.sql"], ""), cwd, &signoff, &[], home), "it touches a sign-off path (migrations/001.sql)");
        assert_eq!(cue_one_way(&line("edit config", &["/h/.config/x"], ""), cwd, &signoff, &[], home), "it changes a file outside the loop's folder (/h/.config/x)");
        assert_eq!(cue_one_way(&line("delete the flaky test", &["tests/flaky.rs"], ""), cwd, &signoff, &[], home), "it takes tests out (tests/flaky.rs)");
        assert_eq!(cue_one_way(&line("ship it with `npm publish`", &[], ""), cwd, &signoff, &[], home), "publishing a package can't be taken back");
        assert_eq!(cue_one_way(&line("ship it", &[], "npm publish"), cwd, &signoff, &["npm publish".into()], home), "", "the command you approved");
        assert_eq!(cue_one_way(&line("ship it", &[], "npm publish --tag next"), cwd, &signoff, &["npm publish".into()], home), "publishing a package can't be taken back", "another command");
        assert_eq!(cue_one_way(&line("fix the test", &["tests/a.rs"], ""), cwd, &signoff, &[], home), "");
        for (mode, kind, cue, asks) in [("oneway", "one-way", "", true), ("", "one-way", "", true), ("oneway", "reversible", "", false), ("oneway", "", "", false), ("every", "reversible", "", true), ("none", "one-way", "", false), ("none", "reversible", "a push", true)] {
            assert_eq!(waits_for_you(mode, kind, cue), asks, "{mode} {kind} {cue}");
        }
    }

    #[test]
    fn a_change_is_said_with_its_round_and_files() {
        let d = Decision { text: "store dates as UTC".into(), round: 2, change: "local time".into(), files: vec!["src/date.rs".into()], ..Default::default() };
        assert_eq!(change_message(&d), "You decided store dates as UTC in round 2; the user wants local time instead. Redo what depended on it (files: src/date.rs), then continue.");
    }

    #[test]
    fn a_claim_is_held_once_until_dropped() {
        let a = Claim::take("t:claim".into());
        assert!(a.is_some());
        assert!(Claim::take("t:claim".into()).is_none(), "a second trigger finds it taken");
        drop(a);
        assert!(Claim::take("t:claim".into()).is_some());
    }
}
