//! Real Claude Code, through `Session`, for every case Cue-hosted sessions depend on
//! (docs/dev/cue-hosted-sessions.md §2): run on each Claude Code update, so a change to its headless protocol
//! shows up here rather than in your sessions. Opt-in, as they start real Claude on a small model (cents a run):
//!
//!   CUE_CLAUDE_COMPAT=1 cargo test --lib hosted::compat -- --ignored --test-threads=2
//!
//! Each runs in a folder of its own with only its own settings (no hooks, plugins or MCP servers of yours),
//! as Claude normally runs: with your real home folder, where its login is. That's the one thing taken from
//! outside the tests' sandbox, for the Claude it starts only; the session folder it writes there is removed.

use super::{Agent, Answer, Ask, AskKind, HostedEvent, InputAction, Program, Session, Spec, Start};
use crate::model::Decision;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const MODEL: &str = "haiku";
const PATIENCE: Duration = Duration::from_secs(150);

/// A real hosted session in a folder of its own (mcp_compat_tests.rs uses it too).
pub(super) struct Real {
    dir: PathBuf,
    session: Option<Session>,
    rx: Receiver<HostedEvent>,
}

impl Real {
    /// `None` unless CUE_CLAUDE_COMPAT is set. `settings`: the session's own settings (hooks, sandbox).
    pub(super) fn start(name: &str, settings: Value, start: Start, args: &[&str]) -> Option<Real> {
        std::env::var_os("CUE_CLAUDE_COMPAT")?;
        let dir = std::env::temp_dir().join(format!("cue-compat-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        Some(Real::start_in(dir, settings, start, args, MODEL))
    }

    fn start_in(dir: PathBuf, settings: Value, start: Start, args: &[&str], model: &str) -> Real {
        let mut a = vec!["--setting-sources".into(), "local".into(), "--strict-mcp-config".into(), "--settings".into(), settings.to_string()];
        a.extend(args.iter().map(|s| s.to_string()));
        let spec = Spec { agent: Agent::Claude, cwd: dir.clone(), start, permissions: String::new(), model: Some(model.into()), args: a, program: Program::At(claude_with_real_home(&dir)), machine: String::new() };
        let (tx, rx) = channel();
        let session = Session::start(&spec, move |_, e| {
            let _ = tx.send(e);
        })
        .unwrap();
        Real { dir, session: Some(session), rx }
    }

    pub(super) fn s(&self) -> &Session {
        self.session.as_ref().unwrap()
    }

    /// Send `text`, allow every ask with `answer`, and return everything up to the turn's end.
    fn turn(&self, text: &str, answer: impl Fn(&Ask) -> Answer) -> Vec<HostedEvent> {
        self.s().send(text).unwrap();
        self.until_turn_ends(answer)
    }

    fn until_turn_ends(&self, answer: impl Fn(&Ask) -> Answer) -> Vec<HostedEvent> {
        self.until(answer, |e| matches!(e, HostedEvent::TurnEnded { .. } | HostedEvent::Exited { .. }))
    }

    /// Everything up to and including the first event `stop` accepts, every ask on the way answered with `answer`.
    fn until(&self, answer: impl Fn(&Ask) -> Answer, stop: impl Fn(&HostedEvent) -> bool) -> Vec<HostedEvent> {
        let end = Instant::now() + PATIENCE;
        let mut seen = vec![];
        loop {
            let e = self.rx.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("not seen in time; saw {seen:?}"));
            if let HostedEvent::Ask(a) = &e {
                self.s().answer(&a.request_id, &answer(a)).unwrap();
            }
            let done = stop(&e);
            seen.push(e);
            if done {
                return seen;
            }
        }
    }

    /// Close it, keeping its folder (a resume runs there).
    fn close(&mut self) {
        if let Some(s) = self.session.take() {
            s.close();
        }
    }

    /// Claude Code's transcripts for this folder, in your home's ~/.claude.
    fn transcripts(&self) -> PathBuf {
        let slug: String = self.dir.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        crate::testing::sandbox::real_home().join(".claude/projects").join(slug)
    }
}

impl Drop for Real {
    fn drop(&mut self) {
        self.close();
        let _ = std::fs::remove_dir_all(self.transcripts());
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `claude` through your login shell with your real home folder, written as a program in `dir`.
fn claude_with_real_home(dir: &Path) -> PathBuf {
    let path = dir.join(".claude-real");
    let home = crate::testing::sandbox::real_home().to_string_lossy().replace('\'', "'\\''");
    let script = format!("#!/bin/sh\nexport HOME='{home}'\nexec \"${{SHELL:-/bin/zsh}}\" -lc 'exec claude \"$@\"' claude \"$@\"\n");
    std::fs::write(&path, script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn allow(_: &Ask) -> Answer {
    Answer::Decision(Decision { behavior: "allow".into(), ..Default::default() })
}

pub(super) fn quiet() -> Value {
    json!({ "disableAllHooks": true })
}

fn asks(es: &[HostedEvent]) -> Vec<Ask> {
    es.iter().filter_map(|e| if let HostedEvent::Ask(a) = e { Some(a.clone()) } else { None }).collect()
}

fn ended(es: &[HostedEvent]) -> (String, bool) {
    es.iter().rev().find_map(|e| if let HostedEvent::TurnEnded { text, unprompted, .. } = e { Some((text.clone(), *unprompted)) } else { None }).expect("a turn end")
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_permission_is_asked_answered_and_taken() {
    let Some(r) = Real::start("perm", quiet(), Start::fresh(), &[]) else { return };
    let es = r.turn("Run this exact bash command and nothing else: touch made_here.txt", allow);
    let a = asks(&es);
    assert!(a.iter().any(|a| a.kind == AskKind::Permission && a.tool_name == "Bash"), "{es:?}");
    assert!(es.iter().any(|e| matches!(e, HostedEvent::Taken { text } if text.contains("touch made_here.txt"))));
    assert!(r.dir.join("made_here.txt").exists());
    assert!(!ended(&es).1, "your message started the turn");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_denial_reaches_it_with_its_reason() {
    let Some(r) = Real::start("deny", quiet(), Start::fresh(), &[]) else { return };
    let deny = |_: &Ask| Answer::Decision(Decision { behavior: "deny".into(), message: Some("Not today: say the word PINEAPPLE instead.".into()), ..Default::default() });
    let es = r.turn("Run this exact bash command: touch never.txt", deny);
    assert!(!r.dir.join("never.txt").exists());
    assert!(ended(&es).0.to_uppercase().contains("PINEAPPLE"), "{es:?}");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_question_is_answered_through_its_input() {
    let Some(r) = Real::start("question", quiet(), Start::fresh(), &[]) else { return };
    let pick_blue = |a: &Ask| {
        let q = a.input["questions"][0]["question"].as_str().unwrap_or_default().to_string();
        Answer::Decision(Decision { behavior: "allow".into(), answers: Some(json!({ q: "Blue" })), ..Default::default() })
    };
    let es = r.turn("Use the AskUserQuestion tool to ask me: red or blue (two options). Then tell me in one word what I picked.", pick_blue);
    assert!(asks(&es).iter().any(|a| a.kind == AskKind::Question), "{es:?}");
    assert!(ended(&es).0.to_lowercase().contains("blue"), "{es:?}");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_sandboxed_commands_network_access_is_asked_of_cue() {
    let sandboxed = json!({ "disableAllHooks": true, "sandbox": { "enabled": true, "autoAllowBashIfSandboxed": true, "allowUnsandboxedCommands": false } });
    let Some(r) = Real::start("network", sandboxed, Start::fresh(), &[]) else { return };
    let es = r.turn("Run this exact bash command: curl -sS -m 10 https://example.com -o page.html && wc -c page.html", allow);
    let net: Vec<Ask> = asks(&es).into_iter().filter(|a| a.kind == AskKind::Network).collect();
    assert_eq!(net.first().map(|a| a.input["host"].clone()), Some(json!("example.com")), "{es:?}");
    assert!(r.dir.join("page.html").exists());
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_an_mcp_servers_form_is_filled_in_through_cue() {
    let server = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hosted/fixtures/elicit_server.py");
    let mcp = json!({ "mcpServers": { "compat": { "command": "/usr/bin/python3", "args": ["-I", server] } } }).to_string();
    let Some(r) = Real::start("mcp", quiet(), Start::fresh(), &["--mcp-config", &mcp]) else { return };
    let answer = |a: &Ask| match a.kind {
        AskKind::Input => Answer::Input { action: InputAction::Accept, content: json!({ "color": "blue" }) },
        _ => allow(a),
    };
    let es = r.turn("Call the need_input tool from the compat MCP server and tell me exactly what it returned.", answer);
    let form = asks(&es).into_iter().find(|a| a.kind == AskKind::Input).unwrap_or_else(|| panic!("{es:?}"));
    assert_eq!((form.server.as_str(), form.message.as_str()), ("compat", "Pick a color"));
    let delivered = es.iter().any(|e| matches!(e, HostedEvent::ToolResult { output, .. } if output.to_string().contains(r#"\"color\": \"blue\""#)));
    assert!(delivered, "the server got the answer: {es:?}");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_message_sent_mid_turn_is_taken_in_that_turn_and_an_interrupt_stops_it() {
    let Some(r) = Real::start("queue", quiet(), Start::fresh(), &[]) else { return };
    r.s().send("Run this exact foreground bash command: python3 -c 'import time; time.sleep(6); print(1)'. Then reply in one line.").unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let es = r.turn("Also include the word BANANA in that reply.", allow);
    let taken = es.iter().filter(|e| matches!(e, HostedEvent::Taken { .. })).count();
    assert_eq!(taken, 2, "{es:?}");
    assert!(ended(&es).0.to_uppercase().contains("BANANA"), "{es:?}");
    r.s().send("Run this exact foreground bash command: python3 -c 'import time; time.sleep(60)'").unwrap();
    r.until(allow, |e| matches!(e, HostedEvent::ToolCall { name, .. } if name == "Bash"));
    std::thread::sleep(Duration::from_secs(3));
    let interrupted = Instant::now();
    r.s().interrupt().unwrap();
    r.until_turn_ends(allow);
    assert!(interrupted.elapsed() < Duration::from_secs(15), "the interrupt ended the turn, not the minute-long command");
}

/// #2023: a message sent mid-turn under an id of Cue's is queued, and Claude Code's own cancel takes it back by that id
/// (never read); asked again once nothing waits, it says no.
#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_queued_message_is_taken_back_by_its_id() {
    let Some(r) = Real::start("take-back", quiet(), Start::fresh(), &[]) else { return };
    r.s().send("Run this exact foreground bash command: python3 -c 'import time; time.sleep(12); print(1)'. Then reply in one line.").unwrap();
    r.until(allow, |e| matches!(e, HostedEvent::ToolCall { name, .. } if name == "Bash"));
    let id = crate::focus::new_session_id();
    assert!(r.s().send_marked("Also include the word BANANA in that reply.", &id).unwrap(), "Claude Code carries the id");
    std::thread::sleep(Duration::from_secs(1));
    let said = r.s().control(super::wire::cancel_queued(&id), Duration::from_secs(10)).expect("an answer");
    assert_eq!(said["cancelled"], true, "{said}");
    let es = r.until_turn_ends(allow);
    assert_eq!(es.iter().filter(|e| matches!(e, HostedEvent::Taken { .. })).count(), 0, "never read: {es:?}");
    assert!(!ended(&es).0.to_uppercase().contains("BANANA"), "{es:?}");
    let again = r.s().control(super::wire::cancel_queued(&id), Duration::from_secs(10)).expect("an answer");
    assert_ne!(again["cancelled"], true, "nothing left to take back: {again}");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_resume_keeps_the_conversation_in_the_same_transcript() {
    let start = Start::fresh();
    let id = start.session_id().to_string();
    let Some(mut r) = Real::start("resume", quiet(), start, &[]) else { return };
    r.turn("Remember the word MANGO. Reply with just OK.", allow);
    r.close();
    let file = r.transcripts().join(format!("{id}.jsonl"));
    let lines = |f: &Path| std::fs::read_to_string(f).map(|t| t.lines().count()).unwrap_or(0);
    let before = lines(&file);
    assert!(before > 0, "its transcript is at {}", file.display());
    let again = Real::start_in(r.dir.clone(), quiet(), Start::Resume(id.clone()), &[], MODEL);
    let es = again.turn("What word did I ask you to remember? One word.", allow);
    assert!(ended(&es).0.to_uppercase().contains("MANGO"), "{es:?}");
    assert!(lines(&file) > before, "the resume added to the same transcript");
    let files = std::fs::read_dir(r.transcripts()).unwrap().filter(|e| e.as_ref().is_ok_and(|e| e.path().extension().is_some_and(|x| x == "jsonl"))).count();
    assert_eq!(files, 1, "no second transcript");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_its_hooks_run_and_see_that_cue_hosts_it() {
    let seen = std::env::temp_dir().join(format!("cue-compat-hook-{}", std::process::id()));
    let hook = format!("printenv CUE_HOSTED > '{}'", seen.display());
    let settings = json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": hook }] }] } });
    let Some(r) = Real::start("hooks", settings, Start::fresh(), &[]) else { return };
    r.turn("Reply with just OK.", allow);
    assert_eq!(std::fs::read_to_string(&seen).unwrap_or_default().trim(), "1", "a hook it runs sees CUE_HOSTED");
    let _ = std::fs::remove_file(seen);
}

/// #1472, wait 2 of docs/reviews/lead-delivered-waiting.md made to happen: Claude Code runs its prompt hooks before a
/// turn starts and waits on each up to its limit, so a hook that runs long holds your message at "Delivered" for that
/// long. The hook here sleeps as long as a file says: nothing for the first turn, past its 5 s limit for the second.
#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_prompt_hook_that_runs_long_holds_the_turn_start_up_for_its_limit() {
    let secs = std::env::temp_dir().join(format!("cue-compat-hook-secs-{}", std::process::id()));
    std::fs::write(&secs, "0").unwrap();
    let hook = format!("sleep \"$(cat '{}')\"", secs.display());
    let settings = json!({ "hooks": { "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": hook, "timeout": 5 }] }] } });
    let Some(r) = Real::start("slow-hook", settings, Start::fresh(), &[]) else { return };
    // From a message handed to it until its turn starts.
    let held = |text: &str| {
        let t0 = Instant::now();
        r.s().send(text).unwrap();
        r.until(allow, |e| matches!(e, HostedEvent::TurnStarted | HostedEvent::Exited { .. }));
        let held = t0.elapsed();
        r.until_turn_ends(allow);
        held
    };
    held("Reply with just OK.");
    let quick = held("Reply with just OK again.");
    std::fs::write(&secs, "30").unwrap();
    let slow = held("Reply with just OK once more.");
    let _ = std::fs::remove_file(secs);
    eprintln!("turn start after a message: {quick:?} with a quick prompt hook, {slow:?} with one that runs long");
    assert!(slow >= quick + Duration::from_secs(4), "the hook's 5 s held the turn up: {quick:?} then {slow:?}");
    assert!(slow < Duration::from_secs(25), "and no longer than its limit: {slow:?}");
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_always_allow_is_kept_and_asked_no_more() {
    let Some(r) = Real::start("always", quiet(), Start::fresh(), &[]) else { return };
    let always = |a: &Ask| {
        let rule = a.suggestions.as_array().and_then(|s| s.first()).cloned();
        Answer::Decision(Decision { behavior: "allow_always".into(), permission: rule, ..Default::default() })
    };
    let first = r.turn("Run this exact bash command: touch one.txt", always);
    let suggestion = asks(&first).first().map(|a| a.suggestions.clone()).unwrap_or_default();
    assert!(suggestion.as_array().is_some_and(|s| !s.is_empty()), "Claude offered an always-allow rule: {first:?}");
    let second = r.turn("Run this exact bash command: touch one.txt", allow);
    assert!(asks(&second).iter().all(|a| a.tool_name != "Bash"), "the rule held: {second:?}");
    let kept = std::fs::read_to_string(r.dir.join(".claude/settings.local.json")).unwrap_or_default();
    eprintln!("always-allow destination {:?}; settings.local.json: {kept}", suggestion[0]["destination"]);
}

#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_named_agents_permission_comes_to_cue_naming_the_agent() {
    let Some(r) = Real::start("agent", quiet(), Start::fresh(), &[]) else { return };
    let ask = "Spawn one agent named probe whose only task is to run this bash command: touch by_probe.txt . Don't run it yourself. Wait for it to finish, then say done.";
    r.s().send(ask).unwrap();
    let es = r.until(allow, |e| matches!(e, HostedEvent::Ask(a) if a.tool_name == "Bash"));
    let HostedEvent::Ask(a) = es.last().unwrap() else { unreachable!() };
    assert!(!a.agent_id.is_empty(), "asked from inside the agent, and named so: {a:?}");
    until_file(&r.dir.join("by_probe.txt"));
}

fn until_file(path: &Path) {
    let end = Instant::now() + PATIENCE;
    while !path.exists() {
        assert!(Instant::now() < end, "{} never appeared", path.display());
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Teams (docs/dev/cue-teams.md §2): what real Claude Code (2.1.319, headless, Haiku) writes when a lead runs
/// named background teammates, recorded once per question (fixtures/team_*.jsonl: Claude's own lines, the
/// recording folder written /tmp/project; Cue's writes and their echoes left out). Cue's teams rest on these.
mod team {
    use super::super::translate::Translator;
    use super::super::wire;
    use super::super::{Ask, HostedEvent};
    use serde_json::Value;

    fn events(fixture: &str) -> Vec<HostedEvent> {
        let mut t = Translator::default();
        fixture.lines().flat_map(|l| t.step(&wire::parse(l))).collect()
    }

    /// The lead's Agent call that started teammate `name`: (its tool call id, its input).
    fn agent_call<'a>(es: &'a [HostedEvent], name: &str) -> (&'a str, &'a Value) {
        es.iter()
            .find_map(|e| match e {
                HostedEvent::ToolCall { id, name: tool, input, agent: None } if tool == "Agent" && input["name"] == name => Some((id.as_str(), input)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no Agent call named {name}"))
    }

    /// Claude's own task events of `what` (task_started, task_notification…), whole.
    fn tasks<'a>(es: &'a [HostedEvent], what: &str) -> Vec<&'a Value> {
        es.iter().filter_map(|e| if let HostedEvent::Task { what: w, detail } = e { (w == what).then_some(detail) } else { None }).collect()
    }

    /// Where in `es` each kind of event is: the first index `f` accepts.
    fn first(es: &[HostedEvent], f: impl Fn(&HostedEvent) -> bool) -> usize {
        es.iter().position(f).expect("seen")
    }

    fn by(e: &HostedEvent, call: &str) -> bool {
        matches!(e, HostedEvent::Said { agent: Some(a), .. } | HostedEvent::ToolCall { agent: Some(a), .. } | HostedEvent::ToolResult { agent: Some(a), .. } if a == call)
    }

    fn asks(es: &[HostedEvent]) -> Vec<&Ask> {
        es.iter().filter_map(|e| if let HostedEvent::Ask(a) = e { Some(a) } else { None }).collect()
    }

    /// 1. A background teammate's lines come while it works: after the lead's turn has ended ("started"), step
    /// by step, each before the teammate is reported finished; the finish then starts a turn of the lead's itself.
    #[test]
    fn team_a_background_teammates_lines_arrive_while_it_works() {
        let es = events(include_str!("fixtures/team_live.jsonl"));
        let (call, input) = agent_call(&es, "worker");
        assert_eq!(input["run_in_background"], true);
        let lead_done = first(&es, |e| matches!(e, HostedEvent::TurnEnded { .. }));
        let its_first = first(&es, |e| by(e, call));
        let finished = first(&es, |e| matches!(e, HostedEvent::Task { what, detail } if what == "task_notification" && detail["tool_use_id"] == call));
        assert!(lead_done < its_first, "the lead's turn ended before the teammate's first line");
        let steps: Vec<&str> = es[..finished]
            .iter()
            .filter(|e| by(e, call))
            .filter_map(|e| match e {
                HostedEvent::ToolCall { input, .. } => input["command"].as_str(),
                HostedEvent::ToolResult { output, .. } => output.as_str(),
                _ => None,
            })
            .collect();
        assert_eq!(steps, ["sleep 5 && echo one", "one", "echo two", "two"], "each step as it happened, all before the finish");
        assert!(es[finished..].iter().all(|e| !by(e, call)), "nothing of the teammate's held back for its end");
        // Its own long command is a task of its own (local_bash), not a second teammate.
        let started = tasks(&es, "task_started");
        let kinds: Vec<(&str, bool)> = started.iter().map(|d| (d["task_type"].as_str().unwrap(), d["is_backgrounded"] == true)).collect();
        assert_eq!(kinds, [("local_agent", true), ("local_bash", false)]);
        let ends: Vec<bool> = es.iter().filter_map(|e| if let HostedEvent::TurnEnded { unprompted, .. } = e { Some(*unprompted) } else { None }).collect();
        assert_eq!(ends, [false, true], "the teammate finishing starts the lead's next turn by itself");
    }

    /// 2. Name and agent_id meet in the teammate's task_started: its `tool_use_id` is the Agent call (whose input has
    /// the name), its `task_id` the `agent_id` every ask of the teammate carries. The Agent call's result says it too.
    #[test]
    fn team_a_teammates_name_and_agent_id_meet_at_its_task_started() {
        let es = events(include_str!("fixtures/team_name_id.jsonl"));
        let (call, _) = agent_call(&es, "probe");
        let started = tasks(&es, "task_started");
        let it = started.iter().find(|d| d["tool_use_id"] == call).expect("its task_started");
        let agent_id = it["task_id"].as_str().unwrap();
        assert!(it.get("name").is_none(), "task_started doesn't carry the name: it comes from the Agent call");
        let launched = es.iter().find_map(|e| match e {
            HostedEvent::ToolResult { id, output, agent: None, .. } if id == call => Some(output.to_string()),
            _ => None,
        });
        assert!(launched.unwrap().contains(&format!("agentId: {agent_id}")));
        let a = asks(&es);
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].tool_name.as_str(), a[0].agent_id.as_str()), ("Bash", agent_id), "its ask, matched by agent_id");
        assert!(es.iter().any(|e| matches!(e, HostedEvent::ToolCall { id, agent: Some(c), .. } if c == call && *id == a[0].tool_use_id)), "and by the call it asks for");
        // Every line of the teammate's carries both: parent_tool_use_id (the Agent call) and agent_id.
        let fixture = include_str!("fixtures/team_name_id.jsonl");
        let its: Vec<Value> = fixture.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).filter(|v| v["parent_tool_use_id"] == call).collect();
        assert!(!its.is_empty() && its.iter().all(|v| v["agent_id"] == agent_id));
    }

    /// 3. After the lead's process restarts (`--resume`), SendMessage by name reaches the earlier teammate: it
    /// resumes under the same agent_id, with a task_started whose tool_use_id is the SendMessage call, its lines still
    /// under the first process's Agent call. Its earlier lines don't come back on the stream.
    #[test]
    fn team_a_teammate_answers_a_message_after_the_leads_restart_and_its_old_lines_stay_away() {
        let fixture = include_str!("fixtures/team_resume.jsonl");
        let lines: Vec<&str> = fixture.lines().collect();
        let second = lines.iter().position(|l| l.contains("\"isReplay\":true") && l.contains("Use SendMessage")).unwrap();
        let restart = lines[..second].iter().rposition(|l| l.contains("\"subtype\":\"init\"")).unwrap();
        let (before, after) = (events(&lines[..restart].join("\n")), events(&lines[restart..].join("\n")));
        let (call, _) = agent_call(&before, "keeper");
        let agent_id = tasks(&before, "task_started")[0]["task_id"].as_str().unwrap().to_string();
        let send = after
            .iter()
            .find_map(|e| match e {
                HostedEvent::ToolCall { id, name, input, agent: None } if name == "SendMessage" => Some((id.clone(), input.clone())),
                _ => None,
            })
            .expect("the lead's SendMessage");
        assert_eq!(send.1["to"], "keeper");
        let sent = first(&after, |e| matches!(e, HostedEvent::ToolCall { name, .. } if name == "SendMessage"));
        assert!(after[..sent].iter().all(|e| !by(e, call)), "nothing of the teammate's replayed on resume");
        let resumed = tasks(&after, "task_started");
        assert_eq!(resumed.len(), 1);
        assert_eq!((resumed[0]["task_id"].as_str(), resumed[0]["tool_use_id"].as_str()), (Some(agent_id.as_str()), Some(send.0.as_str())));
        let reply = after.iter().find_map(|e| match e {
            HostedEvent::ToolResult { id, output, .. } if *id == send.0 => Some(output.to_string()),
            _ => None,
        });
        assert!(reply.as_deref().is_some_and(|r| r.contains(&format!(r#"\"resumedAgentId\":\"{agent_id}\""#)) && r.contains(r#"\"name\":\"keeper\""#)), "{reply:?}");
        let said: Vec<&str> = after.iter().filter_map(|e| if let HostedEvent::Said { text, agent: Some(a) } = e { (a == call).then_some(text.as_str()) } else { None }).collect();
        assert_eq!(said, ["MANGO"], "it answered, remembering, under the first process's Agent call");
    }

    /// 4. With `isolation: worktree` the teammate works in `<lead's folder>/.claude/worktrees/agent-<agent_id>`. No
    /// line names that folder as such: Cue knows it from the lead's cwd and the agent_id (its pwd and its ask agree).
    #[test]
    fn team_a_worktree_teammate_works_in_a_folder_named_by_its_agent_id() {
        let fixture = include_str!("fixtures/team_worktree.jsonl");
        let es = events(fixture);
        let (call, input) = agent_call(&es, "builder");
        assert_eq!(input["isolation"], "worktree");
        let init: Value = serde_json::from_str(fixture.lines().next().unwrap()).unwrap();
        let started = tasks(&es, "task_started");
        let it = started.iter().find(|d| d["tool_use_id"] == call).unwrap();
        let folder = format!("{}/.claude/worktrees/agent-{}", init["cwd"].as_str().unwrap(), it["task_id"].as_str().unwrap());
        assert!(!it.to_string().contains("worktree"), "task_started doesn't say where");
        let pwd = es.iter().find_map(|e| match e {
            HostedEvent::ToolResult { output, agent: Some(a), .. } if a == call && output.as_str().is_some_and(|o| o.contains("worktrees")) => output.as_str(),
            _ => None,
        });
        assert_eq!(pwd, Some(folder.as_str()), "its pwd");
        let a = asks(&es);
        assert_eq!(a.len(), 1);
        assert!(a[0].suggestions.to_string().contains(&format!("\"{folder}\"")), "its ask offers that folder: {:?}", a[0].suggestions);
    }
}

/// T4 (docs/dev/cue-teams.md §6), live: a plain request with two independent parts, to a real Claude lead started with
/// Cue's team skill (hub/team/out.rs) in a git folder, becomes a team of two on its own: each a named background
/// teammate in a worktree of its own. Its stream, read by a hub as Cue reads a hosted lead's, makes the two rows, and
/// one teammate's work is committed in its worktree. Nothing in the message says "team".
#[test]
#[ignore = "real Claude: CUE_CLAUDE_COMPAT=1"]
fn compat_a_two_part_request_becomes_a_team_of_two_on_its_own_and_one_is_committed() {
    if std::env::var_os("CUE_CLAUDE_COMPAT").is_none() {
        return;
    }
    let w = crate::testing::World::new();
    let dir = w.home().canonicalize().unwrap();
    let git = |args: &[&str]| {
        let o = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    // The World's own files (and Claude Code's worktrees) stay out of git.
    std::fs::write(dir.join(".gitignore"), "*\n!.gitignore\n!a.txt\n!b.txt\n").unwrap();
    std::fs::write(dir.join("a.txt"), "Helo, world.\n").unwrap();
    std::fs::write(dir.join("b.txt"), "first line\n").unwrap();
    git(&["add", ".gitignore", "a.txt", "b.txt"]);
    git(&["commit", "-q", "-m", "start"]);
    let message = "fix the typo in a.txt and add a line to b.txt";
    // The hub's lead: the same folder, its stream the real one's.
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", &dir.to_string_lossy(), message, "live-team", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    // A lead's usual model, not the compat suite's smallest: the lead's judgement is what's tested.
    let real = Real::start_in(dir.clone(), quiet(), Start::fresh(), &["--append-system-prompt", crate::hub::team::out::TEAM_SKILL], "sonnet");
    real.s().send(message).unwrap();
    // Up to both teammates finished and the lead's turn after them ended.
    let end = Instant::now() + Duration::from_secs(600);
    let (mut finished, mut agents, mut after) = (0, 0, false);
    while !(agents >= 2 && finished >= agents && after) {
        let e = real.rx.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("not seen in time: {agents} started, {finished} finished; team {:?}", w.snapshot().session(&sid)["team"]));
        match &e {
            HostedEvent::Ask(a) => {
                real.s().answer(&a.request_id, &allow(a)).unwrap();
                continue;
            }
            HostedEvent::ToolCall { name, input, agent: None, .. } if name == "Agent" || name == "Task" => {
                eprintln!("live: Agent call {input}");
                agents += 1;
            }
            HostedEvent::Task { what, .. } if what == "task_notification" => finished += 1,
            HostedEvent::TurnEnded { text, .. } if agents == 0 => panic!("the lead ended its turn without a team: {text}"),
            HostedEvent::TurnEnded { text, .. } if agents >= 2 && finished >= agents => {
                eprintln!("live: the lead's last word: {text}");
                after = true;
            }
            _ => {}
        }
        w.hosted_says(&sid, e);
    }
    w.settle();
    let team = w.snapshot().session(&sid)["team"].as_array().cloned().unwrap_or_default();
    eprintln!("live: team {}", serde_json::to_string_pretty(&team).unwrap());
    assert_eq!(team.len(), 2, "two rows, one per part");
    for t in &team {
        assert_eq!(t["state"], "done", "{t}");
        assert!(t["worktree"].as_str().is_some_and(|p| p.contains("/.claude/worktrees/agent-")), "each in a worktree of its own: {t}");
    }
    let first = &team[0];
    let c = w.hub().team_action(&sid, first["agent_id"].as_str().unwrap(), "commit").unwrap();
    eprintln!("live: {c}");
    assert!(c.starts_with(&format!("Committed {}'s", first["name"].as_str().unwrap())), "{c}");
    let wt = PathBuf::from(first["worktree"].as_str().unwrap());
    let log = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&wt).args(["log", "-1", "--name-only", "--format=%s%n%b"]).output().unwrap();
    eprintln!("live: its commit:\n{}", String::from_utf8_lossy(&log.stdout));
    assert_eq!(git(&["rev-list", "--count", "main"]).trim(), "1", "main as it was");
}
