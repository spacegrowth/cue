//! The Inbox (db/inbox.rs keeps it): only what's stuck until you do something only you can do (#2007), and news you
//! asked to be told, once, gone after you've read it. Routine news (a run that passed with nothing left
//! for you) stays out, and the same thing said again folds into one message (db/inbox_fold.rs). A loop's run
//! that stopped or left you something, a message a session or a loop's lead was asked to send (an `INBOX:` line in its reply),
//! with any files its `ATTACH:` lines name (pictures, charts, anything; inbox_files.rs keeps a copy), and, already
//! Done, what you answered to a session's permission or to a loop's one-way decision. A Desk's lead sends its own
//! (`INBOX:` now, or `INBOX: when #<id> lands` once that item is done: desk/hub/lead/inbox.rs), each from the Desk lead; one that's only news goes back to it with why
//! (desk/hub/lead/inbox_rule.rs).
//! The window is handed the whole list after every change.

use super::*;
use crate::db::{self, InboxMsg, LoopDecision, Run};

/// The most `INBOX:` lines taken from one turn's reply, and from one run of a loop in all: more are dropped.
const PER_TURN: usize = 3;
const PER_RUN: usize = 5;
/// The longest title and body kept, in characters.
pub(crate) const TITLE_MAX: usize = 120;
pub(crate) const BODY_MAX: usize = 2000;
/// The most files one message comes with: more `ATTACH:` lines are dropped.
const FILES_MAX: usize = 6;

impl Hub {
    /// The Inbox for the window, the newest first: what isn't archived, and the newest archived ones (db/inbox.rs).
    /// Those left three days archive themselves first.
    pub(crate) fn inbox_list(&self) -> Vec<InboxMsg> {
        db::inbox_list(now_ms())
    }

    /// Those whose time is up (three days, or read when you'd asked to be told: db/inbox.rs `over`) in the Inbox archived by themselves (startup/tickers.rs, hourly), and the window told
    /// when any moved. The leads' open messages are read for their blocks too, as Cue starts.
    pub(crate) fn inbox_sweep(&self) {
        if !db::inbox_sweep(now_ms()).is_empty() {
            self.inbox_changed();
        } else {
            self.inbox_open_noted(&db::open_msgs());
        }
    }

    /// The leads' messages work still waits on, as kept for each lead's block (desk/hub/lead/inbox_rule.rs).
    fn inbox_open_noted(&self, msgs: &[InboxMsg]) {
        let open = crate::desk::hub::lead::inbox_rule::waiting(msgs);
        if self.read(|st| st.desk.run.inbox_open != open) {
            self.write(|st| st.desk.run.inbox_open = open);
        }
    }

    /// Clear all: every message in the Inbox archived, but a question still waiting on you.
    pub(crate) fn inbox_clear(&self) {
        if db::inbox_clear(now_ms()) > 0 {
            self.inbox_changed();
        }
    }

    /// Message `id` brought back from the Archive into the Inbox.
    pub(crate) fn inbox_restore(&self, id: &str) {
        if db::inbox_restore(id, now_ms()) {
            self.inbox_changed();
        }
    }

    /// Message `id` marked read (once), or archived (read too).
    pub(crate) fn inbox_mark(&self, id: &str, read: bool, done: bool) {
        if db::inbox_mark(id, read, done, now_ms()) {
            self.inbox_changed();
            // News you asked for, read: it goes in a while.
            if read && !done && db::inbox_get(id).is_some_and(|m| m.told) {
                self.later(db::TOLD_READ_MS + 1000, |h| h.inbox_sweep());
            }
        }
    }

    /// Message `m` kept (in place of one with its id), the same sender's repeats about the same thing folded into it
    /// (db/inbox_fold.rs, #1674), and the window told.
    pub(crate) fn inbox_add(&self, m: InboxMsg) {
        if !db::inbox_put_folding(&m, now_ms()) {
            eprintln!("cue: couldn't keep inbox message {}", m.id);
        }
        self.inbox_changed();
    }

