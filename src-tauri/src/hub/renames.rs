//! Renaming a session (sessions.rs keeps the rest of a session's life): Cue shows the name at once and tells the
//! agent in its own way, and follows the names Claude Code's own list gives its sessions.

use super::*;

/// A rename typed into Claude Code shows in its list of sessions within a few seconds; past this,
/// it didn't take it.
const RENAME_WITHIN_MS: u64 = 15_000;

impl Hub {
    /// Rename a session: Cue shows the new name at once, then tells the agent in its own way (`tell_agent_name`,
    /// one arm per agent). If the agent doesn't take it, Cue keeps your name and the chat says so (`rename_error`),
    /// with Try again. Returns what happened, for a toast. Blocking.
    pub fn rename(&self, session_id: &str, name: &str) -> Result<String, String> {
        let name = clean_name(name);
        let (harness, state, origin) = self.write(|st| st.sessions.set_name(session_id, &name)).ok_or("that session is gone")?;
        // Yours from here on (#1849): an item it's put to never renames it. Cue's own renames for an item clear this
        // straight after (`cue_named`).
        self.write(|st| st.sessions.you_named(session_id));
        self.desk_lead_renamed(session_id, &name);
        // The items it holds or held say its new name too (#1722), so a closed holder isn't shown by its old one.
        self.desk_holder_renamed(session_id);
        self.changed();
        if name.is_empty() {
            return Ok("Name cleared in Cue".into());
        }
        self.tell_agent_name(session_id, harness, state, origin, name)
    }

    /// + New's name for an agent that takes none on its command line (Codex): shown at once, as `name_new` shows one,
    /// and given to the agent exactly as `rename` gives it (the same `tell_agent_name`, whatever its arm for that agent
    /// does), called once its thread is open so it reaches it. A name the agent didn't take is in the chat's rename
    /// notice, as a rename's is. A new session's name is no Desk lead's rename: nothing on a Desk changes (a lead
    /// started from a Desk got its name there already).
    pub fn name_new_told(&self, session_id: &str, name: &str) -> Result<String, String> {
        let name = clean_name(name);
        if name.is_empty() {
            return Ok(String::new());
        }
        let (harness, state, origin) = self.write(|st| st.sessions.set_name(session_id, &name)).ok_or("that session is gone")?;
        self.changed();
        self.tell_agent_name(session_id, harness, state, origin, name)
    }

    /// The agent told its new name `name` in its own way: a hosted Claude as a message, a terminal Claude Code by
    /// "/rename <name>" typed at its prompt (at the end of a busy turn), Pi in its ways (pi_commands.rs `pi_tell_name`),
    /// Codex in its arm below. `rename` and `name_new_told` both tell it here. Err: it didn't get it (noted in the chat).
    fn tell_agent_name(&self, session_id: &str, harness: String, state: String, origin: Origin, name: String) -> Result<String, String> {
        // A hosted Claude has no terminal to type /rename into: it's sent as a message instead (rename_hosted).
        if origin.hosted && harness == "claude" {
            return self.rename_hosted(session_id, &state, &name);
        }
        match harness.as_str() {
            "pi" => self.pi_tell_name(session_id, &state, &origin, &name),
            // A hosted Codex names its conversation itself (`thread/name/set`, codex_commands.rs), as its own apps do.
            // Resting, it isn't started just for that: Cue keeps the name, and Codex gets it once it runs again.
            "codex" if origin.hosted && !self.hosted_for(session_id).running(session_id) => {
                self.write(|st| st.sessions.defer_rename(session_id));
                Ok("Renamed · Codex gets it when it starts again".into())
            }
            "codex" if origin.hosted => match self.codex_name(session_id, &name) {
                Ok(()) => Ok("Renamed".into()),
                Err(e) => Err(self.rename_failed(session_id, &format!("Couldn't give Codex the new name: {e}"))),
            },
            // A terminal Claude Code or Codex: "/rename <name>" typed at its prompt, as you would (Codex's TUI has it
            // too, commands.rs), at the end of a busy turn.
            "claude" | "codex" if state == "working" => {
                self.write(|st| st.sessions.defer_rename(session_id));
                Ok(format!("Renamed · {} gets it when this turn ends", agent_label(&harness)))
            }
            "claude" | "codex" => match self.type_command(&origin, &format!("/rename {name}")) {
                Ok(_) => {
                    // Claude Code's list shows a rename within a few seconds: give it 15.
                    if origin.machine.is_empty() && harness == "claude" {
                        self.write(|st| st.sessions.expect_rename(session_id, &name, now_ms() + RENAME_WITHIN_MS));
                    }
                    Ok("Renamed".into())
                }
                Err(e) => Err(self.rename_failed(session_id, &format!("Couldn't give {} the new name: {e}", agent_label(&harness)))),
            },
            _ => Ok("Named in Cue".into()),
        }
    }

