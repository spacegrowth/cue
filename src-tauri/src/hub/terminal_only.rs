//! An agent's own commands, in a hosted session (docs/dev/cue-hosted-sessions.md §9, H5). Headless, an agent has none
//! of its terminal interface: sent to it, a command like `/config` does nothing, and Pi and Codex take theirs for a
//! message to the model. So Cue looks at what you send first, and never sends these to the session:
//! - Claude Code's own screens (`/config`, `/login`, `/theme`…: what Claude reports as `terminal_slash_commands`, plus
//!   signing in and its settings, which headless never offers): Cue says to run `claude /config` in a terminal. They
//!   change Claude Code itself, not anything of Cue's, so Cue opens nothing.
//! - Pi's sign-in and settings screens: run Pi in a terminal and type the command there (a command given to Pi as it
//!   starts goes to the model, even in its terminal).
//! - Codex signs in with `codex login` / `codex logout`, run in a terminal.
//! - Codex's `/model` is handled by Cue's picker and saved for subsequent turn/start requests; its `/compact` is
//!   Codex's own request, which Cue makes for it, and `/rename` is Cue's rename (codex_commands.rs).
//! - Pi's `/compact` and `/model` are Pi's own requests, which Cue makes for it, and `/name` is Cue's rename
//!   (pi_commands.rs).
//! - Pi's and Codex's remaining own commands act on the session itself, which a hosted one can't do from here: refused,
//!   saying so, never sent to the model.
//! `/mcp` isn't one of these: Cue shows its own MCP servers list for it (ui/chat/mcp.js).

use super::*;

/// Claude Code's commands that need its terminal whatever it reports: signing in and out, and its own settings
/// screens.
const CLAUDE_ALWAYS: [&str; 9] = ["login", "logout", "config", "theme", "terminal-setup", "doctor", "ide", "vim", "design-login"];
/// What each of `CLAUDE_ALWAYS` does, for the `/` menu: Claude Code's headless list (commands.rs) leaves them out.
const CLAUDE_ALWAYS_DESC: [&str; 9] = [
    "Sign in to Claude Code",
    "Sign out of Claude Code",
    "Claude Code's settings",
    "Change Claude Code's colour theme",
    "Set up the terminal's keys for Claude Code",
    "Check Claude Code's install",
    "Connect Claude Code to your editor",
    "Turn vim keys on or off",
    "Sign in to Claude Design",
];
/// Pi's commands that change Pi itself (its sign-in and settings), not a session: done in Pi in a terminal.
const PI_SCREENS: [&str; 7] = ["login", "logout", "settings", "scoped-models", "hotkeys", "changelog", "trust"];

/// What an agent's own command becomes in a hosted session.
#[derive(Debug, PartialEq)]
pub(crate) enum Own {
    /// Run `line` in a terminal in the session's folder; `then` is what to do there, if anything.
    Terminal { line: String, then: String },
    /// One a hosted session doesn't have: refused, saying so.
    NotHosted,
}

/// What `/name` (with `text`, all of it) is for `harness`, in a hosted session: None for one that goes to it as sent
/// (a skill, an extension's command, one that runs headless). `terminal_only`: what Claude reported at its start.
pub(crate) fn own(harness: &str, name: &str, text: &str, terminal_only: &[String]) -> Option<Own> {
    // Quoted only when it needs to be (`claude /config`, `claude '/model opus'`): it's for you to type.
    let arg = |t: &str| if t.chars().all(|c| c.is_ascii_alphanumeric() || "/-_:".contains(c)) { t.to_string() } else { crate::machines::shq(t) };
    match harness {
        "claude" if CLAUDE_ALWAYS.contains(&name) || terminal_only.iter().any(|n| n == name) => Some(Own::Terminal { line: format!("claude {}", arg(text.trim())), then: String::new() }),
        "pi" if PI_SCREENS.contains(&name) => Some(Own::Terminal { line: "pi --no-session".into(), then: format!("then type {} there", text.trim()) }),
        "pi" if super::pi_commands::PI_RUNS.contains(&name) => None,
        "pi" if crate::commands::pi_builtin(name) => Some(Own::NotHosted),
        "codex" if name == "login" || name == "logout" => Some(Own::Terminal { line: format!("codex {name}"), then: String::new() }),
        "codex" if super::codex_commands::CODEX_RUNS.contains(&name) => None,
        "codex" if crate::commands::codex_builtin(name) => Some(Own::NotHosted),
        _ => None,
    }
}

