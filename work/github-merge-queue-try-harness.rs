//! TEMPORARY (#1545): a test Desk landing one item through a real GitHub repository with real gh. Run by hand only:
//! MQ_REPO=<https url> MQ_CASE=pass|fail|clash MQ_LOG=<file> cargo test --lib -- desk_pr_live:: --ignored --nocapture

use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_lands::set;
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("set {k}"))
}

/// A gh that writes each call and its answer to `log`, then answers as the real one did.
fn logging_gh(at: &Path, log: &str) -> PathBuf {
    let real = crate::desk::hub::landing::pr::gh_bin();
    let script = at.join("gh");
    let err = at.join("err");
    let (r, e) = (real.to_string_lossy(), err.to_string_lossy());
    let home = crate::testing::sandbox::real_home().to_string_lossy().to_string();
    let body = format!(
        "#!/bin/sh\necho \">>> gh $*\" >> '{log}'\nout=$(HOME='{home}' '{r}' \"$@\" 2>'{e}')\ncode=$?\nprintf '%s\\n' \"$out\" >> '{log}'\ncat '{e}' >> '{log}'\necho \"<<< exit $code\" >> '{log}'\ncat '{e}' >&2\nprintf '%s\\n' \"$out\"\nexit $code\n"
    );
    std::fs::write(&script, body).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

fn say(log: &str, what: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
    writeln!(f, "=== {what}").unwrap();
    println!("=== {what}");
}

/// Its own pull request on GitHub (outside the Desk) that puts `line` at the end of list.txt, sent through the queue
/// and waited for until merged: main moves under the item.
fn merged_elsewhere(repo: &str, at: &Path, line: &str, log: &str, helper: &str) {
    let side = at.join("side");
    let branch = format!("side-change-{}", crate::clock::now_ms());
    git(at, &["-c", "credential.helper=", "-c", &format!("credential.helper={helper}"), "clone", "-q", repo, &side.to_string_lossy()]);
    git(&side, &["config", "--add", "credential.helper", ""]);
    git(&side, &["config", "--add", "credential.helper", helper]);
    git(&side, &["checkout", "-q", "-b", &branch]);
    let list = side.join("list.txt");
    let mut text = std::fs::read_to_string(&list).unwrap();
    text.push_str(line);
    text.push('\n');
    std::fs::write(&list, text).unwrap();
    git(&side, &["commit", "-qam", "A change made outside the Desk"]);
    git(&side, &["push", "-q", "origin", &branch]);
    let gh = crate::desk::hub::landing::pr::gh_bin();
    let run = |args: &[&str]| {
        let o = std::process::Command::new(&gh).env("HOME", crate::testing::sandbox::real_home()).current_dir(&side).args(args).output().unwrap();
        let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        say(log, &format!("outside: gh {} -> {}", args.join(" "), s.trim()));
        s
    };
    let url = run(&["pr", "create", "--head", &branch, "--base", "main", "--title", "A change made outside the Desk", "--body", "Test change"]);
    let url = url.lines().find(|l| l.starts_with("https://")).unwrap().to_string();
    // No queue or auto-merge on this repository: wait for its test, then merge it.
    run(&["pr", "checks", &url, "--watch", "--fail-fast"]);
    run(&["pr", "merge", &url, "--squash"]);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(900) {
        if run(&["pr", "view", &url, "--json", "state", "-q", ".state"]).trim() == "MERGED" {
            return;
        }
        std::thread::sleep(Duration::from_secs(20));
    }
    panic!("the outside change never merged");
}

#[test]
#[ignore]
fn live_merge_queue_item() {
    let repo = env("MQ_REPO");
    let case = env("MQ_CASE");
    let log = env("MQ_LOG");
    let at = std::env::temp_dir().join(format!("cue-live-{}-{}", std::process::id(), crate::clock::now_ms()));
    std::fs::create_dir_all(&at).unwrap();
    let gh = logging_gh(&at, &log);
    say(&log, &format!("case {case}"));
    let w = World::new();
    w.hub().desk_set_gh(&gh.to_string_lossy());
    w.hub().desk_set_net_cap(120_000);
    // Tests run with a home of their own (sandbox.rs); gh alone runs with yours, where its sign-in and the keychain are.
    let home = crate::testing::sandbox::real_home().to_string_lossy().to_string();
    let helper = format!("!HOME='{home}' '{}' auth git-credential", crate::desk::hub::landing::pr::gh_bin().to_string_lossy());
    let lands = json!({ "where": "copy", "how": "merge_queue", "onto": "", "check": "none", "after": "nothing" });
    let (_dir, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            // GitHub's sign-in through gh (no token in any file); the copies share this repository's config.
            git(dir, &["config", "--add", "credential.helper", ""]);
            git(dir, &["config", "--add", "credential.helper", &helper]);
            git(dir, &["remote", "add", "origin", &repo]);
            git(dir, &["fetch", "-q", "origin"]);
            git(dir, &["reset", "-q", "--hard", "origin/main"]);
            set(w, h, lands.clone());
        },
        |_, _, _| {},
    );
    let it = || item(&w, &project, "Header jumps");
    let copy = PathBuf::from(it()["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {}", it())));
    say(&log, &format!("item #{id} routed, copy cut at {}", git(&copy, &["rev-parse", "--short", "HEAD"]).trim()));
    if case == "clash" {
        merged_elsewhere(&repo, &at, "40", &log, &helper);
    }
    let list = copy.join("list.txt");
    let mut text = std::fs::read_to_string(&list).unwrap();
    let added = match case.as_str() {
        "fail" => "not a number\n".to_string(),
        "clash" | "clash_late" => "50\n".to_string(),
        _ => format!("{}\n", 10 + crate::clock::now_ms() % 1000),
    };
    text.push_str(&added);
    std::fs::write(&list, text).unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let start = Instant::now();
    let mut last = Value::Null;
    let mut merged_by_hand = false;
    while start.elapsed() < Duration::from_secs(1500) {
        w.advance(61_000);
        tick(&w);
        w.hub().desk_pr_look(&id);
        w.settle();
        let now = it();
        let seen = json!({ "state": now["state"], "finish": now["finish"], "tree": now["tree"].is_object() });
        if seen != last {
            say(&log, &format!("{:>4}s item: {seen}", start.elapsed().as_secs()));
            last = seen;
        }
        let step = now["finish"]["step"].as_str().unwrap_or("");
        // Standing in for auto-merge, which this repository can't have: once its test passes, merged by hand.
        let pr = now["finish"]["pr"].as_str().unwrap_or("").to_string();
        // A clash that comes after its pull request opened: main moves under it on GitHub.
        if case == "clash_late" && step == "review" && !pr.is_empty() && !merged_by_hand {
            merged_by_hand = true;
            merged_elsewhere(&repo, &at, "40", &log, &helper);
        }
        if case == "pass" && step == "review" && !pr.is_empty() && !merged_by_hand {
            merged_by_hand = true;
            let gh = crate::desk::hub::landing::pr::gh_bin();
            for args in [vec!["pr", "checks", &pr, "--watch", "--fail-fast"], vec!["pr", "merge", &pr, "--squash"]] {
                let o = std::process::Command::new(&gh).env("HOME", crate::testing::sandbox::real_home()).args(&args).output().unwrap();
                let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
                say(&log, &format!("by hand: gh {} -> {}", args.join(" "), s.trim()));
            }
        }
        // Done (to check), or stopped where only its holder or you move it on.
        let back = now["state"] == "working" && now["finish"].is_null();
        if back || now["state"] == "to_check" || ["check_failed", "pr_failed", "pr_closed", "conflict", "word", "error"].contains(&step) {
            break;
        }
        std::thread::sleep(Duration::from_secs(15));
    }
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == h).map(|(_, t)| t).collect();
    say(&log, &format!("holder was told: {told:#?}"));
}
