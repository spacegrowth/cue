//! Which agent process ran the hook, and whether it is the one Cue started (hosted, #1713), split from mod.rs: its
//! process and parent through `ps`, and its terminal pane.

use super::{s, slow};
use serde_json::Value;
use std::process::Command;

/// Whether the hook runs for a session Cue hosts (`hosted_here`), from what it's given (`p`) and its environment.
pub(super) fn hosted_hook(event: &str, harness: &str, p: &Value) -> bool {
    // A brand-new Codex is named by the id Cue picked: the one Codex picked is in its marker (hosted/mod.rs).
    let marker = |picked: &str| std::fs::read_to_string(crate::hosted::codex_new_marker(picked)).ok();
    let named = crate::hosted::named_session(std::env::var(crate::hosted::HOSTED_SESSION_ENV).ok(), marker);
    let same_process = || {
        let said = started_by_cue(harness);
        if said.is_none() {
            slow::note(&format!("{event} ({harness}, session {}): ps couldn't say whether its agent is the one Cue started; kept as hosted", s(p, "session_id")));
        }
        said
    };
    hosted_here(std::env::var_os(crate::hosted::HOSTED_ENV).is_some(), &named, &s(p, "session_id"), same_process)
}

/// Whether this hook runs for the very session Cue started (`marked`: CUE_HOSTED is set), not for an agent started from
/// a tool inside it, which inherits the variables (#1713): the session Cue named (`named`, CUE_HOSTED_SESSION) is the
/// one the hook is for (`sid`). None named: a new Codex whose own id isn't known yet (hosted/mod.rs `named_session`),
/// or one an older Cue started. Another id is still the session Cue started when its process is the one Cue started
/// (`same_process`, asked only then): a hosted Claude after /clear goes on in the same process under a new id, and
/// shown as a terminal session too it would show twice. Its process unknown (`ps` failed: None): kept hosted, as
/// showing a hosted session twice is worse than missing an agent started inside one.
/// A brand-new Codex with no marker (on another machine): its process alone tells (`Named::ByProcess`).
pub(crate) fn hosted_here(marked: bool, named: &crate::hosted::Named, sid: &str, same_process: impl FnOnce() -> Option<bool>) -> bool {
    use crate::hosted::Named;
    marked
        && match named {
            Named::Any => true,
            Named::Id(n) => n == sid || same_process().unwrap_or(true),
            Named::ByProcess => same_process().unwrap_or(true),
        }
}

/// Whether the agent running this hook (`agent_proc`, found once per hook run) is the process Cue started: its parent
/// is Cue or cue-host. An agent started from a tool inside a hosted session has a shell (the tool's) for its parent.
/// None when `ps` couldn't say (it failed or printed nothing): not the same as another parent.
pub(super) fn started_by_cue(harness: &str) -> Option<bool> {
    let parent = agent_proc(harness).parent?;
    parent_is_cue(&ps(&["-o", "comm=", "-p", &parent.to_string()]))
}

/// The same for a machine's hook (machines/hooks/scripts.rs), from the command lines of the processes above it
/// (`chain`, `|` between them, nearest first): the nearest whose program is the agent (`is_agent_program`, not Cue's
/// hook) is the agent, and the one after it its parent. None when the chain doesn't say (empty, no agent in it, or
/// nothing above the agent).
pub(crate) fn chain_started_by_cue(chain: &str, harness: &str) -> Option<bool> {
    let procs: Vec<&str> = chain.split('|').map(str::trim).filter(|p| !p.is_empty()).collect();
    let agent = procs.iter().position(|p| is_agent_program(p, harness) && !p.contains("cue-hook"))?;
    let parent = procs.get(agent + 1)?;
    parent_is_cue(parent.split_whitespace().next().unwrap_or_default())
}

/// What `ps -o comm=` said of the agent's parent: Cue's own program or not; None when it said nothing.
pub(super) fn parent_is_cue(comm: &str) -> Option<bool> {
    (!comm.trim().is_empty()).then(|| is_cue_program(comm))
}

/// Whether `comm` (a process's program, as `ps -o comm=` says it) is Cue's own: Cue, or cue-host. Only its name
/// counts, never a folder in its path (a project may be called cue).
pub(super) fn is_cue_program(comm: &str) -> bool {
    let name = comm.trim().rsplit('/').next().unwrap_or_default();
    matches!(name.to_lowercase().as_str(), "cue" | "cue-host")
}


