//! Who a turn's reply answers (#1439): stamped by the hub on the reply as it's noted, from what the turn took in,
//! so no screen has to guess it from the thread's order or the reply's words. A reply to a turn of only Cue's
//! messages is Activity's; one to a turn with any message of yours is the chat's. Since #1534 a reply serves the
//! requests (`reqs`) of what its turn took in: yours, and those Cue's messages carry (your answer Cue passed on, Cue's
//! answer to a reply that served one); with any, it answers you.

use super::Sessions;
use crate::model::Exchange;

/// The reply answers a turn with a message of yours in it.
pub const YOU: &str = "you";
/// The reply answers a turn of only Cue's messages (a notice, an answer, a session's question, another Desk's).
pub const CUE: &str = "cue";

impl Sessions {
    /// The turn reply just noted (the thread's last agent message), stamped with who it answers and the messages its
    /// turn took in. Once: a reply stamped already (the same answer at a turn's second end) keeps its stamp.
    pub fn stamp_reply(&mut self, session_id: &str) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        stamp(&mut s.thread);
    }
}

/// When `e` was taken by the agent: its delivery record's "taken", else when it was noted (a message the agent's own
/// report noted is taken as it's noted).
fn taken_at(e: &Exchange) -> u64 {
    e.delivery.iter().rev().find(|d| d.what.starts_with("taken")).map_or(e.at_ms, |d| d.at_ms)
}

/// A message to the session that a turn takes in: yours or Cue's ("you", Cue's marked `cue`), or another session's
/// ("peer", one it got): not your answer to a permission, not one still on its way, not one it sent.
fn takes_in(e: &Exchange) -> bool {
    match e.role.as_str() {
        "you" => !e.decision && !e.pending && !e.unsent,
        "peer" => e.to.is_empty(),
        _ => false,
    }
}

/// Stamp `thread`'s last agent message, the reply that ends a turn: what the turn took in is every message taken since
/// the reply before (the last stamped one), not claimed by it: after it in the thread, or before it but taken after it
/// was written (a message that reached the agent mid-turn). Any message of yours among them, or any request tag: it
/// answers you; only Cue's untagged: Cue. Nothing new (a turn that goes on, as one its background agents woke): the
/// turn before's stamp.
pub(super) fn stamp(thread: &mut [Exchange]) {
    let Some(n) = thread.iter().rposition(|e| e.role == "agent") else { return };
    if !thread[n].answers.is_empty() {
        return;
    }
    let Some((answers, at, reqs)) = answer_at(thread, n) else { return };
    let reply = &mut thread[n];
    reply.answers = answers;
    reply.took = at;
    reply.reqs = reqs;
}

/// Who the turn whose reply would be at `n` answers, the moments of what it took in and the requests it serves, as
/// `stamp` writes them; None with nothing to go by (nothing taken, no stamped reply before).
fn answer_at(thread: &[Exchange], n: usize) -> Option<(String, Vec<u64>, Vec<u64>)> {
    let (prev, took) = turn_took(thread, n);
    if took.is_empty() {
        return prev.map(|p| (thread[p].answers.clone(), thread[p].took.clone(), thread[p].reqs.clone()));
    }
    let took: Vec<&Exchange> = took.iter().map(|i| &thread[*i]).collect();
    let yours = took.iter().any(|e| e.role == "you" && !e.cue);
    let reqs = reqs_of(&took);
    Some(((if yours || !reqs.is_empty() { YOU } else { CUE }).to_string(), took.iter().map(|e| e.at_ms).collect(), reqs))
}

/// The turn a session is at work on now (#1848), as its reply will be stamped once it ends: who it answers ("you" |
/// "cue", "" when nothing says) and the moments of the messages it took in. The lead's chat says "Thinking" only on
/// a turn that answers you; on one Cue or a session started it says, quietly, what it's handling, and keeps that
/// turn's words out of the chat from its first one, not only once the reply is stamped.
pub(super) fn live(thread: &[Exchange]) -> (String, Vec<u64>) {
    answer_at(thread, thread.len()).map(|(a, at, _)| (a, at)).unwrap_or_default()
}

