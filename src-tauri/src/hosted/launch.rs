//! How a hosted session's agent is started: headless, JSON lines both ways, every permission and question
//! sent to Cue rather than to a terminal. Claude Code: stream-json, your messages echoed back as it takes them.
//! Pi: its RPC mode, Cue's Pi extension still the gate (it asks Cue, never a terminal). Through your login
//! shell, as Cue starts agents everywhere else, so the program, your PATH and your MCP servers' programs are
//! found as in your terminal. Values reach the shell as arguments and variables, never inside its script, so a
//! path or a model name can't run as more shell.

use std::path::PathBuf;
use std::process::Command;

/// What a session is started with.
#[derive(Clone, Debug)]
pub struct Spec {
    pub agent: Agent,
    /// The folder it works in.
    pub cwd: PathBuf,
    pub start: Start,
    /// How much it may do without asking, as + New session's Permissions names it ("ask", "auto", "edits",
    /// "plan", "skip"; empty is "ask").
    pub permissions: String,
    /// None: the agent's own default.
    pub model: Option<String>,
    /// More arguments of Cue's own (an MCP selection, say), each passed whole.
    pub args: Vec<String>,
    pub program: Program,
    /// The machine it runs on (+ New → Machine), by name; empty: this Mac.
    pub machine: String,
}

impl Spec {
    /// Its permission mode as the agent is started with it. + New's Ask on another machine is that machine's own
    /// settings (#1239): Ask here means "ask, whatever your default mode is", but a machine you set to not ask (its
    /// Claude Code `defaultMode`, Codex's config) keeps its say there, and with none set it asks anyway. A mode you
    /// pick (Auto, Edits, Plan, Skip) is passed as picked. Ask me before is Cue's own check (the machine's hook), so
    /// it stops what it lists either way.
    pub fn mode(&self) -> &str {
        match self.permissions.as_str() {
            "ask" if !self.machine.is_empty() => "",
            p => p,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// A new conversation with this id (Cue picks it, so it knows the session before Claude says anything).
    New(String),
    /// An earlier conversation, picked up where it stopped.
    Resume(String),
    /// A copy of conversation `from` that goes on as a new one (Fork), for an agent that forks as it opens the
    /// conversation (Codex's `thread/fork`); `id`: what it's known by until the agent names the copy. Claude Code and
    /// Pi fork by their arguments instead, starting `New`.
    Fork { id: String, from: String },
}

impl Start {
    /// A new conversation with an id of its own.
    pub fn fresh() -> Self {
        Start::New(crate::focus::new_session_id())
    }

    pub fn session_id(&self) -> &str {
        match self {
            Start::New(id) | Start::Resume(id) | Start::Fork { id, .. } => id,
        }
    }
}

/// Which agent a session runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Pi,
    Codex,
}

impl Agent {
    /// By Cue's name for it (an origin's `harness`).
    pub fn named(harness: &str) -> Option<Agent> {
        match harness {
            "claude" => Some(Agent::Claude),
            "pi" => Some(Agent::Pi),
            "codex" => Some(Agent::Codex),
            _ => None,
        }
    }

    /// Its program, and Cue's name for it.
    pub fn program(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Pi => "pi",
            Agent::Codex => "codex",
        }
    }

    /// Its name, for saying so.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Pi => "Pi",
            Agent::Codex => "Codex",
        }
    }

    pub(super) fn protocol(self, spec: &Spec) -> Box<dyn super::protocol::Protocol> {
        match self {
            Agent::Claude => Box::new(super::protocol::Claude::of(spec.start.session_id())),
            Agent::Pi => Box::<super::pi::Pi>::default(),
            Agent::Codex => Box::new(super::codex::Codex::new(spec)),
        }
    }
}

/// Which program runs as the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Program {
    /// The agent's own (`claude`, `pi`), through your login shell.
    Agent,
    /// This program, run directly with the same arguments (the tests' stand-in for the agent).
    #[cfg(test)]
    At(PathBuf),
}

/// The flags every hosted Claude runs with: JSON lines in and out, Cue answering every permission and
/// question (`stdio`: on those same lines), your messages echoed back as Claude takes them, and each block it writes
/// said as it begins (live_blocks.rs), not only once it's whole.
const HEADLESS: [&str; 12] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--replay-user-messages",
    "--include-partial-messages",
    "--permission-prompts",
    "host",
    "--permission-prompt-tool",
    "stdio",
];

