//! A way that checks before it lands (#1483, desk/hub/landing/try_first.rs): DONE, its check, then it waits on its own
//! copy for your Looks right (finish step "try"), main untouched; Looks right lands it and runs its steps after, done
//! with no second check; Send back takes it to its session on the same copy; main moving meanwhile brings it up to
//! main and checks it again, or, on a clash, sends it back and it comes back "changed since you looked".

use super::desk::{desk, second, sent_to};
use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_lands::set;
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A Desk set up, its item said DONE in its own copy and ticked on: what each test reads.
pub(super) struct Tried {
    pub(super) w: World,
    pub(super) dir: PathBuf,
    pub(super) project: String,
    pub(super) id: String,
    pub(super) h: String,
    pub(super) copy: String,
    pub(super) checked: String,
    pub(super) after: String,
    pub(super) main: String,
}

impl Tried {
    pub(super) fn it(&self) -> Value {
        item(&self.w, &self.project, "Header jumps")
    }

    pub(super) fn read(p: &str) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    /// Ticks enough for the landing line, its check and its steps after.
    pub(super) fn ticks(&self) {
        turns(&self.w);
    }

    /// Its Desk's lead.
    pub(super) fn lead(&self) -> String {
        desk(&self.w, &self.project)["lead"]["sid"].as_str().unwrap().to_string()
    }

    /// Its holder's DONE (again), after writing `text` to `file` in its copy.
    pub(super) fn done(&self, file: &str, text: &str) {
        std::fs::write(Path::new(&self.copy).join(file), text).unwrap();
        self.w.advance(1000);
        ends(&self.w, &self.h, &format!("Fixed.\nDONE: #{}", self.id));
        self.ticks();
    }

    /// It waits for you to try it on its copy, saying `wait`: main and the steps after untouched.
    pub(super) fn waits(&self, wait: &str) {
        let it = self.it();
        let f = &it["finish"];
        assert_eq!((it["state"].as_str(), f["step"].as_str()), (Some("finishing"), Some("try")), "waits to try: {it}");
        assert_eq!(f["wait"].as_str().unwrap_or(""), wait, "{it}");
        assert_eq!(it["tree"]["path"].as_str(), Some(self.copy.as_str()), "on its own copy: {it}");
        assert_eq!(Self::read(&self.after), "", "no step after landing ran");
        assert!(!git(&self.dir, &["log", "--format=%s", "main"]).contains(&format!("(#{})", self.id)), "not on main");
    }

    /// Your Looks right, and the landing line's turn.
    pub(super) fn looks_right(&self) {
        let r = self.w.hub().desk_looks_right(&self.id).unwrap_or_else(|e| panic!("Looks right refused: {e}: {}", self.it()));
        assert_eq!(r["files"], 0, "{r}");
        self.ticks();
    }

    /// Landed on main with `file`'s text, its step after run once, and done: never to check.
    pub(super) fn landed_done(&self, file: &str, text: &str) {
        let it = self.it();
        assert_eq!(it["state"], "done", "no second check: {it}");
        assert_eq!(git(&self.dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{})", self.id));
        assert_eq!(git(&self.dir, &["show", &format!("main:{file}")]), text);
        assert_eq!(Self::read(&self.after), "a\n", "its step after landing ran once");
    }
}

/// The settings: a check, a step after landing, and `first_on` saying where "before it lands" is set: on a way of its
/// own the Desk picks by default ("way"), or on the Desk's own way ("own").
pub(super) fn lands(checked: &str, after: &str, first_on: &str, after_step: &str) -> Value {
    // A tree with a file "broken" in it fails it.
    let check = vec![format!("[Check] echo c >> {checked} && test ! -f broken")];
    let after_steps = vec![after_step.replace("{after}", after)];
    let mut l = json!({ "where": "copy", "how": "squash", "onto": "", "push": "ask", "check": "command", "check_steps": check,
        "after": "command", "after_steps": after_steps, "after_when": "each" });
    if first_on == "own" {
        l["way_check_first"] = json!(true);
    } else {
        l["ways"] = json!([{ "name": "Try first", "when": "", "check_steps": check, "after_steps": after_steps, "check_first": true }]);
        l["way_default"] = json!("Try first");
    }
    l
}

pub(super) fn begin_with(first_on: &str, after_step: &str) -> Tried {
    begin_on(World::new(), first_on, after_step)
}

/// `begin`, its clock moved on to eight minutes short of the next local midnight: its items are done before
/// midnight and read after it, as in a run started late in the evening (#1629).
pub(super) fn begin_late() -> Tried {
    let w = World::new();
    let now = crate::clock::now_ms();
    // Today's midnight plus a day and a half is tomorrow's noon: its own midnight is the next one, whatever the
    // daylight saving.
    let midnight = crate::hub::today::local_start(crate::hub::today::local_start(now, false) + 36 * 3_600_000, false);
    w.clock().advance((midnight - 8 * 60_000).saturating_sub(now));
    begin_on(w, "way", "[Deploy] echo a >> {after}")
}

/// `begin_with` on World `w`.
fn begin_on(w: World, first_on: &str, after_step: &str) -> Tried {
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let l = lands(&checked, &after, first_on, after_step);
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, l.clone()), |_, _, _| {});
    let main = git(&dir, &["rev-parse", "main"]);
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy of its own")).to_string();
    let t = Tried { w, dir, project, id, h, copy, checked, after, main };
    t.done("a.txt", "its work\n");
    t
}

