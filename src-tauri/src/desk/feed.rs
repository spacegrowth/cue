//! Each Desk's change feed (docs/desk-change-feed-plan.md, option B): one numbered list of Desk changes for its lead,
//! saved in the same write as the change (db/desk.rs `desk_save`), with two saved marks: "sent" up to here and
//! "heard" up to here, each with the lead it belongs to. One sender gives the lead the rows past them in order
//! (desk/hub/lead/feed.rs). Rows are notices, not state: each is checked against its item before it goes.

use std::collections::HashMap;

/// What kind of change a row is. A fixed list, so which ones wake the lead is checked at build time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    /// A new item to route.
    NewItem,
    /// Its holder stopped on it with no DONE and nothing to ask you: the lead settles it.
    Stopped,
    /// Its finishing hasn't moved for its Desk's Finishing stuck after (lands_limits.rs, #1580) with no step of it
    /// running (waiting its turn in the landing line doesn't count), or its check failed twice.
    StuckLanding,
    /// Its holder has sat on a permission prompt nobody answered.
    PermissionStop,
    /// You picked an option on its mocks: it's done, and the item that builds the pick is to route.
    Picked,
    /// A route of it went nowhere: no session by that name, or a new session for it couldn't start.
    RouteFailed,
    /// Its holder ended, or hit its usage limit, with it at work.
    HolderGone,
    /// Its holder asks you something: the lead hears it (at once while you're away, so it can answer for you).
    NeedsYou,
    /// Its work clashed with the main line as it landed: handed back to its holder to settle.
    Clash,
    /// Its holder said DONE, it landed, or it's ready for your check (installed when it needed it).
    Finished,
    /// Away mode turned on or off on the Desk (no item).
    Away,
    /// What you did on the Desk yourself (Send back, Restart, Drop, Put it before): never wakes the lead.
    YouDid,
    /// Your words on it (a Send back, a question) went to its holder, but it waits for a free copy (#567): the lead
    /// hears them at once, so they don't sit unseen in the line.
    WordsWait,
    /// Its work is on another machine (#500) and needs the user: main here isn't pushed for it to start from, or the
    /// machine hasn't answered for a while.
    Machine,
    /// The full run of Cue's own main line passed (no item): never wakes the lead.
    FullRunPassed,
    /// The full run of Cue's own main line failed, or couldn't be made (no item).
    FullRunFailed,
    /// The full run of Cue's own main line failed while this Mac slept through it: it doesn't count and runs again
    /// (#1652, no item). Never wakes the lead: there's nothing for it to do.
    FullRunSlept,
    /// Cue is being installed from a main line no full run passed on (no item): never wakes the lead (#820).
    Installed,
}

/// How a row reaches the lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// Wakes it at once (a parked lead is resumed for it).
    AtOnce,
    /// Goes with the next wake, or alone once it has waited `GROUPED_ALONE_MS`.
    Grouped,
    /// Never wakes it: goes with the next message, so its picture is right.
    Silent,
}

/// What every message of rows ends with, before their numbers: how a kept message is known to carry them.
pub const NUMBERS: &str = "(Desk changes ";

/// What the key of an Away row turning it off starts with (silent: `Change::wake_in`).
pub const AWAY_OFF: &str = "off:";

/// What the key of a row that asks nothing of the lead starts with (#1866: a full run that couldn't be made, or failed
/// on no item with main still open): silent, whatever its kind.
/// Not "quiet:", which keys a machine gone quiet (remote_item.rs), a question that wakes the lead.
pub const QUIET: &str = "asks-nothing:";

/// What the key of a full run failure traced to an item starts with: it always wakes the lead, never a repeat.
pub const TRACED: &str = "traced:";

/// What the key of a row saying a machine is still low on disk starts with (landing/disk_low.rs, #1996), then the machine
/// and when. Said once a day: never a repeat of the day before's, nor folded into another machine's row.
pub const LOW_DISK: &str = "disk-low:";

/// How long a grouped row waits for a wake before it goes on its own.
pub const GROUPED_ALONE_MS: u64 = 5 * 60_000;

/// How many quiet notices wait for the lead's next Desk block (#1866): the oldest go first. Activity keeps them all.
pub const NOTICES_KEPT: usize = 12;

/// How much of a quiet notice the Desk block carries: a finished item's answer is on its Ready to check card.
const NOTICE_CHARS: usize = 300;

