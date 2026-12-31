//! The in-memory queue. Everything that changes state goes through here; a change is drawn soon after
//! (redraw.rs: the window's state, the dock badge), and new items notify.

use crate::model::*;
use crate::transcript;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

pub(crate) mod activity;
pub(crate) mod asks;
pub(crate) mod cache_tick;
mod cancel_send;
#[cfg(test)]
pub(crate) use cancel_send::CANCELLED;
mod close_cold;
pub(crate) mod idle_cap;
pub(crate) mod crew_log;
pub(crate) use crate::desk::hub::away::pause::pause_view as desk_pause_view;
/// Since when (ms) Cue hasn't reached `machine`: None while it answers.
pub(crate) fn machine_quiet_since(st: &Store, machine: &str) -> Option<u64> {
    st.unreachable.contains(machine).then(|| st.unreachable_since.get(machine).copied().unwrap_or(0)).filter(|s| *s > 0)
}

/// Since when (ms) `machine` has answered without being able to run Cue's check (#1358): None while it can.
pub(crate) fn machine_busy_since(st: &Store, machine: &str) -> Option<u64> {
    st.busy_since.get(machine).copied().filter(|s| *s > 0)
}

/// `machine` marked as not answering since `since` (ms), as the sweep marks it (a test's).
#[cfg(test)]
pub(crate) fn machine_quiet_from(st: &mut Store, machine: &str, since: u64) {
    st.unreachable.insert(machine.to_string());
    st.unreachable_since.insert(machine.to_string(), since);
}

/// `machine` answering again, as the sweep marks it (a test's).
#[cfg(test)]
pub(crate) fn machine_back(st: &mut Store, machine: &str) {
    st.unreachable.remove(machine);
    st.unreachable_since.remove(machine);
}

#[cfg(test)]
pub(crate) fn desk_pause_words() -> &'static str {
    crate::desk::hub::away::pause::PAUSE_WORDS
}
pub(crate) use crate::desk::hub::away::away::sweep_words as desk_away_sweep_words;
pub(crate) use crate::desk::hub::landing::copies::OldCopies;
pub(crate) use crate::desk::hub::lead::run::DeskClaim;
pub(crate) use crate::desk::hub::lead::checks::builds_this_cue;
#[cfg(test)]
pub(crate) use crate::desk::hub::stall::stuck::{PROMPT_MS, SILENT_MS};
#[cfg(test)]
pub(crate) use crate::desk::hub::away::away_holds::HELD_WORDS;
pub(crate) use crate::desk::hub::landing::trees::tree_line;
mod doing;
mod events;
mod gave_up;
mod guard;
mod hand_off;
mod hand_off_note;
pub(crate) use hand_off_note::{handoff_continue_now, handoff_cue_ahead, handoff_cue_now, handoff_fresh_now, handoff_fresh_with, handoff_keep_now, local_log, notice_handoff, notice_handoff_in, record_insight, AHEAD_ALL, AHEAD_DESK, AHEAD_FULL, AHEAD_SESSION, AHEAD_YOU, CUE_HANDOFF};
mod history;
mod helpers_gone;
pub(crate) mod inbox;
mod inbox_files;
mod inbox_screen;
pub(crate) mod hosted;
mod hosted_compact;
mod hosted_fork;
mod hosted_start;
mod hosted_again;
mod own_words;
mod cue_restart;
mod message_step;
mod needs_sound;
mod not_reading;
mod kept_history;
mod kept_tick;
mod live_writes;
mod log_paths;
pub(crate) use log_paths::{codex_log, codex_sessions_dir, pi_log, pi_sessions_dir, steps_path};
pub(crate) mod page_look;
mod peer_sends;
mod picking_up;
pub(crate) mod ports;
mod projects;
pub(crate) mod quiet;
mod quitting;
mod redraw;
mod resuming;
mod rest;
pub(crate) use rest::nothing_going;
pub(crate) use resuming::{closed_record, end_session, resume_parked_session, resume_record, ALREADY_RUNNING, CLOSED_DAYS, CLOSED_MAX};
mod reviews;
pub(crate) mod said_yes;
mod saves;
mod send;
mod send_at;
mod take_back;
pub use take_back::TakenBack;
#[cfg(test)]
pub(crate) use take_back::TOO_LATE as TAKE_BACK_TOO_LATE;
mod typed_watch;
#[cfg(test)]
pub(crate) use send_at::probe as send_at_probe;
mod sessions;
mod renames;
mod shown;
mod state_since;
mod starting;
mod machine_trust;
mod mcp;
pub(crate) use machine_trust::{is_trust_card, waits_only_on_trust};
pub(crate) mod machine_rules;
pub(crate) use starting::{start_hosted, start_session, start_session_with, StartOpts, UNTRUSTED};
pub(crate) mod team;
// Moved into team/ (refactor step 1c); Loops (loops/) still names it here.
pub(crate) use team::out as team_out;
mod store_access;
mod terminal_only;
mod pi_commands;
mod codex_commands;
mod hosted_allow;
pub(crate) use terminal_only::{claude_screens, Own};
pub(crate) use pi_commands::PI_RUNS;
pub(crate) use codex_commands::CODEX_RUNS;
pub(crate) mod today;
mod turn_end;
mod turn_once;
mod usage;
// Loops (docs/cue-loops.md): the runner and the hooks the hub calls.
pub(crate) mod loops;

pub use history::{split_turn, summary};
pub use asks::NewAsk;
pub use hosted::HostedStart;
pub use quitting::EndsWithCue;
pub use team::FileStat;

/// What an open Ask connection is told.
pub enum Reply {
    Decision(Decision),
    /// Answered elsewhere / session gone: the client should exit without deciding.
    Cancel(String),
}

