//! A turn's end: the reply into its chat, the card that waits for you (or the agent driving it), what follows
//! (its numbers, what it changed, its About, a queued review) and the notification.

use super::*;
use super::asks::notify_title;

/// A queued message taken from the queue this recently was taken as the turn before it ended: it's
/// the next turn's prompt, not the prompt of the turn now ending.
pub(super) const TAKEN_SETTLE_MS: u64 = 3000;

/// Context this full (percent) at a turn's end: the notification says so and offers Compact.
const CONTEXT_HIGH: u8 = 80;

/// What a turn that just ended said, and what came with it, for the chat and its card.
struct TurnEnd {
    message: String,
    /// What a Stop hook's follow-up added after the answer.
    followup: String,
    /// What you sent during the turn that it hasn't read yet: the next turn's prompt, so it goes below this
    /// turn's reply (it was noted when you sent it, above where the reply lands).
    unread: Option<Exchange>,
    /// Its teammates' and other sessions' messages to it since the chat last read them.
    heard: Vec<transcript::Heard>,
    /// A Stop hook sent it back to work and it stopped again: this turn ended once before, and Cue noted its
    /// answer then. The same answer isn't a second reply (note's own folding misses it when a message of
    /// yours, sent as the turn seemed over, sits between).
    ended_before: bool,
}

/// The card a finished turn put up, and what its notification needs.
struct EndedCard {
    id: String,
    title: (String, String),
    /// You asked to be told ("Tell me").
    watched: bool,
    /// How long the turn took, when Cue saw it start.
    took: Option<u64>,
    /// The same answer as its turn's first end (a Stop hook sent it back): told once already.
    again: bool,
}

/// How a turn that waits for you ended in the store (`waiting_for_you`).
enum Ended {
    /// Its own card put up.
    Card(EndedCard),
    /// Its reply in its chat under a Desk lead's own Yes / No card, still open.
    DeskCardOpen,
    /// A decision of its own still open: that card is the one that counts.
    Asking,
    /// A Desk lead's turn on only Cue's own word (`cues_word_only`): its reply in its chat, nothing waits on you.
    LeadQuiet,
}

/// Whether Desk lead `sid`'s turn that just ended took in only Cue's own word that asks nothing of it (#1770): its
/// hand-over ("handoff") or a change of its saved at once, or its Undo ("saved", desk/hub/lead/lands.rs). Its reply
/// then isn't for you: no card says it waits on you, unless `reply` ends asking something. What it took is what came
/// after its reply before; `again`: this reply was noted already (its turn ended twice), so that's before this one.
fn cues_word_only(st: &Store, sid: &str, reply: &str, again: bool) -> bool {
    if st.desk.lead_of(sid).is_none() || reply.lines().rev().map(str::trim).find(|l| !l.is_empty()).is_some_and(|l| l.ends_with('?')) {
        return false;
    }
    let thread = st.sessions.thread(sid);
    let mut agent = thread.iter().enumerate().filter(|(_, e)| e.role == "agent").map(|(n, _)| n).rev();
    if again {
        agent.next();
    }
    let from = agent.next().map_or(0, |n| n + 1);
    let to = if again { thread.iter().rposition(|e| e.role == "agent").unwrap_or(thread.len()) } else { thread.len() };
    let took: Vec<_> = thread[from..to].iter().filter(|e| e.role == "you" && !e.decision && !e.pending && !e.unsent).collect();
    !took.is_empty() && took.iter().all(|e| e.cue && !e.by_you && matches!(e.kind.as_str(), "saved" | "handoff"))
}

impl Hub {
    /// Your message queued during the turn that just ended, unless the turn read it (absorbed between
    /// steps) or it's this turn's own prompt (taken from the queue a while ago).
    fn unread_queued(&self, origin: &Origin) -> Option<crate::model::Exchange> {
        let q = self.read(|st| st.sessions.queued(&origin.session_id))?;
        if origin.transcript_path.is_empty() {
            return Some(q);
        }
        match transcript::read_state(&origin.harness, &origin.transcript_path, &q.text, q.at_ms) {
            Some(transcript::Queued::Absorbed) => None,
            Some(transcript::Queued::Taken(Some(at))) if now_ms().saturating_sub(at) > TAKEN_SETTLE_MS => None,
            _ => Some(q),
        }
    }

