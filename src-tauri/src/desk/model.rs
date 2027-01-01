//! The Desk's records: items, who holds them, and decisions. Times are in seconds (the window's Desk shows them so).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

mod calls;
pub use calls::{call_words, dispatch_call};
mod finish;
pub use finish::{first_error_lines, BusyFile, CommitWait, Finish, Ran};
mod landing;
pub use landing::Landing;
mod runs;
pub use runs::{FailedAgain, GoodRun};
mod inbox_when;
pub use inbox_when::InboxWhen;
mod asked;
pub use asked::Asked;
mod decision;
pub use decision::{DeskDecision, DeskDelivery};
mod parked;
pub use parked::ParkedFrom;

pub use super::copies::{CopyOn, InRepo, ItemTree, KeptTree, OnMachine, RemoteWork, StartFull};

/// Who holds an item: a live session (a plain one, or a lead with a crew), or one of a lead's crew.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Holder {
    /// "session" | "lead" | "crew" | "loop" (a loop's lead, hub/loops/)
    pub kind: String,
    /// The session's id; a crew member's is its agent id (its lead's session is `lead_sid`).
    pub sid: String,
    pub name: String,
    /// A crew member's lead.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lead_sid: String,
    /// The machine its session runs on as Cue last saw it ("" this Mac), kept so a done item still says where it ran
    /// once that session has closed (#1255). Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    /// The Desk item its session was started for (#1722, `Session::item_no`), kept so a route back to it once it has
    /// closed still finds it by its old "<desk>-<n>". Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub item_no: String,
}

impl Holder {
    /// The session that's sent its messages: a crew member's lead, or the holder itself.
    pub fn to(&self) -> &str {
        if self.lead_sid.is_empty() { &self.sid } else { &self.lead_sid }
    }

    /// Whether session `sid` is this holder, or its lead.
    pub fn is(&self, sid: &str) -> bool {
        self.sid == sid || self.lead_sid == sid
    }
}

/// A stretch of time an item was one session's to work on (#575): from when it went to that session at work until the
/// session's next item did, it went to another holder, or you said it looks right (ms; `until` None while it's still
/// on it). `next`: the item the session moved on to, "" when it didn't.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stint {
    pub sid: String,
    pub from: u64,
    #[serde(default)]
    pub until: Option<u64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub next: String,
    /// What that session was (#1713): "claude", "pi" or "codex", so its page draws a closed or gone holder's messages
    /// as that agent's. "" when Cue no longer knows: drawn as Claude Code's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub harness: String,
}

/// A lead's note on an item nobody held when it was said (#1225), kept for whoever takes the item.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KeptNote {
    /// The Desk whose lead said it.
    pub from: String,
    /// The lead, by name and session.
    pub by_name: String,
    pub by_sid: String,
    pub words: String,
    /// Yours, typed into the item's chat while nobody held it (#1260): the step on its Thread it's kept as, marked
    /// waiting till it goes. "" for the lead's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub step: String,
}

