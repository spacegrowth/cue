//! A Desk's Tests setting is kept, not just asked for (#942): "even now in this session we agree to not run tests, but
//! still they are doing it". Cue stops a test command its holder's Desk rules out (hub/guard.rs `tests_guard`,
//! desk/test_runs.rs), saying why, and lets everything else run.

use super::desk::second;
use super::desk_commit::{item, routed_with};
use crate::desk::lands::{save, Place};
use crate::testing::World;
use serde_json::{json, Value};

/// What a stopped call's hook was told: its "deny" and why.
fn denied(ask: Option<crate::testing::Ask>) -> String {
    let told: Value = ask.expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    told["message"].as_str().unwrap().to_string()
}

#[test]
fn a_holders_test_runs_go_as_its_desks_tests_setting_says() {
    let w = World::new();
    let (dir, project, _, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy").to_string();
    let s = w.session(&h).in_folder(&dir);
    let bash = |c: &str| s.guard_tool("Bash", json!({ "command": c }));
    // None: no test runs at all, whole suite or one file; the rest of its work runs.
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    let why = denied(bash("cargo test"));
    assert!(why.contains("tests are off on this Desk") && why.contains("carry on"), "{why}");
    denied(bash("npx playwright test tests/ui/specs/board.spec.mjs"));
    // Codex's shell, its command a list.
    denied(s.guard_tool("shell", json!({ "command": ["bash", "-lc", "npm test"] })));
    assert!(bash("cargo build --features ext && ls").is_none());
    assert!(bash(&format!("cd {copy} && git commit -m 'tests: cargo test passes'")).is_none(), "words in a message aren't a run");
    // Only what changed: a whole suite is stopped, a test file or a filter runs.
    save(&project, Place::Repo, &json!({ "tests": "changed" })).unwrap();
    let why = denied(bash("cd src-tauri && cargo test -q --workspace"));
    assert!(why.contains("runs a whole suite") && why.contains("name their test files or a filter"), "{why}");
    denied(bash("pytest"));
    assert!(bash("cargo test desk::lands_tests").is_none());
    assert!(bash("npx playwright test tests/ui/specs/board.spec.mjs").is_none());
    // All, and changed with all before done: nothing is stopped.
    for t in ["all", "changed_full"] {
        save(&project, Place::Repo, &json!({ "tests": t })).unwrap();
        assert!(bash("cargo test").is_none(), "{t}");
    }
    // A session holding no item is never stopped, whatever the Desk says.
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    let free = second(&w, "free");
    assert!(w.session(&free).in_folder(&dir).guard_tool("Bash", json!({ "command": "cargo test" })).is_none());
}

/// #1568: a run the Tests setting stops goes ahead once on your yes, as the lead passes it on (NOTE naming the item):
/// without it, it's still stopped; with it, it runs once and the next is stopped again; the setting itself unchanged.
#[test]
fn your_yes_passed_on_lets_a_stopped_test_run_through_once() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let s = w.session(&h).in_folder(&dir);
    let bash = |c: &str| s.guard_tool("Bash", json!({ "command": c }));
    save(&project, Place::Repo, &json!({ "tests": "changed" })).unwrap();
    let why = denied(bash("tests/run.sh soak"));
    assert!(why.contains("the user's yes, passed on to #") && why.contains("lets it run once"), "{why}");
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    // A message that isn't a yes, passed on: still stopped.
    super::desk_unstick::you_write(&w, &project, &l, "how is the soak doing?");
    super::desk_commit::ends(&w, &l, &format!("NOTE: #{id} | they asked how the soak is doing"));
    w.advance(1000);
    w.settle();
    denied(bash("tests/run.sh soak"));
    // Your yes, passed on: it runs once, a step on the item quoting you; the next run is stopped again.
    super::desk_unstick::you_write(&w, &project, &l, "allow the soak");
    super::desk_commit::ends(&w, &l, &format!("NOTE: #{id} | they said “allow the soak”: run it"));
    w.advance(1000);
    w.settle();
    let steps = super::desk::desk(&w, &project)["decisions"].as_array().unwrap().clone();
    assert!(steps.iter().any(|d| d["item_id"] == id.as_str() && d["text"].as_str().unwrap_or("").contains("may run “tests/run.sh soak” once on your word")), "{steps:?}");
    assert!(bash("tests/run.sh soak").is_none(), "runs once on your yes");
    denied(bash("tests/run.sh soak"));
    assert_eq!(crate::desk::lands::tests_of(&project, &dir.to_string_lossy(), false), "changed", "the setting unchanged");
}