/// The requests of yours (#1534) what a turn took in serves: each message of yours opens one (tagged by its `at_ms`),
/// and each of Cue's carries the tags it was sent with. Oldest first, each once.
fn reqs_of(took: &[&Exchange]) -> Vec<u64> {
    let mut reqs: Vec<u64> = took.iter().flat_map(|e| if e.role == "you" && !e.cue { vec![e.at_ms] } else { e.reqs.clone() }).collect();
    reqs.sort_unstable();
    reqs.dedup();
    reqs
}

/// What the turn whose reply would be at `n` (its end: `thread.len()` for a turn that wrote nothing) took in, by place
/// in `thread`: every message taken since the reply before (the last stamped one, also given), not claimed by it.
fn turn_took(thread: &[Exchange], n: usize) -> (Option<usize>, Vec<usize>) {
    let prev = thread[..n].iter().rposition(|e| e.role == "agent" && !e.answers.is_empty());
    let (after, since, claimed) = match prev {
        Some(p) => (p + 1, thread[p].at_ms, thread[p].took.as_slice()),
        None => (0, 0, &[][..]),
    };
    let took = thread[..n].iter().enumerate().filter(|(i, e)| takes_in(e) && !claimed.contains(&e.at_ms) && (*i >= after || taken_at(e) > since)).map(|(i, _)| i).collect();
    (prev, took)
}

/// A turn that wrote nothing ended (#1534): what it took in still goes with the next reply's turn (as #1439 has it),
/// but Cue's messages in it lose their request tags, so a later, unrelated reply isn't taken for an answer to them.
pub(super) fn drop_tags(thread: &mut [Exchange]) {
    let (_, took) = turn_took(thread, thread.len());
    for i in took {
        if thread[i].cue {
            thread[i].reqs.clear();
        }
    }
}

impl Sessions {
    /// The requests of yours session `session_id`'s latest reply serves (#1534), as stamped: Cue's direct answers to
    /// that reply's lines carry them on (desk/hub/turn/said.rs).
    pub fn reply_reqs(&self, session_id: &str) -> Vec<u64> {
        self.0.get(session_id).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent")).map(|e| e.reqs.clone()).unwrap_or_default()
    }

    /// The requests of yours the turn of session `session_id` that's ending serves (#2027): its reply's once that's
    /// stamped (the last thing in its thread), else as it will be stamped from what it took in.
    pub fn turn_reqs(&self, session_id: &str) -> Vec<u64> {
        let Some(s) = self.0.get(session_id) else { return Vec::new() };
        match s.thread.last() {
            Some(e) if e.role == "agent" && !e.answers.is_empty() => e.reqs.clone(),
            _ => answer_at(&s.thread, s.thread.len()).map(|(_, _, r)| r).unwrap_or_default(),
        }
    }

    /// What the turn of session `session_id` that's ending took in (#2043), as its reply will be stamped (`turn_took`).
    pub fn turn_took_in(&self, session_id: &str) -> Vec<Exchange> {
        let Some(s) = self.0.get(session_id) else { return Vec::new() };
        turn_took(&s.thread, s.thread.len()).1.into_iter().map(|i| s.thread[i].clone()).collect()
    }

