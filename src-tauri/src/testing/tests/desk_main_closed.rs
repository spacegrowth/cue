//! Main stays closed while its tests fail, and each landing is checked exactly as it lands (#1380,
//! desk/hub/landing/main_closed.rs and land_check.rs, docs/reviews/why-fixes-repeat.md remedy 4). The full runs here
//! are a fake's; the quick checks are plain shell steps a fake installer gives.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::Fake;
use super::desk_full_run::{failed, in_cue_passed, lands, looks, one_more, passed};
use super::desk_spec_copies::{another, copy_of, head, lead_of, sent_to, subject};
use crate::desk::hub::landing::full_run_kit::Culprit;
use crate::desk::hub::landing::main_closed::MAIN_CLOSED;
use crate::testing::World;
use std::sync::Arc;

/// Item `title` (`id`, held by `h`) writes `file` in its copy and says DONE.
fn says_done(w: &World, project: &str, title: &str, id: &str, h: &str, file: &str) {
    std::fs::write(copy_of(w, project, title).join(file), "x\n").unwrap();
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
}

fn wait_of(w: &World, project: &str, title: &str) -> String {
    item(w, project, title)["finish"]["wait"].as_str().unwrap_or_default().to_string()
}

fn told_lead(w: &World, project: &str) -> String {
    let rows = w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().map(|r| r.words.clone()).collect::<Vec<_>>()).unwrap_or_default());
    rows.into_iter().chain(sent_to(w, &lead_of(w, project))).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_failed_full_run_closes_main_till_one_passes_and_an_item_put_first_still_lands() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    // Its run fails on nothing any item did: main is closed all the same.
    runner.ends_with(failed(None, Some("it fails at the last commit that passed too")));
    looks(&w);
    assert!(told_lead(&w, &project).contains("Main is closed to new landings till a run passes again: only an item you put first (LAND FIRST) lands meanwhile."), "{}", told_lead(&w, &project));
    let (footer, fh) = another(&w, &project, "Footer");
    says_done(&w, &project, "Footer", &footer, &fh, "b.txt");
    let (rail, rh) = another(&w, &project, "Rail");
    says_done(&w, &project, "Rail", &rail, &rh, "shared.txt");
    tick(&w);
    assert_eq!(head(&dir), at, "nothing more landed on a red main");
    for t in ["Footer", "Rail"] {
        let wait = wait_of(&w, &project, t);
        assert!(wait.starts_with(MAIN_CLOSED) && wait.contains(&format!("the full run failed at {}", &at[..7])) && wait.contains("An item the lead puts first lands meanwhile"), "{t}: {wait}");
        assert_eq!(item(&w, &project, t)["state"], "finishing", "it waits in the line, nobody asked");
    }
    // The lead puts Footer first (the fix): it lands; Rail still waits.
    w.hub().write(|st| st.desk.item_mut(&footer).unwrap().finish.as_mut().unwrap().first = 1);
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"));
    assert!(wait_of(&w, &project, "Rail").starts_with(MAIN_CLOSED));
    // The run on the fix passes: main opens and Rail lands.
    looks(&w);
    runner.ends_with(passed());
    looks(&w);
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Rail (#{rail})"), "{}", item(&w, &project, "Rail"));
}

#[test]
fn the_item_a_failure_was_traced_to_lands_its_fix_while_main_is_closed() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    runner.ends_with(passed());
    looks(&w);
    let (footer, fh, at_footer) = one_more(&w, &dir, &project, "Footer", "b.txt");
    runner.ends_with(failed(Some(Culprit { commit: at_footer.clone(), subject: format!("Footer (#{footer})") }), None));
    looks(&w);
    assert!(told_lead(&w, &project).contains(&format!("Main is closed to new landings till a run passes again: only #{footer}, or an item you put first (LAND FIRST) lands meanwhile.")), "{}", told_lead(&w, &project));
    assert_eq!(item(&w, &project, "Footer")["state"], "working", "reopened");
    let (rail, rh) = another(&w, &project, "Rail");
    says_done(&w, &project, "Rail", &rail, &rh, "by_builder.txt");
    tick(&w);
    assert_eq!(head(&dir), at_footer, "Rail waits");
    assert!(wait_of(&w, &project, "Rail").contains(&format!("Only #{footer} (its fix) or an item the lead puts first lands meanwhile")), "{}", wait_of(&w, &project, "Rail"));
    // Footer's fix lands though main is closed.
    tick(&w);
    says_done(&w, &project, "Footer", &footer, &fh, "shared.txt");
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"), "{}", item(&w, &project, "Footer"));
    assert_ne!(head(&dir), at_footer);
}

#[test]
fn a_failure_only_flaky_tests_make_leaves_main_open() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    // As 4b1f4e3766's run (#1889): everything it failed on passed when run once more, and the script says it failed.
    let mut end = failed(None, Some("culprit unknown: what failed passed when run once more, so it fails only sometimes"));
    if let crate::desk::hub::landing::full_run_kit::FullRunEnd::Result(r) = &mut end {
        r.flaky = r.failed.clone();
    }
    runner.ends_with(end);
    looks(&w);
    // What the lead and Activity were told of it.
    let told = format!("{}\n{}", told_lead(&w, &project), super::desk_full_run::told(&w, &project));
    assert!(!told.contains("Main is closed") && !told.contains("Full run failed"), "{told}");
    // It counts as passed: the line says so and names the flaky tests, and it's the last commit that passed.
    assert!(told.contains("Full run passed on main") && told.contains("hub::tests::header_stays, tests/rail.test.js failed once and passed when run again: they fail only sometimes."), "{told}");
    let repo = runner.asks().last().expect("its run was asked for").repo.clone();
    assert_eq!(crate::desk::hub::landing::full_run::last_passed(&repo), Some(at));
    one_more(&w, &dir, &project, "Footer", "b.txt");
}

#[test]
fn the_quick_checks_run_on_the_very_commit_main_moves_to_and_a_failure_keeps_main_where_it_was() {
    let w = World::new();
    let (_, dir, project, id, h, _) = in_cue_passed(&w);
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let seen = w.home().join("quick-seen.txt");
    *crate::locking::lock(&fake.quick, "fake installer quick") = vec![
        format!("[Build check] git rev-parse HEAD >> '{}'", seen.display()),
        "[Code check] test ! -f by_builder.txt".to_string(),
    ];
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    assert_eq!(std::fs::read_to_string(&seen).unwrap().trim(), at, "checked on exactly what landed");
    let ran: Vec<String> = item(&w, &project, "Header jumps")["finish"]["ran"].as_array().cloned().unwrap_or_default().iter().map(|r| format!("{} {}", r["name"].as_str().unwrap_or(""), r["ok"])).collect();
    assert!(ran.contains(&"Build check true".to_string()) && ran.contains(&"Code check true".to_string()), "{ran:?}");
    // One whose work fails the code check goes back to its holder, at work again (#1427): main stays where it was.
    let (footer, fh) = another(&w, &project, "Footer");
    says_done(&w, &project, "Footer", &footer, &fh, "by_builder.txt");
    tick(&w);
    assert_eq!(head(&dir), at, "nothing landed");
    assert_eq!(item(&w, &project, "Footer")["state"], "working", "{}", item(&w, &project, "Footer"));
    assert!(sent_to(&w, &fh).join("\n").contains("\"Code check\""), "{:?}", sent_to(&w, &fh));
}
