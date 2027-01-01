//! The Desk with a second machine, end to end (#1247): one check per bug filed against it, each named `bug_<n>_…`.
//! A private hub (a World: its own CUE_HOME, never the app or your data) whose sessions on the machine start there for
//! real: Cue's own `Hosts` puts cue-host on a Linux container (tests/machines, reached over real ssh) and runs the agent
//! under it; the agent there is the tests' FakeClaude (a script that takes Cue's messages, runs git, asks, ends turns
//! as told). Sessions on this Mac are the World's stand-ins, as in every World test; their git is real.
//!
//! Ignored in the ordinary run: they need Docker, the machine image and cue-host built for Linux. scripts/test-desk-e2e.sh
//! runs them; by hand (after scripts/build-host.sh and the image step of scripts/test-machines.sh, with DOCKER_HOST and
//! DOCKER_CONFIG as that script sets them):
//!   cd src-tauri && env -u CUE_HOSTED CUE_TEST_MACHINES="linux/arm64" cargo test --lib desk_e2e:: -- --ignored --test-threads=1
//! One test at a time, one container each, removed when it ends (also on a panic), with the ssh and other processes
//! it started. `CUE_DESK_E2E_MACHINE=<ssh alias>` uses that machine instead of a container, with a scratch home folder
//! of the run's own there (testing::docker_machine): every command the test and Cue run there has HOME set to it, so
//! the machine's real home (its Claude Code settings, ~/.cue, a cue-host and sessions already running) is never read
//! or changed. At the end what ran from that folder is stopped by exact pid and the folder removed.

use super::desk_commit::{ends, item};
use super::team::git;
use crate::hosted::HostedEvent;
use crate::testing::{FakeClaude, World};
use serde_json::{json, Value};
use std::path::PathBuf;

mod rig;
mod second_machine;
mod whole_day;
mod words;
use rig::*;
pub(super) use rig::end_processes;
use words::*;

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1238_another_projects_desk_hears_nothing_of_cues_own_desk() {
    let r = Rig::new(&user_settings(None));
    let cue = named_desk(&r, "cue-own", true);
    let shop = named_desk(&r, "shop", false);
    let fake = r.agent(&FakeClaude::new().say_init().take());
    // Side by side: Cue's own Desk files items and a note; the shop's Desk files one and routes it to the machine.
    r.lead_says(&cue, "ITEM: bug | Notch dot blinks twice | you'll see: the dot blinks once | done when: a test\nITEM: task | Release zebra build | you'll see: zebra | done when: zebra");
    let cue_item = item(&r.w, &cue.project, "Notch dot blinks twice")["id"].as_str().unwrap().to_string();
    r.lead_says(&cue, &format!("NOTE: #{cue_item} | check the notch on the zebra screen"));
    let shop_item = r.route_there(&shop, "Basket total rounds wrong", "a test");
    crate::ipc::desk_send_with(r.w.hub(), &cue.project, "What's left on the notch?").unwrap();
    crate::ipc::desk_send_with(r.w.hub(), &shop.project, "What's left?").unwrap();
    r.w.settle();
    assert!(r.wait(30, |_| r.heard_there(&fake).contains(&format!("#{shop_item}"))), "rig: the shop's holder there never got its brief");
    let lead_heard = r.sent_here(&shop.lead).join("\n---\n");
    let summary = r.w.hub().desk_summary(&shop.project, &shop.lead, true).0;
    let holder_heard = r.heard_there(&fake);
    assert!(summary.contains("Basket total"), "its own item is there:\n{summary}");
    // Cue's own lead by name, and the rule to file items for the Desk controls it lacks (said to Cue's own Desk only).
    let cue_name = r.w.snapshot().session(&cue.lead)["claude_name"].as_str().unwrap_or_default().to_string();
    let own_rule = "add an ITEM for that control";
    for (what, t) in [("its lead's messages", &lead_heard), ("its lead's Desk summary", &summary), ("its holder on the machine", &holder_heard)] {
        for word in ["Notch dot", "zebra", "notch", "cue-own", "cue-desk", "(Cue Desk)", "install.sh", "#952", own_rule] {
            assert!(!t.contains(word), "{word:?} of Cue's own Desk reached {what} on the shop Desk:\n{t}");
        }
        assert!(cue_name.is_empty() || !t.contains(&cue_name), "Cue's own lead {cue_name} named to {what} on the shop Desk:\n{t}");
    }
    let cue_summary = r.w.hub().desk_summary(&cue.project, &cue.lead, true).0;
    assert!(cue_summary.contains(own_rule) && cue_summary.contains("Notch dot"), "Cue's own Desk lost its own rule or items:\n{cue_summary}");
}

// ---- #1239 (fixed) -------------------------------------------------------------------------------------------------

/// The permission mode Claude Code itself says it runs in, in its first line (system/init) as cue-host there kept it,
/// once that's there (the session's command line with it, while it runs).
fn init_mode(r: &Rig, sid: &str) -> Option<(String, String)> {
    let q = crate::machines::shq;
    let log = r.m.run(&format!("cat $HOME/.cue/host/b-*/sessions/{s}/log.1.jsonl $HOME/.cue/host/b-*/sessions/{s}/log.jsonl 2>/dev/null; true", s = q(sid)));
    let mode = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|rec| rec["out"].as_str().and_then(|o| serde_json::from_str::<Value>(o.trim()).ok())).find(|v| v["type"] == "system" && v["subtype"] == "init")?["permissionMode"].as_str()?.to_string();
    let line = r.m.run(&format!("ps -ww -eo args | grep -F -- {} | grep -v grep; true", q(&format!("--session-id {sid}"))));
    Some((mode, line))
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1239_sessions_on_the_machine_follow_its_own_dont_ask_setting() {
    // Claude Code itself on the machine (not the stand-in): its own settings say "auto"; no account (the key is a dud:
    // it says its mode in its first line, before any call to the model).
    let r = Rig::new(&user_settings(Some("auto")));
    r.m.run(&format!("rm -f {root}/bin/claude && printf 'export ANTHROPIC_API_KEY=x DISABLE_AUTOUPDATER=1 CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1\\n' > {root}/env && mkdir -p {root}/code/plain", root = crate::machines::shq(&r.root)));
    assert!(r.m.run("command -v claude; claude --version 2>&1; true").contains("Claude Code"), "rig: no Claude Code on the machine (an image made from an older tests/machines/setup.sh?)");
    let folder = format!("{}/code/plain", r.root);
    let start = |perm: &str, name: &str| -> String {
        let opts = crate::hub::StartOpts { hosted: true, perm: perm.into(), machine: r.m.name.clone(), trust: true, ..Default::default() };
        let s = crate::hub::start_session_with(r.w.hub(), "claude", &folder, "hello", name, &opts).unwrap_or_else(|e| panic!("rig: + New on the machine: {e}"));
        s["session_id"].as_str().unwrap().to_string()
    };
    let ran = |sid: &str| -> (String, String) {
        let mut got = None;
        assert!(r.wait(90, |_| { got = init_mode(&r, sid); got.is_some() }), "rig: Claude Code on the machine never said its first line for {sid}");
        got.unwrap()
    };
    // + New with Ask, on the machine whose own Claude Code says auto: it runs in auto, as it would started there.
    let ask = start("ask", "e2e-ask");
    let (mode, line) = ran(&ask);
    let transcript = r.m.run(&format!("cat $HOME/.claude/projects/*/{ask}.jsonl 2>/dev/null; true"));
    assert!(
        mode == "auto" && !line.contains("--permission-mode"),
        "a session started with Ask on the machine ran in {mode:?}, not its own settings' \"auto\" (its command line there: {line})\nits transcript there: {transcript}"
    );
    assert!(!transcript.contains("\"permissionMode\":\"default\""), "the machine's transcript has it in default: {transcript}");
    // A mode you pick still goes as picked.
    let plan = start("plan", "e2e-plan");
    assert_eq!(ran(&plan).0, "plan", "Plan picked in + New, on the machine");
    // A machine whose settings name no mode: Ask is Claude Code's own default there.
    r.settings(&user_settings(None));
    let plain = start("ask", "e2e-plain");
    assert_eq!(ran(&plain).0, "default", "Ask on a machine with no default mode of its own");
}

