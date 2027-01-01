use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One line of conversation shown as context next to a request.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Ctx {
    pub role: String,
    pub text: String,
}

/// Part of a message of yours Cue put words of its own around: that part as it was sent, and your own words in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wrapped {
    pub sent: String,
    pub words: String,
}

/// One step of a session's back-and-forth: what the agent said or asked, what you said or decided.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Exchange {
    /// "agent" | "you" | "peer" (another agent session sent it)
    pub role: String,
    pub text: String,
    pub at_ms: u64,
    /// Images you sent with it (paths under uploads/ in Cue's data folder).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    /// For "peer" (one it got): the session that sent it, by the name Cue shows for it (else Claude's name for it,
    /// else "another agent").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// For "peer" (one it got): the sending session's project, when Cue knows that session.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// For "peer": the sending session's id, when Cue knows it (it sent through its hook, #472). The lead's chat
    /// finds its Desk and item from it, to show a message from another Desk across the chat.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from_sid: String,
    /// For "peer" (one it sent with SendMessage, hub/peer_sends.rs): who to, by the name it used.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// The same session's id, when that name is one Cue knows (its name in Cue, or Claude's name for it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to_sid: String,
    /// One it sent: "sending" (its SendMessage call is out) · "waiting" (it went; no answer yet) · "answered" (that
    /// session wrote back) · "failed" (it didn't go: `why`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sent: String,
    /// One it sent that failed: why, in Claude Code's words ("No agent named 'x' is reachable.").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// One it sent that was answered: when the answer came (that message's `at_ms`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub answered_ms: u64,
    /// One it sent: its SendMessage call's id, so the call's result finds it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub send_id: String,
    /// Yours, typed into the terminal, but the agent never took it as a message (it may have run as a
    /// command, or still be sitting in its box). Cue says so on the bubble.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsent: bool,
    /// Yours, typed into the terminal, and Cue hasn't yet seen the agent take it (its hook, its transcript,
    /// or a dialog it opened). Cue keeps looking for a while; the bubble shows a faint ring meanwhile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending: bool,
    /// Yours, not sent (`unsent`) because the session it went to didn't wake for it: Cue started its agent again to
    /// take it, and the agent ended before taking it, or wouldn't start (#857; a slow one is only `slow`, #1343).
    /// The bubble says the session didn't wake, with Try again and Send to a fresh session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_wake: bool,
    /// Yours, still on its way (`pending`): where it is, from facts, not a stopwatch (#1345): "waiting" (to start: Cue
    /// starts a few sessions at a time), "starting" (Cue is starting its agent for it), "connection" (held while the
    /// connection to its machine is down, #1346), "received" (cue-host has it in the session's inbox), "not_reading"
    /// (cue-host says the agent isn't reading its input: Cue starts it again once it's idle a while, #1361), "delivered"
    /// (all of it is in the agent's input), "queued" (handed to it mid-turn: it reads it at its next step), "not_started"
    /// (it has it and answers Cue, but minutes on hasn't begun on it, #2039), "still_starting" and "start_hook" (its
    /// process isn't up yet after a while, and for "start_hook" a start hook of it is running, #2162), "stuck" (Cue
    /// started it again once for this, and it still hasn't read it, #2162). Read is it being taken (`pending` off).
    /// Cue keeps waiting and closes nothing at work. Empty once it's taken or settled otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub step: String,
    /// Yours, sent now (⌘↵) right after the one above, before it was answered: stopping its turn put that
    /// one back into Claude Code's box and this was typed after it, so the agent got both as one message.
    /// The text is what you typed; the bubble says it went with the one above (sessions/thread.rs note_with).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    /// Yours, still on its way: its host said all of it is in the agent's input (#1384). Only such a message is
    /// settled by a turn starting: a turn that starts before it's in (a compaction's closing lines) didn't read it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_in: bool,
    /// Yours, handed to a Claude Code session Cue runs under this id (#2023): queued mid-turn, Edit and Cancel take it
    /// back by it (Claude Code's own cancel request). Empty for any other message.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub msg_id: String,
    /// Yours, sent or kept with words of Cue's around them ("About #12 (its title): …"): each such part, and your own
    /// words in it (sessions/own_words.rs), so Edit and Cancel give back just yours. Empty: all of it is yours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrapped: Vec<Wrapped>,
    /// How this message of yours got to the agent, step by step: typed where, Enter pressed again, who
    /// said it was taken (its prompt hook, its log, a dialog it opened), or why Cue said it didn't go.
    /// The last few steps only; a line each, so the question "which path flagged it" has an answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delivery: Vec<Delivery>,
    /// Yours, said by voice: the agent also got a line from Cue asking for a short spoken answer (from its
    /// prompt hook, or after your words). The bubble says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voice: bool,
    /// Yours: the text a prompt hook added to ask the agent for its status list (the hook's, not Cue's), read
    /// from the transcript when the turn ends. The bubble has a note that opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_ask: Option<String>,
    /// Yours: how you answered a permission or a question (Allow, an option picked), not a message you wrote.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub decision: bool,
    /// Yours, sent later than you wrote it (kept in Cue while it worked, or queued and read when its turn ended):
    /// when you wrote it, so the chat draws it there, where it stood while it waited. 0: `at_ms` is that time.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub written_ms: u64,
    /// In the thread as yours ("you"), but Cue wrote it: one of its own messages to the session (a brief, a nudge, a
    /// lead's note, a check line to redo…, #836), known as Cue's when it was sent (sessions/cue_said.rs). The chat
    /// draws it as Cue's, never as your bubble.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cue: bool,
    /// Yours for certain (#2069): sent by you from Cue (typed, dictated, a card's button, the add-on) or typed into
    /// its own terminal and reported by it, never a message Cue or a lead sent (sessions/by_you.rs). Only these are
    /// your words to the session as its Desk lead is shown them. Not saved: after a restart, none are.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_you: bool,
    /// Cue's (`cue`) only: what kind of message it is ("brief", "nudge"… sessions/cue_said.rs Kind), set where it was
    /// sent (#837).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// A kept message (Session::held) only: the parts of it that are Cue's, kept with yours (#836). Your bubble shows
    /// the rest; they go after yours, a message of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cue_parts: Vec<String>,
    /// Each of `cue_parts`' kind (Kind::as_str), in the same order, saved with them (#1909): Cue's memory of its own
    /// words is gone after a restart, and a part kept through one still goes as Cue's, never as yours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cue_kinds: Vec<String>,
    /// A turn's reply ("agent") only: who the turn it ends answers, stamped by the hub as it's noted (#1439,
    /// sessions/answers.rs): "you" when what the turn took in holds any message of yours, "cue" when it was only
    /// Cue's (a notice, a session's question, another Desk's message). Empty: from before the stamp, or no turn known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answers: String,
    /// The same reply's turn: the moments (`at_ms`) of the messages it took in, oldest first, so the window puts a
    /// reply to Cue under the very notice it answers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub took: Vec<u64>,
    /// The requests of yours it serves (#1534), each tagged by when it was opened: your message's own `at_ms`, or the
    /// moment Cue passed your answer (to an ASK, held steps, a Yes / No card) to the session. On Cue's message (`cue`):
    /// the tags it was sent with (sessions/cue_said.rs), as an answer to a reply that served them, or your answer. On
    /// a turn's reply: every tag of what its turn took in (sessions/answers.rs), so it `answers` you.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reqs: Vec<u64>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// One step of a message's way to the agent (see `Exchange::delivery`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Delivery {
    pub at_ms: u64,
    pub what: String,
}