impl ChangeKind {
    pub const ALL: [ChangeKind; 18] = [
        ChangeKind::NewItem,
        ChangeKind::Stopped,
        ChangeKind::StuckLanding,
        ChangeKind::PermissionStop,
        ChangeKind::Picked,
        ChangeKind::RouteFailed,
        ChangeKind::HolderGone,
        ChangeKind::NeedsYou,
        ChangeKind::Clash,
        ChangeKind::Finished,
        ChangeKind::Away,
        ChangeKind::YouDid,
        ChangeKind::WordsWait,
        ChangeKind::Machine,
        ChangeKind::FullRunPassed,
        ChangeKind::FullRunFailed,
        ChangeKind::FullRunSlept,
        ChangeKind::Installed,
    ];

    pub fn wake(self) -> Wake {
        match self {
            ChangeKind::NewItem
            | ChangeKind::Stopped
            | ChangeKind::StuckLanding
            | ChangeKind::PermissionStop
            | ChangeKind::Picked
            | ChangeKind::RouteFailed
            | ChangeKind::HolderGone
            | ChangeKind::WordsWait
            | ChangeKind::Machine
            | ChangeKind::FullRunFailed => Wake::AtOnce,
            ChangeKind::NeedsYou | ChangeKind::Away => Wake::Grouped,
            // Finished (said DONE, landed, ready for your check), installed, a full run passed: nothing for the lead
            // to do, so no turn of its own (#820, #1866: ready for your check woke it alone after five minutes, #1374,
            // and its whole reply was filler; you see it on Ready to check). Activity shows them at once and the
            // lead's next Desk block carries them; a stuck or failed one raises its own row, which wakes it. A clash
            // back with its holder needs nothing from the lead either, nor does Away turning off (`Change::wake_in`),
            // #1400: alone, each started a turn whose only reply was filler in its chat (docs/rules/README.md, rule 1).
            ChangeKind::YouDid | ChangeKind::FullRunPassed | ChangeKind::FullRunSlept | ChangeKind::Finished | ChangeKind::Installed | ChangeKind::Clash => Wake::Silent,
        }
    }

    /// How it wakes the lead with Away in force on its Desk (`away`) or not: a holder's ask wakes it at once under
    /// Away, since the lead answers for you then.
    pub fn wake_in(self, away: bool) -> Wake {
        if away && self == ChangeKind::NeedsYou { Wake::AtOnce } else { self.wake() }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::NewItem => "new",
            ChangeKind::Stopped => "stopped",
            ChangeKind::StuckLanding => "stuck_landing",
            ChangeKind::PermissionStop => "permission",
            ChangeKind::Picked => "picked",
            ChangeKind::RouteFailed => "route_failed",
            ChangeKind::HolderGone => "holder_gone",
            ChangeKind::NeedsYou => "needs_you",
            ChangeKind::Clash => "clash",
            ChangeKind::Finished => "finished",
            ChangeKind::Away => "away",
            ChangeKind::YouDid => "you",
            ChangeKind::WordsWait => "words_wait",
            ChangeKind::Machine => "machine",
            ChangeKind::FullRunPassed => "full_run_passed",
            ChangeKind::FullRunFailed => "full_run_failed",
            ChangeKind::FullRunSlept => "full_run_slept",
            ChangeKind::Installed => "installed",
        }
    }

    pub fn parse(s: &str) -> Option<ChangeKind> {
        ChangeKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// One change: row `n` of Desk `desk`, about item `item`. `key`: what makes a repeat of it the same row (a stop's
/// item `updated`), so a timer that sees it again adds nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub desk: String,
    pub n: u64,
    pub item: String,
    pub kind: ChangeKind,
    pub words: String,
    pub key: String,
    pub created_ms: u64,
}

impl Change {
    /// What a row is about besides its item: a low disk's machine, "" for any other. Only rows about the same fold.
    fn about(&self) -> &str {
        if self.key.starts_with(LOW_DISK) { self.key.rsplit_once(':').map_or("", |(m, _)| m) } else { "" }
    }

    /// Whether it's a notice of Cue's (#1866): finished, installed, a full run that passed or slept, one keyed `QUIET`.
    /// Not what you did, a clash or Away turning off: silent too, they still go with the lead's next message.
    pub fn notice(&self) -> bool {
        self.key.starts_with(QUIET) || matches!(self.kind, ChangeKind::Finished | ChangeKind::Installed | ChangeKind::FullRunPassed | ChangeKind::FullRunSlept)
    }

