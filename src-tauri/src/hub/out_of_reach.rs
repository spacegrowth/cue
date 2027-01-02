//! Machines Cue can't hear, and the sessions it still has to pick up there (#2122). Cue picks up what cue-host kept
//! running as it starts (hosted.rs `reattach_hosted`). One on a machine that didn't answer then was skipped for good: back
//! again, its DONE was never heard. Now those sessions are kept here and tried again on the tick, one try at a time per
//! machine and less and less often (`PACE_FIRST_MS` to `PACE_MOST_MS`), at once when the machine is heard from again. Each
//! is picked up once, and what it said meanwhile comes in order, as it would have as Cue started.
//!
//! What you wrote to one while the connection was down was held in the Cue that quit: it goes now, once (`hand_held`).
//!
//! Until then the machine counts as not answering (its items say so), and a session whose turn the restart cut isn't
//! taken for one that stopped: nobody knows yet.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// How long after a try the next one comes: this, doubled each time, up to `PACE_MOST_MS`.
const PACE_FIRST_MS: u64 = 15_000;
const PACE_MOST_MS: u64 = 5 * 60_000;

/// By machine, the hosted sessions there not picked up yet.
#[derive(Default)]
pub(crate) struct OutOfReach(BTreeMap<String, Left>);

#[derive(Default)]
struct Left {
    sids: BTreeSet<String>,
    /// Since when it hasn't answered (ms); 0 while that isn't known (its first try is under way).
    since: u64,
    /// It answered the try under way: its sessions are being picked up now.
    answers: bool,
    trying: bool,
    tries: u32,
    /// When it's tried again, by the forward-only clock.
    next_ms: u64,
}

impl OutOfReach {
    /// Sessions `sids` on `machine` are about to be picked up for the first time.
    fn expect(&mut self, machine: &str, sids: BTreeSet<String>) {
        self.0.insert(machine.to_string(), Left { sids, trying: true, ..Left::default() });
    }

    /// Session `sid` on `machine` is picked up, or has nothing to pick up.
    fn got(&mut self, machine: &str, sid: &str) {
        if let Some(l) = self.0.get_mut(machine) {
            l.sids.remove(sid);
        }
    }

    /// Session `sid` on `machine`, picked up as something was sent to it: the others there are tried on the next tick.
    pub(super) fn picked_up(&mut self, machine: &str, sid: &str) {
        self.got(machine, sid);
        self.heard_from(machine);
    }

    /// The try on `machine` is over: done with it when nothing is left, else when it's tried next.
    fn tried(&mut self, machine: &str, now: u64, mono: u64) {
        let Some(l) = self.0.get_mut(machine) else { return };
        if l.sids.is_empty() {
            self.0.remove(machine);
            return;
        }
        (l.trying, l.answers) = (false, false);
        l.since = if l.since == 0 { now } else { l.since };
        l.next_ms = mono + (PACE_FIRST_MS << l.tries.min(10)).min(PACE_MOST_MS);
        l.tries += 1;
    }

    /// The machines whose time has come, each now being tried.
    fn due(&mut self, mono: u64) -> Vec<String> {
        let due = self.0.iter_mut().filter(|(_, l)| !l.trying && l.next_ms <= mono);
        due.map(|(m, l)| { l.trying = true; m.clone() }).collect()
    }

    /// `machine` was heard from: tried on the next tick.
    pub(super) fn heard_from(&mut self, machine: &str) {
        if let Some(l) = self.0.get_mut(machine) {
            l.next_ms = 0;
        }
    }

    /// This Mac's network changed, or it woke: each is tried on the next tick, and from the shortest pause again.
    pub(super) fn try_again(&mut self) {
        for l in self.0.values_mut() {
            (l.next_ms, l.tries) = (0, 0);
        }
    }

    fn since(&self, machine: &str) -> Option<u64> {
        self.0.get(machine).filter(|l| !l.answers && l.since > 0).map(|l| l.since)
    }

    /// Whether session `sid` on `machine` is still to be picked up.
    fn left(&self, machine: &str, sid: &str) -> bool {
        self.0.get(machine).is_some_and(|l| l.sids.contains(sid))
    }
}

/// Since when (ms) Cue hasn't reached `machine`, or its sessions there: None while it answers.
pub(crate) fn machine_quiet_since(st: &Store, machine: &str) -> Option<u64> {
    let swept = st.unreachable.contains(machine).then(|| st.unreachable_since.get(machine).copied().unwrap_or(0)).filter(|s| *s > 0);
    swept.or_else(|| st.out_of_reach.since(machine))
}

/// Since when (ms) `machine` has answered without being able to run Cue's check (#1358): None while it can.
pub(crate) fn machine_busy_since(st: &Store, machine: &str) -> Option<u64> {
    st.busy_since.get(machine).copied().filter(|s| *s > 0)
}

