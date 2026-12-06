//! The Desk lead drafts a loop for you (#583): its LOOP: line names a project, this one or another of yours; Cue
//! finds that project's folder and keeps the draft as one of the lead's moves, which its chat shows as a loop card
//! with Start loop. Nothing starts until you press it.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use super::team::git;
use crate::desk::parse::{lines, Line, LoopDraft};
use crate::testing::World;
use serde_json::{json, Value};

/// The loops drafted on Desk `project`: each move with act "loop", as the window gets it.
fn drafted(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().unwrap().iter().filter(|x| x["act"] == "loop").cloned().collect()
}

#[test]
fn loop_lines_are_read_with_their_limits_and_a_check_that_holds_a_pipe() {
    let got = lines("LOOP: weather | name: Forecast fixes | goal: Make the forecast tests pass | done when: every forecast test passes | check: `npm test | tail -5` | rounds: 4 | time: 60 min | spend: $8.50 | decisions: every");
    assert_eq!(
        got,
        [Line::Loop(LoopDraft {
            project: "weather".into(),
            name: "Forecast fixes".into(),
            goal: "Make the forecast tests pass".into(),
            done_when: "every forecast test passes".into(),
            check: "npm test | tail -5".into(),
            rounds: Some(4),
            time_min: Some(60),
            spend_usd: Some(8.5),
            decisions: "every".into(),
            folder: String::new(),
            report: false,
            checks: String::new(),
        })]
    );
    // A check of none is no check (the loop's lead proposes one); limits and decisions left out stay unsaid.
    let Line::Loop(d) = &lines("- **LOOP: cue | goal: tidy the docs | done when: no broken links | check: none**")[0] else { panic!() };
    assert_eq!((d.check.as_str(), d.rounds, d.decisions.as_str()), ("", None, ""));
    let Line::Loop(d) = &lines("LOOP: web | goal: g | done when: d | folder: `~/development/web`")[0] else { panic!() };
    assert_eq!(d.folder, "~/development/web");
    let Line::Loop(d) = &lines("LOOP: cue | goal: g | done when: d | check: none | report: yes")[0] else { panic!() };
    assert!(d.report && d.check.is_empty() && d.checks.is_empty());
    // Its checks page (#1402): told apart from check:.
    let Line::Loop(d) = &lines("LOOP: cue | goal: g | done when: d | check: npm test | report: yes | checks: `docs/checks.md`")[0] else { panic!() };
    assert_eq!((d.check.as_str(), d.checks.as_str()), ("npm test", "docs/checks.md"));
    // An ITEM line's loop: is the run it came from (#994), not part of its title; a title "Loop …" stays the title.
    let Line::Item { title, from_loop, .. } = &lines("ITEM: bug | Export fails | you'll see: it saves | loop: `r17-0`")[0] else { panic!() };
    assert_eq!((title.as_str(), from_loop.as_str()), ("Export fails", "r17-0"));
    let Line::Item { title, from_loop, .. } = &lines("ITEM: Loop page is slow")[0] else { panic!() };
    assert_eq!((title.as_str(), from_loop.as_str()), ("Loop page is slow", ""));
    assert!(lines("`LOOP: <project> | goal: …`").is_empty() && lines("LOOP: | goal: x").is_empty());
}

#[test]
fn the_lead_drafts_a_loop_for_another_project_in_its_folder_without_starting_it() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    // Another project of yours: a session in its folder is how Cue knows where it is.
    let other = w.home().join("weather");
    std::fs::create_dir_all(&other).unwrap();
    w.session("weather-1").claude().in_folder(&other).started();
    w.settle();
    let sessions = w.snapshot().0["sessions"].as_array().map(|a| a.len());
    let before = sent_to(&w, &lead).len();
    let line = "LOOP: weather | name: Forecast fixes | goal: Make the forecast tests pass | done when: every forecast test passes | check: npm test | rounds: 4 | time: 60 | spend: 8 | decisions: every";
    ends(&w, &lead, &format!("Here's a loop for it; press Start loop when you're ready.\n{line}"));
    let got = drafted(&w, &project);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["text"], "Drafted \"Forecast fixes\" for weather, for you to start");
    assert_eq!(got[0]["sid"], lead.as_str(), "the lead's move: its chat shows the card");
    assert_eq!(
        got[0]["draft"],
        json!({ "name": "Forecast fixes", "project": "weather", "folder": other.to_string_lossy(), "goal": "Make the forecast tests pass",
            "done_when": "every forecast test passes", "check": "npm test", "decisions": "every", "rounds": 4, "time_min": 60, "spend_usd": 8.0 })
    );
    // Nothing started: no new session, and the lead isn't told anything back.
    assert_eq!(w.snapshot().0["sessions"].as_array().map(|a| a.len()), sessions);
    assert_eq!(sent_to(&w, &lead).len(), before, "{:?}", &sent_to(&w, &lead)[before..]);
    // Said again in a later reply: still one card.
    ends(&w, &lead, line);
    assert_eq!(drafted(&w, &project).len(), 1);
}

