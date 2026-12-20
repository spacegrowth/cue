//! Questions between sessions (#1824, peer.rs) over time: one unanswered five minutes after it reached its answerer
//! (not after Cue queued it: kept for a busy session, it hasn't), or waiting thirty on an away machine or a busy session,
//! goes to the lead as a TO LEAD from the asker; one waiting on a machine goes once it's back, and away time doesn't
//! count. An answered thread with no new question for thirty minutes, or one whose item is done or parked, closes as
//! settled. And a CHOICE: asked of you as a card (raised again if it's gone unanswered, as after a restart), your
//! answer sent to both sessions.

use crate::desk::hub::core::desk::{kinded, Effects};
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::peer::{asker_to, away_since, deliver, end, item_closed, item_stopped, latest, on_its_way, quiet_over, to_lead, Choice, OPEN};
use crate::desk::hub::turn::route::decide_call;
use crate::desk::tell::Band;
use crate::sessions::Kind;

/// A question this long past reaching its answerer without an answer goes to the lead.
pub(crate) const UNANSWERED_MS: u64 = 5 * 60_000;
/// A question waiting this long for its answerer's machine to come back (or its busy answerer to read it) goes to the lead.
pub(crate) const AWAY_MS: u64 = 30 * 60_000;

/// A band the tick has something to do with: an open thread's round, or a CHOICE you haven't answered or dismissed
/// whose two items are still at work.
fn ticking(st: &Store, b: &Band) -> bool {
    b.kind == "peer" && (OPEN.contains(&b.state.as_str()) || choice_waits(st, b))
}

/// CHOICE band `b` still waits on you: not answered, not dismissed, both its items at work.
fn choice_waits(st: &Store, b: &Band) -> bool {
    b.state == "choice" && b.user_answer.is_empty() && !b.dismissed && !item_stopped(st, b.item.as_deref().unwrap_or("")) && !item_stopped(st, &b.to_item)
}

impl Hub {
    /// The Desk's tick (desk/hub/landing/finish.rs): the questions between sessions whose time is up, and CHOICE cards
    /// that went missing.
    pub(crate) fn desk_peer_tick(&self) {
        if !self.read(|st| st.desk.bands.iter().any(|b| ticking(st, b))) {
            return;
        }
        let now = now_ms();
        let fx = self.write(|st| timers(st, now));
        self.desk_done(fx);
        for c in self.read(lost_choices) {
            self.desk_peer_choice_ask(&c);
        }
    }

    /// CHOICE `c` asked of you: a card in the asker's name, on its item, marked so `desk_peer_choice_answered` knows it.
    /// Its item is set here, not through `desk_ask`'s, so it never replaces an older card on that item (a second CHOICE
    /// on the same item is a second card: both stay till you answer each).
    pub(crate) fn desk_peer_choice_ask(&self, c: &Choice) {
        let Some(id) = self.desk_ask(&c.asker_sid, &c.project, &c.question, &[], None, None) else { return };
        self.write(|st| {
            if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                it.tool_input["desk_peer"] = json!(c);
                it.tool_input["desk_item"] = json!(c.item);
            }
        });
        self.changed();
    }

    /// Card `id` answered with `d`: when it's a CHOICE's (true), closed, and your answer sent to both sessions.
    pub(crate) fn desk_peer_choice_answered(&self, id: &str, d: &Decision) -> bool {
        let c = self.read(|st| st.items.iter().find(|i| i.id == id && i.desk).and_then(|i| serde_json::from_value::<Choice>(i.tool_input["desk_peer"].clone()).ok()));
        let Some(c) = c else { return false };
        let answer = d.answers.as_ref().and_then(|a| a.as_object()).and_then(|a| a.values().next()).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()));
        let answer = answer.or_else(|| d.message.clone()).unwrap_or_else(|| if d.behavior == "deny" { "no".into() } else { "yes".into() });
        self.write(|st| st.waiters.remove(id));
        // The answer kept on its band before the card closes, so no tick between the two raises the card again.
        let now = now_ms();
        let fx = self.write(|st| choice_answered(st, &c, &answer, now));
        self.finish(id, "answered", &format!("answered: {answer}"));
        self.desk_done(fx);
        true
    }

    /// Card `id` dismissed in the window: when it's a CHOICE's, its band marked so it isn't raised again.
    pub(crate) fn desk_peer_choice_dismissed(&self, id: &str) {
        let thread = self.read(|st| st.items.iter().find(|i| i.id == id).and_then(|i| i.tool_input["desk_peer"]["thread"].as_str().map(str::to_string)));
        let Some(thread) = thread else { return };
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            if let Some(b) = st.desk.bands.iter_mut().rev().find(|b| b.kind == "peer" && b.thread == thread) {
                b.dismissed = true;
                fx.bands.push(b.clone());
            }
            fx
        });
        self.desk_done(fx);
    }
}

