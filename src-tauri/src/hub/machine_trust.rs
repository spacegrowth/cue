//! Claude Code's own trust of a folder on a machine (#1196). Hosted there it never asks "Do you trust the files in this
//! folder?" (no terminal), and until a folder is trusted there Claude Code doesn't take the project's own settings, so
//! the commands the project allows ask every time. When Cue starts a Claude Code session on a machine in a folder Claude
//! Code there doesn't trust, it asks you once, on a card in that session: Trust marks it trusted there (in the machine's
//! ~/.claude.json, as Claude Code's own "Yes, I trust this folder" would), and nothing restarts; Not now is kept for
//! that folder (Settings `hosted.trust_not_now`), so it isn't asked again.
//!
//! Which folder: the one Claude Code itself looks up when it runs headless (#1197). For a folder in git that's the
//! project's main folder, also for a Desk copy (a worktree) of it; otherwise the folder itself. A folder above it being
//! trusted doesn't count, nor does the copy's own path: Claude Code then still ignores the project's allow rules, and
//! cd, git status and the like ask every time.

use super::{asks, Hub, NewAsk};
use crate::model::{Decision, Origin};
use serde_json::{json, Value};

/// What marks the card, in its tool_input: { machine, dir }.
const KEY: &str = "machine_trust";
pub(crate) const TRUST: &str = "Trust";
pub(crate) const NOT_NOW: &str = "Not now";

/// Card `i` is Cue's own Trust this folder? card: nothing of the agent's waits on it.
pub(crate) fn is_trust_card(i: &crate::model::Item) -> bool {
    // A Desk's question about trusting its lead's folder on a machine (desk/hub/lead/lead_trust.rs) is Cue's too.
    i.tool_input.get(KEY).is_some_and(Value::is_object) || i.tool_input.get(crate::desk::hub::lead::lead_trust::KEY).is_some_and(Value::is_object)
}

/// Card `i` holds nothing of its session's (#2181): a Desk card in a lead's chat (an ASK line, Cue's Yes / No) or Cue's
/// own Trust card. The session is at its prompt with it open, and Cue's words to it never answer it.
pub(crate) fn holds_nothing(i: &crate::model::Item) -> bool {
    i.desk || is_trust_card(i)
}

/// Session `sid` is asking you only on Cue's own Trust card: its turn ended with it open (turn_end.rs), so it isn't at
/// work, and a Desk holder's DONE said then goes ahead (desk/hub/core/desk.rs `at_work`).
pub(crate) fn waits_only_on_trust(st: &super::Store, sid: &str) -> bool {
    let mut open = st.items.iter().filter(|i| i.kind != "waiting" && i.origin.session_id == sid).peekable();
    open.peek().is_some() && open.all(is_trust_card)
}

impl Hub {
    /// Session `origin` started on a machine: asks you about its folder when Claude Code there doesn't trust it, you
    /// haven't said Not now for it, and it isn't being asked already. Reads the machine: called off the start's path.
    pub(crate) fn machine_trust_check(&self, origin: &Origin) {
        let (machine, dir) = (origin.machine.as_str(), origin.cwd.as_str());
        if machine.is_empty() || origin.harness != "claude" || not_now(&crate::config::load(), machine, dir) || self.machine_trust_asking(machine, dir) {
            return;
        }
        let Some(m) = crate::machines::get(machine) else { return };
        match read_config(&m.host, dir) {
            // Inside the folder you trust on that machine (machines/settings.rs): marked trusted, no card.
            Ok(r) if !r.trusted() && crate::machines::settings::trusted_root(&m).is_some_and(|root| crate::machines::settings::within(&root, &r.key)) => {
                if let Err(e) = write_trust(&m.host, &r.key) {
                    self.machine_trust_ask(&origin.session_id, machine, &r.key, &format!("Couldn't mark it trusted: {e}. "));
                }
            }
            // Asked about the folder Claude Code looks up: a project's Desk copies share one card and one answer.
            Ok(r) if !r.trusted() && (r.key == r.dir || !(not_now(&crate::config::load(), machine, &r.key) || self.machine_trust_asking(machine, &r.key))) => {
                self.machine_trust_ask(&origin.session_id, machine, &r.key, "")
            }
            Ok(_) => {}
            Err(e) => eprintln!("cue: couldn't read Claude Code's trust of {dir} on {machine}: {e}"),
        }
    }