    /// Question `key` (the Inbox row's key: "said:<item>", "pick:<item>", "ask:<card>" or "rec:<message>") dismissed
    /// without an answer (#1944): kept in the Archive as "Dismissed", from session `sid`, what it asked as its words.
    /// The window tells whoever asked that you passed.
    pub(crate) fn inbox_dismiss(&self, key: &str, sid: &str, title: &str, body: &str) {
        self.inbox_add(answered(format!("ask:pass:{key}"), "", sid, title, body, "Dismissed"));
    }

    /// The window told the Inbox changed: the whole list, as `inbox_list` gives it.
    pub(crate) fn inbox_changed(&self) {
        let list = self.inbox_list();
        self.inbox_open_noted(&list);
        if let Some(app) = &self.app {
            let _ = app.emit("inbox", &list);
        }
    }

    /// Run `run` just ended or stopped: its one message (`loop:<run id>`), whether or not notifications are on.
    /// Ended again (fixes sent, then green once more), it comes back as new: unread, not Done. A commit that follows
    /// the same green only changes its words. A run that went on from an ending and stopped mid-way (on a question
    /// for you, or by you) has no message: the one its earlier ending put up is over (`inbox_run_over`).
    pub(crate) fn inbox_run_ended(&self, run: &Run) {
        let Some(m) = run_message(run, &loop_name(run), now_ms()) else { return self.inbox_run_over(&run.id) };
        let quiet = routine(run);
        // The message this same ending already put up (written since the run's work ended) is yours to have read:
        // looked at and written in one step, so a mark of yours meanwhile stays. A routine ending (#1674) only
        // changes the words of one already up; it puts up none of its own.
        let put = db::inbox_change(&m.id, |was| {
            let mut m = m.clone();
            match was.filter(|was| was.title == m.title && run.ended_ms.is_some_and(|ended| was.at_ms >= ended)) {
                Some(was) => (m.at_ms, m.read_ms, m.done_ms) = (was.at_ms, was.read_ms, was.done_ms),
                None if quiet => return None,
                None => {}
            }
            Some(m)
        });
        if quiet && !put {
            return self.inbox_run_over(&run.id);
        }
        if !put {
            eprintln!("cue: couldn't keep inbox message {}", m.id);
        }
        self.inbox_changed();
    }

    /// Run `run_id` went on or ended with nothing more to say (stopped mid-way after your fixes, set aside,
    /// discarded): the message an earlier ending of it put up, if you hadn't marked it Done, is Done and read now.
    /// It goes under Earlier, not left in New with words that no longer hold.
    pub(crate) fn inbox_run_over(&self, run_id: &str) {
        self.inbox_mark(&format!("loop:{run_id}"), true, true);
    }

