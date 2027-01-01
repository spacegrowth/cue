//! Every live agent session and what it has been doing — the source of the Working column and
//! the 30-minute activity bars (solid = working, striped = waiting on you).
//!
//! The record and its state changes are here; what a session said and how each message of yours
//! got to it are in `thread` and `delivery`, messages kept for later in `kept_message`, names in `names`,
//! what the current turn is doing in `turn`, and your own marks on it (later, star, tell me) in `marks`.

pub mod answers;
mod bar;
mod by_you;
pub mod crew_log;
pub mod crew_members;
mod cue_said;
pub use cue_said::{new_request, Kind, Said};
mod delivery;
mod kept_message;
pub mod no_link;
mod own_words;
mod queued_ids;
pub mod send_at;
mod marks;
pub(crate) mod ring;
pub(crate) mod names;
pub mod peers;
pub mod quiet;
pub mod team;
mod thread;
pub(crate) use thread::EXCHANGE_CHARS;
pub(crate) mod turn;
// Moved to logs/ (refactor step 1b); Loops (hub/loops/loop_outside.rs) still names it here.
pub(crate) use crate::logs::shell_writes;

pub use self::delivery::unwrap_pasted;
use self::delivery::taken;

use crate::model::{now_ms, Exchange, Origin};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How far back the activity bar reaches.
pub const WINDOW_MS: u64 = 30 * 60 * 1000;
/// Segments older than this are dropped from memory.
const KEEP_MS: u64 = 2 * WINDOW_MS;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    /// "working" | "waiting"
    pub kind: String,
    pub start_ms: u64,
    /// None while it's still going.
    pub end_ms: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    #[serde(flatten)]
    pub origin: Origin,
    pub project: String,
    /// "working" | "waiting" (finished, your turn) | "deciding" (asked for a permission or answer)
    /// | "agent" (finished, but another agent drives it: waiting on that agent, not you)
    /// | "stopped" (you interrupted it from Cue; it's at its prompt)
    pub state: String,
    /// Who drives it when it's in "agent" state, e.g. "its lead (…)", or "2 background agents".
    pub driven_by: String,
    /// Background agents it started that are still at work (Claude Code's Agent tool): it's at its
    /// prompt meanwhile, in "agent" state, and Claude Code wakes it when they report. 0 = none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub helpers: u64,
    /// Every one of those agents is quiet with nothing open (sessions/quiet.rs): when the last of them was heard of,
    /// for "Its agent looks stuck · 20m" and its Desk item stalling (#2049). 0 = one of them is at work.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub helpers_stuck_ms: u64,
    /// The quiet agents it was told about, one by one (#2125): never cleared by its own turns, so each is told once a spell.
    #[serde(default, skip_serializing_if = "quiet::Told::is_empty")]
    pub quiet_told: quiet::Told,
    /// Background tasks it has running: those agents and its shell commands in the background alike
    /// (the card counts them; `helpers` alone says what it waits on). 0 = none.
    #[serde(default)]
    pub background: u64,
    /// How many of `background` are its shell commands (the rest are its agents). 0 = none.
    #[serde(default)]
    pub scripts: u64,
    /// What its background shell commands still running as its turn ended do, in plain words ("Running tests…"):
    /// its item on the Desk shows it, still in progress, not stopped (#435). "" when none runs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub running: String,
    /// When its agent's process last ended as Cue saw it (closed, put to rest, started again; 0 = never seen): a
    /// background command started before then ended with that process, though no notice of it ever came (#1732).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub agent_ended_ms: u64,
    /// Its agents (background agents and teammates, any state) in the list its chat shows (steps::agent_count): its
    /// cards count these, so a card and its chat say the same "N agents".
    #[serde(default)]
    pub agents: u64,
    /// A background task of its that failed after running a while: when (0 = none), what it was, and its
    /// output's last line. Kept while it waits; cleared when its next turn starts (`enter_state`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub task_failed_ms: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task_failed: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task_failed_line: String,
    /// The latest failure already said (its time), kept when the line above is cleared: Cue reads a transcript
    /// again from the top after a restart, and each failure in it would otherwise be told again.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub task_told_ms: u64,
    /// What you sent while it was busy, until it picks it up (its next turn starts or ends).
    pub queued: Option<Exchange>,
    /// What you'd likely type next, as Claude suggests it after a hosted turn ("yes, add tests"): shown in the
    /// reply box and beside the quick phrases while it waits on you. Cleared when it goes back to work.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suggestion: String,
    pub since_ms: u64,
    /// What you last asked it to do, when the harness tells us.
    pub prompt: String,
    pub segments: Vec<Segment>,
    /// The last few exchanges (how many: Settings → Context).
    pub thread: Vec<Exchange>,
    /// While it works, for the window only (#1848, answers.rs live): who the turn it's on answers, "you" | "cue".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub turn_answers: String,
    /// While it works, for the window only: the moments (`at_ms`) of the messages that turn took in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turn_took: Vec<u64>,
    /// When the newest message of yours that `thread` has let go was written (#1625): the thread keeps only its last
    /// few exchanges, and Cue's notices soon push yours out, but "you wrote it a few minutes ago" still counts.
    #[serde(skip)]
    pub yours_dropped_ms: u64,
    /// A hosted session whose turn ended because Cue quit (restarted, reinstalled) mid-turn: "stopped", but not by
    /// you, and the chat says so. Cleared by its next state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_by_restart: bool,
    /// The state that restart cut it from (#2174): "agent" (at its prompt, its helpers at work) or "deciding" (a card
    /// open). Found as it was (still running under its host, or with Cue's own question open), it's back in it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cut_from: String,
    /// The name you gave it in Cue ("" = none: Cue shows the project).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A rename Claude Code hasn't been told yet: it was mid-turn, so it's typed when the turn ends.
    #[serde(default, skip_serializing)]
    pub rename_pending: bool,
    /// What Claude Code's own list of sessions last called it (None: not looked yet). A change there
    /// is a rename made in its terminal (/rename), and Cue's name follows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_name: Option<String>,
    /// The Claude Code process that last gave it a name (pid; None: none seen yet). A name from another process is a
    /// resumed session's (each `claude --resume` is a new process that names itself again): Cue keeps the one it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_pid: Option<i32>,
    /// The Desk item it was started for (#1722, "1413"; "" for none): shown small beside its name, and its old name
    /// "<desk>-<n>" still reaches it. Moves to the next item it's put to while it still goes by Cue's name (#1776).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub item_no: String,
    /// The name Cue last gave it for its Desk item (#1776, "" for none yet): while it still goes by that, the next item
    /// it's put to renames it for that item's work; a name you (or its agent) gave it is kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cue_name: String,
    /// Its name is one you gave it (✎, or the Desk lead's RENAME: on your word, #1849), not Cue's for an item: the
    /// items it's put to never rename it. Cue's own name for an item (`cue_named`) clears it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub you_named: bool,
    /// A rename Cue typed into Claude Code, until its list shows it: the name, and by when it must.
    #[serde(skip)]
    pub rename_check: Option<(String, u64)>,
    /// Why the agent didn't take the name you gave it in Cue ("": it did, or nothing was tried).
    /// Cue keeps your name either way; the chat says so, with Try again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rename_error: String,
    /// The usage limit its last turn ran into (state "limited"). Kept after the limit lifts, until
    /// the session runs again, so Cue can offer to resend what didn't run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<crate::logs::usage::Limit>,
    /// Working, but Claude Code can't reach the API and is trying again (usage::retrying): what failed,
    /// which try, when the next one is. Cleared when its state changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<crate::logs::usage::Retry>,
    /// Its turn ended for want of a connection and it waits to be sent on (no_link.rs, #2126): `retry` says what's down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_link: Option<no_link::NoLink>,
    /// What it's doing right now ("Running: cargo test"): a working Claude Code session's latest step,
    /// read from its transcript every second; cleared when its state changes. And since when.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doing: String,
    #[serde(default)]
    pub doing_ms: u64,
    /// `doing` comes from its live stream this turn (hub/doing.rs), which is ahead of its log: the log's isn't taken.
    #[serde(skip)]
    pub doing_live: bool,
    /// What it was doing as it asked you something mid-turn.
    #[serde(skip)]
    pub asked_on: String,
    /// When Cue last heard anything of its work (a line of its log, a piece of its live stream).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub heard_ms: u64,
    /// The time of its log's newest line as last read, for a log copied from a machine (`heard_ms` by this Mac's clock).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub line_ms: u64,
    /// It's thinking or writing and nothing has come from it since then, for QUIET_AFTER_MS or more (hub/doing.rs); 0:
    /// it isn't quiet.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub quiet_ms: u64,
    /// What Cue can't hear it through just now: "connection" (to its machine) or "log" (its log's copy stopped), and
    /// since when. "" and 0: Cue hears it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unheard: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unheard_ms: u64,
    /// Since when it's been so, before it's said (a connection made again at once isn't worth a word).
    #[serde(skip)]
    pub unheard_seen_ms: u64,
    /// When it last changed a file (an Edit or Write in its transcript, #1756): an edit is over in under the second
    /// between two reads of `doing`, so "Editing …" is rarely seen there. Kept across turns.
    #[serde(default)]
    pub edited_ms: u64,
    /// What it's doing now in its own plain words (#1350, transcript::gist_of): its latest step's description or the
    /// last sentence it wrote this turn, read with `doing`; cleared when its state changes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gist: String,
    /// The word Claude Code's own spinner shows in its terminal right now ("Pondering…", or your spinnerVerbs): a
    /// working terminal session's on this Mac, read off its tmux pane every couple of seconds (terminal/spinner.rs);
    /// cleared when its state changes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spinner: String,
    /// Since when it's compacting (Compact in Cue's ⋯ menu typed `/compact`); 0 = it isn't. Cleared
    /// when its transcript says the compaction finished, or when it starts a turn.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub compacting_ms: u64,
    /// When that compaction finished, so the chat can say so; cleared when the next turn starts.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub compacted_ms: u64,
    /// The folder's git state when this turn started (to tell what the turn changed).
    #[serde(skip)]
    pub turn_base: Option<crate::changes::Base>,
    /// Where the latest turn started, kept after its changes are counted, and where the session's
    /// first turn Cue saw started: so an extension can show "this turn" and "the whole session".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_from: Option<crate::changes::Base>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_from: Option<crate::changes::Base>,
    /// What the turn that just ended changed (files, lines); none when it changed nothing. Cleared when
    /// the next turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<crate::changes::Changes>,
    /// Up to when (by its log's clock) its teammates' messages to it have been read into the chat; 0 = none yet.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub teammates_read_ms: u64,
    /// Working, but nothing new in its transcript since then (a command waiting for input, or hung); 0 = fine.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stuck_ms: u64,
    /// Stuck with no log written at all (the disk too full to create it, or none named yet, #2051): its line says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stuck_no_log: bool,
    /// You put it off ("Later"): since when; 0 = it isn't. Its finished turns
    /// wait under Need to decide without a notification, until you reply or put it back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub later_ms: u64,
    /// You asked to be told when this turn is done ("Tell me"): since when; 0 = you didn't. Its finish
    /// always notifies, even with Cue in front, with a sound of its own; cleared once the turn ends.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub watch_ms: u64,
    /// A sound you asked for in its chat, in words (#2182, hub/ring.rs): once its work is over (with `watch_ms`), or at a
    /// moment you named. Kept, so it holds across a restart of Cue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring: Option<ring::Ring>,
    /// The turn you asked to be told about ended: how long it ran (at least 1); 0 = none. Its chat says
    /// so until the next turn starts.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub told_ms: u64,
    /// You starred it (you're following it): since when; 0 = it isn't. Starred sessions come first
    /// wherever Cue lists them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub starred_ms: u64,
    /// You said yes to its release: when; 0 = you didn't. Its push and publish go ahead without another ask for a
    /// while (hub/said_yes.rs); kept, so a restart of Cue mid-release doesn't ask again.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub release_yes_ms: u64,
    /// You pinned it to the top of a list: since when; 0 = it isn't. Kept, like a star.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pinned_ms: u64,
    /// You snoozed it: hidden until this time; 0 = it isn't.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub snooze_ms: u64,
    /// When you snoozed it: anything it asks after this brings it back before its time.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub snoozed_at_ms: u64,
    /// How full its context was at its last turn's end, 0–100 (steps::context_pct); 0 = not known, or
    /// compacted since.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub context_pct: u8,
    /// What you sent while it was working, kept in Cue (not typed into its terminal) and sent when the
    /// turn ends: until then you can take it back into the box (Esc, Edit) or send it now. Its images
    /// are already saved (their paths).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Exchange>,
    /// The kept message's text once it went (its turn over): until the agent is seen taking it, Cue's own asks wait
    /// behind it (hub lead_waits). Not saved: after a restart nothing is on its way.
    #[serde(skip)]
    pub kept_on_way: Option<String>,
    /// How many of its turns have ended (each end counted as its session is marked at its prompt, in that same
    /// write): what a Desk lead was sent is heard only at the end of a turn counted after it went (desk/feed.rs).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn_ends: u64,
    /// A message Cue sends by itself later: at a time you picked, or when the usage limit it stopped on resets
    /// (send_at.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_at: Option<send_at::SendAt>,
    /// Cue's carry-ons sent since this session last ended a turn on its own: each one that bounced off the limit
    /// again is tried a minute later, up to send_at::CARRY_ON_TRIES, then it waits for you.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub carry_tries: u8,
    /// A hosted lead's teammates (team.rs), from its stream: kept with its record, since a resumed lead's stream
    /// never says them again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub team: Vec<team::Teammate>,
    /// The Team switch on its box (a hosted Claude lead's): "on" (split what you send among teammates), "off" (no
    /// teammates), "" (auto: the lead decides).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub team_mode: String,
    /// What Cue does with a crew member's work once its review (which runs by itself) finds nothing blocking:
    /// "clean" commits it on a branch of its own; "" waits for your Commit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crew_commit: String,
    /// Which finished crew members Cue reviews by itself: "always", "never" (Review by hand), or "" (the default:
    /// only one whose files Cue sees changed in a git repository).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crew_review: String,
    /// The crew's job in one line: the lead's prompt that started its first teammate (crew_log.rs). "" until a crew
    /// forms; set once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crew_job: String,
    /// What the crew decided on its own, oldest first (crew_log.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crew_log: Vec<crew_log::CrewDecision>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}

