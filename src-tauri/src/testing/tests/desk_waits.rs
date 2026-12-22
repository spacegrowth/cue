//! Waiting isn't stopping (#249): a holder's turn that ends saying it waits on a build, tests, a helper or another
//! commit shows its item as waiting on that, isn't asked "Done?", and doesn't send the Desk lead a stop notice. Nor does
//! one whose own shell commands still run in the background: "Running tests…" (#435). A stop that asks you nothing is
//! the lead's, every time: it never waits on you (#435).

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};

/// A holder at work on "Header" for the lead `l`, and the item's id; `turn` gives it a prompt and ends its turn.
fn routed(w: &World) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    ends(w, &l, "ITEM: Header\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(w, &project), "Header")["id"].as_str().unwrap().to_string();
    (h, project, l, id)
}

fn turn(w: &World, h: &str, prompt: &str, reply: &str) {
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: prompt.into() });
    w.settle();
    w.advance(1000);
    ends(w, h, reply);
}

#[test]
fn a_turn_that_waits_on_a_build_tests_a_helper_or_a_commit_is_waiting_not_stopped() {
    for (reply, line) in [
        ("Started the build.\nThe build for 57d72d4e has started.", "The build for 57d72d4e has started."),
        ("Fixed the header.\n\nI'm waiting on the test run.", "I'm waiting on the test run."),
        ("Most of it is in.\n- still compiling", "still compiling"),
        ("Handed the footer over.\nWaiting for the helper to finish its part.", "Waiting for the helper to finish its part."),
        ("Ready.\n**Blocked on** cue-161 committing desk.rs.", "Blocked on cue-161 committing desk.rs."),
    ] {
        let w = World::new();
        let (h, project, l, _) = routed(&w);
        turn(&w, &h, "Header", reply);
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["stopped"].as_bool(), it["waiting"].as_str(), it["latest"].as_str()), (Some("working"), None, Some(line), Some(line)), "{reply}: {it}");
        assert!(sent_to(&w, &h).iter().all(|t| !t.starts_with("Done? Write DONE")), "{reply}: not asked");
        assert!(sent_to(&w, &l).iter().all(|t| !t.contains(") stopped")), "{reply}: no notice to the lead: {:?}", sent_to(&w, &l));
        // Its time to settle passing changes nothing: it still waits, and nothing waits on you.
        w.advance(11 * 60_000);
        assert_eq!(item(&desk(&w, &project), "Header")["state"], "working", "{reply}");
    }
}

#[test]
fn a_plain_line_with_a_build_word_is_still_a_stop() {
    let w = World::new();
    let (h, project, _, id) = routed(&w);
    turn(&w, &h, "Header", "The build passed and the header is in.");
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!((it["stopped"].as_bool(), it["waiting"].as_str()), (Some(true), None), "{it}");
    assert_eq!(sent_to(&w, &h).iter().filter(|t| **t == format!("Done? Write DONE: #{id}, or say what's left")).count(), 1);
}

