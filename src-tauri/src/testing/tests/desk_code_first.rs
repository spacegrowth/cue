//! A failed code check goes straight back to the session that did the work, at work again, never to the Desk's lead
//! (#1427): at DONE, run on its copy before it joins the landing line (landing/code_first.rs), and at landing, as a
//! quick check of main plus the item (landing/land_check.rs). The checks are plain shell steps a fake installer gives.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::Fake;
use super::desk_full_run::in_cue_passed;
use super::desk_spec_copies::{another, copy_of, head, lead_of, sent_to, subject};
use super::team::git;
use crate::testing::World;
use std::sync::Arc;

/// A fake installer whose quick checks are `steps`.
fn quick(w: &World, steps: Vec<String>) {
    let fake = Arc::new(Fake::default());
    *crate::locking::lock(&fake.quick, "fake installer quick") = steps;
    w.hub().desk_set_installer(fake);
}

/// Everything the Desk's lead was told: its feed's rows and what reached it.
fn told_lead(w: &World, project: &str) -> String {
    let rows = w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().map(|r| r.words.clone()).collect::<Vec<_>>()).unwrap_or_default());
    rows.into_iter().chain(sent_to(w, &lead_of(w, project))).collect::<Vec<_>>().join("\n")
}

/// Item `title` (`id`, held by `h`) leaves what the code check refuses in its copy, with `file`, and says DONE.
fn done_failing(w: &World, project: &str, title: &str, id: &str, h: &str, file: &str) {
    let copy = copy_of(w, project, title);
    std::fs::write(copy.join(file), "x\n").unwrap();
    std::fs::write(copy.join("by_builder.txt"), "x\n").unwrap();
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
    tick(w);
}

/// Item `id` is at work again, its holder `h` told its code check failed, its lead asked nothing.
fn back_to_holder(w: &World, project: &str, title: &str, id: &str, h: &str) {
    back_from(w, project, title, id, h, "Code check");
}

/// Item `id` is at work again, its holder `h` told its check failed at step `step`, its lead asked nothing.
fn back_from(w: &World, project: &str, title: &str, id: &str, h: &str, step: &str) {
    let it = item(w, project, title);
    assert_eq!(it["state"], "working", "{it}");
    let told = sent_to(w, h).join("\n");
    assert!(told.contains(&format!("Desk item #{id} ({title}) isn't done: Its check failed at \"{step}\"")), "{told}");
    assert!(told.contains(&format!("Say DONE: #{id} when it is")), "{told}");
    assert!(!told_lead(w, project).contains("Its check failed"), "{}", told_lead(w, project));
}

#[test]
fn done_with_a_failing_code_check_goes_back_to_its_holder_and_never_joins_the_landing_line() {
    let w = World::new();
    let (_, dir, project, _, _, start) = in_cue_passed(&w);
    let line = w.home().join("line-seen.txt");
    quick(&w, vec![format!("[Build check] echo x >> '{}'", line.display()), "[Code check] test ! -f by_builder.txt".to_string()]);
    let (footer, fh) = another(&w, &project, "Footer");
    assert_eq!(item(&w, &project, "Footer")["tree"]["card_tests"], true, "in Cue's own source");
    done_failing(&w, &project, "Footer", &footer, &fh, "b.txt");
    assert_eq!(head(&dir), start, "nothing landed");
    assert!(!line.exists(), "the landing line's checks never ran on it");
    back_to_holder(&w, &project, "Footer", &footer, &fh);
    assert!(sent_to(&w, &fh).join("\n").contains("in its copy"));
    // Fixed in its copy and DONE again: it lands.
    std::fs::remove_file(copy_of(&w, &project, "Footer").join("by_builder.txt")).unwrap();
    ends(&w, &fh, &format!("Fixed now.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"), "{}", item(&w, &project, "Footer"));
    assert!(line.exists(), "checked in the line this time");
}

#[test]
fn a_failed_code_check_at_landing_goes_straight_back_to_its_holder() {
    let w = World::new();
    let (_, dir, project, _, _, start) = in_cue_passed(&w);
    quick(&w, vec!["[Code check] test ! -f by_builder.txt".to_string()]);
    let (footer, fh) = another(&w, &project, "Footer");
    // Its copy not counted as Cue's own source: nothing runs before the line, so the landing's check catches it.
    w.hub().write(|st| st.desk.item_mut(&footer).and_then(|i| i.tree.as_mut()).map(|t| t.card_tests = false));
    done_failing(&w, &project, "Footer", &footer, &fh, "b.txt");
    assert_eq!(head(&dir), start, "nothing landed");
    back_to_holder(&w, &project, "Footer", &footer, &fh);
    assert!(!sent_to(&w, &fh).join("\n").contains("in its copy"), "caught at landing");
}