/// A session you parked: its agent ended and its pane closed, its record kept as it was (name, star,
/// recent thread) so Resume brings it back where it left off. It stays until you resume or unpark it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Parked {
    pub parked_ms: u64,
    #[serde(flatten)]
    pub session: Session,
}

impl Parked {
    /// Its record back on a new terminal (`origin`), at its prompt: nothing it was doing
    /// carries over (that ended with its agent), only a message kept for it.
    pub fn into_session(self, origin: Origin) -> Session {
        let mut s = self.session;
        let now = now_ms();
        s.origin = origin;
        s.state = "waiting".into();
        s.since_ms = now;
        s.segments = vec![Segment { kind: "waiting".into(), start_ms: now, end_ms: None }];
        s.queued = None;
        s.suggestion.clear();
        // Still kept: it goes now it's back (#2039). Not what its crew was to hear, gone with its agent.
        s.held = s.held.and_then(cue_said::without_crew);
        // Crew fixes that were in that kept message never went: those members are ready again (Send fixes).
        team::kept_fixes_dropped(&mut s.team, "Its fixes weren't sent: its lead's session ended first", now);
        s.limit = None;
        s.retry = None;
        s.doing.clear();
        s.doing_ms = 0;
        s.nothing_heard();
        s.gist.clear();
        s.spinner.clear();
        s.compacting_ms = 0;
        s.compacted_ms = 0;
        s.stuck_ms = 0;
        s.later_ms = 0;
        s.watch_ms = 0;
        s.ring = None;
        s.told_ms = 0;
        s.changes = None;
        s.turn_base = None;
        s.rename_pending = false;
        s.rename_check = None;
        s
    }
}