/// Claude Code turns its Artifact tools (read, edit and publish claude.ai artifacts) off when it runs headless
/// ("off by default … when you run Claude Code with `-p`"); a terminal session has them. These turn them back on
/// for a hosted Claude, without a browser tab opening for each artifact it makes. Not a documented switch: if
/// Claude Code renames it, hosted sessions are simply without artifacts again. Your own values win.
const ARTIFACT_ENV: [(&str, &str); 2] = [("CLAUDE_CODE_ARTIFACT", "1"), ("CLAUDE_CODE_ARTIFACT_AUTO_OPEN", "0")];

/// Before a Pi on this Mac starts: Cue's Pi extension (its gate, `ask_user`, Ask me before) loaded with `-e` when it
/// isn't installed in Pi's own extensions (Settings → Connect), so a hosted Pi always has it (#1679); installed, Pi
/// loads that one itself, not twice.
const LOCAL_PI_GATE: &str = r#"if [ -n "${CUE_PI_EXTENSION:-}" ] && [ ! -e "${PI_CODING_AGENT_DIR:-$HOME/.pi/agent}/extensions/cue.ts" ] && [ -r "$CUE_PI_EXTENSION" ]; then set -- -e "$CUE_PI_EXTENSION" "$@"; fi; "#;

/// The command for `spec` (started with `cue_host::child::spawn_piped`, its input and output piped), in a process group of its own (so closing it reaches
/// everything it started), with the environment a hosted session needs.
pub(super) fn command(spec: &Spec) -> Result<Command, String> {
    let mut args = arguments(spec)?;
    if spec.agent == Agent::Claude {
        args.extend(debug_file(spec.start.session_id()).map(|f| ["--debug-file".to_string(), f.to_string_lossy().into_owned()]).into_iter().flatten());
    }
    let mut c = match &spec.program {
        Program::Agent => {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let mut c = Command::new(shell);
            // -l: your profile (PATH); -i: what your shell sets up for you. `$0` names it in `ps`.
            // Your PATH first, then where Cue also finds agents (Codex inside the ChatGPT app).
            let gate = if spec.agent == Agent::Pi { LOCAL_PI_GATE } else { "" };
            let script = format!("cd -- \"$CUE_CWD\" && {gate}PATH=\"$PATH:$CUE_AGENT_PATH\" exec {} \"$@\"", spec.agent.program());
            c.args(["-lic", &script, "cue-hosted"]).args(&args);
            c
        }
        #[cfg(test)]
        Program::At(path) => {
            let mut c = Command::new(path);
            c.args(&args);
            c
        }
    };
    environment(&mut c, spec);
    use std::os::unix::process::CommandExt;
    c.current_dir(&spec.cwd).process_group(0);
    Ok(c)
}

/// How long a hosted Claude's debug log is kept.
const DEBUG_KEEP: std::time::Duration = std::time::Duration::from_secs(3 * 24 * 3600);

/// Where a hosted Claude on this Mac writes Claude Code's debug log, when config.json says `"agent_debug": true`
/// (no setting shows it: it's for finding out why an agent hung, its log there when it did). Logs older than
/// DEBUG_KEEP go as one starts. None when it's off.
fn debug_file(session_id: &str) -> Option<PathBuf> {
    if crate::config::load().pointer("/agent_debug").and_then(serde_json::Value::as_bool) != Some(true) {
        return None;
    }
    let dir = crate::server::cue_dir().join("agent-debug");
    std::fs::create_dir_all(&dir).ok()?;
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age > DEBUG_KEEP)) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    // One per start: the start after a hang mustn't write over the log of the one that hung.
    Some(dir.join(format!("{session_id}-{}.log", crate::model::now_ms())))
}

/// A command as cue-host runs it: the program and its arguments, the whole environment it gets, and its folder.
pub(crate) struct HostCommand {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
}

/// Whether `spec`'s folder is on this Mac, said plainly when it's gone (#2093), not as a program that couldn't start.
/// Never asked of a machine's folder: that machine says it itself (MACHINE_SCRIPT).
pub(super) fn folder_there(spec: &Spec) -> Result<(), String> {
    if spec.cwd.is_dir() { Ok(()) } else { Err(format!("its folder is gone from this Mac: {}", spec.cwd.display())) }
}