    /// You said yes to moving a Desk's lead to `machine`, trusting `dir` there (desk/hub/lead/lead_trust.rs): that one
    /// yes covers Claude Code's own trust of that folder on that machine too, marked here just before that move's lead
    /// starts, so it isn't asked a second time. Never called without that yes, nor for another folder or machine.
    pub(crate) fn machine_trust_for_move(&self, machine: &str, dir: &str) -> Result<(), String> {
        let m = crate::machines::get(machine).ok_or_else(|| format!("{machine} isn't one of your machines"))?;
        write_trust(&m.host, dir)
    }

    /// Whether a card about `dir` on `machine` is open already (two sessions started there at once).
    fn machine_trust_asking(&self, machine: &str, dir: &str) -> bool {
        self.read(|st| st.items.iter().any(|i| i.status == "pending" && i.tool_input[KEY]["machine"] == machine && i.tool_input[KEY]["dir"] == dir))
    }

    /// The card, in session `sid`'s chat. `why`: what went wrong the last time, said first.
    fn machine_trust_ask(&self, sid: &str, machine: &str, dir: &str, why: &str) {
        let Some(origin) = self.session_origin(sid) else { return };
        let name = crate::machines::display_name(machine);
        let options = json!([
            { "label": TRUST, "description": format!("Claude Code on {name} trusts {dir}, as its own “Yes, I trust this folder” would: the commands this project allows run there without asking. Nothing restarts.") },
            { "label": NOT_NOW, "description": "Not asked again for this folder. Its sessions keep asking before those commands." },
        ]);
        let question = format!("{why}Trust this folder on {name}?");
        let input = json!({ "questions": [{ "question": question, "header": "", "options": options, "multiSelect": false }], KEY: { "machine": machine, "dir": dir } });
        let before = self.read(|st| st.sessions.state(sid));
        let ask = NewAsk { kind: "question".into(), tool_name: "AskUserQuestion".into(), tool_input: input, suggestions: Value::Null, context: vec![], agent_id: String::new() };
        let _ = self.add_ask(origin.clone(), ask);
        // Cue asks, not the agent: the session goes on as it was (at work, or at its prompt).
        if let Some(state) = before.filter(|s| !s.is_empty() && s != "deciding") {
            self.write(|st| st.sessions.mark(&origin, &state, None));
            self.changed();
        }
    }

    /// Card `id` answered with `d`: Trust marks the folder trusted on the machine (off this thread), Not now is kept.
    /// False for any other card.
    pub(crate) fn machine_trust_answered(&self, id: &str, d: &Decision) -> bool {
        let Some((sid, about)) = self.read(|st| st.items.iter().find(|i| i.id == id && i.status == "pending").and_then(|i| i.tool_input.get(KEY).filter(|v| v.is_object()).map(|v| (i.origin.session_id.clone(), v.clone())))) else { return false };
        let (machine, dir) = (about["machine"].as_str().unwrap_or("").to_string(), about["dir"].as_str().unwrap_or("").to_string());
        let answer = d.answers.as_ref().and_then(|a| a.as_object()).and_then(|a| a.values().next()).and_then(|v| v.as_str()).map(|a| crate::desk::parse::plain_choice(a).to_string());
        let answer = if d.behavior == "deny" { None } else { answer };
        self.close_trust_card(id, &sid, &format!("answered: {}", answer.as_deref().unwrap_or("no")));
        match answer.as_deref() {
            Some(TRUST) => self.later(0, move |h| {
                let done = crate::machines::get(&machine).ok_or_else(|| format!("{machine} isn't one of your machines")).and_then(|m| write_trust(&m.host, &dir));
                if let Err(e) = done {
                    h.machine_trust_ask(&sid, &machine, &dir, &format!("Couldn't mark it trusted: {e}. "));
                }
            }),
            Some(NOT_NOW) => {
                if let Err(e) = remember_not_now(&machine, &dir) {
                    eprintln!("cue: couldn't keep Not now for {dir} on {machine}: {e}");
                }
            }
            // Your own words, or the card closed: asked again with the folder's next session.
            _ => {}
        }
        true
    }