impl Session {
    /// A session's record as Cue first sees it: at `now`, with nothing known about it yet.
    fn first_seen(origin: &Origin, now: u64) -> Session {
        Session { origin: origin.clone(), project: crate::model::project_of_origin(origin), since_ms: now, ..Session::default() }
    }

    /// An event came from it: take what that tells about where it runs and how far it has started.
    fn heard_from(&mut self, origin: &Origin) {
        // Newer events carry the freshest terminal info (a resumed session may be in a new tab).
        // A hosted session's comes from Cue itself, always whole.
        if origin.hosted || !origin.tty.is_empty() || !origin.tmux_pane.is_empty() || !origin.iterm_session_id.is_empty() {
            self.origin = origin.clone();
        }
    }

    /// It started working: what belonged to its last turn, and waiting on its background work, are over.
    fn back_at_work(&mut self) {
        self.compacting_ms = 0;
        self.compacted_ms = 0;
        self.told_ms = 0;
        self.changes = None;
        self.suggestion.clear();
        // Back at work: no longer waiting on its background agents (their own list, from its log, says
        // which still run). Counted again if its turn ends with some still at work.
        if self.helpers > 0 {
            if self.driven_by == helpers_words(self.helpers) {
                self.driven_by.clear();
            }
            self.helpers = 0;
        }
        self.background = 0;
        self.scripts = 0;
        self.running.clear();
        ring::again(self);
    }