/// `spec`'s command for cue-host: its environment is Cue's own with what `command` sets and removes, spelled out,
/// so the host runs exactly that, whatever its own environment.
pub(crate) fn for_host(spec: &Spec) -> Result<HostCommand, String> {
    let c = command(spec)?;
    let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
    let argv: Vec<String> = std::iter::once(c.get_program()).chain(c.get_args()).map(text).collect();
    let mut env: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    for (k, v) in c.get_envs() {
        match v {
            Some(v) => env.insert(text(k), text(v)),
            None => env.remove(&text(k)),
        };
    }
    let cwd = c.get_current_dir().map_or_else(|| spec.cwd.to_string_lossy().into_owned(), |d| d.to_string_lossy().into_owned());
    Ok(HostCommand { argv, env: env.into_iter().collect(), cwd })
}

/// What /bin/sh runs on a machine to start an agent (`for_machine`): your environment there, the session's folder
/// (`~` your home there), Cue's Pi extension for a Pi that doesn't have it installed (its gate), then the agent.
const MACHINE_SCRIPT: &str = r#"[ -r "$HOME/.cue/env.sh" ] && . "$HOME/.cue/env.sh"
case $CUE_CWD in "~"|"~/"*) CUE_CWD="$HOME${CUE_CWD#\~}" ;; esac
cd -- "$CUE_CWD" || { echo "$CUE_CWD isn't a folder there" >&2; exit 1; }
if [ -n "${CUE_PI_EXTENSION:-}" ] && [ ! -e "${PI_CODING_AGENT_DIR:-$HOME/.pi/agent}/extensions/cue.ts" ] && [ -r "$HOME/$CUE_PI_EXTENSION" ]; then
  set -- -e "$HOME/$CUE_PI_EXTENSION" "$@"
fi
exec "$CUE_AGENT" "$@""#;

/// `spec`'s command for cue-host on its machine, where Cue knows neither the environment nor where the agent is: run
/// by /bin/sh, which takes your environment there as Cue keeps it (`~/.cue/env.sh`, your login shell's: PATH, nvm…;
/// machines/mod.rs), goes to its folder (`~` there is your home there) and runs the agent found on that PATH. The host
/// adds its own environment underneath (`inherit`).
pub(super) fn for_machine(spec: &Spec) -> Result<HostCommand, String> {
    let args = arguments(spec)?;
    let program = match &spec.program {
        Program::Agent => spec.agent.program().to_string(),
        #[cfg(test)]
        Program::At(path) => path.to_string_lossy().into_owned(),
    };
    let script = MACHINE_SCRIPT;
    let argv: Vec<String> = ["/bin/sh", "-c", script, "cue-hosted"].into_iter().map(String::from).chain(args).collect();
    let mut env = vec![(super::HOSTED_ENV.to_string(), "1".to_string()), ("CUE_CWD".into(), spec.cwd.to_string_lossy().into_owned()), ("CUE_AGENT".into(), program), ("SHELL_SESSIONS_DISABLE".into(), "1".into())];
    // Which session it is, as on this Mac (`environment`): its hook there takes itself as hosted for this one only.
    env.push((super::HOSTED_SESSION_ENV.to_string(), hosted_session(spec)));
    if spec.agent == Agent::Pi {
        env.push(("CUE_PI_EXTENSION".into(), super::machine_host::PI_EXTENSION.into()));
        env.push((PI_SESSION_ENV.into(), spec.start.session_id().to_string()));
    }
    if let Ok((Some((k, v)), _)) = crate::focus::permission_flags(spec.agent.program(), spec.mode()) {
        env.push((k.to_string(), v.to_string()));
    }
    // The machine's own `.cue/env.sh` is read after these, so it can still set them otherwise.
    if spec.agent == Agent::Claude {
        env.extend(ARTIFACT_ENV.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    }
    Ok(HostCommand { argv, env, cwd: "/".into() })
}

/// The agent's arguments for `spec`.
pub(super) fn arguments(spec: &Spec) -> Result<Vec<String>, String> {
    let id = spec.start.session_id();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("“{id}” isn't a session id"));
    }
    match spec.agent {
        Agent::Pi => return pi_arguments(spec, id),
        // Its conversation, model and permissions go in what Cue sends it (codex.rs); on the line only its own
        // settings (`-c key=value`) from + New's flags.
        Agent::Codex => return Ok(std::iter::once("app-server".to_string()).chain(spec.args.iter().cloned()).collect()),
        Agent::Claude => {}
    }
    let (_, permission) = crate::focus::permission_flags("claude", spec.mode())?;
    let mut a: Vec<String> = HEADLESS.iter().chain(permission).map(|s| s.to_string()).collect();
    a.extend(match &spec.start {
        Start::New(_) => ["--session-id".to_string(), id.to_string()],
        Start::Resume(_) => ["--resume".to_string(), id.to_string()],
        Start::Fork { .. } => return Err("Claude Code forks by its arguments (--fork-session), not by how it starts".into()),
    });
    if let Some(m) = spec.model.as_deref().filter(|m| !m.is_empty()) {
        a.extend(["--model".to_string(), m.to_string()]);
    }
    a.extend(spec.args.iter().cloned());
    Ok(a)
}