/// A bug, feature or task on a project's Desk.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DeskItem {
    pub id: String,
    /// The random tag it had before items were numbered ("d7k2"), so old lines and links that name it still find it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alias: String,
    /// Desk identity. The historical field name is kept for saved records and IPC callers.
    pub project: String,
    /// "bug" | "feature" | "task"
    pub kind: String,
    pub title: String,
    /// The words it was added with, once the lead gave it a shorter title (TITLE:) or split it (SPLIT:): shown on its
    /// page as "Your words". Empty while the title is still those words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// The way it lands by (desk/ways.rs): one of its Desk's ways by name. Empty: the Desk's default at the moment it
    /// lands; so is a name the Desk no longer has.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// The way it landed by (`finish.way`), for the window: worked out as it's shown (desk/hub/core/view.rs), never saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub landed_way: String,
    /// The item it was split from (SPLIT:), when it was.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub split_from: String,
    /// The big feature it's one piece of (#282): that item's id. The Desk lists it under that feature's name, and
    /// the feature is done once all its pieces are (desk/hub/turn/features.rs). Set by the lead's FEATURE: line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_of: String,
    /// Its pieces, when it's a feature with any, oldest first: worked out as it's shown (desk/hub/core/view.rs), never saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<DeskItem>,
    /// What you'll see when it's done, in plain words: the one line about it shown to you (#382).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub see: String,
    /// The technical check of it being done: told only to the session doing it (#382), not shown to you.
    #[serde(default)]
    pub done_when: String,
    /// Its done when before the lead last changed it on your word (#1401): kept, shown with the change, put back by
    /// that change's Undo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done_when_was: String,
    /// Why it's its own item, when a session on another item added it (`ITEM: … | why: …`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// "new" | "queued" | "held" | "working" | "finishing" | "to_check" | "done" as kept. "held" (#385): on the held
    /// shelf, nobody holding it; never started by Cue or the lead, only by your Start (it's new again then).
    /// The displayed "needs_you", "needs_resume" and "paused" states are derived from live conditions.
    pub state: String,
    #[serde(default)]
    pub holder: Option<Holder>,
    /// Sessions that held this item before its current holder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former_holders: Vec<String>,
    /// The holder it moved off when the lead routed it to a new session (`ROUTE: #id -> new` on a held item, #364),
    /// until a session takes it: the new one is sent that holder's hand-off note with it (desk/hub/lead/run.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<Holder>,
    /// Reopened, or sent back, to a fresh session because the one that held it is closed or at work on another item
    /// (#577): what that session is told of the work so far, your words with it. Cleared once a session takes it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reopen_note: String,
    /// Reopened while the session that held it was at work on another item (#576): queued for that session, and
    /// this is what it's sent when it takes the item back. Cleared once a session takes it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_message: String,
    /// The lead's NOTE lines on it said while nobody held it yet (#1225): routed to a new session in the same reply,
    /// queued with no holder, or noted before its route. Each goes to whoever takes it, once it does
    /// (desk/hub/turn/route.rs `deliver_kept_notes`), and is cleared then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes_waiting: Vec<KeptNote>,
    /// The items queued after this one that its Looks right let go (#576): an Undo puts them back after it while
    /// none has started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub released: Vec<String>,
    /// The lead's teammate doing it, when the lead keeps it and says so (`ROUTE: #id -> me | crew: <name>`): the name
    /// the lead gave it, matched to its teammate of that name once there is one (desk/hub/core/view.rs `shown`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crew: String,
    /// The item it waits on (queued behind it), and why.
    #[serde(default)]
    pub after: Option<String>,
    /// The session it's next for while it waits in the Desk's queue with no holder (#576): routed to a session busy
    /// with another item, it starts there once that one is free (desk/hub/turn/queue.rs), or in a fresh session once
    /// it has waited `queue::WAIT_MS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_for: Option<Holder>,
    /// When its wait for `next_for` began (ms): it entered the queue, or the item it waited on (`after`) was done.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub queued_at: u64,
    #[serde(default)]
    pub after_why: String,
    /// Its holder's latest, in one line, while its holder is on it: worked out as it's shown.
    #[serde(default)]
    pub latest: String,
    /// What its holder is doing on it now in its own plain words (#1350, its session's `gist`; a teammate's step), while
    /// it's at work on it: worked out as it's shown, read from its log, never asked of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub now_words: String,
    /// Its holder is at work on this one of the items it holds (desk/hub/stall/stall.rs `now_on`): worked out as it's shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub now_on: bool,
    /// Its holder stopped on it with no DONE and nothing to ask you, and Cue gave the stop to the Desk lead to settle:
    /// (the item's `updated` then, when in ms). Saved, so a restart keeps it (desk/hub/stall/stall.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<(u64, u64)>,
    /// The Desk lead was told of a stop of it (the item's `updated` then): once per item, a later stop is yours (#249).
    /// Saved (desk/hub/stall/stall.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<u64>,
    /// What its holder's last turn on it said it waits on (the item's `updated` then, the line): waiting, not
    /// stopped, while the item is unchanged (#249, desk/hub/stall/stall.rs). Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<(u64, String)>,
    /// Its holder's turn ended on it saying what it waits on: that line. Worked out as it's shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub waiting: String,
    /// Its holder stopped on it and the Desk lead is settling it: nothing for you yet. Worked out as it's shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// What its holder did last while at work on it, and when (#285): its row says so, and reads "Stalled" once that
    /// is `QUIET_MS` old. Worked out as it's shown (desk/hub/stall/stall.rs `act_of`); None when it isn't at work on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<Act>,
    /// Its work git said wasn't committed as its holder's turn last ended on it (paths in their folders): a stop then
    /// is the Desk lead's, shown as "not committed", never waiting on you (#213, desk/hub/stall/stall.rs). Saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loose: Vec<String>,
    /// Its holder's open ask, when it waits on you: worked out as it's shown.
    #[serde(default)]
    pub ask: Option<Value>,
    /// The files changed for it, inside its holder's folder: worked out as it's shown (desk/hub/core/desk.rs `item_files`).
    #[serde(default)]
    pub files: Vec<String>,
    /// Pictures you attached as you added it: where Cue keeps them (uploads.rs `save_kept`), named to whoever takes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    /// Your message it was filed from, when the lead filed it answering you (#1634, model/asked.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed_from: Option<Asked>,
    /// What its holder made, as it said DONE: the links and files that turn named (a page, a mock, a build), so the
    /// Desk can link to them (parse.rs `made_in`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<String>,
    /// What you check once it's done (#526), as its holder said on a CHECK: line next to its DONE: one thing to try,
    /// or nothing to see and why. Cleared when it's sent back or resumed, so an old one never shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// Cue sent its holder its check line back once since its last DONE (#668): no steps, or words to change. Only
    /// once, so a card can't go round at its DONE.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check_back: bool,
    /// Its designs' canvas: the link a session gave last on a DESIGNS: line, shown as "Designs" on its page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub designs: String,
    /// The ports its app answers on, on its holder's machine (#1484): its holder's last PREVIEW: line (desk/preview.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview: Vec<u16>,
    /// The option you picked on it ("B"), once you did (desk/hub/turn/act.rs `pick`): the item is done then.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picked: String,
    /// The item that builds what you picked (`picked`): its id (the first, when it named several). A pick again names
    /// it and makes no other.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub built_as: String,
    /// What its holder said comes after each option you might pick (#543), on its IF PICKED: lines: filed and routed
    /// as you pick. Its latest turn that names any replaces them all; a Send back clears them (#619).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<FollowUp>,
    /// The item whose pick this item carries on: its id (the other end of that one's `built_as`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub builds: String,
    /// The option you picked on `builds` that this item builds ("B"), when it came from your pick (#606): its page and
    /// row say "From your pick on #<builds>". Empty for a follow-on that isn't a pick.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from_pick: String,
    /// The loop run whose findings it was filed from (#994: the lead's ITEM line said `loop: <run id>`): its row and
    /// page say "from loop: <name>", which opens that run.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from_loop: String,
    /// That loop's name as it was filed ("Pre-release test sweep"): what its "from loop:" says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from_loop_name: String,
    /// The checks (short names on its loop's checks page) whose failure this item's one cause covers (#1404): a later
    /// run's problem under one of them goes onto this item while it's open, however that run words it, never a second
    /// item. Several checks with one cause share it; a MERGE carries them over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loop_checks: Vec<String>,
    /// Each later loop run in which one of its checks failed again while it was open (#1404): its page lists them as
    /// "failed again on <date>". Once per run and check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_again: Vec<FailedAgain>,
    /// Each later loop run in which one of its checks failed after its fix landed (#1405, desk/one_cause.rs): it shows
    /// "Repeated", and the line stops: a review, not another fix. Once per run and check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repeated: Vec<FailedAgain>,
    /// Pass twice (#1406, desk/one_cause.rs `good_run`): the loop runs in a row since its fix landed in which all its
    /// checks passed the first time. Two: it shows "Passes again" (counts as fixed); a run where one failed, or was
    /// flaky, empties it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub good_runs: Vec<GoodRun>,
    /// The item whose repeat this one reviews (#1405): filed by Cue when a check of that item failed after its fix.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub review_of: String,
    /// The sessions that may not take it (#1405): those that built the item it reviews. A route to one is refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_by: Vec<String>,
    /// When you said yes to this release in the lead's chat (#1305): whoever holds it, now or once it's routed, runs
    /// its push and publish without asking you again (hub/said_yes.rs `stands`). 0: no yes given.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub release_yes_ms: u64,
    /// Your yes, passed on by the lead, to a step its holder hadn't tried yet (#2009): its steps of those kinds go ahead for two hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yes_ahead: Option<YesAhead>,
    /// The commit Looks right made of its files (short; one per repository, space apart), once it did
    /// (desk/hub/landing/commit.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub commit: String,
    /// Looks right's commit while it waits: some of its files were being edited by another session at work, so the
    /// item is done and Cue commits them on its own once they're free (desk/hub/landing/commit.rs `desk_commit_waiting`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_wait: Option<CommitWait>,
    /// Its DONE being finished, saved so it survives the restart an install makes: its commit made, then this Cue
    /// built and installed with it (desk/hub/landing/finish.rs). Kept once it's to check, so Looks right only closes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<Finish>,
    /// Messages its Desk lead set to reach your Inbox once it's done (`INBOX: when #<id> lands | …`, #1523).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inbox_when: Vec<InboxWhen>,
    /// How it lands, worked out once as it said DONE (#1333, desk/hub/landing/answer.rs): its landing's steps read
    /// this, so a change to its Desk's settings meanwhile applies to items that finish afterwards. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing: Option<Landing>,
    /// The Desk lead said DONE on it for you (you told it it's done) while it was finishing or to check: closed as
    /// Looks right would, at once when it's to check, else as soon as its finishing brings it there (desk/hub/turn/said.rs
    /// lead_done, #337). Saved, so an install's restart keeps it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub close_on_check: bool,
    /// You said Looks right on it before it landed (#1483), then main clashed with it and it went back to its session:
    /// its next wait to try says "changed since you looked". Cleared by your next Looks right or Send back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed_since_looked: bool,
    /// Your Send back or question on it while its install was under way (#1420): (the act, your words), done once
    /// that install is over (desk/hub/landing/finish.rs `desk_back_after_install`). Saved, so an install's restart
    /// keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_after_install: Option<(String, String)>,
    /// The lead's LAND FIRST while it was still being worked on (#1397; ms): it lands next once it finishes, moved up
    /// in the landing line as its DONE starts its finish (`Finish::first`), and the mark goes. 0: none. Saved.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub land_next: u64,
    /// The change-feed rows raised of it once per change (desk/hub/lead/feed.rs `raise`): kind -> the key of the last
    /// one, so a timer or a check that sees the same change again adds no row, even after the lead heard it. Saved.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fed: BTreeMap<String, String>,
    /// Its own copy of its repository to work in (a git worktree on a branch of its own, from the main line as its
    /// holder started), while it has one: landed as one squash commit at its DONE (desk/hub/landing/trees.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<ItemTree>,
    /// Picked up again from its kept copy (#608): that copy, moved back into a working slot (its branch and work as
    /// they were) once it's routed and Cue gives it one (desk/hub/landing/trees.rs). Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_copy: Option<KeptTree>,
    /// Its work on another machine (#500): the holder there works on a branch of its own in its clone, and at DONE Cue
    /// pushes that branch from there, fetches it here and lands it like any copy's (desk/hub/landing/remote_item.rs).
    /// Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteWork>,
    /// Its work last pushed from another machine before it moved to another holder (#598): the branch and commit on
    /// the shared remote (fetched here), which its next holder starts from. Taken as that holder starts. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pushed_before: Option<RemoteWork>,
    /// Where the lead asked a new session for it to start (`ROUTE: #id -> new | on: <machine> | in: <folder>`): the
    /// machine and the folder there. Saved, so a retry starts it there too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_machine: Option<OnMachine>,
    /// The model its new session starts on (#620: the lead's `model:`, else the Desk's default; "default": Claude Code's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// The agent its new session is (#1683: the lead's `agent:`, "pi" or "claude"; "" the lead's own). Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// Where you chose its new session starts (#597), on its page before it started: a machine's name, or "" for this
    /// Mac. It wins over the Desk's own setting, and the lead's route can't send it elsewhere. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_on: Option<String>,
    /// The machine its holder runs on, as shown ("" on this Mac). Worked out as it's shown, never saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    /// The copy the lead asked for it (COPY, #557): another repository's, on a branch it named. Its copy is made from
    /// this as it starts, wherever its holder works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_on: Option<CopyOn>,
    /// The branch its work was last committed on, when it landed on a branch rather than main (#1190): its page says
    /// "Committed on <branch>". Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub committed_on: String,
    /// Another repository the lead routed it to (`repo:` on its ROUTE, #635): its new session starts there, its copy
    /// is of that repository, and it lands on that repository's main line. Saved, so a retry goes there too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_repo: Option<InRepo>,
    /// Its place in its Desk's queue as you dragged it (#387), 1 at the top: the next free copy goes to the top one, and
    /// the lead sees what needs routing in this order. None: after those you placed, oldest first. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_order: Option<u32>,
    /// Queued for a copy of its own: all of its repository's copies are in use, so it starts once one is free.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_wait: bool,
    /// The repository whose copy it's queued for (with `tree_wait`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tree_wait_repo: String,
    /// Your Send back's message to its holder, kept while it waits for a copy (#396, landing/trees.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_waiting: String,
    /// Given to its holder by name (#1240): the lead's ROUTE to a session, or your Give, not a new session Cue started
    /// for it. In line for a folder on this Mac it stays with that session; it's never moved to a new one elsewhere.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// Next for a session after the item the lead put it after was done (#1243): it waits for that session, as the
    /// lead chained it, even while that session only waits for your check. Cleared when it's routed again or taken.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chained: bool,
    /// Waiting for a copy (`tree_wait`): the items using its repository's copies now, as its row says (#401). Only
    /// on what the window is shown (desk/hub/core/view.rs `shown`), never saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy_users: Vec<String>,
    /// Start now would put it past the limit on how many of its Desk's items work at once there (#712): where, and
    /// that number, for the window's warning. Only on what the window is shown (desk/hub/core/view.rs `shown`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_full: Option<StartFull>,
    /// Waiting for `next_for` (#576): when it goes to a fresh session if that one is still busy (ms). Only on what
    /// the window is shown (desk/hub/core/view.rs `shown`), never saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fresh_at: Option<u64>,
    /// Started now by the lead (START, #347) while it waited: with no copy free it works where its holder is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_copy_wait: bool,
    /// Its copy couldn't be made (trees.rs `desk_tree_failed`): it works where its holder is, not queued for another.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub copy_failed: bool,
    /// Files its holder changed in the main folder, not in its copy, that a landing sent it back over
    /// (desk/hub/landing/own_work.rs `main_leftovers`, #653): each named to it once; still there at a later DONE,
    /// it lands without them, the lead told which.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_left: Vec<String>,
    /// Of those, the ones its lead was told it landed without: each said once, however often it lands again (#770).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub main_left_told: Vec<String>,
    /// Files its helpers left uncommitted in their own copies, each named to its holder once (landing/helper_files.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers_left: Vec<String>,
    /// Project files changed for it though it changes nothing in the repository (landing/no_code.rs).
    #[serde(default, skip_serializing_if = "crate::desk::hub::landing::no_code::NoCode::none")]
    pub no_code: crate::desk::hub::landing::no_code::NoCode,
    /// The commit its session's DONE named last, till it's in the project, or why it isn't (landing/late.rs). Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<crate::desk::hub::landing::late::Late>,
    /// Where each of its commits is: (folder, short hash), for its Files changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commit_in: Vec<(String, String)>,
    /// Who it went to at work and when (ms): only work begun after that is its (stamped as it's saved: desk/hub/core/desk.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_from: Option<(String, u64)>,
    /// Its stints with holders before `held_from` (who, from, until; ms), newest last, the last `HELD_KEPT`: an item that
    /// moved on still ends the window of an item its old holder kept (desk/hub/core/view.rs `held_window`, #302).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_before: Vec<(String, u64, u64)>,
    /// What each holder in `held_from` and `held_before` was ("claude", "pi", "codex"), by its session: recorded as its
    /// stint starts, while the session is there to say (desk/hub/core/desk.rs), so its page names a holder long gone by
    /// its own agent (view.rs `stint_harness`, #1713).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub held_harness: HashMap<String, String>,
    /// Its stints with each session, oldest first, for its page to draw that session's chat for those times (#575):
    /// worked out as it's shown (desk/hub/core/view.rs `stints`), never saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stints: Vec<Stint>,
    pub created: u64,
    pub updated: u64,
    #[serde(default)]
    pub done_at: Option<u64>,
    /// "you", or the name of the session whose ITEM: line added it (the lead's, or any session's of the project).
    /// Rows from before leads say "dispatch".
    pub from: String,
    /// A route the lead asked for that Cue couldn't make (no session by that name), until the lead is told.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub route_failed: String,
    /// Why Cue couldn't start a new session for it (a ROUTE to new, or your Start now): it shows "couldn't start"
    /// with a retry until a session takes it or you start it again. The lead is told at once (desk/hub/lead/run.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start_failed: String,
    /// Waiting for room (#711), no machine of its own: it starts wherever has room first (queue.rs `machine_sweep`, #776).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub room_wait: bool,
    /// Waiting for a free slot (#798): as many of its Desk's items are at work where it would work as that machine's at
    /// once in Desk settings (this Mac's too, in the shared folder as in copies). With a holder,
    /// routed to that session and not sent yet; without one, a new session waits too (`room_wait`). It starts by itself
    /// as one finishes (desk/hub/turn/slots.rs).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slot_wait: bool,
    /// Those places in words ("box or This Mac"): only as shown (view.rs `shown`); an older save's is read as `room_wait`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine_wait: String,
    /// Waiting because every place it may start takes no work now (#1398): why, in words ("box isn't taking work:
    /// only 0.1 GB free…"). Only as shown (view.rs `shown`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine_off: String,
    /// Its lead is giving it out right now (#948): new, nobody holds it, the row saying it's new went to the lead and
    /// the lead's turn with it is under way. Only as shown (view.rs `shown`), never saved true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub giving_out: bool,
    /// The Desk lead paused it (#365, PAUSE:): when (secs) and why. Its holder keeps it and its place, stopped at a
    /// clean point; it isn't asked "Done?" and the lead isn't told it stopped, until RESUME: (or a new route, or its
    /// DONE) clears it. Shown as "paused" while it's at work (desk/hub/core/desk.rs `shown`). Since #1727 any state:
    /// finishing, its landing stops at its next safe point; to check, only marked; not started yet, it's "held" with
    /// `parked_from` (nothing starts it) and shown paused. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<(u64, String)>,
    /// Put on the held shelf (#385): when (secs), by whom ("You", or the lead's name as you asked it), and why. Set
    /// while it's "held"; cleared by Start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<(u64, String, String)>,
    /// Where it was as it was parked or paused before it started (#1727): Start / Unpark / Resume put it back. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parked_from: Option<ParkedFrom>,
    /// Parked while its landing was under way (#1727): (secs, by, why), parked at its next safe point. Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub park_due: Option<(u64, String, String)>,
    /// Your last Restart of it (#291): where it went, or why it couldn't ("couldn't reach cue-251: …"). Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub restart: String,
    /// An `after` the lead asked for that Cue refused, and why (e.g. "#b, which waits on it"), so the item started
    /// now; until the lead is told.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after_refused: String,
    /// A ROUTE to reopen it (with you to check) that Cue didn't act on, and why; until the lead is told.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reopen_refused: String,
    /// Reopened from your check (#448): when (ms, on the wall's clock, as git's commit times are) and how many commits it had made by then (`commit_in`). Its next
    /// DONE finishes it only once something new of it landed on main since; with nothing new it goes back to its
    /// session. Cleared once something new did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopened: Option<(u64, usize)>,
    /// Sent back while it was finishing (#646): its work had landed on main, but the app you checked didn't have it
    /// yet. Its next DONE goes on to the install (or to check, once the app has it) with nothing new, never back to
    /// its session as "nothing landed since it was reopened". Cleared with `reopened`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reopened_unseen: bool,
    /// Sent back once since its reopen as "nothing new landed" (#811). Its next DONE with a CHECK line goes on to check
    /// as it is: its holder looked again and stands by it (nothing needed changing), so it never goes round. Cleared
    /// with `reopened`, and by a new reopen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told_nothing_new: bool,
    /// Its work went to check as mocks, notes or plans only, nothing the app runs (#408, `Finish::mocks`): kept past
    /// a reopen, which clears its `finish`, so its next DONE isn't held for something new on main (#549).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mocks_only: bool,
    /// Each time its holder said DONE for it: kept, so the lead's chat shows a card for each, after a restart too
    /// (desk/hub/lead/checks.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<DeskCheck>,
    /// What its holder said as each turn ended while at work on it, oldest first (the last `SAID_KEPT`): the
    /// session's replies on its page's Thread, between your words and the lead's hand-offs (its Steps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Said>,
    /// Sent back since its holder's last answer (#2098): the newest of `said` is an older round's, so what shows its
    /// answer (its Ready to check bar, its options, SHOW) says the new one isn't in yet instead of showing it. Cleared
    /// as its holder's next turn on it ends. Saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answer_due: bool,
    /// Its pick of bare options held back from your Inbox, its holder asked once for them (#2149): kept flat, as
    /// `pick_held` and `pick_asked` (desk/hub/turn/pick_explain.rs `PickHold`).
    #[serde(flatten)]
    pub pick_hold: crate::desk::hub::turn::pick_explain::PickHold,
    /// When it first reached each of its six steps (ms; 0: not yet): picked up, building, tests, commit, landing, to
    /// check (#409, desk/hub/core/steps.rs). The Desk's Progress view shows them, and how long each took. Saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<u64>,
    /// Each time it went back from its finish to be redone (#421): sent back, its landing failed, its work taken out.
    /// Its Progress row draws an arrow back with "round N" and why. Saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backs: Vec<StepBack>,
    /// You asked its holder a question from its page while it was to check or done (#475): the state it was in, and
    /// your question. Its holder is at work answering; the turn that answers puts it back where it was, or, if that
    /// turn changed its code (or said DONE), it lands again as a new round (desk/hub/turn/asked.rs). Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<(String, String)>,
    /// Its holder's question to you (#475): what its turn ended asking you (a pick, a yes or no, something to tell
    /// it), in one line, and when (ms). It waits on you with it while it's at work, until it's settled (#559): you
    /// write to that session or act on the item, the lead's NOTE or ANSWER replies to it, or its holder carries on past
    /// it (not shown while it's at work on a newer turn; gone when a later turn ends asking you nothing). Saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<(String, u64)>,
    /// Your Dismiss on its Needs you row ("ask") or its Ready to check box ("check"), #2072 (hub/core/dismiss.rs). Saved.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dismissed: BTreeMap<String, crate::desk::hub::core::dismiss::Dismissed>,
    /// What its chat opens with (#2088, desk/summary.rs): the lead's ABOUT, its holder's PLAN, its briefs and moves.
    #[serde(flatten)]
    pub summary: crate::desk::summary::Summary,
}

