//! Try first (#1483) walked across its combinations (#1499): beside a way that checks once it's finished on the same
//! Desk, two items waiting to try at once, a clash for the second of them, a restart with two waiting or with your
//! Looks right said but its landing not run yet, and the lead proposing when you check. The single-item paths are in
//! desk_check_first.rs; Open preview with Try first is in desk_try_preview.rs.

use super::desk::{desk, second, sent_to};
use super::desk_check_first::{begin, begin_late, lands, Tried};
use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::set;
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::Path;

/// Another item on `t`'s Desk, routed by its lead to a session of its own, working in a copy of its own.
pub(super) struct Other {
    pub(super) title: String,
    pub(super) id: String,
    pub(super) h: String,
    pub(super) copy: String,
}

/// Item `title` made by `t`'s lead and routed to a new session `name`, landing by way `way` ("" its Desk's default):
/// started in a copy of its own.
pub(super) fn routed(t: &Tried, title: &str, name: &str, way: &str) -> Other {
    let h = second(&t.w, name);
    let l = t.lead();
    t.w.advance(1000);
    ends(&t.w, &l, &format!("ITEM: bug | {title} | done when: it stays put"));
    let id = item(&t.w, &t.project, title)["id"].as_str().unwrap().to_string();
    t.w.advance(1000);
    let pick = if way.is_empty() { String::new() } else { format!("\nWAY: #{id} -> {way}") };
    ends(&t.w, &l, &format!("ROUTE: #{id} -> {name} | why: it knows it{pick}"));
    t.ticks();
    let it = item(&t.w, &t.project, title);
    assert_eq!(it["state"], "working", "{title} started: {it}");
    let copy = it["tree"]["path"].as_str().unwrap_or_else(|| panic!("{title}: no copy of its own: {it}")).to_string();
    Other { title: title.into(), id, h, copy }
}

impl Other {
    fn it(&self, t: &Tried) -> Value {
        item(&t.w, &t.project, &self.title)
    }

    /// Its holder's DONE, after writing `text` to `file` in its copy.
    fn done(&self, t: &Tried, file: &str, text: &str) {
        std::fs::write(Path::new(&self.copy).join(file), text).unwrap();
        t.w.advance(1000);
        ends(&t.w, &self.h, &format!("Fixed.\nDONE: #{}", self.id));
        t.ticks();
    }

    /// It waits for you to try it on its own copy, saying `wait`, not on main.
    fn waits(&self, t: &Tried, wait: &str) {
        let it = self.it(t);
        assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("try")), "{} waits to try: {it}", self.title);
        assert_eq!(it["finish"]["wait"].as_str().unwrap_or(""), wait, "{it}");
        assert_eq!(it["tree"]["path"].as_str(), Some(self.copy.as_str()), "on its own copy: {it}");
        assert!(!on_main(t, &self.id), "{} not on main", self.title);
    }

    fn looks_right(&self, t: &Tried) {
        t.w.hub().desk_looks_right(&self.id).unwrap_or_else(|e| panic!("Looks right refused: {e}: {}", self.it(t)));
        t.ticks();
    }
}

/// Whether item `id` has a commit on main.
fn on_main(t: &Tried, id: &str) -> bool {
    git(&t.dir, &["log", "--format=%s", "main"]).contains(&format!("(#{id})"))
}

/// How many copies of `t`'s repository items waiting to try hold, and how many of its items at once are taken.
fn held(t: &Tried) -> (u32, usize) {
    let repo = t.it()["tree"]["repo"].as_str().unwrap_or("").to_string();
    t.w.hub().read(|st| (crate::desk::hub::landing::try_first::trying(st, &repo), crate::desk::hub::landing::remote_place::machine_load(st, &t.project, "")))
}

/// `t`'s item waiting to try, and "Footer moves" beside it, its work `text` in a.txt, waiting too.
fn two_waiting(t: &Tried, file: &str, text: &str) -> Other {
    t.waits("");
    let b = routed(t, "Footer moves", "cue-two", "");
    b.done(t, file, text);
    b.waits(t, "");
    t.waits("");
    b
}

