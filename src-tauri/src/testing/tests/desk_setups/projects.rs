//! What a Desk's project is made of: slow checks, steps after landing one by one or in a batch, a very large
//! repository, one with several projects in it, and web, Python, Rust, Go and Swift projects: what New Desk suggests
//! for each, and what its builds leave behind (never landed, gone with the finished item's copy).

use super::super::desk_commit::tick;
use super::super::team::git;
use super::day::{evening, lands, whole_day};
use super::rig::{Day, Setup, CHECK, DEPLOY};
use crate::testing::World;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// What New Desk suggests for `folder`, from its files.
pub(super) fn new_desk_says(folder: &Path) -> Value {
    let folder = folder.to_string_lossy().to_string();
    let found = crate::desk::look::look(&folder, "files", &|_| None).unwrap()["found"].clone();
    crate::desk::look::rows(&folder, &json!({ "files": found })).unwrap()
}

fn write(d: &Path, files: &[(&str, &str)]) {
    for (f, text) in files {
        let at = d.join(f);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
}

const PAGE: (&str, &str) = ("page.txt", "top\nmiddle\nend\n");

// ---------- each kind of project

/// New Desk on a project of `files`: its check's commands and the build folders cleared from a finished item's copy.
fn suggests(files: fn(&Path), check: &[&str], clear: &[&str]) {
    let w = World::new();
    let dir = w.home().join("work/shop");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    files(&dir);
    let said = new_desk_says(&dir);
    let steps: Vec<&str> = said["lands"]["check_steps"].as_array().unwrap().iter().map(|s| crate::desk::lands::step_run(s.as_str().unwrap())).collect();
    assert_eq!(steps, check, "the check New Desk suggests: {said}");
    assert_eq!(crate::desk::build_files::suggest(&dir.to_string_lossy()).clear, clear, "the build folders cleared with a copy");
}

/// A whole day on such a project, each session's build leaving `builds` where it works, and your yes to clearing them.
fn day_with_builds(name: &'static str, files: fn(&Path), builds: &'static [&'static str]) -> Day {
    whole_day(Setup { files, builds, lands: json!({ "check": "command", "check_steps": [CHECK] }), ..Setup::alone(name) })
}

#[test]
fn a_web_project() {
    let files = |d: &Path| write(d, &[PAGE, ("package.json", r#"{ "scripts": { "build": "vite build", "test": "vitest run", "lint": "eslint ." } }"#), (".gitignore", "node_modules/\ndist/\n")]);
    suggests(files, &["npm run build", "npm run lint", "npm test"], &["node_modules", "dist"]);
    day_with_builds("A web project", files, &["node_modules/vite/index.js", "node_modules/.bin/vite", "dist/app.js"]);
}

/// A web project whose tests need what `npm install` puts in node_modules, as every one does: it's there in your
/// folder and in the session's, and its check passes.
#[test]
fn a_web_projects_check_finds_its_node_modules() {
    let files = |d: &Path| {
        write(d, &[PAGE, ("package.json", r#"{ "scripts": { "test": "vitest run" } }"#), (".gitignore", "node_modules/\n"), ("node_modules/.bin/vitest", "built\n")]);
    };
    let d = Day::start(Setup { files, builds: &["node_modules/.bin/vitest"], lands: json!({ "check": "command", "check_steps": ["[Tests] test -e node_modules/.bin/vitest"] }), ..Setup::alone("Tests that need node_modules") });
    let id = d.files("Header jumps", None);
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&id);
    lands(&d, &id, "Header jumps");
}

#[test]
fn a_python_project() {
    let files = |d: &Path| write(d, &[PAGE, ("pyproject.toml", "[project]\nname = \"shop\"\n[tool.pytest.ini_options]\n[tool.ruff]\n"), (".gitignore", ".venv/\n__pycache__/\n")]);
    suggests(files, &["ruff check .", "pytest"], &[".venv"]);
    day_with_builds("A Python project", files, &[".venv/bin/python", "shop/__pycache__/app.pyc"]);
}

#[test]
fn a_rust_project() {
    let files = |d: &Path| write(d, &[PAGE, ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\n"), ("src/lib.rs", "\n"), (".gitignore", "/target\n")]);
    suggests(files, &["cargo build", "cargo test"], &["target"]);
    day_with_builds("A Rust project", files, &["target/debug/.cargo-lock", "target/debug/deps/shop.rlib"]);
}

#[test]
fn a_go_project() {
    let files = |d: &Path| write(d, &[PAGE, ("go.mod", "module shop\n"), ("main.go", "package main\n"), (".gitignore", "/bin/\n")]);
    suggests(files, &["go build ./...", "go test ./..."], &[]);
    day_with_builds("A Go project", files, &["bin/shop"]);
}

#[test]
fn a_swift_project() {
    let files = |d: &Path| write(d, &[PAGE, ("Package.swift", "// swift-tools-version:6.0\n"), ("Shop.xcodeproj/project.pbxproj", "// !$*UTF8*$!\n"), (".gitignore", ".build/\nDerivedData/\nxcuserdata/\n")]);
    suggests(files, &[], &[".build"]);
    day_with_builds("A Swift project", files, &[".build/debug/Shop", "DerivedData/Shop/Build/Shop.app/Shop", "Shop.xcodeproj/xcuserdata/me.plist"]);
}

// ---------- several projects in one repository

const PACKAGES: &[(&str, &str)] = &[
    ("package.json", r#"{ "workspaces": ["packages/*"] }"#),
    ("packages/web/package.json", "{}"),
    ("packages/web/page.txt", "top\nmiddle\nend\n"),
    ("packages/api/go.mod", "module api\n"),
    ("packages/api/main.go", "package main\n"),
    ("tools/build/Cargo.toml", "[package]\nname = \"build\"\n"),
    (".gitignore", "node_modules/\ntarget/\n"),
];

#[test]
fn several_projects_in_one_repository() {
    let files = |d: &Path| write(d, PACKAGES);
    suggests(files, &[], &["node_modules", "tools/build/target"]);
    whole_day(Setup { files, shared: "packages/web/page.txt", builds: &["node_modules/x/index.js", "packages/web/node_modules/x/index.js", "tools/build/target/debug/build"], lands: json!({ "check": "command", "check_steps": [CHECK] }), ..Setup::alone("Several projects in one") });
}

/// Two items in different packages at once, only one package checked: a broken web stops the web's item alone, and the
/// other lands past it.
#[test]
fn two_packages_at_once_and_the_check_of_one() {
    let check = "[Web tests] cd packages/web && ! grep -q BROKEN page.txt";
    let d = Day::start(Setup { files: |d| write(d, PACKAGES), shared: "packages/web/page.txt", lands: json!({ "check": "command", "check_steps": [check] }), ..Setup::alone("Two packages at once") });
    let web = d.files("Header jumps", None);
    let api = d.files("Orders are slow", None);
    d.writes(&web, "packages/web/page.txt", "BROKEN\n");
    d.writes(&api, "packages/api/main.go", "package main // faster, BROKEN no more\n");
    d.done(&web);
    assert_ne!(d.state(&web), "to_check", "the web's tests failed");
    d.look("one package's check failed");
    d.done(&api);
    lands(&d, &api, "Orders are slow");
    d.look("the other package landed");
    d.writes(&web, "packages/web/page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&web);
    lands(&d, &web, "Header jumps");
    d.look("both landed");
    evening(&d, &[&web, &api]);
}

// ---------- slow checks

/// What `id`'s holder says as it's done.
fn done_words(id: &str) -> String {
    format!("Fixed.\nDONE: #{id}\nCHECK: #{id} | Where: the page | Do: open it | Expect: it's right")
}

/// Session `h` ends its turn saying `text`; Cue acts on it once the World's work runs.
fn turn_over(d: &Day, h: &str, text: String) {
    d.w.hosted_says(h, crate::hosted::HostedEvent::TurnEnded { text, failed: false, cost_usd: 0.0, unprompted: false });
}

/// Three items at work on a Desk whose check is `check`, the first having written slow.txt; their sessions.
fn three_at_work(d: &Day) -> ([String; 3], [String; 3]) {
    let all = ["Header jumps", "Footer is cut off", "Menu flickers"].map(|t| d.files(t, None));
    for (id, (file, text)) in all.iter().zip([("slow.txt", "it loops\n"), ("footer.txt", "higher\n"), ("menu.txt", "steady\n")]) {
        d.writes(id, file, text);
        d.takes(&d.holder(id));
    }
    d.w.advance(1000);
    let holders = all.each_ref().map(|id| d.holder(id));
    (all, holders)
}

/// Two more items finish while the first one's check runs: each says it's finishing and at which step, none lands
/// before its own check, and all three land once it ends.
#[test]
fn two_items_behind_a_check_that_takes_long() {
    let check = "[Slow tests] echo run >> {home}/checked; while test -e slow.txt && test -e {home}/hold; do sleep 0.1; done";
    let d = Day::start(Setup { lands: json!({ "check": "command", "check_steps": [check] }), ..Setup::alone("Slow checks") });
    let hold = d.w.home().join("hold");
    std::fs::write(&hold, "").unwrap();
    let (all, holders) = three_at_work(&d);
    let until = |what: &str, yes: &dyn Fn() -> bool| {
        let since = std::time::Instant::now();
        while !yes() {
            assert!(since.elapsed() < Duration::from_secs(60), "never came: {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let mut going = Vec::new();
    for (id, h) in all.iter().zip(&holders) {
        // Its turn over (what that leaves for later runs at the end); each DONE on a thread of its own, as Cue takes it: a check that runs long holds up only that one.
        turn_over(&d, h, "Fixed.".into());
        let (id, h) = (id.clone(), h.clone());
        going.push(d.w.client().spawn(move |c| {
            c.hub.desk_turn_ended(&h, &done_words(&id), &[]);
            c.hub.desk_finish_commit(&id);
        }));
        // The first one's check has begun before the next is done.
        until("the first check", &|| d.ran("checked") > 0);
    }
    // As another window reads it, the check still running.
    let seen = || -> Vec<(String, String)> {
        let desk = d.w.client().ask(json!({ "type": "list" }))["desk"].clone();
        let items = desk["projects"].as_array().unwrap().iter().find(|p| p["project"] == d.project.as_str()).unwrap()["items"].as_array().unwrap().clone();
        all.iter().map(|id| items.iter().find(|i| i["id"] == id.as_str()).unwrap()).map(|i| (i["state"].as_str().unwrap().into(), i["finish"]["step"].as_str().unwrap_or("").into())).collect()
    };
    until("each finishing, at a step", &|| seen().iter().all(|(s, step)| s == "finishing" && !step.is_empty()));
    assert_eq!(git(&d.dir, &["log", "--format=%s", "main"]).trim(), "start", "nothing lands while the first is checked: {:?}", seen());
    std::fs::remove_file(&hold).unwrap();
    for g in going {
        g.join().unwrap();
    }
    d.ticks(4);
    // Each landed, in whichever order its check ended.
    let titles = ["Header jumps", "Footer is cut off", "Menu flickers"];
    for subject in git(&d.dir, &["log", "--reverse", "--format=%s", "main"]).lines().skip(1) {
        let k = titles.iter().position(|t| subject.starts_with(t)).unwrap_or_else(|| panic!("a commit nobody made: {subject}"));
        d.landed_as(&all[k], subject);
    }
    d.look("all three landed");
    evening(&d, &[&all[0], &all[1], &all[2]]);
}

/// A check that hangs is stopped past "One step may run" (2 seconds here), its session told; the two items behind it
/// land, and it lands once it's put right.
#[test]
fn a_check_past_its_limit_with_two_items_behind_it() {
    let check = "[Slow tests] if test -e slow.txt; then sleep 60; fi";
    let d = Day::start(Setup { lands: json!({ "check": "command", "check_steps": [check] }), ..Setup::alone("A check that hangs") });
    let (all, holders) = three_at_work(&d);
    crate::desk::lands::TEST_STEP_CAP.with(|c| c.set(Some(Duration::from_secs(2))));
    for (id, h) in all.iter().zip(&holders) {
        turn_over(&d, h, done_words(id));
    }
    d.ticks(4);
    crate::desk::lands::TEST_STEP_CAP.with(|c| c.set(None));
    assert_ne!(d.state(&all[0]), "to_check", "{}", d.it(&all[0]));
    let told = d.sent(&d.holder(&all[0])).join("\n") + &d.it(&all[0]).to_string();
    assert!(told.contains("took over 2s and was stopped"), "it says the check took too long: {told}");
    lands(&d, &all[1], "Footer is cut off");
    lands(&d, &all[2], "Menu flickers");
    d.look("the two behind it landed");
    d.writes(&all[0], "header.txt", "no loop\n");
    std::fs::remove_file(d.place(&all[0]).join("slow.txt")).unwrap();
    d.done(&all[0]);
    lands(&d, &all[0], "Header jumps");
    evening(&d, &[&all[0], &all[1], &all[2]]);
}

/// The limits you set in chat are the ones a check gets, in minutes.
#[test]
fn the_step_limits_you_set_are_kept_and_shown() {
    let d = Day::start(Setup { lands: json!({ "check": "command", "check_steps": [CHECK], "step_cap_min": 45, "steps_cap_min": 90 }), ..Setup::alone("Longer checks") });
    let _caps = crate::desk::lands::caps_for(&d.project);
    assert_eq!(crate::desk::lands::step_cap(), Duration::from_secs(45 * 60));
    d.you_tell_lead("The tests need an hour", "LANDS: step_cap_min -> 60 | why: you asked");
    let _caps = crate::desk::lands::caps_for(&d.project);
    assert_eq!(crate::desk::lands::step_cap(), Duration::from_secs(60 * 60), "{:?}", d.sent(&d.lead()).last());
}

// ---------- steps after landing

#[test]
fn steps_after_landing_one_by_one() {
    let after = ["[Build] echo built >> {home}/built", DEPLOY];
    let d = whole_day(Setup { lands: json!({ "check": "command", "check_steps": [CHECK], "after": "command", "after_steps": after }), ..Setup::alone("Build, then deploy") });
    // Five landings, one deploy that failed and ran again: its build, which had passed, didn't.
    assert_eq!((d.ran("built"), d.ran("deployed")), (5, 5));
}

/// Together in a batch: two landed items wait, saying so; the deploy runs once for both. One that fails says which
/// step, on each, and Run again puts it right.
#[test]
fn steps_after_landing_together_in_a_batch() {
    let after = ["[Build] echo built >> {home}/built", DEPLOY];
    let d = Day::start(Setup { lands: json!({ "after": "command", "after_steps": after, "after_when": "queue" }), ..Setup::alone("Deploys in a batch") });
    let batch = |titles: [&str; 2], files: [&str; 2]| {
        let ids = titles.map(|t| d.files(t, None));
        for (id, f) in ids.iter().zip(files) {
            d.writes(id, f, "done\n");
            d.done(id);
            let it = d.it(id);
            assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "it waits for its batch: {it}");
        }
        for (id, t) in ids.iter().zip(titles) {
            d.landed_as(id, &format!("{t} (#{id})"));
        }
        d.look("two wait in the batch");
        ids
    };
    let [a, b] = batch(["Header jumps", "Footer is cut off"], ["a.txt", "b.txt"]);
    assert_eq!((d.ran("built"), d.ran("deployed")), (0, 0), "nothing went out yet");
    d.w.advance(6 * 60_000);
    tick(&d.w);
    d.ticks(2);
    for id in [&a, &b] {
        d.is(id, "to_check", "its batch went out");
    }
    assert_eq!((d.ran("built"), d.ran("deployed")), (1, 1), "once for both");
    d.look("the batch went out");
    // The next one's deploy fails.
    let [m, c] = batch(["Menu flickers", "Cart is slow"], ["m.txt", "c.txt"]);
    let down = d.w.home().join("deploy-down");
    std::fs::write(&down, "").unwrap();
    d.w.hub().desk_lead_install(&d.project).unwrap();
    d.ticks(2);
    for id in [&m, &c] {
        assert_eq!(d.state(id), "finishing", "landed, not out: {}", d.it(id));
    }
    assert!([&m, &c].iter().any(|id| d.it(id)["finish"]["question"].as_str().is_some_and(|q| q.contains("Deploy"))), "it says which step failed");
    d.look("the deploy failed");
    std::fs::remove_file(&down).unwrap();
    for id in [&m, &c] {
        if d.it(id)["finish"]["question"].as_str().is_some_and(|q| !q.is_empty()) {
            d.act(id, "rerun", "");
            d.ticks(2);
        }
    }
    d.w.advance(6 * 60_000);
    d.ticks(3);
    for id in [&m, &c] {
        d.is(id, "to_check", "out on Run again");
    }
    d.look("the deploy went out");
    evening(&d, &[&a, &b, &m, &c]);
}

// ---------- a very large repository

/// 20,000 files in 400 folders, one pack, laid out in the folder: git's fast-import, as files one by one take minutes.
fn large(d: &Path) {
    use std::io::Write;
    git(d, &["init", "-q", "-b", "main"]);
    let mut c = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(d).args(["fast-import", "--quiet"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    let mut all = String::from("commit refs/import/all\ncommitter T <t@example.com> 1700000000 +0000\ndata 0\n");
    for n in 0..20_000 {
        let text = format!("fn f{n}() {{}}\n");
        all.push_str(&format!("M 100644 inline src/part{}/file{n}.rs\ndata {}\n{text}\n", n % 400, text.len()));
    }
    c.stdin.take().unwrap().write_all(all.as_bytes()).unwrap();
    assert!(c.wait().unwrap().success());
    git(d, &["read-tree", "refs/import/all"]);
    git(d, &["checkout-index", "-a"]);
    git(d, &["update-ref", "-d", "refs/import/all"]);
    write(d, &[PAGE]);
}

#[test]
fn a_very_large_repository() {
    whole_day(Setup { files: large, ..Setup::alone("A very large repository") });
}
