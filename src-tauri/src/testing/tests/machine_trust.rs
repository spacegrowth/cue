//! Claude Code's trust of a folder on a machine (#1196): a session Cue starts there in a folder Claude Code there
//! doesn't trust brings one card, Trust marks it trusted in the machine's ~/.claude.json (nothing restarts), and Not
//! now is kept for that folder.

use crate::machines;
use crate::testing::{until, FakeSsh, World, RUNS_IT};
use serde_json::{json, Value};

/// A World, machine `host` played by a FakeSsh, and folder `app` there (on this Mac, as the fake machine's are).
fn on_machine(host: &str) -> (World, FakeSsh, std::path::PathBuf) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, RUNS_IT);
    machines::add(host, "").unwrap();
    let app = ssh.dir().join("app");
    std::fs::create_dir_all(&app).unwrap();
    (w, ssh, std::fs::canonicalize(&app).unwrap())
}

/// Session `sid` started on `host` in `dir`, and Cue's look at its folder there.
fn start(w: &World, host: &str, sid: &str, dir: &std::path::Path) {
    w.session(sid).claude().hosted().on_machine(host).in_folder(dir).started();
    let origin = w.hub().session_origin(sid).unwrap();
    w.hub().machine_trust_check(&origin);
}

fn trust_card(w: &World, sid: &str) -> Option<Value> {
    w.snapshot().cards_of(sid).into_iter().find(|c| c["tool_input"]["machine_trust"].is_object()).cloned()
}

fn pick(w: &World, card: &Value, label: &str) {
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    let d = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: label })), ..Default::default() };
    assert!(w.hub().respond(card["id"].as_str().unwrap(), d));
    w.settle();
}