// ---- #1240 (fixed) ------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1240_a_job_routed_to_a_named_session_stays_there() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    // This Mac's folders all held; the machine ticked for the Desk with room: the share-out could move it there.
    let top = git(&p.dir, &["rev-parse", "--show-toplevel"]).trim().to_string();
    r.w.hub().desk_hold_copies(&top, &[1, 2, 3]);
    r.w.hub().desk_lands_set(&p.project, &json!({ "machines": ["", r.m.name], "machine_folders": { r.m.name.as_str(): p.there }, "machine_at_once": { r.m.name.as_str(): 1 } })).unwrap();
    r.lead_says(&p, "ITEM: bug | Header jumps | you'll see: it stays put | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    let id = item(&r.w, &p.project, "Header jumps")["id"].as_str().unwrap().to_string();
    r.run_on(6);
    // Given time (for real: a start there takes seconds) to start one on the machine or move it, it doesn't.
    let moved = r.wait(15, |w| {
        r.run_on(1);
        !r.launched_there().is_empty() || item(w, &p.project, "Header jumps")["holder"]["sid"].as_str() != Some(p.teams.as_str())
    });
    let it = item(&r.w, &p.project, "Header jumps");
    assert!(!moved, "#{id}, routed to cue-teams by name, was moved or started on the machine: {it}\n{:?}", r.launched_there());
    assert_eq!(it["holder"]["sid"].as_str(), Some(p.teams.as_str()), "#{id}, routed to cue-teams by name, left it: {it}");
    assert!(r.launched_there().is_empty(), "a session was started on the machine for #{id}: {:?}", r.launched_there());
    assert!(!r.sent_here(&p.teams).iter().any(|t| t.contains(&format!("#{id}")) && t.contains("moved to a new session")), "cue-teams was told #{id} moved");
}

