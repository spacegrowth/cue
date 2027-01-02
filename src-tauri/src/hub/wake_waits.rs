//! A message to a session Cue can't tell runs (#2203). Cue picks up what cue-host kept running as it starts; until it
//! has, or with the connection dropping just then, a session at work looks like a resting one, and a message to it has
//! Cue try to start it. Its host then says it's already running, or can't be asked at all. That isn't the session failing
//! to wake (`hosted::may_still_run`): the message waits for the connection, in its chat and saved with it, and is tried
//! again from the tick until the session is found running or started for it. It goes once, those before it first. Only a
//! start that really failed is said so (`no_wake`), which its Desk item's lead hears.

use super::*;
use crate::uploads::{on_machine, upload_mime, with_paths, Saved};

/// How long after a try the next one comes: this, doubled each time, up to `AGAIN_MOST_MS`.
const AGAIN_FIRST_MS: u64 = 5_000;
const AGAIN_MOST_MS: u64 = 60_000;

/// What the record of a message waiting here says. Its last step (`never_handed`): it has been handed to nobody.
const WAITS: &str = "waiting for the connection: Cue can't tell yet whether its session is running, so this goes once it can";

/// By session with a message waiting: when it's tried next (by the forward-only clock), and how often it was.
#[derive(Default)]
pub(crate) struct WakeWaits(HashMap<String, (u64, u32)>);

impl WakeWaits {
    fn wait(&mut self, sid: &str, mono: u64) {
        self.0.entry(sid.to_string()).or_insert((mono + AGAIN_FIRST_MS, 1));
    }

    fn due(&mut self, mono: u64, held_up: impl Fn(&str) -> bool) -> Vec<String> {
        let due = self.0.iter_mut().filter(|(sid, (next, _))| *next <= mono && !held_up(sid));
        due.map(|(sid, (next, tries))| {
            *next = mono + (AGAIN_FIRST_MS << (*tries).min(10)).min(AGAIN_MOST_MS);
            *tries += 1;
            sid.clone()
        }).collect()
    }
}

/// Whether message `e`, on its way, was never handed to anything: no host can have it, so it's safe to start its session
/// with it, or to drop it.
pub(super) fn never_handed(e: &Exchange) -> bool {
    e.pending && e.step == "connection" && e.delivery.last().is_some_and(|d| d.what == WAITS) && !e.delivery.iter().any(was_handed)
}

fn was_handed(d: &Delivery) -> bool {
    ["received", "delivered", "waiting for the connection: it goes once"].iter().any(|w| d.what.starts_with(w))
}

impl Hub {
    /// Session `sid` wasn't started for what's on its way to it (`why`). When that leaves open whether it runs, its
    /// messages wait here (true); else each says it didn't wake, and its item's lead hears it (feed.rs `holder_gone`),
    /// off this send's typing gate.
    pub(super) fn not_woken(&self, sid: &str, why: &str) -> bool {
        let waits = crate::hosted::may_still_run(why);
        self.write(|st| {
            if waits {
                st.sessions.step_all(sid, "connection", WAITS);
                st.wake_waits.wait(sid, crate::clock::now_mono_ms());
            } else {
                st.wake_waits.0.remove(sid);
                st.sessions.no_wake_pending(sid, &format!("it didn't wake: {why}"));
            }
            st.sessions.set_queued(sid, None);
        });
        if waits {
            eprintln!("cue: {sid} may be running ({why}): what's for it waits, and goes once Cue can tell");
            crate::send_timing::step(sid, "connection");
        } else {
            crate::send_timing::ended(sid, &format!("didn't wake: {why}"));
            self.later(0, |h| h.desk_feed_watch());
        }
        self.changed();
        waits
    }

    /// Session `o`, left by an earlier Cue on a machine that didn't answer as this one started, picked up now that
    /// something is for it: whether it runs. False too for any other session: it was picked up, or had nothing to. What
    /// waited in the earlier Cue for it goes first (`hand_waiting`).
    pub(super) fn picked_up_now(&self, o: &Origin) -> Result<bool, String> {
        let sid = o.session_id.as_str();
        if !self.read(|st| out_of_reach::not_picked_up(st, sid)) {
            return Ok(false);
        }
        let runs = self.pick_up_hosted(o, &crate::config::load())?;
        self.write(|st| {
            st.out_of_reach.picked_up(&o.machine, sid);
            if st.sessions.thread(sid).iter().any(|e| e.pending && e.step == "connection") {
                st.wake_waits.wait(sid, crate::clock::now_mono_ms());
            }
        });
        self.changed();
        // Or by the tick's own try, at the same moment.
        Ok(runs || self.hosted_for(sid).running(sid))
    }

    /// Session `o`, which Cue went to start, as its host has it: running there all along, mid-turn (it couldn't be asked as
    /// Cue started), it's at work again, as it was. One just started has no turn yet.
    pub(super) fn found_at_work(&self, o: &Origin, started: &crate::hosted::Started) {
        if started.in_turn {
            self.picked_up_running(o, started.pid, true);
        }
    }