#[derive(Default)]
pub(crate) struct Store {
    /// Each Claude Code session's cost so far, from its status line (shown in the chat's tab).
    pub(crate) costs: HashMap<String, f64>,
    pub(crate) items: Vec<Item>,
    history: kept_history::History,
    /// Every answer of the last day, newest first (History's today numbers; the list above is capped).
    answers: Vec<Answer>,
    pub(crate) waiters: HashMap<String, oneshot::Sender<Reply>>,
    next: u64,
    /// When each session last started a turn — how a typed reply is confirmed as submitted.
    active_at: HashMap<String, u64>,
    /// When Cue last stopped a session's turn itself to send a message now (⌘↵): the interrupt that
    /// leaves in its transcript is Cue's, with your message on its way, not a turn you stopped.
    stopped_to_send: HashMap<String, u64>,
    /// When each session's kept message is tried again by the tick, and how often it was (kept_tick.rs).
    kept_tries: HashMap<String, (u64, u32)>,
    /// Hosted sessions whose turn Cue ended by their log, with its last words: that turn's own end, come late, says
    /// nothing twice (kept_tick.rs).
    ended_by_log: HashMap<String, String>,
    /// Hosted sessions whose last turn is over and no other begun: a line of it come late starts nothing (kept_tick.rs).
    hosted_over: HashSet<String>,
    /// The name of the turn's end each hosted session reports next (turn_once.rs).
    hosted_ending: HashMap<String, String>,
    /// When Cue last pressed Esc in a session for you (its Stop button): Claude Code hands the stopped prompt
    /// back to its box, so a message typed in soon after needs a blank line before it, or the two go as one.
    /// By the forward-only clock (clock::now_mono_ms).
    escaped: HashMap<String, u64>,
    /// A hosted turn Cue stopped (your Stop, or Send now on a queued message), until that turn's end comes back:
    /// Claude ends a stopped turn as an error, which is the stop, not something that went wrong. `true`: you
    /// stopped it (it's left stopped); `false`: Cue did, to send your queued message now.
    hosted_stopped: HashMap<String, bool>,
    /// How many background agents a hosted session has at work (named crew or not), by Claude's latest list of its
    /// background tasks: stopping its turn would stop them too, so Send now doesn't (#1675).
    hosted_agents: HashMap<String, usize>,
    /// A hosted turn's reply that was an API error (its kind, its words), until that turn's end comes back: the
    /// end is then that error (a usage limit: stopped on the limit, with Cue's carry-on), not a reply.
    hosted_api_error: HashMap<String, (String, String)>,
    /// Hosted sessions that wrote words of their own since their last turn ended (#1933). A turn that wrote none (Claude
    /// woke it for a background agent's end and it had nothing to add) has no reply: read from its log, "what it wrote
    /// since your last prompt" is the reply before, in its chat already.
    hosted_said: HashSet<String>,
    /// A paused hosted session Cue started again for a message (`wake_hosted`), until it takes it: the process it
    /// started. It ending before it takes the message means it didn't wake (#857); a slow one is waited for (#1345).
    hosted_waking: HashMap<String, i32>,
    /// How many changes to each session's MCP servers are under way (mcp.rs).
    mcp_changing: HashMap<String, usize>,
    /// When a resting session was last started to be asked about its MCP servers (mcp.rs): it rests again as long
    /// after that as after a turn.
    mcp_woken: HashMap<String, u64>,
    /// Of those, the ones Cue started again by itself (not reading, Send again, its agent closing before it read,
    /// #1468), by the process it started: while that's the one waking, a message all in it says Starting it. A wake
    /// from rest isn't one.
    hosted_started_again: HashMap<String, i32>,
    /// Hosted sessions whose turn started while the oldest message on its way wasn't all in its input yet (#1384):
    /// it's settled as that turn's once its host says it is, while the turn lasts.
    turn_start_unsettled: HashSet<String>,
    /// Messages of yours being taken back from hosted sessions (take_back.rs).
    take_backs: take_back::TakeBacks,
    /// When Cue last started a hosted session again by itself because it wasn't reading its input (#1361,
    /// not_reading.rs): once in a while at most, so one that won't read is never started over and over.
    not_reading_restarted: HashMap<String, u64>,
    /// Hosted sessions asked whether they read their input, not answered yet (not_reading.rs).
    reading_asked: HashSet<String>,
    /// The message (its words, when it was sent) each of them is left to read in its own time: it reads its input.
    left_to_read: HashMap<String, (String, u64)>,
    /// Hosted sessions Cue is starting again for a message, and when it began (quiet.rs): only a few at once.
    start_slots: HashMap<String, u64>,
    /// Cue's notices to a resting hosted session, in order, with their kind (quiet.rs): it isn't woken for them;
    /// they go after the next message that reaches it.
    notices_later: HashMap<String, Vec<(String, crate::sessions::Kind)>>,
    /// A resting hosted session Cue started again for another session's message (peer_sends.rs), until it takes it:
    /// each message handed it meanwhile, whose (the sender's id, its SendMessage call) and what it said. Not taken in
    /// time, or its process ending first, none of them went.
    peer_waking: HashMap<String, Vec<peer_sends::PeerWake>>,
    /// A hosted Claude sent `/rename` (renames.rs `rename_hosted`), until the turn it reports for it ends (or this
    /// time passes): that turn is the command's, not work, so it isn't shown.
    hosted_renaming: HashMap<String, u64>,
    /// A hosted Codex's Compact Cue asked for, until its compaction ends or goes overdue (codex_commands.rs): one at a
    /// time.
    codex_compacts: HashMap<String, codex_commands::CodexCompact>,
    /// Every live session and its recent activity (the Working column and the 30-minute bars).
    pub(crate) sessions: crate::sessions::Sessions,
    /// Sessions you deleted while Cue ran, and when: an answer of theirs from before then, still on its way to
    /// the database (saves.rs), isn't saved.
    purged: HashMap<String, u64>,
    /// Sessions with an ask answered while another of theirs still waited on you: back at work once the last
    /// of them closes, however it closes (asks.rs `finish`).
    answered_meanwhile: HashSet<String>,
    /// Answered cards whose save goes with the next draw's (saves.rs `save_answered_with_draw`).
    unsaved: Vec<history::Answered>,
    /// Sessions you parked (stopped, kept to resume), the latest parked first.
    pub(crate) parked: Vec<crate::sessions::Parked>,
    /// Cards with a notification in Notification Center — taken back once the card is gone. Only cards: other
    /// notifications (notify_about) are taken back by whoever posted them.
    notified: HashSet<String>,
    /// Sessions that take replies directly (Pi's extension): session id → (connection number, channel).
    subscribers: HashMap<String, (u64, tokio::sync::mpsc::UnboundedSender<Value>)>,
    next_sub: u64,
    /// The same sessions' origins and when they connected: a Pi session subscribes the moment it
    /// starts, so the Sessions view lists it before its first turn.
    subscribed: HashMap<String, (Origin, u64)>,
    /// The commands each subscribed session reported (its "/" menu), as Cue shows them.
    agent_commands: HashMap<String, Vec<crate::commands::Cmd>>,
    /// The commands each hosted Claude Code session said only its terminal has (terminal_only.rs).
    terminal_only: HashMap<String, Vec<String>>,
    /// The plan's usage from the status line (None until a status line forwards it).
    rates: Option<crate::usage::Rates>,
    codex_rates: Option<crate::logs::codex_usage::Rates>,
    /// Limits already announced (scope + reset), so each one notifies once going out and once coming back.
    told_out: HashSet<String>,
    told_back: HashSet<String>,
    /// When Cue last asked Claude Code whether a usage limit with no known reset is over (send_at.rs).
    limit_probed_ms: u64,
    /// Sessions told their cache is about to run out while waiting on you (cache_tick's heads-up, by the rule
    /// the card's countdown and the header's "going cold" use too): session → the expiry it was told
    /// about, once per expiry. (Answering in time is counted by the insights themselves: insight_events.)
    cold_warned: HashMap<String, u64>,
    /// Sessions a hand-off note was asked for (or held) ahead of their cache running out, by the expiry it
    /// was for: once per idle stretch.
    ahead_tried: HashMap<String, u64>,
    /// The board's cards on this Mac: their cache's expiry and their context, as of the last cache_tick
    /// (insights.js counts down from these; ipc::insight_states has the same shape).
    pub(crate) insight: HashMap<String, Value>,
    /// Teammates' reviews typed into their lead: `team:<lead>:<agent>` → (its lead, when). A lead takes one
    /// review at a time: Review waits until it's free again.
    review_sent: HashMap<String, (String, u64)>,
    /// When a review was last typed into each lead: it takes a moment to show as working.
    review_last: HashMap<String, u64>,
    /// Reviews asked for while their lead was busy, oldest first: each goes when its lead is free,
    /// one at a time. Saved, so a restart doesn't drop them.
    review_queue: Vec<QueuedReview>,
    /// Claude sessions missing from Claude Code's own list of running sessions, and since when: gone
    /// for GONE_AFTER_MS, they're ended in Cue (see `sweep`).
    missing: HashMap<String, u64>,
    /// Sessions that just ended in Cue, and when: their agent takes a moment to exit after its
    /// SessionEnd, and until it has, it isn't shown again as a session Cue hasn't heard from.
    just_ended: HashMap<String, u64>,
    /// Sessions that ended while Cue ran, newest first, each its record as it was and when it ended: what
    /// the window shows for one from the moment its row goes (its name with it), before the saved copy is
    /// asked for. The saved copy (db) is what a relaunch shows; this is the same list, had sooner.
    pub(crate) ended: VecDeque<(u64, crate::sessions::Session)>,
    /// The same, as each ended, until the next save (redraw.rs save_live) has written it: whatever changed
    /// since the save before its end (a rename just as it ended) reaches Closed after a relaunch.
    unsaved_ends: Vec<(u64, crate::sessions::Session)>,
    /// Your machines Cue couldn't reach on its last try: their sessions say so, and × removes them.
    unreachable: HashSet<String>,
    /// Since when (ms) each of those has been out of reach: a Desk item on one quiet too long is the lead's to ask about.
    unreachable_since: HashMap<String, u64>,
    /// Your machines that answered Cue's last try but couldn't run its check (out of processes or sessions, #1358),
    /// and since when (ms): not out of reach, and their sessions are kept as they were.
    busy_since: HashMap<String, u64>,
    /// Sessions Cue is restarting (stopped and started again: after an MCP change, or ⋯ → Restart session): see `Restart`.
    restarting: HashMap<String, Restart>,
    /// Each session's last few restarts, oldest first, for a line in its chat at the time it happened.
    /// SHORTCUT: kept while Cue runs, not saved: a relaunch drops the lines (the restart itself is
    /// done). Save them with the session (db) if they should outlive that.
    restarted: HashMap<String, Vec<Value>>,
    /// How many snapshots have been taken from the store (each takes the next number): their order (shown.rs).
    shown_seq: u64,
    /// Each project's Desk: its items, decisions and lead (desk.rs, desk/hub/lead/run.rs).
    pub(crate) desk: crate::desk::Desk,
    /// When each Desk holder's conversation on this Mac was last written (ms), read every second with the store let
    /// go (activity.rs note_holder_logs): a holder that wrote in the last minute is at work (#291).
    pub(crate) holder_logs: HashMap<String, u64>,
    /// When `holder_logs` was last read (ms): who counted as at work then.
    holder_logs_at: u64,
    /// Ask me before's cards still open (guard.rs), and your yes on one, kept a little while: it answers the agent's
    /// own ask about that same call (said_yes.rs, #1219).
    guard_cards: HashSet<String>,
    said_yes: Vec<said_yes::SaidYes>,
    needs_heard: needs_sound::Heard,
}

