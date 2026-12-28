//! Pi's own commands in a hosted Pi (#1681). Pi in RPC mode takes `/compact` or `/model` in a message for words to
//! its model, so Cue never sends them: Compact (⋯ menu, the box, the Desk's "/compact Keep: …") and `/model` go to
//! Pi as its own requests (`compact`, `set_model`, `get_available_models`: hosted/pi.rs `control`). Pi says itself
//! when a compaction starts and ends (`compaction_start` / `compaction_end`), so the chat's "Compacting" line follows
//! Pi, not a guess. `/name` is Cue's own rename (#1702), which reaches Pi through its add-on; a /name typed in Pi
//! itself comes back to Cue from the add-on as a `named` event (server/inbound.rs).
//!
//! Not only Pi's: the permission mode a hosted Pi or Codex was started with, kept for its wakes and Cue's restarts
//! (`kept_permissions`, #1713), and a message handed to a hosted Pi or Codex (`hand_hosted`) are here too.

use super::*;

/// Pi's own commands Cue runs for a hosted Pi; Pi's others are refused (terminal_only.rs) and left out of its "/" menu.
pub(crate) const PI_RUNS: [&str; 3] = ["compact", "model", "name"];

/// How long Compact waits for Pi to turn it down (nothing to compact, no model) before it counts as under way.
const REFUSAL_WAIT_MS: u64 = 3000;

/// A model Pi offers: `provider/id` as you type it, and the two parts `set_model` takes.
struct PiModel {
    arg: crate::commands::Arg,
    provider: String,
    id: String,
}

/// The permission mode a hosted Pi or Codex session `sid` starts with: `given` at + New, kept with the session so a
/// wake or reattach starts it the same way. Pi doesn't keep it (its gate reads it as it starts); Codex's
/// `thread/resume` takes its approval policy and sandbox again or falls back to its config's; Claude Code's resume
/// starts in your default mode, so Skip all was lost on a wake (#1714).
pub(crate) fn kept_permissions(agent: crate::hosted::Agent, sid: &str, given: &str) -> String {
    let Some(key) = permissions_key(agent) else { return given.to_string() };
    if given.is_empty() {
        return kept_permissions_in(&crate::config::load(), agent, sid);
    }
    if let Err(e) = crate::config::remember(&format!("{key}.{sid}"), json!(given)) {
        eprintln!("cue: a session's permission mode wasn't kept for its next wake: {e}");
    }
    given.to_string()
}

/// Where `agent`'s kept modes are in the settings.
fn permissions_key(agent: crate::hosted::Agent) -> Option<&'static str> {
    match agent {
        crate::hosted::Agent::Pi => Some("pi_permissions"),
        crate::hosted::Agent::Codex => Some("codex_permissions"),
        crate::hosted::Agent::Claude => Some("claude_permissions"),
    }
}

/// Session `sid`'s kept mode, read from settings `config` already loaded (empty: none kept).
pub(crate) fn kept_permissions_in(config: &serde_json::Value, agent: crate::hosted::Agent, sid: &str) -> String {
    permissions_key(agent).and_then(|key| config[key][sid].as_str()).unwrap_or_default().to_string()
}

/// Session `sid`'s kept mode taken out, the session deleted: nothing left to wake. A closed one keeps it, as it can
/// be reopened.
pub(crate) fn forget_permissions(sid: &str) {
    let config = crate::config::load();
    for key in ["pi_permissions", "codex_permissions", "claude_permissions"] {
        if !config[key][sid].is_null() {
            if let Err(e) = crate::config::forget(&format!("{key}.{sid}")) {
                eprintln!("cue: a closed session's permission mode wasn't taken out of the settings: {e}");
            }
        }
    }
}

impl Hub {
    /// `message` handed to hosted session `o`: Pi and Codex with its pictures in the message (read here from the
    /// uploads, so on a machine too: they see them without opening a file), Codex on the model picked for it (pictures
    /// or not), the rest as words; Claude Code's under id `mark` (#2023: Edit and Cancel take it back by it), its copy
    /// losing the id when the agent can't carry it.
    pub(crate) fn hand_hosted(&self, o: &Origin, message: &str, saved: &[crate::uploads::Saved], mark: Option<&str>) -> Result<(), String> {
        let sid = o.session_id.as_str();
        if let Some(id) = mark.filter(|_| o.harness == "claude") {
            if !self.hosted_for(sid).send_marked(sid, message, id)? {
                self.write(|st| st.sessions.unmark_id(sid, id));
            }
            return Ok(());
        }
        let model = crate::config::load()["codex_models"][sid].as_str().filter(|_| o.harness == "codex").map(str::to_string);
        let images = if o.harness == "pi" || o.harness == "codex" { crate::hosted::Image::of(saved) } else { vec![] };
        if !images.is_empty() {
            return self.hosted_for(sid).send_with_images(sid, message, &images, model.as_deref());
        }
        match model {
            Some(m) => self.hosted_for(sid).send_with_model(sid, message, &m),
            None => self.hosted_for(sid).send(sid, message),
        }
    }

