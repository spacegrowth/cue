//! The sound when a session needs you (Settings → General, off till turned on): one sound of its own the moment a
//! session stops on a permission prompt or asks you something, wherever it runs (this Mac or another machine).
//!
//! Each draw (redraw.rs) looks at what waits on you now: the open cards (a permission, a question, a Desk lead's ASK,
//! a prompt in a terminal) and the turns that ended asking you something. Each is looked at once, whether or not it
//! rings, so a prompt never rings twice, nor later when you turn to another chat or switch the sound on.

use super::*;

/// What waits on you, looked at already: each by its key (`Wait::key`).
#[derive(Default)]
pub(crate) struct Heard(HashSet<String>);

/// How many keys are kept before the ones that no longer wait go.
const KEEP: usize = 1000;

struct Wait {
    key: String,
    /// The card's id: its own notification, if one follows, is posted without a sound.
    id: String,
    sid: String,
    /// A finished turn that asks: silent too for a session an add-on reads out to you (notify::is_quiet).
    turn: bool,
    rings: bool,
}

/// `st`'s cards as an earlier Cue left them: they rang then, if they were to.
pub(super) fn restored(st: &mut Store, waiting: Vec<Item>) {
    st.items = waiting;
    st.needs_heard.0 = st.items.iter().filter_map(|i| key(st, i)).collect();
}

/// What card `i` is told apart by: an ask by its id; a finished turn by when its reply came, as the same turn can end
/// twice with a new card each time. None while it isn't yours yet (its Desk lead has it first), or says nothing yet.
fn key(st: &Store, i: &Item) -> Option<String> {
    if i.status != "pending" || i.lead_has.is_some() {
        return None;
    }
    if i.kind != "waiting" {
        return Some(format!("ask:{}", i.id));
    }
    let sid = &i.origin.session_id;
    let replied = st.sessions.get(sid).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent")).map(|e| e.at_ms);
    (!i.message.trim().is_empty()).then(|| replied.map_or_else(|| format!("card:{}", i.id), |at| format!("turn:{sid}:{at}")))
}

/// The finished turn on card `i` ends asking you something: not one whose question goes to whoever runs it (a crew
/// member's lead, a session's driver), nor one you needn't hear of (put off for later, a message of yours on its way,
/// told by "Tell me" already).
fn turn_asks_you(st: &Store, i: &Item) -> bool {
    let sid = i.origin.session_id.as_str();
    let Some(s) = st.sessions.get(sid) else { return false };
    if crate::desk::hub::stall::stall::question_for_you(&i.message).is_none() {
        return false;
    }
    let anothers = !s.driven_by.is_empty() || st.sessions.all().iter().any(|l| l.team.iter().any(|t| t.session == sid));
    let hushed = st.sessions.is_later(sid) || st.sessions.held(sid).is_some() || s.told_ms > 0;
    !anothers && !hushed && desk_turn_is_yours(st, s)
}

/// On a Desk: a lead's reply to Cue's own notices goes to Activity, so only one that answers you counts; and while
/// you're Away the lead settles its sessions' questions. Its ASK is a card either way.
fn desk_turn_is_yours(st: &Store, s: &crate::sessions::Session) -> bool {
    let sid = s.origin.session_id.as_str();
    if st.desk.lead_of(sid).is_some() {
        return s.thread.iter().rev().find(|e| e.role == "agent").is_some_and(|e| e.answers != "cue");
    }
    // A pick of bare options held back from you until its holder explains it (#2149, desk/hub/turn/pick_explain.rs): quiet.
    let mine = |i: &&crate::desk::DeskItem| i.holder.as_ref().is_some_and(|h| h.is(sid));
    !st.desk.items.iter().filter(mine).any(|i| crate::desk::hub::turn::pick_explain::held_now(i) || (i.state == "working" && crate::desk::hub::away::away::away_in_force(st, &i.project)))
}

/// What waits on you that hasn't been looked at, now looked at. `prompts`: "Permission prompts" is on in Settings.
fn fresh(st: &mut Store, prompts: bool) -> Vec<Wait> {
    let new: Vec<Wait> = st.items.iter()
        .filter_map(|i| Some((i, key(st, i).filter(|k| !st.needs_heard.0.contains(k))?)))
        .map(|(i, key)| {
            let rings = match i.kind.as_str() {
                "waiting" => turn_asks_you(st, i),
                "permission" | "terminal" => prompts,
                _ => true,
            };
            Wait { key, id: i.id.clone(), sid: i.origin.session_id.clone(), turn: i.kind == "waiting", rings }
        })
        .collect();
    if new.is_empty() {
        return new;
    }
    st.needs_heard.0.extend(new.iter().map(|w| w.key.clone()));
    if st.needs_heard.0.len() > KEEP {
        let now: HashSet<String> = st.items.iter().filter_map(|i| key(st, i)).collect();
        st.needs_heard.0.retain(|k| now.contains(k));
    }
    new
}

impl Hub {
    /// After a change: the sound, once, when something new waits on you in a chat you aren't reading.
    pub(super) fn sound_needs_you(&self) {
        let prompts = crate::config::flag("/notify/decisions");
        let new = self.write(|st| fresh(st, prompts));
        self.ring(new.into_iter().filter(|w| w.rings && !(w.turn && crate::notify::is_quiet(&w.sid))).map(|w| (w.id, w.sid)).collect());
    }

    /// A loop's run stopped for you on a question or a decision (loops/loop_round.rs): it has no card of its own.
    pub(super) fn sound_loop_asks(&self, run_id: &str, sid: &str) {
        self.ring(vec![(format!("loop:{run_id}"), sid.to_string())]);
    }

    /// One sound for `asks` (card, session), if it's switched on, leaving out the sessions you're reading.
    fn ring(&self, asks: Vec<(String, String)>) {
        let ids: Vec<String> = asks.into_iter().filter(|(_, sid)| !crate::notify::is_read(sid)).map(|(id, _)| id).collect();
        if !ids.is_empty() && crate::config::flag("/notify/needs_sound") {
            self.ports.notes.needs_you(ids);
        }
    }
}