/// Your yes kept for an item's step not tried yet (#2009, desk/hub/away/yes_by_lead.rs): the kinds it names, when, your words.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct YesAhead {
    pub kinds: Vec<String>,
    pub at: u64,
    pub said: String,
}

/// One time item went back to be redone (#421, desk/hub/core/steps.rs): the step it was at, why (as its DONE's card keeps
/// it), when, and that round's step stamps.
/// One follow-up an item names for an option (#543): `IF PICKED: #<id> | <option> | <kind> | <title> | you'll see: …
/// | done when: … | by: <me | new | a session's name>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FollowUp {
    /// The option it follows ("B", "M2", "9"), or "any": whichever is picked.
    pub option: String,
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub see: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done_when: String,
    /// Who takes it: "me" (whoever held the item it follows), "new" (a new session), or a session's name.
    pub by: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StepBack {
    pub from: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub at_ms: u64,
    #[serde(default)]
    pub steps: Vec<u64>,
}

/// What an item's holder did last while at work on it (#285), as its row shows it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Act {
    /// When it last did anything (ms): its latest step, its turn's start, its last words, its crew's latest step.
    pub at_ms: u64,
    /// What it's doing, as the row says it while it moves: "Editing desk.rs".
    pub now: String,
    /// The same once it has stalled: "last read model.rs".
    pub was: String,
    /// When it reads "Stalled" if it does nothing more (ms): `QUIET_MS` after `at_ms`. 0 while its helpers are at it
    /// (it handed work to an agent that runs on): never stalled meanwhile. The window reads it stalled from then on by
    /// its own clock (desk.js `deskStalled`), so the row turns without the hub saying anything new.
    #[serde(default)]
    pub stalls_at: u64,
}