/// An image attached in Cue (base64, optionally as a data: URL).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Upload {
    pub name: String,
    pub mime: String,
    pub data: String,
}

/// One piece of a finished turn; `hooked` = written after a Stop hook sent the agent back to work.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TurnPart {
    pub text: String,
    pub hooked: bool,
}

/// Where a request came from — enough to label it and to jump back to its terminal.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub harness: String,
    pub session_id: String,
    pub cwd: String,
    pub transcript_path: String,
    pub tty: String,
    pub agent_pid: Option<i32>,
    pub term_program: String,
    pub iterm_session_id: String,
    pub tmux_pane: String,
    pub wezterm_pane: String,
    pub kitty_window_id: String,
    pub kitty_listen_on: String,
    /// The machine it runs on (+ New → Machine), reached over SSH; empty for this Mac.
    pub machine: String,
    /// A session Cue hosts (docs/dev/cue-hosted-sessions.md): Claude Code started by Cue with no terminal,
    /// its messages, answers and Stop handed to it directly (hub/hosted.rs). No tab to go to, nothing to type into.
    pub hosted: bool,
}

/// Every message a client sends on the socket. One JSON object per line.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// A blocking decision: permission or question. The connection stays open until answered.
    Ask {
        #[serde(flatten)]
        origin: Origin,
        kind: String,
        #[serde(default)]
        tool_name: String,
        #[serde(default)]
        tool_input: Value,
        #[serde(default)]
        suggestions: Value,
        #[serde(default)]
        context: Vec<Ctx>,
        /// The agent inside the session that asks (Claude Code's `agent_id` on a hook fired from within a
        /// background agent or teammate: the id its log and its task go by); "" for the session itself.
        #[serde(default)]
        agent_id: String,
    },
    /// Ask me before (desk/one_way.rs): a tool call about to run that is one of the steps Cue checks. Cue answers
    /// {"type":"pass"} when its project's Desk doesn't ask first about it; else it's an ask like `Ask`, and the
    /// connection stays open until answered.
    Guard {
        #[serde(flatten)]
        origin: Origin,
        #[serde(default)]
        tool_name: String,
        #[serde(default)]
        tool_input: Value,
        /// The kinds the sender saw (the hook, which can read the session's branch); empty: Cue reads them from
        /// `tool_input` itself, with `branch`.
        #[serde(default)]
        hits: Vec<String>,
        /// The branch checked out in the session's folder, when the sender knows it (Pi).
        #[serde(default)]
        branch: String,
        #[serde(default)]
        agent_id: String,
        /// The sender read `hits` itself, so empty means none (sent for an edit or a git command, #483).
        #[serde(default)]
        checked: bool,
    },
    /// Fire-and-forget lifecycle event: stopped (waiting for you), active, ended.
    Event {
        #[serde(flatten)]
        origin: Origin,
        event: String,
        #[serde(default)]
        message: String,
        /// The whole final turn, when the harness can tell (see TurnPart).
        #[serde(default)]
        turn: Vec<TurnPart>,
        /// Set when another agent drives this session (e.g. "its lead (…)", from CUE_DRIVEN_BY): its finished
        /// turn is that agent's to handle, not yours.
        #[serde(default)]
        driven_by: String,
        /// Claude's id for the prompt behind an "active" event: lets Cue ask the transcript who sent it.
        #[serde(default)]
        prompt_id: String,
        /// For "failed" (a turn that ended on an API error): Claude Code's error type, e.g. "rate_limit".
        #[serde(default)]
        error_type: String,
        /// For "active": you said it by voice, and the prompt hook added the line asking for a short spoken answer.
        #[serde(default)]
        voice: bool,
    },
    /// From Claude Code's status line: the plan's usage (its `rate_limits` object, plan users only), and
    /// that session's cost so far (`cost.total_cost_usd`, everyone).
    Usage {
        #[serde(default)]
        rate_limits: Value,
        #[serde(default)]
        session_id: String,
        #[serde(default)]
        cost: Option<f64>,
        /// Its context window in tokens (`context_window.context_window_size`).
        #[serde(default)]
        window: Option<u64>,
        /// The machine it runs on (empty: this Mac). A machine's window is that session's alone.
        #[serde(default)]
        machine: String,
    },
    /// Sent on an open Ask connection when the agent got its answer somewhere else.
    Resolved {
        #[serde(default)]
        by: String,
        #[serde(default)]
        behavior: String,
    },
    /// Control: snapshot of everything.
    List,
    /// Control: how Cue is holding up (locking::stats): the main thread's answer times, waits for busy
    /// locks, reentries, resident memory. What the soak harness reads.
    Probe,
    /// Control: what the window looks like to the pointer and the keyboard now (hub/page_look.rs). Read only.
    Page,
    /// Control: answer an item (what the UI does; also used by tests and cue-ctl).
    Respond { id: String, decision: Decision },
    /// Control: jump to an item's terminal.
    Focus { id: String },
    /// Control: type a reply into a finished session's terminal.
    Reply {
        id: String,
        text: String,
        #[serde(default)]
        images: Vec<Upload>,
    },
    /// Control: send a message to a live session (working or not).
    SendTo {
        session_id: String,
        text: String,
        #[serde(default)]
        images: Vec<Upload>,
        /// Interrupt it first if it's mid-turn, so this is handled right away.
        #[serde(default)]
        now: bool,
    },
    /// Control: stop a session mid-turn (Esc in its terminal; Pi aborts directly).
    Interrupt {
        session_id: String,
    },
    /// A harness that can take replies directly (Pi): keep this connection open, and Cue sends
    /// {"type":"reply","text":…} down it instead of typing into a terminal.
    Subscribe {
        #[serde(flatten)]
        origin: Origin,
        /// The commands the session offers (Pi: its extensions' commands, prompt templates, skills),
        /// for the "/" menu in its box. Pi's built-ins Cue knows itself.
        #[serde(default)]
        commands: Vec<AgentCmd>,
    },
    /// On a subscribe connection: the session's commands again (Cue asked with {"type":"commands"}:
    /// Refresh under the "/" menu).
    Commands {
        #[serde(default)]
        commands: Vec<AgentCmd>,
    },
}