    /// How this row wakes the lead (`ChangeKind::wake_in`), but one keyed `QUIET` (#1866) and Away turning off (keyed
    /// "off:…", lead/feed.rs `desk_feed_away`) are silent (#1400): the lead has nothing to do for them, and alone each
    /// only drew filler in its chat. Away turning on brings the rules it decides by: grouped.
    pub fn wake_in(&self, away: bool) -> Wake {
        if self.key.starts_with(QUIET) || (self.kind == ChangeKind::Away && self.key.starts_with(AWAY_OFF)) {
            Wake::Silent
        } else {
            self.kind.wake_in(away)
        }
    }
}

/// A mark: up to row `n`, for lead `lead`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub n: u64,
    pub lead: String,
}

/// One Desk's feed as Cue holds it: its rows past "heard", the marks, and the next number.
#[derive(Clone, Debug, Default)]
pub struct Feed {
    pub rows: Vec<Change>,
    pub next: u64,
    pub sent: Mark,
    pub heard: Mark,
    /// How many of the lead's turns had ended (`Session::turn_ends`) when the sent rows reached it, and whether Cue
    /// kept them for the end of the lead's turn then and they haven't gone yet. Only a turn ended after that count,
    /// with them gone, heard them. Not saved: after a restart, both are read off the lead's session again
    /// (desk/hub/lead/feed.rs `restored`, #2185), and sending goes on past "sent".
    pub sent_turn: u64,
    pub sent_kept: bool,
    /// A send to the lead is under way: another for this Desk waits for it (one at a time, so the marks move in
    /// order).
    pub sending: bool,
    /// Rows numbered but not saved yet (`desk_save` writes them with the items).
    pub unsaved: Vec<u64>,
    /// Quiet rows (#1866, `Feed::sort`): asking nothing of the lead, they never go in a message of the feed; each is
    /// put in Activity once, and its words wait in `notices` for the lead's next Desk block. `sorted`: rows up to
    /// here were sorted; `quiet`: those of them past "heard" that are quiet. Not saved: after a restart, rows past
    /// "sent" are sorted again (one may show twice in Activity then).
    pub sorted: u64,
    pub quiet: Vec<u64>,
    pub notices: Vec<String>,
    /// The last Desk-level row sorted (no item): its kind and `shape`. The same again is a repeat, quiet.
    pub last_line: Option<(ChangeKind, String)>,
}

impl Feed {
    /// The row past "heard" with this item, kind and key, if there is one.
    fn has(&self, item: &str, kind: ChangeKind, key: &str) -> bool {
        self.rows.iter().any(|r| r.item == item && r.kind == kind && r.key == key)
    }

    /// Where sending starts for lead `lead`: past "sent" when it went to that lead, else (a new lead, a send that failed)
    /// past "heard".
    pub fn from_for(&self, lead: &str) -> u64 {
        if self.sent.lead == lead && self.sent.n >= self.heard.n { self.sent.n } else { self.heard.n }
    }

    /// The lead `lead`'s turn ended cleanly, its `turn`th to end: what was sent to it before that turn is heard
    /// (a turn counted after the send, with a kept message gone by then). False when nothing moved.
    pub fn heard_by(&mut self, lead: &str, turn: u64) -> bool {
        if self.sent.lead != lead || self.sent.n <= self.heard.n || turn <= self.sent_turn || self.sent_kept {
            return false;
        }
        self.heard = self.sent.clone();
        self.drop_heard();
        true
    }

    /// Rows up to "heard" let go.
    pub fn drop_heard(&mut self) {
        let heard = self.heard.n;
        self.rows.retain(|r| r.n > heard);
        self.quiet.retain(|n| *n > heard);
    }

    /// Rows `live` (past what was sorted, those that still apply, in order) sorted (#1866): Cue's notices that ask
    /// nothing of the lead (`Change::notice`, silent with Away in force or not, `away`), and a Desk-level row saying what the last one
    /// said (`shape`: a full run that couldn't be made, twenty times over), are marked quiet and their words kept for
    /// the next Desk block. `last`: the last row number looked at. The quiet ones, for Activity.
    pub fn sort<'a>(&mut self, live: &[&'a Change], last: u64, away: bool) -> Vec<&'a Change> {
        self.sorted = self.sorted.max(last);
        let mut quiet = Vec::new();
        for r in live {
            // Never Away (its rules change with each), a full run failure traced to an item, nor a low disk: those ask
            // the lead.
            let repeat = r.item.is_empty() && r.kind != ChangeKind::Away && !r.key.starts_with(TRACED) && !r.key.starts_with(LOW_DISK) && {
                let line = (r.kind, shape(&r.words));
                let same = self.last_line.as_ref() == Some(&line);
                self.last_line = Some(line);
                same
            };
            if repeat || (r.notice() && r.wake_in(away) == Wake::Silent) {
                self.quiet.push(r.n);
                self.notices.push(r.words.trim().to_string());
                quiet.push(*r);
            }
        }
        let extra = self.notices.len().saturating_sub(NOTICES_KEPT);
        self.notices.drain(..extra);
        quiet
    }
}

