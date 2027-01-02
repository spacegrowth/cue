//! How each message of yours got to the agent: taken, not taken, still being looked for, and the
//! steps on its way.

use super::thread::{glued_after, is_long};
use super::{Session, Sessions};
use crate::model::{now_ms, Exchange, Origin};

impl Sessions {
    /// The agent got `received` (its prompt hook said so, its log has it, it answered it): if that's a
    /// message of yours Cue was still unsure about, it's settled now. The bubble stops saying it didn't
    /// go or that Cue is waiting, whichever path said so and however late this comes. True when one was.
    /// `witness` names who said so, for the message's delivery record.
    pub fn got_message(&mut self, session_id: &str, received: &str, witness: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let received = unwrap_pasted(received);
        taken(s, &received, witness)
    }

    /// Your message `text` to it never went through: Cue saw it still sitting in the agent's box (or the
    /// agent gone) after waiting. Its bubble says so, with Send again. `why`: what Cue saw, for the record.
    /// Only that message: a second one sent meanwhile has its own verdict coming.
    pub fn mark_unsent(&mut self, session_id: &str, text: &str, why: &str) {
        if let Some(e) = self.0.get_mut(session_id).and_then(|s| yours_mut(s, text)) {
            e.unsent = true;
            e.pending = false;
            e.step.clear();
            record(e, format!("not taken: {why}"));
        }
    }

    /// Your message `text` never reached its agent: its host still held it, not all in, when the agent was closed
    /// (#1373). The newest of yours with those words that isn't said so already, however long ago and however it
    /// looked (Cue may have taken it for read, or started again since it was sent): it says it didn't go (`why`), with
    /// Send again. True when one did.
    pub fn mark_dropped(&mut self, session_id: &str, text: &str, why: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let Some(e) = s.thread.iter_mut().rev().find(|e| e.role == "you" && !e.unsent && is_yours(e, text)) else { return false };
        e.unsent = true;
        e.pending = false;
        e.step.clear();
        record(e, format!("not taken: {why}"));
        true
    }

    /// Its turn stopped while Claude was still retrying a request that never got through (#2043): your last message got
    /// no answer, so it's kept, saying why (`why`), with Send again. True when there was one.
    pub fn keep_to_send_again(&mut self, session_id: &str, why: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let Some(e) = s.thread.iter_mut().rev().find(|e| e.role == "you" && !e.cue && !e.decision) else { return false };
        if e.unsent {
            return false;
        }
        e.unsent = true;
        e.pending = false;
        e.step.clear();
        record(e, format!("not taken: {why}"));
        true
    }