    /// What was heard of its last turn, and through what, is over.
    fn nothing_heard(&mut self) {
        self.doing_live = false;
        (self.heard_ms, self.quiet_ms, self.unheard_ms, self.unheard_seen_ms) = (0, 0, 0, 0);
        self.unheard.clear();
    }

    /// It entered `state` at `now`: a new state drops what only held for the old one.
    fn enter_state(&mut self, state: &str, now: u64) {
        self.cut_by_restart = false;
        self.cut_from.clear();
        if self.state != state {
            self.stuck_ms = 0;
            self.helpers_stuck_ms = 0;
            // A turn after it was told its agents look stuck: it has seen to that (#2125).
            if state == "working" {
                self.quiet_told.answered();
            }
        }
        // A failed background task stays said while it waits, and goes when its next turn starts. Not the turn the
        // failure itself woke (Claude Code wakes a session as its background command ends): one that ended moments
        // before the turn began is what it's working on, kept till the turn after.
        if self.state != state && state == "working" && now.saturating_sub(self.task_failed_ms) > FAILED_WOKE_MS {
            self.task_failed_ms = 0;
            self.task_failed.clear();
            self.task_failed_line.clear();
        }
        if self.state != state {
            // Asking you mid-turn, then answered: the step it asked about is what it goes on with (#2038).
            let asked_on = std::mem::take(&mut self.asked_on);
            let goes_on = (self.state == "deciding" && state == "working" && !asked_on.is_empty()).then_some(asked_on);
            if state == "deciding" {
                self.asked_on = std::mem::take(&mut self.doing);
            }
            let was = std::mem::replace(&mut self.state, state.to_string());
            self.doing.clear();
            if let Some(doing) = goes_on {
                (self.doing, self.doing_ms) = (doing, now);
            }
            self.nothing_heard();
            self.gist.clear();
            self.spinner.clear();
            // Waiting for its connection, it's asked you something (#2126): it waits on once you've answered.
            if !(self.waits_for_link() && (state == "deciding" || was == "deciding" && state == "working")) {
                self.retry = None;
                self.no_link = None;
            }
            self.since_ms = now;
        }
        if state != "limited" {
            self.limit = None;
        }
    }