/// Whether Cue can't say how `s` stands: it's on a machine out of reach, or not picked up there yet. Never closed as idle
/// meanwhile, what it said since unheard.
pub(super) fn cant_hear(st: &Store, o: &Origin) -> bool {
    !o.machine.is_empty() && (st.unreachable.contains(&o.machine) || st.out_of_reach.left(&o.machine, &o.session_id))
}

/// Whether a restart of Cue cut session `s`'s turn here, and Cue hasn't picked it up since: it may be at work, or done.
/// It isn't known to have stopped.
pub(crate) fn not_heard_since_restart(st: &Store, s: &crate::sessions::Session) -> bool {
    s.cut_by_restart && s.state == "stopped" && st.out_of_reach.left(&s.origin.machine, &s.origin.session_id)
}

/// The window's sessions (`shown`), each not heard from since a restart cut it (its machine away) shown as it was, as
/// its item says, with Cue unable to hear it over the connection, never as stopped (#2174, fault 7). The store keeps
/// it as cut: picked up once its machine answers, it's back as it was, or stopped if it ended meanwhile.
pub(super) fn shown_as_it_was(st: &Store, shown: &mut [crate::sessions::Session], now: u64) {
    for s in shown.iter_mut().filter(|s| !s.cut_from.is_empty() && not_heard_since_restart(st, s)) {
        s.state = std::mem::take(&mut s.cut_from);
        s.cut_by_restart = false;
        s.unheard = "connection".into();
        s.unheard_ms = machine_quiet_since(st, &s.origin.machine).unwrap_or(now);
    }
}

/// Whether session `sid` is on a machine that hasn't answered since Cue started: nothing of Cue's own is sent to it yet.
pub(crate) fn not_picked_up(st: &Store, sid: &str) -> bool {
    st.sessions.origin(sid).is_some_and(|o| st.out_of_reach.left(&o.machine, sid))
}

/// `machine` marked as not answering since `since` (ms), as the sweep marks it (a test's).
#[cfg(test)]
pub(crate) fn machine_quiet_from(st: &mut Store, machine: &str, since: u64) {
    st.unreachable.insert(machine.to_string());
    st.unreachable_since.insert(machine.to_string(), since);
}

/// `machine` answering again, as the sweep marks it (a test's).
#[cfg(test)]
pub(crate) fn machine_back(st: &mut Store, machine: &str) {
    st.unreachable.remove(machine);
    st.unreachable_since.remove(machine);
}

/// One try at a machine's sessions: over when this goes, however it went (a panic in it must not end the tries).
struct Try<'a>(&'a Hub, String);

impl Drop for Try<'_> {
    fn drop(&mut self) {
        self.0.write(|st| st.out_of_reach.tried(&self.1, now_ms(), crate::clock::now_mono_ms()));
    }
}

impl Hub {
    /// As Cue starts: each of `hosted`, the sessions an earlier Cue left under cue-host, picked up, in that order. On a
    /// machine that doesn't answer the rest there aren't tried now: waiting it out once for each would hold up the
    /// start. The ids of those that may still run (a machine's not heard from among them).
    pub(super) fn pick_up_all(&self, hosted: Vec<Origin>) -> Vec<String> {
        let mut on: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for o in hosted.iter().filter(|o| !o.machine.is_empty()) {
            on.entry(o.machine.clone()).or_default().insert(o.session_id.clone());
        }
        let _tries: Vec<Try> = on.into_iter().map(|(m, sids)| {
            self.write(|st| st.out_of_reach.expect(&m, sids));
            Try(self, m)
        }).collect();
        let config = crate::config::load();
        let (mut may_run, mut down) = (vec![], BTreeSet::new());
        for o in hosted {
            // However this one goes, what waits on it goes after (picking_up.rs).
            let _picked = super::picking_up::Picked(&self.picking_up, &o.session_id);
            let runs = match down.contains(&o.machine) {
                // This Mac's host isn't tried again as a machine's is: what was held for each of its sessions is seen to.
                true if o.machine.is_empty() => {
                    self.hand_held(&o);
                    true
                }
                true => true,
                false => self.pick_up_there(&o, &config).unwrap_or_else(|e| {
                    eprintln!("cue: {e}: its sessions are picked up once it answers");
                    down.insert(o.machine.clone());
                    true
                }),
            };
            if !down.contains(&o.machine) {
                self.write(|st| st.out_of_reach.got(&o.machine, &o.session_id));
            }
            if runs {
                may_run.push(o.session_id.clone());
            }
        }
        may_run
    }

