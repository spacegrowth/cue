//! Who a turn's reply answers (#1439): stamped by the hub on the reply as it's noted, from what the turn took in,
//! so no screen has to guess it from the thread's order or the reply's words. A reply to a turn of only Cue's
//! messages is Activity's; one to a turn with any message of yours is the chat's.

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
/// was written (a message that reached the agent mid-turn). Any message of yours among them: it answers you; only
/// Cue's: Cue. Nothing new (a turn that goes on, as one its background agents woke): the turn before's stamp.
pub(super) fn stamp(thread: &mut [Exchange]) {
    let Some(n) = thread.iter().rposition(|e| e.role == "agent") else { return };
    if !thread[n].answers.is_empty() {
        return;
    }
    let prev = thread[..n].iter().rposition(|e| e.role == "agent" && !e.answers.is_empty());
    let (after, since, claimed) = match prev {
        Some(p) => (p + 1, thread[p].at_ms, thread[p].took.clone()),
        None => (0, 0, vec![]),
    };
    let took: Vec<&Exchange> = thread[..n]
        .iter()
        .enumerate()
        .filter(|(i, e)| takes_in(e) && !claimed.contains(&e.at_ms) && (*i >= after || taken_at(e) > since))
        .map(|(_, e)| e)
        .collect();
    let (answers, at): (&str, Vec<u64>) = if took.is_empty() {
        match prev {
            Some(p) => (thread[p].answers.as_str(), thread[p].took.clone()),
            None => return,
        }
    } else {
        let yours = took.iter().any(|e| e.role == "you" && !e.cue);
        (if yours { YOU } else { CUE }, took.iter().map(|e| e.at_ms).collect())
    };
    let answers = answers.to_string();
    let reply = &mut thread[n];
    reply.answers = answers;
    reply.took = at;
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
}
