//! One item's whole story, finish to closed, for each supported combination of a Desk's settings (#1332, step 4 of
//! docs/reviews/desk-settings-review.md): its holder's DONE, the check, the landing, the steps after landing, Looks
//! right, closed. Each row of `ROWS` is one test, named after it. On an ordinary project nothing of Cue's own install
//! shows or starts.
//!
//! Columns: whose source it is (an ordinary project, or Cue's own), where it works (its own copy: the only choice any
//! Desk uses), how it lands (one commit per item: likewise), the line it lands on (main, or the Desk's branch for
//! finished work), its check (none, or a step of its own) and its steps after landing (none, each as it lands, a
//! batch, or, on Cue's own source only, the app's build, install and restart) and when it's sent to GitHub (ask
//! first, with no remote, as most rows; right away; or once its steps pass, #1457, against a bare remote here).
//!
//! The rule from here on (docs/dev/desk-settings.md): a new setting isn't done until it has a column here, and a
//! choice of it a row.

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_finish::{as_this_cue, Fake};
use super::desk_lands::set;
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    /// A repository that isn't Cue.
    Other,
    /// Cue's own source (its tauri.conf.json).
    Cue,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum After {
    Nothing,
    /// Its own step, run as each item lands.
    Each,
    /// Its own step, run once for all waiting, its Desk's wait after the first (#1264, #1326, #1550).
    Batch,
    /// The app's build, install and restart (Cue's own source only), by its installer.
    App,
    /// Its own step and then the app's build, install and restart (Cue's own source only), together in a batch: the
    /// same runner as `Batch` on any Desk (#1337).
    BatchApp,
}

#[derive(Clone, Copy, Debug)]
struct Row {
    source: Source,
    /// The branch finished work goes on; "" for main.
    onto: &'static str,
    /// A check step of its own, or none.
    check: bool,
    after: After,
    /// Its holder committed its work itself, in its copy, as sessions often do; else left it uncommitted.
    commits: bool,
    /// When it's sent to GitHub: "ask" (the usual; these rows have no remote, so nothing is sent), "after" (right
    /// away) or "passed" (once its steps after landing pass, #1457), the last two against a bare `origin`.
    push: &'static str,
    /// When you check (#1483): before it lands (true; its Desk's own way says so), or once it's finished.
    first: bool,
}

/// The Desk's branch for finished work, in the rows that have one.
const BRANCH: &str = "web";

/// The story for one row.
fn story(row: Row) {
    let w = World::new();
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let (dir, project, id, h) = set_up(&w, row, lands_of(row, &checked, &after));
    let main = git(&dir, &["rev-parse", "main"]);
    let line = if row.onto.is_empty() { "main" } else { row.onto };
    let bare = (row.push != "ask").then(|| origin(&dir));

    // What Settings and the settings card say runs after landing is what runs below (#1340).
    words_match(&w, &project, &dir, row);

    // Its holder's work, in its own copy, and its DONE.
    let copy = done_in_copy(&w, row, &dir, &project, &id, &h);
    answer_says(&item(&w, &project, "Header jumps"), row);
    if row.first {
        waits_then_yes(&w, row, &dir, &project, &id, line, &after);
    }

    // Checked, and landed as one commit on its line, never on main when that's another branch.
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    assert_eq!(read(&checked), if row.check { "c\n" } else { "" }, "{row:?}: its check ran once, or not at all");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", line]).trim(), format!("Header jumps (#{id})"), "{row:?}: landed on {line}");
    assert_eq!(git(&dir, &["show", &format!("{line}:a.txt")]), "its work\n", "{row:?}");
    if !row.onto.is_empty() {
        assert_eq!(git(&dir, &["rev-parse", "main"]), main, "{row:?}: main untouched");
    }

    // Its steps after landing, then to check.
    after_landing(&w, &fake, &project, row, &after);

    // Sent to GitHub as set: its own line only, never main from another branch (#1457).
    if let Some(bare) = &bare {
        assert_eq!(git(bare, &["rev-parse", line]), git(&dir, &["rev-parse", line]), "{row:?}: {line} sent");
        if !row.onto.is_empty() {
            assert_eq!(git(bare, &["rev-parse", "main"]), main, "{row:?}: main never sent from another branch");
        }
    }

    // Nothing of Cue's own install, on another project's Desk.
    if row.source == Source::Other {
        nothing_of_cues_own(&w, &project, &fake, row);
    }

    // Looks right closes it; checked before it landed, it closed by itself once its steps after passed.
    if !row.first {
        w.hub().desk_looks_right(&id).unwrap_or_else(|e| panic!("{row:?}: Looks right refused: {e}"));
        w.settle();
    }
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "done", "{row:?}: {it}");
    assert!(!Path::new(&copy).exists(), "{row:?}: its copy is gone");
    if !row.onto.is_empty() {
        assert_eq!(git(&dir, &["rev-parse", "main"]), main, "{row:?}: main untouched to the end");
    }
}

