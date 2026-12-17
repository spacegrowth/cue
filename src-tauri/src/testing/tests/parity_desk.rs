//! The Desk on Pi and Codex as on Claude (#1714, tests/parity/desk.mjs): an item routed to a new Pi or Codex holder
//! gets its brief and Cue's lines, its check steps are kept on the item, its DONE lands only its own work, its delete
//! or push is held while you're away, and an ask it waits on shows on its item. The rest: parity_desk_more.rs.

use super::desk::{desk, ends, sent_to};
use super::desk_commit::item;
use super::desk_pi::desk_of;
use super::team::{git, main_repo};
use crate::hosted::{Agent, Answer, Ask, AskKind, HostedEvent, PiLines};
use crate::hub::HELD_WORDS;
use crate::testing::{until, World};
use serde_json::{json, Value};
use std::path::PathBuf;

/// A repository whose Desk a Claude lead runs, and an item it routed to a new holder of `agent` ("pi", "codex"), that
/// holder at work on it: (repo, project, item id, holder, the item's copy).
pub(super) fn routed_to(w: &World, agent: &str) -> (PathBuf, String, String, String, PathBuf) {
    let dir = main_repo(w);
    let (project, lead) = desk_of(w, Agent::Claude);
    ends(w, &lead, &format!("ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> new | agent: {agent} | why: the user asked for it"));
    w.advance(1000);
    let it = item(w, &project, "Header jumps");
    let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("no holder: {it}")).to_string();
    assert_eq!(w.snapshot().session(&h)["harness"], agent, "the holder is {agent}");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {it}")));
    let first = sent_to(w, &h).first().cloned().unwrap_or_default();
    w.hosted_says(&h, HostedEvent::Taken { text: first });
    w.settle();
    (dir, project, it["id"].as_str().unwrap().to_string(), h, copy)
}

fn agent_of(name: &str) -> Agent {
    if name == "pi" { Agent::Pi } else { Agent::Codex }
}

/// A hosted session's ask, as its driver makes it.
pub(super) fn ask(request_id: &str, kind: AskKind, tool: &str, input: Value, message: &str) -> HostedEvent {
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind, tool_name: tool.into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: String::new(), message: message.into(), form: Value::Null })
}

/// The decision a hosted session's request `request_id` got, and its message.
pub(super) fn answered(w: &World, request_id: &str) -> Option<(String, String)> {
    w.hosted.answers().into_iter().find(|(_, r, _)| r == request_id).map(|(_, _, a)| match a {
        Answer::Decision(d) => (d.behavior, d.message.unwrap_or_default()),
        Answer::Input { .. } => ("input".into(), String::new()),
    })
}

fn brief_and_lines_reach(agent: &str) {
    let w = World::new();
    let (_, _, id, h, _) = routed_to(&w, agent);
    let l = w.hosted.launched().into_iter().rfind(|l| l.agent == agent_of(agent)).expect("the holder started");
    let args = l.args.join(" ");
    assert!(args.contains("INBOX: a few words | the message") && args.contains("DECIDED:"), "Cue's lines in what it starts with: {args}");
    let brief = sent_to(&w, &h).into_iter().find(|t| t.contains(&format!("#{id}"))).unwrap_or_else(|| panic!("no brief: {:?}", sent_to(&w, &h)));
    assert!(brief.contains("Header jumps") && brief.contains("it stays put"), "its title and done-when: {brief}");
}

#[test]
fn a_pi_holder_gets_its_items_brief_and_cues_lines() {
    brief_and_lines_reach("pi");
}

#[test]
fn a_codex_holder_gets_its_items_brief_and_cues_lines() {
    brief_and_lines_reach("codex");
}

fn check_steps_kept(agent: &str) {
    let w = World::new();
    let (_, project, id, h, copy) = routed_to(&w, agent);
    std::fs::write(copy.join("a.txt"), "a\n").unwrap();
    let before = sent_to(&w, &h).len();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}\nCHECK: #{id} | Where: the Desk | Do: scroll the list of items | Expect: the header stays at the top"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["check"], json!({ "kind": "try", "text": "scroll the list of items", "where": "the Desk", "do": "scroll the list of items", "expect": "the header stays at the top" }), "{it}");
    assert_eq!(sent_to(&w, &h).len(), before, "nothing sent back: {:?}", sent_to(&w, &h));
}

#[test]
fn a_pi_holders_check_steps_are_kept_on_its_item() {
    check_steps_kept("pi");
}

#[test]
fn a_codex_holders_check_steps_are_kept_on_its_item() {
    check_steps_kept("codex");
}

