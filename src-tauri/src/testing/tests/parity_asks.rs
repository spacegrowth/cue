//! Permission cards, questions and Ask me before on each agent (#1714, tests/parity/asks.mjs): the checks no other
//! file had for that agent. A Claude check drives a Claude session, a Pi check a Pi session, a Codex check a Codex
//! session. A hosted Pi's asks go through Pi's own protocol (hosted/pi.rs): the dialog Cue's extension opens
//! (pi/cue.ts `askHosted`) read as Pi writes it, and the answer checked as it's written back to Pi.

use super::desk::{ends, holder, new_lead};
use super::desk_commit::{item, routed_with};
use crate::desk::lands::{save, Place};
use crate::hosted::{Answer, Ask, AskKind, HostedEvent, PiLines};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{until, World};
use serde_json::{json, Value};

/// A hosted `agent` started by + New with permissions `perm`, in `folder`.
fn started(w: &World, agent: &str, folder: &str, perm: &str) -> String {
    let opts = StartOpts { hosted: true, perm: perm.into(), ..Default::default() };
    let r = start_session_with(w.hub(), agent, folder, "", "trial", &opts).unwrap();
    r["session_id"].as_str().unwrap().to_string()
}

/// A hosted session's ask, as its driver makes it.
fn hosted_ask(request_id: &str, kind: AskKind, tool: &str, input: Value) -> HostedEvent {
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind, tool_name: tool.into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: String::new(), message: String::new(), form: Value::Null })
}

/// What Cue answered a hosted session's request `request_id`, once it did.
fn answered(w: &World, request_id: &str) -> Option<Answer> {
    w.hosted.answers().into_iter().find(|(_, r, _)| r == request_id).map(|(_, _, a)| a)
}

fn behavior(a: Option<Answer>) -> Option<String> {
    a.map(|a| match a {
        Answer::Decision(d) => d.behavior,
        Answer::Input { .. } => "input".into(),
    })
}

/// The card of session `sid` for a tool `tool`.
fn card_for(w: &World, sid: &str, tool: &str) -> Value {
    w.snapshot().cards_of(sid).into_iter().find(|c| c["tool_name"] == tool).cloned().unwrap_or_else(|| panic!("a card for {tool}"))
}

/// An edit asked of a hosted session `sid` (tool `tool`) is a card that waits; your yes goes back to it.
fn edit_waits_on_a_card(w: &World, sid: &str, tool: &str, input: Value) {
    w.hosted_says(sid, hosted_ask("e1", AskKind::Permission, tool, input));
    w.settle();
    assert!(answered(w, "e1").is_none(), "the edit waits on you");
    let card = card_for(w, sid, tool);
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow" }));
    until("the edit allowed", || answered(w, "e1").is_some());
    assert_eq!(behavior(answered(w, "e1")).as_deref(), Some("allow"));
}

/// Cue's Pi extension asking (pi/cue.ts `askHosted`): Pi's `input` dialog titled `cue:ask`, the ask as JSON.
fn cue_ask_line(id: &str, ask: Value) -> String {
    json!({ "type": "extension_ui_request", "id": id, "method": "input", "title": "cue:ask", "placeholder": ask.to_string() }).to_string()
}

/// A line hosted Pi `sid` wrote, read by Pi's protocol, what it says handed to the hub as its session does; what's
/// written back to Pi at once.
fn pi_writes(w: &World, sid: &str, pi: &mut PiLines, line: &str) -> Vec<String> {
    let (events, out) = pi.read(line);
    assert!(!events.is_empty() || !out.is_empty(), "Pi's protocol read nothing in {line}");
    for e in events {
        w.hosted_says(sid, e);
    }
    out
}

/// What Cue's extension reads back for its ask `id`, once Cue answered: the `extension_ui_response` written to Pi,
/// its decision.
fn pi_told(w: &World, pi: &mut PiLines, id: &str) -> Value {
    until("Cue answered Pi's ask", || answered(w, id).is_some());
    let lines = pi.answer(id, &answered(w, id).unwrap()).unwrap();
    let r: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((r["type"].as_str(), r["id"].as_str()), (Some("extension_ui_response"), Some(id)), "{r}");
    serde_json::from_str(r["value"].as_str().expect("the decision as JSON")).unwrap()
}