#[test]
fn a_loop_for_a_project_cue_has_no_folder_for_or_with_no_goal_is_refused_with_why() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    ends(&w, &lead, "LOOP: nowhere | goal: g | done when: d");
    ends(&w, &lead, &format!("LOOP: {project} | name: No goal | done when: d"));
    assert!(drafted(&w, &project).is_empty());
    let told = sent_to(&w, &lead).join("\n");
    assert!(told.contains("Refused: LOOP: nowhere: Cue knows no folder of a project by that name on this Mac. You can add its folder to the line"), "{told}");
    assert!(told.contains(&format!("Refused: LOOP: {project}: a loop needs goal: and done when:.")), "{told}");
}

/// A repository you put into another project: its sessions show under that project and work in worktrees under
/// .claude/worktrees. A LOOP line naming the repository still finds its main checkout; one with folder: finds that
/// folder; a folder: that isn't there is refused with why.
#[test]
fn a_loop_finds_a_repository_filed_under_another_project_by_its_own_name_or_its_folder() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let web = w.home().join("web");
    std::fs::create_dir_all(&web).unwrap();
    let web = std::fs::canonicalize(&web).unwrap();
    std::fs::write(web.join("a.txt"), "a\n").unwrap();
    git(&web, &["init", "-q", "-b", "main"]);
    git(&web, &["config", "user.email", "t@example.com"]);
    git(&web, &["config", "user.name", "T"]);
    git(&web, &["add", "."]);
    git(&web, &["commit", "-q", "-m", "start"]);
    git(&web, &["worktree", "add", "-q", "-b", "sector", ".claude/worktrees/sector"]);
    let wt = web.join(".claude/worktrees/sector");
    let web_s = web.to_string_lossy().to_string();
    crate::config::set("project.folders", json!({ web_s.clone(): project.clone() })).unwrap();
    assert_eq!(crate::model::project_at(&wt.to_string_lossy(), ""), project, "filed under the Desk's project");
    w.session("web-1").claude().in_folder(&wt).started();
    w.settle();
    ends(&w, &lead, "LOOP: web | name: Sector basket | goal: build the basket | done when: score.py passes | check: python score.py");
    let got = drafted(&w, &project);
    assert_eq!(got.len(), 1, "{:?}", sent_to(&w, &lead));
    assert_eq!((got[0]["draft"]["project"].as_str(), got[0]["draft"]["folder"].as_str()), (Some("web"), Some(web_s.as_str())));
    // Named by its folder, under any name.
    let other = std::fs::canonicalize({
        let o = w.home().join("charts");
        std::fs::create_dir_all(&o).unwrap();
        o
    })
    .unwrap();
    ends(&w, &lead, &format!("LOOP: charts | goal: g | done when: d | folder: {}", other.to_string_lossy()));
    let got = drafted(&w, &project);
    assert_eq!(got.len(), 2, "{:?}", sent_to(&w, &lead));
    let charts = got.iter().find(|x| x["draft"]["project"] == "charts").unwrap();
    assert_eq!(charts["draft"]["folder"].as_str(), Some(other.to_string_lossy().as_ref()));
    ends(&w, &lead, "LOOP: gone | goal: g | done when: d | folder: /no/such/folder");
    assert_eq!(drafted(&w, &project).len(), 2);
    assert!(sent_to(&w, &lead).join("\n").contains("Refused: LOOP: gone: /no/such/folder is no folder on this Mac."));
}