    /// The activity bar follows `state`: a new segment when its kind changes, old ones dropped.
    fn extend_bar(&mut self, state: &str, now: u64) {
        // Bar segments: solid = working, striped = waiting on you, faint = waiting on another agent.
        let kind = match state {
            "working" => "working",
            "agent" | "stopped" | "limited" => "idle",
            _ => "waiting",
        };
        match self.segments.last_mut() {
            Some(last) if last.end_ms.is_none() && last.kind == kind => {}
            Some(last) if last.end_ms.is_none() => {
                last.end_ms = Some(now);
                self.segments.push(Segment { kind: kind.into(), start_ms: now, end_ms: None });
            }
            _ => self.segments.push(Segment { kind: kind.into(), start_ms: now, end_ms: None }),
        }
        self.segments.retain(|g| g.end_ms.map_or(true, |e| now.saturating_sub(e) < KEEP_MS));
    }
}

/// Every session by id, Cue's own words sent to them lately (`cue_said`, #836), which words are yours in a message
/// Cue put its own around (`own_words`, #2040), and who sent each message lately (`by_you`, #2069).
#[derive(Default)]
pub struct Sessions(HashMap<String, Session>, cue_said::CueSaid, own_words::Wraps, by_you::Senders);

/// How long before a turn starts a background task's failure counts as what woke that turn (ms).
const FAILED_WOKE_MS: u64 = 30_000;