    /// A Desk message `text` sent at `since` whose step says it didn't go, about to be cancelled (#1657): did it go
    /// after all? Its copy in the session's chat taken or on its way, or kept in Cue for its turn's end: true, it went
    /// (Cue may have stopped after handing it over). Else false, and its copy there that says it didn't go is dropped
    /// too, so the holder's own chat doesn't offer Send again on what you cancelled.
    pub fn went_or_drop(&mut self, session_id: &str, text: &str, since: u64) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.held.as_ref().is_some_and(|h| h.text.contains(text.trim())) {
            return true;
        }
        let Some(i) = s.thread.iter().rposition(|e| e.role == "you" && e.at_ms + 60_000 >= since && is_yours(e, text)) else { return false };
        if !s.thread[i].unsent {
            return true;
        }
        s.thread.remove(i);
        false
    }

    /// Your message to it still on its way: the one under id `id`, or, with none, the newest saying `text`.
    pub fn on_its_way(&self, session_id: &str, text: &str, id: &str) -> Option<Exchange> {
        let s = self.0.get(session_id)?;
        s.thread.iter().rev().find(|e| e.role == "you" && e.pending && named(e, text, id)).cloned()
    }

    /// Your message `e` (`on_its_way`) to it cancelled (#1790): out of its chat and off the queued slot, so nothing hands
    /// it again or waits for it (a restart for not reading, a wake, Send again all go by what's still on its way). True
    /// when it was there.
    pub fn cancel_pending(&mut self, session_id: &str, e: &Exchange) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.queued.as_ref().is_some_and(|q| named(q, &e.text, &e.msg_id)) {
            s.queued = None;
        }
        let Some(i) = s.thread.iter().rposition(|x| x.role == "you" && x.pending && named(x, &e.text, &e.msg_id)) else { return false };
        s.thread.remove(i);
        true
    }

    /// Your message `e` to it, which waited for the connection, is being handed over now (#2203): it says Starting it until
    /// its host has it. False when it no longer waits (you cancelled it).
    pub fn goes_now(&mut self, session_id: &str, e: &Exchange) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let Some(e) = s.thread.iter_mut().find(|x| x.role == "you" && x.pending && x.step == "connection" && x.at_ms == e.at_ms && x.text == e.text) else { return false };
        e.step = "starting".into();
        record(e, "the connection is back: handed over now".into());
        true
    }

    /// Your newest message to it, the one under id `id` or saying `text`, when it says it didn't go: out of its chat.
    pub fn take_unsent(&mut self, session_id: &str, text: &str, id: &str) -> Option<Exchange> {
        let s = self.0.get_mut(session_id)?;
        let i = s.thread.iter().rposition(|e| e.role == "you" && named(e, text, id)).filter(|i| s.thread[*i].unsent)?;
        Some(s.thread.remove(i))
    }

    /// Every message of yours it hadn't taken yet, marked not sent (`why`): its agent is gone (a hosted session's
    /// Claude exited), so none of them will be. Each bubble then offers Send again.
    pub fn unsend_pending(&mut self, session_id: &str, why: &str) {
        for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| e.role == "you" && e.pending) {
            e.unsent = true;
            e.pending = false;
            e.step.clear();
            record(e, format!("not taken: {why}"));
        }
    }

    /// Every message of yours it hadn't taken yet, marked not sent because it didn't wake for them (`why`): Cue
    /// started its agent to take them and it ended, or never took them in time (#857). Each bubble says so.
    pub fn no_wake_pending(&mut self, session_id: &str, why: &str) {
        for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| e.role == "you" && e.pending) {
            e.unsent = true;
            e.pending = false;
            e.no_wake = true;
            e.step.clear();
            record(e, format!("not taken: {why}"));
        }
    }

    /// Every message of yours it hadn't taken yet is at `step` (#1345: "waiting" or "starting" to start, empty to
    /// clear), `what` added to each one's record. Only the bubble changes: they stay on their way, and nothing is
    /// closed. True when a bubble changed.
    pub fn step_all(&mut self, session_id: &str, step: &str, what: &str) -> bool {
        let mut changed = false;
        // Starting (again): its new process has none of them in its input yet (#1384).
        if matches!(step, "starting" | "waiting") {
            for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| e.role == "you" && e.pending) {
                e.all_in = false;
            }
        }
        for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| e.role == "you" && e.pending && e.step != step) {
            e.step = step.to_string();
            record(e, what.to_string());
            changed = true;
        }
        changed
    }

    /// Your message `text` to it, still on its way, has got as far as `step` (#1345: "starting", "received",
    /// "delivered"; #1346: "connection", held while the connection to its machine is down; "queued": handed to it
    /// mid-turn, which stays whatever the host says after; #1361: "not_reading", its host says the agent isn't reading
    /// its input, until all of it goes in; #2039: "not_started", it has it and answers, but hasn't begun on it minutes
    /// on; #2162: "stuck", started again once and still not read): only ever forward, as the facts come in whatever
    /// order (the host can say
    /// it's delivered before Cue has heard it received it). True when its bubble changed.
    pub fn step_to(&mut self, session_id: &str, text: &str, step: &str, what: &str) -> bool {
        let rank = |s: &str| ["", "waiting", "starting", "still_starting", "start_hook", "connection", "received", "not_reading", "delivered", "queued", "not_started", "stuck"].iter().position(|x| *x == s).unwrap_or(0);
        let Some(e) = self.0.get_mut(session_id).and_then(|s| on_its_way_mut(s, text)) else { return false };
        // All in, whatever step it shows (one handed mid-turn stays "queued"): a turn starting may settle it now.
        if e.pending && step == "delivered" {
            e.all_in = true;
        }
        if !e.pending || rank(step) <= rank(&e.step) {
            return false;
        }
        e.step = step.to_string();
        record(e, what.to_string());
        true
    }

    /// Your message `text` to it is all in its input while its session is still being started (#1468): a turn
    /// starting may settle it now, and its bubble stays at "starting" (Starting it), not "delivered", until it's read.
    /// True when its bubble changed.
    pub fn all_in_while_starting(&mut self, session_id: &str, text: &str) -> bool {
        let Some(e) = self.0.get_mut(session_id).and_then(|s| on_its_way_mut(s, text)) else { return false };
        e.all_in = true;
        if STARTING.contains(&e.step.as_str()) || e.step == "queued" {
            return false;
        }
        e.step = "starting".into();
        record(e, "all in its input, but it's still being started: it reads it once it's up".into());
        true
    }

    /// Its process is still starting (#2162), and your messages to it say `step`, what it's waiting for. One held for the
    /// connection, or queued, says that. True when a bubble changed.
    pub fn step_starting(&mut self, session_id: &str, step: &str, what: &str) -> bool {
        self.steps_to(session_id, |e| (STARTING.contains(&e.step.as_str()) || matches!(e.step.as_str(), "" | "received" | "delivered")).then_some((step, what)))
    }

    /// Its process is up (#2162): your messages that said it was starting say where they are. True when a bubble changed.
    pub fn step_up(&mut self, session_id: &str) -> bool {
        self.steps_to(session_id, |e| {
            let now = if e.all_in { ("delivered", "it's up, and all of it is in its input") } else { ("received", "it's up, and this is on its way in") };
            STARTING.contains(&e.step.as_str()).then_some(now)
        })
    }

    /// Started again once, it still reads nothing (#2162): each of your messages on its way says so, the same words sent
    /// twice too. True when a bubble changed.
    pub fn step_stuck(&mut self, session_id: &str) -> bool {
        self.steps_to(session_id, |_| Some(("stuck", "not answering: Cue started it again once, and it still hasn't read this")))
    }

    /// Each of your messages on its way at the step `to` gives it, if any. True when a bubble changed.
    fn steps_to<'a>(&mut self, session_id: &str, to: impl Fn(&Exchange) -> Option<(&'a str, &'a str)>) -> bool {
        let mut changed = false;
        for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| e.role == "you" && e.pending) {
            let Some((step, what)) = to(e).filter(|(step, _)| *step != e.step) else { continue };
            e.step = step.to_string();
            record(e, what.to_string());
            changed = true;
        }
        changed
    }

    /// Whether a message of yours to it is still on its way, not read yet: Stop and Send again have something to do.
    pub fn has_unread(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.thread.iter().any(|e| e.role == "you" && e.pending))
    }

    /// Whether the last message you (or Cue) sent it is one it didn't wake for (#857): its Desk item's lead hears so.
    pub fn last_no_wake(&self, session_id: &str) -> bool {
        self.0.get(session_id).and_then(|s| s.thread.iter().rev().find(|e| e.role == "you")).is_some_and(|e| e.no_wake)
    }

    /// Your message `text` to it was said by voice: the bubble says Cue added a line for the agent (or will, when
    /// it's still kept in Cue or queued in the agent's box).
    pub fn mark_voice(&mut self, session_id: &str, text: &str) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        for q in [&mut s.held, &mut s.queued].into_iter().flatten().filter(|q| is_yours(q, text)) {
            q.voice = true;
        }
        if let Some(e) = yours_mut(s, text) {
            e.voice = true;
        }
    }

    /// Your message `text` to it had a status list asked for by a prompt hook (`ask`: the hook's text): the bubble's note.
    /// True when the bubble changed.
    pub fn mark_status_ask(&mut self, session_id: &str, text: &str, ask: &str) -> bool {
        let Some(e) = self.0.get_mut(session_id).and_then(|s| yours_mut(s, text)) else { return false };
        let changed = e.status_ask.as_deref() != Some(ask);
        e.status_ask = Some(ask.to_string());
        changed
    }

    /// Your message `text` to it: Cue hasn't seen the agent take it yet (`on`: a ring on the bubble while
    /// it keeps looking), or has stopped looking without a verdict (`!on`, the ring goes). True when the
    /// bubble changed.
    pub fn set_pending(&mut self, session_id: &str, text: &str, on: bool) -> bool {
        // Looking out for it: the newest copy of those words is the one just sent (the same words sent twice are two
        // to look out for, #990), not an earlier one Cue is still unsure about.
        match self.0.get_mut(session_id).and_then(|s| if on && newest_yours(s, text).is_some() { newest_yours_mut(s, text) } else { yours_mut(s, text) }) {
            Some(e) if e.pending != on => {
                e.pending = on;
                true
            }
            _ => false,
        }
    }

    /// Whether Cue is still waiting to see your message `text` taken (nothing has settled it yet).
    pub fn is_pending(&self, session_id: &str, text: &str) -> bool {
        // However many messages came since: an unsettled one is never too old to be found.
        self.0.get(session_id).is_some_and(|s| s.thread.iter().rev().any(|e| e.role == "you" && e.pending && is_yours(e, text)))
    }

    /// The oldest message of yours Cue is still waiting to see taken.
    pub fn first_pending(&self, session_id: &str) -> Option<String> {
        self.0.get(session_id)?.thread.iter().find(|e| e.role == "you" && e.pending).map(|e| e.text.clone())
    }

    /// The oldest message of yours Cue is still waiting to see taken, if its host said all of it is in the agent's
    /// input (#1384): the only one a turn starting can have read. None too while the oldest isn't all in yet.
    pub fn first_pending_in(&self, session_id: &str) -> Option<String> {
        self.0.get(session_id)?.thread.iter().find(|e| e.role == "you" && e.pending).filter(|e| e.all_in).map(|e| e.text.clone())
    }

    /// Whether a message of yours to it, still on its way, is at `step` (#1361: "not_reading").
    pub fn pending_at(&self, session_id: &str, step: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.thread.iter().any(|e| e.role == "you" && e.pending && e.step == step))
    }

    /// Every message of yours Cue is still waiting to see taken, oldest first.
    pub fn all_pending(&self, session_id: &str) -> Vec<String> {
        self.0.get(session_id).map(|s| s.thread.iter().filter(|e| e.role == "you" && e.pending).map(|e| e.text.clone()).collect()).unwrap_or_default()
    }

    /// The same, each with when you sent it.
    pub fn all_pending_at(&self, session_id: &str) -> Vec<(String, u64)> {
        self.0.get(session_id).map(|s| s.thread.iter().filter(|e| e.role == "you" && e.pending).map(|e| (e.text.clone(), e.at_ms)).collect()).unwrap_or_default()
    }

    /// One more step in your message's way to the agent ("Enter again: it was still in its box").
    pub fn note_delivery(&mut self, session_id: &str, text: &str, what: &str) {
        if let Some(e) = self.0.get_mut(session_id).and_then(|s| yours_mut(s, text)) {
            record(e, what.to_string());
        }
    }

    /// Every message of yours Cue was still unsure about when it last ran (waiting to see it taken, or
    /// flagged as not taken): with the session it went to, so the question can be asked again on launch.
    pub fn unsettled(&self) -> Vec<(Origin, Exchange)> {
        self.0.values().flat_map(|s| s.thread.iter().rev().filter(|e| e.role == "you" && (e.pending || e.unsent)).map(move |e| (s.origin.clone(), e.clone()))).collect()
    }
}

