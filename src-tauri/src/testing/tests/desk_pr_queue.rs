//! Landing through GitHub's merge queue (#1541, desk/hub/landing/pr_queue.rs). No network: `origin` is a bare repository
//! and gh the fake of desk_pr.rs, its answers written by each test.
//!
//! The rows at the foot are the combinations table's "GitHub's merge queue" column (docs/dev/desk-settings.md): whose
//! source (an ordinary project, Cue's own) and the line it goes onto (main, the Desk's branch for finished work), each
//! with a check and steps after landing saved. One item's whole story each: DONE in its copy, no check in the landing
//! line, its pull request opened and put in the queue, its copy let go, its place in the queue on its row, merged while
//! this Mac's main folder is on another branch, done at once with nothing run or installed here, Looks right, closed.

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_finish::{as_this_cue, Fake};
use super::desk_lands::set;
use super::desk_pr::{fin, remote};
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// The Desk's branch for finished work, in the rows that have one.
const BRANCH: &str = "web";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    Other,
    Cue,
}

/// One Desk landing through the merge queue, its item at work in its own copy.
struct Q {
    w: World,
    fake: Arc<Fake>,
    dir: PathBuf,
    project: String,
    id: String,
    h: String,
    bare: PathBuf,
    gh: PathBuf,
    /// What its saved check and steps after landing write when they run ("c", "a").
    ran: PathBuf,
}

impl Q {
    fn it(&self) -> Value {
        item(&self.w, &self.project, "Header jumps")
    }
    fn fin(&self) -> Value {
        fin(&self.w, &self.project)
    }
    fn ran(&self) -> String {
        std::fs::read_to_string(&self.ran).unwrap_or_default()
    }
    /// What the fake gh was asked.
    fn asked(&self) -> String {
        std::fs::read_to_string(self.gh.join("args")).unwrap_or_default()
    }
    /// The fake gh's answer to where the pull request is.
    fn place(&self, queued: Option<u64>, auto: bool) {
        let pr = json!({ "isInMergeQueue": queued.is_some(), "mergeQueueEntry": queued.map(|n| json!({ "position": n })), "autoMergeRequest": if auto { json!({ "enabledAt": "now" }) } else { Value::Null } });
        std::fs::write(self.gh.join("queue"), json!({ "data": { "resource": pr } }).to_string()).unwrap();
    }
    fn look(&self) {
        self.w.hub().desk_pr_look(&self.id);
        self.w.settle();
    }
    /// Its work written in its copy, and its DONE: the copy's folder.
    fn done(&self, text: &str) -> PathBuf {
        let copy = PathBuf::from(self.it()["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {}", self.it())));
        std::fs::write(copy.join("a.txt"), text).unwrap();
        ends(&self.w, &self.h, &format!("Fixed.\nDONE: #{}", self.id));
        for _ in 0..4 {
            self.w.advance(2000);
            tick(&self.w);
        }
        copy
    }
    /// Its pull request's branch merged into `line` on origin by the queue; the fake gh says so. The merge.
    fn merged(&self, line: &str) -> String {
        let pushed = git(&self.bare, &["rev-parse", &format!("desk/{}", self.id)]).trim().to_string();
        git(&self.bare, &["update-ref", &format!("refs/heads/{line}"), &pushed]);
        std::fs::write(self.gh.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
        pushed
    }
}

/// A Desk of `source` landing through GitHub's merge queue onto `onto` ("" for main), a check and steps after landing
/// saved with it (writing to `ran`), and one item routed.
fn begun(source: Source, onto: &'static str) -> Q {
    let w = World::new();
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let ran = w.home().join("ran");
    let r = ran.to_string_lossy().to_string();
    let mut after = vec![format!("[Deploy] echo a >> {r}")];
    if source == Source::Cue {
        after.extend(["[Build] app:build", "[Install] app:install", "[Restart] app:restart"].map(String::from));
    }
    let lands = json!({ "where": "copy", "how": "merge_queue", "onto": onto, "check": "command", "check_steps": [format!("[Check] echo c >> {r}")], "after": "command", "after_steps": after });
    let made = std::sync::Mutex::new(None);
    let (dir, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            if source == Source::Cue {
                as_this_cue(dir);
            }
            if !onto.is_empty() {
                git(dir, &["branch", onto]);
            }
            let r = remote(w, dir);
            if !onto.is_empty() {
                git(dir, &["push", "-q", "origin", onto]);
            }
            if source == Source::Cue {
                let project = w.snapshot().session(h)["project"].as_str().unwrap().to_string();
                crate::desk::lands::save(&project, crate::desk::lands::Place::Cue, &lands).unwrap();
            } else {
                set(w, h, lands.clone());
            }
            *crate::locking::lock(&made, "test remote") = Some(r);
        },
        |_, _, _| {},
    );
    let (bare, gh) = crate::locking::lock(&made, "test remote").take().unwrap();
    Q { w, fake, dir, project, id, h, bare, gh, ran }
}