/// The store's part of the window's state, copied out under its lock: the cards and sessions as they are,
/// History's brief rows (shared, not copied), and the small parts already as JSON. Made into the state's
/// JSON (`view`) with the store let go.
struct StoreParts {
    items: Vec<Item>,
    history: Arc<Vec<Value>>,
    sessions: Vec<crate::sessions::Session>,
    parked: Vec<crate::sessions::Parked>,
    small: Value,
}

impl StoreParts {
    fn view(self) -> Value {
        let mut view = json!({
            "items": self.items,
            // History's rows in brief (kept_history.rs): a row opened asks for its card in full.
            "history": Value::Array(self.history.as_ref().clone()),
            "sessions": self.sessions,
            "parked": self.parked,
        });
        if let (Some(view), Value::Object(small)) = (view.as_object_mut(), self.small) {
            view.extend(small);
        }
        view
    }
}

/// What `snapshot` reads files for, from the store: the session ids Cue knows, the live sessions it hasn't
/// heard from yet, each Claude session's transcript, and every folder in play.
type Sources = (Vec<crate::live::Quiet>, Vec<(String, String)>, Vec<String>);

/// A restart in progress. Underneath it's a park and a resume, but the window never sees those: the
/// session stays where it is (its record as it was before, `held`, while its agent is down), never on
/// Parked, and its pane is covered until it's back. `step`: "stop", "start", then "load" until its agent
/// is running again.
#[derive(Clone)]
struct Restart {
    step: &'static str,
    since_ms: u64,
    /// The MCP servers it restarts with, by name, when it's pinned to a set (None: its folder's).
    servers: Option<Vec<String>>,
    /// Restarted for its MCP servers (⋯ → MCP servers…), not a plain ⋯ → Restart session.
    mcp: bool,
    held: Option<crate::sessions::Session>,
    /// Started again by Cue itself (cue_restart.rs): why, for its cover and its "Started again" line.
    why: Option<String>,
}

/// A review waiting for its lead.
#[derive(Clone)]
struct QueuedReview {
    exec: String,
    lead: String,
    text: String,
    at_ms: u64,
}

pub struct Hub {
    store: store_access::StoreCell,
    app: Option<AppHandle>,
    /// One gate per session for typing into it: a second message waits until the first has been typed and taken
    /// (or not), so two sent at once never mix in its box (pasted A, pasted B, Enter, Enter → one prompt "AB"); several
    /// waiting go in the order they came (send.rs `Gate`).
    typing: Mutex<HashMap<String, std::sync::Arc<send::Gate>>>,
    /// Your sends under way, for Cancel (cancel_send.rs).
    flights: cancel_send::Flights,
    /// The window's state as last built, handed out without building it again (shown.rs).
    shown: shown::Shown,
    /// The terminals it types into and where its follow-up work runs (ports.rs).
    pub(crate) ports: ports::Ports,
    /// What keeps saves made after the store is let go in order (saves.rs).
    pub(crate) saves: saves::SaveLocks,
    /// Changes waiting to be drawn, and the worker that draws them (redraw.rs).
    redraws: Arc<redraw::Redraws>,
    /// The hosted sessions an earlier Cue left running, being picked up at launch (picking_up.rs).
    picking_up: picking_up::PickingUp,
    /// The lines of agents' turns being carried out now (turn_once.rs).
    carrying: turn_once::Carrying,
    /// How many latest-request reads (`crate::about::reads`) the tick had seen when it last looked.
    about_seen: std::sync::atomic::AtomicU64,
    /// When this Cue started: what an earlier Cue left is older (a new Codex's marker, hosted/mod.rs).
    pub(crate) started: std::time::SystemTime,
}

