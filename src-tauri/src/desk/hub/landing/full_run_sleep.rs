//! A full run this Mac slept through (#1652): while it sleeps, a test waiting on time sees minutes pass in one step
//! and fails on its timeout, though nothing is broken. Cue reads how long the Mac has slept since it started (the
//! kernel keeps two clocks: one that stops while it sleeps, one that doesn't) when a run here starts and again when
//! it ends: a failed run it slept through counts as not run. No item is reopened, main isn't closed, and the run is
//! made again (full_run.rs), anew: asked for the same commits plainly, the script would hand back the slept run's
//! failed result unrun, and that was then blamed as a run with no sleep (the 12 Dec 14:37 run). A run on another machine isn't asked: this Mac sleeping doesn't touch its tests.

/// How long asleep during a run makes its failure not count: a minute, as no test here waits less on its own.
pub(crate) const SLEPT_MIN_MS: u64 = 60_000;

/// How long the machine slept between two reads of `slept::slept_ms` (`at_start`, `now`): None when either is unknown (a run
/// kept before this was, or one on another machine) or the count went back (it restarted: its run was lost anyway).
pub(crate) fn slept_between(at_start: Option<u64>, now: Option<u64>) -> Option<u64> {
    let (a, b) = (at_start?, now?);
    b.checked_sub(a)
}

/// Whether that is long enough for a failed run not to count.
pub(crate) fn slept_through(at_start: Option<u64>, now: Option<u64>) -> bool {
    slept_between(at_start, now).is_some_and(|ms| ms >= SLEPT_MIN_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_asleep_or_more_counts_and_an_unknown_or_short_one_doesnt() {
        assert!(slept_through(Some(1_000), Some(61_000)));
        assert!(!slept_through(Some(1_000), Some(60_999)), "under a minute");
        assert!(!slept_through(None, Some(90_000)), "kept before this was read");
        assert!(!slept_through(Some(90_000), None));
        assert!(!slept_through(Some(90_000), Some(5)), "restarted since");
        assert_eq!(slept_between(Some(10), Some(70_010)), Some(70_000));
    }
}