    /// Session `sid`'s turn ended having written `texts` (each part of the turn that's its own): each `INBOX:` line
    /// in them is a message to you, the turn's first PER_TURN of them, and PER_RUN in all for the loop's run it
    /// leads. `again`: this turn ended once before (a Stop hook sent it back), so a line this session already sent
    /// isn't sent a second time.
    /// The files its `ATTACH:` lines name (relative to its folder `origin.cwd`) are copied into Cue's own folder, so
    /// they outlive the run (inbox_files.rs).
    /// A Desk's lead (#1523): each is from the Desk lead (its id `desk:<Desk>:…`), and one that waits on an item
    /// (`INBOX: when #<id> lands | …`) is the Desk's to keep and send (desk/hub/lead/inbox.rs). One that's only news isn't
    /// sent; the lead is told why (`inbox_judged`).
    pub(super) fn inbox_said(&self, origin: &Origin, texts: &[&str], again: bool) {
        let sid = origin.session_id.as_str();
        let desk = self.read(|st| st.desk.lead_of(sid));
        let from = desk.as_ref().map_or_else(|| format!("msg:{sid}"), |d| format!("desk:{d}"));
        self.inbox_done_said(&from, sid, texts);
        let lines: Vec<Said> = texts.iter().filter(|t| t.contains("INBOX:")).flat_map(|t| inbox_lines(t)).collect();
        let lines = self.fresh_lines(sid, "inbox", lines, |l| format!("{l:?}"));
        if lines.is_empty() {
            return;
        }
        let run_id = db::runs().into_iter().find(|r| r.session_id == sid && !r.closed()).map(|r| r.id).unwrap_or_default();
        let at_ms = now_ms();
        let kept: Vec<InboxMsg> = db::inbox_list(at_ms).into_iter().filter(|m| m.kind == "msg").collect();
        let lines: Vec<Said> = match &desk {
            Some(d) => self.desk_done_lines(d, sid, self.inbox_judged(d, sid, self.desk_done_stops(d, lines), &kept, again)),
            None => lines,
        };
        let lines: Vec<Said> = lines.into_iter().take(PER_TURN).collect();
        let machines: Vec<String> = crate::machines::list().into_iter().map(|m| m.name).collect();
        let sent = |s: &Said| kept.iter().any(|m| {
            // The same words another session of yours has in the Inbox already (a lead and the session it asked) are one.
            let same = m.title == s.title && m.body == s.whole();
            same && ((again && m.session_id == sid) || (m.done_ms.is_none() && m.session_id != sid))
        });
        let room = if run_id.is_empty() { PER_TURN } else { PER_RUN.saturating_sub(kept.iter().filter(|m| m.run_id == run_id).count()) };
        let mut added = false;
        // Each under its place among the turn's lines: the same line at the turn's second end is the same message.
        for (n, s) in lines.into_iter().enumerate().filter(|(_, s)| !sent(s)).take(room) {
            let id = format!("{from}:{at_ms}:{n}");
            let attachments = super::inbox_files::copy_files(&s.files, &origin.cwd, origin.machine.is_empty(), &db::inbox_files_dir(&id));
            let about = crate::desk::hub::lead::inbox_rule::screen_of(&s.title, &s.needs, &machines);
            let told = s.needs.is_empty() && !crate::model::asks_you(&format!("{}\n{}", s.title, s.body));
            added |= db::inbox_put_folding(&InboxMsg { id, kind: "msg".into(), run_id: run_id.clone(), session_id: sid.to_string(), body: s.whole(), title: s.title, at_ms, attachments, needs: s.needs, told, asked: s.asked, about, ..Default::default() }, at_ms);
        }
        if added {
            self.inbox_changed();
        }
    }

    /// Lead `sid` of `desk`'s lines of one turn, read by the rule (desk/hub/lead/inbox_rule.rs, #2007): those to send
    /// now. The ones refused are kept with why, for the Desk to tell it with its other lines' answers, and to leave a
    /// refused `when #<id> lands` unset (desk/hub/lead/inbox.rs `when_said`, right after).
    fn inbox_judged(&self, desk: &str, sid: &str, lines: Vec<Said>, kept: &[InboxMsg], again: bool) -> Vec<Said> {
        use crate::desk::hub::lead::inbox_rule::{judge, Is};
        let heard = self.inbox_heard(desk, sid, kept);
        let from = format!("desk:{desk}:");
        let (mut send, mut refused) = (vec![], vec![]);
        for s in lines {
            let when = when_item(&s.title);
            let set = when.as_ref().is_some_and(|id| self.read(|st| {
                st.desk.run.notify_wait.contains_key(sid) || st.desk.item(&st.desk.canon(id)).is_some_and(|it| it.inbox_when.iter().any(|w| w.by_you))
            }));
            let told_before = |s: &Said| !again && kept.iter().any(|m| m.told && m.id.starts_with(&from) && m.title.eq_ignore_ascii_case(&s.title));
            match judge(&s, &heard, set) {
                Ok(Is::Told) if when.is_none() && told_before(&s) => refused.push((s.title.clone(), s.body, format!("Refused: INBOX: {}: you told them already. Once is enough.", s.title))),
                Ok(_) if when.is_none() => send.push(s),
                Ok(_) => {}
                Err(why) => refused.push((s.title, s.body, why)),
            }
        }
        self.write(|st| if refused.is_empty() { st.desk.run.inbox_refused.remove(sid) } else { st.desk.run.inbox_refused.insert(sid.to_string(), refused) });
        send
    }