    /// Its teammates' messages to it that the chat hasn't shown yet, from its log (where Cue can read it).
    /// The first time, from a minute before the turn that just ended started (else the last 10 minutes): a message
    /// that started the turn itself is logged as Claude reads it, before Cue sees the turn start (hosted, at once).
    fn teammates_heard(&self, origin: &Origin) -> Vec<transcript::Heard> {
        let Some(log) = super::send::log_here(origin) else { return vec![] };
        let since = self.read(|st| {
            let read = st.sessions.teammates_read(&origin.session_id);
            if read > 0 { read } else { st.sessions.turn_started(&origin.session_id).map(|at| at.saturating_sub(60 * 1000)).unwrap_or_else(|| now_ms().saturating_sub(10 * 60 * 1000)) }
        });
        transcript::teammate_messages_after(log, since)
    }

    pub(super) fn on_stopped(&self, origin: Origin, message: String, turn: &[TurnPart], driven_by: &str) {
        let unread = self.turn_over(&origin);
        let (message, followup) = split_turn(message, turn, &crate::config::turn_mode());
        // What its teammates and other sessions said to it since the chat last read them: those come with no
        // prompt hook, so only its log has them. They go in above the reply that answers them.
        let heard = self.teammates_heard(&origin);
        let end = TurnEnd { message, followup, unread, heard, ended_before: turn.iter().any(|p| p.hooked) };
        // A Pi or Codex session's crew lines (#1711), anywhere in what it wrote itself this turn, read once.
        if !end.ended_before {
            let mut wrote: Vec<&str> = turn.iter().map(|p| p.text.as_str()).collect();
            if wrote.is_empty() {
                wrote.push(&end.message);
            }
            self.crew_lines_said(&origin, &wrote);
        }
        // A crew member that's a session of its own: its reply went to its lead, and its turn is that lead's, not yours.
        let member = self.crew_member_turn_ended(&origin, &end.message);
        let driven_by = member.as_deref().unwrap_or(driven_by);
        // Messages it was asked to send you (`INBOX:` lines, inbox.rs), anywhere in what it wrote itself this turn (not
        // only its last message: it may write one, work on, and end on "Done."), never in a Stop hook's follow-up.
        // Only a session you talk to yourself, or a loop's lead: one another agent drives has no say in your Inbox.
        if driven_by.is_empty() {
            let mut wrote: Vec<&str> = turn.iter().filter(|p| !p.hooked).map(|p| p.text.as_str()).collect();
            // A client that sends no parts: its last message is all there is.
            if wrote.is_empty() {
                wrote.push(&end.message);
            }
            self.inbox_said(&origin, &wrote, end.ended_before);
        }
        // The moment you asked a sound for, said by its `RING:` line (#2182, ring.rs).
        self.ring_turn_said(&origin.session_id, turn, &end.message, end.ended_before);
        // Its turn ended with background agents still at work (Claude Code's Agent tool): it's at its
        // prompt, but its answer isn't in yet; Claude Code wakes it when they report. So it waits on
        // them, not on you, and the chat shows them at work. (A message you send goes straight in.)
        let (helpers, background, scripts) = if driven_by.is_empty() && origin.harness == "claude" && !origin.transcript_path.is_empty() {
            let (background, scripts) = self.background_left(&origin);
            // Its agents ran inside its process: one that has ended took them with it, notice or not (#2049).
            let sid = origin.session_id.as_str();
            let gone = origin.hosted && !self.hosted_for(sid).running(sid);
            let (ended, told) = self.read(|st| (st.sessions.agent_ended_ms(sid), st.sessions.quiet_told(sid)));
            (if gone { 0 } else { crate::steps::running_helpers_since(&origin.transcript_path, ended, &told).len() as u64 }, background, scripts)
        } else {
            (0, 0, Vec::new())
        };
        // Its shell commands still running in the background (tests, a build): its item shows them, still at work,
        // not stopped (#435). Claude Code wakes it when they end, and its next turn clears this.
        self.write(|st| {
            st.sessions.set_background(&origin.session_id, background);
            st.sessions.set_running(&origin.session_id, &scripts);
        });
        let driven_by = if helpers > 0 { crate::sessions::helpers_words(helpers) } else { driven_by.to_string() };
        // Another agent drives this session (a helper its lead started, labelled CUE_DRIVEN_BY): its finished turn is for that
        // agent, so it stays in Working as "waiting on its lead" instead of becoming your card.
        if !driven_by.is_empty() && (helpers > 0 || !crate::config::flag("/agents/show_driven")) {
            return self.stopped_for_driver(&origin, end, &driven_by, (helpers, background));
        }
        self.stopped_for_you(origin, end);
    }

