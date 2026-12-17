//! More of the agent parity table's other-machines rows (#1714, tests/parity/machines.mjs): a terminal Claude Code or
//! Codex in a tmux pane on a machine, replied to, renamed and stopped there.

use crate::testing::{FakeSsh, Key, World, RUNS_IT};

/// A World with machine `host`, played by a FakeSsh running what Cue sends it.
fn with_machine(host: &str) -> (World, FakeSsh) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, RUNS_IT);
    crate::machines::add(host, "").unwrap();
    (w, ssh)
}

/// A terminal `agent` in tmux pane %1 on a machine: your reply is typed into that pane, a rename is "/rename <name>"
/// typed there (a busy one's at the end of its turn), and Stop is Esc pressed there.
fn replied_renamed_and_stopped_in_its_pane(host: &str, agent: &str) {
    let (w, _ssh) = with_machine(host);
    let s = w.session("t1").on_machine(host).in_tmux("%1");
    let s = if agent == "codex" { s.codex() } else { s.claude() };
    s.prompt("fix the login").stop("Done.");
    assert_eq!(w.hub().session_origin("t1").map(|o| (o.machine, o.harness)), Some((host.to_string(), agent.to_string())));
    // (The stand-in pane takes whatever is typed as a prompt, so each typing here starts a turn the test ends.)
    let typed = || w.terminal.typed("t1");
    let told = w.send_to("t1", "and the docs");
    assert_eq!(told["ok"], true, "{told}");
    assert_eq!(typed().last().map(String::as_str), Some("and the docs"), "typed into its pane there");
    s.stop("Done.");
    assert_eq!(w.hub().rename("t1", "login fix").unwrap(), "Renamed");
    assert_eq!(typed().last().map(String::as_str), Some("/rename login fix"), "the agent's own rename, typed there");
    let n = typed().len();
    assert!(w.hub().rename("t1", "docs pass").unwrap().ends_with("gets it when this turn ends"));
    assert_eq!(typed().len(), n, "not typed into the middle of its work");
    s.stop("Done.");
    w.advance(2_500);
    w.settle();
    assert_eq!(typed().last().map(String::as_str), Some("/rename docs pass"), "typed once its turn ended");
    s.prompt("a long job");
    let n = w.terminal.keys("t1").len();
    w.interrupt("t1");
    assert_eq!(w.terminal.keys("t1")[n..], [Key::Escape], "Esc pressed in its pane there, nothing else");
}

#[test]
fn a_terminal_claude_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there() {
    replied_renamed_and_stopped_in_its_pane("claude-pane-box", "claude");
}

#[test]
fn a_terminal_codex_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there() {
    replied_renamed_and_stopped_in_its_pane("codex-pane-box", "codex");
}