pub(super) fn ps(args: &[&str]) -> String {
    Command::new("/bin/ps")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The agent's own process, and its parent's (None: `ps` didn't say).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AgentProc {
    pub(super) pid: i32,
    pub(super) parent: Option<i32>,
}

/// The agent's own process id (`agent_proc`).
pub(super) fn agent_pid(harness: &str) -> i32 {
    agent_proc(harness).pid
}

/// The agent's own process, found once per hook run (one hook run is one process, for one agent): `origin` and
/// `started_by_cue` both need it, and finding it takes several `ps` runs.
pub(super) fn agent_proc(harness: &str) -> AgentProc {
    static FOUND: std::sync::OnceLock<AgentProc> = std::sync::OnceLock::new();
    found_once(&FOUND, || find_agent_proc(harness))
}

/// `cell`'s value, `find` run only the first time.
pub(super) fn found_once<T: Copy>(cell: &std::sync::OnceLock<T>, find: impl FnOnce() -> T) -> T {
    *cell.get_or_init(find)
}

/// The nearest ancestor whose command line names the harness (Claude runs as "node …/claude"). Shell wrappers that
/// are only running this hook are skipped: tracking one of those would clear the card as soon as the hook finished.
pub(super) fn find_agent_proc(harness: &str) -> AgentProc {
    let first = std::os::unix::process::parent_id() as i32;
    walk_to_agent(first, harness, |pid| ps(&["-o", "ppid=,command=", "-p", &pid.to_string()]))
}

/// `find_agent_proc` from process `first` up, `ppid_command` saying a process's parent and command line ("" when
/// `ps` says nothing). No agent found: the hook's own parent stands for it (where Cue's cards point), with no parent
/// known, so the /clear check (`started_by_cue`) says it can't tell, never "another parent", and a hosted session
/// isn't shown twice.
pub(super) fn walk_to_agent(first: i32, harness: &str, ppid_command: impl Fn(i32) -> String) -> AgentProc {
    let mut pid = first;
    for _ in 0..6 {
        let out = ppid_command(pid);
        let out = out.trim();
        if out.is_empty() {
            break;
        }
        let (ppid, cmd) = out.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((out, ""));
        let ppid = ppid.trim().parse::<i32>().ok();
        let ours = cmd.contains("cue-hook") || cmd.contains("Cue.app") || cmd.contains(" hook ");
        if is_agent_program(cmd, harness) && !ours {
            return AgentProc { pid, parent: ppid };
        }
        match ppid {
            Some(n) if n > 1 => pid = n,
            _ => break,
        }
    }
    AgentProc { pid: first, parent: None }
}

/// Whether command line `cmd` runs agent `harness`: its program's own name, never a folder in its path or one of
/// its arguments (`/home/codex/.cue/bin/cue-host` isn't Codex). Run by an interpreter (node, a shell, python…), the
/// script it runs: `node /usr/local/bin/codex`, `node …/@anthropic-ai/claude-code/cli.js`. A name with a platform
/// after it counts too (`codex-aarch64-apple-darwin`).
pub(super) fn is_agent_program(cmd: &str, harness: &str) -> bool {
    let harness = harness.to_lowercase();
    let base = |w: &str| w.rsplit('/').next().unwrap_or_default().to_lowercase();
    let named = |name: &str| {
        let stem = name.split('.').next().unwrap_or_default();
        stem == harness || stem.starts_with(&format!("{harness}-"))
    };
    let words: Vec<&str> = cmd.split_whitespace().collect();
    let Some(program) = words.first().map(|w| base(w)) else { return false };
    if named(&program) {
        return true;
    }
    if !matches!(program.as_str(), "node" | "bun" | "deno" | "sh" | "bash" | "zsh" | "dash" | "python" | "python3") {
        return false;
    }
    // Its flags, then the script it runs. A shell's `-c` (`zsh -lc "codex exec …"`) runs a command line, not a
    // script: that shell isn't the agent (the agent it starts is a process of its own).
    let flags: Vec<&str> = words[1..].iter().copied().take_while(|w| w.starts_with('-')).collect();
    let shell = matches!(program.as_str(), "sh" | "bash" | "zsh" | "dash");
    if shell && flags.iter().any(|f| !f.starts_with("--") && f.contains('c')) {
        return false;
    }
    // The script's own name, or a package folder named for the agent and more (an npm install runs claude-code's
    // cli.js); a folder named just for it (`/home/codex/…`) is anyone's.
    let Some(script) = words.get(1 + flags.len()) else { return false };
    named(&base(script)) || script.split('/').any(|part| part.to_lowercase().starts_with(&format!("{harness}-")))
}

/// The terminal device of tmux pane `pane` (on the server in TMUX): "" when it's gone, None when tmux
/// can't be asked.
pub(super) fn pane_tty(pane: &str) -> Option<String> {
    tty_of_pane(&crate::focus::tmux_bin(), pane)
}

/// How long the hook asks tmux for a pane's tty: a tmux that doesn't answer (a hung server) mustn't hold up
/// the hook, and with it the agent's turn or permission ask.
pub(super) const PANE_TTY_CAP: std::time::Duration = std::time::Duration::from_secs(2);

/// `pane_tty`, asking `tmux` (the binary).
pub(super) fn tty_of_pane(tmux: &str, pane: &str) -> Option<String> {
    let out = crate::terminal::focus::capped(std::process::Command::new(tmux).args(["display-message", "-p", "-t", pane, "#{pane_tty}"]), PANE_TTY_CAP).ok()?;
    Some(if out.status.success() { String::from_utf8_lossy(&out.stdout).trim().to_string() } else { String::new() })
}

/// The agent runs in that pane: its terminal is the pane's. TMUX and TMUX_PANE are only inherited
/// variables, so an agent started from something that came out of tmux (an iTerm tab opened from a
/// pane, say) has them too, naming a pane it isn't in, often one long closed: Cue would read and type
/// into that pane instead of its real terminal. Unknown either way (no tty, tmux not answering): trusted.
pub(super) fn in_pane(pane_tty: &Option<String>, agent_tty: &str) -> bool {
    match pane_tty {
        Some(t) => agent_tty.is_empty() || t == agent_tty,
        None => true,
    }
}