    /// Session `session_id`'s turn ended with nothing written: see `drop_tags`.
    pub fn wordless_turn(&mut self, session_id: &str) {
        if let Some(s) = self.0.get_mut(session_id) {
            drop_tags(&mut s.thread);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Delivery;

    fn ex(role: &str, at: u64) -> Exchange {
        Exchange { role: role.into(), text: format!("{role} {at}"), at_ms: at, ..Default::default() }
    }
    fn cue(at: u64) -> Exchange {
        Exchange { cue: true, kind: "notice".into(), ..ex("you", at) }
    }

    #[test]
    fn a_reply_to_only_cues_notices_answers_cue_and_one_with_yours_answers_you() {
        let mut t = vec![cue(1), cue(2), ex("agent", 3)];
        stamp(&mut t);
        assert_eq!((t[2].answers.as_str(), t[2].took.clone()), (CUE, vec![1, 2]));
        t.extend([cue(4), ex("you", 5), ex("agent", 6)]);
        stamp(&mut t);
        assert_eq!((t[5].answers.as_str(), t[5].took.clone()), (YOU, vec![4, 5]));
    }

    #[test]
    fn the_turn_at_work_answers_as_its_reply_will_be_stamped() {
        // At work on Cue's notice: Cue's, with the notice it took; your message still on its way isn't this turn's.
        let mut t = vec![ex("you", 1), ex("agent", 2)];
        stamp(&mut t);
        t.extend([cue(3), Exchange { pending: true, ..ex("you", 4) }]);
        assert_eq!(live(&t), (CUE.to_string(), vec![3]));
        // Your message taken mid-turn: the turn answers you now, as its reply will.
        t[3].pending = false;
        assert_eq!(live(&t), (YOU.to_string(), vec![3, 4]));
        // Nothing new since its reply (its background agent woke it): the turn before's.
        let mut t = vec![cue(1), ex("agent", 2)];
        stamp(&mut t);
        assert_eq!(live(&t), (CUE.to_string(), vec![1]));
        // Nothing to go by: nothing said.
        assert_eq!(live(&[]), (String::new(), vec![]));
    }

    #[test]
    fn a_message_of_yours_still_on_its_way_is_the_next_turns_not_this_ones() {
        let mut t = vec![cue(1), Exchange { pending: true, ..ex("you", 2) }, ex("agent", 3)];
        stamp(&mut t);
        assert_eq!((t[2].answers.as_str(), t[2].took.clone()), (CUE, vec![1]));
        // Taken once that turn ended: the next reply answers you, though it sits above the reply before.
        t[1].pending = false;
        t[1].delivery.push(Delivery { at_ms: 4, what: "taken: its prompt hook".into() });
        t.push(ex("agent", 5));
        stamp(&mut t);
        assert_eq!((t[3].answers.as_str(), t[3].took.clone()), (YOU, vec![2]));
    }

    #[test]
    fn a_reply_with_nothing_new_goes_on_with_the_turn_before_and_a_stamp_is_kept() {
        let mut t = vec![ex("you", 1), ex("agent", 2), ex("agent", 3)];
        stamp(&mut t);
        stamp(&mut t);
        assert_eq!(t[1].answers, "");
        t[1].answers = YOU.into();
        t[1].took = vec![1];
        t[2].answers.clear();
        stamp(&mut t);
        assert_eq!((t[2].answers.as_str(), t[2].took.clone()), (YOU, vec![1]));
        // Stamped already: a second end of the same turn changes nothing.
        t.push(cue(4));
        stamp(&mut t);
        assert_eq!(t[2].answers, YOU);
    }

    #[test]
    fn your_answer_to_a_permission_and_a_message_it_sent_take_no_part() {
        let mut t = vec![cue(1), Exchange { decision: true, ..ex("you", 2) }, Exchange { to: "crew".into(), ..ex("peer", 3) }, ex("peer", 4), ex("agent", 5)];
        stamp(&mut t);
        assert_eq!((t[4].answers.as_str(), t[4].took.clone()), (CUE, vec![1, 4]));
    }

    fn tagged(at: u64, reqs: &[u64]) -> Exchange {
        Exchange { kind: "answer".into(), reqs: reqs.to_vec(), ..cue(at) }
    }

    #[test]
    fn a_reply_to_cues_message_carrying_your_request_answers_you_and_carries_it_on() {
        // Your message, a reply, Cue's answer to its SHOW carrying your request, the reply to that.
        let mut t = vec![ex("you", 1), ex("agent", 2)];
        stamp(&mut t);
        assert_eq!((t[1].answers.as_str(), t[1].reqs.clone()), (YOU, vec![1]), "your message opens a request");
        t.extend([tagged(3, &[1]), cue(4), ex("agent", 5)]);
        stamp(&mut t);
        assert_eq!((t[4].answers.as_str(), t[4].took.clone(), t[4].reqs.clone()), (YOU, vec![3, 4], vec![1]));
        // A plain notice after it: Cue's.
        t.extend([cue(6), ex("agent", 7)]);
        stamp(&mut t);
        assert_eq!((t[6].answers.as_str(), t[6].reqs.clone()), (CUE, vec![]));
    }

    #[test]
    fn a_turn_that_writes_nothing_drops_the_tags_it_took_in() {
        let mut t = vec![cue(1), ex("agent", 2)];
        stamp(&mut t);
        // Your answer Cue passed on, taken by a turn that wrote nothing: the next reply, to a notice, isn't yours.
        t.push(tagged(3, &[3]));
        drop_tags(&mut t);
        t.extend([cue(4), ex("agent", 5)]);
        stamp(&mut t);
        assert_eq!((t[4].answers.as_str(), t[4].took.clone(), t[4].reqs.clone()), (CUE, vec![3, 4], vec![]));
    }
}