/// "2 background agents" / "1 background agent"; "" for none.
pub fn helpers_words(n: u64) -> String {
    match n {
        0 => String::new(),
        1 => "1 background agent".into(),
        n => format!("{n} background agents"),
    }
}

impl Sessions {
    /// Record that a session entered `state`. Opens a new bar segment when the kind changes.
    pub fn mark(&mut self, origin: &Origin, state: &str, prompt: Option<&str>) {
        if origin.session_id.is_empty() {
            return;
        }
        let now = now_ms();
        let s = self.0.entry(origin.session_id.clone()).or_insert_with(|| Session::first_seen(origin, now));
        s.heard_from(origin);
        if let Some(p) = prompt.filter(|p| !p.trim().is_empty()) {
            s.prompt = p.trim().to_string();
            taken(s, p, "its prompt hook");
        }
        if state == "working" {
            s.back_at_work();
            // A turn begins; or you answered what it asked while it waited for its connection, and it waits on.
            if s.state != "deciding" {
                self.link_taken(&origin.session_id);
            }
        }
        let Some(s) = self.0.get_mut(&origin.session_id) else { return };
        s.enter_state(state, now);
        s.extend_bar(state, now);
    }

    /// Each session's project derived again from its folder (hub/projects.rs); true when one changed.
    pub fn reproject(&mut self) -> bool {
        let mut changed = false;
        for s in self.0.values_mut() {
            let p = crate::model::project_of_origin(&s.origin);
            if s.project != p {
                s.project = p;
                changed = true;
            }
        }
        changed
    }