/// How long an item's holder may do nothing while at work on it before the item reads "Stalled" (#285): the one
/// threshold (the window gets `Act::stalls_at`).
pub const QUIET_MS: u64 = 10 * 60 * 1000;

/// How many earlier stints an item keeps (`held_before`).
pub const HELD_KEPT: usize = 8;

impl DeskItem {
    /// Its work starts now with `sid` (ms `now`): the stint before it, if any, is kept in `held_before`.
    pub(crate) fn held_by(&mut self, sid: &str, now: u64) {
        if let Some((by, from)) = self.held_from.replace((sid.to_string(), now)) {
            self.held_before.push((by, from, now));
            let over = self.held_before.len().saturating_sub(HELD_KEPT);
            self.held_before.drain(..over);
        }
    }

    /// Session `sid`, holding it now, is a `harness` session: kept for its stint; holders of stints no longer kept are
    /// let go.
    pub(crate) fn held_harness_is(&mut self, sid: &str, harness: String) {
        if harness.is_empty() {
            return;
        }
        self.held_harness.insert(sid.to_string(), harness);
        let (now, before) = (&self.held_from, &self.held_before);
        self.held_harness.retain(|s, _| now.as_ref().is_some_and(|(by, _)| by == s) || before.iter().any(|(by, _, _)| by == s));
    }