/// Pi's: its RPC mode on the session `id` (Pi starts it if it's new and picks it up if not, so a resume needs
/// nothing more). Its permissions are its gate's (Cue's Pi extension), set by a variable (`environment`).
fn pi_arguments(spec: &Spec, id: &str) -> Result<Vec<String>, String> {
    crate::focus::permission_flags("pi", spec.mode())?;
    let mut a = vec!["--mode".to_string(), "rpc".to_string(), "--session-id".to_string(), id.to_string()];
    if let Some(m) = spec.model.as_deref().filter(|m| !m.is_empty()) {
        a.extend(["--model".to_string(), m.to_string()]);
    }
    a.extend(spec.args.iter().cloned());
    Ok(a)
}

/// Marked as hosted (Cue's hook stays out of it), and none of the variables that would make Claude think it
/// runs inside another session or a tmux pane of Cue's own process (when Cue was started from one).
fn environment(c: &mut Command, spec: &Spec) {
    for k in ["TMUX", "TMUX_PANE", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        c.env_remove(k);
    }
    c.env(super::HOSTED_ENV, "1").env("CUE_CWD", &spec.cwd).env("CUE_AGENT_PATH", crate::focus::AGENT_PATH).env("SHELL_SESSIONS_DISABLE", "1");
    // Which session it is (#1713): an agent started inside this one (from a tool) inherits CUE_HOSTED, and Cue's hook
    // takes itself as hosted only for this session. A new Codex picks its own id: named by its marker (`hosted_session`).
    c.env(super::HOSTED_SESSION_ENV, hosted_session(spec));
    if let Ok((Some((k, v)), _)) = crate::focus::permission_flags(spec.agent.program(), spec.mode()) {
        c.env(k, v);
    }
    if spec.agent == Agent::Claude {
        for (k, v) in ARTIFACT_ENV.iter().filter(|(k, _)| std::env::var_os(k).is_none()) {
            c.env(k, v);
        }
    }
    if spec.agent == Agent::Pi {
        c.env(PI_SESSION_ENV, spec.start.session_id()).env("CUE_PI_EXTENSION", super::pi_extension());
    }
}

/// HOSTED_SESSION_ENV for `spec`: its session id, or for a brand-new Codex (which picks its own) `codex-new:` and the
/// id Cue picked, whose marker holds Codex's once it's known (hosted/mod.rs `named_session`).
fn hosted_session(spec: &Spec) -> String {
    match (&spec.start, spec.agent) {
        (Start::New(id), Agent::Codex) => format!("{}{id}", super::CODEX_NEW),
        (start, _) => start.session_id().to_string(),
    }
}