    /// A turn is over: a rename it missed while busy is typed, whatever you queued during it has been read
    /// (or is read next), a plan limit is behind us, and a hand-off note it wrote itself is noticed. Returns
    /// what you queued that it hasn't read yet.
    fn turn_over(&self, origin: &Origin) -> Option<Exchange> {
        self.deliver_deferred_rename(&origin.session_id);
        let unread = self.unread_queued(origin);
        self.write(|st| st.sessions.set_queued(&origin.session_id, None));
        if origin.harness == "claude" {
            self.limits_lifted(&origin.session_id);
        }
        // It wrote its hand-off note itself: its card offers "Continue in a new session".
        if crate::hub::notice_handoff(self, &origin.session_id) {
            self.changed();
        }
        // A Desk handing off to this lead (#841): it's ready, its first turn over.
        self.desk_handed_to(&origin.session_id);
        // The note the Desk asked of a session grown too big: it goes on in a fresh session (desk/hub/lead/handoff.rs).
        if let Some(log) = super::send::log_here(origin) {
            self.desk_hand_on(&origin.session_id, log);
        }
        unread
    }

    /// A finished turn that's for the agent driving it (`helpers`: its own background agents, and how many
    /// run in the background), not for you: in Working, waiting on it.
    fn stopped_for_driver(&self, origin: &Origin, end: TurnEnd, driven_by: &str, (helpers, background): (u64, u64)) {
        self.write(|st| {
            let sid = origin.session_id.clone();
            st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid));
            st.sessions.mark(origin, "agent", None);
            st.sessions.turn_ended(&sid);
            st.sessions.set_driven_by(&sid, driven_by);
            st.sessions.set_helpers(&sid, helpers);
            st.sessions.set_background(&sid, background);
            st.sessions.note_teammates(&sid, &end.heard, crate::config::context_keep());
            let again = end.ended_before && st.sessions.last_reply_is(&sid, &end.message);
            Self::reply_noted(st, &sid, &end, again);
        });
        self.changed();
    }

    /// A finished turn that waits for you: its card, then what follows a turn's end, then the notification.
    fn stopped_for_you(&self, origin: Origin, end: TurnEnd) {
        let (sid, path) = (origin.session_id.clone(), origin.transcript_path.clone());
        let context = if !end.message.trim().is_empty() {
            vec![Ctx { role: "assistant".into(), text: end.message.clone() }]
        } else if !path.is_empty() {
            transcript::recent_context(&path, 2)
        } else {
            vec![]
        };
        let reply = end.message.clone();
        match self.write(|st| Self::waiting_for_you(st, origin, end, context)) {
            Ended::Card(card) => {
                self.after_turn_ended(&sid, &path);
                self.tell_turn_ended(&sid, &path, card);
                self.ring_turn_over(&sid, &reply);
            }
            // Its Yes / No card already called you: no second notification for the reply under it.
            Ended::DeskCardOpen | Ended::LeadQuiet => self.after_turn_ended(&sid, &path),
            Ended::Asking => {}
        }
    }

    /// The finished turn's card, put up in the store, with the session marked waiting and its reply in its
    /// chat. Asking when the session has a decision open already: that card is the one in the queue (its turn
    /// can end with one still open: a background agent of it asking), and a "Tell me" stays for the turn end
    /// that does count. A Desk lead's own Yes / No card (desk_ask) is no such decision: nobody waits on it and the
    /// lead goes on answering while it's open (#1282), so its reply goes in its chat and it's at its prompt, still
    /// showing as asking you (DeskCardOpen, no card of its own: the open one is). Nor is Cue's own Trust this folder?
    /// card on a machine (machine_trust.rs): the same, and answered, the session is back at its prompt.
    fn waiting_for_you(st: &mut Store, origin: Origin, end: TurnEnd, context: Vec<Ctx>) -> Ended {
        let sid = origin.session_id.clone();
        // Counted even with a decision open (its turn ended all the same).
        st.sessions.turn_ended(&sid);
        if let Some(ended) = open_asks(st, &sid) {
            if matches!(ended, Ended::Asking) {
                // Its turn is over: answered, it's back at its prompt, not at work with no end to come (#2039).
                st.items.iter_mut().filter(|i| i.origin.session_id == sid && i.kind != "waiting" && !i.desk).for_each(|i| i.at_prompt = true);
                return ended;
            }
            // Answered, Cue's Trust card puts it back at its prompt, not at work (machine_trust.rs `close_trust_card`).
            st.items.iter_mut().filter(|i| i.origin.session_id == sid && super::is_trust_card(i)).for_each(|i| i.at_prompt = true);
            st.sessions.mark(&origin, "deciding", None);
            st.sessions.set_queued(&sid, None);
            st.sessions.note_teammates(&sid, &end.heard, crate::config::context_keep());
            let again = end.ended_before && st.sessions.last_reply_is(&sid, &end.message);
            Self::reply_noted(st, &sid, &end, again);
            return Ended::DeskCardOpen;
        }
        // A Desk lead that only read Cue's own word (its hand-over, a change saved at once): back at its prompt, its
        // reply in its chat, and no card of its own; one it has for you already stays (#1770).
        let again = end.ended_before && st.sessions.last_reply_is(&sid, &end.message);
        if cues_word_only(st, &sid, &end.message, again) {
            st.sessions.mark(&origin, "waiting", None);
            st.sessions.set_queued(&sid, None);
            st.sessions.note_teammates(&sid, &end.heard, crate::config::context_keep());
            Self::reply_noted(st, &sid, &end, again);
            return Ended::LeadQuiet;
        }
        // A message you kept for it goes now and the turn carries on: a "Tell me" waits for that to end too.
        let watched = st.sessions.held(&sid).is_none() && st.sessions.take_watch(&sid);
        let took = st.sessions.turn_started(&sid).map(|at| now_ms().saturating_sub(at));
        st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid));
        st.sessions.mark(&origin, "waiting", None);
        st.sessions.set_queued(&sid, None);
        if watched {
            st.sessions.set_told(&sid, took.unwrap_or(0));
        }
        st.sessions.note_teammates(&sid, &end.heard, crate::config::context_keep());
        let thread = st.sessions.thread(&sid);
        let again = end.ended_before && st.sessions.last_reply_is(&sid, &end.message);
        Self::reply_noted(st, &sid, &end, again);
        let mut it = Self::new_item(st, "waiting", origin);
        it.thread = thread;
        it.context = context;
        it.message = end.message;
        it.followup = end.followup;
        let title = notify_title(&it);
        let id = it.id.clone();
        st.items.push(it);
        Ended::Card(EndedCard { id, title, watched, took, again })
    }

    /// The turn's reply in its chat (not `again`: the same answer at its second end, noted already), a message of
    /// yours it hasn't read below it, and the reply stamped with who it answers (#1439, sessions/answers.rs): what the
    /// turn took in, that unread message left out.
    fn reply_noted(st: &mut Store, sid: &str, end: &TurnEnd, again: bool) {
        if !again {
            st.sessions.note(sid, "agent", &end.message, crate::config::context_keep());
        }
        if let Some(q) = &end.unread {
            st.sessions.below_reply(sid, q);
        }
        // A turn that wrote nothing has no reply to stamp: what it took in goes with the next reply's turn, though
        // without the request tags of Cue's messages in it (#1534): the next reply doesn't answer those.
        if !again && !end.message.trim().is_empty() {
            st.sessions.stamp_reply(sid);
        } else if !again {
            st.sessions.wordless_turn(sid);
        }
    }

    /// What follows a turn's end: its card's numbers, what it changed, the status lists it was asked for, its
    /// About, and a review queued for it if it's a lead.
    fn after_turn_ended(&self, sid: &str, path: &str) {
        // How full its context is now (read here, with the store let go).
        let pct = (!path.is_empty()).then(|| crate::steps::context_pct(path)).flatten().unwrap_or(0);
        self.write(|st| st.sessions.set_context(sid, pct));
        // Its card lands with its cache and context numbers, not at the next tick.
        self.cache_tick();
        self.changed();
        self.turn_changes(sid);
        if !path.is_empty() {
            self.status_asks_from(sid, path);
        }
        // A lead's turn ended: its next queued review, or its crew's commit asks that wait, go (after a moment, for its
        // hooks to settle, and for a message of yours kept for it to go first).
        if self.read(|st| st.review_queue.iter().any(|q| q.lead == sid) || st.sessions.team(sid).iter().any(|t| t.commit_wait_ms > 0)) {
            self.later(1500, |me| me.drain_reviews());
        }
    }

    /// The finished turn's notification, unless something says you needn't be called back for it.
    fn tell_turn_ended(&self, sid: &str, path: &str, card: EndedCard) {
        // Context high (80%+): the notification says so and offers Compact.
        let full = (!path.is_empty()).then(|| crate::steps::context_pct(path)).flatten().filter(|p| *p >= CONTEXT_HIGH);
        // Put off for later: it waits under Need to decide, without a notification. A message you kept for it
        // goes now: nothing to tell you, it's working again in a moment.
        let (later, held) = self.read(|st| (st.sessions.is_later(sid), st.sessions.held(sid).is_some()));
        // The note Cue asked for while you're away (its tick, or Settings): no need to call you back for it.
        let noted = !path.is_empty() && crate::steps::last_prompt(path).1 && crate::db::handoff(sid).is_some_and(|k| k.ahead > crate::hub::AHEAD_YOU);
        let EndedCard { id, title, watched, took, again } = card;
        // You asked to be told ("Tell me"): it tells you whatever else would keep it quiet, Cue in front too.
        if watched {
            let took = took.map(|ms| format!("Took {} · ", took_words(ms))).unwrap_or_default();
            self.notify_watched(&id, &title.0, &format!("{took}you asked to be told\n{}", title.1), if full.is_some() { "turn-full" } else { "turn" });
        // The same answer at its turn's second end (a Stop hook sent it back): told once already.
        } else if crate::config::flag("/notify/finished") && !later && !held && !noted && !again {
            match full {
                Some(p) => self.notify(&id, &format!("{} · context {p}%", title.0), &title.1, "turn-full"),
                None => self.notify(&id, &title.0, &title.1, "turn"),
            }
        }
    }
}

