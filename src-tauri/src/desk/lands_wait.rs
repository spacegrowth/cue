//! How long a Desk's batch waits before it runs by itself (#1550): the minutes from the first item waiting under
//! Waiting to install till its Desk's own steps after landing, and the app's build, install and restart, run for all
//! of them (desk/hub/landing/steps_queue.rs `steps_due`). A Desk's choice, saved with how work lands as
//! `install_wait`; Install now still runs it at once.

use serde_json::Value;

/// The key it's saved under, in `project.lands.<desk>`.
pub const KEY: &str = "install_wait";

/// Its range in minutes: 0 runs it at the next tick (about a minute), two hours at most.
pub const INSTALL_WAIT: (u32, u32) = (0, 120);

/// Minutes waited when not set.
pub const INSTALL_WAIT_DEFAULT: u32 = 5;

/// The minutes in `v`, when they're in range.
pub fn minutes(v: &Value) -> Option<u32> {
    v.as_u64().filter(|n| (INSTALL_WAIT.0 as u64..=INSTALL_WAIT.1 as u64).contains(n)).map(|n| n as u32)
}

/// Desk `desk`'s wait in config `c`, in ms: what you saved, else the default.
pub fn wait_ms_in(c: &Value, desk: &str) -> u64 {
    let n = super::stored(c, desk).and_then(|s| s.get(KEY)).and_then(minutes).unwrap_or(INSTALL_WAIT_DEFAULT);
    n as u64 * 60_000
}

/// The wait as a sentence says it, before "the first item lands": "right after", "1 minute after", "5 minutes after".
pub fn after_words(n: u32) -> String {
    match n {
        0 => "right after".into(),
        1 => "1 minute after".into(),
        n => format!("{n} minutes after"),
    }
}

/// Desk `desk`'s wait now, in ms.
pub fn wait_ms(desk: &str) -> u64 {
    wait_ms_in(&crate::config::load(), desk)
}