/// Claude Code hands a long paste to the prompt hook wrapped in `<pasted_content id="…">` tags, and
/// cut into chunks wherever the terminal split the paste (mid-word too). Take the text back out,
/// chunks rejoined, so it reads (and matches Cue's own copy of what it typed) as sent.
pub fn unwrap_pasted(text: &str) -> String {
    const OPEN: &str = "<pasted_content";
    const CLOSE: &str = "</pasted_content";
    let mut out = String::new();
    let mut rest = text;
    loop {
        let Some(i) = [rest.find(OPEN), rest.find(CLOSE)].into_iter().flatten().min() else { break };
        let Some(len) = rest[i..].find('>') else { break };
        out.push_str(&rest[..i]);
        let closing = rest[i..].starts_with(CLOSE);
        rest = &rest[i + len + 1..];
        if closing {
            // "…\n</pasted_content>\n\n\n<pasted_content>\n…": one chunk ends, the next carries on.
            if out.ends_with('\n') {
                out.pop();
            }
            if rest.trim_start().starts_with(OPEN) {
                rest = rest.trim_start();
            }
        } else if let Some(r) = rest.strip_prefix('\n') {
            rest = r;
        }
    }
    out.push_str(rest);
    out
}

/// The agent got `received`: the message of yours that is, among the last few, if Cue was still unsure
/// about it, is settled as taken. Compared as the agent got it (spacing changed, image paths after it,
/// a long paste's wrapper taken off by the caller), not character for character. A joined one holds
/// only what you typed: the agent got the message above glued before it. Several sent while it worked and taken in
/// as one (`received` holds each, line after line) are each settled. True when one was settled.
///
/// This is the one place a message becomes "taken". Whoever saw it (the prompt hook, the log, a dialog,
/// an agent's own word) comes here, however late: a verdict that it didn't go is overturned by it.
pub(super) fn taken(s: &mut Session, received: &str, witness: &str) -> bool {
    let received = received.trim();
    if received.is_empty() {
        return false;
    }
    // Just an image, no words: the agent got it if the image (its file, which goes in with the message) is in
    // what it got.
    let image_got = |e: &Exchange| e.text.trim().is_empty() && e.images.iter().filter_map(|p| p.rsplit('/').next()).any(|n| !n.is_empty() && received.contains(n));
    // Several messages that reached it while it worked are taken in as one (#990): Claude Code joins them, each
    // starting on a line of its own, into a single message. Each of them is taken, not only the first: a later one
    // left unsettled said Sending… until a turn after it started. So a message matches at the start of any line, and
    // each line settles one message at most (the same words sent twice and taken once settle one of them).
    let mut starts: Vec<usize> = std::iter::once(0).chain(received.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let mut any = false;
    for e in s.thread.iter_mut().rev().filter(|e| e.role == "you" && (e.unsent || e.pending)) {
        let at = starts.iter().position(|&i| crate::logs::transcript::is_message(&received[i..], &e.text));
        if let Some(k) = at {
            starts.remove(k);
        }
        if at.is_some() || (e.joined && glued_after(received, &e.text, &[])) || image_got(e) {
            e.unsent = false;
            e.pending = false;
            e.step.clear();
            record(e, format!("taken: {witness}"));
            any = true;
        }
    }
    any
}

/// Is `e` your message `text`, as Cue sent it? The same words; a long one may have been cut short in
/// the thread (YOURS_CHARS) or had its spacing changed, so for those the same start is enough.
fn is_yours(e: &Exchange, text: &str) -> bool {
    // A message to a Desk's lead: its words follow the Desk's block (#617, said by voice to the lead).
    e.text.trim() == text.trim() || crate::desk::without_block(&e.text).trim() == text.trim() || (is_long(text) && (crate::logs::transcript::is_message(&e.text, text) || crate::logs::transcript::is_message(text, &e.text)))
}

/// Your message `text` sent again (Send again, Try again, or the same words sent anew): an earlier copy of it that
/// said it didn't go is out of the chat, so only the new one shows how it went (#2196).
pub(super) fn drop_sent_again(s: &mut Session, text: &str) {
    s.thread.retain(|e| !(e.role == "you" && e.unsent && is_yours(e, text)));
}

/// Whether `e` is your message under id `id`, or, with none given, the one saying `text`.
fn named(e: &Exchange, text: &str, id: &str) -> bool {
    if id.is_empty() { is_yours(e, text) } else { e.msg_id == id }
}

/// Your message `text` in the thread: one Cue is still unsure about, however many came since; else among the last
/// few of yours (a short one, "yes", mustn't be taken for the same words long before).
fn yours_mut<'a>(s: &'a mut Session, text: &str) -> Option<&'a mut Exchange> {
    let unsettled = s.thread.iter().rposition(|e| e.role == "you" && (e.pending || e.unsent) && is_yours(e, text));
    match unsettled {
        Some(i) => s.thread.get_mut(i),
        None => newest_yours_mut(s, text),
    }
}