/// Cue's extension's gate asking about `tool` (`kind`: "permission", or "guard" with the branch checked out).
fn pi_gate(id: &str, kind: &str, tool: &str, input: Value, branch: &str) -> String {
    let mut ask = json!({ "kind": kind, "tool_name": tool, "tool_input": input });
    if kind == "guard" {
        ask["branch"] = json!(branch);
    }
    cue_ask_line(id, ask)
}

#[test]
fn a_claude_started_under_ask_asks_before_an_edit() {
    let w = World::new();
    let sid = started(&w, "claude", &w.home().to_string_lossy(), "ask");
    assert_eq!(w.hosted.launched()[0].permissions, "ask");
    // Claude Code's own default mode: it asks before edits, whatever your settings' default is.
    let (_, flags) = crate::focus::permission_flags("claude", "ask").unwrap();
    assert_eq!(flags, ["--permission-mode", "default"]);
    edit_waits_on_a_card(&w, &sid, "Edit", json!({ "file_path": "src/a.rs", "old_string": "a", "new_string": "b" }));
}

#[test]
fn a_pi_started_under_ask_asks_before_an_edit() {
    let w = World::new();
    let sid = started(&w, "pi", &w.home().to_string_lossy(), "ask");
    assert_eq!(w.hosted.launched()[0].permissions, "ask");
    // Its gate (Cue's Pi extension) asks about every command and edit (tests/pi_extension.test.js runs it so).
    let (var, _) = crate::focus::permission_flags("pi", "ask").unwrap();
    assert_eq!(var, Some(("CUE_PI_GATE", "all")));
    let mut pi = PiLines::default();
    let out = pi_writes(&w, &sid, &mut pi, &pi_gate("e1", "permission", "edit", json!({ "path": "src/a.rs" }), ""));
    assert!(out.is_empty(), "nothing answered for you: {out:?}");
    w.settle();
    assert!(answered(&w, "e1").is_none(), "the edit waits on you");
    let card = card_for(&w, &sid, "edit");
    assert_eq!(card["tool_input"]["path"], "src/a.rs");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow" }));
    assert_eq!(pi_told(&w, &mut pi, "e1")["behavior"], "allow", "Pi's gate reads your yes");
    // Your no goes back as one too.
    pi_writes(&w, &sid, &mut pi, &pi_gate("e2", "permission", "write", json!({ "path": "src/b.rs" }), ""));
    w.settle();
    w.answer(card_for(&w, &sid, "write")["id"].as_str().unwrap(), json!({ "behavior": "deny", "message": "not that file" }));
    let told = pi_told(&w, &mut pi, "e2");
    assert_eq!((told["behavior"].as_str(), told["message"].as_str()), (Some("deny"), Some("not that file")));
}

/// + New's Permissions for each agent: the session starts with the mode picked, as that agent takes it.
#[test]
fn each_mode_new_offers_claude_starts_it_with_that_mode() {
    let w = World::new();
    let modes = [("ask", "default"), ("auto", "auto"), ("edits", "acceptEdits"), ("plan", "plan")];
    for (i, (mode, claudes)) in modes.iter().enumerate() {
        started(&w, "claude", &w.home().to_string_lossy(), mode);
        assert_eq!(w.hosted.launched()[i].permissions, *mode);
        assert_eq!(crate::focus::permission_flags("claude", mode).unwrap().1, ["--permission-mode", claudes]);
    }
    started(&w, "claude", &w.home().to_string_lossy(), "skip");
    assert_eq!(w.hosted.launched()[4].permissions, "skip");
    assert_eq!(crate::focus::permission_flags("claude", "skip").unwrap().1, ["--dangerously-skip-permissions"]);
}

#[test]
fn each_mode_new_offers_pi_starts_it_with_that_mode() {
    let w = World::new();
    for (i, (mode, gate)) in [("ask", "all"), ("skip", "off")].iter().enumerate() {
        started(&w, "pi", &w.home().to_string_lossy(), mode);
        assert_eq!(w.hosted.launched()[i].permissions, *mode);
        assert_eq!(crate::focus::permission_flags("pi", mode).unwrap().0, Some(("CUE_PI_GATE", *gate)));
    }
    assert!(crate::focus::permission_flags("pi", "auto").is_err(), "a mode Pi doesn't have isn't offered");
}