/// A row that checks before it lands (#1483): checked, it waits on its copy for your Looks right, its line and its
/// steps after landing untouched and its copy not counted against items at once; your Looks right then lands it.
fn waits_then_yes(w: &World, row: Row, dir: &Path, project: &str, id: &str, line: &str, after: &str) {
    let it = item(w, project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("try")), "{row:?}: waits for you to try it: {it}");
    assert!(it["tree"]["path"].is_string(), "{row:?}: its copy is kept: {it}");
    assert_ne!(git(dir, &["log", "-1", "--format=%s", line]).trim(), format!("Header jumps (#{id})"), "{row:?}: not on {line} yet");
    assert_eq!(std::fs::read_to_string(after).unwrap_or_default(), "", "{row:?}: nothing ran after landing yet");
    w.hub().desk_looks_right(id).unwrap_or_else(|e| panic!("{row:?}: Looks right refused: {e}"));
    for _ in 0..3 {
        w.advance(2000);
        tick(w);
    }
    w.settle();
}

/// A bare repository as `dir`'s origin, main pushed to it as it is now: where a pushing row sends its work.
fn origin(dir: &Path) -> std::path::PathBuf {
    let bare = dir.parent().unwrap().join(format!("{}-origin.git", dir.file_name().unwrap().to_string_lossy()));
    git(dir.parent().unwrap(), &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "-q", "origin", "main"]);
    bare
}

/// The row's settings as saved: its line, its check writing to `checked`, its steps after landing writing to `after`.
fn lands_of(row: Row, checked: &str, after: &str) -> Value {
    let mut lands = json!({ "where": "copy", "how": "squash", "onto": row.onto });
    lands["check"] = if row.check { json!("command") } else { json!("none") };
    lands["push"] = json!(row.push);
    if row.first {
        lands["way_check_first"] = json!(true);
    }
    if row.check {
        lands["check_steps"] = json!([format!("[Check] echo c >> {checked}")]);
    }
    match row.after {
        After::Nothing => lands["after"] = json!("nothing"),
        After::Each | After::Batch => {
            lands["after"] = json!("command");
            lands["after_steps"] = json!([format!("[Install] echo a >> {after}")]);
            lands["after_when"] = json!(if row.after == After::Batch { "queue" } else { "each" });
        }
        After::App => {
            lands["after"] = json!("command");
            lands["after_steps"] = json!(["[Build] app:build", "[Install] app:install", "[Restart] app:restart"]);
        }
        After::BatchApp => {
            lands["after"] = json!("command");
            lands["after_steps"] = json!([format!("[Docs] echo a >> {after}"), "[Build] app:build", "[Install] app:install", "[Restart] app:restart"]);
            lands["after_when"] = json!("queue");
        }
    }
    lands
}

