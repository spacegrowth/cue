//! A short talk with Codex's app server (`codex app-server`, JSON-RPC 2.0 over JSON lines) apart from any session:
//! started where a session would run (this Mac through your login shell, or a machine over SSH, in the environment
//! its agents start in there), set up (`initialize`), asked what's wanted, and ended. + New's Model row reads Codex's
//! models this way (codex_models.rs), and "By the way" asks a throwaway fork of a Codex conversation (btw_codex.rs).
//! Codex answers a request only while its input stays open, so a one-shot shell line piping requests in won't do.

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// What every step says when the talk's time ran out: the caller says which step that was.
pub(crate) const TOO_LONG: &str = "Codex took too long";

/// A running `codex app-server` and what it has said that hasn't been read yet. Ended when dropped.
pub(crate) struct Once {
    child: Child,
    input: ChildStdin,
    said: Receiver<Value>,
    next: u64,
    deadline: Instant,
    /// Notifications heard while waiting for an answer, in order: `until` reads these first.
    heard: Vec<Value>,
}

/// The command that runs Codex's app server on `machine` ("" this Mac) in folder `cwd` ("" or one that isn't there:
/// your home): your login shell's PATH, then where Cue also finds agents; on a machine, its `~/.cue/env.sh`. Never
/// marked as a session Cue hosts (CUE_HOSTED), so nothing it does is taken for one.
pub(crate) fn command(machine: &str, cwd: &str) -> Result<Command, String> {
    if machine.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let mut c = Command::new(shell);
        c.args(["-lic", "cd -- \"$CUE_CWD\" 2>/dev/null; PATH=\"$PATH:$CUE_AGENT_PATH\" exec codex app-server"])
            .env("CUE_CWD", if cwd.is_empty() { std::env::var("HOME").unwrap_or_default() } else { cwd.to_string() })
            .env("CUE_AGENT_PATH", crate::focus::AGENT_PATH)
            .env_remove(super::HOSTED_ENV);
        return Ok(c);
    }
    let m = crate::machines::get(machine).ok_or_else(|| format!("{machine} isn't one of your machines any more (+ New → Machine)"))?;
    let cd = if cwd.trim().is_empty() { String::new() } else { format!("cd {} 2>/dev/null; ", crate::machines::remote_dir(cwd)) };
    Ok(crate::machines::ssh_command_err(&m.host, &format!(r#"[ -r "$HOME/.cue/env.sh" ] && . "$HOME/.cue/env.sh"; unset {}; {cd}exec codex app-server"#, super::HOSTED_ENV)))
}

impl Once {
    /// `c` started and set up, everything after it given at most `secs`. Err: it couldn't start, or never answered.
    pub(crate) fn start(mut c: Command, secs: u64) -> Result<Once, String> {
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("couldn't start Codex: {e}"))?;
        let input = child.stdin.take().ok_or("couldn't talk to Codex")?;
        let out = child.stdout.take().ok_or("couldn't talk to Codex")?;
        let (tx, said) = std::sync::mpsc::channel();
        // Lines that aren't JSON (a login shell's greeting) are passed over.
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        let mut once = Once { child, input, said, next: 0, deadline: Instant::now() + Duration::from_secs(secs), heard: vec![] };
        once.request("initialize", json!({ "clientInfo": { "name": "cue", "title": "Cue", "version": env!("CARGO_PKG_VERSION") } }))?;
        once.write(&json!({ "jsonrpc": "2.0", "method": "initialized" }))?;
        Ok(once)
    }

    fn write(&mut self, v: &Value) -> Result<(), String> {
        writeln!(self.input, "{v}").and_then(|_| self.input.flush()).map_err(|_| "Codex stopped".to_string())
    }

    /// The next thing Codex says. A request of its own (an approval, a question) is refused at once
    /// (`refused_reply`): nothing here may act, and no one is there to answer it.
    fn next_said(&mut self) -> Result<Value, String> {
        loop {
            let left = self.deadline.saturating_duration_since(Instant::now());
            let v = match self.said.recv_timeout(left) {
                Ok(v) => v,
                Err(RecvTimeoutError::Timeout) => return Err(TOO_LONG.into()),
                Err(RecvTimeoutError::Disconnected) => return Err("Codex stopped before it answered".into()),
            };
            if let (Some(method), Some(id)) = (v.get("method").and_then(Value::as_str), v.get("id")) {
                let reply = refused_reply(id, method);
                self.write(&reply)?;
                continue;
            }
            return Ok(v);
        }
    }

    /// Ask `method` without waiting for its answer (stopping a turn that ran out of time: `turn/interrupt`).
    pub(crate) fn request_unwaited(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.next += 1;
        let id = self.next;
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
    }

    /// `secs` more from now for what's still to come (time out already: a moment to see a turn stopped).
    pub(crate) fn more_time(&mut self, secs: u64) {
        self.deadline = Instant::now() + Duration::from_secs(secs);
    }

    /// Ask `method`: its result, or Codex's error message.
    pub(crate) fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let v = self.next_said()?;
            if v.get("method").is_some() {
                self.heard.push(v);
                continue;
            }
            if v.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(e) = v.get("error") {
                return Err(e.get("message").and_then(Value::as_str).unwrap_or("Codex refused it").to_string());
            }
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Notifications as Codex sends them, to `each`, until it returns true for one: that one.
    pub(crate) fn until(&mut self, mut each: impl FnMut(&Value) -> bool) -> Result<Value, String> {
        for v in std::mem::take(&mut self.heard) {
            if each(&v) {
                return Ok(v);
            }
        }
        loop {
            let v = self.next_said()?;
            if v.get("method").is_some() && each(&v) {
                return Ok(v);
            }
        }
    }
}

/// Cue's reply to a request of Codex's own (`method`, under `id`) during a one-off talk. An approval is declined the
/// way its kind takes a no (as hosted/codex.rs answers one you decline). Anything else (a question, a form, one Cue
/// doesn't know) gets an error, so Codex never waits for an answer that won't come.
pub(crate) fn refused_reply(id: &Value, method: &str) -> Value {
    let result = match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => json!({ "decision": "decline" }),
        "item/permissions/requestApproval" => json!({ "permissions": {}, "scope": "turn" }),
        // An older Codex's approvals.
        "execCommandApproval" | "applyPatchApproval" => json!({ "decision": "denied" }),
        _ => return json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Cue can't answer a “{method}” request here") } }),
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

impl Drop for Once {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in app server: answers `initialize` (id 1), then for id 2 says a notification first and an error for
    /// id 3; asks one approval of its own and ends with a notification once it hears the decline.
    const STAND_IN: &str = r#"while IFS= read -r l; do
case "$l" in
*'"id":1,'*) echo 'hello from a login shell'; echo '{"id":1,"result":{}}' ;;
*'"id":2,'*) echo '{"method":"note/one","params":{"n":1}}'; echo '{"id":2,"result":{"ok":true}}' ;;
*'"id":3,'*) echo '{"id":99,"method":"item/commandExecution/requestApproval","params":{}}' ;;
*'"decline"'*) echo '{"id":3,"error":{"message":"no such thread"}}'; echo '{"method":"note/two","params":{}}' ;;
esac
done"#;

    #[test]
    fn requests_are_answered_by_id_notifications_kept_and_codex_s_own_asks_declined() {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", STAND_IN]);
        let mut o = Once::start(c, 10).unwrap();
        assert_eq!(o.request("thread/list", json!({})).unwrap(), json!({ "ok": true }));
        assert_eq!(o.request("thread/fork", json!({})), Err("no such thread".into()), "its error, after the approval it asked was declined");
        let first = o.until(|_| true).unwrap();
        assert_eq!(first["method"], "note/one", "heard while waiting: read first");
        assert_eq!(o.until(|v| v["method"] == "note/two").unwrap()["method"], "note/two");
    }

    #[test]
    fn each_kind_of_request_codex_makes_is_refused_the_way_it_takes_a_no() {
        let id = json!(7);
        assert_eq!(refused_reply(&id, "item/commandExecution/requestApproval"), json!({ "jsonrpc": "2.0", "id": 7, "result": { "decision": "decline" } }));
        assert_eq!(refused_reply(&id, "item/fileChange/requestApproval")["result"], json!({ "decision": "decline" }));
        assert_eq!(refused_reply(&id, "item/permissions/requestApproval")["result"], json!({ "permissions": {}, "scope": "turn" }));
        assert_eq!(refused_reply(&json!("s1"), "execCommandApproval"), json!({ "jsonrpc": "2.0", "id": "s1", "result": { "decision": "denied" } }));
        for asked in ["item/tool/requestUserInput", "mcpServer/elicitation/request", "something/new"] {
            let r = refused_reply(&id, asked);
            assert_eq!((r["id"].clone(), r["error"]["code"].clone(), r.get("result")), (json!(7), json!(-32601), None), "{asked}: an error, not an answer");
        }
    }

    /// A stand-in app server that, asked id 2, asks Cue one of each kind of its own requests, each only once the one
    /// before has its reply, and answers id 2 after the last: none is left waiting.
    #[test]
    fn a_stand_in_codexs_approvals_and_question_each_get_a_reply_and_its_answer_follows() {
        let dir = std::env::temp_dir().join(format!("cue-codex-once-{}-{}", std::process::id(), crate::model::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let seen = dir.join("seen");
        let script = format!(
            r#"while IFS= read -r l; do printf '%s\n' "$l" >> '{}'
case "$l" in
*'"id":1,'*) echo '{{"id":1,"result":{{}}}}' ;;
*'"id":2,'*) echo '{{"id":"a1","method":"item/commandExecution/requestApproval","params":{{}}}}' ;;
*'"id":"a1"'*) echo '{{"id":"a2","method":"item/fileChange/requestApproval","params":{{}}}}' ;;
*'"id":"a2"'*) echo '{{"id":"a3","method":"item/permissions/requestApproval","params":{{}}}}' ;;
*'"id":"a3"'*) echo '{{"id":"q1","method":"item/tool/requestUserInput","params":{{"questions":[]}}}}' ;;
*'"id":"q1"'*) echo '{{"id":2,"result":{{"done":true}}}}' ;;
esac
done"#,
            seen.display()
        );
        let mut c = Command::new("/bin/sh");
        c.args(["-c", &script]);
        let mut o = Once::start(c, 10).unwrap();
        assert_eq!(o.request("turn/start", json!({})).unwrap(), json!({ "done": true }), "answered once each ask of its own had a reply");
        let sent: Vec<Value> = std::fs::read_to_string(&seen).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let reply = |id: &str| sent.iter().find(|v| v["id"] == id && v.get("method").is_none()).cloned().unwrap_or_else(|| panic!("no reply to {id}: {sent:?}"));
        assert_eq!(reply("a1")["result"], json!({ "decision": "decline" }));
        assert_eq!(reply("a2")["result"], json!({ "decision": "decline" }));
        assert_eq!(reply("a3")["result"], json!({ "permissions": {}, "scope": "turn" }));
        assert_eq!(reply("q1")["error"]["code"], -32601, "a question has no one to answer it here");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_that_never_answers_is_given_up_on() {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "cat >/dev/null"]);
        assert_eq!(Once::start(c, 1).err().as_deref(), Some(TOO_LONG));
        let mut gone = Command::new("/bin/sh");
        gone.args(["-c", "exit 0"]);
        let why = Once::start(gone, 5).err().unwrap_or_default();
        assert!(why.starts_with("Codex stopped"), "ended before it was asked, or after: {why}");
    }
}
