//! One short day with a session on the machine (#2100): an item worked there, asked about, answered, landed here, sent
//! back, landed again and done. The other checks each take one step of it; none lands the machine's work twice over.

use super::*;

/// Its holder there: asks once, then at each message after commits one more file on the item's branch and says DONE.
fn asks_then_works_twice() -> FakeClaude {
    let note = "grep -o '#[0-9][0-9]*' \"$DIR/input\" | head -1 | tr -d '#' > \"$DIR/id\"";
    let work = |f: &str| format!("echo {f} > {f}.txt && git add -f {f}.txt && git commit -q -m {f}");
    let done = r"Fixed.\nDONE: #$(cat $DIR/id) | branch: desk/$(cat $DIR/id) | commit: $(git rev-parse HEAD)\nCHECK: #$(cat $DIR/id) | Nothing to try: tests show it works";
    FakeClaude::new().say_init().take().run(note).finish_sh(r"I found it.\n\nShould it stay on small screens too?")
        .take().run(&work("first")).finish_sh(done)
        .take().run(&work("second")).finish_sh(done)
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh (DOCKER_HOST and DOCKER_CONFIG as scripts/test-machines.sh sets them: your docker context's socket, e.g. unix://$HOME/.colima/default/docker.sock, and a folder whose config.json is {})"]
fn a_whole_day_with_a_session_on_the_machine() {
    let r = Rig::new(&user_settings(None));
    let p = r.desk();
    crate::desk::lands::save(&p.project, crate::desk::lands::Place::Repo, &json!({ "where": "copy", "how": "squash" })).unwrap();
    let fake = r.agent(&asks_then_works_twice());
    let id = r.route_there(&p, "Header jumps", "it stays put");
    let until = |state: &str, what: &str| {
        let ok = r.wait(90, |w| {
            r.run_on(1);
            item(w, &p.project, "Header jumps")["state"] == state
        });
        assert!(ok, "#{id} {what}: {}\nheard there: {}\nran there: {}", item(&r.w, &p.project, "Header jumps"), r.heard_there(&fake), r.left_there(&fake, "ran"));
    };
    let act = |act: &str, text: &str| {
        r.w.hub().desk_item_act(&id, act, text).unwrap_or_else(|e| panic!("{act} on #{id} refused: {e}: {}", item(&r.w, &p.project, "Header jumps")));
        r.w.settle();
    };
    let on_main = || git(&p.dir, &["log", "--reverse", "--format=%s", "main"]).lines().filter(|l| l.contains(&format!("(#{id})"))).count();
    until("needs_you", "its question there never waited on you");
    act("note", "Yes, on small screens too");
    until("to_check", "answered, never landed here");
    assert_eq!(r.heard_there(&fake).matches("Yes, on small screens too").count(), 1, "your answer reached it once");
    assert_eq!((git(&p.dir, &["show", "main:first.txt"]).as_str(), on_main()), ("first\n", 1), "its work on main here, once");
    act("send_back", "It still jumps on a slow page");
    let twice = r.wait(90, |_| {
        r.run_on(1);
        on_main() == 2
    });
    assert!(twice, "sent back, its second go never landed: {}\nran there: {}", item(&r.w, &p.project, "Header jumps"), r.left_there(&fake, "ran"));
    assert_eq!(git(&p.dir, &["show", "--name-only", "--format=", "main"]).trim(), "second.txt", "only what it added since");
    until("to_check", "landed twice, not to check");
    r.w.hub().desk_looks_right(&id).unwrap();
    until("done", "Looks right didn't close it");
}