    /// Each `INBOX DONE: <title>` line in `texts`, written by session `sid` (sender `from`: `desk:<Desk>` for a Desk's
    /// lead, else `msg:<sid>`): its own messages still in the Inbox about that thing (the item its title names, else
    /// that title; db/inbox_fold.rs `fold_key`) archived, with no new message (#1855).
    fn inbox_done_said(&self, from: &str, sid: &str, texts: &[&str]) {
        let now = now_ms();
        let mut moved = false;
        for title in texts.iter().filter(|t| t.contains("INBOX DONE")).flat_map(|t| inbox_done_lines(t)) {
            let probe = InboxMsg { id: format!("{from}:0:0"), kind: "msg".into(), session_id: sid.to_string(), title, ..Default::default() };
            let Some(key) = db::fold_key(&probe) else { continue };
            moved |= !db::inbox_settle(&key, |_| false, now).is_empty();
        }
        if moved {
            self.inbox_changed();
        }
    }

    /// You answered decision `d` of run `run_id` (led by session `sid`) that asked: `act` "approve", "change" (to
    /// `want`) or "stop". Kept under Earlier, already read and Done.
    pub(crate) fn inbox_decided(&self, run_id: &str, sid: &str, d: &LoopDecision, act: &str, want: &str) {
        let said = match act {
            "approve" => "Approved",
            "change" => "Changed",
            "stop" => "Stopped",
            _ => return,
        };
        let what = if d.does.trim().is_empty() { d.text.clone() } else { d.does.clone() };
        let body = if act == "change" { format!("{what}\nInstead: {want}") } else { what };
        self.inbox_add(answered(format!("ask:{run_id}:{}", d.id), run_id, sid, &d.text, &body, said));
    }
}

/// An answer you gave, as the Inbox keeps it under Earlier: read and Done now.
fn answered(id: String, run_id: &str, sid: &str, title: &str, body: &str, said: &str) -> InboxMsg {
    let now = now_ms();
    InboxMsg { id, kind: "ask".into(), run_id: run_id.to_string(), session_id: sid.to_string(), title: cut(title, TITLE_MAX), body: cut(body, BODY_MAX), said: said.to_string(), at_ms: now, read_ms: Some(now), done_ms: Some(now), ..Default::default() }
}

/// A permission card `it` answered with `outcome` (asks.rs `describe`), a Desk session's too (#1523: the Inbox shows
/// those while they wait): the answer for Earlier. None for anything else (a question, a finished turn, a Desk's own
/// card).
pub(super) fn permission_answered(it: &Item, outcome: &str) -> Option<InboxMsg> {
    let sid = &it.origin.session_id;
    if it.kind != "permission" || it.desk {
        return None;
    }
    let said = match outcome {
        o if o.starts_with("allowed (always)") => "Allowed for this session",
        o if o.starts_with("allowed") => "Allowed",
        o if o.starts_with("denied") => "Denied",
        _ => return None,
    };
    let what = summary(it);
    Some(answered(format!("ask:{}", it.id), "", sid, &format!("{} asked to run {}", if it.project.is_empty() { "A session" } else { &it.project }, it.tool_name), &what, said))
}

/// The message for run `run` as it stands, of the loop called `name`: None while it's under way, put away, or
/// stopped mid-way on a question for you or by you (those show where the run does).
fn run_message(run: &Run, name: &str, now: u64) -> Option<InboxMsg> {
    let (title, body) = match run.status.as_str() {
        "green" if run.why.is_empty() => (format!("{name} finished"), "The check passes".to_string()),
        "green" => (format!("{name} finished"), format!("The check passes. {}", run.why)),
        "committed" => (format!("{name} finished"), "Committed".to_string()),
        "reported" => (format!("{name} finished"), run.why.clone()),
        "stopped" if !matches!(run.stop.as_str(), "decide" | "check" | "ask" | "you") => (format!("{name} stopped"), run.why.clone()),
        _ => return None,
    };
    Some(InboxMsg { id: format!("loop:{}", run.id), kind: "loop".into(), run_id: run.id.clone(), session_id: run.session_id.clone(), title: cut(&title, TITLE_MAX), body: cut(&body, BODY_MAX), at_ms: now, ..Default::default() })
}