// ---- #1241 (fixed) -------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1241_an_item_moved_to_another_session_stops_and_tells_its_old_holder() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    // The holder there works on (its turn doesn't end) until Cue stops it, then takes what it's told.
    let fake = r.agent(&FakeClaude::new().say_init().take().wait_for(r#""subtype":"interrupt""#).finish_sh("Stopped.").take());
    let id = r.route_there(&p, "Header jumps", "it stays put");
    
    assert!(r.wait(30, |_| r.heard_there(&fake).contains(&format!("#{id}"))), "rig: the holder there never got its brief");
    // At work on it as Cue shows it (its taking the brief comes back over ssh a moment after it read it).
    let holder = item(&r.w, &p.project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    assert!(r.wait(30, |w| w.snapshot().session(&holder)["state"] == "working"), "rig: Cue never showed the holder there at work: {}", r.w.snapshot().session(&holder));
    let briefs = r.heard_there(&fake).matches(&format!("#{id}")).count();
    // Moved to cue-teams here while the one there is mid-turn.
    r.lead_says(&p, &format!("ROUTE: #{id} -> cue-teams | why: it knows the header"));
    r.run_on(3);
    let it = item(&r.w, &p.project, "Header jumps");
    assert_eq!(it["holder"]["sid"].as_str(), Some(p.teams.as_str()), "rig: the move wasn't made: {it}");
    let stopped = r.wait(30, |_| r.heard_there(&fake).contains(r#""subtype":"interrupt""#));
    let told = r.wait(if stopped { 30 } else { 1 }, |_| r.heard_there(&fake).matches(&format!("#{id}")).count() > briefs);
    assert!(
        stopped && told,
        "#{id} moved to cue-teams, but its old holder on the machine was {} and {}: two sessions on one item\nthe item when moved: {it}\nwhat it heard: {}",
        if stopped { "stopped" } else { "never stopped" },
        if told { "told" } else { "never told" },
        r.heard_there(&fake)
    );
}

// ---- #1242 (fixed) -------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1242_an_item_after_a_check_only_item_starts_once_that_one_is_done() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    // The plan is made on the machine: its holder there writes it in the chat (no code) and says DONE for the item it
    // was given (the number read from its own brief), once the item after it is filed (`go` there: as a plan takes a
    // while, the lead files what waits on it first).
    let go = format!("{}/go", r.root);
    let fake = r.agent(&FakeClaude::new().say_init().take().run(&format!("while [ ! -e {g} ]; do sleep 0.2; done", g = crate::machines::shq(&go))).finish_sh(r"The plan: keep the header fixed.\nDONE: $(grep -o \#[0-9][0-9]* $DIR/input | head -1)"));
    let plan = r.route_there(&p, "Plan: header layout", "a plan in the chat. No code changes");
    let launch = r.launched_there().into_iter().last().unwrap();
    assert!(launch.machine == r.m.name && launch.cwd.starts_with(&p.there), "rig: started elsewhere: {} in {}", launch.machine, launch.cwd);
    r.lead_says(&p, &format!("ITEM: bug | Header jumps | you'll see: it stays put | done when: it stays put\nROUTE: #new -> new | after: #{plan} | why: once the plan is agreed"));
    assert_eq!(item(&r.w, &p.project, "Plan: header layout")["state"], "working", "rig: the plan was done before the item after it was filed");
    r.m.run(&format!("touch {}", crate::machines::shq(&go)));
    let to_check = r.wait(60, |w| {
        r.run_on(1);
        item(w, &p.project, "Plan: header layout")["state"] == "to_check"
    });
    assert!(
        to_check,
        "rig: the plan on the machine never went to check: {}\nits holder there heard: {}\nits files there: {}\ncue-host's log of it: {}",
        item(&r.w, &p.project, "Plan: header layout"),
        r.heard_there(&fake),
        r.m.run(&format!("ls -la {fake}/*/; ps -ef | grep -v grep | grep -F {fake}; true")),
        r.m.run(&format!("ls -la $HOME/.cue/host/b-*/sessions/{s}/; tail -c 3000 $HOME/.cue/host/b-*/sessions/{s}/log*.jsonl; true", s = launch.session_id))
    );
    let started = r.wait(30, |w| {
        r.run_on(1);
        let it = item(w, &p.project, "Header jumps");
        it["holder"]["sid"].as_str().is_some() && it["state"] == "working"
    });
    let it = item(&r.w, &p.project, "Header jumps");
    assert!(
        started,
        "#{} waits on #{plan}, a plan done on the machine that changed nothing and is to check, and hasn't started before Looks right: {it}\n#{plan}: {}\nits folder there: {}",
        it["id"].as_str().unwrap_or(""),
        item(&r.w, &p.project, "Plan: header layout"),
        r.m.run(&format!("cd {} && git status --porcelain --ignored && git log --oneline -2; true", crate::machines::shq(&launch.cwd)))
    );
    // One that changed files (here, you commit them) still waits for Looks right, which lands them.
    let (mac_plan, footer) = ("Header code", "Footer jumps");
    crate::desk::lands::save(&p.project, crate::desk::lands::Place::Repo, &json!({ "where": "shared", "how": "owner" })).unwrap();
    r.lead_says(&p, &format!("ITEM: bug | {mac_plan} | you'll see: it stays put | done when: it stays put\nROUTE: #new -> cue-teams | why: it knows the header"));
    let first = item(&r.w, &p.project, mac_plan)["id"].as_str().unwrap().to_string();
    r.lead_says(&p, &format!("ITEM: bug | {footer} | you'll see: it stays put | done when: it stays put\nROUTE: #new -> new | after: #{first} | why: after it"));
    std::fs::write(p.dir.join("a.txt"), "its work\n").unwrap();
    super::desk_commit::log_edit(&r.w, &p.teams, &p.dir.join("a.txt"));
    ends(&r.w, &p.teams, &format!("Fixed.\nDONE: #{first}"));
    r.run_on(5);
    assert_eq!(item(&r.w, &p.project, mac_plan)["state"], "to_check", "rig: #{first} didn't go to check");
    let f = item(&r.w, &p.project, footer);
    assert_eq!(f["state"], "queued", "#{} started before #{first}'s files were landed (Looks right): {f}", f["id"]);
    r.w.hub().desk_looks_right(&first).unwrap();
    let started = r.wait(30, |w| {
        r.run_on(1);
        let f = item(w, &p.project, footer);
        f["holder"]["sid"].as_str().is_some() && f["state"] == "working"
    });
    let f = item(&r.w, &p.project, footer);
    assert!(started, "#{} didn't start after #{first}'s Looks right: {f}", f["id"]);
}

/// The same, with the plan already to check when the item after it is filed: it starts at once.
#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1242_an_item_filed_after_a_check_only_item_already_waiting_for_your_check_starts_at_once() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    // The plan is made on the machine: its holder there writes it in the chat (no code) and says DONE for its item.
    let fake = r.agent(&FakeClaude::new().say_init().take().finish_sh(r"The plan: keep the header fixed.\nDONE: $(grep -o \#[0-9][0-9]* $DIR/input | head -1)"));
    let plan = r.route_there(&p, "Plan: header layout", "a plan in the chat. No code changes");
    let launch = r.launched_there().into_iter().last().unwrap();
    assert!(launch.machine == r.m.name && launch.cwd.starts_with(&p.there), "rig: started elsewhere: {} in {}", launch.machine, launch.cwd);
    let to_check = r.wait(60, |w| {
        r.run_on(1);
        item(w, &p.project, "Plan: header layout")["state"] == "to_check"
    });
    assert!(to_check, "rig: the plan on the machine never went to check: {}\nits holder there heard: {}", item(&r.w, &p.project, "Plan: header layout"), r.heard_there(&fake));
    // Only now is the item after it filed.
    r.lead_says(&p, &format!("ITEM: bug | Header jumps | you'll see: it stays put | done when: it stays put\nROUTE: #new -> new | after: #{plan} | why: once the plan is agreed"));
    let started = r.wait(30, |w| {
        r.run_on(1);
        let it = item(w, &p.project, "Header jumps");
        it["holder"]["sid"].as_str().is_some() && it["state"] == "working"
    });
    let it = item(&r.w, &p.project, "Header jumps");
    assert!(
        started,
        "#{} filed after #{plan}, a plan done on the machine that changed nothing and was already to check, hasn't started before Looks right: {it}\n#{plan}: {}\nits folder there: {}",
        it["id"].as_str().unwrap_or(""),
        item(&r.w, &p.project, "Plan: header layout"),
        r.m.run(&format!("cd {} && git status --porcelain --ignored && git log --oneline -2; true", crate::machines::shq(&launch.cwd)))
    );
}

// ---- #1243 (fixed) -------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1243_a_route_to_a_session_whose_item_waits_for_your_check_starts_at_once() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    r.lead_says(&p, "ITEM: task | Plan: header layout | you'll see: a plan to read | done when: a plan in the chat. No code changes\nROUTE: #new -> cue-teams | why: it knows the header");
    let plan = item(&r.w, &p.project, "Plan: header layout")["id"].as_str().unwrap().to_string();
    ends(&r.w, &p.teams, &format!("The plan: keep the header fixed.\nDONE: #{plan}"));
    r.run_on(2);
    assert_eq!(item(&r.w, &p.project, "Plan: header layout")["state"].as_str(), Some("to_check"), "rig: the plan didn't go to check");
    // cue-teams' only item waits for your check; the lead gives it the next job.
    r.lead_says(&p, "ITEM: bug | Header jumps | you'll see: it stays put | done when: it stays put\nROUTE: #new -> cue-teams | why: it wrote the plan");
    r.run_on(60);
    let it = item(&r.w, &p.project, "Header jumps");
    assert!(it["holder"]["sid"].as_str().is_some() && it["state"] == "working", "a minute after the route, #{} still waits behind #{plan} (to check), not started on cue-teams or a fresh session: {it}", it["id"].as_str().unwrap_or(""));
}

// ---- #1244 (fixed) -------------------------------------------------------------------------------------------------

/// `sid` holding `title` (#`id`) stops partway: two turns, each on what it was sent, end with no DONE; the lead hears
/// it stopped.
fn stops_partway(r: &Rig, p: &Proj, sid: &str, id: &str, title: &str) {
    for _ in 0..2 {
        r.w.advance(1000);
        r.w.hosted_says(sid, HostedEvent::Taken { text: title.into() });
        r.w.advance(1000);
        ends(&r.w, sid, "I looked at it: the first half is done.");
    }
    r.w.advance(1000);
    r.w.settle();
    assert!(r.sent_here(&p.lead).iter().any(|t| t.contains(&format!("#{id} ({title}) stopped"))), "rig: the lead never heard #{id} stopped: {:?}", r.sent_here(&p.lead));
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1244_the_lead_can_close_drop_or_route_an_item_whose_holder_stopped() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    let one = r.mate(&p, "one");
    let two = r.mate(&p, "two");
    let route = |title: &str, who: &str| -> String {
        r.lead_says(&p, &format!("ITEM: bug | {title} | you'll see: it stays put | done when: it stays put\nROUTE: #new -> {who} | why: free"));
        let it = item(&r.w, &p.project, title);
        it["id"].as_str().unwrap_or_else(|| panic!("rig: no {title}: {it}")).to_string()
    };
    // Its work committed (naming it, after it was filed): the lead's DONE closes it, and its session is told.
    let a = route("Header jumps", "one");
    assert_eq!(item(&r.w, &p.project, "Header jumps")["holder"]["sid"].as_str(), Some(one.as_str()), "rig: not with one");
    stops_partway(&r, &p, &one, &a, "Header jumps");
    let created = r.w.hub().read(|st| st.desk.item(&a).unwrap().created);
    std::fs::write(p.dir.join("a.txt"), "stays put\n").unwrap();
    git(&p.dir, &["add", "-f", "a.txt"]);
    let o = std::process::Command::new(crate::safe_git::git_bin())
        .arg("-C")
        .arg(&p.dir)
        .args(["commit", "-q", "-m", &format!("Header stays put (#{a})")])
        .env("GIT_COMMITTER_DATE", format!("@{} +0000", created + 60))
        .env("GIT_AUTHOR_DATE", format!("@{} +0000", created + 60))
        .output()
        .unwrap();
    assert!(o.status.success(), "rig: {}", String::from_utf8_lossy(&o.stderr));
    r.lead_says(&p, &format!("Its work is in.\nDONE: #{a}"));
    r.run_on(2);
    let it = item(&r.w, &p.project, "Header jumps");
    assert_eq!(it["state"], "done", "the lead's DONE on #{a}, its holder stopped and its work committed, didn't close it: {it}\nthe lead was told: {:?}", r.sent_here(&p.lead).last());
    assert!(r.sent_here(&one).iter().any(|t| t.contains(&format!("Desk item #{a} is closed"))), "#{a}'s stopped session was never told it's closed: {:?}", r.sent_here(&one));
    // Nothing of it committed: the lead's DONE says how to settle it; its DROP takes it off and frees the session.
    let b = route("Footer jumps", "two");
    stops_partway(&r, &p, &two, &b, "Footer jumps");
    r.lead_says(&p, &format!("DONE: #{b}"));
    r.run_on(2);
    let told = r.sent_here(&p.lead);
    assert!(
        told.iter().any(|t| t.contains(&format!("Desk item #{b} not closed")) && t.contains(&format!("ROUTE: #{b} -> ")) && t.contains(&format!("DROP: #{b} | why:"))),
        "the lead's DONE on #{b}, nothing committed, didn't say how to settle it: {:?}",
        told.last()
    );
    r.lead_says(&p, &format!("DROP: #{b} | why: not needed now"));
    r.run_on(2);
    assert!(r.sent_here(&two).iter().any(|t| t.contains(&format!("Desk item #{b} was dropped: stop work on it"))), "#{b}'s stopped session was never told to stop: {:?}", r.sent_here(&two));
    let c = route("Menu jumps", "two");
    r.run_on(3);
    let it = item(&r.w, &p.project, "Menu jumps");
    assert!(it["holder"]["sid"].as_str() == Some(two.as_str()) && it["state"] == "working", "after #{b}'s DROP, #{c} routed to its session didn't start there: {it}");
}

// ---- #1245 (fixed) ------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1245_a_one_commit_item_on_a_branch_lands_with_no_clash_for_files_it_never_touched() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    r.w.hub().set_setting("project.never", json!({ p.project.as_str(): ["sekrit"] })).unwrap();
    // The Desk lands on my-work. As its remote has it, two commits on from main, pushed from elsewhere (the project's
    // other clone); here, another session's unpushed commit (a flagged word in a file the item never touches).
    let side = p.dir.join("there");
    git(&side, &["switch", "-q", "-c", "my-work"]);
    for f in ["b.txt", "shared.txt"] {
        std::fs::write(side.join(f), "pushed from elsewhere\n").unwrap();
        git(&side, &["add", "-f", f]);
        git(&side, &["commit", "-q", "-m", &format!("pushed {f}")]);
    }
    git(&side, &["push", "-q", "origin", "my-work"]);
    let theirs = git(&side, &["rev-parse", "HEAD"]);
    git(&p.dir, &["switch", "-q", "-c", "my-work"]);
    std::fs::write(p.dir.join("plan.md"), "the sekrit plan\n").unwrap();
    git(&p.dir, &["add", "-f", "plan.md"]);
    git(&p.dir, &["commit", "-q", "-m", "another session's unpushed plan"]);
    git(&p.dir, &["switch", "-q", "main"]);
    crate::desk::lands::save(&p.project, crate::desk::lands::Place::Repo, &json!({ "where": "copy", "how": "squash", "onto": "my-work" })).unwrap();
    r.lead_says(&p, "ITEM: bug | Header jumps | you'll see: it stays put | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    r.run_on(2);
    let it = item(&r.w, &p.project, "Header jumps");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("rig: no copy: {it}")));
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), theirs, "rig: #{id}'s copy wasn't cut from the branch as its remote has it: {it}");
    // Later: a change to shared.txt pushed, and the branch here brought up to it (merged with its unpushed commit).
    std::fs::write(side.join("shared.txt"), "a newer line\n").unwrap();
    git(&side, &["add", "-f", "shared.txt"]);
    git(&side, &["commit", "-q", "-m", "a later pushed change"]);
    git(&side, &["push", "-q", "origin", "my-work"]);
    git(&side, &["fetch", "-q", &p.dir.to_string_lossy(), "my-work"]);
    git(&side, &["merge", "-q", "--no-edit", "FETCH_HEAD"]);
    let tip = git(&side, &["rev-parse", "HEAD"]);
    git(&p.dir, &["fetch", "-q", &side.to_string_lossy(), "my-work"]);
    git(&p.dir, &["branch", "-f", "my-work", tip.trim()]);
    // Its holder brings its copy up to the branch (as a clash tells it to), then commits one change on top of it.
    git(&copy, &["merge", "-q", "--ff-only", "my-work"]);
    std::fs::write(copy.join("shared.txt"), "a newer line\nand its own\n").unwrap();
    git(&copy, &["add", "-f", "shared.txt"]);
    git(&copy, &["commit", "-q", "-m", "header stays put"]);
    ends(&r.w, &p.teams, &format!("Fixed.\nDONE: #{id}"));
    r.run_on(10);
    let it = item(&r.w, &p.project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["committed_on"].as_str()), (Some("to_check"), Some("my-work")), "#{id}, one commit on top of my-work, didn't land there: {it}");
    assert_eq!(git(&p.dir, &["rev-parse", "my-work~1"]), tip, "not one commit on top of the branch");
    assert_eq!(git(&p.dir, &["diff", "--name-only", "my-work~1", "my-work"]).trim(), "shared.txt", "more than its own change landed");
    assert_eq!(git(&p.dir, &["show", "my-work:shared.txt"]), "a newer line\nand its own\n");
    for f in ["plan.md", "b.txt", "sekrit"] {
        assert!(!it.to_string().contains(f), "#{id} flagged or clashed for {f:?}, which it never touched: {it}");
    }
}