/// Claude Code's own screens that its headless list of commands leaves out, for the `/` menu: name and what it does.
/// `reported`: what it said only its terminal has (a hosted session's start), shown with no description of its own.
pub(crate) fn claude_screens(reported: &[String]) -> Vec<(String, String)> {
    let always = CLAUDE_ALWAYS.iter().zip(CLAUDE_ALWAYS_DESC).map(|(n, d)| (n.to_string(), d.to_string()));
    let more = reported.iter().filter(|n| !CLAUDE_ALWAYS.contains(&n.as_str())).map(|n| (n.clone(), String::new()));
    always.chain(more).collect()
}

impl Hub {
    /// The commands Claude said only its terminal has, at the session's start.
    pub(crate) fn note_terminal_only(&self, session_id: &str, names: Vec<String>) {
        self.write(|st| st.terminal_only.insert(session_id.to_string(), names));
    }

    /// What Claude reported only its terminal has, for hosted session `session_id`.
    pub(crate) fn reported_terminal_only(&self, session_id: &str) -> Vec<String> {
        self.read(|st| st.terminal_only.get(session_id).cloned()).unwrap_or_default()
    }

    /// What `/name` is in hosted session `session_id`, when it's one of its agent's own (see `own`).
    pub(crate) fn own_command(&self, session_id: &str, name: &str, text: &str) -> Option<Own> {
        let origin = self.hosted_origin(session_id)?;
        own(&origin.harness, name, text, &self.reported_terminal_only(session_id))
    }

    /// `text`, when it's one of a hosted session's agent's own commands: refused, saying what to run in a terminal
    /// instead (Ok, shown in the chat as not sent) or that a hosted session doesn't have it (Err). None: it's an
    /// ordinary message, for the session.
    pub(crate) fn run_own_command(&self, session_id: &str, text: &str) -> Option<Result<String, String>> {
        let name = text.trim().strip_prefix('/')?.split_whitespace().next()?.to_string();
        let o = self.hosted_origin(session_id)?;
        let agent = crate::hosted::Agent::named(&o.harness).map_or("the agent", |a| a.name());
        if o.harness == "codex" && name == "model" {
            return Some(self.codex_model(session_id, text));
        }
        if o.harness == "codex" {
            if let Some(done) = self.codex_own(session_id, &name, text) {
                return Some(done);
            }
        }
        if o.harness == "pi" {
            if let Some(done) = self.pi_own(session_id, &name, text) {
                return Some(done);
            }
        }
        Some(match self.own_command(session_id, &name, text)? {
            Own::NotHosted => Err(format!("/{name} is one of {agent}'s own commands, which a session in Cue doesn't have: Move to terminal to use it")),
            Own::Terminal { line, then } => {
                let then = if then.is_empty() { String::new() } else { format!(", {then}") };
                // "not sent:" tells the chat to show this as it is, not as where the message went.
                Ok(format!("not sent: /{name} is one of {agent}'s own screens, which only its terminal shows. To use it, run {line} in a terminal {}{then}", where_to_run(&o)))
            }
        })
    }

    /// Models from this session's Codex, including all picker-visible pages.
    pub(crate) fn codex_models(&self, sid: &str) -> Result<Vec<crate::commands::Arg>, String> {
        let origin = self.hosted_origin(sid).ok_or("that session is gone")?;
        self.wake_hosted(&origin)?;
        let mut models = vec![];
        let mut cursor = Value::Null;
        loop {
            let page = self.hosted().control(sid, json!({ "method": "model/list", "params": { "limit": 100, "cursor": cursor, "includeHidden": false } }))?;
            let data = page["data"].as_array().ok_or("Codex returned no model list")?;
            for model in data {
                if model["hidden"] == true {
                    continue;
                }
                let Some(value) = model["model"].as_str().filter(|m| !m.is_empty()) else { continue };
                models.push(crate::commands::Arg {
                    value: value.into(),
                    label: model["displayName"].as_str().unwrap_or(value).into(),
                    desc: model["description"].as_str().unwrap_or_default().into(),
                });
            }
            let next = page.get("nextCursor").cloned().unwrap_or(Value::Null);
            if next.is_null() {
                break;
            }
            if next == cursor {
                return Err("Codex repeated its model-list cursor".into());
            }
            cursor = next;
        }
        Ok(models)
    }