/// A Desk with settings `lands` and one item routed: (its repository, project, item id, holder).
fn set_up(w: &World, row: Row, lands: Value) -> (std::path::PathBuf, String, String, String) {
    let (dir, project, id, h) = routed_with(
        w,
        |w, h, dir| {
            if !row.onto.is_empty() {
                git(dir, &["branch", row.onto]);
            }
            if row.source == Source::Cue {
                as_this_cue(dir);
                // Saved as the Desk's settings save on Cue's own source: the app's own steps are allowed there only.
                let project = w.snapshot().session(h)["project"].as_str().unwrap().to_string();
                crate::desk::lands::save(&project, crate::desk::lands::Place::Cue, &lands).unwrap();
            } else {
                set(w, h, lands.clone());
            }
        },
        |_, _, _| {},
    );
    assert_eq!(crate::desk::hub::lead::checks::builds_this_cue(&dir.to_string_lossy()), row.source == Source::Cue, "{row:?}");
    (dir, project, id, h)
}

/// Its holder's work written in its own copy (committed there when the row says so), and its DONE: the copy's path.
fn done_in_copy(w: &World, row: Row, dir: &Path, project: &str, id: &str, h: &str) -> String {
    let it = item(w, project, "Header jumps");
    let copy = it["tree"]["path"].as_str().unwrap_or_else(|| panic!("{row:?}: no copy of its own: {it}")).to_string();
    std::fs::write(Path::new(&copy).join("a.txt"), "its work\n").unwrap();
    let mut own = String::new();
    if row.commits {
        let copy = Path::new(&copy);
        git(copy, &["add", "-f", "a.txt"]);
        git(copy, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "-m", "wip"]);
        own = git(copy, &["rev-parse", "HEAD"]).trim().to_string();
    }
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(w);
    }
    if row.commits {
        // Its own branch, as its holder's worktree leaves it: holding its commit, which main never gets as such.
        git(dir, &["branch", "-f", &format!("desk/{id}"), &own]);
    }
    copy
}

