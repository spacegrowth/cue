//! A full run this Mac slept through (#1652): while it sleeps, a test waiting on time sees minutes pass in one step
//! and fails on its timeout, though nothing is broken. Cue reads how long the Mac has slept since it started (the
//! kernel keeps two clocks: one that stops while it sleeps, one that doesn't) when a run here starts and again when
//! it ends: a failed run it slept through counts as not run. No item is reopened, main isn't closed, and the run is
//! made again (full_run.rs), anew: asked for the same commits plainly, the script would hand back the slept run's
//! failed result unrun, and that was then blamed as a run with no sleep (the 12 Dec 14:37 run). A run on another machine isn't asked: this Mac sleeping doesn't touch its tests.

/// How long asleep during a run makes its failure not count: a minute, as no test here waits less on its own.
pub(crate) const SLEPT_MIN_MS: u64 = 60_000;

/// How long this machine has slept since it started (ms); None where that can't be read.
pub(crate) fn slept_ms() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct Timebase {
            numer: u32,
            denom: u32,
        }
        extern "C" {
            fn mach_continuous_time() -> u64;
            fn mach_absolute_time() -> u64;
            fn mach_timebase_info(info: *mut Timebase) -> i32;
        }
        let mut tb = Timebase { numer: 0, denom: 0 };
        // SAFETY: plain reads of the kernel's clocks into a struct this function owns.
        let (ok, cont, abs) = unsafe { (mach_timebase_info(&mut tb), mach_continuous_time(), mach_absolute_time()) };
        if ok != 0 || tb.denom == 0 {
            return None;
        }
        let ns = (cont.saturating_sub(abs) as u128) * tb.numer as u128 / tb.denom as u128;
        Some((ns / 1_000_000) as u64)
    }
    #[cfg(target_os = "linux")]
    {
        let read = |clock: libc::clockid_t| {
            let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
            // SAFETY: a plain read of a kernel clock into a struct this closure owns.
            (unsafe { libc::clock_gettime(clock, &mut ts) } == 0).then(|| ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000)
        };
        Some(read(libc::CLOCK_BOOTTIME)?.saturating_sub(read(libc::CLOCK_MONOTONIC)?))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    None
}

/// How long the machine slept between two reads of `slept_ms` (`at_start`, `now`): None when either is unknown (a run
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

    #[test]
    fn this_machine_says_how_long_it_has_slept() {
        let a = slept_ms();
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(a.is_some());
            assert!(slept_ms() >= a, "it only grows");
        }
    }
}