    /// The card to History. It was Cue's, not the agent's: a session at work or one that asked meanwhile is put back as
    /// any answered card puts it (`finish`), and one whose turn ended with the card open (turn_end.rs sets `at_prompt`)
    /// goes back to its prompt; one at its prompt, or stopped, stays as it is.
    pub(crate) fn close_trust_card(&self, id: &str, sid: &str, outcome: &str) {
        let state = self.read(|st| st.sessions.state(sid));
        if matches!(state.as_deref(), Some("working" | "deciding")) {
            // At work again since its turn ended at the card: answered, it goes on at work.
            if state.as_deref() == Some("working") {
                self.write(|st| {
                    if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                        it.at_prompt = false;
                    }
                });
            }
            return self.finish(id, "answered", outcome);
        }
        let filed = self.write(|st| {
            st.waiters.remove(id);
            let pos = st.items.iter().position(|i| i.id == id)?;
            let it = st.items.remove(pos);
            Some(asks::filed(st, it, "answered", outcome))
        });
        if let Some(answered) = filed {
            self.save_answered_with_draw(answered);
        }
        self.changed();
    }
}

/// Claude Code's config on a machine, as read for folder `dir` there.
struct Read {
    /// The folder Claude Code keeps trust under for it there: its git project's main folder (a worktree's too), else
    /// its real path.
    key: String,
    /// The folder as Cue named it.
    dir: String,
    /// Where the config is (`$CLAUDE_CONFIG_DIR/.claude.json`, else ~/.claude.json).
    file: String,
    /// Its size in bytes (0: none), to write it only if unchanged since.
    size: u64,
    /// What it says: Null when there's none, None when it can't be read as JSON.
    config: Option<Value>,
}

impl Read {
    /// Trusted there, as headless Claude Code reads it: `key` itself, never a folder above it. A config Cue can't read
    /// counts as trusted (no false alarm).
    fn trusted(&self) -> bool {
        match &self.config {
            None => true,
            Some(c) => c["projects"][&self.key]["hasTrustDialogAccepted"] == json!(true),
        }
    }
}

/// What finds the folder Claude Code keeps trust under, from inside the folder: git's shared folder's parent when it's
/// a `.git` (the main folder, for a worktree too), else the top of the work tree, else the folder itself.
const TRUST_KEY: &str = r#"k=; c=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) && case "$c" in */.git) k=$(cd "${c%/.git}" 2>/dev/null && pwd -P) ;; esac; [ -n "$k" ] || k=$(git rev-parse --show-toplevel 2>/dev/null) || k=; [ -n "$k" ] || k=$(pwd -P); printf '%s\n' "$k";"#;

/// Reads Claude Code's config on `host` for folder `dir`.
fn read_config(host: &str, dir: &str) -> Result<Read, String> {
    let script = format!(
        "cd {} 2>/dev/null || {{ echo NODIR; exit 0; }}; {TRUST_KEY} f=\"${{CLAUDE_CONFIG_DIR:-$HOME}}/.claude.json\"; printf '%s\\n' \"$f\"; {{ wc -c < \"$f\"; }} 2>/dev/null || echo 0; cat \"$f\" 2>/dev/null; true",
        crate::machines::remote_dir(dir)
    );
    parse_read(dir, &crate::machines::run(host, &script)?)
}

/// `read_config`'s answer: the folder trust is kept under, the file, its size, then the file itself.
fn parse_read(dir: &str, said: &str) -> Result<Read, String> {
    let mut parts = said.splitn(4, '\n');
    let key = parts.next().unwrap_or("").trim().to_string();
    if key == "NODIR" || key.is_empty() {
        return Err(format!("{dir} isn't a folder there"));
    }
    let file = parts.next().unwrap_or("").trim().to_string();
    let size = parts.next().unwrap_or("").trim().parse().unwrap_or(0);
    let text = parts.next().unwrap_or("");
    let config = if text.trim().is_empty() { Some(Value::Null) } else { serde_json::from_str(text).ok() };
    Ok(Read { key, dir: dir.trim_end_matches('/').to_string(), file, size, config })
}

/// `config` with `real` (a `Read`'s key) marked trusted, its other settings as they were.
fn trusted_config(config: &Value, real: &str) -> Value {
    let mut c = if config.is_object() { config.clone() } else { json!({}) };
    if !c["projects"].is_object() {
        c["projects"] = json!({});
    }
    if !c["projects"][real].is_object() {
        c["projects"][real] = json!({});
    }
    c["projects"][real]["hasTrustDialogAccepted"] = json!(true);
    c
}

