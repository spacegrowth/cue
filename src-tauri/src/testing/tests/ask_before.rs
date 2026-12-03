//! Ask me before (one_way.rs, hub/guard.rs): asked once as a project's Desk gets a lead, an earlier One-way setting
//! carried over, sent to every session on the Desk, and each ticked step checked for real: the session's hook (or a
//! hosted Pi's extension) waits on a card.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::{Answer, Ask, AskKind, HostedEvent};
use crate::testing::{until, World};
use serde_json::{json, Value};

fn ask_before(w: &World, project: &str) -> Value {
    desk(w, project)["ask_before"].clone()
}

#[test]
fn the_question_is_asked_once_and_an_earlier_one_way_setting_carries_over() {
    let w = World::new();
    let (h, project) = holder(&w);
    // An earlier One-way setting is what the question starts from, once the Desk gets a lead.
    crate::config::set("project.oneway", json!({ project.as_str(): ["push", "deploy"] })).unwrap();
    let d = new_lead(&w, &project);
    let ab = ask_before(&w, &project);
    assert_eq!((ab["asked"].clone(), ab["ticks"].clone()), (json!(false), json!(["push", "deploy"])), "{ab}");
    // Your answer: saved (asked from then on), a step Cue can't check kept, and every session on the Desk told.
    let saved = w.hub().ask_before_set(&project, Some(&["main".to_string(), "deploy".to_string()])).unwrap();
    w.settle();
    assert_eq!(saved, vec!["main", "deploy"]);
    assert_eq!(ask_before(&w, &project)["asked"], json!(true));
    for sid in [&h, &d] {
        assert!(sent_to(&w, sid).iter().any(|t| t.starts_with("Ask me before, changed by the user just now") && t.contains("replaces any earlier")), "{sid}: {:?}", sent_to(&w, sid));
    }
    // An item routed carries the rule.
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    let id = item(&desk(&w, &project), "Header jumps")["id"].as_str().unwrap().to_string();
    let words = sent_to(&w, &h).into_iter().find(|t| t.contains(&format!("#{id}"))).unwrap();
    assert!(words.contains("Ask me before, as the user set it for this project") && words.contains("a push to main or master"), "{words}");
}

#[test]
fn not_now_keeps_the_setting_and_never_asks_again() {
    let w = World::new();
    let (_, project) = holder(&w);
    new_lead(&w, &project);
    let ab = ask_before(&w, &project);
    assert_eq!((ab["asked"].clone(), ab["ticks"].clone()), (json!(false), json!(["main", "release", "data"])), "never set: all three ticked: {ab}");
    assert_eq!(w.hub().ask_before_set(&project, None).unwrap(), vec!["main"]);
    w.settle();
    let ab = ask_before(&w, &project);
    assert_eq!(ab["asked"], json!(true), "{ab}");
    assert_eq!(crate::desk::one_way::kinds(&project), vec!["main"], "the default, as it was");
}

#[test]
fn each_ticked_step_waits_on_your_yes_and_only_on_a_desk() {
    let w = World::new();
    let (h, project) = holder(&w);
    let s = w.session(&h).in_folder(w.home());
    // No Desk on the project yet: nothing is checked.
    assert!(s.guard_bash("git push origin main", "main").is_none(), "no Desk: it passes");
    new_lead(&w, &project);
    // A push to main waits on a one-way card; your yes lets it run.
    let ask = s.guard_bash("git push origin HEAD:main", "crew/x").expect("a push to main waits");
    let snap = w.snapshot();
    let card = snap.cards().into_iter().find(|c| c["id"] == ask.id.as_str()).expect("its card");
    assert_eq!(card["one_way"], json!(true), "{card}");
    w.answer(&ask.id, json!({"behavior": "allow"}));
    assert_eq!(ask.told().unwrap()["behavior"], "allow");
    // A crew branch pushed isn't main; a plain push from main is.
    assert!(s.guard_bash("git push origin crew/x", "crew/x").is_none());
    assert!(s.guard_bash("git push", "main").is_some());
    // Deleting files: not in the default, asked about once ticked. Outside the project (a temp file) never.
    assert!(s.guard_bash("rm -rf src", "main").is_none(), "not ticked");
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    assert!(s.guard_bash("rm -rf src", "main").is_some());
    assert!(s.guard_bash("rm -rf /tmp/cue-scratch", "main").is_none());
    assert!(s.guard_bash("scripts/release.sh 0.2.0 \"notes\"", "main").is_some());
    assert!(s.guard_bash("cat scripts/release.sh", "main").is_none(), "reading it isn't releasing");
}