impl Hub {
    pub fn new(app: Option<AppHandle>) -> Self {
        let ports = ports::Ports::real(app.as_ref());
        crate::desk::hub::landing::tree_files::clear_old_checks(&crate::server::cue_dir().join("checks"));
        Self::with_ports(app, ports)
    }

    pub(crate) fn with_ports(app: Option<AppHandle>, ports: ports::Ports) -> Self {
        let mut st = Store::default();
        st.history = kept_history::History::new(crate::db::history(crate::config::history_keep()));
        st.answers = crate::db::answers_since(now_ms().saturating_sub(crate::db::DAY_MS));
        let (sessions, waiting) = crate::db::live();
        // This Mac's only: a session on a machine has its machine's process id.
        let left: Vec<i32> = sessions.iter().filter(|s| s.origin.hosted && s.origin.machine.is_empty()).filter_map(|s| s.origin.agent_pid).collect();
        ports.hosted.end_left(&left);
        let cut = st.sessions.restore(sessions);
        needs_sound::restored(&mut st, waiting);
        st.parked = crate::db::parked();
        Self::desk_restore(&mut st);
        crate::desk::hub::core::lead_cut::note(&mut st, &cut, now_ms());
        crate::desk::hub::lead::checks::note_installed();
        crate::desk::hub::landing::install::note_running();
        st.rates = crate::usage::saved_rates(now_ms());
        st.review_queue = crate::db::review_queue().into_iter().map(|(exec, lead, text, at_ms)| QueuedReview { exec, lead, text, at_ms }).collect();
        // Ids keep counting from the clock so they never collide with ids in saved history.
        st.next = now_ms();
        Self { store: store_access::StoreCell::new(st), app, typing: Mutex::new(HashMap::new()), flights: Default::default(), shown: shown::Shown::default(), ports, saves: saves::SaveLocks::default(), redraws: Arc::default(), picking_up: Default::default(), carrying: Default::default(), about_seen: Default::default(), started: std::time::SystemTime::now() }
    }

    /// The session terminals, to type into and look at.
    pub(crate) fn keys(&self) -> &dyn crate::terminal::keys::Keys {
        &*self.ports.keys
    }

    /// Where it starts a session's agent.
    pub(crate) fn launcher(&self) -> &dyn crate::terminal::launch::Launcher {
        &*self.ports.launcher
    }

    /// `job` after `after_ms`, off this thread, with the hub as the app holds it (ports::Later). A hub with no
    /// app (a test's) has nothing to hand it: dropped, unless the test holds it (testing::Deferred).
    pub(crate) fn later(&self, after_ms: u64, job: impl FnOnce(&Arc<Hub>) + Send + 'static) {
        match &self.ports.later {
            ports::Later::Threads => {
                let Some(me) = self.shared() else { return };
                std::thread::spawn(move || {
                    crate::clock::sleep_ms(after_ms);
                    job(&me);
                });
            }
            #[cfg(test)]
            ports::Later::Deferred(queue) => queue.hand_in(after_ms, Box::new(job)),
        }
    }

    /// The session's typing gate (see `typing`). Held for seconds by design (typing, then waiting for its hook):
    /// waited on with a plain lock, not `locking::lock`, whose 5 s limit is for locks nothing holds that long.
    /// Handed out once the session is picked up at launch (picking_up.rs): a send never holds its gate while it waits
    /// for that.
    fn typing_gate(&self, session_id: &str) -> std::sync::Arc<send::Gate> {
        self.picking_up.wait_for(session_id);
        let mut gates = crate::locking::lock(&self.typing, "typing gates");
        gates.entry(session_id.to_string()).or_default().clone()
    }

    fn new_item(st: &mut Store, kind: &str, origin: Origin) -> Item {
        st.next += 1;
        // It asks something new: a snooze on it ends here (as a new reply wakes a snoozed mail).
        st.sessions.set_snooze(&origin.session_id, 0);
        Item {
            id: format!("n{}", st.next),
            kind: kind.into(),
            project: crate::model::project_of_origin(&origin),
            origin,
            tool_name: String::new(),
            tool_input: Value::Null,
            suggestions: Value::Null,
            context: vec![],
            message: String::new(),
            followup: String::new(), interrupted: false, back_ms: None,
            images: vec![],
            created_ms: now_ms(),
            status: "pending".into(),
            outcome: String::new(),
            resolved_ms: None,
            thread: vec![],
            tool_use_id: None,
            request_id: None,
            scan_from: 0,
            at_prompt: false, agent_id: String::new(), agent_name: String::new(), one_way: false, desk: false, lead_has: None,
        }
    }

    /// A session starts listening for direct replies. Returns its connection number for unsubscribe.
    /// `peer`: the connecting process, as the socket says. The session's own process (Pi's extension
    /// runs inside it) is the only one that may subscribe as it: any other subscriber would get every
    /// message you send the session, and the session nothing. So the subscriber must say its `agent_pid`
    /// and be that process, refused when either can't be known; and while a subscription is open,
    /// another process can't replace it.
    pub fn subscribe(&self, origin: &Origin, peer: Option<i32>) -> Result<(u64, tokio::sync::mpsc::UnboundedReceiver<Value>), String> {
        match (peer, origin.agent_pid) {
            (Some(p), Some(claimed)) if p == claimed => {}
            (Some(p), Some(claimed)) => return Err(format!("subscribe refused: process {p} says it's {claimed}")),
            (None, _) => return Err("subscribe refused: Cue can't tell which process is connecting".into()),
            (Some(p), None) => return Err(format!("subscribe refused: process {p} didn't say it's the session's own (no agent_pid)")),
        }
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let n = self.write(|st| {
            let open = st.subscribers.get(&origin.session_id).is_some_and(|(_, tx)| !tx.is_closed());
            if open {
                let was = st.subscribed.get(&origin.session_id).and_then(|(o, _)| o.agent_pid);
                if was.is_some() && was != peer {
                    return Err(format!("subscribe refused: another process already listens as session {}", origin.session_id));
                }
            }
            st.next_sub += 1;
            let n = st.next_sub;
            st.subscribers.insert(origin.session_id.clone(), (n, tx));
            st.subscribed.insert(origin.session_id.clone(), (origin.clone(), now_ms()));
            Ok(n)
        })?;
        self.redraw();
        Ok((n, rx))
    }

