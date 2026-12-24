//! The Inbox (hub/inbox.rs): a loop's run that ends with something for you puts up one message (one that passed
//! with nothing left for you, none), and ending again brings it back as new;
//! an `INBOX:` line in a reply is a message, only so many a turn and a run; an answer you gave is kept as Done.

use super::loops::loops_more::{git, now, repo, start, takes, write};
use crate::db::{InboxMsg, Loop};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

/// The Inbox as the window gets it.
fn inbox(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list()
}

/// The hosted session's turn ends saying `text` (and what follows it has run).
fn ends_saying(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

/// No reviewer: a passing check is green at once.
fn no_reviewer(l: &mut Loop) {
    l.reviewer_model = Some("off".into());
}

#[test]
fn a_run_that_passes_with_nothing_left_for_you_puts_nothing_in_the_inbox() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, no_reviewer);
    write(&dir, "fixed", "");
    ends_saying(&w, &run.session_id, "Fixed it.");
    assert_eq!(now(&run.id).status, "green");
    assert!(inbox(&w).is_empty(), "routine news: {:?}", inbox(&w));
}

/// A loop on main that commits when green: its green run leaves you the commit, so it has a message.
fn on_main(w: &World) -> (String, crate::db::Run) {
    let dir = repo(w, "proj", "main");
    let run = start(w, &dir, |l| {
        no_reviewer(l);
        l.on_green = "commit".into();
    });
    (dir, run)
}

#[test]
fn a_run_that_ends_is_one_message_and_ending_again_brings_it_back_unread() {
    let w = World::new();
    let (dir, run) = on_main(&w);
    assert!(inbox(&w).is_empty(), "nothing while it works");
    write(&dir, "fixed", "");
    ends_saying(&w, &run.session_id, "Fixed it.");
    assert_eq!(now(&run.id).status, "green");
    let got = inbox(&w);
    let id = format!("loop:{}", run.id);
    assert_eq!(got.len(), 1, "{got:?}");
    let m = &got[0];
    assert_eq!((m.id.as_str(), m.kind.as_str(), m.run_id.as_str(), m.session_id.as_str()), (id.as_str(), "loop", run.id.as_str(), run.session_id.as_str()));
    assert_eq!((m.title.as_str(), m.body.as_str(), m.read_ms, m.done_ms), ("Make the tests pass finished", "The check passes. It's on main: committing there waits for you.", None, None));
    // Archived: it stays, in the Archive.
    w.hub().inbox_mark(&id, false, true);
    let done = inbox(&w);
    assert!(done[0].read_ms.is_some() && done[0].done_ms.is_some(), "{done:?}");
    // Fixes sent, green again: the same message, new again.
    w.hub().loop_act(&run.id, "fixes", "Also rename the helper").unwrap();
    w.settle();
    takes(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "working");
    ends_saying(&w, &run.session_id, "Renamed.");
    assert_eq!(now(&run.id).status, "green");
    let again = inbox(&w);
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!((again[0].id.as_str(), again[0].read_ms, again[0].done_ms), (id.as_str(), None, None));
    assert!(again[0].at_ms >= done[0].at_ms);
}

#[test]
fn a_run_out_of_rounds_says_it_stopped_and_why() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        no_reviewer(l);
        l.max_rounds = 1;
        l.more.name = "Chart fixes".into();
    });
    write(&dir, "app.txt", "still broken\n");
    ends_saying(&w, &run.session_id, "Tried.");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "rounds"));
    let got = inbox(&w);
    assert_eq!(got.iter().map(|m| (m.kind.as_str(), m.title.as_str(), m.body.as_str())).collect::<Vec<_>>(), [("loop", "Chart fixes stopped", r.why.as_str())]);
}