/// Marks `dir` trusted in Claude Code's config on `host`: read, changed, and written whole in place of it (a file
/// beside it, moved over it), only if it's the size it was when read; Claude Code there may be writing it too, so
/// read again then, a few times.
fn write_trust(host: &str, dir: &str) -> Result<(), String> {
    for _ in 0..3 {
        let r = read_config(host, dir)?;
        let Some(config) = &r.config else { return Err("Claude Code's settings there aren't readable".into()) };
        if r.trusted() {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&trusted_config(config, &r.key)).map_err(|e| e.to_string())?;
        let script = format!(
            "f={}; g=$(readlink -f \"$f\" 2>/dev/null) && [ -n \"$g\" ] && f=\"$g\"; n=$({{ wc -c < \"$f\"; }} 2>/dev/null || echo 0); [ \"$n\" -eq {} ] || {{ echo CHANGED; exit 0; }}; umask 077; t=\"$f.cue-trust.$$\"; cat > \"$t\" && mv -f \"$t\" \"$f\" && echo WROTE",
            crate::machines::shq(&r.file),
            r.size
        );
        let said = crate::machines::run_with_input(host, &script, &text)?;
        if said.contains("WROTE") {
            return Ok(());
        }
    }
    Err("Claude Code there kept changing its settings".into())
}

/// You said Not now for `dir` on `machine`: kept in Settings.
fn remember_not_now(machine: &str, dir: &str) -> Result<(), String> {
    let key = format!("{machine}:{}", dir.trim_end_matches('/'));
    crate::config::update_with("hosted.trust_not_now", |c| {
        let mut all = not_now_list(c);
        if !all.contains(&key) {
            all.push(key);
        }
        Ok((Some(json!(all)), ()))
    })
}

fn not_now_list(c: &Value) -> Vec<String> {
    c.pointer("/hosted/trust_not_now").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

fn not_now(c: &Value, machine: &str, dir: &str) -> bool {
    not_now_list(c).contains(&format!("{machine}:{}", dir.trim_end_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machines_config_is_read_with_its_real_path_size_and_trust() {
        let said = "/srv/real/app\n/home/u/.claude.json\n  57\n{\"projects\":{\"/srv/real/app\":{\"hasTrustDialogAccepted\":true}}}\n";
        let r = parse_read("/srv/app/", said).unwrap();
        assert_eq!((r.key.as_str(), r.dir.as_str(), r.file.as_str(), r.size), ("/srv/real/app", "/srv/app", "/home/u/.claude.json", 57));
        assert!(r.trusted());
        // Headless Claude Code takes neither a folder above nor the path Cue named (#1197): those still ask.
        let above = parse_read("/srv/app", "/srv/real/app\n/f\n9\n{\"projects\":{\"/srv/real\":{\"hasTrustDialogAccepted\":true},\"/srv/app\":{\"hasTrustDialogAccepted\":true}}}").unwrap();
        assert!(!above.trusted(), "only the folder Claude Code looks up counts");
        let none = parse_read("/srv/app", "/srv/app\n/home/u/.claude.json\n0\n").unwrap();
        assert!(!none.trusted(), "no config: Claude Code never trusted anything there");
        assert!(parse_read("/srv/app", "/srv/app\n/f\n9\n{not json").unwrap().trusted(), "unreadable: no false alarm");
        assert!(parse_read("/srv/app", "NODIR\n").is_err());
    }

    #[test]
    fn trusting_keeps_the_rest_of_claude_codes_settings() {
        let was = json!({ "theme": "dark", "projects": { "/srv/app": { "allowedTools": ["x"], "hasTrustDialogAccepted": false }, "/other": {} } });
        let now = trusted_config(&was, "/srv/app");
        assert_eq!(now["theme"], "dark");
        assert_eq!(now["projects"]["/srv/app"], json!({ "allowedTools": ["x"], "hasTrustDialogAccepted": true }));
        assert_eq!(now["projects"]["/other"], json!({}));
        assert_eq!(trusted_config(&Value::Null, "/a"), json!({ "projects": { "/a": { "hasTrustDialogAccepted": true } } }));
    }
}
