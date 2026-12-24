//! "Open in its terminal": a session's terminal, wherever it is. One started in a tab of Cue's own terminal
//! (shells.rs) has no window of another app to bring forward: its tmux client is Cue itself. So Cue's window is
//! told to show that tab; every other session's terminal is `focus::focus`'s to find.

use super::{focus, shells};
use crate::hub::Hub;
use crate::model::Origin;

/// Bring session `o`'s terminal forward; what was brought ("Jumped to …"), or why it couldn't be.
pub(crate) fn go_to(hub: &Hub, o: &Origin) -> Result<String, String> {
    let Some(id) = cue_tab(o) else { return focus::focus(o) };
    focus::select_pane(&o.tmux_pane);
    hub.ports.window.tell("shell", serde_json::json!({ "id": id, "show": true }));
    Ok("its tab in Cue's terminal".into())
}

/// The tab of Cue's own terminal session `o` runs in, if it does.
fn cue_tab(o: &Origin) -> Option<String> {
    if !o.machine.is_empty() || o.hosted || o.tmux_pane.is_empty() {
        return None;
    }
    shells::id_of(&focus::session_of_pane(&o.tmux_pane)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::focus::{tmux_bin, tmux_installed};
    use crate::terminal::{term, test_tmux};
    use crate::testing::World;
    use std::os::unix::fs::PermissionsExt;

    fn tmux(args: &[&str]) -> String {
        let o = std::process::Command::new(tmux_bin()).args(args).output().unwrap();
        assert!(o.status.success(), "tmux {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// A tmux session of two windows, the second on show: its first window's pane (where the agent is), ended with it.
    struct Session(String);

    impl Session {
        fn new(name: &str) -> (Self, String) {
            let name = format!("{name}-{}", std::process::id());
            let pane = tmux(&["new-session", "-d", "-s", &name, "-x", "80", "-y", "10", "-P", "-F", "#{pane_id}", "cat"]);
            tmux(&["new-window", "-t", &format!("={name}:"), "cat"]);
            (Self(name), pane)
        }

        fn on_show(&self) -> String {
            tmux(&["display-message", "-p", "-t", &format!("={}:", self.0), "#{pane_id}"])
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            let _ = std::process::Command::new(tmux_bin()).args(["kill-session", "-t", &format!("={}", self.0)]).output();
        }
    }

    fn in_pane(pane: &str) -> Origin {
        Origin { session_id: "a".into(), harness: "claude".into(), term_program: "tmux".into(), tmux_pane: pane.into(), ..Default::default() }
    }

    /// iTerm as `osascript` answers for it, on this thread: `says` whether a tab was found; what it was asked is in the file.
    fn iterm(home: &std::path::Path, says: &str) -> (std::path::PathBuf, [test_tmux::StandIn; 2]) {
        let (asked, script) = (home.join("asked"), home.join("osascript"));
        std::fs::write(&script, format!("#!/bin/sh\nprintf '%s\\n' \"$2\" >> '{}'\necho {says}\n", asked.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (asked, [test_tmux::stand_in("osascript", &script.to_string_lossy()), test_tmux::stand_in("pgrep", "/usr/bin/true")])
    }

    /// A terminal showing `s`, and its tty.
    fn client(s: &Session, id: &str) -> String {
        term::attach_local(id, &s.0, 80, 10, |_| {}).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let tty = tmux(&["list-clients", "-t", &format!("={}", s.0), "-F", "#{client_tty}"]);
            if !tty.is_empty() {
                return tty;
            }
            assert!(std::time::Instant::now() < end, "no client attached");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// "Couldn't jump: no iTerm or Terminal tab has /dev/ttys127" (#1952): the client was Cue's own terminal.
    #[test]
    fn a_session_in_a_tab_of_cues_terminal_opens_that_tab() {
        if !tmux_installed() {
            return;
        }
        let w = World::new();
        let (asked, _iterm) = iterm(w.home(), "false");
        let (s, pane) = Session::new("cue-shell-goto");
        assert_eq!(go_to(&w.hub(), &in_pane(&pane)).unwrap(), "its tab in Cue's terminal");
        assert_eq!(w.window.heard("shell"), [serde_json::json!({ "id": s.0.replace("cue-shell-", "shell:"), "show": true })]);
        assert_eq!(s.on_show(), pane, "its window and pane selected");
        assert!(!asked.exists(), "no other app is asked");
    }

    #[test]
    fn a_session_in_your_own_tmux_comes_forward_in_the_tab_showing_it() {
        if !tmux_installed() {
            return;
        }
        let w = World::new();
        let (s, pane) = Session::new("yours-goto");
        let id = format!("goto-{}", std::process::id());
        let tty = client(&s, &id);
        let (asked, found) = iterm(w.home(), "true");
        let went = go_to(&w.hub(), &in_pane(&pane));
        drop(found);
        let (_, _none) = iterm(w.home(), "false");
        let lost = go_to(&w.hub(), &in_pane(&pane));
        term::close(&id);
        assert_eq!(went.unwrap(), format!("tmux pane {pane} via iTerm tab {tty}"));
        assert!(std::fs::read_to_string(asked).unwrap().contains(&format!("(tty of s) is \"{tty}\"")), "the tab of tmux's client, not the pane's own tty");
        assert_eq!(s.on_show(), pane, "its window and pane selected");
        assert!(w.window.heard("shell").is_empty(), "not a tab of Cue's");
        // Shown by a terminal app Cue can't reach: says which pane it is.
        let e = lost.unwrap_err();
        assert!(e.contains(&format!("tmux pane {pane} (session \"{}\")", s.0)), "{e}");
    }

    #[test]
    fn a_pane_thats_gone_says_so() {
        if !tmux_installed() {
            return;
        }
        let w = World::new();
        assert_eq!(go_to(&w.hub(), &in_pane("%99999")).unwrap_err(), "tmux pane %99999 is gone");
    }
}
