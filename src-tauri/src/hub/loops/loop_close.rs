//! Close a loop (#1508), as a Desk is closed: a run of it under way stops first, then it's marked closed. A closed
//! loop runs no more (its schedule skips it, Start refuses it) and the window lists it under Closed, still there to
//! open and look through; nothing of it is deleted. Open again clears the mark.

use crate::hub::*;
use crate::db;

impl Hub {
    /// Loop `id` closed, a run of it under way stopped first. What it did, in words.
    pub(crate) fn loop_close(&self, id: &str) -> Result<String, String> {
        let l = db::loops().into_iter().find(|l| l.id == id).ok_or("that loop is gone")?;
        if l.more.closed_ms > 0 {
            return Ok("It's closed".into());
        }
        let live: Vec<String> = db::runs().into_iter().filter(|r| r.loop_id == id && r.live()).map(|r| r.id).collect();
        for run in &live {
            self.loop_act(run, "stop", "")?;
        }
        self.loop_closed_set(l, now_ms())?;
        Ok(if live.is_empty() { "Closed it".into() } else { "Stopped it and closed it".into() })
    }

    /// Closed loop `id` open again: it runs on its schedule (if it has one) and Start starts it.
    pub(crate) fn loop_reopen(&self, id: &str) -> Result<String, String> {
        let l = db::loops().into_iter().find(|l| l.id == id).ok_or("that loop is gone")?;
        if l.more.closed_ms == 0 {
            return Ok("It's open".into());
        }
        self.loop_closed_set(l, 0)?;
        Ok("Opened it again".into())
    }

    /// The closed mark saved as is (no edit checks: only the mark changes), and the window told.
    fn loop_closed_set(&self, mut l: db::Loop, at: u64) -> Result<(), String> {
        l.more.closed_ms = at;
        db::save_loop(&l).ok_or("Couldn't save it")?;
        self.loop_notes_changed();
        self.loops_changed();
        Ok(())
    }
}