/// Its steps after landing (writing to `after`), and the item to check. On another branch none run, of either kind:
/// main isn't touched, so nothing runs after landing and nothing is installed (#1190, desk/hub/landing/named_copy.rs);
/// it goes straight to check.
fn after_landing(w: &World, fake: &Fake, project: &str, row: Row, after: &str) {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let it = item(w, project, "Header jumps");
    let after_runs = if row.onto.is_empty() { row.after } else { After::Nothing };
    if !row.onto.is_empty() {
        w.advance(31 * 60_000);
        tick(w);
        w.settle();
        assert_eq!(read(after), "", "{row:?}: no step after landing on another branch");
        assert!(fake.started().is_empty(), "{row:?}: no install of the app from another branch");
    }
    match after_runs {
        After::Nothing => {}
        After::Each => assert_eq!(read(after), "a\n", "{row:?}: its step ran as it landed: {it}"),
        After::Batch => {
            let f = &it["finish"];
            assert_eq!((it["state"].as_str(), f["step"].as_str(), f["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "{row:?}: waits in the batch: {it}");
            assert_eq!(read(after), "", "{row:?}: nothing ran as it landed");
            w.advance(31 * 60_000);
            tick(w);
            w.settle();
            w.advance(1000);
            assert_eq!(read(after), "a\n", "{row:?}: the batch ran once, by itself");
        }
        After::App => {
            assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "{row:?}: waits for the app's install: {it}");
            let commit = it["finish"]["commit"].as_str().unwrap_or("").to_string();
            w.advance(31 * 60_000);
            tick(w);
            assert_eq!(fake.started().len(), 1, "{row:?}: the app's install started by itself: {}", item(w, project, "Header jumps"));
            fake.runs(&commit);
            tick(w);
        }
        After::BatchApp => batch_then_app(w, fake, project, row, after, &it),
    }
    let it = item(w, project, "Header jumps");
    // Checked before it landed (#1483): there's no second check, it's done.
    assert_eq!(it["state"], if row.first { "done" } else { "to_check" }, "{row:?}: {it}");
    if !row.onto.is_empty() {
        assert_eq!(it["committed_on"], row.onto, "{row:?}: {it}");
    }
    tick(w);
    w.settle();
    if matches!(after_runs, After::Each | After::Batch | After::BatchApp) {
        assert_eq!(read(after), "a\n", "{row:?}: its steps ran once, never again");
    }
}

/// Item `it` on Cue's own Desk, its own step and the app's in a batch (#1337): it waits in its Desk's batch, as on any
/// Desk, nothing run or installed till it's due; then its own step runs and the app's install follows in that batch.
fn batch_then_app(w: &World, fake: &Fake, project: &str, row: Row, after: &str, it: &Value) {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let f = &it["finish"];
    assert_eq!((it["state"].as_str(), f["step"].as_str(), f["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "{row:?}: waits in the batch: {it}");
    let commit = f["commit"].as_str().unwrap_or("").to_string();
    assert!(w.snapshot().0["desk"]["steps_due"][project].as_u64().unwrap_or(0) > 0, "{row:?}: one timer says when");
    assert!(fake.started().is_empty() && read(after).is_empty(), "{row:?}: nothing ran as it landed");
    w.advance(31 * 60_000);
    tick(w);
    w.settle();
    w.advance(1000);
    tick(w);
    assert_eq!(read(after), "a\n", "{row:?}: its own step ran in the batch");
    assert_eq!(fake.started().len(), 1, "{row:?}: then the app's install, in the same batch: {}", item(w, project, "Header jumps"));
    fake.runs(&commit);
    tick(w);
}

/// Settings' "When an item is done" answer and the settings card's (what the lead is shown too) promise steps after
/// landing, or Cue's install, only where they run: on main. On another branch they say nothing runs after it.
fn words_match(w: &World, project: &str, dir: &Path, row: Row) {
    // Whether the folder is Cue's own source, as Settings reads it: looked up again since as_this_cue made it so.
    let folder = dir.to_string_lossy();
    // Looked up again since as_this_cue made it so, as the app's 3-second tick does, and the window's view redone.
    crate::logs::repos::refresh();
    assert_eq!(crate::logs::repos::known_now(&folder).cue, row.source == Source::Cue, "{row:?}");
    w.advance(3000);
    tick(w);
    w.settle();
    let d = desk(w, project);
    let of = |list: &Value, key: &str, field: &str| -> String {
        list.as_array().and_then(|a| a.iter().find(|r| r["key"] == key)).map(|r| r[field].as_str().unwrap_or("").to_string()).unwrap_or_else(|| panic!("{row:?}: no {key} row: {list}"))
    };
    let done = of(&d["lands"]["qa"], "done", "a");
    let card = of(&d["card"]["rows"], "done", "v");
    let says_steps = done.contains("Then Cue") || done.contains("Together, in a batch");
    let says_install = done.contains("installs Cue") || card.contains("Cue is installed");
    let runs = if row.onto.is_empty() { row.after } else { After::Nothing };
    assert_eq!(says_steps, runs != After::Nothing, "{row:?}: Settings says steps after landing run: {done}");
    assert_eq!(says_install, matches!(runs, After::App | After::BatchApp), "{row:?}: Settings or the card says Cue is installed: {done} / {card}");
    match runs {
        After::Each => assert!(done.contains("Then Cue runs Install."), "{row:?}: {done}"),
        After::Batch => assert!(done.contains("Together, in a batch: 5 minutes after the first item lands"), "{row:?}: {done}"),
        After::App => assert!(done.contains("builds and installs Cue") && card.contains("then Cue is installed"), "{row:?}: {done} / {card}"),
        After::BatchApp => assert!(done.contains("Together, in a batch") && done.contains("installs Cue"), "{row:?}: {done}"),
        After::Nothing => {}
    }
    let skipped = !row.onto.is_empty() && row.after != After::Nothing;
    assert_eq!(done.contains(&format!("Nothing runs after it on {}", row.onto)), skipped, "{row:?}: says its steps don't run there: {done}");
    if !row.onto.is_empty() {
        assert!(!card.contains("then"), "{row:?}: the card promises something after landing: {card}");
    }
}

/// On an ordinary project's Desk: no app install started, due or shown, and none of the app's own steps on its
/// screen or in what it runs.
fn nothing_of_cues_own(w: &World, project: &str, fake: &Fake, row: Row) {
    assert!(fake.started().is_empty(), "{row:?}: the app's install never started: {:?}", fake.started());
    let snap = w.snapshot().0;
    assert_eq!(snap["desk"]["install_at"].as_u64().unwrap_or(0), 0, "{row:?}: no app install due");
    assert!(snap["desk"]["install_due"].as_object().is_none_or(|m| m.is_empty()), "{row:?}: {}", snap["desk"]["install_due"]);
    let d = desk(w, project);
    let shown: Value = d["lands"].clone();
    assert!(!shown.to_string().contains("app:"), "{row:?}: the app's own steps on its screen: {shown}");
    let plan = w.hub().desk_lands_plan(project).unwrap_or_default();
    assert!(!plan.to_string().contains("app:"), "{row:?}: the app's own steps in what it runs: {plan}");
}

/// Its answer, worked out once at its DONE (#1333): how row `row` lands, saved on the item and said on its page.
fn answer_says(it: &Value, row: Row) {
    let a = &it["landing"];
    assert!(a.is_object(), "{row:?}: no answer saved at its DONE: {it}");
    assert_eq!(a["app"].as_bool().unwrap_or(false), row.source == Source::Cue, "{row:?}: whose source: {a}");
    assert_eq!((a["where"].as_str(), a["how"].as_str()), (Some("copy"), Some("squash")), "{row:?}: {a}");
    assert_eq!(a["onto"].as_str().unwrap_or(""), row.onto, "{row:?}: its line: {a}");
    assert_eq!(a["check"] == "steps", row.check, "{row:?}: its check: {a}");
    assert_eq!(a["check_first"].as_bool().unwrap_or(false), row.first, "{row:?}: when you check: {a}");
    let after: Vec<&str> = a["after_steps"].as_array().map(|s| s.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let want: &[&str] = match row.after {
        After::Nothing => &[],
        After::Each | After::Batch => &["[Install] echo"],
        After::App => &["[Build] app:build", "[Install] app:install", "[Restart] app:restart"],
        After::BatchApp => &["[Docs] echo", "[Build] app:build", "[Install] app:install", "[Restart] app:restart"],
    };
    assert_eq!(after.len(), want.len(), "{row:?}: its steps after landing: {a}");
    assert!(after.iter().zip(want).all(|(s, w)| s.starts_with(w)), "{row:?}: its steps after landing: {a}");
    assert_eq!(a["after_when"] == "queue", matches!(row.after, After::Batch | After::BatchApp), "{row:?}: {a}");
    let words = a["words"].as_str().unwrap_or("");
    assert!(words.starts_with(if row.check { "Checked with " } else { "Not checked" }), "{row:?}: its page says: {words}");
    if !row.onto.is_empty() {
        assert!(words.contains(&format!("{} branch", row.onto)), "{row:?}: its page names its line: {words}");
    }
}

/// Row `row`'s Desk set up and its item said DONE, a few ticks of its landing in: the World, its installer, its
/// project and the file its own steps after landing write to.
fn begun(row: Row) -> (World, Arc<Fake>, String, String) {
    let w = World::new();
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let (dir, project, id, h) = set_up(&w, row, lands_of(row, &checked, &after));
    done_in_copy(&w, row, &dir, &project, &id, &h);
    (w, fake, project, after)
}

/// A change to the Desk's settings while an item lands is for items that finish afterwards (#1333): one waiting in its
/// batch runs the steps its answer at DONE has, in the batch, and its page still says so.
#[test]
fn steps_changed_while_it_waits_in_its_batch_leave_it_as_it_was() {
    let row = Row { source: Source::Other, onto: "", check: false, after: After::Batch, commits: false, push: "ask", first: false };
    let (w, _, project, after) = begun(row);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("queued"), Some(true)), "waits in the batch: {it}");
    let changed = json!({ "where": "copy", "how": "squash", "check": "none", "after": "command", "after_steps": [format!("[Install] echo b >> {after}")], "after_when": "each" });
    crate::desk::lands::save(&project, crate::desk::lands::Place::Repo, &changed).unwrap();
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    answer_says(&it, row);
    assert!(it["landing"]["words"].as_str().unwrap_or("").contains("in a batch"), "its page says it as it was: {}", it["landing"]);
    w.advance(31 * 60_000);
    tick(&w);
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(&after).unwrap_or_default(), "a\n", "its batch ran the steps it had at its DONE");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
}

/// The app's own install, its after landing changed to nothing while the item waits for it: it's still installed, and
/// its answer still says so: the batch runner reads no setting once an item waits in it (#1337, step 3 of
/// docs/reviews/desk-settings-review.md).
#[test]
fn the_apps_install_changed_off_while_it_waits_still_installs_it() {
    let row = Row { source: Source::Cue, onto: "", check: false, after: After::App, commits: false, push: "ask", first: false };
    let (w, fake, project, _) = begun(row);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "waits for the app's install: {it}");
    let commit = it["finish"]["commit"].as_str().unwrap_or("").to_string();
    crate::desk::lands::save(&project, crate::desk::lands::Place::Cue, &json!({ "where": "copy", "how": "squash", "check": "none", "after": "nothing" })).unwrap();
    answer_says(&item(&w, &project, "Header jumps"), row);
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(fake.started().len(), 1, "the app's install started all the same: {}", item(&w, &project, "Header jumps"));
    fake.runs(&commit);
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
}

/// One Install now on Cue's own Desk (#1337): the Desk's group, as the lead's INSTALL: main, runs its batch now, its
/// own step and then the app's build, install and restart, without waiting for the half hour.
#[test]
fn install_now_on_cues_own_batch_runs_its_steps_then_the_apps() {
    let row = Row { source: Source::Cue, onto: "", check: false, after: After::BatchApp, commits: false, push: "ask", first: false };
    let (w, fake, project, after) = begun(row);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("queued"), Some(true)), "waits in the batch: {it}");
    let commit = it["finish"]["commit"].as_str().unwrap_or("").to_string();
    let said = w.hub().desk_lead_install(&project);
    assert!(said.is_ok(), "Install now started it: {said:?}");
    w.settle();
    w.advance(1000);
    tick(&w);
    assert_eq!(std::fs::read_to_string(&after).unwrap_or_default(), "a\n", "its own step ran now");
    assert_eq!(fake.started().len(), 1, "then the app's install, now: {}", item(&w, &project, "Header jumps"));
    fake.runs(&commit);
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
}