// ---- #1246 (fixed) -------------------------------------------------------------------------------------------------

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1246_a_machines_first_desk_session_gets_the_allowed_commands_or_a_note_of_whats_missing() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    // What sessions here are allowed to run (this Mac's own project settings, not in the repository), and a secret.
    std::fs::create_dir_all(p.dir.join(".claude")).unwrap();
    let secret = "sk-test-not-for-the-machine";
    std::fs::write(p.dir.join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make build:*)", "Bash(scripts/check.sh:*)"] }, "env": { "API_TOKEN": secret } }).to_string()).unwrap();
    let fake = r.agent(&FakeClaude::new().say_init().take().bash_unless_settings_allow("r1", "make build").finish_sh("Built it."));
    let id = r.route_there(&p, "Build breaks", "it builds");
    assert!(r.wait(30, |_| !r.left_there(&fake, "asked").is_empty()), "rig: the holder there never reached its command");
    let asked = r.left_there(&fake, "asked").trim() == "yes";
    let shown = [r.w.hub().desk_summary(&p.project, &p.lead, true).0, r.sent_here(&p.lead).join("\n"), item(&r.w, &p.project, "Build breaks").to_string()].join("\n");
    let noted = shown.contains("make build") && shown.contains("scripts/check.sh");
    assert!(
        !asked || noted,
        "#{id}: the first session on the machine asked to run `make build`, allowed here, and nothing told you which allowed commands the machine lacks\nits launch line there: {}\nits --settings: {}",
        r.left_there(&fake, "args"),
        r.left_there(&fake, "flag-settings")
    );
    // Nothing secret got there: not in a file there, not on the agent's launch line, not in what it was sent.
    let leaked = r.m.run(&format!("grep -rl {} ~/.claude ~/code 2>/dev/null; true", crate::machines::shq(secret)));
    let (args, heard) = (r.left_there(&fake, "args"), r.heard_there(&fake));
    assert!(leaked.trim().is_empty() && !args.contains(secret) && !heard.contains(secret) && !args.contains("API_TOKEN"), "a secret from this Mac's settings reached the machine: {leaked}");
    // When the rules went with the session, the plain rule went, without the settings' env block.
    if !asked {
        let rules = [r.left_there(&fake, "flag-settings"), r.left_there(&fake, "allowed-tools"), r.m.run(&format!("cat {}/.claude/settings*.json 2>/dev/null; true", p.there))].join("\n");
        assert!(rules.contains("Bash(make build:*)") && !rules.contains("\"env\""), "the machine got its allow rules in another form, or with the env block: {rules}");
    }
}

