//! The tests of how work lands (desk/lands.rs): its parts read, defaulted, checked and saved.

use super::*;

#[test]
fn an_older_builds_working_at_once_is_read_as_items_at_once() {
    let c = json!({ "project": { "lands": { "p": { "working": "2" } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).at_once, 2);
    let c = json!({ "project": { "lands": { "p": { "working": "off", "at_once": 4 } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).at_once, 4, "a saved number wins; no limit isn't a number");
    assert!(!of_in(&c, "p", Place::Repo).to_json().as_object().unwrap().contains_key("working"), "never saved again");
}

#[test]
fn a_new_project_gets_the_defaults_and_a_folder_with_no_repository_works_in_place() {
    let none = json!({});
    assert_eq!(of_in(&none, "p", Place::Repo), Lands { at: "copy", how: "squash", check: "none", after: "nothing", after_when: "each", push: "ask", tests: "all", waits: "landed", at_once: 3, install_wait: 5, install: "now", crew: Crew::default(), check_steps: vec![], after_steps: vec![], ways: vec![], way_name: "Standard".into(), way_default: "Standard".into(), check_first: false });
    assert_eq!(of_in(&none, "cue", Place::Cue), Lands { at: "copy", how: "squash", check: "command", after: "command", after_when: "each", push: "ask", tests: "changed", waits: "landed", at_once: 3, install_wait: 5, install: "now", crew: Crew::default(), check_steps: vec![APP_CHECK.into()], after_steps: app_steps(), ways: vec![], way_name: "Standard".into(), way_default: "Standard".into(), check_first: false });
    let c = json!({ "project": { "lands": { "p": { "where": "copy", "how": "squash" } } } });
    assert_eq!(of_in(&c, "p", Place::NoRepo), Lands { at: "shared", how: "owner", check: "none", after: "nothing", after_when: "each", push: "ask", tests: "all", waits: "landed", at_once: 3, install_wait: 5, install: "now", crew: Crew::default(), check_steps: vec![], after_steps: vec![], ways: vec![], way_name: "Standard".into(), way_default: "Standard".into(), check_first: false }, "a copy needs a repository");
}

#[test]
fn a_saved_choice_that_cant_run_here_says_what_runs_instead_and_why() {
    let saved = |s: Value| json!({ "project": { "lands": { "p": s } } });
    // All of it runs as saved, or nothing saved: no line.
    assert!(kept_off(&json!({}), "p", Place::Repo).is_empty());
    assert!(kept_off(&saved(json!({ "where": "copy", "how": "squash", "check": "none" })), "p", Place::Repo).is_empty());
    // A pair that can't go together.
    assert_eq!(kept_off(&saved(json!({ "where": "shared", "how": "merge" })), "p", Place::Repo), vec!["You saved how it gets onto main: a merge. One commit runs instead: \"A merge\" needs each item in its own copy or on a branch."]);
    assert_eq!(kept_off(&saved(json!({ "where": "shared", "how": "pr" })), "p", Place::Repo), vec!["You saved how it gets onto main: a pull request. One commit runs instead: \"A pull request\" needs each item in its own copy or on a branch."]);
    assert!(kept_off(&saved(json!({ "where": "branch", "how": "pr" })), "p", Place::Repo).is_empty(), "a pull request from a branch in the project's folder (#1540)");
    assert_eq!(kept_off(&saved(json!({ "where": "copy", "how": "owner" })), "p", Place::Repo), vec!["You saved where an item works: own copy. Shared folder runs instead: \"I commit it\" works only in the shared folder."]);
    // The wrong kind of folder.
    assert_eq!(
        kept_off(&saved(json!({ "where": "copy", "how": "squash" })), "p", Place::NoRepo),
        vec![
            "You saved where an item works: own copy. Shared folder runs instead: this folder isn't a git repository.",
            "You saved how it gets onto main: one commit. I commit it runs instead: this folder isn't a git repository.",
        ]
    );
    let app = json!({ "after": "command", "after_steps": app_steps() });
    assert!(kept_off(&saved(app.clone()), "p", Place::Cue).is_empty(), "Cue's own source runs them");
    assert_eq!(kept_off(&saved(app), "p", Place::Repo), vec!["You saved Cue's build, install and restart after landing. Nothing runs after landing: this folder isn't Cue's own source."]);
    let mut steps = vec!["make docs".to_string()];
    steps.extend(app_steps());
    assert_eq!(kept_off(&saved(json!({ "after": "command", "after_steps": steps })), "p", Place::Repo), vec!["You saved Cue's build, install and restart after landing. Only your other steps run: this folder isn't Cue's own source."]);
    // Your own steps picked with none saved.
    assert_eq!(kept_off(&saved(json!({ "check": "command" })), "p", Place::Repo), vec!["You saved check before it lands: yes, run my checks. No, land it runs instead: no steps are saved with it."]);
}

#[test]
fn what_cant_be_picked_says_why_in_plain_words() {
    assert_eq!(allowed("where", "branch", Place::Repo), Ok("branch"));
    assert_eq!(allowed("where", "branch", Place::NoRepo), Err("needs a git repository"));
    assert_eq!(allowed("how", "merge", Place::Cue), Ok("merge"));
    assert_eq!(allowed("how", "merge", Place::NoRepo), Err("needs a git repository"));
    assert_eq!(allowed("how", "pr", Place::Repo), Ok("pr"));
    assert_eq!(allowed("how", "pr", Place::NoRepo), Err("needs a git repository"));
    assert_eq!(allowed("push", "after", Place::Cue), Ok("after"));
    assert_eq!(allowed("check", "command", Place::Cue), Ok("command"));
    assert_eq!(allowed("after", "command", Place::Repo), Ok("command"));
    assert_eq!(allowed("check", "cue", Place::Cue), Err("not a choice"), "no check of the app's own: it's a step (#902)");
    assert_eq!(allowed("where", "copy", Place::NoRepo), Err("needs a git repository"));
    assert_eq!(allowed("how", "owner", Place::Repo), Ok("owner"));
}

#[test]
fn a_saved_setting_holds_and_you_commit_means_the_shared_folder() {
    let c = json!({ "project": { "lands": { "p": { "where": "branch", "how": "owner", "check": "command", "at_once": 5, "push": "after" } } } });
    let l = of_in(&c, "p", Place::Repo);
    assert_eq!((l.at, l.how, l.check, l.at_once, l.push), ("shared", "owner", "none", 5, "after"), "you commit: the shared folder; your own steps with none are never in effect");
    let c = json!({ "project": { "lands": { "p": { "where": "branch", "how": "squash" } } } });
    assert_eq!((of_in(&c, "p", Place::Repo).at, of_in(&c, "p", Place::NoRepo).at), ("branch", "shared"), "a branch, in a repository only");
    let c = json!({ "project": { "lands": { "p": { "where": "branch", "how": "pr" } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).how, "pr", "a pull request from a branch in the project's folder (#1540)");
    let c = json!({ "project": { "lands": { "p": { "where": "branch", "how": "merge" } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).how, "merge", "merge works on a branch");
    let c = json!({ "project": { "lands": { "p": { "where": "shared", "how": "merge" } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).how, "squash", "merge needs a branch of the item's own");
    let c = json!({ "project": { "lands": { "p": { "where": "shared", "how": "pr" } } } });
    assert_eq!(of_in(&c, "p", Place::Repo).how, "squash", "a pull request needs a copy");
    assert!(checked(&json!({ "p": { "where": "nowhere" } })).is_err());
    assert!(checked(&json!({ "p": { "at_once": 10 } })).is_err());
    assert!(checked(&json!({ "p": { "at_once": 0 } })).is_ok(), "0: no new items start on this Mac (#1667)");
    assert!(checked(&json!({ "p": { "working": "2" } })).is_ok(), "an older build's Working at once is kept (#798)");
    assert!(checked(&json!({ "p": { "where": "shared", "at_once": 2 } })).is_ok());
}

#[test]
fn the_leads_block_says_a_pull_request_or_the_merge_queue_and_what_it_means() {
    // The Desk's current choice, as saved, in the lead's <desk> block (#1577): its name and its help, as Settings shows them.
    let help = |key: &str| PARTS.iter().find(|p| p.key == "how").unwrap().choices.iter().find(|c| c.key == key).map(|c| (said(c.label), c.help)).unwrap();
    for (key, at) in [("pr", "copy"), ("merge_queue", "copy"), ("merge_queue", "branch")] {
        let c = json!({ "project": { "lands": { "p": { "where": at, "how": key } } } });
        let line = lead_line(&of_in(&c, "p", Place::Repo));
        let (name, help) = help(key);
        if key == "pr" {
            // Plain pull request (#2013): the choice where Cue merges a green one is named with its LANDS: line.
            assert!(line.contains(&format!(" · how: {name} ({help} A person merges it, never Cue; for Cue to merge each once its checks pass: \"Pull request, merged when checks pass\" (LANDS: how -> pr_auto)) · check: ")), "{key}: {line}");
        } else {
            assert!(line.contains(&format!(" · how: {name} ({help}) · check: ")), "{key}: {line}");
        }
    }
    assert!(lead_line(&of_in(&json!({}), "p", Place::Repo)).contains(" · how: one commit · check: "), "the others as before");
    // The lead's landing skill names every way an item can get onto main, by the key it proposes.
    let skill = include_str!("lead_skills/landing.md");
    for p in PARTS.iter().filter(|p| p.key == "how") {
        for c in p.choices {
            assert!(skill.contains(&format!("{} (", c.key)), "the landing skill names how -> {}", c.key);
        }
    }
    assert!(skill.contains("LANDS: how -> squash") && skill.contains("merge_queue (GitHub's merge queue"));
    // Each choice on a line of its own (#2013: one long line hid pr_auto from a lead), pr_auto saying it works with
    // GitHub's auto-merge off and still runs the steps after landing, and who merges under each.
    for p in PARTS.iter().filter(|p| p.key == "how") {
        for c in p.choices {
            assert!(skill.lines().any(|l| l.starts_with(&format!("- LANDS: how -> {} (", c.key))), "how -> {} on its own line", c.key);
        }
    }
    let auto = skill.lines().find(|l| l.starts_with("- LANDS: how -> pr_auto (")).unwrap();
    assert!(auto.contains("works with GitHub's auto-merge off") && auto.contains("steps after landing included") && auto.contains("Cue should merge a green pull request"), "{auto}");
    assert!(skill.contains("Who merges, so no session waits on Cue nor Cue on a session: with pr the user does, with pr_auto GitHub's auto-merge or Cue, with merge_queue GitHub."));
}

#[test]
fn the_apps_own_source_starts_with_its_steps_and_a_new_project_gets_none() {
    let cue = of_in(&json!({}), "cue", Place::Cue);
    assert_eq!((cue.check, cue.after, cue.push), ("command", "command", "ask"), "the app's own setup, nothing saved");
    assert_eq!(cue.check_steps, ["[Window loads] test ! -e scripts/check-window.mjs || node scripts/check-window.mjs ."], "its check is a step like any other (#902)");
    assert_eq!(cue.after_steps, ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"]);
    assert!(cue.updates_app() && cue.plain_after().is_empty());
    let new = of_in(&json!({}), "web", Place::Repo);
    assert_eq!((new.check, new.after, new.push), ("none", "nothing", "ask"), "no check, nothing after landing");
    assert!(new.check_steps.is_empty() && new.after_steps.is_empty());
    assert_eq!(allowed("after", "install", Place::Repo), Err("not a choice"));
    assert_eq!(allowed("after", "install", Place::Cue), Err("not a choice"), "no choice of its own: steps (#796)");
}

#[test]
fn your_own_steps_are_kept_in_cue_and_need_at_least_one() {
    let c = json!({ "project": { "lands": { "web": { "check": "command", "check_steps": ["npm test", " ", "npm run lint"], "after": "command" } } } });
    let l = of_in(&c, "web", Place::Repo);
    assert_eq!((l.check, l.check_steps.clone()), ("command", vec!["npm test".to_string(), "npm run lint".to_string()]));
    assert_eq!(l.after, "nothing", "after landing of your own with no steps is as if not picked");
    assert_eq!(steps_in(&json!("a\n\n b ")), Some(vec!["a".to_string(), "b".to_string()]));
    assert!(checked(&json!({ "web": { "check_steps": ["a"], "after_steps": "b" } })).is_ok());
    assert!(checked(&json!({ "web": { "check_steps": 3 } })).is_err());
}

#[test]
fn steps_run_in_order_and_stop_at_the_first_that_fails() {
    let dir = std::env::temp_dir().join(format!("cue-lands-steps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    let steps: Vec<String> = ["echo one >> ran", "echo two >> ran; echo it broke; exit 3", "echo three >> ran"].map(String::from).to_vec();
    let e = run_steps(&d, &steps).unwrap_err();
    assert_eq!((e.step.as_str(), e.why.as_str()), (steps[1].as_str(), "failed"));
    assert!(e.said.contains("it broke"), "{}", e.said);
    assert_eq!(std::fs::read_to_string(dir.join("ran")).unwrap(), "one\ntwo\n", "the third never ran");
    assert!(run_steps(&d, &steps[..1]).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_step_that_hangs_is_stopped_with_all_it_started() {
    let dir = std::env::temp_dir().join(format!("cue-lands-hang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    TEST_STEP_CAP.with(|c| c.set(Some(std::time::Duration::from_secs(1))));
    let t = std::time::Instant::now();
    // A child of the step's shell that holds its output: stopped with it, and the next step never runs.
    let steps: Vec<String> = ["(sleep 2; echo late >> ran) & sleep 30", "echo next >> ran"].map(String::from).to_vec();
    let e = run_steps(&d, &steps).unwrap_err();
    TEST_STEP_CAP.with(|c| c.set(None));
    assert!(t.elapsed() < std::time::Duration::from_secs(5), "{:?}", t.elapsed());
    assert_eq!((e.step.as_str(), e.why.as_str()), (steps[0].as_str(), "took over 1s and was stopped"));
    std::thread::sleep(std::time::Duration::from_millis(2500));
    assert!(!dir.join("ran").exists(), "nothing it started is left running, and the next step didn't run");
    assert_eq!(cap_words(STEP_CAP), "15 minutes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_desks_own_step_caps_hold_while_its_steps_run_then_the_usual_ones() {
    // #1580: One step may run and All its steps may run are the Desk's limits, read as its steps run.
    assert_eq!((step_cap(), total_cap()), (STEP_CAP, TOTAL_CAP));
    {
        let _caps = caps_for("a desk with nothing saved");
        assert_eq!((step_cap(), total_cap()), (STEP_CAP, TOTAL_CAP));
    }
    let set = CapsFor(DESK_CAPS.with(|d| d.replace(Some((std::time::Duration::from_secs(25 * 60), std::time::Duration::from_secs(50 * 60))))));
    assert_eq!((cap_words(step_cap()), cap_words(total_cap())), ("25 minutes".into(), "50 minutes".into()));
    drop(set);
    assert_eq!((step_cap(), total_cap()), (STEP_CAP, TOTAL_CAP), "back to the usual once its run ends");
}

#[test]
fn all_the_steps_together_are_stopped_past_the_total_time() {
    let dir = std::env::temp_dir().join(format!("cue-lands-total-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    // #1707: 2s past the first step's second for a login shell to start: on a loaded Mac one took over the half second
    // a 1500ms total left it, so the second step found no time left and didn't start.
    let total = std::time::Duration::from_secs(3);
    TEST_TOTAL_CAP.with(|c| c.set(Some(total)));
    // Each step is well under its own cap; a step left running in the background counts too.
    let steps: Vec<String> = ["sleep 1", "(sleep 30) & echo started", "echo never >> ran"].map(String::from).to_vec();
    let t = std::time::Instant::now();
    let e = run_steps(&d, &steps).unwrap_err();
    TEST_TOTAL_CAP.with(|c| c.set(None));
    let took = t.elapsed();
    assert!(took >= total && took < total + std::time::Duration::from_millis(2500), "stopped at the total, not before: {took:?}");
    assert_eq!((e.step.as_str(), e.why.as_str()), (steps[1].as_str(), "was stopped: your steps took over 3s in all"));
    assert!(!dir.join("ran").exists());
    assert_eq!(cap_words(TOTAL_CAP), "30 minutes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn steps_run_with_your_login_shell() {
    let dir = std::env::temp_dir().join(format!("cue-lands-shell-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    // A pipe and a `;` in one step, as a shell reads them.
    assert!(run_steps(&d, &["echo one; echo two | tr a-z A-Z > said".to_string()]).is_ok());
    assert_eq!(std::fs::read_to_string(dir.join("said")).unwrap(), "TWO\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn steps_that_push_are_refused_everywhere_they_could_go_in() {
    for s in ["git push", "npm test && git push origin main", "git -C web push", "make; /usr/bin/git  push --force"] {
        assert_eq!(refused_steps(&[s.to_string()]).unwrap_err(), "Steps can't push; a push always asks you first", "{s}");
    }
    for s in ["git pull", "npm test", "echo push", "git status; echo git"] {
        assert!(refused_steps(&[s.to_string()]).is_ok(), "{s}");
    }
    let c = json!({});
    assert_eq!(propose(&c, "web", Place::Repo, "after", "command", &["make".into(), "git push".into()]).unwrap_err(), "Steps can't push; a push always asks you first");
    assert!(checked(&json!({ "web": { "after": "command", "after_steps": ["git push"] } })).is_err(), "nor through config");
}

#[test]
fn one_way_decides_the_check() {
    let c = json!({ "project": { "lands": { "web": { "check": "command", "check_steps": ["npm test"] }, "off": { "check": "none" } } } });
    assert_eq!(check_in(&c, "web", Place::Repo), Check::Steps(vec!["npm test".into()]));
    assert_eq!(check_in(&c, "off", Place::Cue), Check::Off, "None picked: off, Cue's own project too");
    assert_eq!(check_in(&c, "new", Place::Cue), Check::Steps(vec![APP_CHECK.into()]), "not picked: the app's own source checks its window");
    assert_eq!(check_in(&c, "new", Place::Repo), Check::Repo, "not picked elsewhere: the repository's own");
    assert_eq!(check_in(&json!({ "project": { "lands": { "p": { "check": "command" } } } }), "p", Place::Repo), Check::Repo, "no steps: as if not picked");
}

#[test]
fn the_leads_proposal_says_the_change_and_never_turns_off_the_push_ask() {
    let c = json!({ "project": { "lands": { "cue": { "at_once": 4 } } } });
    let (set, words) = propose(&c, "cue", Place::Cue, "check", "none", &[]).unwrap();
    assert_eq!(words, "check before it lands → no, land it");
    assert_eq!(set, json!({ "at_once": 4, "check": "none" }), "what you saved stays, with the change");
    let (set, words) = propose(&c, "web", Place::Repo, "after", "command", &["make deploy".into()]).unwrap();
    assert_eq!(words, "once it's on main → run my steps: make deploy");
    assert_eq!(set["after_steps"], json!(["make deploy"]));
    // A push after landing is proposed like any change; it's made only on your own words (#2097, settings_less.rs).
    assert_eq!(propose(&c, "cue", Place::Cue, "push", "after", &[]).unwrap().1, "send it to GitHub → right away");
    assert_eq!(crate::desk::one_way::settings_less::lands_less("push", "after"), Some(crate::desk::one_way::asks_less::Less::PushAfter));
    assert_eq!(crate::desk::one_way::settings_less::lands_less("push", "ask"), None);
    assert!(propose(&c, "cue", Place::Cue, "check", "command", &[]).is_err(), "your own steps need steps");
    assert!(propose(&c, "web", Place::Repo, "after", "install", &[]).is_err(), "not a choice");
    assert!(propose(&c, "web", Place::Repo, "after", "command", &app_steps()).is_err(), "the app's own steps, on its own source only");
    let (set, words) = propose(&c, "cue", Place::Cue, "after", "command", &["[Docs] make docs".into(), "[Build] app:build".into(), "[Install] app:install".into(), "[Restart] app:restart".into()]).unwrap();
    assert_eq!(words, "once it's on main → run my steps: [Docs] make docs ;; [Build] app:build ;; [Install] app:install ;; [Restart] app:restart");
    assert_eq!(set["after_steps"][0], "[Docs] make docs");
    assert_eq!(propose(&c, "cue", Place::Cue, "at once", "2", &[]).unwrap().1, "items at once → 2");
}

#[test]
fn a_step_is_named_by_its_brackets_or_by_its_command() {
    assert_eq!((step_name("[Build] npm run build"), step_run("[Build] npm run build")), ("Build", "npm run build"));
    assert_eq!((step_name("[Put in place]  ./go.sh"), step_run("[Put in place]  ./go.sh")), ("Put in place", "./go.sh"));
    assert_eq!((step_name("npm test"), step_run("npm test")), ("npm test", "npm test"));
    assert_eq!((step_name("[ -f x ] && make"), step_run("[ -f x ] && make")), ("[ -f x ] && make", "[ -f x ] && make"), "a shell test is a command");
    assert_eq!(step_name("[Empty]"), "[Empty]", "a name with nothing to run is a command");
}

#[test]
fn a_desk_saved_with_the_old_install_choice_reads_as_the_apps_steps() {
    let c = json!({ "project": { "lands": { "cue": { "after": "install", "check": "cue" }, "web": { "after": "install" } } } });
    let l = of_in(&c, "cue", Place::Cue);
    assert_eq!((l.after, l.after_steps.clone()), ("command", app_steps()));
    assert_eq!((l.app_step_name("building"), l.app_step_name("starting")), (Some("Build".into()), Some("Restart".into())));
    assert_eq!(of_in(&c, "web", Place::Repo).after, "nothing", "elsewhere it was never allowed");
    assert!(checked(&json!({ "cue": { "after": "install" } })).is_ok(), "an old setting still saves");
}

#[test]
fn a_desk_saved_with_the_old_app_check_keeps_its_steps() {
    let c = json!({ "project": { "lands": { "cue": { "check": "cue", "at_once": 2 }, "web": { "check": "cue" } } } });
    let l = of_in(&c, "cue", Place::Cue);
    assert_eq!((l.check, l.check_steps.clone(), l.at_once), ("command", vec![APP_CHECK.to_string()], 2), "the same check, as a step of its own");
    assert_eq!(check_in(&c, "cue", Place::Cue), Check::Steps(vec![APP_CHECK.into()]));
    assert_eq!(of_in(&c, "web", Place::Repo).check, "none", "elsewhere it was never allowed");
    assert!(checked(&json!({ "cue": { "check": "cue" } })).is_ok(), "an old setting still saves");
    let none = of_in(&json!({ "project": { "lands": { "cue": { "check": "none" } } } }), "cue", Place::Cue);
    assert!(none.check == "none" && none.check_steps.is_empty(), "None picked: no steps");
}

#[test]
fn the_apps_steps_go_together_last_and_only_on_its_own_source() {
    let named = vec!["[Docs] make docs".to_string(), "[Compile] app:build".into(), "[Swap] app:install".into(), "[Relaunch] app:restart".into()];
    let c = json!({ "project": { "lands": { "cue": { "after": "command", "after_steps": named } } } });
    let l = of_in(&c, "cue", Place::Cue);
    assert!(l.updates_app());
    assert_eq!(l.plain_after(), ["[Docs] make docs"], "your own steps run as it lands; the app's go with the next update");
    assert_eq!(l.app_step_name("installing"), Some("Swap".into()));
    assert_eq!(l.to_json()["after_names"], json!({ "building": "Compile", "installing": "Swap", "starting": "Relaunch" }));
    // Elsewhere they're left out.
    let web = of_in(&json!({ "project": { "lands": { "web": c["project"]["lands"]["cue"].clone() } } }), "web", Place::Repo);
    assert!(!web.updates_app());
    assert_eq!(web.after_steps, ["[Docs] make docs"]);
    // Not all three, out of order, or not last: refused.
    for bad in [vec!["app:build", "app:install"], vec!["app:install", "app:build", "app:restart"], vec!["app:build", "app:install", "app:restart", "make docs"]] {
        let bad: Vec<String> = bad.into_iter().map(String::from).collect();
        assert!(refused_app_steps(&bad, Place::Cue).is_err(), "{bad:?}");
    }
    assert!(refused_app_steps(&app_steps(), Place::Repo).is_err());
    assert!(refused_app_steps(&app_steps(), Place::Cue).is_ok());
}

#[test]
fn a_named_step_runs_its_command_and_fails_by_its_name() {
    let dir = std::env::temp_dir().join(format!("cue-lands-named-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    let e = run_steps(&d, &["[Make it] echo made > out".to_string(), "[Break] exit 2".to_string()]).unwrap_err();
    assert_eq!(e.step, "Break");
    assert_eq!(std::fs::read_to_string(dir.join("out")).unwrap(), "made\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_desk_with_no_crew_choices_saved_reads_the_defaults_and_saved_ones_hold() {
    let none = json!({});
    assert_eq!(crew_in(&none, "p"), Crew { split: "auto", back: "auto", review: "code", at_once: 3, rounds: 1 });
    let old = json!({ "project": { "lands": { "p": { "where": "copy", "at_once": 4 } } } });
    assert_eq!(crew_in(&old, "p"), Crew::default(), "saved before crew choices: the defaults, so its meaning stays");
    let c = json!({ "project": { "lands": { "p": { "crew_split": "off", "crew_back": "wait", "crew_review": "commit", "crew_at_once": 5, "crew_rounds": 0 } } } });
    assert_eq!(crew_in(&c, "p"), Crew { split: "off", back: "wait", review: "commit", at_once: 5, rounds: 0 });
    for place in [Place::Cue, Place::Repo, Place::NoRepo] {
        assert_eq!(of_in(&c, "p", place).crew.split, "off", "the folder never decides the crew");
    }
    let bad = json!({ "project": { "lands": { "p": { "crew_split": "sometimes", "crew_at_once": 12, "crew_rounds": 6 } } } });
    assert_eq!(crew_in(&bad, "p"), Crew::default(), "out of range or not a choice: the defaults");
    let set = of_in(&c, "p", Place::Repo).to_json();
    assert_eq!((set["crew_split"].as_str(), set["crew_at_once"].as_u64(), set["crew_back"].as_str(), set["crew_review"].as_str(), set["crew_rounds"].as_u64()), (Some("off"), Some(5), Some("wait"), Some("commit"), Some(0)));
}

#[test]
fn the_crew_parts_are_on_the_settings_screen_with_their_words_and_ranges() {
    let parts = |k: &str| PARTS.iter().find(|p| p.key == k).unwrap().choices.iter().map(|c| (c.key, c.label)).collect::<Vec<_>>();
    assert_eq!(parts("crew_split"), [("off", "Never"), ("auto", "When the lead decides"), ("on", "Always")]);
    assert_eq!(parts("crew_back"), [("auto", "The lead handles it"), ("wait", "Ask me")]);
    assert_eq!(parts("crew_review"), [("code", "If it changed files"), ("always", "Always"), ("never", "Never"), ("commit", "Never, Cue commits right away")]);
    let v = desk_view("crew-view-test-desk", "", "crew-view-test-desk", "");
    assert_eq!(v["crew_at_once"], json!({ "min": 1, "max": 9 }));
    assert_eq!(v["crew_rounds"], json!({ "min": 0, "max": 5 }));
    let split = v["parts"].as_array().unwrap().iter().find(|p| p["key"] == "crew_split").unwrap();
    assert_eq!(split["now"], "auto");
    assert!(split["choices"].as_array().unwrap().iter().all(|c| c["ok"] == true && c["why"] == "" && c.get("hint").is_some()));
    assert_eq!((v["set"]["crew_at_once"].as_u64(), v["set"]["crew_rounds"].as_u64()), (Some(3), Some(1)));
}

#[test]
fn crew_choices_are_checked_and_the_lead_can_propose_them() {
    assert!(checked(&json!({ "p": { "crew_split": "on", "crew_back": "wait", "crew_review": "never", "crew_at_once": 9, "crew_rounds": 0 } })).is_ok());
    assert!(checked(&json!({ "p": { "crew_split": "maybe" } })).is_err());
    assert!(checked(&json!({ "p": { "crew_review": "sometimes" } })).is_err());
    assert!(checked(&json!({ "p": { "crew_at_once": 0 } })).is_err());
    assert!(checked(&json!({ "p": { "crew_rounds": 6 } })).is_err());
    let (set, words) = propose(&json!({}), "p", Place::Repo, "crew_split", "never", &[]).unwrap();
    assert_eq!((set["crew_split"].as_str(), words.as_str()), (Some("off"), "crew members → never"));
    let (set, words) = propose(&json!({}), "p", Place::Repo, "crew review", "commit", &[]).unwrap();
    assert_eq!((set["crew_review"].as_str(), words.as_str()), (Some("commit"), "review crew work → never, Cue commits right away"));
    let (set, words) = propose(&json!({}), "p", Place::Repo, "crew rounds", "2", &[]).unwrap();
    assert_eq!((set["crew_rounds"].as_u64(), words.as_str()), (Some(2), "rounds of fixes → 2"));
    assert!(propose(&json!({}), "p", Place::Repo, "crew at once", "10", &[]).is_err());
    let line = lead_line(&of_in(&json!({}), "p", Place::Repo));
    assert!(line.contains(" · crew split: when the lead decides · crew at once: 3 · crew work back: the lead handles it · crew review: if it changed files · crew rounds: 1 · at once: 3\n"), "{line}");
}

#[test]
fn crew_choices_are_saved_with_the_rest_and_bad_ones_refused() {
    let home = std::env::temp_dir().join(format!("cue-lands-crew-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let _turn = crate::db::test_turn();
    let was = std::env::var("CUE_HOME").ok();
    std::env::set_var("CUE_HOME", &home);
    crate::config::refresh();
    let saved = save("crew-save", Place::Repo, &json!({ "where": "copy", "crew_split": "on", "crew_back": "wait", "crew_review": "always", "crew_at_once": 2, "crew_rounds": 4 }));
    let after = crew_of("crew-save");
    let refused = [
        save("crew-save", Place::Repo, &json!({ "crew_split": "sometimes" })),
        save("crew-save", Place::Repo, &json!({ "crew_at_once": 0 })),
        save("crew-save", Place::Repo, &json!({ "crew_rounds": 6 })),
        save("crew-save", Place::Repo, &json!({ "crew_rounds": "two" })),
    ];
    let kept = crew_of("crew-save");
    let round = save("crew-save", Place::Repo, &of_in(&crate::config::load(), "crew-save", Place::Repo).to_json()).map(|l| l.crew);
    match was {
        Some(v) => std::env::set_var("CUE_HOME", v),
        None => std::env::remove_var("CUE_HOME"),
    }
    crate::config::refresh();
    let _ = std::fs::remove_dir_all(&home);
    let want = Crew { split: "on", back: "wait", review: "always", at_once: 2, rounds: 4 };
    assert_eq!(saved.unwrap().crew, want);
    assert_eq!(after, want);
    let why: Vec<String> = refused.into_iter().map(|r| r.unwrap_err()).collect();
    assert_eq!(why, ["Crew members: sometimes can't be picked (not a choice)", "Crew members at once is 1 to 9", "Rounds of fixes is 0 to 5", "Rounds of fixes is 0 to 5"]);
    assert_eq!(kept, want, "a refused save changes nothing");
    assert_eq!(round, Ok(want), "the setting as shown saves back as it was");
}

/// The one table of words (#1335) as Settings gets it: each part's key, name, question, and each choice's key, label,
/// help and hint, then Who commits crew work and Deploy it. Whether a choice can be picked is the folder's, not a word.
fn words_of(parts: &[Value], crew_commit: &Value, deploy: &Value) -> Value {
    let part = |p: &Value| json!({ "key": p["key"], "label": p["label"], "ask": p["ask"], "choices": p["choices"].as_array().unwrap().iter().map(|c| json!({ "key": c["key"], "label": c["label"], "help": c["help"], "hint": c["hint"] })).collect::<Vec<_>>() });
    json!({ "parts": parts.iter().map(part).collect::<Vec<_>>(), "crew_commit": part(crew_commit), "deploy": { "key": deploy["key"], "label": deploy["label"], "help": deploy["help"] } })
}

#[test]
fn settings_the_lead_and_the_header_name_every_choice_the_same() {
    // What Settings draws (ui/lands.js reads every label, question and help from these, keeping none of its own).
    let v = desk_view("words-test-desk", "", "words-test-desk", "");
    let shown = |part: &str, key: &str| v["parts"].as_array().unwrap().iter().find(|p| p["key"] == part).and_then(|p| p["choices"].as_array().unwrap().iter().find(|c| c["key"] == key)).map(|c| c["label"].as_str().unwrap().to_string());
    for p in PARTS {
        let row = v["parts"].as_array().unwrap().iter().find(|x| x["key"] == p.key).unwrap_or_else(|| panic!("{} isn't in Settings", p.key));
        assert_eq!((row["label"].as_str(), row["ask"].as_str()), (Some(p.label), Some(p.ask)));
        // When you check is each way's (#1483): the lead reads and proposes it per way (desk/ways_tests.rs).
        if p.key == "check_first" {
            continue;
        }
        for c in p.choices {
            let window = shown(p.key, c.key).unwrap();
            // The lead's <desk> block names the choice saved with the same words.
            let mut l = defaults(Place::Repo);
            l.set(p.key, c.key);
            let lead = lead_line(&l);
            // The lead's own name for each part in that block: the key it proposes changes by.
            let key_words = match p.key {
                "waits" => "waiting items start".to_string(),
                "crew_back" => "crew work back".to_string(),
                k => k.replace('_', " "),
            };
            let said_there = format!("{key_words}: {}", said(&window));
            // Install's default (Right away) goes unsaid in the block, as its landing rules say (#1731).
            if (p.key, c.key) == ("install", "now") {
                assert!(!lead.contains("install:"), "{lead}");
            } else {
                assert!(lead.contains(&said_there), "{}/{}: Settings says {window:?}, the lead reads: {lead}", p.key, c.key);
            }
            // A change the lead proposes says the part's name and the choice as Settings does.
            // Never the lead's to pick (#1457 too): tested in lands_lead's refusal.
            if p.key == "push" && matches!(c.key, "after" | "passed") {
                continue;
            }
            let steps: Vec<String> = if c.key == "command" { vec!["make".into()] } else { vec![] };
            // Install's After the full test run passes is only for Cue's own source (#1731).
            let place = if p.key == "install" { Place::Cue } else { Place::Repo };
            let (_, words) = propose(&json!({}), "words-test-desk", place, p.key, c.key, &steps).unwrap();
            let want = if c.key == "command" { format!("{} → {}: make", said(p.label), said(&window)) } else { format!("{} → {}", said(p.label), said(&window)) };
            assert_eq!(words, want, "{}/{}", p.key, c.key);
            // And the lead may name the choice by Settings' words as well as by its key.
            if c.key != "command" {
                assert_eq!(propose(&json!({}), "words-test-desk", place, p.key, &window, &steps).map(|(s, _)| s[p.key].clone()), Ok(json!(c.key)), "{}: {window}", p.key);
            }
        }
    }
    // The Desk's header names where and how with the same words.
    let mut l = defaults(Place::Repo);
    l.how = "pr";
    assert_eq!(format!("{}, {}", short("where", l.at), short("how", l.how)), format!("{}, {}", said(&shown("where", "copy").unwrap()), said(&shown("how", "pr").unwrap())));
}

#[test]
fn the_ui_harness_fake_names_every_choice_as_the_table_does() {
    // The UI harness's fake bridge (tests/ui/fakes/settings.js) keeps a copy of the table between its markers, so the
    // window's specs see what the app sends. Any word changed on one side and not the other fails here.
    let fake = include_str!("../../../tests/ui/fakes/settings.js");
    let (start, end) = ("/* words: desk/lands_words.rs PARTS */", "/* end words */");
    let json_text = fake.split(start).nth(1).and_then(|s| s.split(end).next()).expect("the fake's words between its markers");
    let fake: Value = serde_json::from_str(json_text.trim()).expect("the fake's words are plain JSON");
    let v = desk_view("words-fake-desk", "", "words-fake-desk", "");
    let want = words_of(v["parts"].as_array().unwrap(), &v["crew_commit"], &v["deploy"]);
    let got = fake["parts"].as_array().map(|ps| words_of(ps, &fake["crew_commit"], &fake["deploy"]));
    assert!(got.as_ref() == Some(&want), "the fake's words differ from the table; paste this between its markers:\n{}", serde_json::to_string(&want).unwrap());
}

#[test]
fn a_choice_reads_small_inside_a_line_but_i_stays_i() {
    assert_eq!(said("One commit"), "one commit");
    assert_eq!(said("I commit it"), "I commit it");
    assert_eq!(said("I do"), "I do");
    assert_eq!(said("Ask me"), "ask me");
}

#[test]
fn a_desks_install_wait_is_five_minutes_unless_saved_and_only_in_range() {
    // #1550: how long a Desk's batch waits after the first item waits under Waiting to install is the Desk's own.
    let none = json!({});
    assert_eq!(of_in(&none, "p", Place::Repo).install_wait, 5);
    assert_eq!(wait::wait_ms_in(&none, "p"), 5 * 60_000, "5 minutes unless you change it");
    let c = json!({ "project": { "lands": { "p": { "install_wait": 20 }, "q": { "install_wait": 0 }, "r": { "install_wait": 500 } } } });
    assert_eq!((of_in(&c, "p", Place::Repo).install_wait, wait::wait_ms_in(&c, "p")), (20, 20 * 60_000), "a Desk's saved wait holds");
    assert_eq!(wait::wait_ms_in(&c, "q"), 0, "none: the next tick");
    assert_eq!((of_in(&c, "r", Place::Repo).install_wait, wait::wait_ms_in(&c, "r")), (5, 5 * 60_000), "out of range: the default");
    assert_eq!(wait::wait_ms_in(&c, "other"), 5 * 60_000, "one Desk's wait isn't another's");
    assert_eq!(of_in(&c, "p", Place::Repo).to_json()["install_wait"], 20, "Settings is sent it");
    assert!(checked(&json!({ "p": { "install_wait": 30 } })).is_ok());
    assert!(checked(&json!({ "p": { "install_wait": 121 } })).is_err());
    assert!(checked(&json!({ "p": { "install_wait": "5" } })).is_err());
    assert_eq!(desk_view("p", "", "p", "")["install_wait"], json!({ "min": 0, "max": 120 }));
    assert_eq!((wait::after_words(0), wait::after_words(1), wait::after_words(5)), ("right after".into(), "1 minute after".into(), "5 minutes after".into()));
}

#[test]
fn each_desk_limit_starts_at_todays_value_and_a_saved_one_holds() {
    // #1551: the numbers Cue always had, each now the Desk's own.
    let none = json!({});
    let todays = [("new_session_disk_gb", 10), ("queue_wait_min", 20), ("cold_max_k", 200), ("compact_at_k", 400), ("idle_max", 12), ("stuck_after_min", 20), ("landing_stuck_min", 15), ("step_cap_min", 15), ("steps_cap_min", 30), ("full_run_quiet_min", 30), ("full_run_limit_min", 90), ("copies_cap_gb", 30), ("copies_low_gb", 20)];
    assert_eq!(limits::ALL.iter().map(|l| (l.key, l.in_config(&none, "p"))).collect::<Vec<_>>(), todays);
    assert_eq!(crate::desk::hub::landing::health::DISK_LIMIT_GB, 10);
    assert_eq!(crate::desk::hub::turn::queue::WAIT_MS, 20 * 60_000);
    assert_eq!(crate::desk::hub::lead::run::COLD_NEW_WORK_MAX, 200_000);
    assert_eq!(crate::hub::SILENT_MS, 20 * 60_000);
    assert_eq!((STEP_CAP.as_secs(), TOTAL_CAP.as_secs()), (15 * 60, 30 * 60));
    assert_eq!((crate::desk::hub::landing::full_run_kit::QUIET_WAIT_MS, crate::desk::hub::landing::full_run_kit::MACHINE_LIMIT_MS), (30 * 60_000, 90 * 60_000));
    assert_eq!((crate::desk::hub::landing::disk::CAP_KB, crate::desk::hub::landing::disk::LOW_KB), (30 * 1024 * 1024, 20 * 1024 * 1024));
    // Each changed on one Desk: that Desk's, not another's; out of range reads as the default.
    for l in limits::ALL {
        let n = if l.max > l.default { l.default + l.by.min(l.max - l.default) } else { l.min };
        let c = json!({ "project": { "lands": { "p": { l.key: n }, "q": { l.key: l.max + 1 } } } });
        assert_eq!((l.in_config(&c, "p"), l.in_config(&c, "q"), l.in_config(&c, "other")), (n, l.default, l.default), "{}", l.key);
        assert!(checked(&json!({ "p": { l.key: n } })).is_ok(), "{}", l.key);
        assert!(checked(&json!({ "p": { l.key: l.max + 1 } })).is_err(), "{}", l.key);
        assert_eq!(limits::values_in(&c, "p")[l.key], json!(n));
    }
    // Saving: given in range, else why; not given, kept as saved.
    let mut out = Map::new();
    assert!(limits::to_save(&json!({ "stuck_after_min": 1 }), None, &mut out).unwrap_err().starts_with("Stuck after is 5 minutes to 240 minutes"));
    let mut out = Map::new();
    limits::to_save(&json!({ "stuck_after_min": 45 }), None, &mut out).unwrap();
    limits::to_save(&Value::Null, Some(&json!({ "stuck_after_min": 10, "cold_max_k": 150 })), &mut out).unwrap();
    assert_eq!(Value::Object(out), json!({ "stuck_after_min": 45, "cold_max_k": 150 }));
    // Settings is sent each row; the lead's block says the values it uses.
    assert_eq!(desk_view("p", "", "p", "")["limits"].as_array().map(Vec::len), Some(13));
    let c = json!({ "project": { "lands": { "p": { "cold_max_k": 150 } } } });
    let line = limits::lead_line_in(&c, "p");
    assert!(line.contains("fresh session cheaper from 150k; holders compact at 400k") && line.contains("a machine under 10 GB free"), "{line}");
    assert!(limits::lead_line_in(&none, "p").contains("fresh session cheaper from 200k"));
    // The lead's rules say what those words of the line do (#1853).
    for said in ["\"fresh session cheaper from\"", "\"holders compact at\""] {
        assert!(crate::desk::LEAD_SKILL.contains(said), "{said}");
    }
}