fn lands_only_its_own(agent: &str) {
    let w = World::new();
    let (dir, project, id, h, copy) = routed_to(&w, agent);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    // Another session edits the README in the main checkout and leaves it unsaved.
    let other = w.session("other").claude().in_folder(&dir);
    other.prompt("tidy the README");
    std::fs::write(dir.join("README"), "someone's unsaved edit\n").unwrap();
    other.stop("Tidied.");
    // The holder's own work, in its copy: one file committed there, one not.
    std::fs::write(copy.join("a.txt"), "a\n").unwrap();
    git(&copy, &["add", "a.txt"]);
    git(&copy, &["commit", "-q", "-m", "wip"]);
    std::fs::write(copy.join("b.txt"), "b\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), before, "one commit on the main line");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt", "only its own files");
    assert_eq!(std::fs::read_to_string(dir.join("README")).unwrap(), "someone's unsaved edit\n");
    assert_eq!(git(&dir, &["status", "--porcelain", "--", "README"]).trim(), "M README", "the other session's edit stays out, unsaved");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["tree"].is_null() && !copy.exists(), "its copy is gone");
}

#[test]
fn a_pi_holders_done_lands_its_own_work_as_one_commit() {
    lands_only_its_own("pi");
}

#[test]
fn a_codex_holders_done_lands_its_own_work_as_one_commit() {
    lands_only_its_own("codex");
}