    /// Every agent process Cue knows, by session: the sessions' own, and the ones only subscribed so far.
    pub fn agent_pids(&self) -> Vec<(String, i32)> {
        self.read(|st| {
            let mut v = st.sessions.pids();
            v.extend(st.subscribed.values().filter_map(|(o, _)| o.agent_pid.map(|p| (o.session_id.clone(), p))));
            v
        })
    }

    /// Drop a listener — only if it's still the same connection (a reconnect may have replaced it).
    pub fn unsubscribe(&self, session_id: &str, n: u64) {
        let dropped = self.write(|st| {
            let same = st.subscribers.get(session_id).is_some_and(|(m, _)| *m == n);
            if same {
                st.subscribers.remove(session_id);
                st.subscribed.remove(session_id);
            }
            same
        });
        if dropped {
            self.redraw();
        }
    }

    pub fn get(&self, id: &str) -> Option<Item> {
        self.read(|st| st.items.iter().chain(st.history.iter()).find(|i| i.id == id).cloned())
    }

    pub fn pending(&self) -> Vec<Item> {
        self.read(|st| st.items.clone())
    }

    /// (session id, agent pid) for every live session — the watcher drops the ones whose agent exited. Not the
    /// hosted ones: their session says when Claude exits, and leaves them paused rather than gone (hub/hosted.rs).
    pub fn session_pids(&self) -> Vec<(String, i32)> {
        self.read(|st| st.sessions.all().into_iter().filter(|s| !s.origin.hosted).filter_map(|s| s.origin.agent_pid.map(|p| (s.origin.session_id, p))).collect())
    }

    /// The window's state as last built, or built now if nothing is current (the first ask, or after a change
    /// with no window to send it to). Its clock reads now: the window sets its clock against it.
    pub fn state(&self) -> Value {
        self.kept_state().unwrap_or_else(|| Self::stamped(&self.snapshot()))
    }

    /// The window's state as last built, if one is current: no store, no file, nothing to wait on (one
    /// `RwLock` read to clone an `Arc`), so it can be answered from any thread.
    pub fn kept_state(&self) -> Option<Value> {
        self.shown.get().map(|s| Self::stamped(&s))
    }

    /// A snapshot with its clock set to now.
    fn stamped(snap: &Value) -> Value {
        let mut v = snap.clone();
        v["now_ms"] = json!(now_ms());
        v
    }

    /// The window's state built now, and kept as the last one (shown.rs) unless a newer one is in already.
    pub fn snapshot(&self) -> Arc<Value> {
        let (seq, snap, next, reads) = self.build_snapshot();
        let snap = Arc::new(snap);
        if self.shown.put(seq, reads, snap.clone()) {
            self.rebuild_when(&next);
        }
        snap
    }

    /// What the window shows changes with time alone at `next`: it's built again and sent then (shown.rs).
    /// Only with a window: without one (tests) every ask builds it.
    fn rebuild_when(&self, next: &shown::NextChange) {
        let Some(me) = self.app.as_ref().and_then(|a| a.try_state::<Arc<Hub>>()).map(|h| Arc::downgrade(h.inner())) else { return };
        self.shown.rebuild_at(next.when(), move || Box::new(move || if let Some(h) = me.upgrade() { h.redraw() }));
    }

    /// When the window's state changes with time alone: each rule the snapshot applies that compares the
    /// clock with a threshold, at the moment it flips.
    fn next_change(st: &Store, now: u64) -> shown::NextChange {
        let mut next = shown::NextChange::default();
        Self::review_changes(st, now, &mut next);
        // A session that just ended stays off the live list (snapshot_sources) until JUST_ENDED_MS after.
        for at in st.just_ended.values() {
            next.at(at + sessions::JUST_ENDED_MS, now);
        }
        next.at(today::next_change(now), now);
        // An item's time left that runs out is worked out afresh (#1756).
        if let Some(at) = crate::desk::hub::core::time_left::next_change(st, now) {
            next.at(at, now);
        }
        next
    }

    /// The snapshot, its place in the order snapshots were taken from the store, and when it next changes
    /// with time alone.
    fn build_snapshot(&self) -> (u64, Value, shown::NextChange, shown::Reads) {
        // What the files say (each folder's git HEAD; each Claude session's latest request, as last read) and
        // what other parts of Cue keep are taken with the store let go: this runs on every change, and a slow
        // disk mustn't hold every hook and tick behind it.
        let (live, transcripts, cwds) = self.snapshot_sources();
        let reads = shown::Reads::now(transcripts.iter().map(|(_, p)| p.clone()).collect());
        let put = crate::config::folders_put();
        // How long items' steps took, read again now and then on a thread of its own (#1756).
        crate::desk::hub::core::time_left::refresh(now_ms());
        let mut outside = folders_view(live, transcripts, cwds, &put);
        outside.extend(apart_view());
        // The store's part is taken as copies under its lock and made into the window's JSON after: the big
        // lists (sessions, cards, History) are written out with the store let go.
        let (seq, next, parts) = self.write(Self::store_parts);
        let mut snap = parts.view();
        if let Some(snap) = snap.as_object_mut() {
            snap.extend(outside);
        }
        settle_projects(&mut snap, &put);
        (seq, snap, next, reads)
    }

    /// The snapshot's part that is the store's, as copies (see `StoreParts`), taken as the next in the order
    /// snapshots are taken, and when it next changes with time alone.
    fn store_parts(st: &mut Store) -> (u64, shown::NextChange, StoreParts) {
        st.shown_seq += 1;
        let seq = st.shown_seq;
        let now = now_ms();
        Self::prune_reviews(st, now);
        // Each open item's step as Cue hears it (#409): stamped as the change that brings it is shown.
        crate::desk::hub::core::steps::stamp(st, now);
        let next = Self::next_change(st, now);
        // A session restarting stays in its place: its record from before while its agent is down, and
        // not on Parked on the way.
        let mut sessions = st.sessions.snapshot();
        for (sid, r) in &st.restarting {
            if let Some(s) = r.held.as_ref().filter(|_| !sessions.iter().any(|x| x.origin.session_id == *sid)) {
                sessions.push(s.clone());
            }
        }
        let parked = st.parked.iter().filter(|p| !st.restarting.contains_key(&p.session.origin.session_id)).cloned().collect();
        let restarting: serde_json::Map<String, Value> = st.restarting.iter().map(|(sid, r)| (sid.clone(), json!({ "step": r.step, "since_ms": r.since_ms, "servers": r.servers.as_ref().map(Vec::len), "mcp": r.mcp, "why": r.why }))).collect();
        let mut desk = Self::desk_view(st, now);
        crate::owner::on_screen_json(&mut desk);
        let small = json!({
            "ended": Self::ended_view(st),
            "restarting": restarting,
            "restarted": st.restarted,
            "review_queue": Self::review_queue_view(st),
            "unreachable": st.unreachable,
            // The board's cards' cache and context numbers (cache_tick), so a card says them as it lands.
            "insight": st.insight,
            // Cold sessions that would close by themselves, until you answer whether Cue closes them (close_cold.rs).
            "close_due": close_cold::due_view(st, now, crate::config::close_cold()),
            "usage": st.rates,
            "codex_usage": st.codex_rates,
            // Today's numbers (today.rs), not every answer of the day: those grow all day.
            "today": today::today(&st.answers, now),
            // Each project's Desk (desk.rs), "the owner" in it as your name (owner.rs).
            "desk": desk,
            // Each Desk session's crew settings as they hold (#943; hub/team/crew_set.rs), in its Crew menu's words.
            "crew_now": team::crew_set::crew_view(st),
        });
        // Not a question its Desk lead has first (desk/hub/lead/cleanup.rs).
        let items = st.items.iter().filter(|i| i.lead_has.is_none()).cloned().collect();
        (seq, next, StoreParts { items, history: st.history.brief(), sessions, parked, small })
    }

