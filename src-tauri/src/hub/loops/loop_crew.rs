//! A Pi or Codex loop's teammates (#1714): its lead has no Agent tool, so each teammate is a crew member it starts with
//! a `CREW:` line (#1711, hub/team/members.rs), a session of its own on the same agent, in the loop's folder. It's a
//! row in its lead's crew as a Claude teammate is, so the round waits for it by name (runner.rs `loop_mates_working`,
//! with the lines Cue is still carrying out) and its files are gated by owner (loop_round.rs). What a member does in
//! its own session is the loop's as a Claude teammate's is in its lead's stream: its writes (outside the folder, and
//! its own files), its one-way commands and its DECISION lines go on its lead's run, and a stuck spell of its session
//! is the loop's quiet teammate (loop_quiet.rs). Its news to its lead is Cue's, so it never pauses the round.

use crate::db::{self, Run};
use crate::hosted::HostedEvent;
use crate::hub::*;
use crate::model::Origin;

/// Round 1's words on its teammates for a lead that starts them with CREW lines.
pub(super) fn mates_words(run: &Run) -> String {
    let list: Vec<String> = run.mates.iter().map(|m| format!("- {}: {} — owns {}", m.name, if m.what.is_empty() { "its part" } else { m.what.as_str() }, m.files.join(", "))).collect();
    format!(
        "\n\nSplit the work between these teammates. Start each as a crew member with a line of its own in your reply, CREW: <its name> | <its part, and the files it owns> (Cue starts it as a session of its own, here in {}, where Cue runs the check), each changing only the files it owns; no two touch the same file, and don't do their parts yourself:\n{}\n\nThen end your turn: Cue runs the check only once all of them have finished, and each one's report comes to you as a message. In later rounds, send each failure to the teammate that owns its files (CREW TO: <its name> | <the failure>), end your turn, and again wait for them all.\n\nAsk each teammate to write its own judgment calls the same way, and repeat each in your text as DECISION (its name): …. A teammate never acts on one that waits for the user: it tells you, and you write it and end your turn.",
        run.cwd,
        list.join("\n")
    )
}

/// `path` (absolute, or relative to `cwd`) relative to the folder `cwd`, when it's inside it. A path with a `..` in it
/// is none: it may leave the folder, and it's never one of the loop's own files.
fn in_folder(path: &str, cwd: &str) -> Option<String> {
    let rel = if path.starts_with('/') {
        path.strip_prefix(cwd.trim_end_matches('/')).and_then(|r| r.strip_prefix('/'))?.to_string()
    } else {
        path.trim_start_matches("./").to_string()
    };
    (!rel.is_empty() && !rel.split('/').any(|c| c == "..")).then_some(rel)
}

impl Hub {
    /// Whether run `run`'s lead starts its teammates with CREW lines (a Pi or Codex session).
    pub(super) fn loop_crew_lines(&self, run: &Run) -> bool {
        self.session_origin(&run.session_id).is_some_and(|o| crate::hub::team::members::takes_crew_lines(&o.harness))
    }

    /// Cue tells lead `sid` its crew's news (`text`): a run it leads takes it as Cue's, not yours (loop_owner.rs).
    pub(crate) fn loops_cue_tells(&self, sid: &str, text: &str) {
        if let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.live()) {
            super::loop_owner::cue_sent(&run.id, text);
        }
    }

    /// Session `sid` is a crew member of a lead running a loop: the lead, and its row's call.
    fn loop_member_of(&self, sid: &str) -> Option<(String, String, Run)> {
        let (lead, t) = self.read(|st| st.sessions.crew_lead_of(sid))?;
        let run = db::runs().into_iter().find(|r| r.session_id == lead && r.live())?;
        Some((lead, t.call, run))
    }

    /// One event of crew member `origin`'s own stream, when its lead runs a loop: the loop's, as a Claude teammate's
    /// in its lead's stream is. Whether it was a member's (nothing else of the loop's runs on it then).
    pub(super) fn loop_member_sees(&self, origin: &Origin, e: &HostedEvent) -> bool {
        let Some((lead, call, run)) = self.loop_member_of(&origin.session_id) else { return false };
        match e {
            HostedEvent::Said { text, .. } => {
                self.loop_said(&lead, text, Some(&call));
                self.loop_learned(&lead, text, Some(&call));
                self.loop_found_said(&lead, text, Some(&call));
            }
            HostedEvent::ToolCall { name, input, .. } => {
                if matches!(name.as_str(), "Bash" | "bash") {
                    if let Some(cmd) = input.get("command").and_then(|v| v.as_str()) {
                        self.loop_sees_command(&lead, cmd, Some(&call));
                    }
                }
                self.loop_sees(&lead, e);
                // Its files on its row as it writes them, as a Claude teammate's are: the round's gate reads them.
                let shell = matches!(name.as_str(), "Bash" | "bash");
                let files: Vec<String> = super::loop_outside::written(name, input).iter().filter_map(|p| in_folder(p, &run.cwd)).collect();
                if !files.is_empty() {
                    self.write(|st| st.sessions.with_teammate(&lead, &call, |m| {
                        crate::sessions::team::add_files(m, files, shell);
                    }));
                    self.changed();
                }
            }
            _ => {}
        }
        true
    }

    /// Session `sid` was just judged stuck (hub/activity.rs): a crew member at work for a lead running a loop is the
    /// loop's quiet teammate (loop_quiet.rs).
    pub(crate) fn loops_member_stuck(&self, sid: &str) {
        let Some((lead, t)) = self.read(|st| st.sessions.crew_lead_of(sid)) else { return };
        if t.working() {
            self.loop_mate_quiet(&lead, &t);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_members_paths_are_the_loops_folders_own_and_none_outside_it() {
        assert_eq!(super::in_folder("/w/p/a.txt", "/w/p"), Some("a.txt".into()));
        assert_eq!(super::in_folder("./src/b.rs", "/w/p/"), Some("src/b.rs".into()));
        assert_eq!(super::in_folder("/w/other/a.txt", "/w/p"), None);
        assert_eq!(super::in_folder("/w/pp/a.txt", "/w/p"), None);
    }

    #[test]
    fn a_path_with_a_parent_step_is_never_a_members_file() {
        assert_eq!(super::in_folder("../x", "/w/p"), None);
        assert_eq!(super::in_folder("./src/../../x", "/w/p"), None);
        assert_eq!(super::in_folder("/w/p/../other/x", "/w/p"), None);
        assert_eq!(super::in_folder("src/..x/y", "/w/p"), Some("src/..x/y".into()), "a name starting with two dots is a name");
    }
}