/// A loop the lead drafts to only test and tell it what fails, with no check (#971): its draft says report, and Start
/// loop goes straight into testing (round 1), never stopping on "Which check proves it's done?".
#[test]
fn a_report_only_loop_with_no_check_starts_testing_at_once() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let sweep = std::fs::canonicalize({
        let o = w.home().join("sweep");
        std::fs::create_dir_all(&o).unwrap();
        o
    })
    .unwrap();
    std::fs::write(sweep.join("a.txt"), "a\n").unwrap();
    git(&sweep, &["init", "-q", "-b", "main"]);
    git(&sweep, &["config", "user.email", "t@example.com"]);
    git(&sweep, &["config", "user.name", "T"]);
    git(&sweep, &["add", "."]);
    git(&sweep, &["commit", "-q", "-m", "start"]);
    let folder = sweep.to_string_lossy().to_string();
    ends(&w, &lead, &format!("LOOP: sweep | name: Test sweep | goal: Run the tests and report what fails; change nothing | done when: what fails is told to the Desk lead | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes"));
    let got = drafted(&w, &project);
    assert_eq!(got.len(), 1, "{:?}", sent_to(&w, &lead));
    let draft = &got[0]["draft"];
    assert_eq!((draft["report"].as_bool(), draft["check"].as_str()), (Some(true), Some("")));
    let run = w.hub().loop_start_draft("chat", draft, false).unwrap().run;
    assert!(run.report);
    assert_eq!((run.round, run.status.as_str(), run.stop.as_str(), run.check_cmd.as_str()), (1, "working", "", ""), "it tests at once, asking for no check");
    let saved = crate::db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert!(saved.more.report);
}

/// The loop's own lead takes the last message Cue handed it, as a real one does (its conversation written).
fn takes(w: &World, sid: &str) {
    let text = w.hosted.sent().into_iter().rev().find(|(s, _)| s == sid).unwrap().1;
    w.hosted_says(sid, crate::hosted::HostedEvent::Taken { text: text.clone() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        crate::testing::Transcript::at(&log).prompt(&text);
    }
}

/// A report loop end to end (#994): the Desk lead drafts it, its own lead tests and writes FOUND lines, and what it
/// found goes to the Desk that drafted it (not one found by its project's name), with the run's id to file items by.
/// A test file someone else changed in the folder meanwhile doesn't stop that: the lead is told of it beside the
/// findings. The lead's ITEM line with `loop:` links the item to the run, by the loop's name; a run that isn't there
/// links nothing and the lead is told.
#[test]
fn a_report_loops_findings_reach_its_desk_and_items_filed_from_them_link_back_to_it() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let sweep = std::fs::canonicalize({
        let o = w.home().join("sweep");
        std::fs::create_dir_all(o.join("tests")).unwrap();
        o
    })
    .unwrap();
    std::fs::write(sweep.join("tests/app.test.js"), "one\ntwo\nthree\n").unwrap();
    git(&sweep, &["init", "-q", "-b", "main"]);
    git(&sweep, &["config", "user.email", "t@example.com"]);
    git(&sweep, &["config", "user.name", "T"]);
    git(&sweep, &["add", "."]);
    git(&sweep, &["commit", "-q", "-m", "start"]);
    let folder = sweep.to_string_lossy().to_string();
    // Named for a project no Desk is on: the Desk that drafted it still hears what it finds.
    ends(&w, &lead, &format!("LOOP: sweep | name: Test sweep | goal: Run the tests and report what fails; change nothing | done when: what fails is told to the Desk lead | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes"));
    let draft = drafted(&w, &project)[0]["draft"].clone();
    let run = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
    takes(&w, &run.session_id);
    // Someone else's edit in the same folder while it tests: a test file with lines taken out.
    std::fs::write(sweep.join("tests/app.test.js"), "one\n").unwrap();
    let before = sent_to(&w, &lead).len();
    ends(&w, &run.session_id, "Ran the suite.\nFOUND: the export button does nothing (ui/export.js, click Export)\nFOUND: the login page 500s on submit");
    let r = crate::db::run(&run.id).unwrap();
    assert_eq!((r.status.as_str(), r.why.as_str()), ("reported", "Told the Desk lead: 2 problems."), "{r:?}");
    let told = sent_to(&w, &lead)[before..].join("\n");
    assert!(told.contains(&format!("[From loop Test sweep, run {}]", run.id)) && told.contains(&format!("add `| loop: {}`", run.id)), "{told}");
    assert!(told.contains("- the export button does nothing (ui/export.js, click Export)") && told.contains("- the login page 500s on submit"), "{told}");
    assert!(told.contains("While it ran: It edited the file tests/app.test.js") && told.contains("may be another session's work"), "{told}");
    // Its lead is told an item filed from them starts as "find the cause" (#1403).
    assert!(told.contains("starts as \"find the cause\"") && told.contains("Find why <the problem>"), "{told}");
    // The lead files one of them with the run's id: the item says which loop it came from, and starts as "find the
    // cause" (#1403): "Find why …", done when the fault is made to happen on purpose, the lead's done-when after it.
    ends(&w, &lead, &format!("Filing it.\nITEM: bug | Export button does nothing | you'll see: Export saves the file | done when: export test passes | loop: {}", run.id));
    let d = desk(&w, &project);
    let it = d["items"].as_array().unwrap().iter().find(|i| i["title"] == "Find why export button does nothing").unwrap_or_else(|| panic!("{d}"));
    assert_eq!((it["from_loop"].as_str(), it["from_loop_name"].as_str()), (Some(run.id.as_str()), Some("Test sweep")));
    assert_eq!(it["done_when"].as_str(), Some("the fault is made to happen on purpose and its cause is shown; then the fix: export test passes"));
    // Said again as the lead first wrote it: the same item, not a second one.
    ends(&w, &lead, &format!("ITEM: bug | Export button does nothing | loop: {}", run.id));
    let d = desk(&w, &project);
    assert_eq!(d["items"].as_array().unwrap().iter().filter(|i| i["title"].as_str().is_some_and(|t| t.contains("xport button"))).count(), 1, "{d}");
    // A run that isn't there: the item is filed, linked to nothing, and the lead is told why.
    ends(&w, &lead, "ITEM: bug | Login page 500s | loop: r0-0");
    let d = desk(&w, &project);
    let it = d["items"].as_array().unwrap().iter().find(|i| i["title"] == "Login page 500s").unwrap_or_else(|| panic!("{d}"));
    assert!(it.get("from_loop").is_none_or(|v| v.as_str() == Some("")), "{it}");
    assert!(sent_to(&w, &lead).join("\n").contains("loop: r0-0: there's no loop run r0-0"));
}