    /// Reopened from your check now (#448): see `reopened`.
    pub(crate) fn mark_reopened(&mut self) {
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        self.reopened = Some((wall, self.commit_in.len()));
        (self.reopened_unseen, self.told_nothing_new) = (false, false);
        // Its last answer, and the options it offered, were for the round just sent back (#2098).
        self.answer_due = !self.said.is_empty();
        if self.picked.is_empty() {
            self.next.clear();
            self.pick_hold = Default::default();
        }
    }

    /// `mark_reopened`, sent back while it was still finishing (`unseen`: its install not run yet, so what you checked
    /// didn't have its work, #646).
    pub(crate) fn mark_reopened_unseen(&mut self, unseen: bool) {
        self.mark_reopened();
        self.reopened_unseen = unseen;
    }

    pub(crate) fn remember_holder(&mut self) {
        if let Some(sid) = self.holder.as_ref().map(Holder::to).filter(|sid| !self.former_holders.iter().any(|old| old == sid)) {
            self.former_holders.push(sid.to_string());
        }
    }
}

pub use super::model_said::{Said, SAID_CHARS, SAID_KEPT};

/// What you check on a done item (#526): `CHECK: #<id> | Try: <thing>` or `CHECK: #<id> | Nothing to see: <why>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Check {
    /// "try" (one thing to do in the app) | "nothing" (nothing to see).
    pub kind: String,
    /// The words after the label; for three steps, the Do.
    pub text: String,
    /// Its three steps (#668), when its holder gave them: where (the screen or page), what to do there, what happens.
    #[serde(default, rename = "where", skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(default, rename = "do", skip_serializing_if = "String::is_empty")]
    pub act: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expect: String,
}