#[test]
fn a_turn_that_ends_with_its_tests_build_install_or_landing_running_in_the_background_is_working() {
    // #556: these showed as waiting ("waiting · Running tests…"), and weren't in the working count. At work on them:
    // working everywhere the Desk shows it, never idle, waiting or stalled while they run.
    for (what, command, words) in [
        ("Run the desk tests", "cargo test --lib desk_", "Running tests…"),
        ("Build Cue", "cargo build --release", "Building…"),
        ("Install Cue", "./install.sh --app", "Installing…"),
        ("Land it on main", "git merge desk/556", "Landing…"),
    ] {
        let w = World::new();
        let (h, project, l, id) = routed(&w);
        w.advance(1000);
        w.hosted_says(&h, HostedEvent::Taken { text: "Header".into() });
        w.settle();
        let log = w.hub().session_origin(&h).unwrap().transcript_path;
        Transcript::at(&log).prompt("Header").background_command("b1", what, command).assistant("It's going now.");
        w.advance(1000);
        ends(&w, &h, "It's going now.");
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["stopped"].as_bool(), it["waiting"].as_str(), it["latest"].as_str()), (Some("working"), None, None, Some(words)), "{what}: {it}");
        assert_eq!(it["act"]["now"], words, "{what}: what it's doing now: {it}");
        assert!(sent_to(&w, &h).iter().all(|t| !t.starts_with("Done? Write DONE")), "{what}: not asked");
        assert!(sent_to(&w, &l).iter().all(|t| !t.contains(") stopped")), "{what}: no notice to the lead: {:?}", sent_to(&w, &l));
        // The lead's view: the item working, its session working on it, not idle or waiting.
        let summary = w.hub().desk_summary(&project, "", false).0;
        let line = summary.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_else(|| panic!("{summary}"));
        assert!(line.contains("Header | working"), "{what}: {line}");
        let route = summary.lines().find(|l| l.contains("cue-teams (sid:")).unwrap_or_else(|| panic!("{summary}"));
        assert!(route.contains(&format!(", working: {words}")) && !route.contains("idle") && !route.contains("pending"), "{what}: {route}");
        // A long run is quiet: still working, never stalled, nothing waits on you.
        w.advance(11 * 60_000);
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["waiting"].as_str()), (Some("working"), None), "{what}: {it}");
        let stalls = it["act"]["stalls_at"].as_u64().unwrap_or(0);
        assert!(stalls == 0 || stalls > crate::clock::now_ms(), "{what}: not stalled: {it}");
        assert!(desk(&w, &project)["items"].as_array().unwrap().iter().all(|i| i["state"] != "needs_you"), "{what}: nothing waits on you");
    }
}

#[test]
fn running_words_say_what_runs() {
    use crate::sessions::turn::running_words;
    let s = |v: &[&str]| running_words(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(s(&["Run the desk tests"]), "Running tests…");
    assert_eq!(s(&["npx playwright test specs/desk.spec.mjs"]), "Running tests…");
    assert_eq!(s(&["Build Cue"]), "Building…");
    assert_eq!(s(&["./install.sh --app"]), "Installing…");
    assert_eq!(s(&["Land it on main"]), "Landing…");
    assert_eq!(s(&["npm run dev"]), "Running in the background: npm run dev");
    assert_eq!(s(&[]), "");
}

/// #1846: a turn that ends waiting on you in plain words, with no "?", waits on you with those words: not asked
/// "Done?", no stop notice to the lead, so nothing for it to ask you about. A later turn that asks nothing is a stop.
#[test]
fn a_turn_that_waits_on_you_in_plain_words_waits_on_you_and_a_real_stop_is_still_a_stop() {
    for (reply, line) in [
        ("Put two looks on the canvas.\n\nLet me know which one you want.", "Let me know which one you want."),
        ("The old files are still there.\nDECIDED (minor): kept them.\n\nI'll hold here until you confirm I can delete them.", "I'll hold here until you confirm I can delete them."),
        ("Both ways work.\n\n**Your call.**", "Your call."),
    ] {
        let w = World::new();
        let (h, project, l, id) = routed(&w);
        let words = format!("Done? Write DONE: #{id}, or say what's left");
        turn(&w, &h, "Header", reply);
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["latest"].as_str()), (Some("needs_you"), Some(line)), "{reply}: {it}");
        assert!(!it["stopped"].as_bool().unwrap_or(false), "{reply}: not stopped: {it}");
        assert!(!sent_to(&w, &h).contains(&words), "{reply}: not asked Done?");
        assert!(sent_to(&w, &l).iter().all(|t| !t.contains(") stopped")), "{reply}: no stop notice to the lead: {:?}", sent_to(&w, &l));
        // Still so once the lead's time to settle a stop has passed: it was never a stop.
        w.advance(11 * 60_000);
        assert_eq!(item(&desk(&w, &project), "Header")["state"], "needs_you", "{reply}");
        // You answer, and its next turn asks nothing and says nothing of what's left: that's a real stop.
        w.hub().send_yours(&h, "The first one", &[], false).unwrap();
        w.settle();
        turn(&w, &h, "The first one", "Built the first one.");
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["stopped"].as_bool()), (Some("working"), Some(true)), "{reply}: a stop: {it}");
        assert_eq!(sent_to(&w, &h).iter().filter(|t| **t == words).count(), 1, "{reply}: asked Done? once");
    }
}