    /// The project of the live session running as process `pid`.
    /// Its turn ended: counted (`turn_ends`), in the same write that marks it at its prompt.
    pub fn turn_ended(&mut self, session_id: &str) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.turn_ends += 1;
        }
    }

    /// How many of its turns have ended (0 for one Cue doesn't know).
    pub fn turn_ends(&self, session_id: &str) -> u64 {
        self.0.get(session_id).map_or(0, |s| s.turn_ends)
    }

    /// When its turn started, while it's at it: working, or waiting on its background agents (it works
    /// again when they report, the same turn to you). The first bar segment since it last waited on you.
    pub fn turn_started(&self, session_id: &str) -> Option<u64> {
        let s = self.0.get(session_id).filter(|s| matches!(s.state.as_str(), "working" | "agent"))?;
        let after = s.segments.iter().rposition(|g| g.kind == "waiting").map_or(0, |i| i + 1);
        Some(s.segments.get(after).map_or(s.since_ms, |g| g.start_ms))
    }

    pub fn state(&self, session_id: &str) -> Option<String> {
        self.0.get(session_id).map(|s| s.state.clone())
    }

    /// Claude's suggestion of what you'd type next, kept only while the session waits on you. Whether it changed.
    pub fn set_suggestion(&mut self, session_id: &str, text: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id).filter(|s| s.state == "waiting" && s.suggestion != text) else { return false };
        s.suggestion = text.to_string();
        true
    }

    pub fn set_prompt(&mut self, session_id: &str, prompt: &str) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.prompt = prompt.trim().to_string();
        }
    }

    /// The lead's Review setting set ("always", "never" or "commit"; anything else is the default); false when it's gone.
    pub fn set_crew_review(&mut self, sid: &str, mode: &str) -> bool {
        let Some(s) = self.0.get_mut(sid) else { return false };
        // "code" spelled out: picked over its Desk's choice (hub/team/crew_set.rs `own_pick`).
        s.crew_review = if matches!(mode, "always" | "never" | "commit" | "code") { mode.to_string() } else { String::new() };
        true
    }

    /// The session, without copying it.
    pub fn get(&self, session_id: &str) -> Option<&Session> {
        self.0.get(session_id)
    }

    /// Every live session, without copying them.
    pub fn iter(&self) -> impl Iterator<Item = &Session> {
        self.0.values()
    }

    pub fn origin(&self, session_id: &str) -> Option<Origin> {
        self.0.get(session_id).map(|s| s.origin.clone())
    }

    pub fn remove(&mut self, session_id: &str) -> bool {
        self.take(session_id).is_some()
    }

    /// A session, to change it (a test's).
    #[cfg(test)]
    pub fn get_mut(&mut self, session_id: &str) -> Option<&mut Session> {
        self.0.get_mut(session_id)
    }

    /// Take a session out, keeping its record (what Closed shows for it, its name with it).
    pub fn take(&mut self, session_id: &str) -> Option<Session> {
        self.0.remove(session_id)
    }

    /// Everything, unclipped: what Cue saves so a restart doesn't forget live sessions.
    pub fn all(&self) -> Vec<Session> {
        self.0.values().cloned().collect()
    }

    /// Put saved sessions back after a restart. The watcher drops any whose agent has since exited. The ids of those
    /// whose turn this restart cut (#1909: a Desk lead's goes to its Desk's Activity, not its chat).
    pub fn restore(&mut self, saved: Vec<Session>) -> Vec<String> {
        let mut cut = vec![];
        for mut s in saved {
            // A hosted session's Claude ended with the Cue that ran it: it comes back paused, at its prompt (a turn it
            // was in ended there too), so a message to it starts a turn rather than waiting behind one.
            if s.origin.hosted {
                s.origin.agent_pid = None;
                // One that only waited for its connection had no turn to cut (#2126): it waits on.
                if matches!(s.state.as_str(), "working" | "deciding" | "agent") && !s.waits_for_link() {
                    s.cut_from = std::mem::replace(&mut s.state, "stopped".into());
                    s.cut_by_restart = true;
                    cut.push(s.origin.session_id.clone());
                }
                // Its messages to other sessions still going out: their calls' results ended with it.
                peers::unsettled(&mut s);
            }
            delivery::clear_stopwatch_no_wake(&mut s);
            if !s.origin.session_id.is_empty() {
                self.0.insert(s.origin.session_id.clone(), s);
            }
        }
        self.relearn_waiting();
        cut
    }

    /// Session `sid`, which a restart showed as stopped though it was in state `from`, is found as it was (#2174): back
    /// in that state. False when it wasn't cut from `from`.
    pub fn back_as_cut(&mut self, sid: &str, from: &str) -> bool {
        self.back_from_cut(sid, from, from)
    }

    /// The same, back in state `to` instead (a card it was on that isn't kept: at its prompt, "waiting").
    pub fn back_from_cut(&mut self, sid: &str, from: &str, to: &str) -> bool {
        let Some(s) = self.0.get_mut(sid).filter(|s| s.cut_by_restart && s.state == "stopped" && s.cut_from == from) else { return false };
        s.state = to.to_string();
        s.cut_from.clear();
        s.cut_by_restart = false;
        true
    }

    /// A hosted session's process: the one it runs as now, or None (paused).
    pub fn set_pid(&mut self, session_id: &str, pid: Option<i32>) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.origin.agent_pid = pid;
        }
    }

    pub fn pids(&self) -> Vec<(String, i32)> {
        self.0.values().filter_map(|s| s.origin.agent_pid.map(|p| (s.origin.session_id.clone(), p))).collect()
    }

    /// Sessions for the window, each with its activity bar's last 30 minutes (bar.rs).
    pub fn snapshot(&self) -> Vec<Session> {
        let now = now_ms();
        let from = now.saturating_sub(WINDOW_MS);
        let mut out: Vec<Session> = self
            .0
            .values()
            .map(|s| {
                let segments = bar::shown(&s.segments, from, now);
                let (turn_answers, turn_took) = if s.state == "working" { answers::live(&s.thread) } else { Default::default() };
                Session { segments, turn_answers, turn_took, ..s.clone() }
            })
            .collect();
        out.sort_by_key(|s| s.since_ms);
        out
    }
}

#[cfg(test)]
mod tests;