/// The CHOICEs you haven't answered whose card is gone (Cue restarted: an open card doesn't outlive it), while both
/// their items are still at work: to raise again.
fn lost_choices(st: &Store) -> Vec<Choice> {
    let carded = |thread: &str| st.items.iter().any(|i| i.desk && i.status == "pending" && i.tool_input["desk_peer"]["thread"].as_str() == Some(thread));
    st.desk
        .bands
        .iter()
        .filter(|b| b.kind == "peer" && choice_waits(st, b) && !carded(&b.thread))
        .map(|b| {
            let item = b.item.clone().unwrap_or_default();
            let question = format!("#{item} and #{} ask you: {}", b.to_item, b.answer);
            Choice { thread: b.thread.clone(), project: b.from.clone(), asker_sid: asker_to(st, b), item, to_item: b.to_item.clone(), question }
        })
        .collect()
}

/// What the asker is told when its question went to the lead with no answer: a header the window knows, so it isn't
/// drawn as raw text (ui/desk/lead.js DESK_ASK_BACK).
fn told_to_lead(st: &Store, b: &Band, why: &str) -> (String, String) {
    (asker_to(st, b), format!("[Question to #{} · went to the lead]\n{why}: your question went to the lead.", b.to_item))
}

/// The questions between sessions due as of `now`: threads whose item stopped or that went quiet closed, unanswered
/// ones to the lead, ones whose machine is back sent, and each one's clock kept to the time it has been with its
/// answerer.
fn timers(st: &mut Store, now: u64) -> Effects {
    let mut fx = Effects::default();
    let open: Vec<(String, u64)> = st.desk.bands.iter().filter(|b| b.kind == "peer" && OPEN.contains(&b.state.as_str())).map(|b| (b.thread.clone(), b.round)).collect();
    for (thread, round) in open {
        let Some(i) = st.desk.bands.iter().position(|b| b.kind == "peer" && b.thread == thread && b.round == round) else { continue };
        let b = st.desk.bands[i].clone();
        // Only a thread's latest round counts.
        if latest(st, b.item.as_deref().unwrap_or(""), &b.to_item) != Some(i) {
            continue;
        }
        // A parked item (paused, held) ends only a thread that's answered: a question it was handed still waits for
        // its answer (#1835: the lead paused the answerer's item to wait for the question, and the answer that came
        // was refused). Done or dropped ends it at once.
        let gone = |id: &&str| item_closed(st, id) || (b.state == "answered" && item_stopped(st, id));
        let stopped = [b.item.as_deref().unwrap_or(""), b.to_item.as_str()].into_iter().find(gone).map(str::to_string);
        match (stopped, b.state.as_str()) {
            (Some(id), _) => end(st, &thread, "done", &format!("#{id} stopped"), now, &mut fx),
            (None, "answered") if quiet_over(&b, now) => end(st, &thread, "done", "", now, &mut fx),
            (None, "answered") => {}
            (None, "machine_away") => machine_away_due(st, i, now, &mut fx),
            _ => with_answerer_due(st, i, now, &mut fx),
        }
    }
    fx
}