/// A DONE for an item: when (ms), who did it, the files it touched (filled in a moment later, read from its logs:
/// desk/hub/lead/checks.rs), and whether it was made in the folder this Cue is built from.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DeskCheck {
    pub at: u64,
    pub by: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cue: bool,
    /// When its work last changed (ms): its newest file here, else when this round began. The installed Cue has it
    /// when it was installed after this, not after the DONE (you install, then say DONE).
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub edited: u64,
    /// Sent back after it: why, in your words, and how many pictures went with them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub back_pics: usize,
    /// Who sent it back (#779): "You" (Send back, or your words to its session), "Cue" (its landing or install
    /// failed), the lead's name (its route back) or the holder's (its NOT DONE). Empty: not sent back, or saved before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_by: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Every project's Desk, as Cue holds it while it runs (saved as it changes: db/desk.rs).
#[derive(Default, Debug)]
pub struct Desk {
    /// Independent Desks. Older project-keyed Desks resolve through the fallback in `project_of`.
    pub spaces: HashMap<String, DeskSpace>,
    pub items: Vec<DeskItem>,
    pub decisions: Vec<DeskDecision>,
    /// Each Desk's lead, keyed by its identity.
    pub lead: HashMap<String, Lead>,
    /// Decisions made since Cue started, for unique ids.
    pub next: u64,
    /// The highest item number given since Cue started, so one dropped meanwhile isn't given again.
    pub item_high: std::sync::atomic::AtomicU64,
    /// Each project's sessions on its Desk, in the order they joined: the ones its lead may route to (saved:
    /// db/desk.rs). You add and remove them; a session given an item joins, as does one you say yes to using.
    pub members: HashMap<String, Vec<String>>,
    /// Every session that has been on each Desk (#921): kept when it leaves `members` (idle a day, closed), so the
    /// Board knows it for the Desk's however old (saved: db/desk.rs). Only you taking it off the Desk drops it.
    pub worked: HashMap<String, HashSet<String>>,
    /// What builds and installs this Cue with a finished item's commit: the app's own (self_install.rs) unless a test
    /// put another in. Not saved.
    pub installer: super::installer::InstallerSlot,
    /// The program a pull request is opened and read with: GitHub's gh unless a test put a fake in. Not saved.
    pub gh: String,
    /// How long a push, a fetch or a gh call may take (ms; 0 for a minute): a test's shorter. Not saved.
    pub net_cap_ms: u64,
    /// Dropped items' copies kept with their work, listed on their Desk (saved: db/desk.rs).
    pub kept: Vec<KeptTree>,
    /// When each Desk's list of what its lead moved (#374) was last cleared (ms; saved: db/desk.rs).
    pub moves_cleared: HashMap<String, u64>,
    /// Each Desk's change feed for its lead (desk/feed.rs): rows past "heard" and the two marks (saved: db/desk.rs).
    pub feed: super::feed::Feeds,
    /// Holds on each repository's code (#540, desk/holds.rs), by item (saved: db/desk.rs).
    pub holds: Vec<super::holds::Hold>,
    /// Bands one Desk's lead sent another's (#540, desk/tell.rs), the last day's (saved: db/desk.rs).
    pub bands: Vec<super::tell::Band>,
    /// What a lead asked a holder, its crew or another Desk while answering you, still waiting for the answer (#2027,
    /// desk/hub/turn/for_you.rs), so that answer carries your question back (saved: db/desk.rs).
    pub asked_for: crate::desk::hub::turn::for_you::AskedFor,
    /// What the Desk keeps only while Cue runs (desk/state.rs): never saved, empty after a restart.
    pub run: super::state::DeskRun,
}