#[test]
fn an_untrusted_folder_on_a_machine_is_asked_once_and_trust_marks_it_trusted_there() {
    let (w, ssh, app) = on_machine("trustbox");
    let config = ssh.home("trustbox").join(".claude.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, r#"{"theme":"dark","projects":{"/elsewhere":{"hasTrustDialogAccepted":true}}}"#).unwrap();
    start(&w, "trustbox", "t1", &app);
    let card = trust_card(&w, "t1").expect("a card: Claude Code there doesn't trust the folder");
    assert_eq!(card["tool_input"]["questions"][0]["question"], "Trust this folder on trustbox?");
    let labels: Vec<_> = card["tool_input"]["questions"][0]["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect();
    assert_eq!(labels, ["Trust", "Not now"]);
    // A second session there meanwhile: the same card, not another.
    start(&w, "trustbox", "t2", &app);
    assert!(trust_card(&w, "t2").is_none(), "asked once");
    let launches = w.hub().read(|st| st.sessions.state("t1"));
    pick(&w, &card, "Trust");
    assert!(trust_card(&w, "t1").is_none(), "answered");
    let real = app.to_string_lossy().into_owned();
    until("the folder is trusted on the machine", || {
        std::fs::read_to_string(&config).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["projects"][&real]["hasTrustDialogAccepted"] == true)
    });
    let now: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    assert_eq!(now["theme"], "dark", "the rest of its settings kept");
    assert_eq!(now["projects"]["/elsewhere"]["hasTrustDialogAccepted"], true);
    assert_eq!(w.hub().read(|st| st.sessions.state("t1")), launches, "the session goes on as it was: nothing restarts");
    // Its next session there isn't asked.
    start(&w, "trustbox", "t3", &app);
    assert!(trust_card(&w, "t3").is_none());
}

#[test]
fn not_now_is_kept_for_the_folder_and_a_trusted_folder_is_never_asked() {
    let (w, ssh, app) = on_machine("laterbox");
    start(&w, "laterbox", "l1", &app);
    let card = trust_card(&w, "l1").expect("no config there: never trusted");
    pick(&w, &card, "Not now");
    assert!(!ssh.home("laterbox").join(".claude.json").exists(), "nothing written there");
    start(&w, "laterbox", "l2", &app);
    assert!(trust_card(&w, "l2").is_none(), "Not now kept for the folder");
    // Another folder on the same machine, trusted itself: not asked. One with only a folder above it trusted is:
    // Claude Code run headless doesn't take that (#1197).
    let other = app.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let other_s = other.to_string_lossy().into_owned();
    std::fs::write(ssh.home("laterbox").join(".claude.json"), json!({ "projects": { other_s: { "hasTrustDialogAccepted": true } } }).to_string()).unwrap();
    start(&w, "laterbox", "l3", &other);
    assert!(trust_card(&w, "l3").is_none());
    let below = other.join("below");
    std::fs::create_dir_all(&below).unwrap();
    start(&w, "laterbox", "l4", &below);
    assert!(trust_card(&w, "l4").is_some(), "a folder above it trusted doesn't count");
}

/// #1197: a session in a Desk copy (a git worktree) of a project. Claude Code keeps trust for it under the project's
/// main folder, so the copy's own path marked trusted (what Cue wrote before) leaves the project's allow rules ignored
/// and a plain `git status` asking every time. Cue asks about the main folder, and Trust marks that one.
#[test]
fn a_desk_copys_trust_is_its_projects_main_folders() {
    let (w, ssh, app) = on_machine("copybox");
    let git = |dir: &std::path::Path, args: &[&str]| {
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(["-c", "commit.gpgsign=false", "-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    git(&app, &["init", "-q"]);
    git(&app, &["commit", "-q", "--allow-empty", "-m", "x"]);
    let copy = app.join(".claude/worktrees/desk-1");
    git(&app, &["worktree", "add", "-q", &copy.to_string_lossy(), "-b", "desk/1"]);
    let copy = std::fs::canonicalize(&copy).unwrap();
    let (main, copy_s) = (app.to_string_lossy().into_owned(), copy.to_string_lossy().into_owned());
    let config = ssh.home("copybox").join(".claude.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, json!({ "projects": { copy_s.clone(): { "hasTrustDialogAccepted": true } } }).to_string()).unwrap();
    start(&w, "copybox", "c1", &copy);
    let card = trust_card(&w, "c1").expect("only the copy is marked: Claude Code there still ignores the allow rules");
    assert_eq!(card["tool_input"]["machine_trust"]["dir"], main.as_str(), "asked about the main folder");
    // Another copy's session meanwhile: the same card.
    start(&w, "copybox", "c2", &copy);
    assert!(trust_card(&w, "c2").is_none(), "one card for the project");
    pick(&w, &card, "Trust");
    let trusted = |dir: &str| std::fs::read_to_string(&config).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["projects"][dir]["hasTrustDialogAccepted"] == true);
    until("the main folder is trusted on the machine", || trusted(&main));
    start(&w, "copybox", "c3", &copy);
    assert!(trust_card(&w, "c3").is_none(), "trusted where Claude Code looks: not asked again");
}

/// #1246: a Claude Code session on a machine starts with the commands you allowed on this Mac (here, your own
/// ~/.claude/settings.json), safe ones only; one on this Mac gets nothing extra (its settings are read there already).
#[test]
fn a_session_on_a_machine_starts_with_the_commands_you_allowed_here_without_private_paths() {
    let (w, _ssh, app) = on_machine("rulesbox");
    let mine = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".claude");
    std::fs::create_dir_all(&mine).unwrap();
    let file = mine.join("settings.json");
    std::fs::write(&file, json!({ "permissions": { "allow": ["Bash(cargo test *)", "Read(//Users/someone/**)", "Bash(git status *)"] } }).to_string()).unwrap();
    let allowed = |args: &[String]| -> Option<Value> {
        let i = args.iter().position(|a| a == "--settings")?;
        serde_json::from_str::<Value>(&args[i + 1]).ok().map(|v| v["permissions"]["allow"].clone())
    };
    w.session("R1").claude().hosted().on_machine("rulesbox").in_folder(&app).started();
    let o = w.hub().session_origin("R1").unwrap();
    w.hub().resume_hosted_as(&o).unwrap();
    let there = w.hosted.launched().last().unwrap().args.clone();
    let here_dir = w.home().join("here");
    std::fs::create_dir_all(&here_dir).unwrap();
    w.session("R2").claude().hosted().in_folder(&here_dir).started();
    let o = w.hub().session_origin("R2").unwrap();
    w.hub().resume_hosted_as(&o).unwrap();
    let here = w.hosted.launched().last().unwrap().args.clone();
    let _ = std::fs::remove_file(&file);
    assert_eq!(allowed(&there), Some(json!(["Bash(cargo test *)", "Bash(git status *)"])), "{there:?}");
    assert_eq!(allowed(&here), None, "{here:?}");
}

/// #1257: the project's allowed commands follow a Desk's session to a machine whose folder for it has another name than
/// this Mac's: found by the item's Desk, on a start Cue passes them to (`rules_from`) and on a restart alike.
#[test]
fn a_desk_items_session_gets_its_projects_allowed_commands_where_the_folder_is_named_otherwise() {
    let (w, ssh, _) = on_machine("renamebox");
    let (_, project) = super::desk::holder(&w);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    std::fs::create_dir_all(std::path::Path::new(&here).join(".claude")).unwrap();
    let local = std::path::Path::new(&here).join(".claude/settings.local.json");
    std::fs::write(&local, json!({ "permissions": { "allow": ["Bash(make check)", "Read(//Users/someone/**)"] } }).to_string()).unwrap();
    let there = ssh.dir().join("renamed-elsewhere");
    std::fs::create_dir_all(&there).unwrap();
    assert_ne!(there.file_name(), std::path::Path::new(&here).file_name());
    let allowed = |args: &[String]| -> Value {
        let i = args.iter().position(|a| a == "--settings").unwrap_or_else(|| panic!("no settings in {args:?}"));
        serde_json::from_str::<Value>(&args[i + 1]).unwrap()["permissions"]["allow"].clone()
    };
    // A start for the item, as the Desk makes it: its Desk's folder named.
    let opts = crate::hub::StartOpts { machine: "renamebox".into(), trust: true, rules_from: here.clone(), ..Default::default() };
    let r = crate::hub::start_hosted(w.hub(), crate::hosted::Agent::Claude, &there.to_string_lossy(), "", "renamed", &opts, &[]).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    assert_eq!(allowed(&w.hosted.launched().last().unwrap().args), json!(["Bash(make check)"]));
    // Started again once it holds the item: found by the item's Desk, not the folder's name there.
    let item = w.hub().desk_add(&project, "bug", "Header", "", None).unwrap();
    w.hub().write(|st| st.desk.item_mut(&item.id).unwrap().holder = Some(crate::desk::Holder { kind: "session".into(), sid: sid.clone(), name: "renamed".into(), ..Default::default() }));
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!(w.hub().rules_folder(&o).as_deref(), Some(here.as_str()));
    w.hub().resume_hosted_as(&o).unwrap();
    let _ = std::fs::remove_file(&local);
    assert_eq!(allowed(&w.hosted.launched().last().unwrap().args), json!(["Bash(make check)"]));
}

/// #1480: a machine's folder and trust are kept with it. Trusted, Claude Code starts in that folder or one inside it
/// without Cue's "Trust this folder?" and is marked trusted there without a card; a folder outside it is still asked,
/// also one that only reaches outside through `..`.
#[test]
fn a_folder_inside_the_one_you_trust_on_a_machine_starts_without_asking() {
    let (w, ssh, app) = on_machine("trustedbox");
    let inside = app.join("api");
    let outside = app.parent().unwrap().join("elsewhere");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let start = |dir: &std::path::Path| {
        let opts = crate::hub::StartOpts { machine: "trustedbox".into(), ..Default::default() };
        crate::hub::start_hosted(w.hub(), crate::hosted::Agent::Claude, &dir.to_string_lossy(), "", "", &opts, &[])
    };
    let asked = |r: Result<Value, String>| r.err().is_some_and(|e| e.starts_with(crate::hub::UNTRUSTED));
    assert!(asked(start(&inside)), "no trust set: asked");
    let changes = machines::settings::Changes { folder: Some(format!("{}/", app.to_string_lossy())), trust: Some(true), ..Default::default() };
    machines::settings::update("trustedbox", &changes).unwrap();
    let kept = machines::get("trustedbox").unwrap();
    assert_eq!((kept.folder.as_str(), kept.trust), (app.to_str().unwrap(), true), "saved with the machine, without its trailing /");
    let r = start(&inside).expect("inside the folder you trust: no question");
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    w.hub().machine_trust_check(&w.hub().session_origin(&sid).unwrap());
    assert!(trust_card(&w, &sid).is_none(), "no card either");
    let config = ssh.home("trustedbox").join(".claude.json");
    let real = inside.to_string_lossy().into_owned();
    until("marked trusted there", || std::fs::read_to_string(&config).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["projects"][&real]["hasTrustDialogAccepted"] == true));
    assert!(asked(start(&outside)), "outside it: asked");
    assert!(asked(start(&inside.join("../../elsewhere"))), "out through ..: asked");
    machines::settings::update("trustedbox", &machines::settings::Changes { trust: Some(false), ..Default::default() }).unwrap();
    let inner = inside.join("deeper");
    std::fs::create_dir_all(&inner).unwrap();
    assert!(asked(start(&inner)), "trust switched off: asked again");
    let added = machines::settings::add_with("other-box", "", &machines::settings::Changes { label: Some(" Other ".into()), folder: Some("~/code".into()), trust: Some(true), host: None }).unwrap();
    assert_eq!((added.label.as_str(), added.folder.as_str(), added.trust), ("Other", "~/code", true), "set as it's added");
}

/// A Desk holder whose turn ended asking you (deciding) says DONE: with only Cue's Trust card open it isn't at work, so
/// its DONE goes ahead (its item finishing); with an ask of its own open, or a Desk card, it is, and the DONE is held.
#[test]
fn a_holders_done_goes_ahead_with_only_cues_trust_card_open_and_is_held_behind_its_own_ask_or_a_desk_card() {
    use crate::desk::{DeskItem, Holder};
    let w = World::new();
    // Holder "h" deciding on item "1" with the cards `cards` open (Cue's Trust card, its own question, a Desk card).
    let done_with = |cards: &[&str]| {
        w.hub().write(|st| {
            let origin = crate::model::Origin { session_id: "h".into(), machine: "box".into(), harness: "claude".into(), ..Default::default() };
            st.sessions.mark(&origin, "deciding", None);
            st.items.retain(|i| i.origin.session_id != "h");
            st.desk.run.done_held.remove("h");
            st.desk.items.retain(|i| i.id != "1");
            st.desk.items.push(DeskItem { id: "1".into(), title: "Footer".into(), state: "working".into(), holder: Some(Holder { kind: "session".into(), sid: "h".into(), ..Default::default() }), ..Default::default() });
            for (n, card) in cards.iter().enumerate() {
                let input = if *card == "trust" { json!({ "questions": [], "machine_trust": { "machine": "box", "dir": "/srv/app" } }) } else { json!({ "questions": [] }) };
                let it: crate::model::Item = serde_json::from_value(json!({
                    "id": format!("c{n}"), "kind": "question", "session_id": "h", "project": "", "tool_name": "AskUserQuestion", "tool_input": input,
                    "suggestions": null, "context": [], "message": "", "created_ms": 1, "status": "pending", "outcome": "", "resolved_ms": null, "desk": *card == "desk",
                }))
                .unwrap();
                st.items.push(it);
            }
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            crate::desk::hub::turn::heard::holder_said(st, "h", "Fixed.\nDONE: #1", false, crate::clock::now_ms(), &mut fx);
            (st.desk.item("1").map(|i| i.state.clone()).unwrap_or_default(), st.desk.run.done_held.contains_key("h"))
        })
    };
    assert_eq!(done_with(&["trust"]), ("finishing".to_string(), false), "only Cue's Trust card open: its DONE goes ahead");
    assert_eq!(done_with(&["trust", "own"]), ("working".to_string(), true), "its own ask open too: at work, its DONE held");
    assert_eq!(done_with(&["desk"]), ("working".to_string(), true), "a Desk card open: at work, its DONE held");
}