fn guard_ask(request_id: &str, command: &str, branch: &str) -> HostedEvent {
    let input = json!({ "command": command });
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind: AskKind::Guard, tool_name: "bash".into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: branch.into(), form: Value::Null })
}

fn answered(w: &World, request_id: &str) -> Option<String> {
    w.hosted.answers().into_iter().find(|(_, r, _)| r == request_id).map(|(_, _, a)| match a {
        Answer::Decision(d) => d.behavior,
        Answer::Input { .. } => "input".into(),
    })
}

#[test]
fn a_hosted_pi_is_checked_the_same_way() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    // Not ticked: it passes at once.
    w.hosted_says(&h, guard_ask("g1", "rm -rf src", "main"));
    w.settle();
    assert_eq!(answered(&w, "g1").as_deref(), Some("pass"));
    // Ticked: a card, and your no goes back to it.
    w.hosted_says(&h, guard_ask("g2", "git push origin main", "main"));
    w.settle();
    assert_eq!(answered(&w, "g2"), None, "waits for you");
    let snap = w.snapshot();
    let id = snap.cards_of(&h).into_iter().find(|c| c["one_way"] == json!(true)).expect("a one-way card")["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({"behavior": "deny"}));
    until("the hosted guard answered", || answered(&w, "g2").is_some());
    assert_eq!(answered(&w, "g2").as_deref(), Some("deny"));
}

/// On another machine a push to main always waits on your yes: no Desk on its project, nothing ticked. Its other
/// steps pass as anywhere without a Desk.
#[test]
fn a_push_to_main_from_another_machine_always_waits_on_your_yes() {
    let w = World::new();
    let s = w.session("on-box").on_machine("box").in_folder(std::path::Path::new("/srv/app"));
    let ask = s.guard_bash("git push origin main", "work").expect("a push to main from a machine waits");
    let snap = w.snapshot();
    let card = snap.cards().into_iter().find(|c| c["id"] == ask.id.as_str()).expect("its card");
    assert_eq!(card["one_way"], json!(true), "{card}");
    w.answer(&ask.id, json!({"behavior": "deny"}));
    assert_eq!(ask.told().unwrap()["behavior"], "deny");
    assert!(s.guard_bash("git push", "main").is_some(), "a plain push from main");
    assert!(s.guard_bash("git push origin desk/12", "desk/12").is_none(), "its own branch isn't main");
    assert!(s.guard_bash("rm -rf build", "main").is_none(), "no Desk: deleting isn't asked about");
    // This Mac, no Desk: it passes as before.
    let here = w.session("here").in_folder(w.home());
    assert!(here.guard_bash("git push origin main", "main").is_none());
}

/// #1197: with every step Cue can check ticked, the everyday commands a session runs (cd, git status, git log, a
/// scratch folder made and written) never wait on a card; only what deletes a file of the project does, as the
/// command #1201 ran did at its end.
#[test]
fn everyday_commands_never_wait_with_every_step_ticked() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "push".into(), "release".into(), "data".into()])).unwrap();
    let s = w.session(&h).in_folder(w.home());
    for plain in [
        "git status",
        "cd /Users/me/dev/app && git status",
        "cd /Users/me/dev/app; git log --oneline -8 --grep=\"#895\"; git branch -a | grep -i 895",
        "S=/private/tmp/claude-501/x/scratchpad; mkdir -p $S/shots; cat > $S/a.py <<'EOF'\nimport os\nos.remove('x')\nEOF\npython3 -I $S/a.py",
        "rm -rf /private/tmp/claude-501/x/scratchpad/shots",
    ] {
        assert!(s.guard_bash(plain, "desk/1").is_none(), "asked about: {plain}");
    }
    assert!(s.guard_bash("cd /Users/me/dev/app; mkdir -p $S/shots; npx playwright test zz; rm tests/ui/specs/zz-1201.spec.mjs", "desk/1").is_some(), "a project file deleted still waits");
}