/// Your message `text` still on its way, as the agent got it (its pictures' paths after the words, a Desk's block
/// before them): the oldest one on its way it is, as `taken` matches it.
fn on_its_way_mut<'a>(s: &'a mut Session, text: &str) -> Option<&'a mut Exchange> {
    let got = unwrap_pasted(text);
    let i = s.thread.iter().rposition(|e| e.role == "you" && e.pending && is_yours(e, text))
        .or_else(|| s.thread.iter().position(|e| e.role == "you" && e.pending && crate::logs::transcript::is_message(got.trim(), &e.text)))?;
    s.thread.get_mut(i)
}

/// How many of your latest messages a settled one is looked for among.
const RECENT_YOURS: usize = 3;

/// Your newest message `text` among the last `RECENT_YOURS` of yours, settled or not.
fn newest_yours<'a>(s: &'a Session, text: &str) -> Option<&'a Exchange> {
    s.thread.iter().rev().filter(|e| e.role == "you").take(RECENT_YOURS).find(|e| is_yours(e, text))
}

/// The same, to change.
fn newest_yours_mut<'a>(s: &'a mut Session, text: &str) -> Option<&'a mut Exchange> {
    s.thread.iter_mut().rev().filter(|e| e.role == "you").take(RECENT_YOURS).find(|e| is_yours(e, text))
}