#[test]
fn each_mode_new_offers_codex_starts_it_with_that_mode() {
    let w = World::new();
    for (i, mode) in ["ask", "edits", "skip"].iter().enumerate() {
        started(&w, "codex", &w.home().to_string_lossy(), mode);
        assert_eq!(w.hosted.launched()[i].permissions, *mode);
    }
    assert_eq!(crate::focus::permission_flags("codex", "skip").unwrap().1, ["--dangerously-bypass-approvals-and-sandbox"]);
}

#[test]
fn skip_all_lasts_when_a_hosted_claude_wakes() {
    let w = World::new();
    let sid = started(&w, "claude", &w.home().to_string_lossy(), "skip");
    w.hosted.exits(&sid);
    w.send_to(&sid, "carry on");
    let launched = w.hosted.launched();
    assert_eq!(launched.len(), 2, "woken for the message");
    assert_eq!(launched[1].permissions, "skip", "started again as it was started");
}

#[test]
fn a_claude_question_can_be_pick_any_and_every_pick_reaches_it() {
    let w = World::new();
    let a = w.session("q").claude();
    a.prompt("plan it");
    let q = json!({ "question": "Which bands?", "header": "Bands", "multiSelect": true, "options": [{ "label": "Working" }, { "label": "Waiting" }, { "label": "Done" }] });
    let ask = a.ask_questions(json!({ "questions": [q] }));
    let snap = w.snapshot();
    let card = snap.card("q");
    assert_eq!((card["kind"].as_str(), card["tool_input"]["questions"][0]["multiSelect"].as_bool()), (Some("question"), Some(true)));
    w.answer(&ask.id, json!({ "behavior": "allow", "answers": { "Which bands?": "Working, Done" } }));
    assert_eq!(ask.told().unwrap()["answers"]["Which bands?"], "Working, Done");
}

/// A hosted Pi's `ask_user` (its extension's question, through Pi's dialog, as pi/cue.ts asks it): one choice, or
/// pick-any. The answer Pi gets back carries every pick (the extension hands the model them as said).
fn pi_question_answered(multi: bool, answer: &str) {
    let w = World::new();
    let sid = started(&w, "pi", &w.home().to_string_lossy(), "");
    let mut pi = PiLines::default();
    let q = json!({ "question": "Which?", "header": "", "options": [{ "label": "A" }, { "label": "B" }, { "label": "C" }], "multiSelect": multi });
    let out = pi_writes(&w, &sid, &mut pi, &cue_ask_line("q1", json!({ "kind": "question", "tool_name": "ask_user", "tool_input": { "questions": [q] } })));
    assert!(out.is_empty(), "a question is never answered for you");
    w.settle();
    let card = card_for(&w, &sid, "ask_user");
    assert_eq!((card["kind"].as_str(), card["tool_input"]["questions"][0]["multiSelect"].as_bool()), (Some("question"), Some(multi)));
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Which?": answer } }));
    let told = pi_told(&w, &mut pi, "q1");
    assert_eq!((told["behavior"].as_str(), &told["answers"]), (Some("allow"), &json!({ "Which?": answer })), "{told}");
}

#[test]
fn a_hosted_pis_question_of_one_choice_is_answered() {
    pi_question_answered(false, "B");
}

#[test]
fn a_hosted_pis_question_can_be_pick_any_and_every_pick_reaches_it() {
    pi_question_answered(true, "A, C");
}

#[test]
fn a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card() {
    let w = World::new();
    let (_, project) = holder(&w);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    std::fs::create_dir_all(std::path::Path::new(&here).join(".claude")).unwrap();
    std::fs::write(std::path::Path::new(&here).join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make check)"], "deny": ["Bash(make deploy)"] } }).to_string()).unwrap();
    let sid = started(&w, "pi", &here, "ask");
    let mut pi = PiLines::default();
    let bash = |id: &str, c: &str| pi_gate(id, "permission", "bash", json!({ "command": c }), "");
    pi_writes(&w, &sid, &mut pi, &bash("c1", "make check"));
    assert_eq!(pi_told(&w, &mut pi, "c1")["behavior"], "allow", "answered yes at once");
    assert!(w.snapshot().cards_of(&sid).is_empty(), "no card for it");
    pi_writes(&w, &sid, &mut pi, &bash("c2", "make deploy"));
    pi_writes(&w, &sid, &mut pi, &bash("c3", "make check && rm -rf x"));
    w.settle();
    assert!(answered(&w, "c2").is_none() && answered(&w, "c3").is_none(), "the rest wait on you");
    assert_eq!(w.snapshot().cards_of(&sid).len(), 2);
}