    /// The sessions that ended while Cue ran, for the snapshot: not the ones live or parked again, each
    /// just what the window names a closed session by until it asks for the full record (closed_sessions):
    /// its id, name, folder (the name's fallback), project, agent and machine (the row's tags and the
    /// agent counts), and when it ended. Not its thread, bars or delivery records: the snapshot goes out on
    /// every change, and thirty full records would ride along each time.
    fn ended_view(st: &Store) -> Vec<Value> {
        st.ended
            .iter()
            .filter(|(_, s)| st.sessions.origin(&s.origin.session_id).is_none() && !st.parked.iter().any(|p| p.session.origin.session_id == s.origin.session_id))
            .map(|(at, s)| {
                json!({
                    "session_id": s.origin.session_id, "name": s.name, "cwd": s.origin.cwd, "project": s.project,
                    "harness": s.origin.harness, "machine": s.origin.machine, "ended_ms": at,
                })
            })
            .collect()
    }

    /// For `snapshot`, under one short lock: the session ids Cue knows, the live sessions it hasn't heard
    /// from yet (quiet Claude ones from its registry, Pi ones that only subscribed), each Claude session's
    /// transcript, and every folder in play.
    fn snapshot_sources(&self) -> Sources {
        self.read(Self::sources_in)
    }

    fn sources_in(st: &Store) -> Sources {
        // A restarting session's new agent shows up in Claude Code's list before Cue has its record back.
        let known: HashSet<String> = st.sessions.all().iter().map(|s| s.origin.session_id.clone()).chain(st.items.iter().map(|i| i.origin.session_id.clone())).chain(st.restarting.keys().cloned()).collect();
        let pi = st.subscribed.values().map(|(o, at)| crate::live::Quiet {
            session_id: o.session_id.clone(),
            harness: o.harness.clone(),
            name: String::new(),
            generated: false,
            cwd: o.cwd.clone(),
            pid: o.agent_pid.unwrap_or(0),
            status: "idle".into(),
            waiting_for: String::new(),
            since_ms: *at,
        });
        let fresh = now_ms().saturating_sub(sessions::JUST_ENDED_MS);
        let live: Vec<crate::live::Quiet> = crate::live::claude().into_iter().chain(pi).filter(|q| !known.contains(&q.session_id) && !st.just_ended.get(&q.session_id).is_some_and(|at| *at > fresh)).collect();
        let transcripts: Vec<(String, String)> = st.sessions.all().iter().filter(|s| s.origin.harness == "claude").map(|s| (s.origin.session_id.clone(), s.origin.transcript_path.clone()))
            .chain(live.iter().filter(|q| q.harness == "claude").map(|q| (q.session_id.clone(), crate::live::claude_transcript_path(&q.cwd, &q.session_id).to_string_lossy().into_owned())))
            .collect();
        // Folders on this Mac only. Another machine's folder read here would be a lookup of its path on
        // this disk: "/home/…" is macOS's automounter, which can stall a stat for good (it stalled a launch).
        let remote: HashSet<&str> = st.subscribed.values().filter(|(o, _)| !o.machine.is_empty()).map(|(o, _)| o.session_id.as_str()).collect();
        let cwds: Vec<String> = st.sessions.all().iter().filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone())
            .chain(live.iter().filter(|q| !remote.contains(q.session_id.as_str())).map(|q| q.cwd.clone()))
            .filter(|c| !c.is_empty()).collect::<HashSet<_>>().into_iter().collect();
        (live, transcripts, cwds)
    }

    /// This hub as the app holds it, for work handed to another thread (none in tests: no app).
    fn shared(&self) -> Option<Arc<Hub>> {
        self.app.as_ref().map(|a| a.state::<Arc<Hub>>().inner().clone())
    }

    /// The kept state is out of date (the store changed): the next ask for it builds it, until a draw keeps a
    /// newer one.
    fn unshown(&self) {
        let seq = self.read(|st| st.shown_seq);
        self.shown.forget(seq);
    }

    /// A card's notification (`id`: the card's), taken back once the card is gone (redraw.rs). `category`:
    /// "turn" puts Reply and the quick phrases on it; "turn-full" adds Compact.
    pub(crate) fn notify(&self, id: &str, title: &str, body: &str, category: &str) {
        self.notify_card(id, title, body, category, false, true);
    }

    /// A turn you asked to be told about ("Tell me"): shown even with Cue in front, with its own sound.
    fn notify_watched(&self, id: &str, title: &str, body: &str, category: &str) {
        self.notify_card(id, title, body, category, true, true);
    }

    /// Never muted by notify::quiet (a cache about to run out isn't something voice tells you).
    pub(super) fn notify_unmuted(&self, id: &str, title: &str, body: &str, category: &str) {
        self.notify_card(id, title, body, category, false, false);
    }

    /// A notification about something that isn't a card (a session gone quiet, a failed task, a usage limit),
    /// under `key`: never taken back with the cards; whoever posted it takes it back when that's over.
    pub(super) fn notify_about(&self, key: &str, title: &str, body: &str) {
        self.notify_about_session(key, "", title, body);
    }

    /// `notify_about` for session `sid`: a click opens that session's item or chat.
    pub(super) fn notify_about_session(&self, key: &str, sid: &str, title: &str, body: &str) {
        // Its chat open at its newest: you're reading it already (#799). And none of these is a permission prompt.
        if !notifies("", false) || crate::notify::is_read(sid) {
            return;
        }
        crate::notify::note_about(key, sid);
        self.ports.notes.show(crate::notify::Note { id: key.to_string(), session_id: sid.to_string(), title: title.to_string(), body: body.to_string(), category: String::new(), watched: false, sound: None });
    }

    /// You opened the chats of sessions `sids` (notify::open_chats): what's about them, waiting out its minute or
    /// up in Notification Center already, is taken back (#799).
    pub(crate) fn chats_seen(&self, sids: &[String]) {
        let ids: Vec<String> = sids.iter().flat_map(|s| crate::notify::about(s)).collect();
        if !ids.is_empty() {
            self.ports.notes.take_back(ids);
        }
    }

    /// Notification Center's part (is Cue in front, the post itself) runs on its own thread (notify::show):
    /// here only the checks against the store.
    fn notify_card(&self, id: &str, title: &str, body: &str, category: &str, watched: bool, mutable: bool) {
        // A finished turn of a session something else is telling you about already (notify::quiet): not twice.
        // Anything that needs you (a permission, a question) and a turn you asked to be told about still come.
        let (sid, kind) = self.read(|st| st.items.iter().find(|i| i.id == id).map(|i| (i.origin.session_id.clone(), i.kind.clone()))).unzip();
        if !notifies(kind.as_deref().unwrap_or(""), watched) {
            return;
        }
        if mutable && !watched && category.starts_with("turn") && sid.as_deref().is_some_and(crate::notify::is_quiet) {
            return;
        }
        // Its chat open in a mini window, or in Cue's window in front of you at its newest: you're reading it already.
        if sid.as_deref().is_some_and(crate::notify::is_read) {
            return;
        }
        let note = crate::notify::Note { id: id.to_string(), session_id: sid.clone().unwrap_or_default(), title: title.to_string(), body: body.to_string(), category: category.to_string(), watched, sound: None };
        crate::notify::note_about(&note.id, &note.session_id);
        // Noted as notified with the post handed in, under one lock: a draw either sees neither, or sees it
        // and hands in its taking back after the post. (Taking back one that never went up costs nothing.)
        self.write(|st| {
            st.notified.insert(note.id.clone());
            self.ports.notes.show(note);
        });
    }
}

