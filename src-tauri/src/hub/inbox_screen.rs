//! A message in your Inbox that waits on this Mac's locked screen goes by itself once it's unlocked (#2007). Not at
//! once: you unlock it to read it, and it may ask you to leave it unlocked, so it goes after the screen has been open
//! a while.

use super::*;

/// The screen a message about this Mac's waits on (`InboxMsg::about`).
const HERE: &str = "screen:here";
/// How long the screen is open before its message goes.
pub(crate) const OPEN_MS: u64 = 10 * 60 * 1000;

impl Hub {
    /// Looked at each minute (startup/tickers.rs): this Mac's screen asked after only while a message waits on it.
    pub(crate) fn inbox_screen_tick(&self) {
        if !crate::db::open_msgs().iter().any(|m| m.about == HERE) {
            self.write(|st| st.desk.run.screen_open = 0);
            return;
        }
        self.inbox_screen_is(crate::screen_locked::now());
    }

    /// This Mac's screen is `locked` now (None: can't be told, taken as locked): its messages go once it has been open,
    /// and they've been there, for `OPEN_MS`.
    pub(crate) fn inbox_screen_is(&self, locked: Option<bool>) {
        let now = now_ms();
        let open = self.write(|st| {
            let since = &mut st.desk.run.screen_open;
            *since = if locked != Some(false) { 0 } else if *since == 0 { now } else { *since };
            *since
        });
        let before = now.saturating_sub(OPEN_MS);
        if open > 0 && open <= before && !crate::db::inbox_settle_screen(HERE, before, now).is_empty() {
            self.inbox_changed();
        }
    }
}