/// The cards open for session `sid` as its turn ends: none (None), only ones nothing of the agent's waits on (a Desk
/// lead's Yes / No card, Cue's own Trust this folder? card: DeskCardOpen), or one of its own among them (Asking).
fn open_asks(st: &Store, sid: &str) -> Option<Ended> {
    let mut open = st.items.iter().filter(|i| i.kind != "waiting" && i.origin.session_id == sid).peekable();
    open.peek()?;
    Some(if open.any(|i| !i.desk && !super::is_trust_card(i)) { Ended::Asking } else { Ended::DeskCardOpen })
}

/// How long a turn ran, as a notification says it: "45s", "38m", "1h 52m".
fn took_words(ms: u64) -> String {
    let s = ms / 1000;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        _ => format!("{}h {}m", s / 3600, s % 3600 / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card open for session "s": Cue's Trust card (`trust`), else a question of the agent's own.
    fn card(st: &mut Store, trust: bool) {
        let origin = Origin { session_id: "s".into(), ..Default::default() };
        let mut it = Hub::new_item(st, "question", origin);
        if trust {
            it.tool_input = json!({ "questions": [], "machine_trust": { "machine": "box", "dir": "/srv/app" } });
        }
        st.items.push(it);
    }

    #[test]
    fn a_turn_ending_with_only_cues_trust_card_open_waits_on_you_and_one_with_its_own_ask_is_asking() {
        let mut st = Store::default();
        assert!(open_asks(&st, "s").is_none(), "nothing open: its own card");
        card(&mut st, true);
        assert!(matches!(open_asks(&st, "s"), Some(Ended::DeskCardOpen)), "Cue's Trust card alone: waiting on you at it");
        assert!(super::super::waits_only_on_trust(&st, "s"));
        card(&mut st, false);
        assert!(matches!(open_asks(&st, "s"), Some(Ended::Asking)), "its own ask beside it is the one that counts");
        assert!(!super::super::waits_only_on_trust(&st, "s"));
    }
}