/// On a way of its own that checks first, its step after landing writing "a".
pub(super) fn begin() -> Tried {
    begin_with("way", "[Deploy] echo a >> {after}")
}

/// Ticks enough for the landing line, its check and its steps after.
pub(super) fn turns(w: &World) {
    for _ in 0..5 {
        w.advance(2000);
        tick(w);
    }
    w.settle();
}

/// A commit on main in the main checkout, as another item's landing makes.
pub(super) fn main_moves(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "-f", file]);
    git(dir, &["commit", "-q", "-m", "Another item"]);
}

#[test]
fn checked_it_waits_on_its_copy_main_untouched_and_not_counted_at_once() {
    let t = begin();
    t.waits("");
    assert_eq!(Tried::read(&t.checked), "c\n", "checked once before it waits");
    assert_eq!(git(&t.dir, &["rev-parse", "main"]), t.main, "main untouched");
    assert_eq!(t.it()["landing"]["check_first"], true, "its answer says so: {}", t.it());
    assert_eq!(t.it()["finish"]["way"], "Try first", "{}", t.it());
    // Its copy is held, but not against the items at once: nobody works on it.
    let repo = t.it()["tree"]["repo"].as_str().unwrap_or("").to_string();
    let (load, trying) = t.w.hub().read(|st| (crate::desk::hub::landing::remote_place::machine_load(st, &t.project, ""), crate::desk::hub::landing::try_first::trying(st, &repo)));
    assert_eq!((load, trying), (0, 1));
    // The tick leaves it waiting.
    t.ticks();
    t.waits("");
    // The lead reads it as waiting for the user, not on main yet.
    let lead = t.w.hub().read(|st| crate::desk::hub::landing::try_first::lead_words(st.desk.item(&t.id).unwrap()));
    assert_eq!(lead, "waiting for the user to try it, not on main yet");
}

#[test]
fn looks_right_lands_it_runs_its_steps_after_and_its_done() {
    let t = begin();
    t.waits("");
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
    assert_eq!(Tried::read(&t.checked), "c\n", "the same tree isn't checked again");
    assert!(!Path::new(&t.copy).exists(), "its copy is gone");
}

#[test]
fn send_back_takes_it_to_its_session_on_the_same_copy_and_its_done_waits_again() {
    let t = begin();
    t.waits("");
    t.w.hub().desk_item_act(&t.id, "send_back", "Make it blue").unwrap();
    t.w.settle();
    let it = t.it();
    assert_eq!(it["state"], "working", "{it}");
    assert_eq!(it["tree"]["path"].as_str(), Some(t.copy.as_str()), "the same copy: {it}");
    assert_ne!(it["finish"]["approved"], true, "no yes of yours left on it: {it}");
    assert_ne!(it["changed_since_looked"], true, "{it}");
    assert_eq!(git(&t.dir, &["rev-parse", "main"]), t.main, "nothing landed");
    let told = t.w.hosted.sent().into_iter().any(|(s, x)| s == t.h && x.contains("Make it blue"));
    assert!(told, "its session has your words: {:?}", t.w.hosted.sent());
    t.done("a.txt", "its blue work\n");
    t.waits("");
    t.looks_right();
    t.landed_done("a.txt", "its blue work\n");
}

