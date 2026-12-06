//! A failed code check goes straight back to the session that did the work, at work again, never to the Desk's lead
//! (#1427): at DONE, run on its copy before it joins the landing line (landing/code_first.rs), and at landing, as a
//! quick check of main plus the item (landing/land_check.rs). The checks are plain shell steps a fake installer gives.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::Fake;
use super::desk_full_run::in_cue_passed;
use super::desk_spec_copies::{another, copy_of, head, lead_of, sent_to, subject};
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

/// Item `id` is at work again, its holder `h` told what failed, its lead asked nothing.
fn back_to_holder(w: &World, project: &str, title: &str, id: &str, h: &str) {
    let it = item(w, project, title);
    assert_eq!(it["state"], "working", "{it}");
    let told = sent_to(w, h).join("\n");
    assert!(told.contains(&format!("Desk item #{id} ({title}) isn't done: Its check failed at \"Code check\"")), "{told}");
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