/// Claude Code runs the commands you allowed (your settings' and the project's `permissions.allow`) without asking
/// Cue at all: Cue passes it no allow list. What Cue can stop is that it reads them: so a hosted Claude starts in the
/// project's folder, where its `.claude/settings.local.json` is, under Ask in Claude Code's own default mode, with none
/// of the switches that leave settings files unread (`--setting-sources`, `--bare`, `CLAUDE_CODE_SIMPLE`).
#[test]
fn a_hosted_claude_starts_where_claude_code_reads_the_commands_you_allowed() {
    let w = World::new();
    let (_, project) = holder(&w);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    std::fs::create_dir_all(std::path::Path::new(&here).join(".claude")).unwrap();
    std::fs::write(std::path::Path::new(&here).join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make check)"] } }).to_string()).unwrap();
    started(&w, "claude", &here, "ask");
    let l = w.hosted.launched().into_iter().last().unwrap();
    assert_eq!((l.cwd.as_str(), l.permissions.as_str()), (here.as_str(), "ask"));
    let spec = crate::hosted::Spec { agent: l.agent, cwd: l.cwd.into(), start: l.start, permissions: l.permissions, model: l.model, args: l.args, program: crate::hosted::Program::Agent, machine: l.machine };
    let c = crate::hosted::for_host(&spec).unwrap();
    assert_eq!(c.cwd, here, "started in the project's folder");
    let flag = |f: &str| c.argv.iter().position(|a| a == f);
    for off in ["--setting-sources", "--bare", "--settings", "--dangerously-skip-permissions"] {
        assert!(flag(off).is_none(), "{off} in {:?}", c.argv);
    }
    assert_eq!(flag("--permission-mode").map(|i| c.argv[i + 1].as_str()), Some("default"), "{:?}", c.argv);
    assert!(c.env.iter().all(|(k, _)| k != "CLAUDE_CODE_SIMPLE"), "settings read");
}

/// A push to main from session `s`'s hook waits on a one-way card; your no goes back to it.
fn a_push_to_main_waits(w: &World, s: &crate::testing::Agent) {
    let ask = s.guard_bash("git push origin HEAD:main", "work").expect("a push to main waits");
    let snap = w.snapshot();
    let card = snap.cards().into_iter().find(|c| c["id"] == ask.id.as_str()).expect("its card");
    assert_eq!(card["one_way"], json!(true), "{card}");
    w.answer(&ask.id, json!({ "behavior": "deny" }));
    assert_eq!(ask.told().unwrap()["behavior"], "deny");
    assert!(s.guard_bash("git push origin work", "work").is_none(), "its own branch passes");
}

#[test]
fn ask_me_before_holds_a_hosted_claudes_push() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    let s = w.session(&h).claude().hosted().in_folder(w.home());
    a_push_to_main_waits(&w, &s);
}

#[test]
fn ask_me_before_holds_a_terminal_pis_push() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    let s = w.session(&h).pi().in_folder(w.home());
    a_push_to_main_waits(&w, &s);
}

#[test]
fn ask_me_before_holds_a_terminal_codexs_push() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    let s = w.session(&h).codex().in_folder(w.home());
    a_push_to_main_waits(&w, &s);
}