/// A Desk's identity and workspace, independent of its lead and items.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DeskSpace {
    pub id: String,
    pub name: String,
    pub project: String,
    pub folder: String,
    /// The folder of this Desk's clone on each machine its sessions started on (#500): machine -> folder there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub machine_folders: BTreeMap<String, String>,
    /// The machine `folder` is on (#1020): "" for this Mac. A Desk made for a folder on another machine lands there
    /// unless you pick another machine in How work lands (desk/hub/landing/lands_on.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    /// The machine its lead runs on (#1719, desk/hub/lead/lead_place.rs): "" for where its folder is. Only for a Desk
    /// whose folder is on this Mac: its items, landing and Inbox stay here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lead_machine: String,
    /// The lead standing in on this Mac while the lead's machine is away (#1719), saved so a restart still hands back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stand_in: Option<StandIn>,
}

/// A stand-in lead on this Mac for a Desk whose lead's machine went away (#1719): the lead that's away (`away`, named
/// `away_name`) on `machine`, why it went (`why`), the stand-in (`sid`, "" while it starts), and since when (ms).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StandIn {
    pub away: String,
    #[serde(default)]
    pub away_name: String,
    pub machine: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub sid: String,
    #[serde(default)]
    pub at: u64,
}

/// The session that runs a project's Desk, and the name it went by when last seen (shown once it has ended).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lead {
    pub sid: String,
    pub name: String,
    /// What it is ("claude", "pi"; "" not known), so a chat of an ended lead says Pi when it was one (#1683).
    pub harness: String,
}

/// A message to a lead held while it starts (or resumes, or changes), and where its outcome goes: the lead's id once
/// it's sent, or why it wasn't (whoever sent it waits on that; dropped unanswered, it wasn't sent).
#[derive(Debug)]
pub struct Waiting {
    /// Your words: sent after the Desk's summary as built for the lead it reaches (which may not be the one there was
    /// when you sent them).
    pub text: String,
    /// Whose they are, as said where they were sent (#837): yours, or Cue's of a kind.
    pub said: crate::sessions::Said,
    pub reply: std::sync::mpsc::Sender<Result<String, String>>,
}