/// The Mac notifies you only when a session waits on a permission prompt (#1436): a tool call asking for your yes
/// (`kind` "permission"), or a prompt in its terminal ("terminal"). A turn you asked to be told about ("Tell me",
/// `watched`) too: you asked. Finished turns, questions, heads-ups (cache, quiet session, failed task, usage) and
/// loops' news stay in Cue's window and post nothing.
pub(crate) fn notifies(kind: &str, watched: bool) -> bool {
    watched || matches!(kind, "permission" | "terminal")
}

/// The snapshot's live sessions Cue hasn't heard from, and what their folders and transcripts say: each
/// folder's branch and project, and your latest request to each Claude session (as the watcher's tick last read
/// it from its transcript: none is read here).
fn folders_view(live: Vec<crate::live::Quiet>, transcripts: Vec<(String, String)>, cwds: Vec<String>, put: &HashMap<String, String>) -> serde_json::Map<String, Value> {
    let about: HashMap<String, Value> = transcripts.into_iter()
        .filter_map(|(sid, path)| { let prompt = crate::about::about(&path); (!prompt.is_empty()).then(|| (sid, json!({ "prompt": prompt }))) })
        .collect();
    let projects: HashMap<String, Value> = cwds.iter().map(|c| (c.clone(), folder_project(c, put))).collect();
    let branches: HashMap<String, String> = cwds.into_iter().map(|c| { let b = crate::logs::repos::branch(&c); (c, b) }).collect();
    let view = json!({ "live": live, "branches": branches, "projects": projects, "about": about });
    view.as_object().cloned().unwrap_or_default()
}

/// The snapshot's parts other parts of Cue keep, each behind its own lock (taken before the store's, never
/// under it): a hand-off skill's pending hand-offs that offer "Continue in a new session", "Hand off if I don't come back", and
/// settings (kept in memory: config.rs).
fn apart_view() -> serde_json::Map<String, Value> {
    let (skill_handoffs, ahead_watch) = (crate::db::handoffs(), crate::db::ahead_watched());
    let (settings, connections, usage_file) = (crate::config::effective(), crate::config::connections(), crate::usage_file::read());
    let disk_full = crate::machines::hooks::disk_full();
    let view = json!({
        "skill_handoffs": skill_handoffs, "ahead_watch": ahead_watch, "machines_disk_full": disk_full,
        "window_ms": crate::sessions::WINDOW_MS, "now_ms": now_ms(),
        "settings": settings, "connections": connections, "usage_file": usage_file,
    });
    view.as_object().cloned().unwrap_or_default()
}

/// Every row in the snapshot under the project it shows in: a folder's (`put_projects`), then a session's own
/// move (`move_projects`). Moves a new session took over (after /clear) are saved, so they stay once the old
/// session's gone: added to the moves as they are when saved, not as read here, so one saved meanwhile stays.
fn settle_projects(snap: &mut Value, put: &HashMap<String, String>) {
    put_projects(snap, put);
    let taken = move_projects(snap, &crate::config::moved());
    if !taken.is_empty() {
        let _ = crate::config::update("project.moves", |c| Some(Value::Object(crate::config::moves_in(c).into_iter().chain(taken).map(|(k, v)| (k, json!(v))).collect())));
    }
}

/// A folder's project, for the snapshot (see `build_snapshot`).
fn folder_project(cwd: &str, put: &HashMap<String, String>) -> Value {
    let own = crate::model::own_project(cwd, "");
    let name = crate::model::project_said(cwd, "", put).unwrap_or_else(|| own.clone());
    let root = crate::logs::repos::repo_root(cwd).map(|r| r.to_string_lossy().to_string()).unwrap_or_else(|| cwd.to_string());
    let top = crate::logs::repos::checkout_top(cwd).map(|r| r.to_string_lossy().to_string()).unwrap_or_else(|| cwd.to_string());
    json!({ "name": name, "own": own, "root": root, "top": top, "key": crate::model::put_key(cwd, "") })
}

/// Every card, row, answer, parked and live entry in a folder you put in a project, or whose repository
/// says its project (model.rs project_said), says that project, and `folder_project` keeps the one it
/// was recorded with (its folder's own), so taking it back needs nothing rewritten.
fn put_projects(snap: &mut Value, put: &HashMap<String, String>) {
    let mut seen: HashMap<(String, String), Option<String>> = HashMap::new();
    for list in ["items", "history", "answers", "sessions", "parked", "ended", "live"] {
        let Some(rows) = snap.get_mut(list).and_then(Value::as_array_mut) else { continue };
        for row in rows {
            let Some(o) = row.as_object_mut() else { continue };
            let Some(cwd) = o.get("cwd").and_then(Value::as_str).filter(|c| !c.is_empty()).map(str::to_string) else { continue };
            let machine = o.get("machine").and_then(Value::as_str).unwrap_or("").to_string();
            let said = seen.entry((machine.clone(), cwd.clone())).or_insert_with(|| crate::model::project_said(&cwd, &machine, put)).clone();
            let Some(to) = said else { continue };
            let own = o.get("project").cloned().unwrap_or_else(|| json!(crate::model::own_project(&cwd, &machine)));
            o.insert("folder_project".into(), own);
            o.insert("project".into(), json!(to));
        }
    }
}