#[test]
fn main_moved_while_it_waited_is_brought_up_checked_again_and_landed() {
    let t = begin();
    t.waits("");
    main_moves(&t.dir, "b.txt", "another\n");
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
    assert_eq!(git(&t.dir, &["show", "main:b.txt"]), "another\n", "the other item's work stays");
    assert_eq!(Tried::read(&t.checked), "c\nc\n", "checked again on the new tree");
}

#[test]
fn a_clash_after_looks_right_goes_back_and_comes_back_changed_since_you_looked() {
    let t = begin();
    t.waits("");
    main_moves(&t.dir, "a.txt", "main's\n");
    t.looks_right();
    let it = t.it();
    assert_eq!(it["state"], "working", "back to its session: {it}");
    assert_eq!(git(&t.dir, &["show", "main:a.txt"]), "main's\n", "nothing landed");
    let told = t.w.hosted.sent().into_iter().any(|(s, x)| s == t.h && x.contains("clashes with main"));
    assert!(told, "its session is told of the clash: {:?}", t.w.hosted.sent());
    // Settled: main's a.txt kept, its work beside it. It waits for you again, saying it changed.
    std::fs::write(Path::new(&t.copy).join("a.txt"), "main's\n").unwrap();
    t.done("b.txt", "its work\n");
    t.waits(crate::desk::hub::landing::try_first::CHANGED);
    assert!(t.it()["finish"]["approved"].is_null(), "your yes was for what you saw: {}", t.it());
    t.looks_right();
    t.landed_done("b.txt", "its work\n");
    assert_eq!(t.it()["changed_since_looked"], Value::Null, "{}", t.it());
}

#[test]
fn a_step_after_that_fails_after_looks_right_stops_as_today() {
    let t = begin_with("way", "[Deploy] false");
    t.waits("");
    t.looks_right();
    let it = t.it();
    assert_eq!(git(&t.dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{})", t.id), "on main");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("after_failed")), "stopped on its step after: {it}");
    assert!(it["finish"]["question"].as_str().unwrap_or("").contains("It landed, but after landing"), "{it}");
}

#[test]
fn a_desk_whose_own_way_checks_first_waits_the_same() {
    let t = begin_with("own", "[Deploy] echo a >> {after}");
    t.waits("");
    assert_eq!(t.it()["landing"]["check_first"], true, "{}", t.it());
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
}

#[test]
fn the_leads_looks_right_on_your_word_lands_it_and_without_it_is_refused() {
    let t = begin();
    t.waits("");
    let l = t.lead();
    // Its own idea: landing on main is yours to say.
    ends(&t.w, &l, &format!("LOOKS RIGHT: #{} | why: its check passed", t.id));
    t.ticks();
    t.waits("");
    let told = sent_to(&t.w, &l);
    assert!(told.iter().any(|x| x.contains(&format!("#{} not landed: it's waiting for the user to try it", t.id))), "{told:?}");
    // On your word: landed as your Looks right lands it.
    super::desk_unstick::you_write(&t.w, &t.project, &l, &format!("#{} looks right, land it", t.id));
    ends(&t.w, &l, &format!("LOOKS RIGHT: #{} | why: the user said so", t.id));
    t.ticks();
    t.landed_done("a.txt", "its work\n");
}

#[test]
fn a_check_that_fails_after_looks_right_sends_it_back_without_your_yes() {
    let t = begin();
    t.waits("");
    let before = sent_to(&t.w, &t.h).len();
    // Main moves on to a tree its check fails on.
    main_moves(&t.dir, "broken", "x\n");
    t.looks_right();
    // Stopped on its failed check, as any item's is, with the lead to settle it: not waiting to try, not on main.
    let it = t.it();
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("check_failed")), "{it}");
    assert_ne!(it["finish"]["approved"], true, "your yes was for what passed: {it}");
    assert_ne!(it["changed_since_looked"], true, "not a clash: {it}");
    assert!(!git(&t.dir, &["log", "--format=%s", "main"]).contains(&format!("(#{})", t.id)), "not on main");
    assert_eq!(Tried::read(&t.after), "", "no step after landing ran");
    assert!(it["finish"]["question"].as_str().unwrap_or("").contains("Its check failed"), "{it}");
    // Sent back to its session: no yes of yours carried over.
    t.w.hub().desk_item_act(&t.id, "send_back", "Make it pass").unwrap();
    t.w.settle();
    let it = t.it();
    assert_eq!(it["state"], "working", "{it}");
    assert_ne!(it["finish"]["approved"], true, "{it}");
    assert!(sent_to(&t.w, &t.h)[before..].iter().any(|x| x.contains("Make it pass")), "its session has your words");
}