/// Ask me before ticked for pushes to main, releases and deletes, on the project of Desk `project`.
fn ask_first(w: &World, project: &str) {
    let of = w.hub().read(|st| st.desk.project_of(project).to_string());
    w.hub().ask_before_set(&of, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
}

fn held(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["held"].as_array().cloned().unwrap_or_default()
}

fn away(w: &World, project: &str, on: bool) {
    w.hub().desk_away_set(project, &json!({ "on": on, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
}

/// A guard ask from Cue's Pi extension (pi/cue.ts `askHosted`: Pi's `input` dialog titled `cue:ask`) for `command`
/// on branch `branch`, read by Pi's own protocol (hosted/pi.rs) and handed to the hub as its session does; once Cue
/// answers, the decision written back to Pi (`extension_ui_response`), as its extension reads it. `waits`: it's left
/// waiting on a card, so None (no answer) is what it gets; else its answer is waited for (given on a thread of its own).
fn pi_guard(w: &World, h: &str, pi: &mut PiLines, id: &str, command: &str, branch: &str, waits: bool) -> Option<Value> {
    let ask = json!({ "kind": "guard", "tool_name": "bash", "tool_input": { "command": command }, "branch": branch });
    let line = json!({ "type": "extension_ui_request", "id": id, "method": "input", "title": "cue:ask", "placeholder": ask.to_string() }).to_string();
    let (events, out) = pi.read(&line);
    assert!(out.is_empty() && !events.is_empty(), "read as an ask, nothing answered by the protocol itself: {out:?}");
    for e in events {
        w.hosted_says(h, e);
    }
    w.settle();
    if !waits {
        until("Cue answered Pi's ask", || w.hosted.answers().iter().any(|(_, r, _)| r == id));
    }
    pi_told(w, pi, id)
}

/// The decision Pi's extension reads for its ask `id`, once Cue answered it.
fn pi_told(w: &World, pi: &mut PiLines, id: &str) -> Option<Value> {
    let given = w.hosted.answers().into_iter().find(|(_, r, _)| r == id).map(|(_, _, a)| a)?;
    let lines = pi.answer(id, &given).unwrap();
    let r: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((r["type"].as_str(), r["id"].as_str()), (Some("extension_ui_response"), Some(id)), "{r}");
    Some(serde_json::from_str(r["value"].as_str().expect("the decision as JSON")).unwrap())
}

/// A Pi holder's guard asks come from its extension through Pi's own protocol: while you're away its delete and push
/// are held (told at once, no card), listed, and only what you allowed runs, once.
#[test]
fn a_pi_holders_delete_and_push_are_held_while_away() {
    let w = World::new();
    let (_, project, _, h, _) = routed_to(&w, "pi");
    ask_first(&w, &project);
    away(&w, &project, true);
    let mut pi = PiLines::default();
    for (id, command) in [("g1", "rm -rf build"), ("g2", "git push origin main")] {
        let told = pi_guard(&w, &h, &mut pi, id, command, "main", false).expect("answered at once");
        assert_eq!((told["behavior"].as_str(), told["message"].as_str()), (Some("deny"), Some(HELD_WORDS)), "{command}: {told}");
    }
    assert!(w.snapshot().cards_of(&h).iter().all(|c| c["one_way"] != json!(true)), "no card");
    let list = held(&w, &project);
    assert_eq!(list.iter().map(|x| (x["what"].as_str().unwrap(), x["command"].as_str().unwrap())).collect::<Vec<_>>(), vec![("delete files", "rm -rf build"), ("push", "git push origin main")], "{list:?}");
    // It carries on with the rest and its turn ends; your answers reach it then.
    ends(&w, &h, "Carried on with the rest.");
    w.hub().desk_held_answer(list[1]["id"].as_str().unwrap(), true).unwrap();
    w.hub().desk_held_answer(list[0]["id"].as_str().unwrap(), false).unwrap();
    w.settle();
    let words = sent_to(&w, &h).into_iter().find(|t| t.contains("The owner answered")).expect("told once both are answered");
    assert!(words.contains("1. NO") && words.contains("2. ALLOWED"), "{words}");
    // Only what you allowed runs, once.
    assert_eq!(pi_guard(&w, &h, &mut pi, "g3", "git push origin main", "main", false).expect("answered")["behavior"], "allow");
    assert_eq!(pi_guard(&w, &h, &mut pi, "g4", "rm -rf build", "main", false).expect("answered")["behavior"], "deny");
    assert_eq!(pi_guard(&w, &h, &mut pi, "g5", "git push origin main", "main", false).expect("answered")["behavior"], "deny", "once");
    // Back: Ask me before is a card again, and your no reaches Pi's extension.
    away(&w, &project, false);
    assert!(pi_guard(&w, &h, &mut pi, "g6", "git push origin HEAD:main", "crew/x", true).is_none(), "waits on a card");
    let card = w.snapshot().cards_of(&h).into_iter().find(|c| c["one_way"] == json!(true)).expect("a one-way card")["id"].as_str().unwrap().to_string();
    w.answer(&card, json!({ "behavior": "deny" }));
    until("Pi's ask answered", || w.hosted.answers().iter().any(|(_, r, _)| r == "g6"));
    assert_eq!(pi_told(&w, &mut pi, "g6").unwrap()["behavior"], "deny");
}

/// A Codex holder's guard is Cue's hook (trusted as its conversation opens): the same holds.
#[test]
fn a_codex_holders_delete_and_push_are_held_while_away() {
    let w = World::new();
    let (_, project, _, h, copy) = routed_to(&w, "codex");
    ask_first(&w, &project);
    let s = w.session(&h).codex().in_folder(&copy);
    away(&w, &project, true);
    let rm = s.guard_bash("rm -rf build", "main").expect("checked");
    let told = rm.told().expect("answered at once");
    assert_eq!((told["behavior"].clone(), told["message"].clone()), (json!("deny"), json!(HELD_WORDS)), "{told}");
    let push = s.guard_bash("git push origin main", "main").expect("checked");
    assert_eq!(push.told().unwrap()["behavior"], "deny");
    assert!(w.snapshot().cards_of(&h).iter().all(|c| c["one_way"] != json!(true)), "no card");
    let list = held(&w, &project);
    assert_eq!(list.iter().map(|x| (x["what"].as_str().unwrap(), x["command"].as_str().unwrap())).collect::<Vec<_>>(), vec![("delete files", "rm -rf build"), ("push", "git push origin main")], "{list:?}");
    // It carries on with the rest and its turn ends; your answers reach it then.
    ends(&w, &h, "Carried on with the rest.");
    w.hub().desk_held_answer(list[1]["id"].as_str().unwrap(), true).unwrap();
    w.hub().desk_held_answer(list[0]["id"].as_str().unwrap(), false).unwrap();
    w.settle();
    let words = sent_to(&w, &h).into_iter().find(|t| t.contains("The owner answered")).expect("told once both are answered");
    assert!(words.contains("1. NO") && words.contains("2. ALLOWED"), "{words}");
    assert_eq!(s.guard_bash("git push origin main", "main").unwrap().told().unwrap()["behavior"], "allow");
    assert_eq!(s.guard_bash("rm -rf build", "main").unwrap().told().unwrap()["behavior"], "deny");
    away(&w, &project, false);
    assert!(s.guard_bash("git push origin HEAD:main", "main").expect("asked").told().is_none(), "waits on a card");
}

/// Its holder at its prompt, an ask it sent waits on you: the item needs you and shows it; answered, it's at work.
fn hidden_ask_shows(agent: &str, a: HostedEvent, rid: &str, shown: Option<&str>) {
    let w = World::new();
    let (_, project, _, h, _) = routed_to(&w, agent);
    ends(&w, &h, "Looking into it.");
    w.hosted_says(&h, a);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "needs_you", "{it}");
    assert!(it["ask"]["item_id"].is_string(), "its ask on the item: {it}");
    if let Some(text) = shown {
        assert_eq!(it["ask"]["text"], text, "{it}");
    }
    w.answer(it["ask"]["item_id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Keep it sticky?": "Yes" } }));
    until("its answer reached it", || answered(&w, rid).is_some());
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
}

#[test]
fn a_pi_holders_question_shows_on_its_item() {
    let q = json!({ "questions": [{ "question": "Keep it sticky?", "header": "Header", "options": [{ "label": "Yes", "description": "" }], "multiSelect": false }] });
    hidden_ask_shows("pi", ask("q1", AskKind::Question, "AskUserQuestion", q, ""), "q1", Some("Keep it sticky?"));
}

#[test]
fn a_codex_holders_command_ask_shows_on_its_item() {
    hidden_ask_shows("codex", ask("c1", AskKind::Permission, "Bash", json!({ "command": "make deploy" }), ""), "c1", None);
}