/// `words` with every word holding a digit (a commit, a time, a count, an item number) left out: two Desk notices that
/// differ only there say the same thing.
pub fn shape(words: &str) -> String {
    words.split_whitespace().filter(|w| !w.chars().any(|c| c.is_ascii_digit())).collect::<Vec<_>>().join(" ")
}

/// What the lead's Desk block says of `notices` (#1866): Cue's notices since its last, none asking anything of it.
pub fn notices_note(notices: &[String]) -> String {
    if notices.is_empty() {
        return String::new();
    }
    let line = |w: &str| {
        let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
        if w.chars().count() > NOTICE_CHARS { format!("- {}…", w.chars().take(NOTICE_CHARS).collect::<String>()) } else { format!("- {w}") }
    };
    let lines: Vec<String> = notices.iter().map(|w| line(w)).collect();
    crate::owner::in_prompt(&format!("\nCue's notices since your last message (already in Activity; nothing to do for them, so don't answer them):\n{}\n", lines.join("\n")))
}

impl Feed {

    /// The kept message with the sent rows went to the lead, whose turns ended so far are `turn`: the turn it starts
    /// is the one that hears them.
    pub fn kept_went(&mut self, turn: u64) {
        self.sent_kept = false;
        self.sent_turn = self.sent_turn.max(turn);
    }

    /// The kept message with the sent rows never went (taken back, its session gone): sent again from "heard".
    pub fn kept_dropped(&mut self) {
        self.sent = self.heard.clone();
        self.sent_kept = false;
    }
}

/// Every Desk's feed, by Desk.
pub type Feeds = HashMap<String, Feed>;

/// A new row on Desk `desk`: numbered now, in the same change as what it says, and saved with it. None when a row
/// with the same item, kind and key is still past "heard" (a timer seeing the same change again).
pub fn add(feeds: &mut Feeds, desk: &str, item: &str, kind: ChangeKind, words: String, key: &str, now: u64) -> Option<u64> {
    let f = feeds.entry(desk.to_string()).or_default();
    if f.has(item, kind, key) {
        return None;
    }
    f.next = f.next.max(f.heard.n).max(f.sent.n) + 1;
    let n = f.next;
    f.rows.push(Change { desk: desk.to_string(), n, item: item.to_string(), kind, words, key: key.to_string(), created_ms: now });
    f.unsaved.push(n);
    Some(n)
}

/// Of `rows` (in order), those that still apply (`applies`), two of the same item and kind (`Change::about` too)
/// folded into the latest.
pub fn still_apply<'a>(rows: &'a [Change], applies: impl Fn(&Change) -> bool) -> Vec<&'a Change> {
    let live: Vec<&Change> = rows.iter().filter(|r| applies(r)).collect();
    live.iter().enumerate().filter(|(i, r)| !live[i + 1..].iter().any(|l| l.item == r.item && l.kind == r.kind && l.about() == r.about())).map(|(_, r)| *r).collect()
}

/// Whether `rows` (those that still apply) should go now: one wakes at once, or a grouped one has waited long enough.
/// `away`: Away is in force on their Desk.
pub fn wakes(rows: &[&Change], now: u64, away: bool) -> bool {
    rows.iter().any(|r| match r.wake_in(away) {
        Wake::AtOnce => true,
        Wake::Grouped => now >= r.created_ms + GROUPED_ALONE_MS,
        Wake::Silent => false,
    })
}

/// The numbers of `rows` as the lead reads them: "41–44", or "41, 43–44" with a gap.
pub fn numbers(rows: &[&Change]) -> String {
    let mut runs: Vec<(u64, u64)> = Vec::new();
    for r in rows {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == r.n => *end = r.n,
            _ => runs.push((r.n, r.n)),
        }
    }
    runs.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}–{b}") }).collect::<Vec<_>>().join(", ")
}