    /// `/compact …` or `/model …` typed to hosted Pi session `sid`: run by Pi's own request, shown as not sent. None
    /// for any other command.
    pub(crate) fn pi_own(&self, sid: &str, name: &str, text: &str) -> Option<Result<String, String>> {
        match name {
            "compact" => Some(self.pi_compact(sid, text).map(|said| format!("not sent: {said}"))),
            "model" => Some(self.pi_model(sid, text)),
            "name" => Some(self.pi_name(sid, text)),
            _ => None,
        }
    }

    /// `/name <name>`: Cue's own rename, which reaches Pi through its add-on, as Rename in Cue does (renames.rs). Done
    /// once the send's typing gate is let go (a rename saves the Desk when the session is its lead); Pi not getting it
    /// shows as the chat's rename notice, as for a rename in Cue.
    fn pi_name(&self, sid: &str, text: &str) -> Result<String, String> {
        let name = text.trim().strip_prefix("/name").unwrap_or_default().trim().to_string();
        if name.is_empty() {
            return Err("Name it with /name <name>".into());
        }
        let id = sid.to_string();
        self.later(0, move |me| {
            let _ = me.rename(&id, &name);
        });
        Ok("not sent: Renamed".into())
    }

    /// Pi told its new name (Cue's rename, renames.rs): down its connection to Cue's extension where it has one (a Pi
    /// on this Mac; not connected, it says so). On another machine (#1714: no Cue socket there) a hosted Pi gets it as
    /// Pi's own RPC request `set_session_name`, which cue-host carries as it does its messages; a terminal Pi gets
    /// `/name <name>` typed at its prompt (its tmux pane there, over SSH), as Claude Code gets its `/rename`: not
    /// mid-turn (it waits for the turn's end). A paused hosted Pi gets it as it starts again (wake_hosted).
    pub(crate) fn pi_tell_name(&self, sid: &str, state: &str, origin: &Origin, name: &str) -> Result<String, String> {
        if self.tell_listening(sid, json!({ "type": "rename", "name": name })) {
            return Ok("Renamed".into());
        }
        if origin.machine.is_empty() {
            return Err(self.rename_failed(sid, "Pi isn't connected to Cue, so it didn't get the new name"));
        }
        let told = if origin.hosted {
            if !self.hosted_for(sid).running(sid) {
                self.write(|st| st.sessions.defer_rename(sid));
                return Ok("Renamed · Pi gets it when it starts again".into());
            }
            self.hosted_for(sid).control(sid, json!({ "type": "set_session_name", "name": name })).map(|_| ())
        } else {
            if state == "working" {
                self.write(|st| st.sessions.defer_rename(sid));
                return Ok("Renamed · Pi gets it when this turn ends".into());
            }
            self.type_command(origin, &format!("/name {name}")).map(|_| ())
        };
        match told {
            Ok(()) => Ok("Renamed".into()),
            Err(e) => Err(self.rename_failed(sid, &format!("Couldn't give Pi the new name: {e}"))),
        }
    }

    /// A hosted Pi's "/" menu on another machine (#1714: no Cue socket there for its extension to report it on): Pi's
    /// own RPC request `get_commands` (its extensions' commands, prompt templates and skills), kept as a connected
    /// Pi's report is; Cue's own `/cue-mcp` left out. Asked off the menu's request (Pi can take up to CONTROL_WAIT to
    /// answer, or never): true when an ask is on its way (started now, or already), and the menu shows what it has
    /// meanwhile and asks again shortly. After an ask that got no answer, not again for `MENU_RETRY_MS` unless you
    /// press Refresh (`fresh`). False: no such Pi, it's paused (nothing to ask), or it's waiting out a failed ask.
    pub(crate) fn pi_ask_commands_soon(&self, sid: &str, fresh: bool) -> bool {
        if self.hosted_origin(sid).filter(|o| o.harness == "pi" && !o.machine.is_empty()).is_none() {
            return false;
        }
        if self.read(|st| st.subscribers.contains_key(sid)) || !self.hosted_for(sid).running(sid) {
            return false;
        }
        {
            let mut asks = crate::locking::lock(&*MENU_ASKS, "pi menu asks");
            match asks.get(sid) {
                Some(MenuAsk::Asking) => return true,
                Some(MenuAsk::FailedUntil(until)) if !fresh && now_ms() < *until => return false,
                _ => {}
            }
            asks.insert(sid.to_string(), MenuAsk::Asking);
        }
        let id = sid.to_string();
        self.later(0, move |me| {
            let got = me.pi_ask_commands(&id);
            let mut asks = crate::locking::lock(&*MENU_ASKS, "pi menu asks");
            if got.is_some() {
                asks.remove(&id);
            } else {
                asks.insert(id, MenuAsk::FailedUntil(now_ms() + MENU_RETRY_MS));
            }
        });
        true
    }