impl Desk {
    pub fn project_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.spaces.get(id).map_or(id, |d| d.project.as_str())
    }

    pub fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.spaces.get(id).map_or(id, |d| d.name.as_str())
    }

    /// Every Desk this session participates in, with its legacy project Desk as a fallback.
    pub fn scopes(&self, sid: &str, project: &str) -> Vec<String> {
        let mut ids: Vec<String> = self.members.iter().filter(|(_, m)| m.iter().any(|s| s == sid)).map(|(id, _)| id.clone())
            .chain(self.lead_of(sid))
            .chain(self.items.iter().filter(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.project.clone())).collect();
        if ids.is_empty() && !project.is_empty() {
            ids.extend(self.spaces.values().filter(|d| d.project == project).map(|d| d.id.clone()));
            let legacy = self.lead.contains_key(project) || self.members.get(project).is_some_and(|m| !m.is_empty()) || self.items.iter().any(|i| i.project == project);
            if ids.is_empty() || legacy {
                ids.push(project.to_string());
            }
        }
        ids.sort();
        ids.dedup();
        ids
    }
    /// The project whose Desk session `sid` leads.
    pub fn lead_of(&self, sid: &str) -> Option<String> {
        self.lead.iter().find(|(_, l)| l.sid == sid).map(|(p, _)| p.clone())
    }

    /// `project`'s lead's session.
    pub fn lead_sid(&self, project: &str) -> Option<&str> {
        self.lead.get(project).map(|l| l.sid.as_str())
    }

    /// Whether session `sid` is on `project`'s Desk.
    pub fn on_desk(&self, project: &str, sid: &str) -> bool {
        self.members.get(project).is_some_and(|m| m.iter().any(|s| s == sid))
    }

    /// Session `sid` on `project`'s Desk from now: true when it wasn't before.
    pub fn join(&mut self, project: &str, sid: &str) -> bool {
        if sid.is_empty() {
            return false;
        }
        self.worked.entry(project.to_string()).or_default().insert(sid.to_string());
        if self.on_desk(project, sid) {
            return false;
        }
        self.members.entry(project.to_string()).or_default().push(sid.to_string());
        true
    }

    /// Session `sid` off `project`'s Desk: true when it was on it.
    pub fn leave(&mut self, project: &str, sid: &str) -> bool {
        let Some(m) = self.members.get_mut(project) else { return false };
        let before = m.len();
        m.retain(|s| s != sid);
        before != m.len()
    }

    /// The item `id` names: by its number, or by the tag it had before (`alias`).
    /// Calls kept from before #403 sorted as new ones are (#420: and those said again). A lead's: one by a Desk's lead, or by a session that made
    /// a lead's own moves (an earlier lead), or with no item, or on an item its maker didn't hold. Those that changed.
    pub fn sort_calls(&mut self) -> Vec<String> {
        let held: HashMap<&str, &Holder> = self.items.iter().filter_map(|i| i.holder.as_ref().map(|h| (i.id.as_str(), h))).collect();
        let leads: HashSet<String> = self.lead.values().map(|l| l.sid.clone()).chain(self.decisions.iter().filter(|d| !d.act.is_empty() && d.act != "call").map(|d| d.sid.clone())).collect();
        let mut changed = Vec::new();
        // A call said again (a session repeats its DECIDED lines in later replies): the first stays, the rest go behind
        // "Show all" (#420).
        let mut seen: HashSet<(String, Option<String>, String, String)> = HashSet::new();
        for d in self.decisions.iter_mut().filter(|d| d.call) {
            let was = (d.minor, d.act.clone());
            if !seen.insert((d.project.clone(), d.item_id.clone(), d.sid.clone(), call_words(&d.text))) {
                d.minor = true;
            } else {
                // An item no longer loaded and a maker not known as a lead: taken as its holder's (the narrower rule).
                let lead = leads.contains(&d.sid)
                    || match d.item_id.as_deref() {
                        None => true,
                        Some(i) => held.get(i).is_some_and(|h| !h.is(&d.sid)) || (!held.contains_key(i) && self.items.iter().any(|x| x.id == i)),
                    };
                d.sort_call(lead);
            }
            if (d.minor, d.act.as_str()) != (was.0, was.1.as_str()) {
                changed.push(d.id.clone());
            }
        }
        changed
    }

    pub fn item(&self, id: &str) -> Option<&DeskItem> {
        self.items.iter().find(|i| i.id == id).or_else(|| self.items.iter().find(|i| !i.alias.is_empty() && i.alias == id))
    }

    pub fn item_mut(&mut self, id: &str) -> Option<&mut DeskItem> {
        let at = self.items.iter().position(|i| i.id == id).or_else(|| self.items.iter().position(|i| !i.alias.is_empty() && i.alias == id))?;
        self.items.get_mut(at)
    }

    /// The id an item goes by now, for `id` as a line named it (an old tag gives its number); unknown ones as they are.
    pub fn canon(&self, id: &str) -> String {
        self.item(id).map_or_else(|| id.to_string(), |i| i.id.clone())
    }

    /// Items from before numbering (random tags) numbered now, oldest first, after the highest number there is; each
    /// keeps its tag as its `alias`, and what named it (an item's `after`, a decision's item) names its number. The
    /// (old, new) ids changed, to save.
    pub fn number_old(&mut self) -> Vec<(String, String)> {
        let mut old: Vec<usize> = (0..self.items.len()).filter(|&k| self.items[k].id.parse::<u64>().is_err()).collect();
        old.sort_by_key(|&k| (self.items[k].created, k));
        let mut high = super::next_number(self.items.iter().map(|i| i.id.as_str()), 0) - 1;
        let mut changed = vec![];
        for k in old {
            high += 1;
            let it = &mut self.items[k];
            let was = std::mem::replace(&mut it.id, high.to_string());
            if it.alias.is_empty() {
                it.alias = was.clone();
            }
            changed.push((was, it.id.clone()));
        }
        for (was, now) in &changed {
            for it in self.items.iter_mut().filter(|i| i.after.as_deref() == Some(was.as_str())) {
                it.after = Some(now.clone());
            }
            for d in self.decisions.iter_mut().filter(|d| d.item_id.as_deref() == Some(was.as_str())) {
                d.item_id = Some(now.clone());
            }
        }
        changed
    }

    /// A new item's id: the next plain number ("12"), one past the highest any item has (any project's: ids are
    /// shared, so "#12" is one item everywhere). Items from before had random ones ("d7k2"): `number_old` numbers them.
    pub fn new_id(&self) -> String {
        use std::sync::atomic::Ordering;
        let n = super::next_number(self.items.iter().map(|i| i.id.as_str()), self.item_high.load(Ordering::Relaxed));
        self.item_high.fetch_max(n, Ordering::Relaxed);
        n.to_string()
    }

    /// A new decision's id: "k<ms>-<n>".
    pub fn decision_id(&mut self, now_ms: u64) -> String {
        self.next += 1;
        format!("k{now_ms}-{}", self.next)
    }
}

fn is_zero_u64(n: &u64) -> bool {
    *n == 0
}