    /// A hosted Claude renamed: `/rename <name>` sent to it as a message, a command it runs itself without the model.
    /// It still reports a one-line turn ("Session renamed to: …"), which Cue drops (`hosted_renaming`). Mid-turn it
    /// waits for the turn's end (deliver_deferred_rename); paused, it gets the name when it's started again (`-n`,
    /// run_hosted). Claude Code's list showing the name settles it, as for a terminal.
    fn rename_hosted(&self, session_id: &str, state: &str, name: &str) -> Result<String, String> {
        if !self.hosted().running(session_id) {
            return Ok("Renamed".into());
        }
        if state == "working" {
            self.write(|st| st.sessions.defer_rename(session_id));
            return Ok("Renamed · Claude Code gets it when this turn ends".into());
        }
        self.send_hosted_rename(session_id, name).map(|_| "Renamed".to_string())
    }

    /// `/rename <name>` sent to a running hosted Claude, the turn it reports dropped. Err: why it didn't get it (noted).
    fn send_hosted_rename(&self, session_id: &str, name: &str) -> Result<(), String> {
        self.write(|st| st.hosted_renaming.insert(session_id.to_string(), now_ms() + RENAME_WITHIN_MS));
        let Some(origin) = self.hosted_origin(session_id) else {
            self.write(|st| st.hosted_renaming.remove(session_id));
            return Err(self.rename_failed(session_id, "Couldn't give Claude Code the new name: that session is gone"));
        };
        match self.type_command(&origin, &format!("/rename {name}")) {
            Ok(_) => {
                self.write(|st| st.sessions.expect_rename(session_id, name, now_ms() + RENAME_WITHIN_MS));
                Ok(())
            }
            Err(e) => {
                self.write(|st| st.hosted_renaming.remove(session_id));
                Err(self.rename_failed(session_id, &format!("Couldn't give Claude Code the new name: {e}")))
            }
        }
    }

    /// Pi or Codex named session `session_id` itself (/name typed in Pi, Codex's `thread/name/updated`, or Cue's own
    /// rename heard back): Cue shows the name, as
    /// it follows a /rename typed into Claude Code. Cleaned as a name given in Cue is.
    pub fn named_in_agent(&self, session_id: &str, name: &str) {
        let name = clean_name(name);
        if self.write(|st| st.sessions.named_by_agent(session_id, &name)) {
            self.desk_lead_renamed(session_id, &name);
            self.changed();
        }
    }

    /// The agent didn't get the name: Cue keeps it, and the chat says why. Returns `why`.
    pub(super) fn rename_failed(&self, session_id: &str, why: &str) -> String {
        self.write(|st| st.sessions.rename_failed(session_id, why));
        self.changed();
        why.to_string()
    }

    /// × on the chat's rename notice.
    pub fn dismiss_rename_error(&self, session_id: &str) {
        if self.write(|st| st.sessions.dismiss_rename_error(session_id)) {
            self.changed();
        }
    }

    /// A hosted Codex started again (run_hosted): the name it was given while it rested, now its conversation is open.
    pub(super) fn deliver_codex_name(&self, session_id: &str) {
        let Some((name, _)) = self.write(|st| st.sessions.take_rename(session_id)) else { return };
        self.give_codex_name(session_id, &name);
    }

    fn give_codex_name(&self, session_id: &str, name: &str) {
        if let Err(e) = self.codex_name(session_id, name) {
            self.rename_failed(session_id, &format!("Couldn't give Codex the new name: {e}"));
        }
    }

    /// A session + New just started with a name: Cue shows it from the start (the agent got it on its
    /// command line where it takes one).
    pub fn name_new(&self, session_id: &str, name: &str) {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
        if !name.is_empty() && self.write(|st| st.sessions.set_name(session_id, &name)).is_some() {
            self.changed();
        }
    }

    /// Every second: Claude Code's own names for its sessions here, to settle Cue's renames and follow
    /// the ones made in its terminal.
    /// A hosted session's Claude is a new process each time it's started again, and each makes up a name of its own
    /// ("cue-68", then "cue-ed"): only a name somebody gave it (/rename, or Claude naming its work) is followed.
    pub(super) fn sync_agent_names(&self) {
        let hosted = |sid: &str| self.read(|st| st.sessions.origin(sid).is_some_and(|o| o.hosted));
        let live = crate::live::claude();
        self.name_unnamed_hosted(&live);
        let listed = names_to_follow(live, hosted);
        if self.write(|st| st.sessions.sync_agent_names(&listed, now_ms())) {
            self.changed();
        }
    }