#[test]
fn an_inbox_line_is_a_message_three_a_turn_and_five_a_run() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, no_reviewer);
    let sid = run.session_id.clone();
    write(&dir, "app.txt", "one\n");
    ends_saying(&w, &sid, "Looked.\nINBOX: First | one\nINBOX: Second\n- **INBOX:** Third | three\nINBOX: Fourth | dropped");
    let msgs = |w: &World| inbox(w).into_iter().filter(|m| m.kind == "msg").collect::<Vec<_>>();
    let got = msgs(&w);
    let mut titles: Vec<(&str, &str)> = got.iter().map(|m| (m.title.as_str(), m.body.as_str())).collect();
    titles.sort();
    assert_eq!(titles, [("First", "one"), ("Second", ""), ("Third", "three")]);
    assert!(got.iter().all(|m| m.run_id == run.id && m.session_id == sid && m.read_ms.is_none() && m.done_ms.is_none()), "{got:?}");
    assert_eq!(got.iter().map(|m| m.id.as_str()).collect::<std::collections::HashSet<_>>().len(), 3, "each its own id");
    // The next round's turn: only two more fit the run.
    assert_eq!(now(&run.id).status, "working");
    takes(&w, &sid);
    write(&dir, "app.txt", "two\n");
    ends_saying(&w, &sid, "INBOX: Fifth | 5\nINBOX: Sixth | 6\nINBOX: Seventh | dropped");
    let got = msgs(&w);
    assert_eq!(got.len(), 5, "{got:?}");
    assert!(got.iter().any(|m| m.title == "Sixth") && !got.iter().any(|m| m.title == "Seventh"));
}

#[test]
fn a_loops_message_comes_with_its_files_copied_into_cues_folder() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, no_reviewer);
    std::fs::create_dir_all(format!("{dir}/out")).unwrap();
    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
    write(&dir, "out/chart.svg", SVG);
    write(&dir, "out/report.html", "<p>hi</p>");
    let shot = w.home().join("shot.png");
    std::fs::write(&shot, b"not really a png").unwrap();
    let said = format!("Charted it.\nINBOX: Two charts | Both start at zero.\nATTACH: out/chart.svg\nATTACH: `{}`\nATTACH: out/report.html\nATTACH: out/gone.csv\nATTACH: out", shot.display());
    ends_saying(&w, &run.session_id, &said);
    let got = inbox(&w).into_iter().find(|m| m.kind == "msg").expect("its message");
    assert_eq!((got.title.as_str(), got.body.as_str(), got.run_id.as_str()), ("Two charts", "Both start at zero.", run.id.as_str()));
    let files: Vec<(&str, &str, u64)> = got.attachments.iter().map(|f| (f.name.as_str(), f.kind.as_str(), f.size)).collect();
    assert_eq!(files, [("chart.svg", "svg", SVG.len() as u64),("shot.png", "image", 16), ("report.html", "html", 9), ("gone.csv", "missing", 0), ("out", "missing", 0)]);
    // Each a copy in Cue's own folder for this message: the run's folder can go and they stay.
    let kept = crate::db::inbox_files_dir(&got.id);
    assert!(got.attachments[..3].iter().all(|f| std::path::Path::new(&f.path).starts_with(&kept)), "{got:?}");
    std::fs::remove_file(format!("{dir}/out/chart.svg")).unwrap();
    std::fs::remove_file(&shot).unwrap();
    assert_eq!(std::fs::read_to_string(&got.attachments[0].path).unwrap(), SVG);
    assert_eq!(std::fs::read(&got.attachments[1].path).unwrap(), b"not really a png");
    assert!(got.attachments[3].path.is_empty());
}

#[test]
fn a_sessions_html_page_is_kept_with_its_message_and_opens_in_the_browser() {
    let w = World::new();
    let page = w.home().join("mock page.html");
    std::fs::write(&page, "<!doctype html><title>Mock</title><p>hi</p>").unwrap();
    let a = w.session("a");
    a.prompt("send me the mock");
    a.stop(&format!("Made it.\nINBOX: The mock | Open it to see.\nATTACH: {}", page.display()));
    let msg = inbox(&w).into_iter().find(|m| m.kind == "msg").expect("its message");
    let f = &msg.attachments[0];
    assert_eq!((f.name.as_str(), f.kind.as_str()), ("mock page.html", "html"), "{msg:?}");
    std::fs::remove_file(&page).unwrap();
    // Its own copy, as Open in browser hands it over (ui/inbox/clicks.js): a page that opens in its usual app, the browser.
    let target = crate::ipc::link_target(&f.path).expect("its copy is there");
    assert!(matches!(crate::ipc::how_to_open(std::path::Path::new(&target)), crate::ipc::Opener::App));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "<!doctype html><title>Mock</title><p>hi</p>");
}

