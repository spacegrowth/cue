//! Landing with no connection (#2126). What needs the network (reading the remote's line, pushing a branch, opening or
//! reading a pull request, pushing main) fails for want of it, not for anything the work or you must settle. So it's
//! never a stop, and nobody is told: the item waits where it is, saying so (`WAITS`), and goes on by itself.
//!
//! A push of main (or a Desk's own branch) is the one step an item doesn't wait on: the item goes on to check, and the
//! push waits here, saved, tried each minute and at once when this Mac's network changes. One you were asked about goes
//! only while the line still holds just what you said yes to: more landed since, you're asked again.

use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::trees::Landed;
use crate::desk::hub::prelude::*;
use crate::reach::no_connection;

/// What a step that waits for the connection says.
pub(crate) const WAITS: &str = "No connection: it goes on by itself once it's back";
/// What a push that waits for it says.
pub(crate) const PUSH_WAITS: &str = "Not pushed yet: no connection. Cue pushes it by itself once it's back";

/// How often a push that waits is tried.
const TRY_EVERY_MS: u64 = 60_000;

/// A push waiting for the connection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PushWait {
    pub desk: String,
    pub top: String,
    /// "" for the main line.
    pub branch: String,
    /// The item it's for, "" for none.
    pub item: String,
    /// The commit you said yes to, "" when you weren't asked.
    pub tip: String,
}

/// When something that waits was last tried, and how often the network had changed by then.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tried {
    at: u64,
    changes: u64,
}

impl Tried {
    pub(crate) fn now() -> Tried {
        Tried { at: now_ms(), changes: crate::reach::changes() }
    }

    /// Whether it's tried again now: a minute on, or this Mac's network changed since.
    pub(crate) fn again(&self) -> bool {
        now_ms().saturating_sub(self.at) >= TRY_EVERY_MS || self.changes != crate::reach::changes()
    }
}

/// Whether item `it` is left in the landing line for now: it waits for the connection, and was tried a moment ago.
pub(crate) fn rests(st: &Store, it: &crate::desk::DeskItem) -> bool {
    it.finish.as_ref().is_some_and(|f| f.wait == WAITS) && st.desk.run.line_tried.get(&it.id).is_some_and(|t| !t.again())
}

/// `why`, or that it only waits for the connection when that's all it is.
pub(crate) fn or_waits(why: &str) -> &str {
    if no_connection(why) { WAITS } else { why }
}

impl Hub {
    /// Item `id` waits in the landing line on `why` (said on it; nobody asked).
    pub(super) fn land_wait(&self, id: &str, why: &str) -> Landed {
        let (why, lock, lock_at) = self.lock_said(id, or_waits(why));
        let same = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.step == "line" && f.wait == why && f.lock == lock));
        if !same {
            self.finish_fin(id, |f| (f.step, f.wait, f.lock, f.lock_at) = ("line".into(), why.clone(), lock, lock_at));
        }
        self.write(|st| {
            st.desk.run.line_tried.remove(id);
            if why == WAITS {
                st.desk.run.line_tried.insert(id.to_string(), Tried::now());
            }
        });
        Landed::Wait
    }

    /// Desk `desk`'s line in `top` pushed (`branch`, "" for main) for `item` ("" for none): what came of it. With no
    /// connection it waits for it and says so. `asked`: you said yes to it as it is now.
    pub(crate) fn push_or_wait(&self, desk: &str, top: &str, branch: &str, item: &str, asked: bool) -> Result<String, String> {
        let tip = if asked { tip_of(top, branch) } else { String::new() };
        let w = PushWait { desk: desk.into(), top: top.into(), branch: branch.into(), item: item.into(), tip };
        self.push_it(&w).map_err(|e| {
            if !no_connection(&e) {
                return e;
            }
            eprintln!("cue: desk: {desk}: no connection to push with, it waits: {e}");
            crate::db::put_push_wait(&w);
            self.write(|st| st.desk.run.push_tried = Tried::now());
            PUSH_WAITS.to_string()
        })
    }

    fn push_it(&self, w: &PushWait) -> Result<String, String> {
        if w.branch.is_empty() { self.desk_push_main(&w.desk, &w.top) } else { self.desk_push_branch(&w.desk, &w.top, &w.branch) }
    }

    /// The pushes that wait, tried again when it's time (the finishing tick's).
    pub(crate) fn push_waits_tick(&self) {
        let due = self.write(|st| {
            let due = st.desk.run.push_tried.again();
            if due {
                st.desk.run.push_tried = Tried::now();
            }
            due
        });
        if !due {
            return;
        }
        for w in crate::db::push_waits() {
            // Its Desk pushes nothing any more: nothing goes.
            if crate::desk::hub::answer::desk_lands(&w.desk, &w.top).push == "never" {
                crate::db::drop_push_wait(&w);
                continue;
            }
            if !w.tip.is_empty() && tip_of(&w.top, &w.branch) != w.tip {
                crate::db::drop_push_wait(&w);
                self.desk_push_offer(&w.desk, &w.top);
                continue;
            }
            let pushed = self.push_it(&w);
            if pushed.as_ref().is_err_and(|e| no_connection(e)) {
                return;   // none of the others would get through either
            }
            crate::db::drop_push_wait(&w);
            if w.item.is_empty() || !w.tip.is_empty() {
                self.desk_push_note(&w.desk, Some(w.item.clone()).filter(|i| !i.is_empty()), pushed.clone().unwrap_or_else(|e| e));
            }
            if !w.item.is_empty() {
                self.push_record(&w.item, pushed);
            }
        }
    }
}

/// The commit `branch` of `top` is at ("" for the line it's on).
fn tip_of(top: &str, branch: &str) -> String {
    let on = if branch.is_empty() { "HEAD".to_string() } else { format!("refs/heads/{branch}") };
    git("", top, &[], &["rev-parse", "-q", "--verify", &on]).map(|s| s.trim().to_string()).unwrap_or_default()
}
