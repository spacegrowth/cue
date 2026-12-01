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
    // Another folder on the same machine, trusted under a folder above it: not asked.
    let other = app.parent().unwrap().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let above = app.parent().unwrap().to_string_lossy().into_owned();
    std::fs::write(ssh.home("laterbox").join(".claude.json"), json!({ "projects": { above: { "hasTrustDialogAccepted": true } } }).to_string()).unwrap();
    start(&w, "laterbox", "l3", &other);
    assert!(trust_card(&w, "l3").is_none());
}