/// A slash command as an agent reports it (Pi's SlashCommandInfo).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct AgentCmd {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// "extension", "prompt" or "skill" (Pi).
    #[serde(default)]
    pub source: String,
}

/// Your answer, harness-neutral. The hook / extension maps it to its harness's format.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Decision {
    /// "allow" | "deny" | "allow_always"
    pub behavior: String,
    /// Deny reason, or the "do this instead" instruction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Question answers: { "<question text>": "<answer>" }.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<Value>,
    /// For allow_always: which of the harness's own suggestions to apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permission: Option<Value>,
}

/// One answered item in brief, for today's numbers in History (which count every answer of the
/// last day, however short the History list is kept).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub session_id: String,
    pub project: String,
    pub status: String,
    pub created_ms: u64,
    pub resolved_ms: u64,
    pub outcome: String,
}

impl Answer {
    pub fn of(it: &Item) -> Self {
        Answer { session_id: it.origin.session_id.clone(), project: it.project.clone(), status: it.status.clone(), created_ms: it.created_ms, resolved_ms: it.resolved_ms.unwrap_or(0), outcome: it.outcome.clone() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    /// "permission" | "question" | "waiting"
    pub kind: String,
    #[serde(flatten)]
    pub origin: Origin,
    pub project: String,
    pub tool_name: String,
    pub tool_input: Value,
    pub suggestions: Value,
    pub context: Vec<Ctx>,
    pub message: String,
    /// What the agent wrote after a Stop hook made it continue (shown collapsed under the answer).
    #[serde(default)]
    pub followup: String,
    /// A finished-turn card for a turn that was interrupted (Esc), not one that finished: it's waiting
    /// at "What should Claude do instead?" until you say something ("continue" picks it back up).
    #[serde(default)]
    pub interrupted: bool,
    /// Sent to the back of the queue: the card sorts by this instead of created_ms. Its row still
    /// shows created_ms (the age) — sending it back doesn't make the turn any younger.
    #[serde(default)]
    pub back_ms: Option<u64>,
    pub created_ms: u64,
    /// "pending" | "answered" | "answered_elsewhere" | "gone"
    pub status: String,
    pub outcome: String,
    pub resolved_ms: Option<u64>,
    /// Images you sent with your reply (paths under uploads/ in Cue's data folder).
    #[serde(default)]
    pub images: Vec<String>,
    /// The session's last few exchanges before this card — the "what is this about?" context.
    #[serde(default)]
    pub thread: Vec<Exchange>,
    #[serde(skip)]
    pub tool_use_id: Option<String>,
    /// The agent's own id for what it asks (a hosted session's request), so the same ask arriving again finds its
    /// open card instead of making a second one.
    #[serde(skip)]
    pub request_id: Option<String>,
    #[serde(skip)]
    pub scan_from: u64,
    /// Opened while the session sat at its prompt (a command's dialog, like /model's picker): answering
    /// it starts no turn, so the session goes back to its prompt, not to Working.
    #[serde(skip)]
    pub at_prompt: bool,
    /// Asked by one of the session's agents (a background agent or teammate), not the session itself: its id
    /// (the steps feed's helper id) and what it goes by, so the window shows the ask on that agent's row and a
    /// card can name it. "" for the session's own asks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent_name: String,
    /// A permission to run something its project counts one-way (desk/one_way.rs call_hits: a push to main, say), or one Ask me before stopped (hub/guard.rs):
    /// the crew page answers it only with a click, never a key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_way: bool,
    /// An ask a project's Desk lead wrote as an ASK: line (desk/): it is tagged with its project's Desk, and
    /// the answer goes back to the lead as a message.
    #[serde(default, alias = "from_dispatch", skip_serializing_if = "std::ops::Not::not")]
    pub desk: bool,
    /// A Desk session's landing clean-up question its Desk lead has first (desk/hub/lead/cleanup.rs, #349): the Desk
    /// item it's about. Not shown to you until the lead passes it on or its time is up.
    #[serde(skip)]
    pub lead_has: Option<String>,
}

pub use crate::clock::now_ms;

/// A folder's own name ("fix-locks"): what a session there is called until you name it.
pub fn folder_of(cwd: &str) -> String {
    std::path::Path::new(cwd)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// A folder's own project, before anything you said: on this Mac its git repository, by its main
/// checkout's name, so every worktree of `cue` is `cue`; outside a repository, and on another machine
/// (its repository isn't read from here), the folder's own name.
pub fn own_project(cwd: &str, machine: &str) -> String {
    // A copy made for one piece of work (a Desk item's or an agent's, under <checkout>/.claude/worktrees/<name>) is
    // its checkout's project, never one named after the copy ("desk-671"), also once the copy is gone.
    if let Some((checkout, _)) = cwd.split_once("/.claude/worktrees/") {
        if !checkout.is_empty() {
            return own_project(checkout, machine);
        }
    }
    let repo = if machine.is_empty() { crate::logs::repos::repo_root(cwd) } else { None };
    repo.map(|r| crate::logs::repos::repo_name(&r)).unwrap_or_else(|| folder_of(cwd))
}

/// The project a folder belongs to, by three rules, the first that says one:
/// 1. you put the folder, or one it's in, in a project (+ New's Project, or Move to project; Settings'
///    project.folders). On this Mac a repository is put in as a whole, by its main checkout, so its
///    worktrees follow; a folder above a repository doesn't reach into it.
/// 2. its repository says so: `"project": "<name>"` in its .cue/actions.json (a docs or plugin repo that
///    goes with another).
/// 3. its own (`own_project`): the git repository, else the folder.
pub fn project_at(cwd: &str, machine: &str) -> String {
    project_said(cwd, machine, &crate::config::folders_put()).unwrap_or_else(|| own_project(cwd, machine))
}

/// `project_at` for a folder on this Mac, decided once and kept (a new Desk's project, #1869): its repository looked
/// up first, so a folder put in a project above the repository doesn't reach into it while that lookup is out. None
/// when the lookup doesn't come back in time (the caller says so rather than keep a wrong project).
pub fn project_at_known(cwd: &str) -> Option<String> {
    crate::logs::repos::known_within(cwd, std::time::Duration::from_secs(5))?;
    Some(project_at(cwd, ""))
}

/// Rules 1 and 2 of `project_at`, with your folders already read: None when neither says one.
pub fn project_said(cwd: &str, machine: &str, put: &std::collections::HashMap<String, String>) -> Option<String> {
    said_how(cwd, machine, put).map(|(p, _)| p)
}

/// A folder's project and which rule said it: "put" (you), "repo-says" (its .cue/actions.json), "repo"
/// (its git repository) or "folder" (its own name). For + New's Project line.
pub fn project_how(cwd: &str, machine: &str) -> (String, &'static str) {
    if let Some(said) = said_how(cwd, machine, &crate::config::folders_put()) {
        return said;
    }
    let repo = machine.is_empty() && crate::logs::repos::repo_root(cwd).is_some();
    (own_project(cwd, machine), if repo { "repo" } else { "folder" })
}

fn said_how(cwd: &str, machine: &str, put: &std::collections::HashMap<String, String>) -> Option<(String, &'static str)> {
    let cwd = cwd.trim_end_matches('/');
    if cwd.is_empty() {
        return None;
    }
    if !machine.is_empty() {
        // Never a look at that path on this Mac: by the folders you put in alone.
        return std::path::Path::new(cwd).ancestors().find_map(|d| put.get(&format!("{machine}:{}", d.display())).map(|p| (p.clone(), "put")));
    }
    let facts = crate::logs::repos::facts(cwd).unwrap_or_default();
    let top = facts.top.as_deref();
    let mut said = None;
    for d in std::path::Path::new(cwd).ancestors() {
        if let Some(p) = put.get(&d.to_string_lossy().to_string()) {
            said = Some(p.clone());
            break;
        }
        if top == Some(d) {
            break;
        }
    }
    let repo = top.and(facts.root.as_ref());
    said.or_else(|| repo.and_then(|r| put.get(&r.to_string_lossy().to_string()).cloned()))
        .map(|p| (p, "put"))
        .or_else(|| facts.declared_top.clone().map(|p| (p, "repo-says")))
        .or_else(|| facts.declared_root.clone().map(|p| (p, "repo-says")))
}

/// Where Move to project puts a folder: a repository's main checkout (all of it, worktrees too), else the
/// folder; "<machine>:<folder>" on another machine.
pub fn put_key(cwd: &str, machine: &str) -> String {
    let cwd = cwd.trim_end_matches('/');
    if !machine.is_empty() {
        return format!("{machine}:{cwd}");
    }
    crate::logs::repos::repo_root(cwd).map(|r| r.to_string_lossy().to_string()).unwrap_or_else(|| cwd.to_string())
}

/// The project a folder on this Mac belongs to (`project_at`).
pub fn project_of(cwd: &str) -> String {
    project_at(cwd, "")
}

/// The project a session's records keep: its folder's own (`own_project`). The window's state shows the
/// one you said in its place, where you said one (hub snapshot), so taking that back needs no rewrite.
pub fn project_of_origin(o: &Origin) -> String {
    own_project(&o.cwd, &o.machine)
}

/// Whether `text` asks something: a line or sentence of it ends in "?".
pub fn asks_you(text: &str) -> bool {
    text.match_indices('?').any(|(i, _)| text[i + 1..].chars().next().map_or(true, char::is_whitespace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_made_for_one_piece_of_work_is_its_checkouts_project_even_once_gone() {
        assert_eq!(own_project("/nowhere/cue/.claude/worktrees/desk-671", ""), "cue");
        assert_eq!(own_project("/nowhere/cue/.claude/worktrees/agent-ab12/src", ""), "cue");
        assert_eq!(own_project("/nowhere/cue/.claude/worktrees/desk-9", "box"), "cue");
        assert_eq!(own_project("/nowhere/cue", ""), "cue");
    }

    #[test]
    fn a_folder_put_in_a_project_above_a_repository_doesnt_reach_into_it_once_the_repository_is_read() {
        // #1869: a Desk made on a new repository under a folder put in another project took that project, as the
        // repository's lookup wasn't back yet. Read first, the repository is its own.
        let base = std::env::temp_dir().join(format!("cue-model-{}", std::process::id()));
        let repo = base.join("web-app");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let repo_s = repo.to_string_lossy().to_string();
        let put: std::collections::HashMap<String, String> = [(base.to_string_lossy().to_string(), "other-app".to_string())].into();
        assert!(crate::logs::repos::known_within(&repo_s, std::time::Duration::from_secs(60)).is_some());
        assert_eq!(project_said(&repo_s, "", &put), None, "the folder above doesn't say the repository's project");
        assert_eq!(own_project(&repo_s, ""), "web-app");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_window_from_a_machine_says_which_and_this_macs_says_none() {
        let from = |line: &str| match serde_json::from_str::<ClientMsg>(line).unwrap() {
            ClientMsg::Usage { session_id, window, machine, .. } => (session_id, window, machine),
            _ => panic!("not usage"),
        };
        assert_eq!(from(r#"{"type":"usage","session_id":"s","window":200000,"machine":"box"}"#), ("s".into(), Some(200_000), "box".into()));
        assert_eq!(from(r#"{"type":"usage","rate_limits":{},"session_id":"s","cost":1.5,"window":1000000}"#), ("s".into(), Some(1_000_000), String::new()), "this Mac's hook, as it always sent it");
    }
}