    /// A hosted Claude still under a name it made up ("cue-5b") while Cue shows yours: one started before Cue passed
    /// names on (or whose rename it never got) is sent it, once it's idle. Not while a rename is on its way, nor
    /// again after one failed (its notice says so, with Try again).
    fn name_unnamed_hosted(&self, live: &[crate::live::Quiet]) {
        for q in live.iter().filter(|q| q.generated && q.status == "idle") {
            let want = self.read(|st| {
                let s = st.sessions.all().into_iter().find(|s| s.origin.session_id == q.session_id)?;
                let ready = s.origin.hosted && s.origin.harness == "claude" && s.origin.machine.is_empty() && s.state != "working";
                let quiet = !st.hosted_renaming.contains_key(&q.session_id) && !s.rename_pending && s.rename_check.is_none() && s.rename_error.is_empty();
                (ready && quiet && !s.name.trim().is_empty() && s.name.trim() != q.name).then(|| s.name.trim().to_string())
            });
            if let Some(name) = want {
                let _ = self.send_hosted_rename(&q.session_id, &name);
            }
        }
    }

    pub(super) fn deliver_deferred_rename(&self, session_id: &str) {
        let Some((name, origin)) = self.write(|st| st.sessions.take_rename(session_id)) else { return };
        if origin.harness == "pi" {
            // Its own way (pi_commands.rs), a terminal's /name after its turn's last output settles.
            let sid = session_id.to_string();
            self.later(if origin.hosted { 0 } else { 2000 }, move |me| {
                let _ = me.pi_tell_name(&sid, "", &origin, &name);
            });
            return;
        }
        if origin.hosted {
            if self.hosted().running(session_id) {
                if origin.harness == "codex" {
                    self.give_codex_name(session_id, &name);
                } else {
                    let _ = self.send_hosted_rename(session_id, &name);
                }
            }
            return;
        }
        if origin.machine.is_empty() && origin.harness == "claude" {
            self.write(|st| st.sessions.expect_rename(session_id, &name, now_ms() + 2_000 + RENAME_WITHIN_MS));
        }
        let sid = session_id.to_string();
        self.later(2000, move |me| {
            if let Err(e) = me.type_command(&origin, &format!("/rename {name}")) {
                me.rename_failed(&sid, &format!("Couldn't give {} the new name: {e}", agent_label(&origin.harness)));
            }
        });
    }
}

/// A terminal agent as a rename's notice names it.
fn agent_label(harness: &str) -> &'static str {
    if harness == "codex" { "Codex" } else { "Claude Code" }
}

/// A name as Cue keeps it: one line, single spaces, at most 60 characters.
fn clean_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(60).collect()
}

/// Claude Code's list as names Cue follows (session id → name): a hosted session's made-up ones left out.
fn names_to_follow(listed: Vec<crate::live::Quiet>, hosted: impl Fn(&str) -> bool) -> HashMap<String, crate::sessions::names::Listed> {
    listed.into_iter().filter(|q| !(q.generated && hosted(&q.session_id))).map(|q| (q.session_id, crate::sessions::names::Listed { name: q.name, pid: q.pid, made_up: q.generated })).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_hosted_sessions_made_up_names_arent_followed_a_given_one_is() {
        let q = |sid: &str, name: &str, generated: bool| crate::live::Quiet { session_id: sid.into(), harness: "claude".into(), name: name.into(), generated, cwd: "/x/cue".into(), pid: 1, status: "idle".into(), waiting_for: String::new(), since_ms: 0 };
        let hosted = |sid: &str| sid == "h";
        let got = super::names_to_follow(vec![q("h", "cue-68", true), q("t", "cue-e9", true)], hosted);
        assert_eq!(got.get("h"), None, "a new process's made-up name: a hosted session keeps the name it has");
        assert_eq!(got.get("t").map(|l| (l.name.as_str(), l.made_up)), Some(("cue-e9", true)), "a terminal session's: passed on as made up");
        let got = super::names_to_follow(vec![q("h", "login-fix", false)], hosted);
        assert_eq!(got.get("h").map(|l| l.name.as_str()), Some("login-fix"), "a name it was given: followed");
    }
}
