//! The Mac held awake while a loop runs (awake.rs keeps it out of App Nap; this keeps it from idle sleep).

/// While a loop runs (hub/loops/runner.rs), the Mac isn't put to sleep for being idle: a loop goes on for an hour while
/// you're away, and idle sleep would stop it mid-round. `caffeinate -i -w <Cue's pid>` holds that for as long as
/// it runs, and ends by itself if Cue does. Held: started once; let go: that one process ended (by its own pid).
pub fn hold_awake(on: bool) {
    let mut held = crate::locking::lock(&AWAKE, "loop stay-awake");
    if on == held.is_some() {
        return;
    }
    *held = if on { Hold::start() } else {
        if let Some(h) = held.take() {
            h.end();
        }
        None
    };
}

/// Whether the Mac is held awake for a loop now.
#[cfg(test)]
pub fn awake_held() -> bool {
    crate::locking::lock(&AWAKE, "loop stay-awake").is_some()
}

static AWAKE: std::sync::Mutex<Option<Hold>> = std::sync::Mutex::new(None);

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
                eprintln!("cue: couldn't keep the Mac awake for a loop: {e}");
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