/// One cause, one item (#1404): a report loop with a checks page. Its first run finds two problems with one cause; the
/// lead files one item naming no check (Cue takes it from the problem), then the other's ITEM naming both checks, which
/// lands on that item. A second run words the same failure differently: Cue puts it on the open item as failed again,
/// tells the lead so, and the lead's ITEM for it makes no second item.
#[test]
fn one_cause_is_one_item_however_each_run_words_its_failure() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let sweep = std::fs::canonicalize({
        let o = w.home().join("sweep");
        std::fs::create_dir_all(&o).unwrap();
        o
    })
    .unwrap();
    std::fs::write(sweep.join("checks.md"), "# Checks\n\n- send-long: a long message is read | real | session\n- send-slow: a send is read within a few seconds | real | session\n").unwrap();
    git(&sweep, &["init", "-q", "-b", "main"]);
    git(&sweep, &["config", "user.email", "t@example.com"]);
    git(&sweep, &["config", "user.name", "T"]);
    git(&sweep, &["add", "."]);
    git(&sweep, &["commit", "-q", "-m", "start"]);
    let folder = sweep.to_string_lossy().to_string();
    ends(&w, &lead, &format!("LOOP: sweep | name: Send sweep | goal: Try long sends and report what fails | done when: told | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes | checks: checks.md"));
    let draft = drafted(&w, &project)[0]["draft"].clone();
    let items = |w: &World| desk(w, &project)["items"].as_array().unwrap().iter().filter(|i| i["loop_checks"].is_array()).cloned().collect::<Vec<Value>>();
    // Run 1: two problems, one cause.
    let one = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
    takes(&w, &one.session_id);
    ends(&w, &one.session_id, "FOUND: high | Long messages are never read | where: send log | check: send-long\nFOUND: medium | Long sends take a minute to show | check: send-slow");
    assert_eq!(crate::db::run(&one.id).unwrap().status, "reported");
    ends(&w, &lead, &format!("ITEM: bug | Long messages are never read | loop: {}", one.id));
    let got = items(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    let id = got[0]["id"].as_str().unwrap().to_string();
    assert_eq!(got[0]["loop_checks"], json!(["send-long"]), "Cue took the check from the problem it was filed for");
    // The other problem's item names both checks: one cause, so it lands on that item, with no failed-again line.
    ends(&w, &lead, &format!("ITEM: bug | Long sends take a minute to show | check: send-long, send-slow | loop: {}", one.id));
    let got = items(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["loop_checks"], json!(["send-long", "send-slow"]));
    assert!(got[0].get("failed_again").is_none(), "{:?}", got[0]);
    assert!(sent_to(&w, &lead).join("\n").contains(&format!("wasn't filed: #{id} already holds its checks send-long, send-slow")));
    // Run 2 words the same failure differently: it goes onto the open item, and the lead is told it's there.
    let before = sent_to(&w, &lead).len();
    let two = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
    assert_ne!(two.id, one.id);
    takes(&w, &two.session_id);
    ends(&w, &two.session_id, "FOUND: high | Messages over 8,000 characters vanish | where: idle session | check: Send-Long");
    let told = sent_to(&w, &lead)[before..].join("\n");
    assert!(told.contains(&format!("**send-long** · failed again: already #{id} (Find why long messages are never read)")), "{told}");
    let got = items(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    let again = got[0]["failed_again"].as_array().unwrap();
    assert_eq!((again.len(), again[0]["run"].as_str(), again[0]["check"].as_str()), (1, Some(two.id.as_str()), Some("send-long")));
    // The lead files it anyway, in run 2's words: still one item, and no second failed-again line for the same run.
    ends(&w, &lead, &format!("ITEM: bug | Messages over 8,000 characters vanish | loop: {}", two.id));
    let got = items(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["failed_again"].as_array().unwrap().len(), 1);
    assert_eq!(desk(&w, &project)["items"].as_array().unwrap().iter().filter(|i| i["title"].as_str().is_some_and(|t| t.contains("vanish"))).count(), 0);
}

/// A repeat stops the line (#1405): a check fails, its item's holder fixes it and its fix lands, and a later run fails
/// the same check, in other words. The item is marked "Repeated"; Cue files one review of the whole problem that no
/// session that built the fix may take, and tells the lead to ask before anything is fixed again. The lead's ITEM line
/// for it files no fix item, and its route of the review to the fix's holder is refused.
#[test]
fn a_check_that_fails_after_its_fix_landed_is_repeated_and_goes_to_a_fresh_review() {
    let w = World::new();
    let (h, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let sweep = std::fs::canonicalize({
        let o = w.home().join("sweep");
        std::fs::create_dir_all(&o).unwrap();
        o
    })
    .unwrap();
    std::fs::write(sweep.join("checks.md"), "# Checks\n\n- send-long: a long message is read | real | session\n").unwrap();
    git(&sweep, &["init", "-q", "-b", "main"]);
    git(&sweep, &["config", "user.email", "t@example.com"]);
    git(&sweep, &["config", "user.name", "T"]);
    git(&sweep, &["add", "."]);
    git(&sweep, &["commit", "-q", "-m", "start"]);
    let folder = sweep.to_string_lossy().to_string();
    ends(&w, &lead, &format!("LOOP: sweep | name: Send sweep | goal: Try long sends and report what fails | done when: told | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes | checks: checks.md"));
    let draft = drafted(&w, &project)[0]["draft"].clone();
    let all = |w: &World| desk(w, &project)["items"].as_array().unwrap().clone();
    // Run 1 fails the check; the lead files it and gives it to the holder, which fixes it: its fix lands.
    let one = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
    takes(&w, &one.session_id);
    ends(&w, &one.session_id, "FOUND: high | Long messages are never read | check: send-long");
    ends(&w, &lead, &format!("ITEM: bug | Long messages are never read | loop: {}\nROUTE: #new -> cue-teams | why: it knows sending", one.id));
    let id = all(&w).iter().find(|i| i["loop_checks"] == json!(["send-long"])).unwrap()["id"].as_str().unwrap().to_string();
    w.advance(1000);
    ends(&w, &h, &format!("Found and fixed: long messages were cut at the socket.\nDONE: #{id}"));
    w.advance(1000);
    let fixed = all(&w).into_iter().find(|i| i["id"] == json!(id)).unwrap();
    assert_eq!(fixed["state"], "to_check", "{fixed}");
    let count = all(&w).len();
    // Run 2 fails it again, in other words: a repeat.
    let before = sent_to(&w, &lead).len();
    let two = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
    takes(&w, &two.session_id);
    ends(&w, &two.session_id, "FOUND: high | Messages over 8,000 characters vanish | check: send-long");
    let told = sent_to(&w, &lead)[before..].join("\n");
    assert!(told.contains(&format!("**send-long** · repeated after its fix: #{id} (Find why long messages are never read) had landed, and Cue marked it Repeated")), "{told}");
    assert!(told.contains("ask the user before anything is fixed again"), "{told}");
    let items = all(&w);
    let it = items.iter().find(|i| i["id"] == json!(id)).unwrap();
    let rep = it["repeated"].as_array().unwrap();
    assert_eq!((rep.len(), rep[0]["run"].as_str(), rep[0]["check"].as_str()), (1, Some(two.id.as_str()), Some("send-long")), "{it}");
    assert!(it.get("failed_again").is_none(), "a repeat isn't a failed-again line: {it}");
    // One new item, and it's the review: by none of the fix's builders, not a fix.
    assert_eq!(items.len(), count + 1, "{items:?}");
    let review = items.iter().find(|i| i["review_of"] == json!(id)).unwrap();
    let rid = review["id"].as_str().unwrap().to_string();
    assert_eq!(review["kind"], "task");
    assert!(review["title"].as_str().unwrap().starts_with(&format!("Review why #{id}'s fix didn't hold")), "{review}");
    assert!(review["not_by"].as_array().unwrap().iter().any(|s| *s == json!(h)), "{review}");
    assert_eq!(review["loop_checks"], json!(["send-long"]));
    assert!(told.contains(&format!("Cue filed #{rid}")), "{told}");
    // The lead files the problem anyway: no fix item, it's on the review.
    let before = sent_to(&w, &lead).len();
    ends(&w, &lead, &format!("ITEM: bug | Messages over 8,000 characters vanish | loop: {}", two.id));
    assert_eq!(all(&w).len(), count + 1);
    assert_eq!(all(&w).iter().find(|i| i["id"] == json!(id)).unwrap()["repeated"].as_array().unwrap().len(), 1, "once per run");
    // The review can't go to the session that built the fix.
    ends(&w, &lead, &format!("ROUTE: #{rid} -> cue-teams | why: it knows it"));
    let told = sent_to(&w, &lead)[before..].join("\n");
    assert!(told.contains(&format!("Refused: #{rid} reviews why #{id}'s fix didn't hold")), "{told}");
    let review = all(&w).into_iter().find(|i| i["id"] == json!(rid)).unwrap();
    assert!(review["holder"].is_null(), "{review}");
}

/// A report loop in a folder of a project Cue keeps a full run for (#1014): its first message says where that run's
/// result is and to read it before running any test, a worktree of the project too; a loop in another project's
/// folder isn't told of it.
#[test]
fn a_report_loops_first_message_points_to_its_projects_full_run_result() {
    use crate::desk::hub::landing::full_run_kit::{result_file, save, FullRunResult, FullRunState};
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let repo_at = |name: &str| {
        let o = w.home().join(name);
        std::fs::create_dir_all(&o).unwrap();
        let o = std::fs::canonicalize(o).unwrap();
        std::fs::write(o.join("a.txt"), "a\n").unwrap();
        git(&o, &["init", "-q", "-b", "main"]);
        git(&o, &["config", "user.email", "t@example.com"]);
        git(&o, &["config", "user.name", "T"]);
        git(&o, &["add", "."]);
        git(&o, &["commit", "-q", "-m", "start"]);
        o
    };
    let (sweep, other) = (repo_at("sweep"), repo_at("other"));
    let copy = w.home().join("sweep-copy");
    git(&sweep, &["worktree", "add", "-q", "--detach", &copy.to_string_lossy()]);
    let last = FullRunResult { at: "b2".into(), passed: false, failed: vec!["a::b".into()], flaky: vec!["c::d".into()], ..Default::default() };
    save(&sweep.to_string_lossy(), &FullRunState { passed: "a1".into(), judged: "b2".into(), last: Some(last), ..Default::default() });
    let first = |folder: &std::path::Path| {
        let folder = std::fs::canonicalize(folder).unwrap().to_string_lossy().to_string();
        ends(&w, &lead, &format!("LOOP: sweep | name: Test sweep | goal: Run the tests and report what fails; change nothing | done when: what fails is told to the Desk lead | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes"));
        // The one just drafted: the Desk lists its moves newest first.
        let draft = drafted(&w, &project)[0]["draft"].clone();
        let run = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
        w.hosted.sent().into_iter().rev().find(|(s, _)| *s == run.session_id).unwrap().1
    };
    let file = result_file().display().to_string();
    let told = format!("That run's result is in {file}: the last commit that passed, the latest run's result (what failed, the commit that broke it, what's flaky) and when. Read it before running any test.");
    let in_copy = first(&copy);
    assert!(in_copy.contains(&told), "{in_copy}");
    let in_other = first(&other);
    assert!(in_other.contains("find problems and report them") && !in_other.contains(&file), "{in_other}");
}

/// Fail twice, pass twice (#1406): after a check's item has landed its fix, a run whose lead saw it fail and then
/// pass on its second try tells the Desk lead "flaky" and marks nothing Repeated; the item shows "passes again" (two
/// good runs kept) only after two clean runs in a row, the flaky one having started its count again.
#[test]
fn a_flaky_check_is_told_as_flaky_and_an_item_passes_again_only_after_two_good_runs() {
    let w = World::new();
    let (h, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let sweep = std::fs::canonicalize({
        let o = w.home().join("sweep");
        std::fs::create_dir_all(&o).unwrap();
        o
    })
    .unwrap();
    std::fs::write(sweep.join("checks.md"), "# Checks\n\n- send-long: a long message is read | real | session\n").unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@example.com"], &["config", "user.name", "T"], &["add", "."], &["commit", "-q", "-m", "start"]] {
        git(&sweep, args);
    }
    let folder = sweep.to_string_lossy().to_string();
    ends(&w, &lead, &format!("LOOP: sweep | name: Send sweep | goal: Try long sends and report what fails | done when: told | check: none | rounds: 1 | decisions: none | folder: {folder} | report: yes | checks: checks.md"));
    let draft = drafted(&w, &project)[0]["draft"].clone();
    let item = |w: &World, id: &str| desk(w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == json!(id)).unwrap().clone();
    let run = |w: &World, said: &str| {
        let r = w.hub().loop_start_draft("chat", &draft, false).unwrap().run;
        takes(w, &r.session_id);
        ends(w, &r.session_id, said);
        r
    };
    // Run 1 fails it; the item filed for it lands its fix.
    let one = run(&w, "FOUND: high | Long messages are never read | check: send-long");
    ends(&w, &lead, &format!("ITEM: bug | Long messages are never read | loop: {}\nROUTE: #new -> cue-teams | why: it knows sending", one.id));
    let id = desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["loop_checks"] == json!(["send-long"])).unwrap()["id"].as_str().unwrap().to_string();
    w.advance(1000);
    ends(&w, &h, &format!("Fixed: long messages were cut at the socket.\nDONE: #{id}"));
    w.advance(1000);
    let good = |w: &World| item(w, &id).get("good_runs").and_then(Value::as_array).map_or(0, Vec::len);
    // One clean run: not yet passing again.
    run(&w, "Sent long messages; all were read.");
    assert_eq!(good(&w), 1);
    // A flaky one: told as flaky, no repeat, and the count starts again.
    let before = sent_to(&w, &lead).len();
    run(&w, "FOUND: high | Long messages are never read | check: send-long | flaky");
    let told = sent_to(&w, &lead)[before..].join("\n");
    assert!(told.contains("flaky: it passed when tried again") && told.contains("- Long messages are never read (high, flaky)"), "{told}");
    assert!(!told.contains("repeated after its fix"), "{told}");
    let it = item(&w, &id);
    assert!(it.get("repeated").is_none() && it.get("failed_again").is_none(), "{it}");
    assert_eq!(good(&w), 0);
    // Two clean runs in a row: it passes again.
    run(&w, "All long messages were read.");
    assert_eq!(good(&w), 1);
    run(&w, "All long messages were read.");
    assert_eq!(good(&w), 2, "{}", item(&w, &id));
}