    fn codex_model(&self, sid: &str, text: &str) -> Result<String, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let models = self.codex_models(sid)?;
        if words.len() != 2 {
            return Err(format!("Choose a model with /model <model>. Available: {}", models.iter().map(|m| m.value.as_str()).collect::<Vec<_>>().join(", ")));
        }
        let model = words[1];
        if !models.iter().any(|m| m.value == model) {
            return Err(format!("Codex hasn't offered model {model}. Choose one from /model."));
        }
        crate::config::remember(&format!("codex_models.{sid}"), json!(model))?;
        Ok(format!("not sent: Model set to {model} for subsequent turns"))
    }
}

/// Where to run it: the session's folder, and its machine when it's on one.
fn where_to_run(o: &Origin) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if o.machine.is_empty() {
        let dir = o.cwd.strip_prefix(&home).filter(|r| !home.is_empty() && (r.is_empty() || r.starts_with('/'))).map_or(o.cwd.clone(), |r| format!("~{r}"));
        return format!("in {dir}");
    }
    format!("in {} on {}", o.cwd, crate::machines::display_name(&o.machine))
}

#[cfg(test)]
mod tests {
    use super::{own, Own};

    fn terminal(line: &str, then: &str) -> Option<Own> {
        Some(Own::Terminal { line: line.into(), then: then.into() })
    }

    #[test]
    fn claude_codes_screens_open_in_a_terminal_and_its_headless_commands_go_to_it() {
        assert_eq!(own("claude", "config", "/config", &[]), terminal("claude /config", ""));
        assert_eq!(own("claude", "login", "/login", &[]), terminal("claude /login", ""));
        assert_eq!(own("claude", "design-login", "/design-login", &[]), terminal("claude /design-login", ""), "its browser sign-in needs a terminal too");
        assert_eq!(own("claude", "statusline", "/statusline", &["statusline".into()]), terminal("claude /statusline", ""), "what Claude reported at start");
        assert_eq!(own("claude", "compact", "/compact", &[]), None);
    }

    #[test]
    fn claude_codes_screens_are_in_the_menu_with_what_it_reported_and_none_twice() {
        let s = super::claude_screens(&["statusline".into(), "config".into()]);
        let names: Vec<&str> = s.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"login") && names.contains(&"config") && names.contains(&"statusline"));
        assert_eq!(names.iter().filter(|n| **n == "config").count(), 1);
        assert!(s.iter().find(|(n, _)| n == "login").is_some_and(|(_, d)| !d.is_empty()));
        assert!(s.iter().find(|(n, _)| n == "design-login").is_some_and(|(_, d)| d == "Sign in to Claude Design"), "in the / menu, said plainly");
    }

    #[test]
    fn pis_sign_in_and_settings_open_pi_in_a_terminal_its_session_commands_are_refused_and_extensions_go_through() {
        assert_eq!(own("pi", "login", "/login anthropic", &[]), terminal("pi --no-session", "then type /login anthropic there"));
        assert_eq!(own("pi", "settings", "/settings", &[]), terminal("pi --no-session", "then type /settings there"));
        assert_eq!(own("pi", "compact", "/compact", &[]), None, "Cue makes Pi's own request (pi_commands.rs)");
        assert_eq!(own("pi", "model", "/model openai/gpt-5", &[]), None);
        assert_eq!(own("pi", "tree", "/tree", &[]), Some(Own::NotHosted), "never sent to the model as a message");
        assert_eq!(own("pi", "plan:mode", "/plan:mode", &[]), None, "an extension's command runs in the session");
    }

    #[test]
    fn codex_signs_in_with_its_own_program_and_its_session_commands_are_refused() {
        assert_eq!(own("codex", "login", "/login", &[]), terminal("codex login", ""));
        assert_eq!(own("codex", "logout", "/logout", &[]), terminal("codex logout", ""));
        assert_eq!(own("codex", "model", "/model", &[]), None);
        assert_eq!(own("codex", "compact", "/compact", &[]), None, "Codex's own request (codex_commands.rs)");
        assert_eq!(own("codex", "rename", "/rename x", &[]), None, "Cue's rename");
        assert_eq!(own("codex", "fork", "/fork", &[]), Some(Own::NotHosted), "never sent to the model as a message");
        assert_eq!(own("codex", "fix-tests", "/fix-tests", &[]), None);
    }
}
