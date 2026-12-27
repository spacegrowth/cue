//! Steps held while you're away: on a Desk with Away on, a session's Ask me before step (a delete, a push, a release)
//! doesn't stop it on a card. It's noted here and the session is told it's held and to carry on; the Desk lists each
//! held step under Waiting on you with Allow and No. Once you've answered a session's oldest ones, it's sent them in
//! the order it asked: what you allowed to run exactly as it wrote it, what you said no to. The run that follows is
//! let through once (its own command, by the same session); nothing held runs before that.
//! Kept in config.json (`desk.held`: [{ id, desk, sid, tool, command, input, kinds, at, answer, sent }]), so a restart
//! keeps them.

use crate::desk::hub::prelude::*;

const KEY: &str = "desk.held";

/// What the session is told when its step is held.
pub(crate) const HELD_WORDS: &str = "Held for the owner while they're away (Ask me before): Cue lists this step for them. You'll be told once they answer; if they allow it, run exactly the same command then. Don't get round it or try another way. Carry on with the rest of your work.";

fn all() -> Vec<Value> {
    crate::config::load().pointer("/desk/held").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn update<R>(f: impl FnOnce(&mut Vec<Value>) -> R) -> Result<R, String> {
    crate::config::update_with(KEY, |c| {
        let mut list = c.pointer("/desk/held").and_then(Value::as_array).cloned().unwrap_or_default();
        let r = f(&mut list);
        Ok((Some(Value::Array(list)), r))
    })
}

/// The words of a tool call that say what it does: a shell command's text, else the whole input.
fn command_of(tool_input: &Value) -> String {
    tool_input.get("command").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| tool_input.to_string())
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// How long a step you allowed waits for its session to run it.
const PASS_LASTS_MS: u64 = 24 * 60 * 60_000;

/// When held step `h` was answered (one answered before that was noted: when it was asked).
fn answered_at(h: &Value) -> u64 {
    h.get("answered_at").or_else(|| h.get("at")).and_then(Value::as_u64).unwrap_or(0)
}

/// What a held step does, in plain words.
pub(crate) fn plain(kinds: &[String]) -> String {
    let mut out: Vec<&str> = vec![];
    for k in kinds {
        let w = match k.as_str() {
            "data" => "delete files",
            "main" | "push" => "push",
            "release" => "release",
            _ => continue,
        };
        if !out.contains(&w) {
            out.push(w);
        }
    }
    if out.is_empty() {
        return "run a step you asked to approve".into();
    }
    if out.len() == 1 {
        return out[0].to_string();
    }
    format!("{} and {}", out[..out.len() - 1].join(", "), out[out.len() - 1])
}

/// A reply already given: the guard's connection gets it at once.
pub(crate) fn given(behavior: &str, message: Option<&str>) -> oneshot::Receiver<Reply> {
    let (tx, rx) = oneshot::channel();
    let _ = tx.send(Reply::Decision(Decision { behavior: behavior.into(), message: message.map(str::to_string), ..Default::default() }));
    rx
}

/// The Desk session `sid` is on whose Away is in force now, if any.
fn away_desk(st: &Store, sid: &str) -> Option<String> {
    let desks: Vec<String> = st.desk.lead.keys().cloned().collect();
    desks.into_iter().find(|d| crate::desk::hub::away::away::away_in_force(st, d) && crate::desk::hub::away::away::on_desk(st, d, sid))
}

/// `state.desk.projects[i].held`: Desk `desk`'s steps not answered yet, oldest first.
pub(crate) fn held_view(st: &Store, desk: &str) -> Value {
    let list: Vec<Value> = all()
        .into_iter()
        .filter(|h| str_of(h, "desk") == desk && str_of(h, "answer").is_empty())
        .map(|h| {
            let sid = str_of(&h, "sid");
            let who = st.sessions.get(sid).map(crate::desk::hub::core::desk::shown_name).unwrap_or_default();
            let kinds: Vec<String> = h.get("kinds").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
            json!({ "id": h["id"], "sid": sid, "who": who, "what": plain(&kinds), "command": h["command"], "at": h["at"] })
        })
        .collect();
    Value::Array(list)
}

/// Steps held for sessions `sids` not answered yet: (id, its kinds), oldest first (#1293).
pub(crate) fn unanswered_of(sids: &[&str]) -> Vec<(String, Vec<String>)> {
    all()
        .into_iter()
        .filter(|h| sids.contains(&str_of(h, "sid")) && str_of(h, "answer").is_empty())
        .map(|h| {
            let kinds = h.get("kinds").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
            (str_of(&h, "id").to_string(), kinds)
        })
        .collect()
}

/// The same with each one's command: (id, its kinds, its command), for your yes to its session (#2009).
pub(crate) fn unanswered_with_commands(sids: &[&str]) -> Vec<(String, Vec<String>, String)> {
    let commands: Vec<(String, String)> = all().into_iter().map(|h| (str_of(&h, "id").to_string(), str_of(&h, "command").to_string())).collect();
    unanswered_of(sids).into_iter().map(|(id, kinds)| {
        let command = commands.iter().find(|(i, _)| *i == id).map(|(_, c)| c.clone()).unwrap_or_default();
        (id, kinds, command)
    }).collect()
}

impl Hub {
    /// Session `sid`'s step, let through on a yes you already gave: its id, or None.
    fn yes_given(&self, sid: &str, tool_name: &str, tool_input: &Value, kinds: &[String]) -> Option<String> {
        // You said yes to this session's release: its push and publish (and a run again) go ahead (#1296).
        if self.write(|st| crate::hub::said_yes::stands(st, sid, kinds)) {
            self.write(|st| crate::hub::said_yes::note(st, sid, tool_name, tool_input));
            return Some(format!("release-yes-{}", now_ms()));
        }
        // You said yes to this step in the lead's chat before it was tried, and the lead passed it on (#2009).
        self.desk_yes_ahead(sid, tool_name, tool_input, kinds).then(|| format!("yes-ahead-{}", now_ms()))
    }

    /// Ask me before's step from `origin`, held instead of asked: let through when you allowed this very command
    /// (once), held when its Desk is away. None: asked as usual on a card.
    pub(crate) fn held_guard(&self, origin: &Origin, tool_name: &str, tool_input: &Value, kinds: &[String]) -> Option<(String, oneshot::Receiver<Reply>)> {
        let sid = origin.session_id.clone();
        let command = command_of(tool_input);
        if let Some(id) = self.yes_given(&sid, tool_name, tool_input, kinds) {
            return Some((id, given("allow", None)));
        }
        // You allowed it and the session was told to run it: this run is it.
        let allowed = update(|list| {
            // A pass never used (the session ran something else, or ended) doesn't wait for ever (#1297): a day on,
            // the same command asks again.
            let now = now_ms();
            list.retain(|h| !(str_of(h, "answer") == "allow" && now.saturating_sub(answered_at(h)) > PASS_LASTS_MS));
            let pos = list.iter().position(|h| str_of(h, "sid") == sid && str_of(h, "command") == command && str_of(h, "answer") == "allow" && h.get("sent").and_then(Value::as_bool).unwrap_or(false))?;
            Some(list.remove(pos))
        });
        match allowed {
            Ok(Some(h)) => {
                // It runs now: your yes answers the agent's own ask about it too (hub/said_yes.rs, #1219).
                self.write(|st| crate::hub::said_yes::note(st, &sid, tool_name, tool_input));
                self.changed();
                return Some((str_of(&h, "id").to_string(), given("allow", None)));
            }
            Ok(None) => {}
            Err(e) => eprintln!("cue: couldn't read the held steps: {e}"),
        }
        let now = now_ms();
        let desk = self.read(|st| away_desk(st, &sid))?;
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = format!("held-{now}-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let entry = json!({ "id": id, "desk": desk, "sid": sid, "tool": tool_name, "command": command, "input": tool_input, "kinds": kinds, "at": now, "answer": "", "sent": false });
        let held = update(|list| {
            // Asked again before you answered: the one already held stands.
            if let Some(h) = list.iter().find(|h| str_of(h, "sid") == sid && str_of(h, "command") == command && str_of(h, "answer").is_empty()) {
                return (str_of(h, "id").to_string(), None);
            }
            list.push(entry.clone());
            (id.clone(), Some(entry))
        });
        // Noted for the stretch's history too (#416), which outlives this list.
        if let Ok((_, Some(e))) = &held {
            let who = self.read(|st| st.sessions.get(&sid).map(crate::desk::hub::core::desk::shown_name).unwrap_or_default());
            crate::desk::hub::away::away_log::note_held(e, &who);
        }
        let held = held.map(|(id, _)| id);
        let id = match held {
            Ok(id) => id,
            // Not saved: the usual card, so it isn't lost.
            Err(e) => {
                eprintln!("cue: couldn't hold a step: {e}");
                return None;
            }
        };
        self.changed();
        Some((id, given("deny", Some(&crate::owner::in_prompt(HELD_WORDS)))))
    }

    /// Your answer to held step `id`: `allow` or not. Then each session whose oldest held steps are all answered is
    /// sent them, in the order it asked.
    pub(crate) fn desk_held_answer(&self, id: &str, allow: bool) -> Result<(), String> {
        let found = update(|list| {
            let h = list.iter_mut().find(|h| str_of(h, "id") == id && str_of(h, "answer").is_empty())?;
            h["answer"] = json!(if allow { "allow" } else { "no" });
            h["answered_at"] = json!(now_ms());
            Some(h.clone())
        })?;
        let h = found.ok_or("that step was already answered or isn't held any more")?;
        crate::desk::hub::away::away_log::note_held(&h, "");
        self.desk_held_note(&h, allow);
        let sid = str_of(&h, "sid").to_string();
        // A yes to a release's step stands for the rest of that release (#1296).
        let kinds: Vec<String> = h.get("kinds").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
        if allow {
            self.write(|st| {
                if crate::hub::said_yes::releasing(st, &sid, &kinds) {
                    crate::hub::said_yes::stand(st, &sid);
                }
            });
        }
        self.held_release(&sid);
        self.changed();
        Ok(())
    }

    /// Your answer to held step `h` noted on its Desk, on the item its session holds (#1982): the lead sees a step went
    /// ahead on your Allow. Unseen, a delete you allowed just after the lead told the session to wait read as Cue
    /// letting it through on the lead's answer.
    fn desk_held_note(&self, h: &Value, allow: bool) {
        let (desk, sid) = (str_of(h, "desk").to_string(), str_of(h, "sid").to_string());
        let kinds: Vec<String> = h.get("kinds").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let (verb, step) = (if allow { "allowed" } else { "said no to" }, plain(&kinds));
        let command = crate::desk::hub::stall::unstick::quoted(str_of(h, "command"));
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        self.write(|st| {
            let item = st.desk.items.iter().find(|i| i.project == desk && i.state != "done" && i.holder.as_ref().is_some_and(|o| o.sid == sid || o.lead_sid == sid)).map(|i| i.id.clone());
            let words = match &item {
                Some(id) => format!("You {verb} #{id}'s held step to {step}: {command}"),
                None => format!("You {verb} a held step to {step}: {command}"),
            };
            crate::desk::hub::turn::route::decide(st, &desk, item, "You", "", &words, "held while away", now_ms(), &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
                d.act = if allow { "allow".into() } else { String::new() };
            }
        });
        self.desk_done(fx);
    }

    /// Session `sid`'s oldest held steps, as long as each is answered: sent to it in one message, in order. What you
    /// allowed stays as a one-time pass for its run; what you said no to is dropped.
    fn held_release(&self, sid: &str) {
        let ready = update(|list| {
            let mut ready: Vec<Value> = vec![];
            for h in list.iter_mut().filter(|h| str_of(h, "sid") == sid && !h.get("sent").and_then(Value::as_bool).unwrap_or(false)) {
                if str_of(h, "answer").is_empty() {
                    break;
                }
                h["sent"] = json!(true);
                ready.push(h.clone());
            }
            list.retain(|h| !(str_of(h, "sid") == sid && str_of(h, "answer") == "no" && h.get("sent").and_then(Value::as_bool).unwrap_or(false)));
            ready
        });
        let ready = match ready {
            Ok(r) if !r.is_empty() => r,
            Ok(_) => return,
            Err(e) => {
                eprintln!("cue: couldn't release held steps: {e}");
                return;
            }
        };
        let words = release_words(&ready);
        // Answers it waits on: work, so it's started for them if it rests (a Desk notice wouldn't be, #1344). Yours:
        // a request of yours, so its reply answers you (#1534).
        self.your_answer(sid, &words, &words);
        if let Err(e) = self.tell(sid, &words, crate::sessions::Kind::Answer) {
            eprintln!("cue: couldn't tell {sid} the owner's answers to its held steps: {e}");
        }
    }
}

/// What a session is told once you've answered its held steps `ready` (oldest first). Your name goes in Cue's own
/// words only: each command stays word for word, or the run of it wouldn't match what you allowed (#655).
fn release_words(ready: &[Value]) -> String {
    let mut out = crate::owner::in_prompt("The owner answered the steps held while they were away (Ask me before), in the order you asked:\n");
    for (n, h) in ready.iter().enumerate() {
        let verdict = if str_of(h, "answer") == "allow" { "ALLOWED: run it now, exactly as written" } else { "NO: don't run it" };
        out.push_str(&format!("{}. {verdict}:\n{}\n", n + 1, str_of(h, "command")));
    }
    let allowed = ready.iter().filter(|h| str_of(h, "answer") == "allow").count();
    if allowed > 0 {
        out.push_str("Run the allowed ones in this order, one at a time, each only if the one before it worked. If the situation has changed so one no longer makes sense, don't run it: say why.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{plain, release_words};
    use serde_json::json;

    #[test]
    fn held_steps_read_in_plain_words() {
        assert_eq!(plain(&["data".into()]), "delete files");
        assert_eq!(plain(&["main".into(), "push".into()]), "push");
        assert_eq!(plain(&["push".into(), "release".into(), "data".into()]), "push, release and delete files");
    }

    #[test]
    fn the_session_is_told_its_steps_in_order() {
        let w = release_words(&[json!({ "command": "rm -rf build", "answer": "allow" }), json!({ "command": "git push", "answer": "no" })]);
        let (a, b) = (w.find("rm -rf build").unwrap(), w.find("git push").unwrap());
        assert!(a < b && w.contains("1. ALLOWED") && w.contains("2. NO"), "{w}");
    }

    #[test]
    fn a_command_keeps_the_owner_word_for_word() {
        crate::owner::test_name::set(Some("Robin"));
        let cmd = "git commit -m 'Ask the owner first'";
        let w = release_words(&[json!({ "command": cmd, "answer": "allow" })]);
        crate::owner::test_name::set(None);
        assert!(w.starts_with("Robin answered") && w.contains(cmd), "{w}");
    }
}