    /// `pi_ask_commands_soon`'s ask: Pi's list, kept. None: no answer.
    fn pi_ask_commands(&self, sid: &str) -> Option<Vec<crate::commands::Cmd>> {
        let said = self.hosted_for(sid).control(sid, json!({ "type": "get_commands" })).ok()?;
        let mut reported: Vec<crate::model::AgentCmd> = serde_json::from_value(said["commands"].clone()).unwrap_or_default();
        reported.retain(|c| c.name != "cue-mcp");
        let list = crate::commands::for_pi(&reported);
        self.set_agent_commands(sid, list.clone());
        Some(list)
    }

    /// A hosted session's own step (a line, a tool call, its result): it's at work; and a hosted Pi on another machine
    /// says what it's doing by it (`pi_doing`). Not a line of a turn already over, come late (#2039).
    pub(super) fn hosted_own_step(&self, origin: Origin, e: &crate::hosted::HostedEvent) {
        if self.late_line(&origin.session_id, e) {
            return;
        }
        self.hosted_at_work(origin.clone());
        self.pi_doing(&origin, e);
        self.hosted_step_label(&origin, e);
    }

    /// What a hosted Pi on another machine is doing (#1714: its extension can't say it, with no Cue socket there), from
    /// its steps, said as its extension says it (pi/cue.ts `describeTool`): a tool call in plain words, then
    /// "Thinking…" once it's done. One on this Mac says it itself.
    pub(crate) fn pi_doing(&self, origin: &Origin, e: &crate::hosted::HostedEvent) {
        if origin.harness != "pi" || origin.machine.is_empty() || self.read(|st| st.subscribers.contains_key(&origin.session_id)) {
            return;
        }
        let doing = match e {
            crate::hosted::HostedEvent::ToolCall { name, input, .. } => pi_step(name, input),
            crate::hosted::HostedEvent::ToolResult { .. } => "Thinking…".into(),
            _ => return,
        };
        if self.write(|st| st.sessions.set_doing(&origin.session_id, &doing, 0)) {
            self.changed();
        }
    }

    /// session_command_line's `line` ("/compact", "/compact Keep: …") for a hosted Pi: None for any other session.
    pub(crate) fn pi_session_command(&self, sid: &str, line: &str) -> Option<Result<String, String>> {
        self.hosted_origin(sid).filter(|o| o.harness == "pi" && super::send::is_command(line, "compact"))?;
        Some(self.pi_compact(sid, line))
    }

    /// Pi compacts its conversation, keeping what `line` asks after "/compact". Err when it's mid-turn or Pi turns it
    /// down at once; a refusal after that leaves nothing behind (Pi said no compaction started).
    fn pi_compact(&self, sid: &str, line: &str) -> Result<String, String> {
        let origin = self.hosted_origin(sid).ok_or("that session is gone")?;
        if self.hosted_for(sid).in_turn(sid) {
            return Err("It's working: do this when its turn ends".into());
        }
        self.wake_hosted(&origin)?;
        let keep = line.trim().strip_prefix("/compact").unwrap_or_default().trim();
        let mut body = json!({ "type": "compact" });
        if !keep.is_empty() {
            body["customInstructions"] = json!(keep);
        }
        // The port itself, held by the thread below: asked once the session is picked up at launch, as any request.
        self.hosted_for(sid);
        let port = self.ports.hosted.clone();
        let (tx, said) = std::sync::mpsc::channel();
        let id = sid.to_string();
        // Pi answers once the summary is written, which can take minutes: waited for off this thread.
        std::thread::spawn(move || {
            let _ = tx.send(port.control(&id, body));
        });
        match said.recv_timeout(std::time::Duration::from_millis(REFUSAL_WAIT_MS)) {
            Ok(Err(why)) if !why.starts_with("no answer") => Err(format!("Pi didn't compact: {why}")),
            Ok(Ok(_)) => Ok("Compacted: Pi summarized the conversation to free up context".into()),
            _ => Ok("Compacting: Pi summarizes the conversation to free up context".into()),
        }
    }