/// Whether run `run` ended as routine news (#1674): it passed with nothing left for you, it committed, or it wrote
/// its report (a report loop's findings go to the Desk lead). The Loops page shows those; the Inbox doesn't. A run
/// that passed but left you something (committing on main waits for you, the commit couldn't be asked for) or
/// stopped on its own (rounds, time, money, a failure) isn't.
fn routine(run: &Run) -> bool {
    match run.status.as_str() {
        "green" => run.why.is_empty(),
        "committed" | "reported" => true,
        _ => false,
    }
}

/// The item an `INBOX:` line's title waits on: "when #12 lands" (or "is done", "finishes": any words after) is "12".
/// None for any other title, and for one that names several (`when_items`).
pub(crate) fn when_item(title: &str) -> Option<String> {
    let t = title.trim();
    let rest = t.get(..6).filter(|h| h.eq_ignore_ascii_case("when #")).map(|_| &t[6..])?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    (!id.is_empty() && when_items(title).len() < 2).then_some(id)
}

/// Every item an `INBOX:` line's title waits on: "when #12, #14 and #15 land" (#2084). None for any other title.
pub(crate) fn when_items(title: &str) -> Vec<String> {
    let t = title.trim().to_ascii_lowercase();
    if t.starts_with("when #") { crate::desk::notify_ask::ids_in(&t) } else { vec![] }
}

/// `text` trimmed and cut to at most `max` characters.
pub(crate) fn cut(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect::<String>().trim_end().to_string()
}

/// What run `run`'s loop is called: its saved name, else the first few words of its goal.
fn loop_name(run: &Run) -> String {
    let named = db::loops().into_iter().find(|l| l.id == run.loop_id).map(|l| l.more.name.trim().to_string()).filter(|n| !n.is_empty());
    named.unwrap_or_else(|| goal_start(&run.goal))
}

/// The first six words of `goal` ("…" when it has more), or "A loop" for none.
fn goal_start(goal: &str) -> String {
    let words: Vec<&str> = goal.split_whitespace().collect();
    match words.len() {
        0 => "A loop".to_string(),
        1..=6 => words.join(" "),
        _ => format!("{}…", words[..6].join(" ")),
    }
}

/// One `INBOX:` line as read: its title, its body, what only you can do (`| needs: …`), your words that asked for it
/// (`| asked: “…”`), and the files the `ATTACH:` lines after it named.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Said {
    pub title: String,
    pub body: String,
    pub needs: String,
    pub asked: String,
    pub files: Vec<String>,
}

impl Said {
    /// Its message as the Inbox shows it: its body, then what it needs of you.
    pub(crate) fn whole(&self) -> String {
        match (self.body.is_empty(), self.needs.is_empty()) {
            (_, true) => self.body.clone(),
            (true, false) => format!("Needs you: {}", self.needs),
            _ => format!("{}\n\nNeeds you: {}", self.body, self.needs),
        }
    }

    /// The line's words after its mark, `rest`: `<title> | <message>`, then its `needs:` and `asked:` parts, last.
    fn read(rest: &str) -> Said {
        let mut parts: Vec<&str> = rest.split('|').collect();
        let mut s = Said::default();
        while parts.len() > 1 {
            let last = parts[parts.len() - 1].trim().trim_end_matches("**").trim();
            let of = |k: &str| last.get(..k.len()).filter(|h| h.eq_ignore_ascii_case(k)).map(|_| last[k.len()..].trim());
            if let Some(n) = of("needs:") {
                // "needs: nothing" needs nothing.
                let none = ["", "nothing", "none", "no", "n/a", "-"].contains(&n.trim_end_matches('.').to_lowercase().as_str()) || n.starts_with('<');
                s.needs = if none { String::new() } else { cut(n, TITLE_MAX) };
            } else if let Some(a) = of("asked:") {
                s.asked = cut(a.trim_matches(|c| matches!(c, '"' | '“' | '”')), TITLE_MAX * 2);
            } else {
                break;
            }
            parts.pop();
        }
        s.title = cut(parts[0], TITLE_MAX);
        s.body = cut(parts[1..].join("|").trim().trim_end_matches("**"), BODY_MAX);
        s
    }
}