// ---- #1258 (fixed) -------------------------------------------------------------------------------------------------
#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1258_a_new_desk_starts_calm_and_the_leads_changes_apply_with_undo() {
    let r = Rig::new(&user_settings(None));
    let w = &r.w;
    // The lead runs on the machine. Its first turn says the opening Cue gave it word for word (whatever its wording)
    // and sets the deploy it was told New Desk found (only the line Cue gave it, read from what it heard); its second
    // notes Cue's "Done:" for that deploy, saved at once (#1747: a turn of its own, as its process there runs on between
    // turns); its third answers your "What are these"; its fourth makes the changes you ask for; after that it notes
    // what it's told.
    let deploy = "fly deploy";
    let (go, free) = (format!("{}/go", r.root), format!("{}/free", r.root));
    let until = |file: &str| format!("while [ ! -e {} ]; do sleep 0.1; done", crate::machines::shq(file));
    let mut fake = FakeClaude::new()
        .say_init()
        .take()
        .run(&format!(r#"grep -o 'nothing before or after them:\\n\\n[^"]*' "$DIR/input" | head -1 | sed -e 's/^nothing before or after them:\\n\\n//' -e 's/\\n\\nThis project runs .*//' -e 's/\\n\\nLANDS: .*//' -e 's/\\n\\nThey .*//' -e 's/\\n\\nCue shows a card .*//' > "$DIR/first"; grep -o 'LANDS: after -> command | steps: {deploy}[^\\"]*' "$DIR/input" | head -1 > "$DIR/lands""#))
        .finish_sh(r"$(cat $DIR/first)\n$(cat $DIR/lands)")
        .take()
        .finish_sh("Noted.")
        .take()
        .finish_sh("They are how this Desk runs.")
        .take()
        .run(&until(&go))
        .finish_sh(r"On it.\nLANDS: at once -> 2 | why: the user asked\nLANDS: model -> opus | why: the user asked\nLANDS: push -> ask | why: the user asked");
    // Your next words, read the moment those changes are made: it's on them until `free` is there, so what Cue tells it
    // of the three meanwhile is kept and goes as one message, every time (by chance before #2121, when it was slow).
    fake = fake.take().run(&until(&free)).finish_sh("You're welcome.");
    for _ in 0..8 {
        fake = fake.take().finish_sh("Noted.");
    }
    let fake = r.agent(&fake);
    // A project cloned on the machine, made a Desk there as New Desk makes one: its look found a build to check with
    // and a deploy that runs after each change lands.
    let dir = w.home().join("calm");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Makefile"), "build:\n\ttrue\n").unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "T"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start"]);
    let bare = w.home().join("calm.git");
    git(&dir, &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(&dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(&dir, &["push", "-q", "-u", "origin", "main"]);
    let there = r.clone_there(&dir, &bare, "calm");
    let found = json!({ "check": "command", "check_steps": ["[build] make build"], "after": "command", "after_steps": [deploy] });
    let d = crate::desk::hub::lead::desk_start_on_lands(w.hub(), &r.m.name, &there, true, Some("Calm"), crate::hosted::Agent::Claude, None, Some(&found)).unwrap_or_else(|e| panic!("New Desk on the machine refused: {e}"));
    let (project, lead) = (d["id"].as_str().unwrap().to_string(), d["sid"].as_str().unwrap().to_string());
    assert!(r.launched_there().iter().any(|l| l.session_id == lead), "rig: the lead didn't start on the machine: {:?}", r.launched_there());
    let view = |w: &World| super::desk::desk(w, &project);
    let lands_cards = |w: &World| -> Vec<Value> { w.snapshot().cards().into_iter().filter(|c| !c["tool_input"]["desk_lands"].is_null()).cloned().collect() };
    // What's asked of you: every card but the one a session shows when its turn ends ("waiting"). The lead's reply to
    // your own messages here puts one up, as any reply to you does, and its later quiet turns on Cue's "Done:" or your
    // Undo leave that one as it was (#1770: they add none); it asks nothing.
    let asked = |w: &World| -> Vec<Value> { w.snapshot().cards().into_iter().filter(|c| c["kind"] != "waiting").cloned().collect() };

    // 1. Calm from the start: New Desk's setting saved before the lead starts, nothing going to GitHub and the deploy
    // left for the lead to set; the lead hears, as its first words to say, Cue's own lines on how the Desk runs.
    let set = view(w)["lands"]["set"].clone();
    assert_eq!((set["check"].clone(), set["check_steps"].clone()), (json!("command"), json!(["[build] make build"])), "New Desk's check not saved before the lead started: {set}");
    assert_eq!((set["push"].clone(), set["after"].clone()), (json!("never"), json!("nothing")), "a new Desk sends work off this Mac before you said so: {set}");
    let first = crate::desk::plain::first_message(&w.hub().read(|st| st.desk.name_of(&project).to_string()));
    // How it runs is the settings card under those words (#1314), from the setting saved.
    let card = view(w)["card"]["rows"].clone();
    assert!(card.as_array().is_some_and(|r| r.iter().any(|r| r["key"] == "push" && r["v"] == "Never")), "the new Desk's card doesn't say nothing goes to GitHub: {card}");
    let heard_first = r.wait(60, |_| !texts_there(&r, &fake).is_empty());
    let hello = texts_there(&r, &fake).into_iter().next().unwrap_or_default();
    assert!(heard_first, "the lead on the machine heard nothing");
    assert!(hello.contains(&format!("word for word, nothing before or after them:\n\n{first}")), "the new lead isn't told to open with how the Desk runs, word for word:\n{hello}");
    assert!(hello.contains(&format!("LANDS: after -> command | steps: {deploy}")), "the lead isn't told to set the deploy New Desk found:\n{hello}");
    // Its first turn sets the deploy: saved at once (#1747), and nothing is asked of you.
    let saved = r.wait(60, |w| view(w)["lands"]["set"]["after"] == json!("command"));
    assert!(saved, "the found deploy, set by the lead, isn't saved: {}\nthe lead heard: {:?}", view(w), texts_there(&r, &fake));
    assert_eq!(view(w)["lands"]["set"]["after_steps"], json!([deploy]));
    assert!(asked(w).is_empty(), "a new Desk asked you something: {:?}", asked(w));
    // The lead's first reply, as the Desk shows it, is in plain words: no setting's raw name or value.
    let replies: Vec<String> = w.snapshot().thread(&lead).into_iter().filter(|(role, _)| role == "agent").map(|(_, t)| t).collect();
    let reply = replies.first().cloned().unwrap_or_else(|| panic!("rig: no reply of the lead's in its chat: {:?}", w.snapshot().thread(&lead)));
    assert!(reply.contains('\n') && !reply.contains("\\n"), "rig: the stand-in's reply has no real line breaks: {reply:?}");
    let shown = as_the_desk_shows(&reply);
    assert!(shown.contains(&first), "the new lead's first message, as the Desk shows it, isn't Cue's hello, whole:\nwanted: {first:?}\nshown: {shown:?}");
    let raw = raw_setting_names(&shown);
    assert!(raw.is_empty(), "the new Desk's first lead reply shows raw setting names {raw:?}:\n{shown}");

    // What you asked first on a new Desk, about its three settings lines: "What are these". A real lead (a model)
    // answered with the raw settings ("where: own copy", "push: never", "at once: 3", "New sessions start on: opus").
    // A stand-in can't write a model's words, so this checks what Cue gives the lead up to that turn (every message it
    // heard, and its launch line with its rules): no raw `name: value` setting lines to repeat, unless it's also given
    // the settings in plain words, the three lines Settings shows (desk/plain.rs lines).
    crate::ipc::desk_send_with(w.hub(), &project, "What are these").unwrap();
    // Its answer, not its note of the deploy's "Done:" before it.
    let answered = r.wait(60, |w| w.snapshot().thread(&lead).into_iter().any(|(role, t)| role == "agent" && t.contains("They are how this Desk runs.")));
    let heard = texts_there(&r, &fake);
    assert!(answered && heard.iter().any(|t| t.contains("What are these")), "rig: the lead didn't hear and answer \"What are these\": {heard:?}");
    let upto = heard.iter().position(|t| t.contains("What are these")).map(|i| heard[..=i].join("\n\n")).unwrap_or_default();
    // The lines the lead writes itself (Cue hides them from you) aren't settings given to repeat.
    let given: String = upto.lines().filter(|l| !l.trim_start().starts_with("LANDS:")).collect::<Vec<_>>().join("\n");
    let start = r.left_there(&fake, "args");
    let c = crate::config::load();
    let workspace = w.hub().read(|st| st.desk.project_of(&project).to_string());
    let plain = crate::desk::plain::lines(&crate::desk::lands::of_in(&c, &project, crate::desk::lands::Place::Repo), "", &crate::desk::one_way::kinds_in(&c, &workspace));
    let start_given: String = start.lines().filter(|l| !l.trim_start().starts_with("LANDS:")).collect::<Vec<_>>().join("\n");
    let mut raw_given = setting_lines_given(&given);
    raw_given.extend(setting_lines_given(&start_given));
    raw_given.sort();
    raw_given.dedup();
    let plain_given = plain.iter().all(|l| upto.contains(l.as_str()) || start.contains(l.as_str()));
    // Or told to say them in plain words: a sentence naming the settings and plain words with a word for saying them
    // (describe, explain, put, tell…), not one about the user asking in plain words.
    let all = format!("{upto}\n{start}").to_ascii_lowercase();
    let plainly = ["plain words", "plain language", "plain english", "own words"];
    let saying = ["describe", "explain", "repeat", "say", "put", "tell", "answer", "give", "write", "summari", "translate", "rephrase", "show", "talk"];
    let told_plain = all.split(['.', '\n']).any(|t| t.contains("setting") && plainly.iter().any(|p| t.contains(p)) && saying.iter().any(|v| t.contains(v)));
    assert!(raw_given.is_empty() || plain_given || told_plain, "asked \"What are these\", the lead is handed the Desk's settings as raw lines to repeat {raw_given:?}, not in plain words ({plain:?}) nor told to say them in plain words:\n{given}\nits start: {start}");

    // 2. The lead's changes apply at once, nothing asked, one that sends work to GitHub too (#1747); the lead is told,
    // and Undo puts back each one's value from before, the others kept.
    let (at_once, model) = (view(w)["lands"]["set"]["at_once"].clone(), view(w)["model"].clone());
    crate::ipc::desk_send_with(w.hub(), &project, "Run two at once, use Opus, and ask me before pushing to GitHub.").unwrap();
    assert!(r.wait(30, |_| texts_there(&r, &fake).iter().any(|t| t.contains("Run two at once"))), "rig: the lead never read what you asked");
    crate::ipc::desk_send_with(w.hub(), &project, "Thanks!").unwrap();
    r.m.run(&format!("touch {}", crate::machines::shq(&go)));
    // It has made them and is on your thanks before Cue tells it anything (`settle`, in `wait`, does).
    crate::testing::until("the lead to go on to your thanks", || w.machines.as_ref().unwrap().told(&lead).taken.iter().any(|t| t.contains("Thanks!")));
    let applied = r.wait(60, |w| view(w)["lands"]["set"]["at_once"] == json!(2) && view(w)["model"] == json!("opus") && view(w)["lands"]["set"]["push"] == json!("ask"));
    assert!(applied, "the lead's changes weren't applied at once: {}\ncards: {:?}\nthe lead heard: {:?}\nits chat: {:?}", view(w), lands_cards(w), texts_there(&r, &fake), w.snapshot().thread(&lead));
    assert!(lands_cards(w).is_empty(), "a change was asked: {:?}", lands_cards(w));
    r.m.run(&format!("touch {}", crate::machines::shq(&free)));
    // Each told once, wherever it stands in a message: kept together, they came as one.
    let words = ["items at once → 2", "model for new sessions → Opus", "send it to GitHub → ask me"];
    let heard = |w: &str| notices(&texts_there(&r, &fake), &format!("Done: {w}"));
    assert!(r.wait(30, |_| words.iter().all(|w| !heard(w).is_empty())), "the lead wasn't told each change is done: {:?}", texts_there(&r, &fake));
    let together = texts_there(&r, &fake).into_iter().filter(|t| words.iter().all(|w| t.contains(&format!("Done: {w}")))).count();
    assert_eq!(together, 1, "rig: a busy lead's three notices didn't come as one message: {:?}", texts_there(&r, &fake));
    let change = |w: &str| -> String {
        let told = heard(w);
        assert_eq!(told.len(), 1, "the lead is told {w:?} is done once: {:?}", texts_there(&r, &fake));
        told[0].split("(change ").nth(1).and_then(|s| s.split(')').next()).unwrap().to_string()
    };
    let [two, opus, push] = words.map(change);
    let offered: Vec<String> = serde_json::from_value(view(w)["lands_undo"].clone()).unwrap_or_default();
    for id in [&two, &opus, &push] {
        assert!(offered.contains(id), "Undo isn't offered on each change: {offered:?}");
    }
    w.hub().desk_lands_undo(&project, &two).unwrap_or_else(|e| panic!("Undo refused: {e}"));
    w.hub().desk_lands_undo(&project, &opus).unwrap_or_else(|e| panic!("Undo refused: {e}"));
    w.settle();
    assert_eq!((view(w)["lands"]["set"]["at_once"].clone(), view(w)["model"].clone()), (at_once, model), "Undo didn't put back what was there: {}", view(w));
    assert!(!view(w)["lands_undo"].as_array().is_some_and(|a| a.contains(&json!(two)) || a.contains(&json!(opus))), "Undo still offered once undone");
    assert!(r.wait(30, |_| notices(&texts_there(&r, &fake), "The user undid: items at once → 2").len() == 1), "the lead wasn't told of the Undo: {:?}", texts_there(&r, &fake));

    // 3. The push and the deploy stay as the lead set them, each with its own Undo.
    let set = view(w)["lands"]["set"].clone();
    assert_eq!((set["push"].clone(), set["after"].clone(), set["after_steps"].clone()), (json!("ask"), json!("command"), json!([deploy])), "the lead's other changes not kept: {set}");
    w.hub().desk_lands_undo(&project, &push).unwrap_or_else(|e| panic!("Undo refused: {e}"));
    assert_eq!(view(w)["lands"]["set"]["push"], "never", "the push not undone");
    assert_eq!(view(w)["lands"]["set"]["after"], "command", "the deploy kept");
    assert!(asked(w).is_empty(), "something asked of you: {:?}", asked(w));
}

// ---- #1270 (fixed) -------------------------------------------------------------------------------------------------

/// Session `sid`'s pending cards, as the window has them.
fn cards_of(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().cards_of(sid).into_iter().cloned().collect()
}

/// A tool call of the stand-in at `fake` there (`label`, a `pre_tool_use` step) that Cue holds for your answer: its
/// card, once it's on `sid`; your no sent, and what the hook then gave Claude Code there.
fn asked_and_said_no(r: &Rig, fake: &str, sid: &str, label: &str, what: &str) -> (Value, String) {
    let mut card = None;
    let shown = r.wait(60, |w| {
        card = cards_of(w, sid).into_iter().find(|c| c.to_string().contains(what));
        card.is_some() || !r.left_there(fake, &format!("ran-{label}")).is_empty()
    });
    let card = card.unwrap_or_else(|| {
        panic!("`{what}` wasn't held for your answer (shown: {shown}); the hook there gave: {:?}, its log: {}", r.left_there(fake, &format!("out-{label}")), r.m.run("cat ~/.cue/hook.log 2>/dev/null; true"))
    });
    r.w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "deny" }));
    assert!(r.wait(30, |_| !r.left_there(fake, &format!("ran-{label}")).is_empty()), "the hook there never got your no to `{what}`");
    (card, r.left_there(fake, &format!("out-{label}")))
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1270_an_item_routed_to_another_repository_on_the_machine_follows_its_desks_ask_me_before() {
    // Cue's real hook path on the machine: its setup puts `cue-hook guard claude` in Claude Code's PreToolUse there and
    // the watcher relays ~/.cue/in to the hub's socket. The stand-in agent there runs those hooks before each Bash call
    // as Claude Code does (pre_tool_use): no model is reachable there to make the call itself.
    let r = Rig::new(&user_settings(None));
    let web = named_desk(&r, "web", false);
    let shop = named_desk(&r, "shop", false);
    let _hooked = r.hook_up();
    // The item's Desk doesn't ask before deleting files; the second repository's own Desk does. (A named Desk's id
    // isn't its project: Ask me before is kept by project.)
    let project_of = |desk: &str| r.w.hub().read(|st| st.desk.project_of(desk).to_string());
    let (web_project, shop_project) = (project_of(&web.project), project_of(&shop.project));
    assert_ne!(web_project, shop_project);
    r.w.hub().ask_before_set(&web_project, Some(&["main".into(), "release".into()])).unwrap();
    r.w.hub().ask_before_set(&shop_project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    r.w.settle();
    let fake = r.agent(&FakeClaude::new().say_init().take().run(&pre_tool_use("rm", "rm -rf ./build")).run(&pre_tool_use("push", "git push origin main")).finish_sh("Cleaned the build.").run("echo > \"$DIR/ended\""));
    let title = "Old build files linger";
    let shop_dir = std::fs::canonicalize(&shop.dir).unwrap();
    r.lead_says(
        &web,
        &format!(
            "ITEM: bug | {title} | you'll see: no old build | done when: it's clean\nROUTE: #new -> new | repo: {} | on: {} | in: {} | why: its code is there",
            shop_dir.display(),
            r.m.name,
            shop.there
        ),
    );
    let it = item(&r.w, &web.project, title);
    let id = it["id"].as_str().unwrap().to_string();
    let started = r.wait(60, |w| {
        let it = item(w, &web.project, title);
        it["holder"]["sid"].as_str().is_some_and(|h| r.launched_there().iter().any(|l| l.session_id == h))
    });
    assert!(started, "rig: #{id} never started on the machine: {}", item(&r.w, &web.project, title));
    let h = item(&r.w, &web.project, title)["holder"]["sid"].as_str().unwrap().to_string();
    let cwd = r.w.hub().read(|st| st.sessions.get(&h).map(|s| s.origin.cwd.clone())).unwrap_or_default();
    // The bug's ground: the holder's folder is the second repository's clone there, whose project is the one that
    // asks before deleting (what the check went by before #1270).
    assert!(cwd.starts_with(&shop.there), "rig: #{id}'s holder isn't in the second repository's clone there: {cwd}");
    assert_eq!(crate::model::project_at(&cwd, &r.m.name), shop_project, "rig: the holder's folder there isn't the second repository's project");
    // Its delete: through the hook to Cue and back, not asked.
    let mut early = None;
    let ran = r.wait(60, |w| {
        early = cards_of(w, &h).into_iter().find(|c| c.to_string().contains("rm -rf"));
        early.is_some() || !r.left_there(&fake, "ran-rm").is_empty()
    });
    if let Some(card) = &early {
        r.w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "deny" }));
    }
    assert!(early.is_none(), "#{id}, its Desk not asking before deleting, was asked before `rm -rf ./build` by the second repository's setting: {}", early.unwrap());
    assert!(
        ran,
        "rig: the holder there never ran its hooks before `rm -rf ./build`\nits stand-in there: {}\nCue's machines.log: {}",
        r.m.run(&format!("cd {} && for f in */*; do echo \"== $f\"; cat \"$f\"; done; echo == hook.log; cat ~/.cue/hook.log; ls ~/.cue/in ~/.cue/out; true", crate::machines::shq(&fake))),
        std::fs::read_to_string(r.w.home().join("machines.log")).unwrap_or_default()
    );
    assert!(r.left_there(&fake, "out-rm").trim().is_empty(), "the hook stopped `rm -rf ./build`: {}", r.left_there(&fake, "out-rm"));
    let heard = std::fs::read_to_string(r.w.home().join("machines.log")).unwrap_or_default();
    assert!(heard.contains(&format!(" guard {h} ")), "rig: Cue never heard the holder's tool call from the machine's hook: {heard}");
    // A push to main still waits on you.
    let (_, out) = asked_and_said_no(&r, &fake, &h, "push", "git push origin main");
    assert!(out.contains("\"deny\""), "the hook there didn't stop the push on your no: {out}");
    // A session of the second repository there on no item: its own Desk's setting, asked before deleting. Its stand-in
    // is placed once the holder's turn has ended (placing renames a new script in, never rewrites the running one).
    assert!(r.wait(30, |_| !r.left_there(&fake, "ended").is_empty()), "rig: the holder there never ended its turn");
    let own_fake = r.agent(&FakeClaude::new().say_init().take().run(&pre_tool_use("rm", "rm -rf ./app")).finish_sh("Done."));
    let opts = crate::hub::StartOpts { hosted: true, perm: "ask".into(), machine: r.m.name.clone(), trust: true, ..Default::default() };
    let own = crate::hub::start_session_with(r.w.hub(), "claude", &shop.there, "hello", "e2e-own", &opts).unwrap_or_else(|e| panic!("rig: + New on the machine: {e}"));
    let own = own["session_id"].as_str().unwrap().to_string();
    let (card, out) = asked_and_said_no(&r, &own_fake, &own, "rm", "rm -rf ./app");
    assert!(out.contains("\"deny\""), "the hook there didn't stop the delete on your no: {out} (card: {card})");
}