#[test]
fn ask_me_before_holds_a_hosted_pis_push() {
    let w = World::new();
    let (_, project) = holder(&w);
    new_lead(&w, &project);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    let sid = started(&w, "pi", &here, "");
    let mut pi = PiLines::default();
    // Its extension's guard: every bash call, with the branch checked out in its folder.
    let guard = |id: &str, cmd: &str| pi_gate(id, "guard", "bash", json!({ "command": cmd }), "main");
    pi_writes(&w, &sid, &mut pi, &guard("g1", "ls"));
    assert_eq!(pi_told(&w, &mut pi, "g1")["behavior"], "pass", "an everyday command passes");
    pi_writes(&w, &sid, &mut pi, &guard("g2", "git push"));
    w.settle();
    assert!(answered(&w, "g2").is_none(), "a plain push on main waits on you");
    let id = w.snapshot().cards_of(&sid).into_iter().find(|c| c["one_way"] == json!(true)).expect("a one-way card")["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "deny" }));
    assert_eq!(pi_told(&w, &mut pi, "g2")["behavior"], "deny", "Pi's guard reads your no");
}

/// A Desk item routed to a hosted Pi (it's "cue-teams"): (the main repository, the project, the item's copy, the Pi).
fn routed_to_a_hosted_pi(w: &World) -> (std::path::PathBuf, String, String, String) {
    let dir = super::team::main_repo(w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), "hello", "cue-teams", &opts).unwrap();
    let h = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&h, HostedEvent::Taken { text: "hello".into() });
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let d = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap()["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    w.advance(1000);
    ends(w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    w.advance(1000);
    let it = item(w, &project, "Header jumps");
    assert_eq!(it["holder"]["sid"].as_str(), Some(h.as_str()), "the Pi holds it: {it}");
    let o = w.hub().session_origin(&h).unwrap();
    assert_eq!((o.harness.as_str(), o.hosted), ("pi", true), "a hosted Pi");
    let copy = it["tree"]["path"].as_str().expect("given a copy").to_string();
    (dir, project, copy, h)
}

/// A hosted Pi holding a Desk item: its extension's guard asks (Pi's protocol) are checked as a Claude holder's are.
/// An edit outside its copy is stopped, one in it runs; a test run goes as its Desk's Tests setting says.
#[test]
fn a_hosted_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says() {
    let w = World::new();
    let (dir, project, copy, h) = routed_to_a_hosted_pi(&w);
    let mut pi = PiLines::default();
    let guard = |id: &str, tool: &str, input: Value| pi_gate(id, "guard", tool, input, if tool == "bash" { "main" } else { "" });
    pi_writes(&w, &h, &mut pi, &guard("e1", "edit", json!({ "path": dir.join("a.txt") })));
    let told = pi_told(&w, &mut pi, "e1");
    let why = told["message"].as_str().unwrap_or_default();
    assert!(told["behavior"] == "deny" && why.contains("a.txt is outside it") && why.contains(&copy), "{told}");
    pi_writes(&w, &h, &mut pi, &guard("e2", "write", json!({ "path": format!("{copy}/a.txt") })));
    assert_eq!(pi_told(&w, &mut pi, "e2")["behavior"], "pass", "in its copy");
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    pi_writes(&w, &h, &mut pi, &guard("t1", "bash", json!({ "command": format!("cd {copy} && pytest") })));
    let told = pi_told(&w, &mut pi, "t1");
    assert!(told["behavior"] == "deny" && told["message"].as_str().unwrap_or_default().contains("tests are off on this Desk"), "{told}");
    pi_writes(&w, &h, &mut pi, &guard("t2", "bash", json!({ "command": format!("cd {copy} && cargo build") })));
    assert_eq!(pi_told(&w, &mut pi, "t2")["behavior"], "pass", "the rest of its work runs");
    save(&project, Place::Repo, &json!({ "tests": "all" })).unwrap();
    pi_writes(&w, &h, &mut pi, &guard("t3", "bash", json!({ "command": format!("cd {copy} && pytest") })));
    assert_eq!(pi_told(&w, &mut pi, "t3")["behavior"], "pass");
}

#[test]
fn a_codex_holders_test_runs_go_as_its_desks_tests_setting_says() {
    let w = World::new();
    let (dir, project, _, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy");
    let s = w.session(&h).codex().in_folder(&dir);
    // Codex's hook sends its shell commands as Bash.
    let bash = |c: &str| s.guard_tool("Bash", json!({ "command": c }));
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    let told: Value = bash("cargo test").expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    assert!(told["message"].as_str().unwrap().contains("tests are off on this Desk"), "{told}");
    assert!(bash("cargo build").is_none(), "the rest of its work runs");
    save(&project, Place::Repo, &json!({ "tests": "all" })).unwrap();
    assert!(bash("cargo test").is_none());
}