/// The `INBOX: <title> | <body>` lines of a reply `text`, cut to TITLE_MAX and BODY_MAX: at a line's start (a list
/// mark or bold around the mark is fine), never inside a code fence. The body may be left out; a line with no title,
/// or still holding the instruction's own `<a few words>`, is none. Each `ATTACH: <path>` line after one (until the
/// next) is a file it comes with, FILES_MAX at most; one before any, or after a line that's none, is nothing.
pub(crate) fn inbox_lines(text: &str) -> Vec<Said> {
    let mut fenced = false;
    let mut out: Vec<Said> = vec![];
    let mut open = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("```") || l.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        let l = l.trim_start_matches(['-', '*', '>', ' ']);
        if fenced {
            continue;
        }
        if let Some(rest) = l.strip_prefix("ATTACH:") {
            let path = rest.trim_start_matches('*').trim().trim_end_matches("**").trim().trim_matches(['`', '"', '\'']).trim();
            match out.last_mut() {
                Some(s) if open && !path.is_empty() && !path.starts_with('<') && s.files.len() < FILES_MAX => s.files.push(path.to_string()),
                _ => {}
            }
            continue;
        }
        let Some(rest) = l.strip_prefix("INBOX:") else { continue };
        let rest = rest.trim_start_matches('*').trim();
        let s = Said::read(rest);
        open = !s.title.is_empty() && !s.title.starts_with('<');
        if open {
            out.push(s);
        }
    }
    out
}