/// 1. Two ways on one Desk: an item by the Desk's own way (checked once it's finished) lands, its step after runs,
/// and it waits for your check, while the one by the way that checks first still waits on its copy; your Looks right
/// then lands that one on top, checked again on the new main.
#[test]
fn beside_a_way_that_checks_once_finished_one_lands_and_the_other_still_waits_to_try() {
    let t = begin();
    t.waits("");
    let b = routed(&t, "Footer moves", "cue-two", "Standard");
    assert_eq!(b.it(&t)["way"].as_str(), Some("Standard"), "{}", b.it(&t));
    b.done(&t, "b.txt", "footer\n");
    let it = b.it(&t);
    assert_eq!(it["state"], "to_check", "landed, then waits for your check: {it}");
    assert_ne!(it["landing"]["check_first"], true, "{it}");
    assert_eq!(git(&t.dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Footer moves (#{})", b.id));
    assert_eq!(Tried::read(&t.after), "a\n", "its step after ran");
    // The one by the way that checks first still waits on its copy (the step after that ran was the other's).
    let it = t.it();
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["tree"]["path"].as_str()), (Some("finishing"), Some("try"), Some(t.copy.as_str())), "{it}");
    assert!(!on_main(&t, &t.id));
    t.looks_right();
    let it = t.it();
    assert_eq!(it["state"], "done", "{it}");
    assert_eq!(git(&t.dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{})", t.id), "on top of the other");
    assert_eq!(git(&t.dir, &["show", "main:b.txt"]), "footer\n", "the other's work stays");
    assert_eq!(Tried::read(&t.checked), "c\nc\nc\n", "each checked once, and the one that waited again on the new main");
    assert_eq!(Tried::read(&t.after), "a\na\n", "each one's step after ran once");
}

/// 5. Two items waiting to try at once, with one item at once: both hold copies, neither counts, so a third starts;
/// Looks right on one lands only that one, then the other's lands on top, brought up and checked again.
#[test]
fn two_waiting_to_try_hold_their_copies_past_items_at_once_and_each_lands_on_its_own_looks_right() {
    two_hold_their_copies(begin());
}

/// 5, begun eight minutes before midnight (#1629): the first is done before it, the second after, and the Desk still
/// has each, done, once the day turns.
#[test]
fn two_waiting_to_try_across_midnight_each_lands_on_its_own_looks_right() {
    two_hold_their_copies(begin_late());
}

fn two_hold_their_copies(t: Tried) {
    let mut l = lands(&t.checked, &t.after, "way", "[Deploy] echo a >> {after}");
    l["at_once"] = json!(1);
    set(&t.w, &t.h, l);
    t.waits("");
    let b = routed(&t, "Footer moves", "cue-two", "");
    b.done(&t, "b.txt", "footer\n");
    b.waits(&t, "");
    assert_eq!(held(&t), (2, 0), "two copies held, none of the items at once");
    let c = routed(&t, "Sidebar moves", "cue-three", "");
    assert!(!c.copy.is_empty());
    t.looks_right();
    assert_eq!(t.it()["state"], "done", "{}", t.it());
    assert!(on_main(&t, &t.id), "the one you said yes to landed");
    b.waits(&t, "");
    assert_eq!(Tried::read(&t.after), "a\n", "only its step after ran");
    b.looks_right(&t);
    assert_eq!(b.it(&t)["state"], "done", "{}", b.it(&t));
    assert_eq!(git(&t.dir, &["log", "-2", "--format=%s", "main"]).trim(), format!("Footer moves (#{})\nHeader jumps (#{})", b.id, t.id));
    assert_eq!(git(&t.dir, &["show", "main:a.txt"]), "its work\n");
    assert_eq!(Tried::read(&t.checked), "c\nc\nc\n", "the second checked again on the new main");
    assert_eq!(Tried::read(&t.after), "a\na\n");
}

/// 6. The second of two waiting items clashes with the first once that lands: your Looks right on it sends it back
/// to its session, told; settled, it waits again saying it changed since you looked, and your yes lands it.
#[test]
fn the_second_of_two_waiting_clashes_once_the_first_lands_and_comes_back_changed_since_you_looked() {
    let t = begin();
    let b = two_waiting(&t, "a.txt", "footer's\n");
    t.looks_right();
    assert_eq!(git(&t.dir, &["show", "main:a.txt"]), "its work\n", "the first landed");
    b.looks_right(&t);
    let it = b.it(&t);
    assert_eq!(it["state"], "working", "back to its session: {it}");
    assert!(sent_to(&t.w, &b.h).iter().any(|x| x.contains("clashes with main")), "told of the clash: {:?}", sent_to(&t.w, &b.h));
    assert!(!on_main(&t, &b.id));
    std::fs::write(Path::new(&b.copy).join("a.txt"), "its work\n").unwrap();
    b.done(&t, "b.txt", "footer's\n");
    b.waits(&t, crate::desk::hub::landing::try_first::CHANGED);
    assert!(b.it(&t)["finish"]["approved"].is_null(), "{}", b.it(&t));
    b.looks_right(&t);
    assert_eq!(b.it(&t)["state"], "done", "{}", b.it(&t));
    let log = git(&t.dir, &["log", "--stat", "--format=%s", "main"]);
    assert!(log.contains(&format!("Footer moves (#{})", b.id)) && git(&t.dir, &["ls-tree", "--name-only", "main"]).contains("b.txt"), "its settled work on main: {log}\n{}", b.it(&t));
}

/// 7. Two waiting to try across a restart: both still wait on their copies, and each lands on its own Looks right.
#[test]
fn two_waiting_to_try_survive_a_restart_and_each_lands_on_its_looks_right() {
    let mut t = begin();
    let b = two_waiting(&t, "b.txt", "footer\n");
    t.w.relaunch();
    t.ticks();
    t.waits("");
    b.waits(&t, "");
    assert_eq!(held(&t), (2, 0));
    t.looks_right();
    assert_eq!(t.it()["state"], "done", "{}", t.it());
    b.looks_right(&t);
    assert_eq!(b.it(&t)["state"], "done", "{}", b.it(&t));
}

/// 7. Your Looks right said, Cue restarted before its landing ran: it lands after the restart, not asked again.
#[test]
fn looks_right_said_then_a_restart_before_its_landing_ran_still_lands_it() {
    let mut t = begin();
    t.waits("");
    t.w.hub().desk_looks_right(&t.id).unwrap();
    // Cue stops before the landing line your yes asked for ran: that follow-up is lost.
    t.w.relaunch_cut();
    assert_eq!(t.it()["finish"]["approved"], true, "your yes kept across the restart: {}", t.it());
    t.ticks();
    t.landed_done("a.txt", "its work\n");
    assert_eq!(Tried::read(&t.checked), "c\n", "the same tree isn't checked again");
}

/// The Yes / No card waiting in lead `l`'s chat with a change to how work lands.
fn card(w: &World, l: &str) -> Option<Value> {
    w.snapshot().cards_of(l).into_iter().find(|c| !c["tool_input"]["desk_lands"].is_null() && c["status"] == "pending").cloned()
}

/// 8. The lead proposing when you check: a Yes / No card; nothing saved before your answer, nothing on No, saved on
/// Yes (either way the lead says it), and the item that finishes after it waits to try.
#[test]
fn the_leads_check_before_it_lands_is_a_yes_no_card_saved_only_on_yes() {
    let w = World::new();
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let mut l = lands(&checked, &after, "own", "[Deploy] echo a >> {after}");
    l.as_object_mut().unwrap().remove("way_check_first");
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, l.clone()), |_, _, _| {});
    let main = git(&dir, &["rev-parse", "main"]);
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    let t = Tried { w, dir, project, id, h, copy, checked, after, main };
    let lead = t.lead();
    let now = || desk(&t.w, &t.project)["lands"]["set"]["check_first"].clone();
    assert_eq!(now(), "finished");
    ends(&t.w, &lead, "LANDS: way Standard -> check before it lands | why: the user wants to try it first");
    let ask = card(&t.w, &lead).expect("asked of you");
    assert!(ask.to_string().contains("wait for your Looks right before it lands"), "{ask}");
    // Its Now and After say what changes (#1507): when you check, not the same line twice.
    let card_lines = &ask["tool_input"]["desk_lands"];
    assert!(card_lines["now"].as_str().unwrap_or_default().ends_with("You check it after it lands."), "{card_lines}");
    assert!(card_lines["after"].as_str().unwrap_or_default().ends_with("You check it before it lands."), "{card_lines}");
    assert_eq!(now(), "finished", "the lead's line alone changes nothing");
    super::desk_remote::answer(&t.w, ask["id"].as_str().unwrap(), "No");
    assert_eq!(now(), "finished", "nothing saved on No");
    assert!(sent_to(&t.w, &lead).iter().any(|x| x.contains("The user said no")));
    ends(&t.w, &lead, "LANDS: when you check -> before it lands | why: the user asked again");
    let ask = card(&t.w, &lead).expect("asked again");
    assert_eq!(now(), "finished", "not before your yes");
    super::desk_remote::answer(&t.w, ask["id"].as_str().unwrap(), "Yes");
    assert_eq!(now(), "before", "saved on Yes");
    assert!(sent_to(&t.w, &lead).iter().any(|x| x.contains("The user said yes")));
    t.done("a.txt", "its work\n");
    t.waits("");
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
}