/// The message for `rows`: each row's words in order, then `tail` (what's said once for them all, as "Route it now"
/// for new items), then which numbers they are (the lead skips numbers it has seen already). Rows only: the Desk's
/// summary goes only to a new or resumed lead.
pub fn message(rows: &[&Change], tail: &str) -> String {
    let mut words: Vec<&str> = rows.iter().map(|r| r.words.trim()).collect();
    if !tail.trim().is_empty() {
        words.push(tail.trim());
    }
    // Cue's words say "the owner": the lead hears your name (#574).
    crate::owner::in_prompt(&format!("{}\n\n{NUMBERS}{})", words.join("\n\n"), numbers(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feeds_with(rows: &[(&str, ChangeKind, &str)]) -> Feeds {
        let mut f = Feeds::new();
        for (item, kind, key) in rows {
            add(&mut f, "d", item, *kind, format!("{item} {}", kind.as_str()), key, 0);
        }
        f
    }

    #[test]
    fn rows_are_numbered_in_order_and_a_repeat_from_a_timer_adds_nothing() {
        let mut f = feeds_with(&[("a", ChangeKind::NewItem, ""), ("b", ChangeKind::Stopped, "10")]);
        assert_eq!(add(&mut f, "d", "b", ChangeKind::Stopped, "again".into(), "10", 0), None, "same item, kind and key");
        assert_eq!(add(&mut f, "d", "b", ChangeKind::Stopped, "later".into(), "11", 0), Some(3), "the item changed since");
        assert_eq!(f["d"].rows.iter().map(|r| r.n).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(f["d"].unsaved, vec![1, 2, 3]);
    }

    #[test]
    fn rows_that_no_longer_apply_are_left_out_and_two_of_a_kind_fold_into_the_latest() {
        let f = feeds_with(&[("a", ChangeKind::Stopped, "1"), ("b", ChangeKind::NewItem, ""), ("a", ChangeKind::Stopped, "2"), ("c", ChangeKind::Stopped, "1")]);
        let rows = &f["d"].rows;
        let kept = still_apply(rows, |r| r.item != "c");
        assert_eq!(kept.iter().map(|r| r.n).collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(numbers(&kept), "2–3");
        let m = message(&kept, "Route it now.");
        assert!(m.starts_with("b new\n\na stopped\n\nRoute it now.") && m.ends_with("(Desk changes 2–3)"), "{m}");
        assert_eq!(numbers(&[&rows[0], &rows[2], &rows[3]]), "1, 3–4");
    }

    #[test]
    fn heard_moves_only_on_a_turn_counted_after_the_send_to_the_lead_it_went_to() {
        let mut f = feeds_with(&[("a", ChangeKind::NewItem, ""), ("b", ChangeKind::NewItem, "")]);
        let d = f.get_mut("d").unwrap();
        assert_eq!(d.from_for("L"), 0);
        (d.sent, d.sent_turn) = (Mark { n: 2, lead: "L".into() }, 4);
        assert_eq!(d.from_for("L"), 2);
        assert_eq!(d.from_for("M"), 0, "a new lead starts from heard");
        assert!(!d.heard_by("M", 5), "another lead's turn");
        assert!(!d.heard_by("L", 4), "the turn that ended before the send");
        d.sent_kept = true;
        assert!(!d.heard_by("L", 5), "kept and not gone yet");
        d.kept_went(5);
        assert!(!d.heard_by("L", 5), "the turn it was kept through");
        assert!(d.heard_by("L", 6));
        assert_eq!((d.heard.n, d.rows.len()), (2, 0));
    }

    #[test]
    fn grouped_rows_wait_for_a_wake_or_five_minutes() {
        let r = Change { desk: "d".into(), n: 1, item: "a".into(), kind: ChangeKind::NewItem, words: String::new(), key: String::new(), created_ms: 0 };
        assert!(wakes(&[&r], 0, false));
        let g = Change { kind: ChangeKind::NeedsYou, created_ms: 1_000, ..r.clone() };
        assert!(!wakes(&[&g], 1_000 + GROUPED_ALONE_MS - 1, false), "a grouped row alone waits");
        assert!(wakes(&[&g], 1_000 + GROUPED_ALONE_MS, false), "then goes on its own");
        for kind in [ChangeKind::YouDid, ChangeKind::Finished, ChangeKind::Installed, ChangeKind::Clash] {
            let s = Change { kind, ..r.clone() };
            assert!(!wakes(&[&s], u64::MAX, false), "a silent row never wakes: {kind:?}");
        }
        // Away turning off needs nothing from the lead (#1400); turning on brings the rules it decides by.
        let off = Change { kind: ChangeKind::Away, key: format!("{AWAY_OFF}1"), ..g.clone() };
        assert!(!wakes(&[&off], u64::MAX, false), "Away off never wakes");
        let on = Change { kind: ChangeKind::Away, key: "1".into(), ..g.clone() };
        assert!(wakes(&[&on], 1_000 + GROUPED_ALONE_MS, false), "Away on goes on its own");
        // Its holder said DONE, it landed, it's ready for your check: silent (#1866; it was grouped, #1374).
        for key in ["said:1", "landed:1", "check:1"] {
            let s = Change { kind: ChangeKind::Finished, key: key.into(), ..g.clone() };
            assert!(!wakes(&[&s], u64::MAX, true), "{key}");
        }
        // A full run that asks nothing of the lead is keyed quiet: silent though its kind wakes at once.
        let failed = Change { kind: ChangeKind::FullRunFailed, item: String::new(), ..r.clone() };
        assert!(wakes(&[&failed], 0, false));
        assert!(!wakes(&[&Change { key: format!("{QUIET}x"), ..failed.clone() }], u64::MAX, false));
        let ask = Change { kind: ChangeKind::NeedsYou, ..g.clone() };
        assert!(!wakes(&[&ask], 1_000, false) && wakes(&[&ask], 1_000, true), "a holder's ask wakes at once under Away");
        assert!(ChangeKind::ALL.iter().all(|k| ChangeKind::parse(k.as_str()) == Some(*k)));
    }

    #[test]
    fn notices_that_ask_nothing_and_repeats_are_sorted_quiet_while_a_stop_and_a_new_failure_are_not() {
        let line = |n: u64, kind, item: &str, words: &str| Change { desk: "d".into(), n, item: item.into(), kind, words: words.into(), key: n.to_string(), created_ms: 0 };
        let rows = [
            line(1, ChangeKind::Finished, "4", "#4 finished: it landed on the main line. Nothing to do unless it gets stuck."),
            line(2, ChangeKind::Stopped, "5", "#5 stopped."),
            line(3, ChangeKind::FullRunFailed, "", "Full run couldn't be made on main at 1a2b3c4: no room. It's tried again once main moves."),
            line(4, ChangeKind::FullRunFailed, "", "Full run couldn't be made on main at 9f8e7d6: no room. It's tried again once main moves."),
            line(5, ChangeKind::FullRunPassed, "", "Full run passed on main."),
            line(6, ChangeKind::FullRunFailed, "", "Full run couldn't be made on main at 0c0c0c0: no room. It's tried again once main moves."),
            line(7, ChangeKind::Installed, "", "Installed."),
        ];
        let mut f = Feed::default();
        let live: Vec<&Change> = rows.iter().collect();
        let quiet = f.sort(&live, 7, false);
        assert_eq!(quiet.iter().map(|r| r.n).collect::<Vec<_>>(), vec![1, 4, 5, 7], "the first failure wakes, its repeat doesn't; after a pass it's news again");
        assert_eq!((f.sorted, f.quiet.clone(), f.notices.len()), (7, vec![1, 4, 5, 7], 4));
        let note = notices_note(&f.notices);
        assert!(note.contains("- #4 finished: it landed") && note.contains("nothing to do for them"), "{note}");
        (f.heard.n, f.rows) = (4, rows.to_vec());
        f.drop_heard();
        assert_eq!((f.rows.len(), f.quiet.clone()), (3, vec![5, 7]));
    }

    /// #1996: two machines low at once are two rows, a machine's own day after day fold, and neither is a repeat to keep quiet.
    #[test]
    fn a_low_disk_is_never_folded_into_another_machines_nor_kept_quiet_as_a_repeat() {
        let line = |n: u64, key: &str, words: &str| Change { desk: "d".into(), n, item: String::new(), kind: ChangeKind::Machine, words: words.into(), key: key.into(), created_ms: 0 };
        let rows = [
            line(1, "disk-low:box:1", "box is still low on disk: 5 GB free."),
            line(2, "disk-low:box:2", "box is still low on disk: 4 GB free."),
            line(3, "disk-low::2", "this Mac is still low on disk: 9 GB free."),
            line(4, "health:lap:back:2", "lap is taking work again."),
        ];
        assert_eq!(still_apply(&rows, |_| true).iter().map(|r| r.n).collect::<Vec<_>>(), vec![2, 3, 4]);
        let mut f = Feed::default();
        assert!(f.sort(&[&rows[0], &rows[1]], 2, false).is_empty());
        assert!(wakes(&[&rows[1]], 0, false));
    }
}