/// A saved choice that can't run where the Desk is (#1336, step 7 of docs/reviews/desk-settings-review.md): Cue's own
/// build, install and restart saved after landing on an ordinary project (as an old build or a hand-edited settings
/// file could leave it; Settings refuses it). Settings and the lead say in one line what was saved, what runs instead
/// and why, and the item lands as the rest of the setting says: nothing after it, nothing of Cue's own.
#[test]
fn other_main_cues_install_saved_says_it_cant_run_and_lands_without_it() {
    let row = Row { source: Source::Other, onto: "", check: false, after: After::Nothing, commits: false, push: "ask", first: false };
    let w = World::new();
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let (dir, project, id, h) = set_up(&w, row, lands_of(row, &checked, &after));
    crate::config::update("project.lands", |c| {
        let mut map = c.pointer("/project/lands").cloned()?;
        map[&project]["after"] = json!("command");
        map[&project]["after_steps"] = json!(["[Build] app:build", "[Install] app:install", "[Restart] app:restart"]);
        Some(map)
    })
    .unwrap();
    w.advance(3000);
    tick(&w);
    w.settle();

    // Settings: one line, what was saved, what runs instead, and why.
    let kept = desk(&w, &project)["lands"]["kept"].clone();
    let lines: Vec<&str> = kept.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert_eq!(lines.len(), 1, "one line for what can't run: {kept}");
    assert!(lines[0].contains("You saved Cue's build, install and restart after landing") && lines[0].contains("this folder isn't Cue's own source"), "{}", lines[0]);
    // The lead reads the same line.
    let lead = w.hub().desk_lands_line(&project);
    assert!(lead.contains(&format!("Not as saved: {}", lines[0])), "the lead is told: {lead}");

    // It lands as the rest says: nothing after it, and nothing of Cue's own.
    let copy = done_in_copy(&w, row, &dir, &project, &id, &h);
    answer_says(&item(&w, &project, "Header jumps"), row);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"), "landed on main");
    after_landing(&w, &fake, &project, row, &after);
    nothing_of_cues_own(&w, &project, &fake, row);
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "done");
    assert!(!Path::new(&copy).exists(), "its copy is gone");
}