    /// `pick_up_hosted`, then what you wrote to it that was held for its machine.
    fn pick_up_there(&self, o: &Origin, config: &Value) -> Result<bool, String> {
        // On this Mac too (#2177): its host's connection can drop as well, and what was held for it went with Cue. This
        // Mac's host not answering isn't tried again as a machine's is: what was held says it didn't go, with Send again.
        let runs = self.pick_up_hosted(o, config).inspect_err(|_| if o.machine.is_empty() { self.hand_held(o) })?;
        self.hand_held(o);
        Ok(runs)
    }

    /// Your messages to session `o` held for the connection when Cue quit, handed over in order, each under the id it had:
    /// its host skips one it got after all. One with no id, or with its agent stopped meanwhile, says it didn't go, with
    /// Send again.
    fn hand_held(&self, o: &Origin) {
        let sid = o.session_id.as_str();
        let waits = || self.unread_of(sid).into_iter().filter(|e| e.step == "connection").collect::<Vec<Exchange>>();
        if waits().is_empty() {
            return;
        }
        let gate = self.typing_gate(sid);
        let Ok(_typing) = super::send::wait_turn(&gate, true) else { return };
        let runs = self.ports.hosted.running(sid);
        // Looked at again under its gate: a message sent to it meanwhile took them along (wake_waits.rs).
        for e in waits() {
            // Handed to nobody yet: its session is started for it.
            if !runs && super::wake_waits::never_handed(&e) {
                self.waits_to_be_started(sid);
                continue;
            }
            let sent = if !runs {
                Err("its agent had stopped; send it again to start it".to_string())
            } else if e.msg_id.is_empty() && !super::wake_waits::never_handed(&e) {
                Err("Cue restarted before it could go".to_string())
            } else {
                let saved: Vec<crate::uploads::Saved> = e.images.iter().map(|p| crate::uploads::Saved { path: p.clone(), mime: crate::uploads::upload_mime(p).into() }).collect();
                crate::uploads::on_machine(&o.machine, &saved, &|_, _| {}).and_then(|there| self.hand_hosted(o, &crate::uploads::with_paths(&e.text, &there), &saved, Some(e.msg_id.as_str()).filter(|id| !id.is_empty())))
            };
            self.write(|st| match sent {
                Ok(()) => drop(st.sessions.step_to(sid, &e.text, "received", "received: its machine is back, and its host has it")),
                Err(why) => st.sessions.mark_unsent(sid, &e.text, &why),
            });
        }
        self.changed();
    }

    /// The machines still to be heard from: what their hosts run isn't left over.
    pub(super) fn machines_left(&self) -> Vec<String> {
        self.read(|st| st.out_of_reach.0.keys().cloned().collect())
    }

    /// Each second: the machines whose next try is due tried, each on a thread of its own.
    pub(crate) fn out_of_reach_tick(&self) {
        self.wake_waits_tick();
        let mono = crate::clock::now_mono_ms();
        if self.read(|st| st.out_of_reach.0.is_empty()) {
            return;
        }
        for m in self.write(|st| st.out_of_reach.due(mono)) {
            self.later(0, move |h| h.pick_up_on(&m));
        }
    }

    /// The sessions left on `machine` picked up, if it answers now; those it drops away from again stay for the next try.
    fn pick_up_on(&self, machine: &str) {
        let done = {
            let _try = Try(self, machine.to_string());
            self.pick_up_left(machine)
        };
        if done {
            eprintln!("cue: {machine} answers again: its sessions are picked up");
            self.ports.hosted.settled(&self.machines_left());
        }
        self.changed();
    }

    /// `pick_up_on`'s try: whether nothing is left there.
    fn pick_up_left(&self, machine: &str) -> bool {
        // Taken out of Cue meanwhile: its sessions there are nobody's to pick up.
        if crate::machines::get(machine).is_none() {
            self.write(|st| st.out_of_reach.0.remove(machine));
            return false;
        }
        if self.ports.hosted.reach(machine).is_err() {
            return false;
        }
        let mut left: Vec<Origin> = self.write(|st| {
            let Some(l) = st.out_of_reach.0.get_mut(machine) else { return vec![] };
            l.answers = true;
            // Closed since, or moved to another machine: not one of its any more.
            l.sids.retain(|sid| st.sessions.origin(sid).is_some_and(|o| o.hosted && o.machine == machine));
            l.sids.iter().filter_map(|sid| st.sessions.origin(sid)).collect()
        });
        left.sort_by_key(|o| self.read(|st| st.desk.lead_of(&o.session_id).is_none()));
        let config = crate::config::load();
        for o in left {
            if self.pick_up_there(&o, &config).is_err() {
                return false;
            }
            self.write(|st| st.out_of_reach.got(machine, &o.session_id));
        }
        true
    }
}