/// Item "Footer moves" made by the lead and routed to a second session, queued after `t`'s item: (its id, its session).
fn queued_after(t: &Tried) -> (String, String) {
    let two = second(&t.w, "cue-two");
    let l = t.lead();
    t.w.advance(1000);
    ends(&t.w, &l, "ITEM: bug | Footer moves | done when: it stays put");
    let b = item(&t.w, &t.project, "Footer moves")["id"].as_str().unwrap().to_string();
    t.w.advance(1000);
    ends(&t.w, &l, &format!("ROUTE: #{b} -> cue-two | after: #{} | why: same file", t.id));
    let it = item(&t.w, &t.project, "Footer moves");
    assert_eq!((it["state"].as_str(), it["after"].as_str()), (Some("queued"), Some(t.id.as_str())), "{it}");
    (b, two)
}

/// Item `b` started in a copy of its own, its session `two` given it.
fn started(t: &Tried, b: &str, two: &str) {
    let it = item(&t.w, &t.project, "Footer moves");
    assert_eq!(it["state"], "working", "{it}");
    let path = it["tree"]["path"].as_str().unwrap_or_else(|| panic!("a copy: {it}"));
    assert!(sent_to(&t.w, two).iter().any(|x| x.contains(&format!("Desk item #{b}")) && x.contains(path)), "briefed with its copy");
}

#[test]
fn an_item_queued_after_one_waiting_to_try_starts_once_it_lands() {
    let t = begin();
    t.waits("");
    let (b, two) = queued_after(&t);
    t.ticks();
    t.waits("");
    assert_eq!(item(&t.w, &t.project, "Footer moves")["state"], "queued", "waits while it isn't landed");
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
    t.ticks();
    started(&t, &b, &two);
}

#[test]
fn a_dropped_item_waiting_to_try_frees_its_copy_and_the_one_after_it_starts() {
    let t = begin();
    t.waits("");
    let (b, two) = queued_after(&t);
    t.w.hub().desk_item_act(&t.id, "drop", "").unwrap();
    t.ticks();
    let held = t.w.hub().read(|st| st.desk.item(&t.id).and_then(|i| i.tree.clone()));
    assert!(held.is_none(), "its copy let go: {held:?}");
    // Its work kept as any dropped item's is, the copy no longer counted as one in use.
    assert!(t.w.hub().read(|st| st.desk.kept.iter().any(|k| k.id == t.id)), "its work kept");
    assert_eq!(git(&t.dir, &["rev-parse", "main"]), t.main, "nothing landed");
    let repo = item(&t.w, &t.project, "Footer moves")["tree"]["repo"].as_str().unwrap_or("").to_string();
    assert_eq!(t.w.hub().read(|st| crate::desk::hub::landing::try_first::trying(st, &repo)), 0);
    started(&t, &b, &two);
}

#[test]
fn waiting_to_try_survives_a_restart_and_looks_right_then_lands_it() {
    let mut t = begin();
    t.waits("");
    t.w.relaunch();
    t.waits("");
    t.ticks();
    t.waits("");
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
}