/// A session moved to another project in Cue (Settings' project.moves): its cards, row, answers, parked entry
/// and live entry say that project, and `folder_project` keeps its folder's, so it can be moved back.
/// A session new in the process of a moved one (`/clear` starts a new one there) takes its move too: those
/// come back, to be saved.
fn move_projects(snap: &mut Value, moved: &HashMap<String, String>) -> HashMap<String, String> {
    let pid_of = |row: &Value| row.get("agent_pid").or_else(|| row.get("pid")).and_then(Value::as_i64).filter(|p| *p > 0);
    let sid_of = |row: &Value| row.get("session_id").and_then(Value::as_str).map(str::to_string);
    // Same process and same folder: a process number alone is reused by an unrelated session later.
    let cwd_of = |row: &Value| row.get("cwd").and_then(Value::as_str).unwrap_or("").trim_end_matches('/').to_string();
    let mut by_pid: HashMap<i64, (String, String)> = HashMap::new();
    for list in ["sessions", "live"] {
        for row in snap.get(list).and_then(Value::as_array).into_iter().flatten() {
            if let (Some(pid), Some(to)) = (pid_of(row), sid_of(row).and_then(|sid| moved.get(&sid).cloned())) {
                by_pid.insert(pid, (to, cwd_of(row)));
            }
        }
    }
    let mut taken = HashMap::new();
    for list in ["sessions", "live"] {
        for row in snap.get(list).and_then(Value::as_array).into_iter().flatten() {
            if let (Some(pid), Some(sid)) = (pid_of(row), sid_of(row)) {
                if let Some((to, _)) = by_pid.get(&pid).filter(|(_, cwd)| !moved.contains_key(&sid) && *cwd == cwd_of(row)) {
                    taken.insert(sid, to.clone());
                }
            }
        }
    }
    if moved.is_empty() && taken.is_empty() {
        return taken;
    }
    for list in ["items", "history", "answers", "sessions", "parked", "ended", "live"] {
        let Some(rows) = snap.get_mut(list).and_then(Value::as_array_mut) else { continue };
        for row in rows {
            let Some(to) = sid_of(row).and_then(|sid| moved.get(&sid).or_else(|| taken.get(&sid)).cloned()) else { continue };
            if let Some(o) = row.as_object_mut() {
                let own = o.get("folder_project").or_else(|| o.get("project")).cloned().unwrap_or(Value::Null);
                o.insert("folder_project".into(), own);
                o.insert("project".into(), json!(to));
            }
        }
    }
    taken
}

#[cfg(test)]
mod move_tests {
    use super::*;

    #[test]
    fn a_folder_put_in_a_project_shows_under_it() {
        let mut snap = json!({ "items": [{ "session_id": "a", "cwd": "/srv/scratch/x", "machine": "box", "project": "x" }, { "session_id": "b", "cwd": "/srv/other", "machine": "box", "project": "other" }], "live": [] });
        put_projects(&mut snap, &HashMap::from([("box:/srv/scratch".to_string(), "api".to_string())]));
        assert_eq!(snap["items"][0]["project"], "api");
        assert_eq!(snap["items"][0]["folder_project"], "x");
        assert_eq!(snap["items"][1], json!({ "session_id": "b", "cwd": "/srv/other", "machine": "box", "project": "other" }));
        // A session moved on its own after that keeps its folder's own to go back to.
        move_projects(&mut snap, &HashMap::from([("a".to_string(), "web".to_string())]));
        assert_eq!(snap["items"][0]["project"], "web");
        assert_eq!(snap["items"][0]["folder_project"], "x");
    }

    #[test]
    fn a_moved_session_shows_under_its_new_project_and_keeps_its_folders() {
        let mut snap = json!({
            "items": [{ "session_id": "a", "project": "web" }, { "session_id": "b", "project": "web" }],
            "sessions": [{ "session_id": "a", "project": "web" }],
            "settings": { "project": "untouched" },
        });
        move_projects(&mut snap, &HashMap::from([("a".to_string(), "api".to_string())]));
        assert_eq!(snap["items"][0], json!({ "session_id": "a", "project": "api", "folder_project": "web" }));
        assert_eq!(snap["items"][1], json!({ "session_id": "b", "project": "web" }));
        assert_eq!(snap["sessions"][0]["project"], "api");
        assert_eq!(snap["settings"], json!({ "project": "untouched" }));
    }

    #[test]
    fn a_new_session_in_a_moved_ones_process_takes_its_move() {
        let mut snap = json!({
            "sessions": [{ "session_id": "old", "project": "web", "agent_pid": 7, "cwd": "/x/web" }, { "session_id": "new", "project": "web", "agent_pid": 7, "cwd": "/x/web/" }, { "session_id": "other", "project": "web", "agent_pid": 8, "cwd": "/x/web" }],
            "live": [{ "session_id": "quiet", "pid": 7, "cwd": "/x/web" }],
        });
        let taken = move_projects(&mut snap, &HashMap::from([("old".to_string(), "api".to_string())]));
        assert_eq!(taken, HashMap::from([("new".to_string(), "api".to_string()), ("quiet".to_string(), "api".to_string())]));
        assert_eq!(snap["sessions"][1]["project"], "api");
        assert_eq!(snap["sessions"][2]["project"], "web", "another process keeps its own");
        assert_eq!(snap["live"][0]["project"], "api", "a live entry says it too");
        // The same process number in another folder is another session (numbers get reused): it keeps its own.
        let mut snap = json!({ "sessions": [{ "session_id": "old", "agent_pid": 7, "cwd": "/x/web", "project": "web" }, { "session_id": "late", "agent_pid": 7, "cwd": "/x/cue", "project": "cue" }] });
        assert!(move_projects(&mut snap, &HashMap::from([("old".to_string(), "api".to_string())])).is_empty());
        assert_eq!(snap["sessions"][1]["project"], "cue");
        // Moved by you, it keeps yours.
        let mut snap = json!({ "sessions": [{ "session_id": "old", "agent_pid": 7, "project": "web" }, { "session_id": "new", "agent_pid": 7, "project": "web" }] });
        let taken = move_projects(&mut snap, &HashMap::from([("old".to_string(), "api".to_string()), ("new".to_string(), "web".to_string())]));
        assert!(taken.is_empty());
        assert_eq!(snap["sessions"][1]["project"], "web");
    }
}