/// Round `i`, waiting on its answerer's machine: sent once it's back (or, handed over before it went, its clock started
/// again: nothing sent twice), or to the lead after thirty minutes away.
fn machine_away_due(st: &mut Store, i: usize, now: u64, fx: &mut Effects) {
    let b = st.desk.bands[i].clone();
    let to = st.desk.item(&b.to_item).and_then(|t| t.holder.as_ref()).map(|h| h.to().to_string());
    let away = to.as_deref().and_then(|s| away_since(st, s));
    match (to, away) {
        (Some(to), None) => {
            let m = &mut st.desk.bands[i];
            m.to_sid = to;
            if m.delivered == 0 {
                deliver(m, now, fx);
            } else {
                (m.state, m.delivered) = ("delivered".into(), now);
            }
            fx.bands.push(m.clone());
        }
        (_, since) if now.saturating_sub(b.at.max(since.unwrap_or(0))) >= AWAY_MS => {
            let why = format!("#{}'s machine stayed away 30 minutes", b.to_item);
            to_lead(st, &b.thread, &why, None, now, fx);
            fx.sends.push(kinded(told_to_lead(st, &b, &why), Kind::Answer));
        }
        _ => {}
    }
}

/// Round `i`, handed to its answerer: back to waiting if its machine went; "sending" while it's still on its way (to
/// the lead after thirty minutes so); its five minutes started once it reached it, and to the lead when they're up.
fn with_answerer_due(st: &mut Store, i: usize, now: u64, fx: &mut Effects) {
    let b = st.desk.bands[i].clone();
    let to = st.desk.item(&b.to_item).and_then(|t| t.holder.as_ref()).map(|h| h.to().to_string());
    let going = on_its_way(st, &b);
    let state = if to.as_deref().and_then(|s| away_since(st, s)).is_some() {
        "machine_away"
    } else if going && now.saturating_sub(b.at) >= AWAY_MS {
        let why = format!("#{} was busy 30 minutes and hadn't read it", b.to_item);
        to_lead(st, &b.thread, &why, None, now, fx);
        fx.sends.push(kinded(told_to_lead(st, &b, &why), Kind::Answer));
        return;
    } else if going {
        "sending"
    } else if b.state == "sending" {
        // It reached its answerer since the last tick: its five minutes start now.
        st.desk.bands[i].delivered = now;
        "delivered"
    } else {
        if now.saturating_sub(b.delivered) >= UNANSWERED_MS {
            let why = format!("#{} didn't answer in 5 minutes", b.to_item);
            to_lead(st, &b.thread, &why, None, now, fx);
            fx.sends.push(kinded(told_to_lead(st, &b, &why), Kind::Answer));
        }
        return;
    };
    let m = &mut st.desk.bands[i];
    if m.state != state {
        m.state = state.into();
        fx.bands.push(m.clone());
    }
}

/// Your `answer` to CHOICE `c`: kept on its band, noted on the Desk, and sent to whoever holds each of its two items.
fn choice_answered(st: &mut Store, c: &Choice, answer: &str, now: u64) -> Effects {
    let mut fx = Effects::default();
    if let Some(b) = st.desk.bands.iter_mut().rev().find(|b| b.kind == "peer" && b.thread == c.thread) {
        b.user_answer = answer.to_string();
        fx.bands.push(b.clone());
    }
    decide_call(st, &c.project, Some(c.item.clone()), "You", "", (&format!("You answered #{} and #{}'s choice: {answer}", c.item, c.to_item), &c.question, false), false, now, &mut fx);
    let words = format!("[Your answer · the choice #{} and #{} raised]\n{}\nThe user's answer: {answer}. Go by it.", c.item, c.to_item, c.question);
    let mut to: Vec<String> = [&c.item, &c.to_item].iter().filter_map(|i| st.desk.item(i)).filter_map(|i| i.holder.as_ref()).map(|h| h.to().to_string()).collect();
    if to.is_empty() {
        to.push(c.asker_sid.clone());
    }
    to.dedup();
    for sid in to {
        fx.sends.push(kinded((sid, words.clone()), Kind::Note));
    }
    fx
}