#[test]
fn a_plain_sessions_inbox_line_is_a_message_and_a_permission_you_answered_is_kept_as_done() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("tell me when the build is done");
    let ask = a.ask_bash("make build");
    w.answer(&ask.id, json!({"behavior": "allow"}));
    a.stop("Built.\nINBOX: Build is done | It took a minute.");
    let got = inbox(&w);
    let msg = got.iter().find(|m| m.kind == "msg").expect("its message");
    assert_eq!((msg.title.as_str(), msg.body.as_str(), msg.session_id.as_str(), msg.run_id.as_str()), ("Build is done", "It took a minute.", "a", ""));
    let answered = got.iter().find(|m| m.kind == "ask").expect("your answer");
    assert_eq!((answered.body.as_str(), answered.said.as_str(), answered.session_id.as_str()), ("make build", "Allowed", "a"));
    assert!(answered.read_ms.is_some() && answered.done_ms.is_some() && answered.title.ends_with("asked to run Bash"), "{answered:?}");
    // A question isn't a permission: nothing more is kept.
    a.prompt("go on");
    let q = a.ask_question("Which one?", &["this", "that"]);
    w.answer(&q.id, json!({"behavior": "allow", "answers": {"Which one?": "this"}}));
    assert_eq!(inbox(&w).len(), 2);
}

#[test]
fn a_denied_permission_says_so_and_one_of_a_session_on_a_desk_is_kept_too() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("clean up");
    let ask = a.ask_bash("make clean");
    w.answer(&ask.id, json!({"behavior": "deny"}));
    let got = inbox(&w);
    assert_eq!(got.iter().map(|m| (m.kind.as_str(), m.body.as_str(), m.said.as_str())).collect::<Vec<_>>(), [("ask", "make clean", "Denied")]);
    a.stop("Left as it is.");
    // On a Desk now: its permissions show in the Inbox too while they wait (#1523), so the answer is kept the same way.
    let project = w.snapshot().session("a")["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, "a", true).unwrap();
    a.prompt("build it");
    let ask = a.ask_bash("make build");
    w.answer(&ask.id, json!({"behavior": "allow"}));
    let got = inbox(&w);
    let mut kept: Vec<(&str, &str, &str)> = got.iter().map(|m| (m.kind.as_str(), m.body.as_str(), m.said.as_str())).collect();
    kept.sort();
    assert_eq!(kept, [("ask", "make build", "Allowed"), ("ask", "make clean", "Denied")], "{got:?}");
}

#[test]
fn an_inbox_line_written_earlier_in_the_turn_counts_and_a_turn_that_ends_twice_sends_it_once() {
    let w = World::new();
    let part = |text: &str, hooked: bool| json!({"text": text, "hooked": hooked});
    let titles = |w: &World, sid: &str| {
        let mut t: Vec<String> = inbox(w).into_iter().filter(|m| m.kind == "msg" && m.session_id == sid).map(|m| m.title).collect();
        t.sort();
        t
    };
    // Its line, then more work, then a closing word: the line is in an earlier part than its last message.
    let a = w.session("a");
    a.prompt("sweep the pool, and tell me what you find");
    let turn = vec![part("INBOX: Sweep found a leak | The worker pool never frees its buffers.", false), part("Now the rest of it.", false), part("Done.", false)];
    a.stop_turn("Done.", json!(turn));
    assert_eq!(titles(&w, "a"), ["Sweep found a leak"]);
    // A Stop hook sent it back and it ended again with the same reply: not a second message, and nothing from
    // what the hook had it write.
    let mut again = turn.clone();
    again.push(part("Checked: all of it passes.\nINBOX: From the checklist | no", true));
    a.stop_turn("Checked: all of it passes.", json!(again));
    assert_eq!(titles(&w, "a"), ["Sweep found a leak"]);
    // Three a turn, counted across its parts.
    let b = w.session("b");
    b.prompt("tell me each thing as you find it");
    b.stop_turn("Done.", json!([part("INBOX: First | one\nINBOX: Second", false), part("More.\nINBOX: Third | three\nINBOX: Fourth | dropped", false), part("INBOX: Fifth | dropped", false), part("Done.", false)]));
    assert_eq!(titles(&w, "b"), ["First", "Second", "Third"]);
}

#[test]
fn a_session_another_agent_drives_puts_nothing_in_the_inbox() {
    let w = World::new();
    w.session("helper").prompt("task 1").stop_driven("Report written.\nINBOX: Helper is done | It wrote the report.", "its lead (L)");
    assert!(inbox(&w).is_empty(), "{:?}", inbox(&w));
}