    /// `/model provider/id` (or just `id`): Pi switches to it for what follows. Without one, or one Pi doesn't offer:
    /// Err listing what it does.
    fn pi_model(&self, sid: &str, text: &str) -> Result<String, String> {
        let models = self.pi_model_list(sid)?;
        let words: Vec<&str> = text.split_whitespace().collect();
        let offered = || models.iter().map(|m| m.arg.value.as_str()).collect::<Vec<_>>().join(", ");
        let [_, want] = words[..] else { return Err(format!("Choose a model with /model <provider/model>. Pi offers: {}", offered())) };
        let m = models.iter().find(|m| m.arg.value == want).or_else(|| models.iter().find(|m| m.id == want)).ok_or_else(|| format!("Pi doesn't offer {want}. It offers: {}", offered()))?;
        self.hosted_for(sid).control(sid, json!({ "type": "set_model", "provider": m.provider, "modelId": m.id }))?;
        Ok(format!("not sent: Model set to {}", m.arg.value))
    }

    /// The models hosted Pi session `sid` offers, for its "/" menu's /model: asked of Pi, so only while it runs (the
    /// menu doesn't start a resting one). None: it's resting, or didn't say.
    pub(crate) fn pi_models_running(&self, sid: &str) -> Option<Vec<crate::commands::Arg>> {
        if !self.hosted_for(sid).running(sid) {
            return None;
        }
        self.pi_model_list(sid).ok().map(|l| l.into_iter().map(|m| m.arg).collect())
    }

    fn pi_model_list(&self, sid: &str) -> Result<Vec<PiModel>, String> {
        let origin = self.hosted_origin(sid).ok_or("that session is gone")?;
        self.wake_hosted(&origin)?;
        let said = self.hosted_for(sid).control(sid, json!({ "type": "get_available_models" }))?;
        Ok(said["models"].as_array().into_iter().flatten().filter_map(|m| {
            let (provider, id) = (m["provider"].as_str()?, m["id"].as_str()?);
            let value = format!("{provider}/{id}");
            let arg = crate::commands::Arg { label: m["name"].as_str().unwrap_or(id).into(), value, desc: String::new() };
            Some(PiModel { arg, provider: provider.into(), id: id.into() })
        }).collect())
    }
}

/// After a hosted Pi on a machine didn't answer for its "/" menu, this long before opening the menu asks again.
const MENU_RETRY_MS: u64 = 60_000;

/// Each hosted Pi on a machine whose "/" menu is being asked for, or whose last ask got no answer (until when).
enum MenuAsk {
    Asking,
    FailedUntil(u64),
}
static MENU_ASKS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, MenuAsk>>> = std::sync::LazyLock::new(Default::default);

/// A Pi tool call in plain words, as Cue's extension says it (pi/cue.ts `describeTool`).
fn pi_step(name: &str, input: &serde_json::Value) -> String {
    let s = |k: &str| input[k].as_str().unwrap_or_default().to_string();
    let first = |t: String| t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string();
    let cut = |t: String, n: usize| if t.chars().count() > n { t.chars().take(n).collect::<String>() + "…" } else { t };
    let file = |k: &str| s(k).rsplit('/').next().filter(|f| !f.is_empty()).unwrap_or("a file").to_string();
    match name {
        "bash" | "powershell" => format!("Running: {}", cut(first(s("command")), 90)),
        "edit" | "write" => format!("Editing {}", file("path")),
        "read" => format!("Reading {}", file("path")),
        "grep" => format!("Searching: {}", cut(first(s("pattern")), 60)),
        "find" | "ls" => format!("Looking through {}", file("path")),
        n => format!("Using {n}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pi_step_reads_as_its_extension_says_it() {
        use serde_json::json;
        assert_eq!(super::pi_step("bash", &json!({ "command": "\n  cargo test\nmore" })), "Running: cargo test");
        assert_eq!(super::pi_step("edit", &json!({ "path": "src/a/b.rs" })), "Editing b.rs");
        assert_eq!(super::pi_step("read", &json!({})), "Reading a file");
        assert_eq!(super::pi_step("grep", &json!({ "pattern": "x".repeat(70) })), format!("Searching: {}…", "x".repeat(60)));
        assert_eq!(super::pi_step("ls", &json!({ "path": "src" })), "Looking through src");
        assert_eq!(super::pi_step("mcp__linear__find", &json!({})), "Using mcp__linear__find");
    }
}