#[test]
fn every_stop_goes_to_the_lead_and_none_waits_on_you() {
    let w = World::new();
    let (h, project, l, id) = routed(&w);
    let told = || sent_to(&w, &l).iter().filter(|t| t.starts_with(&format!("#{id} (Header) stopped"))).count();
    let words = format!("Done? Write DONE: #{id}, or say what's left");
    turn(&w, &h, "Header", "Looked at it.");
    turn(&w, &h, &words, "The footer still overlaps it.");
    assert_eq!(told(), 1);
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!((it["state"].as_str(), it["stopped"].as_bool()), (Some("working"), Some(true)), "{it}");
    // The lead sends it back; it stops again: the lead hears of it again, and it still isn't yours.
    ends(&w, &l, &format!("ROUTE: #{id} -> {h} | why: fix the footer"));
    turn(&w, &h, "Fix the footer", "Moved things around.");
    turn(&w, &h, &words, "Still not right.");
    assert_eq!(told(), 2, "{:?}", sent_to(&w, &l));
    w.advance(11 * 60_000);
    let it = item(&desk(&w, &project), "Header").clone();
    assert_ne!(it["state"], "needs_you", "{it}");
    // Many turns in a row with nothing new from the lead: no flood of notices.
    for n in 0..4 {
        turn(&w, &h, "Go on", &format!("Try {n}."));
    }
    assert_eq!(told(), 2);
    assert_ne!(item(&desk(&w, &project), "Header")["state"], "needs_you");
}

/// #1913: a holder whose turn ends waiting on its own build or install, nothing of it running, isn't asking you, even
/// with "your iPhone" in the line: its item stays at work showing that wait, and the holder is told once to carry on.
/// A line that really asks you something still waits on you.
#[test]
fn a_turn_that_waits_on_its_own_build_is_working_and_told_to_carry_on_not_asking_you() {
    for line in [
        "Waiting for the build and install to finish.",
        "The build is still going.",
        "Waiting for the build and install to finish on your iPhone.",
    ] {
        let w = World::new();
        let (h, project, l, id) = routed(&w);
        turn(&w, &h, "Header", &format!("Started the iPhone build.\n\n{line}"));
        let it = item(&desk(&w, &project), "Header").clone();
        assert_eq!((it["state"].as_str(), it["stopped"].as_bool(), it["waiting"].as_str()), (Some("working"), None, Some(line)), "{line}: {it}");
        assert!(it["asks"].is_null(), "{line}: asks nothing: {it}");
        let carry = crate::desk::hub::stall::stall::carry_on_words(&id, line);
        assert!(sent_to(&w, &h).contains(&carry), "{line}: told to carry on: {:?}", sent_to(&w, &h));
        assert!(sent_to(&w, &l).iter().all(|t| !t.contains("asks the owner") && !t.contains(") stopped")), "{line}: {:?}", sent_to(&w, &l));
    }
    let w = World::new();
    let (h, project, _, id) = routed(&w);
    let ask = "Unlock your iPhone and keep it on the Home Screen so the install can finish?";
    turn(&w, &h, "Header", &format!("The build is done.\n\n{ask}"));
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!((it["state"].as_str(), it["latest"].as_str()), (Some("needs_you"), Some(ask)), "{it}");
    assert!(!sent_to(&w, &h).contains(&crate::desk::hub::stall::stall::carry_on_words(&id, ask)));
}