/// The session Cue started a Pi on: its extension takes itself as hosted only when this names its own `--session-id`
/// (pi/cue.ts), never a Pi started inside the session, which inherits the variables.
const PI_SESSION_ENV: &str = "CUE_PI_SESSION";

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(start: Start) -> Spec {
        Spec { agent: Agent::Claude, cwd: "/tmp".into(), start, permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() }
    }

    #[test]
    fn a_new_session_runs_headless_with_the_id_cue_picked() {
        let a = arguments(&spec(Start::New("0f0e-11".into()))).unwrap();
        for flag in ["-p", "--replay-user-messages", "--permission-prompt-tool"] {
            assert!(a.contains(&flag.to_string()), "{flag} in {a:?}");
        }
        assert_eq!(a.windows(2).find(|w| w[0] == "--permission-prompts").map(|w| w[1].as_str()), Some("host"));
        assert_eq!(a.windows(2).find(|w| w[0] == "--session-id").map(|w| w[1].as_str()), Some("0f0e-11"));
        assert!(!a.contains(&"--resume".to_string()));
    }

    #[test]
    fn a_resumed_session_takes_its_permissions_model_and_cues_own_arguments() {
        let s = Spec { permissions: "plan".into(), model: Some("haiku".into()), args: vec!["--strict-mcp-config".into()], ..spec(Start::Resume("abc".into())) };
        let a = arguments(&s).unwrap();
        let after = |f: &str| a.windows(2).find(|w| w[0] == f).map(|w| w[1].clone());
        assert_eq!((after("--resume"), after("--permission-mode"), after("--model")), (Some("abc".into()), Some("plan".into()), Some("haiku".into())));
        assert_eq!(a.last().map(String::as_str), Some("--strict-mcp-config"));
    }

    /// #1239: + New's Ask on this Mac asks whatever your default mode is; on another machine it leaves Claude Code there
    /// on that machine's own settings (its `defaultMode`, say "auto" or "bypassPermissions"), so no mode is passed. A mode
    /// picked is passed there as here.
    #[test]
    fn ask_on_another_machine_leaves_its_own_default_mode_in_charge() {
        let mode = |s: &Spec| { let a = arguments(s).unwrap(); a.windows(2).find(|w| w[0] == "--permission-mode").map(|w| w[1].clone()) };
        let ask = Spec { permissions: "ask".into(), ..spec(Start::fresh()) };
        assert_eq!(mode(&ask), Some("default".into()), "this Mac: Ask asks");
        let there = Spec { machine: "box".into(), ..ask.clone() };
        assert_eq!(mode(&there), None, "a machine: its own settings");
        assert!(!for_machine(&there).unwrap().argv.iter().any(|a| a == "--permission-mode" || a == "--dangerously-skip-permissions"));
        assert_eq!(mode(&Spec { permissions: "auto".into(), ..there.clone() }), Some("auto".into()));
        assert_eq!(mode(&Spec { permissions: "plan".into(), ..there.clone() }), Some("plan".into()));
        let skip = arguments(&Spec { permissions: "skip".into(), ..there }).unwrap();
        assert!(skip.contains(&"--dangerously-skip-permissions".to_string()));
    }

    #[test]
    fn an_id_that_isnt_one_or_a_mode_claude_lacks_is_refused() {
        assert!(arguments(&spec(Start::New("a; rm -rf ~".into()))).is_err());
        assert!(arguments(&spec(Start::New(String::new()))).is_err());
        assert!(arguments(&Spec { permissions: "sometimes".into(), ..spec(Start::fresh()) }).is_err());
    }

    #[test]
    fn pi_runs_its_rpc_mode_on_the_session_id_with_skip_turning_its_gate_off() {
        let s = Spec { agent: Agent::Pi, permissions: "skip".into(), model: Some("deepseek/deepseek-flash".into()), ..spec(Start::Resume("P1".into())) };
        assert_eq!(arguments(&s).unwrap(), ["--mode", "rpc", "--session-id", "P1", "--model", "deepseek/deepseek-flash"]);
        let c = command(&s).unwrap();
        let gate = c.get_envs().find(|(k, _)| *k == "CUE_PI_GATE").and_then(|(_, v)| v.map(|v| v.to_string_lossy().to_string()));
        assert_eq!(gate.as_deref(), Some("off"));
        assert!(arguments(&Spec { permissions: "plan".into(), ..s }).is_err(), "Pi has no plan mode");
    }

    #[test]
    fn for_the_host_it_is_the_same_command_with_its_whole_environment_spelled_out() {
        let s = spec(Start::New("0f0e-11".into()));
        let HostCommand { argv, env, cwd } = for_host(&s).unwrap();
        let c = command(&s).unwrap();
        assert_eq!(argv[0], c.get_program().to_string_lossy());
        assert_eq!(&argv[1..], c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().as_slice());
        assert_eq!(cwd, "/tmp");
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        assert_eq!(get(crate::hosted::HOSTED_ENV), Some("1"), "marked hosted");
        assert_eq!(get(crate::hosted::HOSTED_SESSION_ENV), Some("0f0e-11"), "for this session only");
        let codex = |start| for_host(&Spec { agent: Agent::Codex, ..spec(start) }).unwrap().env;
        let named = |env: Vec<(String, String)>| env.into_iter().find(|(k, _)| k == crate::hosted::HOSTED_SESSION_ENV).map(|(_, v)| v);
        assert_eq!(named(codex(Start::New("0f0e-12".into()))), Some(format!("{}0f0e-12", crate::hosted::CODEX_NEW)), "a new Codex picks its own id: named by its marker");
        assert_eq!(named(codex(Start::Resume("th-1".into()))), Some("th-1".into()));
        // On another machine the same (#1713): its hook there knows it is hosted, and doesn't show it twice.
        let there = |agent, start| named(for_machine(&Spec { agent, machine: "box".into(), ..spec(start) }).unwrap().env);
        assert_eq!(there(Agent::Codex, Start::Resume("th-1".into())), Some("th-1".into()));
        assert_eq!(there(Agent::Codex, Start::New("0f0e-12".into())), Some(format!("{}0f0e-12", crate::hosted::CODEX_NEW)));
        assert_eq!(there(Agent::Claude, Start::New("0f0e-13".into())), Some("0f0e-13".into()));
        assert!(get("TMUX").is_none() && get("CLAUDECODE").is_none(), "nothing that would make it think it's inside another session");
        assert_eq!(get("HOME").map(str::to_string), std::env::var("HOME").ok(), "and the rest of Cue's own");
    }

    #[test]
    fn a_hosted_claude_has_artifacts_as_a_terminal_one_does_and_pi_is_left_alone() {
        let var = |c: &Command, k: &str| c.get_envs().find(|(n, _)| *n == k).and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
        let c = command(&spec(Start::fresh())).unwrap();
        for (k, v) in ARTIFACT_ENV {
            // Set only where Cue's own environment doesn't already say (yours wins).
            let want = if std::env::var_os(k).is_none() { Some(v.to_string()) } else { None };
            assert_eq!(var(&c, k), want, "{k}");
        }
        let pi = command(&Spec { agent: Agent::Pi, ..spec(Start::fresh()) }).unwrap();
        assert!(ARTIFACT_ENV.iter().all(|(k, _)| var(&pi, k).is_none()));
        let on_machine = |agent| for_machine(&Spec { agent, ..spec(Start::fresh()) }).unwrap().env;
        assert!(ARTIFACT_ENV.iter().all(|(k, v)| on_machine(Agent::Claude).contains(&(k.to_string(), v.to_string()))));
        assert!(!on_machine(Agent::Pi).iter().any(|(k, _)| k.starts_with("CLAUDE_CODE_ARTIFACT")));
    }

    /// The command `for_machine` gives the host, run here with HOME at a scratch folder standing in for the machine
    /// (its `.cue/env.sh` putting a stand-in agent on PATH): what the agent was started with, and where.
    fn run_on_machine(home: &std::path::Path, s: &Spec) -> String {
        let HostCommand { argv, env, cwd } = for_machine(s).unwrap();
        assert_eq!(cwd, "/");
        let out = Command::new(&argv[0]).args(&argv[1..]).env_clear().env("HOME", home).env("PATH", "/usr/bin:/bin").envs(env).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
    }

    #[test]
    fn on_a_machine_the_agent_runs_with_your_environment_there_in_its_folder_found_on_your_path() {
        let home = std::env::temp_dir().join(format!("cue-machine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".cue/pi")).unwrap();
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::fs::create_dir_all(home.join("my work")).unwrap();
        std::fs::write(home.join(".cue/env.sh"), format!("export PATH='{}/bin:/usr/bin:/bin'\nexport FROM_ENV=yes\n", home.display())).unwrap();
        for agent in ["claude", "pi"] {
            let fake = home.join("bin").join(agent);
            std::fs::write(&fake, "#!/bin/sh\necho \"$(basename \"$0\") in $PWD env=$FROM_ENV hosted=$CUE_HOSTED args=$*\"\n").unwrap();
            std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        let s = Spec { cwd: "~/my work".into(), ..spec(Start::New("0f0e-11".into())) };
        let said = run_on_machine(&home, &s);
        assert!(said.starts_with(&format!("claude in {}/my work env=yes hosted=1 args=-p ", home.display())), "{said}");
        assert!(said.contains("--session-id 0f0e-11"), "{said}");
        // Pi, without Cue's extension installed there: loaded from where Cue put it (its gate).
        std::fs::write(home.join(".cue/pi/cue.ts"), "// gate").unwrap();
        let pi = Spec { agent: Agent::Pi, ..s.clone() };
        assert!(run_on_machine(&home, &pi).contains(&format!("args=-e {}/.cue/pi/cue.ts --mode rpc", home.display())));
        // With it installed there, Pi loads that one itself: not twice.
        std::fs::create_dir_all(home.join(".pi/agent/extensions")).unwrap();
        std::fs::write(home.join(".pi/agent/extensions/cue.ts"), "// gate").unwrap();
        assert!(run_on_machine(&home, &pi).contains("args=--mode rpc"));
        let gone = Spec { cwd: "~/nowhere".into(), ..s };
        assert!(run_on_machine(&home, &gone).contains("isn't a folder there"));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// #1679: a hosted Pi on this Mac without Cue's extension installed ran with no gate, no ask_user and no Ask me
    /// before. Now its start loads Cue's own copy, and names the session so the extension knows it's the hosted one.
    #[test]
    fn a_pi_on_this_mac_loads_cues_extension_unless_pi_has_it_installed() {
        let home = std::env::temp_dir().join(format!("cue-local-pi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("bin")).unwrap();
        let fake = home.join("bin/pi");
        std::fs::write(&fake, "#!/bin/sh\necho \"session=$CUE_PI_SESSION args=$*\"\n").unwrap();
        std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let ext = home.join("cue.ts");
        std::fs::write(&ext, "// gate").unwrap();
        let s = Spec { agent: Agent::Pi, cwd: home.clone(), ..spec(Start::New("P1".into())) };
        let c = command(&s).unwrap();
        let var = |k: &str| c.get_envs().find(|(n, _)| *n == k).and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
        assert_eq!(var(PI_SESSION_ENV).as_deref(), Some("P1"));
        assert_eq!(var("CUE_PI_EXTENSION"), Some(crate::hosted::pi_extension().to_string_lossy().into_owned()));
        // The script your shell runs (-lic), run here by sh with the stand-in Pi on PATH.
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let run = || {
            let out = Command::new("/bin/sh").arg("-c").args(&args[1..]).env_clear().env("HOME", &home).env("PATH", home.join("bin")).env("CUE_CWD", &home).env("CUE_AGENT_PATH", "/usr/bin:/bin").env(PI_SESSION_ENV, "P1").env("CUE_PI_EXTENSION", &ext).output().unwrap();
            String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
        };
        assert_eq!(run().trim(), format!("session=P1 args=-e {} --mode rpc --session-id P1", ext.display()));
        std::fs::create_dir_all(home.join(".pi/agent/extensions")).unwrap();
        std::fs::write(home.join(".pi/agent/extensions/cue.ts"), "// gate").unwrap();
        assert_eq!(run().trim(), "session=P1 args=--mode rpc --session-id P1", "installed: Pi loads it itself");
        // A Claude gets neither.
        let claude = command(&spec(Start::New("C1".into()))).unwrap();
        assert!(!claude.get_envs().any(|(k, _)| k == PI_SESSION_ENV || k == "CUE_PI_EXTENSION"));
        assert!(for_machine(&s).unwrap().env.contains(&(PI_SESSION_ENV.to_string(), "P1".to_string())), "on a machine too");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_fresh_start_has_an_id_of_its_own() {
        let (a, b) = (Start::fresh(), Start::fresh());
        assert_ne!(a.session_id(), b.session_id());
        assert_eq!(a.session_id().len(), 36);
    }
}