/// #1219: your yes on Cue's push-to-main card answers Claude Code's own ask for that same push (the project's own
/// ask-before-push rule), so a push asks you once. Only that session's same command, once, and right after your yes;
/// a no answers nothing; a session with no Desk (no card of Cue's) is still asked by the project's rule.
#[test]
fn your_yes_on_cues_push_card_answers_the_agents_own_ask_for_that_push() {
    const PUSH: &str = "git push origin main 2>&1 | tail -2";
    let w = World::new();
    let (h, project) = holder(&w);
    let s = w.session(&h).in_folder(w.home());
    let carded = |id: &str| w.snapshot().cards().iter().any(|c| c["id"] == id);
    let allow = || json!({"behavior": "allow"});
    // No Desk: Cue's check passes, and Claude Code's own ask is a card as before.
    assert!(s.guard_bash(PUSH, "main").is_none());
    let plain = s.ask_bash(PUSH);
    assert!(carded(&plain.id), "without a Desk the project's rule still asks");
    w.answer(&plain.id, allow());
    new_lead(&w, &project);
    // Your yes on Cue's card: the agent's own ask for the same push is answered with it, no second card.
    let guard = s.guard_bash(PUSH, "main").expect("a push to main waits");
    w.answer(&guard.id, allow());
    assert_eq!(guard.told().unwrap()["behavior"], "allow");
    let own = s.ask_bash(PUSH);
    assert_eq!(own.told().expect("answered at once")["behavior"], "allow");
    assert!(!carded(&own.id), "no second card");
    assert_eq!(w.snapshot().history(&own.id)["outcome"], crate::hub::said_yes::SAID);
    // Once: the same push asked again is a card.
    let again = s.ask_bash(PUSH);
    assert!(again.told().is_none() && carded(&again.id), "a yes answers one ask");
    w.answer(&again.id, allow());
    // Another command, or another session, after your yes: a card.
    let guard = s.guard_bash(PUSH, "main").expect("waits");
    w.answer(&guard.id, allow());
    let other_cmd = s.ask_bash("git push origin main --force");
    assert!(carded(&other_cmd.id), "not the call you said yes to");
    w.answer(&other_cmd.id, allow());
    let other = w.session("other-session").in_folder(w.home());
    let theirs = other.ask_bash(PUSH);
    assert!(carded(&theirs.id), "another session's ask");
    w.answer(&theirs.id, allow());
    // Asked long after your yes: a card.
    w.advance(5 * 60_000);
    let late = s.ask_bash(PUSH);
    assert!(carded(&late.id), "your yes stands only a little while");
    w.answer(&late.id, allow());
    // A no on Cue's card answers nothing.
    let guard = s.guard_bash(PUSH, "main").expect("waits");
    w.answer(&guard.id, json!({"behavior": "deny"}));
    let after_no = s.ask_bash(PUSH);
    assert!(after_no.told().is_none() && carded(&after_no.id), "a no isn't a yes");
}

/// A new Desk's usual ticks are for a project never asked: started on a project you already answered for (a second
/// Desk in a folder filed under it), your answer stays and nobody is told a rule changed. It once put the usual ticks
/// over your own, and every session on the project's other Desks, hundreds, was told.
#[test]
fn a_new_desks_usual_ticks_never_replace_an_answer_you_gave() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    // Never asked: the new Desk's ticks are saved, as your answer would be.
    assert_eq!(w.hub().ask_before_start(&project, &["main".to_string(), "release".to_string(), "data".to_string()]).unwrap(), vec!["main", "release", "data"]);
    assert_eq!(ask_before(&w, &project)["asked"], json!(true));
    // Your own answer since.
    w.hub().ask_before_set(&project, Some(&["main".to_string()])).unwrap();
    ends(&w, &d, "Noted.");
    w.settle();
    let told = |sid: &str| sent_to(&w, sid).iter().filter(|t| t.starts_with("Ask me before, changed")).count();
    let before = (told(&h), told(&d));
    // Another Desk started on the project: its usual ticks change nothing, and nobody hears of it.
    assert_eq!(w.hub().ask_before_start(&project, &["main".to_string(), "release".to_string(), "data".to_string()]).unwrap(), vec!["main"]);
    ends(&w, &d, "Noted.");
    w.settle();
    assert_eq!(crate::desk::one_way::kinds(&project), vec!["main"], "your answer, as it was");
    assert_eq!((told(&h), told(&d)), before, "nobody was told");
}

#[test]
fn a_change_wakes_no_paused_session_and_reaches_the_running_ones() {
    let w = World::new();
    let (resting, project) = holder(&w);
    let d = new_lead(&w, &project);
    // One holder's Claude ended with its turn: paused, as most of a long-lived Desk's sessions are.
    w.hosted.exits(&resting);
    w.hosted_says(&resting, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    w.settle();
    let launches = w.hosted.launched().len();
    w.hub().ask_before_set(&project, Some(&["main".to_string(), "release".to_string()])).unwrap();
    w.settle();
    assert_eq!(w.hosted.launched().len(), launches, "nothing started again just to be told");
    assert!(!sent_to(&w, &resting).iter().any(|t| t.starts_with("Ask me before, changed")), "{:?}", sent_to(&w, &resting));
    // The lead, running (busy with that news, it hears this once its turn ends), is told.
    ends(&w, &d, "Noted.");
    assert!(sent_to(&w, &d).iter().any(|t| t.contains("Ask me before, changed by the user just now")), "the running lead is told: {:?}", sent_to(&w, &d));
}