/// The titles of the `INBOX DONE: <title>` lines of a reply `text` (#1855): read as `inbox_lines` reads `INBOX:` ones,
/// at a line's start and never inside a code fence; one with no title, or still `<title>`, is none.
pub(crate) fn inbox_done_lines(text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut out = vec![];
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("```") || l.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        let Some(rest) = l.trim_start_matches(['-', '*', '>', ' ']).strip_prefix("INBOX DONE:").filter(|_| !fenced) else { continue };
        let title = cut(rest.trim_start_matches('*').trim().trim_end_matches("**"), TITLE_MAX);
        if !title.is_empty() && !title.starts_with('<') {
            out.push(title);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_done_lines_name_what_they_settle_and_are_no_inbox_lines() {
        let text = "INBOX DONE: Task #12 waits on you\n- **INBOX DONE:** Disk is full\nsaid INBOX DONE: mid-line\n```\nINBOX DONE: in code\n```\nINBOX DONE: <title>\nINBOX DONE:";
        assert_eq!(inbox_done_lines(text), ["Task #12 waits on you", "Disk is full"]);
        assert!(inbox_lines(text).is_empty(), "it sends nothing");
    }

    #[test]
    fn inbox_lines_are_read_at_a_lines_start_outside_code() {
        let text = "Done with the sweep.\nINBOX: Nightly sweep found a leak | The worker pool never frees its buffers.\n- **INBOX:** Build is green\nI wrote INBOX: not this | mid-line\n```\nINBOX: in code | no\n```\ninbox: lower case | no\nINBOX: | no title\nINBOX: <a few words> | <the message>\nINBOX: a | b | c";
        assert_eq!(
            inbox_lines(text).into_iter().map(|s| (s.title, s.body)).collect::<Vec<_>>(),
            [("Nightly sweep found a leak", "The worker pool never frees its buffers."), ("Build is green", ""), ("a", "b | c")].map(|(t, b)| (t.to_string(), b.to_string()))
        );
    }

    #[test]
    fn what_a_line_needs_and_your_words_that_asked_are_read_off_its_end() {
        let read = |l: &str| { let s = inbox_lines(l).remove(0); (s.title.clone(), s.body.clone(), s.needs.clone(), s.asked.clone(), s.whole()) };
        let t = |a: &str, b: &str, c: &str, d: &str, e: &str| (a.to_string(), b.to_string(), c.to_string(), d.to_string(), e.to_string());
        assert_eq!(read("INBOX: Sign in on box | It ran out. | needs: sign in there"), t("Sign in on box", "It ran out.", "sign in there", "", "It ran out.\n\nNeeds you: sign in there"));
        assert_eq!(read("- **INBOX:** Sign in on box | Needs: sign in there**"), t("Sign in on box", "", "sign in there", "", "Needs you: sign in there"));
        assert_eq!(read("INBOX: It's in | a | b | asked: “tell me when it's in”"), t("It's in", "a | b", "", "tell me when it's in", "a | b"));
        assert_eq!(read("INBOX: It's in | Nothing left. | needs: Nothing."), t("It's in", "Nothing left.", "", "", "Nothing left."));
        assert_eq!(read("INBOX: What the build needs: more room | a needs: b"), t("What the build needs: more room", "a needs: b", "", "", "a needs: b"));
    }

    #[test]
    fn attach_lines_go_with_the_inbox_line_before_them() {
        let text = "ATTACH: before.png\nINBOX: Charts | Both start at zero.\nATTACH: out/chart.svg\n\n- **ATTACH:** `/tmp/shot one.png`\n```\nATTACH: in-code.png\n```\nATTACH: <path>\nINBOX: <a few words> | <the message>\nATTACH: after-none.png\nINBOX: Report\n".to_string()
            + &(0..8).map(|n| format!("ATTACH: f{n}.csv\n")).collect::<String>();
        let got = inbox_lines(&text);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0], Said { title: "Charts".into(), body: "Both start at zero.".into(), files: vec!["out/chart.svg".into(), "/tmp/shot one.png".into()], ..Default::default() });
        assert_eq!(got[1].files, (0..FILES_MAX).map(|n| format!("f{n}.csv")).collect::<Vec<_>>(), "only so many");
    }

    #[test]
    fn a_long_title_and_body_are_cut() {
        let got = inbox_lines(&format!("INBOX: {} | {}", "t".repeat(300), "b".repeat(5000)));
        assert_eq!((got[0].title.chars().count(), got[0].body.chars().count()), (TITLE_MAX, BODY_MAX));
    }

    #[test]
    fn a_run_that_ended_says_so_in_one_line_and_a_question_mid_way_says_nothing() {
        let run = |status: &str, stop: &str, why: &str| Run { id: "r1".into(), session_id: "s1".into(), status: status.into(), stop: stop.into(), why: why.into(), ..Default::default() };
        let said = |r: &Run| run_message(r, "Chart fixes", 7).map(|m| (m.id, m.kind, m.title, m.body, m.read_ms, m.done_ms));
        let msg = |title: &str, body: &str| Some(("loop:r1".to_string(), "loop".to_string(), title.to_string(), body.to_string(), None, None));
        assert_eq!(said(&run("green", "", "")), msg("Chart fixes finished", "The check passes"));
        assert_eq!(said(&run("green", "", "It's on main: committing there waits for you.")), msg("Chart fixes finished", "The check passes. It's on main: committing there waits for you."));
        assert_eq!(said(&run("committed", "", "")), msg("Chart fixes finished", "Committed"));
        assert_eq!(said(&run("reported", "", "Nothing failed.")), msg("Chart fixes finished", "Nothing failed."));
        assert_eq!(said(&run("stopped", "rounds", "It used its 3 rounds.")), msg("Chart fixes stopped", "It used its 3 rounds."));
        for stop in ["decide", "check", "ask", "you"] {
            assert_eq!(said(&run("stopped", stop, "It asks you: which one?")), None, "{stop}");
        }
        assert_eq!(said(&run("working", "", "")), None);
    }

    #[test]
    fn a_run_that_passed_with_nothing_left_for_you_is_routine() {
        let run = |status: &str, why: &str| Run { status: status.into(), why: why.into(), ..Default::default() };
        assert!(routine(&run("green", "")) && routine(&run("committed", "")) && routine(&run("reported", "Nothing failed.")));
        assert!(!routine(&run("green", "It's on main: committing there waits for you.")));
        assert!(!routine(&run("stopped", "It used its 3 rounds.")));
    }

    #[test]
    fn a_loop_with_no_name_goes_by_the_start_of_its_goal() {
        assert_eq!(goal_start("Make the tests pass"), "Make the tests pass");
        assert_eq!(goal_start("Make every test in the whole suite pass again"), "Make every test in the whole…");
        assert_eq!(goal_start("  "), "A loop");
    }
}