// ---- #1499 (Try first and Open preview on the machine) -------------------------------------------------------------

/// Its holder there, given an item: works in the copy Cue made for it, on its branch there (desk/<id>, already checked
/// out, as its brief says: it makes no branch of its own), starts its app on `port` (node, left running), and says
/// PREVIEW, DONE naming its branch and commit, and its CHECK line.
fn works_and_previews(port: u16) -> FakeClaude {
    let app = format!("require('http').createServer((q,s)=>s.end('hi')).listen({port})");
    let work = format!(
        "grep -o '#[0-9][0-9]*' \"$DIR/input\" | head -1 | tr -d '#' > \"$DIR/id\"; ID=$(cat \"$DIR/id\"); test \"$(git branch --show-current)\" = desk/$ID && echo its work > a.txt && git add -f a.txt && git commit -q -m 'header stays put' && (setsid nohup node -e \"{app}\" >/dev/null 2>&1 &); sleep 1"
    );
    FakeClaude::new().say_init().take().run(&work).finish_sh(&format!(
        r"It runs.\nPREVIEW: #$(cat $DIR/id) {port}\nDONE: #$(cat $DIR/id) | branch: desk/$(cat $DIR/id) | commit: $(git rev-parse HEAD)\nCHECK: #$(cat $DIR/id) | Nothing to try: the header's place only shows in its tests"
    ))
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn bug_1499_try_first_on_an_item_held_on_the_machine_waits_opens_its_preview_then_lands_and_lets_it_go() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    let lands = json!({ "where": "copy", "how": "squash", "check": "command", "check_steps": ["[Check] test -f a.txt"], "way_check_first": true });
    crate::desk::lands::save(&p.project, crate::desk::lands::Place::Repo, &lands).unwrap();
    let port = 41730 + (std::process::id() % 1000) as u16;
    let fake = r.agent(&works_and_previews(port));
    let id = r.route_there(&p, "Header jumps", "it stays put");
    let waits = r.wait(90, |w| {
        r.run_on(1);
        item(w, &p.project, "Header jumps")["finish"]["step"] == "try"
    });
    let it = item(&r.w, &p.project, "Header jumps");
    assert!(waits, "#{id}, done on the machine on a way that checks first, never waited for you to try it: {it}\nheard there: {}\nran there: {}", r.heard_there(&fake), r.left_there(&fake, "ran"));
    assert!(!git(&p.dir, &["log", "--format=%s", "main"]).contains(&format!("(#{id})")), "#{id} landed before your Looks right");
    assert_eq!(it["preview"], json!([port]), "its PREVIEW: line wasn't kept: {it}");
    // Before landing: carried here over the machine's link, its app answering.
    let pv = r.w.hub().desk_preview(&id).unwrap_or_else(|e| panic!("Open preview on #{id} while it waits to try: {e}"));
    let url = pv["url"].as_str().unwrap_or("").to_string();
    assert_eq!(pv["answering"].as_bool(), Some(true), "the machine's app doesn't answer here: {pv}");
    assert!(super::desk_preview::page(&url).ends_with("hi"), "not the machine's app at {url}");
    // Looks right lands it; done, the carried port is let go.
    r.w.hub().desk_looks_right(&id).unwrap();
    let done = r.wait(60, |w| {
        r.run_on(1);
        item(w, &p.project, "Header jumps")["state"] == "done"
    });
    assert!(done, "#{id} not done after your Looks right: {}", item(&r.w, &p.project, "Header jumps"));
    assert_eq!(git(&p.dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&p.dir, &["show", "main:a.txt"]), "its work\n");
    r.w.hub().desk_preview_tick();
    let here: u16 = url.trim_start_matches("http://localhost:").trim_end_matches('/').parse().unwrap();
    let gone = r.wait(15, |_| std::net::TcpStream::connect(("127.0.0.1", here)).is_err());
    assert!(gone, "the carried port {here} is still open here after #{id} was done");
    assert_eq!(r.w.hub().desk_preview(&id).unwrap()["ports"], json!([]));
}
