//! #2045 case 11 (#2051): a terminal Codex on another machine asks a permission there while Cue isn't watching. The
//! hook leaves that as "asked" (machines/hooks/scripts.rs), and once Cue hears it, the session asks you: not working.

use crate::testing::World;
use serde_json::json;

#[test]
fn a_codex_on_a_machine_asking_in_its_terminal_isnt_shown_working_once_cue_hears_it() {
    let w = World::new();
    let a = w.session("cx2051").codex().on_machine("box2051");
    a.started();
    a.prompt("build it");
    w.settle();
    assert_eq!(w.snapshot().state("cx2051"), "working", "setup");
    w.advance(300_000);
    // What the hook left, as the machine's watcher hands it over once Cue watches again.
    let input = json!({ "session_id": "cx2051", "cwd": "/work/cx", "tool_name": "shell", "tool_input": { "command": "make" } });
    let (event, message) = crate::hook::event_for("asked", &input).expect("Cue reads the hook's note");
    assert_eq!((event, message.as_str()), ("terminal_ask", "Asking in its terminal: permission to use shell"));
    let o = w.hub().session_origin("cx2051").unwrap();
    w.drive(json!({ "type": "event", "event": event, "message": message, "session_id": "cx2051", "harness": "codex", "machine": o.machine, "cwd": o.cwd, "transcript_path": o.transcript_path }));
    w.settle();
    assert_ne!(w.snapshot().state("cx2051"), "working", "it waits on you in its terminal");
}