/// Settings says plainly what doesn't run on this Mac with the merge queue: the steps after landing, and on an ordinary
/// Desk the check (GitHub tests it).
fn settings_say(q: &Q, source: Source) {
    // Whether the folder is Cue's own source, looked up again since as_this_cue made it so, as the app's tick does.
    crate::logs::repos::refresh();
    q.w.advance(3000);
    tick(&q.w);
    let kept = desk(&q.w, &q.project)["lands"]["kept"].clone();
    let lines: Vec<&str> = kept.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert!(lines.iter().any(|l| l.contains("nothing runs on this Mac after it")), "{source:?}: {kept}");
    assert_eq!(lines.iter().any(|l| l.contains("GitHub tests it before it merges")), source == Source::Other, "{source:?}: {kept}");
}

/// One row's story.
fn story(source: Source, onto: &'static str) {
    let q = begun(source, onto);
    let line = if onto.is_empty() { "main" } else { onto };
    settings_say(&q, source);
    let copy = q.done("its work\n");

    // Pushed, its pull request opened onto its line and put in the queue; no check in the landing line.
    let f = q.fin();
    assert_eq!((f["step"].as_str(), f["queue"].as_str(), f["pr"].as_str()), (Some("review"), Some("testing"), Some("https://example.test/o/r/pull/7")), "{source:?} {line}: {f}");
    let asked = q.asked();
    assert!(asked.contains(&format!("--base {line} ")), "{source:?}: onto {line}: {asked}");
    assert!(asked.contains("pr merge https://example.test/o/r/pull/7 --auto"), "{source:?}: joins the queue: {asked}");
    // Its page says so: nothing after it here, and on an ordinary Desk no check here.
    let words = q.it()["landing"]["words"].as_str().unwrap_or("").to_string();
    assert!(words.contains("GitHub's merge queue") && !words.contains("deploys") && !words.contains("installs"), "{source:?}: {words}");
    assert_eq!(words.starts_with("Not checked"), source == Source::Other, "{source:?}: {words}");
    let sent = f["commit"].as_str().unwrap().to_string();
    assert_eq!(git(&q.bare, &["rev-parse", &format!("desk/{}", q.id)]).trim(), sent, "{source:?}");
    assert_eq!(git(&q.bare, &["show", &format!("{sent}:a.txt")]), "its work\n", "{source:?}");
    if source == Source::Other {
        assert_eq!(q.ran(), "", "{source:?}: no check ran on this Mac");
    }

    // Its copy let go while it's on GitHub; its branch here holds what was sent.
    let it = q.it();
    assert!(it["tree"].is_null() && !copy.exists(), "{source:?}: its copy let go: {it}");
    assert_eq!(git(&q.dir, &["rev-parse", &format!("desk/{}", q.id)]).trim(), sent, "{source:?}");

    // Its row says where it is.
    q.place(None, true);
    q.look();
    assert_eq!((q.fin()["queue"].as_str(), q.fin()["wait"].as_str()), (Some("testing"), None), "{source:?}: {}", q.fin());
    q.place(Some(2), false);
    q.look();
    assert_eq!((q.fin()["queue"].as_str(), q.fin()["wait"].as_str()), (Some("queued"), Some("2nd in line")), "{source:?}: {}", q.fin());

    // Merged while this Mac's main folder is on another branch: done at once, nothing run or installed here.
    git(&q.dir, &["checkout", "-q", "-b", "elsewhere"]);
    let (main_there, line_there) = (git(&q.bare, &["rev-parse", "main"]), git(&q.bare, &["rev-parse", line]));
    let merge = q.merged(line);
    assert_eq!(git(&q.bare, &["rev-parse", &format!("{merge}^")]), line_there, "{source:?}: one commit on {line} as GitHub had it");
    if !onto.is_empty() {
        assert_eq!(git(&q.bare, &["rev-parse", "main"]), main_there, "{source:?}: onto {line}, never main");
    }
    q.look();
    let it = q.it();
    assert_eq!((it["state"].as_str(), it["finish"]["commit"].as_str()), (Some("to_check"), Some(merge.as_str())), "{source:?}: done at the merge: {it}");
    for _ in 0..3 {
        q.w.advance(31 * 60_000);
        tick(&q.w);
    }
    assert!(!q.ran().contains('a'), "{source:?}: no step after landing on this Mac: {}", q.ran());
    assert!(q.fake.started().is_empty(), "{source:?}: nothing installed: {:?}", q.fake.started());
    assert!(git(&q.dir, &["branch", "--list", &format!("desk/{}", q.id)]).trim().is_empty(), "{source:?}: its branch here went");

    q.w.hub().desk_looks_right(&q.id).unwrap_or_else(|e| panic!("{source:?}: Looks right refused: {e}"));
    q.w.settle();
    assert_eq!(q.it()["state"], "done", "{source:?}");
}