/// Keep the last few steps of a message's delivery record (enough for one send with its retries).
pub(super) const DELIVERY_STEPS: usize = 8;

/// The steps of a message whose session's process isn't up yet.
const STARTING: [&str; 3] = ["starting", "still_starting", "start_hook"];

/// What the stopwatch #1343 took out wrote on a message it gave up on: a session started for it that took nothing in
/// 50 seconds "didn't wake". Mostly slow starts that read it after all (send-reliability-review.md cause 3).
const STOPWATCH_NO_WAKE: &str = "it didn't wake: started again, it took nothing in ";

/// Messages of `s`'s still marked "didn't wake" by that stopwatch, cleared (#1347): the rule is gone, and its verdict
/// was a guess. The bubble shows as an ordinary message, its record saying why. True when one was.
pub(super) fn clear_stopwatch_no_wake(s: &mut Session) -> bool {
    let mut any = false;
    for e in s.thread.iter_mut().filter(|e| e.role == "you" && e.no_wake && e.delivery.iter().any(|d| d.what.contains(STOPWATCH_NO_WAKE))) {
        e.no_wake = false;
        e.unsent = false;
        record(e, "cleared: the 50-second rule that marked this didn't wake is gone (#1347)".into());
        any = true;
    }
    any
}

pub(super) fn record(e: &mut Exchange, what: String) {
    e.delivery.push(crate::model::Delivery { at_ms: now_ms(), what });
    let excess = e.delivery.len().saturating_sub(DELIVERY_STEPS);
    e.delivery.drain(..excess);
}