#[test]
fn on_a_desk_landing_by_pull_request_it_waits_first_and_opens_its_pull_request_after_looks_right() {
    let w = World::new();
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let mut l = lands(&checked, &after, "own", "[Deploy] echo a >> {after}");
    l["how"] = json!("pr");
    let (dir, project, id, _, r) = super::desk_pr::done(&w, l, true, "");
    let (bare, fake) = r.unwrap();
    let main = git(&dir, &["rev-parse", "main"]);
    turns(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("try")), "waits to try first: {it}");
    let args = || std::fs::read_to_string(fake.join("args")).unwrap_or_default();
    assert!(!args().contains("pr create"), "no pull request yet: {}", args());
    let r = w.hub().desk_looks_right(&id).unwrap();
    assert_eq!(r["landing"], true, "{r}");
    turns(&w);
    let f = super::desk_pr::fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["pr"].as_str()), (Some("review"), Some("https://example.test/o/r/pull/7")), "{f}");
    assert!(args().contains(&format!("pr create --head desk/{id} --base main")), "{}", args());
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "main isn't touched");
    assert_eq!(git(&bare, &["rev-parse", "main"]), main, "origin's main isn't pushed");
}

/// #1504 (finding L1 of #1499): the Desk's own way set to check before it lands, Settings shows it so, and picking Once
/// it's finished there saves, as the window sends it (ui/lands.js landsSaveSet: the Desk's view's `set`, the ways
/// from `ways` with the own way's pick, what changed). The window read the ways from the view's `ways`, which wasn't
/// there: it showed Once it's finished whatever was saved, so picking it was no change and saved nothing.
#[test]
fn once_its_finished_picked_in_settings_on_a_desk_that_checks_before_it_lands_is_saved() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |w, h, _| set(w, h, json!({ "way_check_first": true })), |_, _, _| {});
    let view = desk(&w, &project)["lands"].clone();
    assert_eq!((view["ways"][0]["base"].as_bool(), view["ways"][0]["check_first"].as_bool()), (Some(true), Some(true)), "Settings shows Before it lands: {view}");
    assert_eq!(view["way_default"].as_str(), view["set"]["way_default"].as_str(), "and its default way");
    // Once it's finished, as the window saves it.
    let mut sent = view["set"].clone();
    sent["ways"] = json!([{ "name": view["ways"][0]["name"], "base": true, "check_first": false }]);
    sent["way_name"] = view["ways"][0]["name"].clone();
    sent["way_default"] = json!("");
    sent["chosen"] = json!(["ways"]);
    w.hub().desk_lands_set(&project, &sent).unwrap();
    let now = desk(&w, &project)["lands"].clone();
    assert_eq!((now["set"]["check_first"].as_str(), now["ways"][0]["check_first"].as_bool()), (Some("finished"), Some(false)), "saved: {now}");
    // Kept after a restart: it's what's saved.
    crate::config::refresh();
    assert_eq!(desk(&w, &project)["lands"]["set"]["check_first"].as_str(), Some("finished"));
}

#[test]
fn a_pull_request_that_fails_to_open_after_looks_right_keeps_your_yes_on_run_again() {
    let w = World::new();
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let mut l = lands(&checked, &after, "own", "[Deploy] echo a >> {after}");
    l["how"] = json!("pr");
    let (_, project, id, _, r) = super::desk_pr::done(&w, l, true, "");
    let (_, fake) = r.unwrap();
    turns(&w);
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"].as_str(), Some("try"));
    // GitHub refuses the pull request once you've said Looks right.
    std::fs::write(fake.join("fail"), "could not create pull request").unwrap();
    w.hub().desk_looks_right(&id).unwrap();
    turns(&w);
    let f = super::desk_pr::fin(&w, &project);
    assert_eq!(f["step"].as_str(), Some("pr_failed"), "{f}");
    // Fixed on GitHub's side, Run again: it opens the pull request at once, not waiting for your yes again.
    std::fs::remove_file(fake.join("fail")).unwrap();
    w.hub().desk_item_act(&id, "rerun", "").unwrap();
    turns(&w);
    let f = super::desk_pr::fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["pr"].as_str()), (Some("review"), Some("https://example.test/o/r/pull/7")), "your yes was kept: {f}");
}