#[test]
fn taken_out_of_the_queue_it_goes_back_and_its_next_copy_starts_from_what_was_sent() {
    let q = begun(Source::Other, "");
    q.done("a\n");
    q.place(Some(1), false);
    q.look();
    assert_eq!(q.fin()["wait"], "next to merge");
    // Out of the queue, still open: its tests on top of main failed there.
    q.place(None, false);
    q.look();
    let it = q.it();
    assert_eq!(it["state"], "working", "back to its holder: {it}");
    assert!(q.w.hosted.sent().iter().any(|(s, t)| *s == q.h && t.contains(crate::desk::hub::landing::pr_queue::QUEUE_DROPPED)), "its holder is told");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("a copy again: {it}")));
    assert_eq!(std::fs::read_to_string(copy.join("a.txt")).unwrap(), "a\n", "its copy starts from what it sent");
    // Its fix goes to the same pull request, which joins the queue again.
    std::fs::write(copy.join("a.txt"), "a, fixed\n").unwrap();
    // GitHub, once it joins again: waiting for its checks.
    q.place(None, true);
    ends(&q.w, &q.h, &format!("Fixed.\nDONE: #{}", q.id));
    for _ in 0..4 {
        q.w.advance(2000);
        tick(&q.w);
    }
    let f = q.fin();
    assert_eq!((f["step"].as_str(), f["queue"].as_str()), (Some("review"), Some("testing")), "{}", q.it());
    assert_eq!(git(&q.bare, &["show", &format!("desk/{}:a.txt", q.id)]), "a, fixed\n");
    assert_eq!(q.asked().matches("pr merge").count(), 2, "joined again: {}", q.asked());
}

#[test]
fn a_pull_request_that_cant_join_says_why_and_joins_at_the_next_look() {
    let q = begun(Source::Other, "");
    std::fs::write(q.gh.join("nojoin"), "the base branch has no merge queue").unwrap();
    q.done("a\n");
    let f = q.fin();
    assert_eq!(f["queue"], "out", "{f}");
    assert!(f["wait"].as_str().unwrap().contains("the base branch has no merge queue"), "says why in gh's words: {f}");
    std::fs::remove_file(q.gh.join("nojoin")).unwrap();
    q.place(None, false);
    q.look();
    assert_eq!((q.fin()["queue"].as_str(), q.it()["state"].as_str()), (Some("testing"), Some("finishing")), "joined, not sent back: {}", q.fin());
}

/// One test per row of the column, named after it.
macro_rules! rows {
    ($($name:ident: $source:ident, $onto:expr;)*) => {
        $(
            #[test]
            fn $name() {
                story(Source::$source, $onto);
            }
        )*
    };
}

rows! {
    queue_other_main: Other, "";
    queue_other_branch: Other, BRANCH;
    queue_cue_main: Cue, "";
}