    /// Each second: the sessions with a message waiting whose time has come tried again, each on a thread of its own. One
    /// still to be picked up isn't: what's for it goes as it is (out_of_reach.rs).
    pub(super) fn wake_waits_tick(&self) {
        if self.read(|st| st.wake_waits.0.is_empty()) {
            return;
        }
        let mono = crate::clock::now_mono_ms();
        let due = self.write(|st| {
            let left: Vec<String> = st.wake_waits.0.keys().filter(|sid| out_of_reach::not_picked_up(st, sid)).cloned().collect();
            st.wake_waits.due(mono, |sid| left.iter().any(|l| l == sid))
        });
        for sid in due {
            self.later(0, move |h| h.wake_again(&sid));
        }
    }

    /// What waits for session `sid` tried again: it's found running, started for it, still not known, or won't start.
    fn wake_again(&self, sid: &str) {
        let gate = self.typing_gate(sid);
        // Something is being sent to it: that takes these along.
        let Some(_typing) = super::send::turn_if_free(&gate) else { return };
        let origin = self.hosted_origin(sid).filter(|_| self.unread_of(sid).iter().any(|e| e.step == "connection"));
        let Some(origin) = origin else {
            self.write(|st| st.wake_waits.0.remove(sid));
            return;
        };
        match self.wake_hosted(&origin) {
            Ok(woke) => {
                self.hand_waiting(&origin, woke);
                self.notices_after(sid);
                self.look_for_not_reading(sid);
            }
            Err(e) => drop(self.not_woken(sid, &e)),
        }
    }

    /// Session `o` runs now (`woke`: started for this): what waited here for it handed over, oldest first, each once.
    /// Under its typing gate (the caller holds it).
    pub(super) fn hand_waiting(&self, o: &Origin, woke: Option<i32>) {
        let sid = o.session_id.as_str();
        if self.write(|st| st.wake_waits.0.remove(sid)).is_none() {
            return;
        }
        for e in self.unread_of(sid).into_iter().filter(|e| e.step == "connection") {
            self.hand_one_waiting(o, &e, woke);
        }
        if let (Some(pid), true) = (woke, self.read(|st| st.sessions.has_unread(sid))) {
            self.write(|st| st.hosted_waking.insert(sid.to_string(), pid));
        }
        self.changed();
    }

    /// Message `e`, which waited, handed to session `o` under the id it had: a host that got it after all skips it. One
    /// with no id that may have got there isn't sent twice: it says so, with Send again.
    fn hand_one_waiting(&self, o: &Origin, e: &Exchange, woke: Option<i32>) {
        let sid = o.session_id.as_str();
        // Cancelled meanwhile: gone. From here on Cancel asks its session for it.
        if !self.write(|st| st.sessions.goes_now(sid, e)) {
            return;
        }
        let sent = if e.msg_id.is_empty() && !never_handed(e) {
            Err("the connection dropped before Cue knew whether it got there".to_string())
        } else {
            let saved: Vec<Saved> = e.images.iter().map(|p| Saved { path: p.clone(), mime: upload_mime(p).into() }).collect();
            let id = Some(e.msg_id.as_str()).filter(|id| !id.is_empty());
            on_machine(&o.machine, &saved, &|_, _| {}).and_then(|there| self.hand_hosted(o, &with_paths(&e.text, &there), &saved, id))
        };
        match sent {
            Ok(()) => {
                let (step, what) = self.handed_step(sid, woke);
                self.write(|st| st.sessions.step_to(sid, &e.text, step, what));
                crate::send_timing::step_of(sid, "handed", &e.text);
                crate::send_timing::step_of(sid, step, &e.text);
            }
            Err(why) => {
                self.write(|st| st.sessions.mark_unsent(sid, &e.text, &why));
                crate::send_timing::ended_one(sid, &e.text, &format!("not sent: {why}"));
            }
        }
    }

    /// Your message `e` to session `sid`, cancelled while it waits here: out of the chat, handed to nobody. False when it
    /// isn't waiting here (any more).
    pub(super) fn cancel_waiting(&self, sid: &str, e: &Exchange) -> bool {
        let waits = |st: &Store| st.sessions.thread(sid).iter().any(|x| x.at_ms == e.at_ms && x.text == e.text && never_handed(x));
        let gone = self.write(|st| waits(st) && st.sessions.cancel_pending(sid, e));
        if gone {
            crate::send_timing::ended_one(sid, &e.text, "you cancelled it");
            self.changed();
        }
        gone
    }

    /// What an earlier Cue left waiting for session `sid`, which turned out to be at rest: it's started for it, as it
    /// would have been then.
    pub(super) fn waits_to_be_started(&self, sid: &str) {
        self.write(|st| st.wake_waits.wait(sid, crate::clock::now_mono_ms()));
    }
}
