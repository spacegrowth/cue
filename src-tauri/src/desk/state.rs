//! What the Desk keeps only while Cue runs: scratch maps that aren't saved (db/desk.rs saves and loads none of
//! them), so each starts empty after a restart, `turn_sent` aside. Held in `Desk` as `run`, under the same lock.

use std::collections::{HashMap, HashSet};

use super::model::Waiting;

/// The Desk's runtime-only state (`Desk::run`). Not saved.
#[derive(Default, Debug)]
pub struct DeskRun {
    /// When the queue's next wait runs out and a sweep is set for it (ms; 0: none set): desk/hub/turn/queue.rs.
    pub queue_timer: u64,
    /// What each Desk's lead was last sent of its Desk block (#818, desk/hub/lead/block.rs): the next carries only
    /// what changed. Not saved: after a restart the next is whole.
    pub blocks: HashMap<String, crate::desk::hub::lead::block::Sent>,
    /// Sessions being selected as leads, reserved across concurrent Desk changes.
    pub lead_claims: HashMap<String, String>,
    /// Projects whose lead is being started or resumed, with the messages that arrived while it was starting, sent
    /// once it's up.
    pub starting: HashMap<String, Vec<Waiting>>,
    /// Sessions whose context the lead said to keep as it is (CONTEXT: … -> keep): session → (when it said so, its
    /// decision, whether it was at work then). Cue asks no hand-off note of it for the idle stretch it was in then,
    /// or, said while it worked, the one after that turn (stamped as the turn ends: desk/hub/core/desk.rs; hub/cache_tick.rs).
    pub keep: HashMap<String, (u64, String, bool)>,
    /// Sessions whose compacting failed (an error, or no end in 15 minutes), and when: a session on a Desk with a live
    /// lead is asked for a hand-off note instead, and goes on fresh from it (hub/cache_tick.rs full_due). Not saved.
    pub compact_failed: HashMap<String, u64>,
    /// Sessions handed off on a Desk → the session that took over (desk_carry): a route naming the old one goes to the
    /// one now carrying on (core/desk.rs successor, #1290). Not saved: an old session left open past a restart is rare,
    /// and it holds nothing by then.
    pub carried_to: HashMap<String, String>,
    /// Desks whose lead is handing off (#841, desk/hub/lead/handoff.rs): project → (the old lead, the new one once it
    /// started, "" till then; since when, ms). From the old lead's note turn's end until the new lead's first turn
    /// ends: the lead chat says so and holds its box. Not saved.
    pub handing: HashMap<String, (String, String, u64)>,
    /// Items a lead said DONE on that its DONE couldn't close, and how each was ("state@updated") when Cue told it
    /// why (desk/hub/turn/said.rs lead_done): a lead saying it again of an unchanged item isn't answered again. Not saved.
    pub done_told: HashMap<String, String>,
    /// A holder's turn that said DONE while its background agents or crew were still at work (#393), by its session:
    /// acted on once they've finished (desk/hub/turn/heard.rs `held_done`), at its next turn's end or as its background
    /// agents are seen done (hub/activity.rs `watch_helpers`). Not saved.
    pub done_held: HashMap<String, String>,
    /// What each session's last turns said and which of their lines were carried out (#1172, #2073; the newest last), so
    /// a turn read again carries out only its new lines (desk/hub/turn/once.rs). The one thing here that is saved, in a
    /// table of its own (db/said_once.rs): a restart between two reads of a turn did its lines twice.
    pub turn_sent: HashMap<String, Vec<crate::desk::hub::turn::once::SaidTurn>>,
    /// The lead's NOTE words last sent to a holder on an item, by "holder's session|item" (desk/hub/turn/route.rs `note`):
    /// the same words again before that session's turn ends (no reply in between) aren't sent again (#1147: a lead
    /// repeating its NOTE had a fresh session answer the same note three times). Cleared as its turn ends. Not saved.
    pub notes_sent: HashMap<String, String>,
    /// The lead's notes on their way, by their step's id: (its `notes_sent` key, its words, its item). Moved to
    /// `notes_sent` once the send went through (or Cue holds it for the holder's turn's end), dropped when it failed,
    /// so a note that never went can be sent again (#1582). Not saved.
    pub notes_going: HashMap<String, (String, String, String)>,
    /// What a project's lead is to be told of its routes Cue couldn't make (desk/hub/turn/said.rs `route_answers`, #248) when it
    /// couldn't be sent then, as the lead was asking the user something: told in its next Desk block instead, and
    /// cleared once that reaches it (`desk_told`). Not saved.
    pub routes_held: HashMap<String, String>,
    /// The request tags (#1534) of the replies whose lines `routes_held` answers, by project: the message its next
    /// Desk block goes with carries them (desk/hub/lead/run.rs `desk_block`), and they're cleared with it. Not saved.
    pub routes_held_reqs: HashMap<String, Vec<u64>>,
    /// A lead's ASKs Cue sent back to it to decide itself while its Desk's Away was in force (#471), by the lead's
    /// session: (the question, its item). Its next calls are marked with them (desk/hub/away/away.rs `answered_by_calls`).
    /// Not saved.
    pub away_asked: HashMap<String, Vec<(String, Option<String>)>>,
    /// The last test run each item's holder was stopped from by its Desk's Tests setting (#1568, item → its command):
    /// your yes, passed on by the lead, lets it run once (desk/hub/away/tests_yes.rs). Not saved.
    pub tests_stopped: HashMap<String, String>,
    /// Stopped runs your yes lets through, once each (item → its command): used up as it runs. Not saved: after a
    /// restart the run is stopped again, and asked for again.
    pub tests_yes: HashMap<String, String>,
    /// Items whose holder's turn ended on them with no DONE, and Cue asked it once ("Done? …"): item → (that holder,
    /// the item's `updated` then). The turn that answers isn't asked again; the item changed since (sent again, routed)
    /// is a new stall (desk/hub/stall/stall.rs). Not saved.
    pub nudged: HashMap<String, (String, u64)>,
    /// Items whose holder said what's left of them, or what they wait on (item → (that holder, the item's `updated`
    /// then)): not asked "Done?" again until the item changes (desk/hub/stall/stall.rs). Not saved.
    pub left_said: HashMap<String, (String, u64)>,
    /// Items whose holder the Desk lead was told is stuck mid-turn (desk/hub/stall/stuck.rs): item → (that holder, the
    /// stuck spell: when it last showed output, or the prompt it sits on). Told once a spell; gone once it moves.
    /// Not saved.
    pub stuck_told: HashMap<String, (String, String)>,
    /// What the Desk itself sent each session lately (session → its last few messages): a prompt it takes that isn't
    /// one of these was typed by you (desk/hub/turn/asked.rs). Not saved.
    pub sent: HashMap<String, Vec<String>>,
    /// Your words to each session a lead was told of right after a line of its went there (session → when you wrote
    /// them): told once, never again in a later line or block (#2069, desk/hub/turn/talk.rs). Not saved.
    pub talk_told: HashMap<String, u64>,
    /// Your own words to each lead from the Desk lately (lead session → your last few messages): a turn answering one
    /// of them is one you asked (UNPARK, #499). Not saved.
    pub yours: HashMap<String, Vec<String>>,
    /// Your answers Cue passed to each session in its own words (#1534: an ASK's, held steps', a Yes / No card's), by
    /// session: (the request tag it opened, your words), the last few. A turn of a lead's that took in a message
    /// carrying one acts on your word (desk/hub/stall/unstick.rs `yours_answered`). Not saved.
    pub direct: HashMap<String, Vec<(u64, String)>>,
    /// Items dropped lately that were filed from a message of yours, newest last: an ITEM line from that message still
    /// finds them (#2127, desk/hub/turn/same_message.rs). Not saved.
    pub dropped: Vec<crate::desk::DeskItem>,
    /// When Cue last sent each working item to its holder (item → (holder, ms)): a turn that ended before it isn't a
    /// stall on it. Not saved: after a restart, `held_from` stands in.
    pub sent_at: HashMap<String, (String, u64)>,
    /// When Cue last read each item's pull request (ms): it looks once a minute. Not saved.
    pub pr_looked: HashMap<String, u64>,
    /// When the pushes waiting for the connection were last tried (#2126, desk/hub/landing/no_link.rs).
    pub push_tried: crate::desk::hub::landing::no_link::Tried,
    /// Items in the landing line that wait for it: when each was last tried.
    pub line_tried: HashMap<String, crate::desk::hub::landing::no_link::Tried>,
    /// Reads of each item's pull request that failed in a row: it says so only from the third. Not saved.
    pub pr_misses: HashMap<String, u32>,
    /// Tries in a row each merged item failed to come onto this Mac's main (desk/hub/landing/catch_up.rs, #1581): its
    /// lead is told at the fifth. Not saved.
    pub behind: HashMap<String, u32>,
    /// Items done through GitHub's merge queue whose merge isn't on this Mac's main yet: (repository, branch, merge,
    /// when last tried), tried again each minute (catch_up.rs). Not saved.
    pub queue_behind: HashMap<String, (String, String, String, u64)>,
    /// Finishing items whose commit is being made now, and "tick" while the finishing tick runs: one run of each at a
    /// time (desk/hub/landing/finish.rs). Not saved.
    pub finish_claims: HashSet<String>,
    /// Each main checkout's HEAD as Cue last looked for a commit that takes a finished item's work back out
    /// (desk/hub/landing/finish.rs `taken_out_tick`). Not saved: the first look after a start only notes it.
    pub seen_heads: HashMap<String, String>,
    /// Circles in the waits list (desk/hub/core/waits.rs), by their key: when each was found, and whether the lead was told.
    /// Dropped once the circle is gone. Not saved: after a restart a circle still standing is found and told again.
    pub circles: HashMap<String, (u64, bool)>,
    /// Each repository's copies whose work is already on its main line, found once a launch for you to remove
    /// (desk/hub/landing/copies.rs, #376). Not saved.
    pub old_copies: HashMap<String, crate::hub::OldCopies>,
    /// Items Cue is starting a new session for right now (#656): from the moment the start is sent off
    /// (desk/hub/lead/checks.rs `desk_later`) until that session has it or couldn't start (desk/hub/lead/run.rs
    /// `desk_start_new`). A second start of the same item meanwhile is dropped, and a route of it to new is told
    /// one is starting. Not saved.
    pub new_starts: HashSet<String>,
    /// The machine each item in `new_starts` is starting on, picked when its start began (#661, "" for this Mac): a
    /// Desk spreading its items over several machines counts it there, so two starting at once go to different ones.
    /// Not saved.
    pub start_machine: HashMap<String, String>,
    /// Machines an item is landing on now (#1020, desk/hub/landing/lands_on.rs): one at a time on each. Not saved.
    pub landing_there: std::collections::HashSet<String>,
    /// What each machine has for a Desk, as Cue last asked it (#1021, desk/hub/landing/fit.rs): "desk\nmachine" →
    /// its fit ("" for this Mac). Not saved.
    pub machine_fit: HashMap<String, crate::desk::hub::landing::fit::Fit>,
    /// Machines taking no new session now, and why (#1398, desk/hub/landing/health.rs): machine → why ("" for this
    /// Mac). Saved (db/machines_off.rs, #2118) when `machine_off_due`, and asked again as Cue starts.
    pub machine_off: HashMap<String, crate::desk::hub::landing::health::Off>,
    pub machine_off_due: bool,
    /// The machines whose state `machine_off` knows since Cue started, and whether Cue's own Inbox message for each
    /// (#1855, desk/hub/landing/machine_inbox.rs) is due to be put in step with it. Not saved.
    pub machine_heard: HashSet<String>,
    pub machine_inbox_due: bool,
    /// When each Desk whose lead runs on another machine last asked that machine whether it's there (#1719,
    /// desk/hub/lead/lead_place.rs): Desk → ms. Not saved.
    pub lead_asked: HashMap<String, u64>,
    /// Desks whose stand-in lead is starting or handing back now (#1719): one at a time each. Not saved.
    pub lead_moving: HashSet<String>,
    /// Desks whose lead's move, on your yes to trusting its folder on the machine (#2106,
    /// desk/hub/lead/lead_trust.rs), is under way in this run: one kept from before a restart starts again. Not saved.
    pub lead_trust_moving: HashSet<String>,
    /// Machines a Pi item couldn't start on for want of Pi, and when (#1700, desk/hub/landing/no_pi.rs): only Pi items
    /// skip them. Not saved.
    pub no_pi: HashMap<String, u64>,
    /// The same for Codex items and Codex (#1713). Not saved.
    pub no_codex: HashMap<String, u64>,
    /// Each machine's disk as Cue last looked, and its build files' trim (#1426, desk/hub/landing/disk.rs): machine →
    /// what was seen ("" for this Mac). Not saved.
    pub disk: HashMap<String, crate::desk::hub::landing::disk::Seen>,
    /// Each item's session Cue started for it, until that session's first turn ends (#656): item → (session, when).
    /// The lead routing it to new in its first minutes (it read as waiting in a Desk block made before the session
    /// was up) is told it's in one already, and it isn't moved off the session that just began on it. Not saved.
    pub started_for: HashMap<String, (String, u64)>,
    /// The install the Desk shows (`state.desk.install`, desk/hub/landing/install_shown.rs); None when there's been none.
    /// Not saved.
    pub install_shown: Option<serde_json::Value>,
    /// When the install the Desk shows began: (its tag, ms). Not saved.
    pub install_began: Option<(String, u64)>,
    /// The last step under way seen of the install the Desk shows ("building", "installing", "starting"): (its tag,
    /// that step), what a failure says it failed at. Not saved.
    pub install_last_step: Option<(String, String)>,
    /// The Desk whose lead asked for an install (INSTALL: main): (its tag, that Desk). Not saved.
    pub install_lead_desk: Option<(String, String)>,
    /// You asked a lead to tell you when it lands without naming an item it could be (#1761): lead → (when, your
    /// words). Its reply's item settles which (desk/hub/lead/notify.rs `reply_said`). Not saved.
    pub notify_wait: HashMap<String, (u64, String)>,
    /// Since when (ms) each Tell me on a set of items or a whole Desk (#2084, desk/hub/lead/desk_done.rs) has had each
    /// thing to say: watch → what → since. Not saved.
    pub done_since: HashMap<String, HashMap<String, u64>>,
    /// A lead's `INBOX:` lines that weren't sent this turn, and why (#2007, desk/hub/lead/inbox_rule.rs): lead → (the
    /// line's title and body, why). Told to it with its other lines' answers. Not saved.
    pub inbox_refused: HashMap<String, Vec<(String, String, String)>>,
    /// The leads' messages in your Inbox that work still waits on: (Desk, title), for each lead's block. Not saved:
    /// read again with every change of the Inbox.
    pub inbox_open: Vec<(String, String)>,
    /// Since when (ms) this Mac's screen has been open while a message waits on it (hub/inbox_screen.rs); 0: it's
    /// locked, or none does. Not saved.
    pub screen_open: u64,
}
