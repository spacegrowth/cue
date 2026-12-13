//! The Mac held awake while a loop runs, a Desk with Away on has work running, or the Desk lands, installs or runs
//! every test (awake.rs keeps it out of App Nap; this keeps it from idle sleep).

/// What wants the Mac awake: a loop running (hub/loops/runner.rs), or a Desk item at work, finishing, landing or
/// installing while its Desk's Away is on (desk/hub/away/awake.rs), or a landing, its install or a full run of every
/// test under way, Away or not (#1649, desk/hub/landing/keep_awake.rs). Each says so for itself; one hold covers all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    Loops,
    Desk,
    Landing,
}

/// While something wants it (`Wants`), the Mac isn't put to sleep for being idle: a loop or the Desk goes on for an
/// hour while you're away, and idle sleep would stop it midway. Closing the lid still sleeps it. `caffeinate -i -w
/// <Cue's pid>` holds that for as long as it runs, on battery as on power (`-i`; `-s` would be power only), without
/// keeping the display on, and ends by itself if Cue does (`pmset -g assertions` lists it while it's held). Held:
/// started once, while any wants it; let go: that one process ended (by its own pid), once none does.
pub fn hold_awake(who: Wants, on: bool) {
    crate::locking::lock(&AWAKE, "Mac stay-awake").set(who, on);
}

/// Whether the Mac is held awake now (for a loop or the Desk).
#[cfg(test)]
pub fn awake_held() -> bool {
    crate::locking::lock(&AWAKE, "Mac stay-awake").held()
}

static AWAKE: std::sync::Mutex<Awake> = std::sync::Mutex::new(Awake { loops: false, desk: false, landing: false, hold: None });

/// Who wants the Mac awake, and the hold while any does.
struct Awake {
    loops: bool,
    desk: bool,
    landing: bool,
    hold: Option<Hold>,
}

impl Awake {
    fn set(&mut self, who: Wants, on: bool) {
        match who {
            Wants::Loops => self.loops = on,
            Wants::Desk => self.desk = on,
            Wants::Landing => self.landing = on,
        }
        let want = self.loops || self.desk || self.landing;
        if want == self.hold.is_some() {
            return;
        }
        if want {
            self.hold = Hold::start();
        } else if let Some(h) = self.hold.take() {
            h.end();
        }
    }

    #[cfg(test)]
    fn held(&self) -> bool {
        self.hold.is_some()
    }
}

/// What holds the Mac awake: the caffeinate process (a test's stand-in holds nothing).
struct Hold {
    #[cfg(all(target_os = "macos", not(test)))]
    child: std::process::Child,
}

impl Hold {
    #[cfg(all(target_os = "macos", not(test)))]
    fn start() -> Option<Hold> {
        let pid = std::process::id().to_string();
        match std::process::Command::new("/usr/bin/caffeinate").args(["-i", "-w", &pid]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            Ok(child) => Some(Hold { child }),
            Err(e) => {
                eprintln!("cue: couldn't keep the Mac awake: {e}");
                None
            }
        }
    }

    #[cfg(not(all(target_os = "macos", not(test))))]
    fn start() -> Option<Hold> {
        Some(Hold {})
    }

    #[cfg(all(target_os = "macos", not(test)))]
    fn end(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    #[cfg(not(all(target_os = "macos", not(test))))]
    fn end(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hold_covers_loops_and_the_desk_and_is_let_go_once_neither_wants_it() {
        let mut a = Awake { loops: false, desk: false, landing: false, hold: None };
        a.set(Wants::Desk, true);
        assert!(a.held(), "the Desk alone holds it");
        a.set(Wants::Desk, false);
        assert!(!a.held(), "nothing wants it");
        // A loop starts while the Desk runs, then the Desk is done: the loop carries the same hold.
        a.set(Wants::Desk, true);
        a.set(Wants::Loops, true);
        assert!(a.held());
        a.set(Wants::Desk, false);
        assert!(a.held(), "handed over to the loop");
        // And back: the Desk starts again, the loop ends.
        a.set(Wants::Desk, true);
        a.set(Wants::Loops, false);
        assert!(a.held(), "handed over to the Desk");
        a.set(Wants::Desk, false);
        assert!(!a.held(), "let go");
    }

    #[test]
    fn a_landing_holds_it_alone_and_shares_it_with_the_others() {
        let mut a = Awake { loops: false, desk: false, landing: false, hold: None };
        a.set(Wants::Landing, true);
        assert!(a.held(), "a landing alone holds it, Away or not");
        a.set(Wants::Landing, true);
        a.set(Wants::Landing, false);
        assert!(!a.held(), "said twice, let go once: it ended");
        a.set(Wants::Landing, true);
        a.set(Wants::Desk, true);
        a.set(Wants::Landing, false);
        assert!(a.held(), "Away's work goes on");
        a.set(Wants::Desk, false);
        assert!(!a.held(), "let go");
        a.set(Wants::Landing, false);
        assert!(!a.held(), "let go stays let go");
    }
}
