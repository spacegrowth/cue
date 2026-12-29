//! A hosted turn's end carried out once, whatever brings it again (#2073). An older build of Cue, opened by mistake for a
//! few seconds, moved back the place kept of what Cue had read; the Cue opened after it read a Desk lead's whole run
//! again and carried out its old lines: notes sent again, crew started again, a pile of refusals. The place is now
//! kept where an older build can't move it (hosted/remote.rs `Cursor`). Behind that, here: each turn's end is known by
//! its host's record, and one carried out does nothing when it's read again. One cut off partway by a quit isn't
//! noted, so it's read again: the lines it had carried out are known by their turn (desk/hub/turn/once.rs).

use super::*;
use crate::desk::hub::turn::once;
use crate::hosted::HostedEvent;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How long quitting waits for a turn's lines being carried out, and their messages on their way.
const QUIT_WAITS_MS: u64 = 2000;

/// What a turn's lines set off that's under way: quitting waits for it (`carried_before_quit`).
#[derive(Clone, Default)]
pub(super) struct Carrying(Arc<AtomicUsize>);

impl Carrying {
    fn start(&self) -> UnderWay {
        self.0.fetch_add(1, Ordering::SeqCst);
        UnderWay(self.0.clone())
    }
}

/// One thing under way, until it's dropped.
struct UnderWay(Arc<AtomicUsize>);

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Hub {
    /// Whether `e` ends here: the name of the turn's end that comes next, kept for it; or an end carried out already,
    /// read again: nothing it said is done or shown a second time, and the session is back at its prompt.
    pub(super) fn turn_end_known(&self, origin: &Origin, e: &HostedEvent) -> bool {
        let sid = &origin.session_id;
        match e {
            HostedEvent::Ending { record } => {
                self.write(|st| st.hosted_ending.insert(sid.clone(), record.clone()));
                true
            }
            HostedEvent::TurnEnded { .. } => {
                let Some(record) = self.read(|st| st.hosted_ending.get(sid).cloned()) else { return false };
                if !crate::db::turn_end_done(&record) {
                    return false;
                }
                eprintln!("cue: hosted session {sid}: a turn's end carried out before came again ({record}): nothing done");
                self.write(|st| {
                    st.hosted_ending.remove(sid);
                    st.hosted_over.insert(sid.clone());
                    // How that old turn went is no news of the next one.
                    st.hosted_api_error.remove(sid);
                    st.hosted_stopped.remove(sid);
                    st.hosted_said.remove(sid);
                    if st.sessions.state(sid).as_deref() == Some("working") {
                        st.sessions.mark(origin, "waiting", None);
                    }
                });
                self.changed();
                true
            }
            _ => false,
        }
    }

    /// `end` run, the turn's end session `sid` just reported carried out by it, then noted as done.
    pub(super) fn turn_end_once(&self, sid: &str, end: impl FnOnce()) {
        let _under_way = self.carrying.start();
        end();
        if let Some(record) = self.write(|st| st.hosted_ending.remove(sid)) {
            crate::db::put_turn_end(&record, sid);
        }
    }

    /// A message a turn's line sends, off this thread (`later`): quitting waits for it.
    pub(crate) fn later_carried(&self, job: impl FnOnce(&Arc<Hub>) + Send + 'static) {
        let under_way = self.carrying.start();
        self.later(0, move |h| {
            let _under_way = under_way;
            job(h)
        });
    }

    /// Cue quits: the lines being carried out now, and their messages, go first, for a moment at most.
    pub(crate) fn carried_before_quit(&self) {
        let until = crate::clock::now_mono_ms() + QUIT_WAITS_MS;
        while self.carrying.0.load(Ordering::SeqCst) > 0 && crate::clock::now_mono_ms() < until {
            crate::clock::sleep_ms(10);
        }
    }

    /// What names the turn session `sid` is in: the prompt that began it, as its log here has it. "" when the log doesn't
    /// say (not Claude Code's, none here, or its prompt is further back than Cue reads).
    pub(crate) fn turn_key(&self, sid: &str) -> String {
        let Some(origin) = self.session_origin(sid).filter(|o| o.harness == "claude") else { return String::new() };
        let Some(log) = super::send::log_here(&origin) else { return String::new() };
        let entries = crate::hook::read_tail(log);
        let Some(prompt) = crate::hook::turn_start(&entries).checked_sub(1).and_then(|i| entries.get(i)) else { return String::new() };
        ["uuid", "timestamp"].iter().find_map(|k| prompt[*k].as_str()).unwrap_or_default().to_string()
    }

    /// Those of `lines` (each named by `id`, read as `what`) session `sid`'s turn hasn't had carried out, kept as carried
    /// out before any of them is.
    pub(super) fn fresh_lines<T>(&self, sid: &str, what: &str, lines: Vec<T>, id: impl Fn(&T) -> String) -> Vec<T> {
        let key = self.turn_key(sid);
        if lines.is_empty() || key.is_empty() {
            return lines;
        }
        let fresh = self.write(|st| {
            once::turn_at(st, sid, &key);
            once::fresh(st, sid, what, lines, id)
        });
        self.turns_said_save(sid);
        fresh
    }

    /// What session `sid`'s last turns had carried out, saved.
    pub(crate) fn turns_said_save(&self, sid: &str) {
        if let Some(turns) = self.read(|st| st.desk.run.turn_sent.get(sid).cloned()) {
            crate::db::put_turns_said(sid, &turns);
        }
    }
}