/// One test per row, named after it.
macro_rules! rows {
    ($($name:ident: $source:ident, $onto:expr, $check:expr, $after:ident, $commits:expr, $push:expr $(, $first:expr)?;)*) => {
        $(
            #[test]
            fn $name() {
                story(Row { source: Source::$source, onto: $onto, check: $check, after: After::$after, commits: $commits, push: $push, first: false $(|| $first)? });
            }
        )*
    };
}

// name:                          source  line    check  after    holder commits  push
rows! {
    other_main_nothing:               Other, "",     false, Nothing, false, "ask";
    other_main_check_nothing:         Other, "",     true,  Nothing, false, "ask";
    other_main_each:                  Other, "",     false, Each,    false, "ask";
    other_main_check_each:            Other, "",     true,  Each,    false, "ask";
    other_main_batch:                 Other, "",     false, Batch,   false, "ask";
    other_main_check_batch:           Other, "",     true,  Batch,   false, "ask";
    other_main_committed_each:        Other, "",     false, Each,    true, "ask";
    other_branch_nothing:             Other, BRANCH, false, Nothing, false, "ask";
    other_branch_check_nothing:       Other, BRANCH, true,  Nothing, false, "ask";
    other_branch_each:                Other, BRANCH, false, Each,    false, "ask";
    other_branch_batch:               Other, BRANCH, false, Batch,   false, "ask";
    other_branch_committed_nothing:   Other, BRANCH, false, Nothing, true, "ask";
    other_branch_committed_batch:     Other, BRANCH, true,  Batch,   true, "ask";
    cue_main_nothing:                 Cue,   "",     false, Nothing, false, "ask";
    cue_main_check_nothing:           Cue,   "",     true,  Nothing, false, "ask";
    cue_main_each:                    Cue,   "",     false, Each,    false, "ask";
    cue_main_batch:                   Cue,   "",     false, Batch,   false, "ask";
    cue_main_app:                     Cue,   "",     false, App,     false, "ask";
    cue_main_batch_app:               Cue,   "",     false, BatchApp, false, "ask";
    cue_main_check_app:               Cue,   "",     true,  App,     false, "ask";
    cue_main_committed_app:           Cue,   "",     false, App,     true, "ask";
    cue_branch_nothing:               Cue,   BRANCH, false, Nothing, false, "ask";
    cue_branch_each:                  Cue,   BRANCH, false, Each,    false, "ask";
    cue_branch_app:                   Cue,   BRANCH, false, App,     false, "ask";
    cue_branch_committed_nothing:     Cue,   BRANCH, true,  Nothing, true, "ask";
    other_main_each_pushed_right_away: Other, "",     false, Each,    false, "after";
    other_main_each_pushed_once_passed: Other, "",    false, Each,    false, "passed";
    other_main_batch_pushed_once_passed: Other, "",   false, Batch,   false, "passed";
    other_branch_nothing_pushed:      Other, BRANCH, false, Nothing, false, "after";
    other_branch_each_pushed_once_passed: Other, BRANCH, false, Each, false, "passed";
    cue_main_each_pushed_once_passed: Cue,   "",     false, Each,    false, "passed";
    cue_branch_nothing_pushed:        Cue,   BRANCH, false, Nothing, false, "after";
}

// When you check: before it lands (#1483), on the Desk's own way. The last column says so.
rows! {
    other_main_check_each_tried_first:    Other, "",     true,  Each,    false, "ask", true;
    other_main_check_nothing_tried_first: Other, "",     true,  Nothing, false, "ask", true;
    other_branch_check_nothing_tried_first: Other, BRANCH, true, Nothing, false, "ask", true;
    other_main_each_pushed_once_passed_tried_first: Other, "", true, Each, false, "passed", true;
    cue_main_check_app_tried_first:       Cue,   "",     true,  App,     false, "ask", true;
}