/// The window's HTML escape test, as Cue's own source has it.
const HTML_ESCAPE_TEST: &str = include_str!("../../../../tests/html_escape.test.js");

#[test]
fn an_unescaped_html_value_goes_back_to_its_holder_at_done_not_at_landing() {
    let w = World::new();
    let (_, dir, project, _, _, start) = in_cue_passed(&w);
    // The Desk's landing check, as Cue's own Desk has it: the HTML escape test, then the code check.
    let landed_check = w.home().join("landing-check-seen.txt");
    w.hub().desk_lands_set(&project, &serde_json::json!({ "check": "command", "check_steps": ["[HTML escape] node tests/html_escape.test.js"] })).unwrap();
    quick(&w, vec![format!("[Build check] echo x >> '{}'", landed_check.display()), "[Code check] true".to_string()]);
    with_escape_test(&dir);
    let start_now = head(&dir);
    assert_ne!(start_now, start);
    let (footer, fh) = another(&w, &project, "Footer");
    let copy = copy_of(&w, &project, "Footer");
    // A title put in the window's HTML as it is, as #1404 and #1405 had.
    std::fs::write(copy.join("ui/footer.js"), "const footer = (it) => `<b>${it.title}</b>`;\n").unwrap();
    ends(&w, &fh, &format!("Fixed.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(head(&dir), start_now, "nothing landed");
    assert!(!landed_check.exists(), "sent back at DONE: the landing line's checks never ran on it");
    back_from(&w, &project, "Footer", &footer, &fh, "HTML escape");
    let told = sent_to(&w, &fh).join("\n");
    assert!(told.contains("in its copy") && told.contains("ui/footer.js"), "its session is told where: {told}");
    // Escaped in its copy and DONE again: it lands.
    std::fs::write(copy.join("ui/footer.js"), "const footer = (it) => `<b>${esc(it.title)}</b>`;\n").unwrap();
    ends(&w, &fh, &format!("Escaped.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"), "{}", item(&w, &project, "Footer"));
    assert!(landed_check.exists(), "checked in the line this time");
}

/// #1852: the brief promises the HTML escape test at DONE on every Desk on Cue, so it's one of Cue's own quick checks,
/// not only a step a Desk saved. A Desk with no check steps of its own still sends an unescaped value back at DONE.
#[test]
fn cues_own_quick_checks_send_an_unescaped_html_value_back_at_done_with_no_step_saved() {
    use crate::desk::hub::landing::install::{CUE_QUICK, HTML_CHECK};
    assert!(CUE_QUICK.contains(&HTML_CHECK), "beside the code check in Cue's quick checks");
    let w = World::new();
    let (_, dir, project, _, _, _) = in_cue_passed(&w);
    let landed_check = w.home().join("landing-check-seen.txt");
    // Cue's quick checks as the app gives them, the build and the code check stood in for (no cargo here).
    quick(&w, vec![format!("[Build check] echo x >> '{}'", landed_check.display()), "[Code check] true".to_string(), HTML_CHECK.to_string()]);
    with_escape_test(&dir);
    let start = head(&dir);
    let (footer, fh) = another(&w, &project, "Footer");
    let copy = copy_of(&w, &project, "Footer");
    std::fs::write(copy.join("ui/footer.js"), "const footer = (it) => `<b>${it.title}</b>`;\n").unwrap();
    ends(&w, &fh, &format!("Fixed.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(head(&dir), start, "nothing landed");
    assert!(!landed_check.exists(), "sent back at DONE: the landing line's checks never ran on it");
    back_from(&w, &project, "Footer", &footer, &fh, "HTML escaped");
    assert!(sent_to(&w, &fh).join("\n").contains("ui/footer.js"), "{:?}", sent_to(&w, &fh));
    std::fs::write(copy.join("ui/footer.js"), "const footer = (it) => `<b>${esc(it.title)}</b>`;\n").unwrap();
    ends(&w, &fh, &format!("Escaped.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"), "{}", item(&w, &project, "Footer"));
}

/// Main in `dir` with Cue's HTML escape test and an escaper in its window, committed.
fn with_escape_test(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::write(dir.join("tests/html_escape.test.js"), HTML_ESCAPE_TEST).unwrap();
    std::fs::write(dir.join("ui/esc.js"), "const esc = (s) => String(s);\n").unwrap();
    // The World's repository ignores all but its few files: the window's folder and the tests' are its too.
    let ignore = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
    std::fs::write(dir.join(".gitignore"), format!("{ignore}!ui\n!ui/*\n!tests\n!tests/*\n")).unwrap();
    git(dir, &["add", ".gitignore", "tests/html_escape.test.js", "ui/esc.js"]);
    git(dir, &["commit", "-q", "-m", "The HTML escape test"]);
}

/// #1426 (#1434): worked on another machine, it said DONE with a value unescaped in the window's HTML and bounced at
/// landing, the check at DONE never run for work fetched from there. Now that work is checked on its copy here as
/// soon as it's fetched, and goes straight back to its holder there.
#[test]
fn an_unescaped_html_value_from_another_machine_goes_back_to_its_holder_at_done() {
    let w = World::new();
    let landed_check = w.home().join("landing-check-seen.txt");
    let seen = landed_check.clone();
    let ((dir, _, there, project, id, h), _ssh) = super::desk_remote::routed_there_with(&w, move |w, project, dir| {
        super::desk_finish::as_this_cue(dir);
        w.hub().desk_lands_set(project, &serde_json::json!({ "check": "command", "check_steps": ["[HTML escape] node tests/html_escape.test.js"] })).unwrap();
        quick(w, vec![format!("[Build check] echo x >> '{}'", seen.display()), "[Code check] true".to_string()]);
        with_escape_test(dir);
        git(dir, &["push", "-q", "origin", "main"]);
    });
    let start = head(&dir);
    super::desk_remote::works_there(&there, &id, "ui/footer.js", "const footer = (it) => `<b>${it.title}</b>`;\n", "footer");
    ends(&w, &h, &super::desk_remote::done_there(&there, &id));
    tick(&w);
    assert_eq!(head(&dir), start, "nothing landed");
    assert!(!landed_check.exists(), "sent back at DONE: the landing line's checks never ran on it");
    back_from(&w, &project, "Header jumps", &id, &h, "HTML escape");
    assert!(sent_to(&w, &h).join("\n").contains("ui/footer.js"), "{:?}", sent_to(&w, &h));
    // Escaped there and DONE again: it lands.
    super::desk_remote::works_there(&there, &id, "ui/footer.js", "const footer = (it) => `<b>${esc(it.title)}</b>`;\n", "escaped");
    ends(&w, &h, &super::desk_remote::done_there(&there, &id));
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Header jumps (#{id})"), "{}", item(&w, &project, "Header jumps"));
    assert!(landed_check.exists(), "checked in the line this time");
}

/// #1491: a check's temp folder is its own and new each time (#1434), and Cue's build kept its Swift helpers in the
/// temp folder, so every check built both voice helpers from nothing: #1485 sat on "checking" for 20+ minutes. Each
/// step of a check is told where the helpers built before are (CUE_SWIFT_HOME, read by build.rs), outside its own
/// temp folder, so a check builds them only when their sources changed.
#[test]
fn a_check_builds_on_the_swift_helpers_built_before_not_from_nothing() {
    let w = World::new();
    let (_, dir, project, _, _, _) = in_cue_passed(&w);
    let seen = w.home().join("check-env.txt");
    quick(&w, vec![format!("[Build] printf '%s|%s\\n' \"$CUE_SWIFT_HOME\" \"$TMPDIR\" >> '{}'", seen.display())]);
    let (footer, fh) = another(&w, &project, "Footer");
    std::fs::write(copy_of(&w, &project, "Footer").join("b.txt"), "x\n").unwrap();
    ends(&w, &fh, &format!("Fixed.\nDONE: #{footer}"));
    tick(&w);
    assert_eq!(subject(&dir, "HEAD"), format!("Footer (#{footer})"), "{}", item(&w, &project, "Footer"));
    let runs = std::fs::read_to_string(&seen).unwrap();
    let shared = crate::desk::hub::landing::tree_files::shared_swift_home();
    assert!(!runs.trim().is_empty(), "its check ran");
    for run in runs.lines() {
        let (swift, tmp) = run.split_once('|').unwrap();
        assert_eq!(swift, shared, "the helpers built before: {runs}");
        assert!(!tmp.is_empty() && !swift.starts_with(tmp), "never in the check's own temp folder: {runs}");
    }
}