#[test]
fn a_commit_that_follows_the_same_green_changes_the_words_and_keeps_your_marks() {
    let w = World::new();
    let dir = repo(&w, "proj", "main");
    let run = start(&w, &dir, |l| {
        no_reviewer(l);
        l.on_green = "commit".into();
    });
    write(&dir, "fixed", "");
    ends_saying(&w, &run.session_id, "Fixed it.");
    assert_eq!(now(&run.id).status, "green");
    let id = format!("loop:{}", run.id);
    assert_eq!(inbox(&w)[0].body, "The check passes. It's on main: committing there waits for you.");
    w.hub().inbox_mark(&id, false, true);
    let marked = inbox(&w)[0].clone();
    assert!(marked.read_ms.is_some() && marked.done_ms.is_some());
    w.advance(60_000);
    w.hub().loop_act(&run.id, "commit", "loop/fix-tests").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Make the tests pass"]);
    takes(&w, &run.session_id);
    ends_saying(&w, &run.session_id, "Committed.");
    assert_eq!(now(&run.id).status, "committed");
    let got = inbox(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!((got[0].title.as_str(), got[0].body.as_str()), ("Make the tests pass finished", "Committed"));
    assert_eq!((got[0].at_ms, got[0].read_ms, got[0].done_ms), (marked.at_ms, marked.read_ms, marked.done_ms), "the same ending: as you left it");
}

#[test]
fn a_commit_that_could_not_be_asked_for_still_puts_the_green_run_in_the_inbox() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        no_reviewer(l);
        l.on_green = "commit".into();
    });
    w.hosted.refuse_next_send("Commit the changes this loop made", "its pipe is closed");
    write(&dir, "fixed", "");
    ends_saying(&w, &run.session_id, "Fixed it.");
    let r = now(&run.id);
    assert!(r.status == "green" && r.why.starts_with("Couldn't ask it to commit"), "{} {}", r.status, r.why);
    let got = inbox(&w);
    assert_eq!(got.iter().map(|m| (m.title.as_str(), m.body.clone(), m.done_ms)).collect::<Vec<_>>(), [("Make the tests pass finished", format!("The check passes. {}", r.why), None)]);
}

#[test]
fn a_finished_run_you_sent_fixes_to_and_then_stopped_leaves_its_message_done_not_new() {
    let w = World::new();
    let (dir, run) = on_main(&w);
    write(&dir, "fixed", "");
    ends_saying(&w, &run.session_id, "Fixed it.");
    let id = format!("loop:{}", run.id);
    let new = inbox(&w);
    assert_eq!((new.len(), new[0].read_ms, new[0].done_ms), (1, None, None));
    w.hub().loop_act(&run.id, "fixes", "Also rename the helper").unwrap();
    w.settle();
    takes(&w, &run.session_id);
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "you"));
    let got = inbox(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].id == id && got[0].read_ms.is_some() && got[0].done_ms.is_some(), "archived now: {got:?}");
    // Set aside after that: still the one message, its Done time as it was.
    w.advance(60_000);
    w.hub().loop_act(&run.id, "aside", "").unwrap();
    assert_eq!(inbox(&w)[0].done_ms, got[0].done_ms);
}

#[test]
fn a_one_way_decision_you_approved_is_kept_as_done_and_its_wait_is_no_message() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, no_reviewer);
    let sid = run.session_id.clone();
    w.hosted_says(&sid, HostedEvent::Said { text: "DECISION: push the branch so CI runs | why: CI is the real check | kind: one-way — the remote can't be unpushed | does: git push origin feature".into(), agent: None });
    ends_saying(&w, &sid, "Waiting for you.");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "decide"));
    assert!(inbox(&w).is_empty(), "a question mid-way shows on the run, not here");
    w.hub().loop_decide(&run.id, &r.decisions[0].id, "approve", "").unwrap();
    let got = inbox(&w);
    assert_eq!(got.iter().map(|m| (m.kind.as_str(), m.title.as_str(), m.body.as_str(), m.said.as_str(), m.run_id.as_str())).collect::<Vec<_>>(), [("ask", "push the branch so CI runs", "git push origin feature", "Approved", run.id.as_str())]);
    assert!(got[0].read_ms.is_some() && got[0].done_ms.is_some());
}

#[test]
fn a_question_you_dismiss_is_kept_in_the_archive_as_dismissed() {
    let w = World::new();
    w.hub().inbox_dismiss("said:12", "s1", "Header: Keep the old flag?", "  Keep the old flag for a week?  ");
    let got = inbox(&w);
    assert_eq!(got.iter().map(|m| (m.id.as_str(), m.kind.as_str(), m.body.as_str(), m.said.as_str(), m.session_id.as_str())).collect::<Vec<_>>(), [("ask:pass:said:12", "ask", "Keep the old flag for a week?", "Dismissed", "s1")]);
    assert!(got[0].read_ms.is_some() && got[0].done_ms.is_some(), "archived at once");
}
