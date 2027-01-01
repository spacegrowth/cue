//! The one sender of each Desk's change feed (desk/feed.rs) to its lead. It runs on Cue's own thread (`later`), after
//! a change that added rows, as the lead's turn ends, and on the finishing tick as a backstop. It never sends while
//! the lead is mid-turn, asking you something on a card that holds its turn (an ASK line doesn't, #2181), or stopped by a usage limit (a message would bounce off the limit and
//! cancel Cue's carry-on). Each message carries only its rows, numbered; a lead that's new to the feed (a new lead)
//! gets the Desk's summary first, and a parked one is resumed with it, only for a row that wakes at once.

use crate::desk::feed::{self, Change, ChangeKind, Mark, Wake};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskDecision, DeskItem};

/// What a lead is told with the Desk's summary right after its conversation was compacted (`desk_lead_compacted`).
pub(crate) const LEAD_COMPACTED: &str = "Your conversation was just compacted. Here is the Desk as it stands; nothing to do unless something in it needs you.";

/// A new item `id` on Desk `project`: a row for its lead to route it, while it's still new and held by nobody.
pub(crate) fn new_item(st: &mut Store, project: &str, id: &str, now: u64) {
    let Some(it) = st.desk.item(id).filter(|i| i.project == project && i.state == "new" && i.holder.is_none()) else { return };
    let words = crate::desk::new_item_words(it);
    feed::add(&mut st.desk.feed, project, id, ChangeKind::NewItem, words, "", now);
}

/// A row of a kind raised once per change (by a timer, or a check that runs again): the key of the last one is kept
/// on the item (`fed`), so the same change seen again adds nothing, even after its lead heard it. True when it was
/// added: the item changed, so the caller saves it (its `Effects::items`) with the row.
pub(crate) fn raise(st: &mut Store, project: &str, id: &str, kind: ChangeKind, words: String, key: &str, now: u64) -> bool {
    let Some(it) = st.desk.item_mut(id) else { return false };
    if it.fed.get(kind.as_str()).is_some_and(|k| k == key) {
        return false;
    }
    it.fed.insert(kind.as_str().to_string(), key.to_string());
    feed::add(&mut st.desk.feed, project, id, kind, words, key, now);
    true
}

/// `raise`, on a Desk with a lead only: with no lead, nobody's there to hear it, and a new lead's summary says how
/// things stand.
pub(crate) fn note(st: &mut Store, project: &str, id: &str, kind: ChangeKind, words: String, key: &str, now: u64) -> bool {
    st.desk.lead_sid(project).is_some() && raise(st, project, id, kind, words, key, now)
}

/// Item `id`'s holder asks you `q` (asked at `asked`): a row for its lead, which answers it for you while you're away.
pub(crate) fn needs_you(st: &mut Store, id: &str, q: &str, asked: u64) -> bool {
    let Some(it) = st.desk.item(id) else { return false };
    let who = it.holder.as_ref().map(|h| format!(" {}", h.name)).unwrap_or_default();
    let words = format!("#{id} ({})'s holder{who} asks the owner: \"{}\". It waits on the answer, shown on the item; while Away is on, answer it for the owner.", it.title, q.trim());
    let project = it.project.clone();
    note(st, &project, id, ChangeKind::NeedsYou, words, &asked.to_string(), asked)
}

/// Item `id`'s work clashed with the main line as it landed, and went back to its holder to settle it (#371).
pub(crate) fn clash(st: &mut Store, id: &str, question: &str, now: u64) -> bool {
    let Some(it) = st.desk.item(id) else { return false };
    let Some(h) = it.holder.clone() else { return false };
    let words = format!("#{id} ({}) clashed with the main line as it landed: {question}. It's back with {} to settle; nothing for you unless it can't.", it.title, h.name);
    let (project, key) = (it.project.clone(), format!("{}:{}", h.sid, it.checks.len()));
    note(st, &project, id, ChangeKind::Clash, words, &key, now)
}

/// How far item `id` has finished: "said" (its holder said DONE), "landed", "check" (ready for your check, installed
/// when it needed it). A row for its lead, once per round of each.
pub(crate) fn finished(st: &mut Store, id: &str, how: &str, now: u64) -> bool {
    let Some(it) = st.desk.item(id) else { return false };
    let what = match how {
        "said" => "its holder said DONE; Cue lands it now",
        "landed" => "it landed on the main line",
        _ => "it's ready for the owner's check",
    };
    // A question or a check ready for yours: its answer with it (#1584), so the lead reads it without its session.
    let answer = match super::item_lines::answer_lines(it).filter(|_| how == "check") {
        Some(a) => format!(" Its answer:\n{a}\n"),
        None => " ".to_string(),
    };
    let words = format!("#{id} ({}) finished: {what}.{answer}Nothing to do unless it gets stuck.", it.title);
    let (project, key) = (it.project.clone(), format!("{how}:{}", it.checks.len()));
    note(st, &project, id, ChangeKind::Finished, words, &key, now)
}

/// What you did on item `id` yourself (`act`, from the Desk): a silent row, so its lead's picture is right when it
/// next hears from the Desk. Read before the act (a drop removes the item). A Send back carries your words (`text`, #567).
pub(crate) fn you_did(st: &Store, id: &str, act: &str, text: &str) -> Option<(String, String)> {
    let it = st.desk.item(id)?;
    let t = format!("#{id} ({})", it.title);
    let words = match act {
        "send_back" => format!("The owner sent {t} back to its holder: \"{}\".", crate::desk::your_words(text).0.trim()),
        "ask" => format!("The owner asked {t}'s holder: \"{}\".", crate::desk::your_words(text).0.trim()),
        "start_now" => format!("The owner restarted {t}."),
        "drop" => format!("The owner dropped {t}."),
        "pause" => format!("The owner paused {t}: leave it paused till they resume it."),
        "resume" => format!("The owner resumed {t}."),
        "put_before" => format!("The owner put {t} before #{}, which now waits on it.", it.after.clone().unwrap_or_default()),
        _ => return None,
    };
    Some((it.project.clone(), words))
}

/// What the finishing tick raises as time passes, each item's at most once per change (`raise`): finishing stuck on
/// one step, a holder gone or at its usage limit with an item at work. The items raised, to be saved.
pub(crate) fn watch(st: &mut Store, now: u64) -> Vec<String> {
    let found: Vec<(String, String, ChangeKind, String, String)> = st
        .desk
        .items
        .iter()
        .filter(|it| st.desk.lead_sid(&it.project).is_some())
        .filter_map(|it| {
            let (kind, key, words) = landing_stuck(it, now, crate::desk::lands::limits::LANDING_STUCK.ms(&it.project)).map(|(k, w)| (ChangeKind::StuckLanding, k, w)).or_else(|| holder_gone(st, it).map(|(k, w)| (ChangeKind::HolderGone, k, w)))?;
            Some((it.project.clone(), it.id.clone(), kind, key, words))
        })
        .collect();
    found.into_iter().filter(|(project, id, kind, key, words)| raise(st, project, id, *kind, words.clone(), key, now)).map(|(_, id, ..)| id).collect()
}

/// Item `it`'s finishing stuck on one step for `stuck` ms (its Desk's Finishing stuck after, #1580) with nothing asked
/// and no step of it running: (its key "step:since", the row's words). Its clock, only time this Mac was awake (slept.rs), is from when it last moved (`moved`: its
/// check began, it landed, a step began) or changed step, the later. Waiting its turn in the landing line (step "line"
/// with no wait), queued for an install, or in review is not stuck; nor is a step of its check or after landing
/// running (a long deploy), which its step caps stop; nor one waiting on a git lock file left behind (#2055): its
/// Clear it is the owner's, one press however many items wait, and the lead isn't sent to remove it item by item.
fn landing_stuck(it: &DeskItem, now: u64, stuck: u64) -> Option<(String, String)> {
    let f = it.finish.as_ref().filter(|_| it.state == "finishing")?;
    let moving = matches!(f.step.as_str(), "commit" | "checking" | "landing" | "building" | "installing" | "starting") || (f.step == "line" && !f.wait.is_empty() && f.lock.is_empty());
    let since = f.at.max(f.moved);
    let still = crate::slept::awake_ms("", since, now);
    // Only waiting for the connection (#2126): nothing the lead could clear.
    let no_link = f.wait == crate::desk::hub::landing::no_link::WAITS;
    if !moving || no_link || !f.question.is_empty() || still < stuck || crate::desk::hub::landing::now_line::live(&it.project, &it.id) {
        return None;
    }
    let wait = if f.wait.is_empty() { String::new() } else { format!(" ({})", f.wait) };
    let mins = still / 60_000;
    // Its own steps after landing with no run going (Cue restarted): the line that runs them again.
    let fix = if f.steps_wait { format!("RUN AGAIN: #{} runs its steps after landing again, CLOSE: #{} clears it", it.id, it.id) } else { "Find what holds it and clear it".to_string() };
    let words = format!("#{} ({}) is stuck finishing: its {} step hasn't moved for {mins} minutes{wait}. {fix}, or ask the owner (ASK: #{} | …).", it.id, it.title, f.step, it.id);
    Some((format!("{}:{since}", f.step), words))
}

/// Item `it` at work with a holder of its own (not crew, not a lead) that ended, hit its usage limit or didn't wake: (its key
/// "sid:why:updated", the row's words).
fn holder_gone(st: &Store, it: &DeskItem) -> Option<(String, String)> {
    let h = it.holder.as_ref().filter(|h| it.state == "working" && crate::desk::hub::core::desk::crew_parts(h).is_none() && h.lead_sid.is_empty())?;
    if st.desk.lead_of(&h.sid).is_some() {
        return None;
    }
    let (why, words) = match st.sessions.get(&h.sid) {
        Some(s) if s.state == "limited" => ("limited", "hit its usage limit with it at work. It carries on once the limit resets; ROUTE it to another session if it can't wait."),
        None if st.ended.iter().any(|(_, s)| s.origin.session_id == h.sid) => ("ended", "ended with it at work. ROUTE it to a session, or to new."),
        // Woken for a message and it really ended before taking it, or wouldn't start (#857): the message is kept on its
        // chat, not taken. One only slow to start or read is waited for and never shows here (#1343).
        Some(_) if st.sessions.last_no_wake(&h.sid) => ("no_wake", "didn't wake for the last message sent to it (Cue started it again and it ended before reading it, or wouldn't start). ROUTE it to another session, or to new."),
        _ => return None,
    };
    Some((format!("{}:{why}:{}", h.sid, it.updated), format!("#{} ({})'s holder {} {words}", it.id, it.title, h.name)))
}

/// The rows numbered since the last save, every Desk's, in order: saved with the items they came with.
pub(crate) fn unsaved(st: &mut Store) -> Vec<Change> {
    let mut out = Vec::new();
    for f in st.desk.feed.values_mut() {
        for n in std::mem::take(&mut f.unsaved) {
            if let Some(r) = f.rows.iter().find(|r| r.n == n) {
                out.push(r.clone());
            }
        }
    }
    out
}

/// Whether row `r` still says something true of its item: a stop not settled since, a new item not routed yet.
fn applies(st: &Store, r: &Change) -> bool {
    // Said once and true still: what you did, Away turned on or off (a later one folds it), your pick (its mocks item
    // may have left memory since: it's done), how a full run of the main line ended.
    if matches!(r.kind, ChangeKind::YouDid | ChangeKind::Away | ChangeKind::Picked | ChangeKind::FullRunPassed | ChangeKind::FullRunFailed | ChangeKind::FullRunSlept | ChangeKind::Installed) {
        return true;
    }
    // A machine taking no work, or back (#1398): said once each way; a later one folds the earlier.
    // Build files Cue can't clear on a machine (#1503), or one still low on disk (#1996): said once a day.
    if r.kind == ChangeKind::Machine && (r.key.starts_with("health:") || r.key.starts_with(crate::desk::hub::landing::disk::CANT_KEY) || r.key.starts_with(feed::LOW_DISK)) {
        return true;
    }
    let Some(it) = st.desk.item(&r.item) else { return false };
    match r.kind {
        ChangeKind::NewItem => it.state == "new" && it.holder.is_none(),
        // Not once it's in line for a free copy (#633): it waits for that, it isn't stopped.
        // Or waiting on nothing that runs (#1882, key "wait:<its last change>"), while it still says that wait.
        ChangeKind::Stopped => it.state == "working" && !crate::desk::hub::landing::trees::in_line(it) && match r.key.strip_prefix("wait:") {
            Some(k) => it.waits.as_ref().is_some_and(|(u, _)| u.to_string() == k),
            None => it.stop.is_some_and(|(u, _)| u.to_string() == r.key),
        },
        ChangeKind::StuckLanding => match r.key.strip_prefix("checks:") {
            Some(n) => it.checks.len().to_string() == n,
            // Its key is `landing_stuck`'s: the step and when it last moved.
            None => it.state == "finishing" && it.finish.as_ref().is_some_and(|f| format!("{}:{}", f.step, f.at.max(f.moved)) == r.key),
        },
        ChangeKind::PermissionStop => st.items.iter().any(|c| c.id == r.key && c.status == "pending"),
        ChangeKind::RouteFailed => match r.key.strip_prefix("route:") {
            Some(to) => it.route_failed == to,
            None => !it.start_failed.is_empty(),
        },
        ChangeKind::HolderGone => holder_gone(st, it).is_some_and(|(k, _)| k == r.key),
        // Not answered since.
        ChangeKind::NeedsYou => it.asks.as_ref().is_some_and(|(_, at)| at.to_string() == r.key),
        // Still at work with the holder it went back to.
        ChangeKind::Clash => it.state == "working" && it.holder.as_ref().is_some_and(|h| r.key.rsplit_once(':').is_some_and(|(sid, _)| sid == h.sid)),
        // Still waiting for its copy (once it has one, its holder is at work with the words).
        ChangeKind::WordsWait => it.tree_wait,
        // Still on its machine, not landed yet. Kept off a machine that can't do it (#1021): till it's done.
        ChangeKind::Machine if r.key.starts_with("fit:") => matches!(it.state.as_str(), "new" | "queued" | "working"),
        ChangeKind::Machine => it.remote.is_some() && matches!(it.state.as_str(), "working" | "finishing"),
        // Not sent back to work since.
        ChangeKind::Finished => matches!(it.state.as_str(), "finishing" | "to_check" | "done"),
        ChangeKind::YouDid | ChangeKind::Away | ChangeKind::Picked | ChangeKind::FullRunPassed | ChangeKind::FullRunFailed | ChangeKind::FullRunSlept | ChangeKind::Installed => true,
    }
}

/// Where Desk `desk`'s lead stands for the feed.
enum Lead {
    /// Free: at its prompt (its "your turn" card doesn't count), nothing asked of you, no usage limit.
    Free(String),
    /// Parked (its session gone): resumed only for a row that wakes at once.
    Parked(String),
    /// Mid-turn, asking you something, limited, being started, or stopped by you (it isn't woken: rows wait until
    /// it's live again): rows wait for its next turn's end or the tick.
    Busy,
}

fn lead_of(st: &Store, desk: &str) -> Option<Lead> {
    let sid = st.desk.lead_sid(desk)?.to_string();
    if st.desk.run.starting.contains_key(desk) {
        return Some(Lead::Busy);
    }
    let Some(s) = st.sessions.get(&sid) else { return Some(Lead::Parked(sid)) };
    // On a machine that hasn't answered since Cue started (#2122): its rows wait for it.
    if crate::hub::not_picked_up(st, &sid) {
        return Some(Lead::Busy);
    }
    // Cards that hold nothing of its (an ASK line, Cue's Yes / No, Cue's Trust card) leave it at its prompt, and Cue's
    // words never close them (#2181): rows go to it meanwhile. One that holds its turn (typing would answer it) keeps
    // them back.
    let open = || st.items.iter().filter(|c| c.status == "pending" && c.kind != "waiting" && c.origin.session_id == sid);
    let at_its_ask = s.state == "deciding" && open().next().is_some() && open().all(crate::hub::holds_nothing);
    let asking = (s.state == "deciding" && !at_its_ask) || open().any(|c| !crate::hub::holds_nothing(c));
    let free = (at_its_ask || matches!(s.state.as_str(), "" | "idle" | "waiting")) && s.held.is_none() && s.queued.is_none();
    Some(if s.state == "limited" || asking || !free { Lead::Busy } else { Lead::Free(sid) })
}

/// Item `it` is new, held by nobody, and waits only because its Desk's lead asks you something that holds its turn
/// (a question card: typing into it would answer it) (#2181): it reaches the lead once you answer.
pub(crate) fn waits_on_leads_question(st: &Store, it: &DeskItem) -> bool {
    if it.state != "new" || it.holder.is_some() || it.next_for.is_some() {
        return false;
    }
    let Some(sid) = st.desk.lead_sid(&it.project) else { return false };
    st.sessions.get(sid).is_some_and(|s| s.state == "deciding")
        && st.items.iter().any(|c| c.status == "pending" && !crate::hub::holds_nothing(c) && !matches!(c.kind.as_str(), "waiting" | "permission") && c.origin.session_id == sid)
}

/// The words after rows sent to a lead whose own question to you is still open on its card (#2181): it carries on,
/// and asks nothing again. Empty when none is open.
fn open_question_words(st: &Store, lead: &str) -> String {
    let open: Vec<String> = st
        .items
        .iter()
        .filter(|c| c.desk && c.status == "pending" && c.origin.session_id == lead && crate::desk::hub::core::chat_answers::answered_by_chat(&c.tool_input))
        .filter_map(|c| c.tool_input.pointer("/questions/0/question").and_then(Value::as_str).map(|q| format!("\"{}\"", q.trim())))
        .collect();
    if open.is_empty() {
        return String::new();
    }
    format!("Your question to the owner ({}) is still open on its card, waiting on their answer: carry on with these meanwhile, and don't ask it again.", open.join(", "))
}

/// After a restart, each Desk's feed as it was saved (#2185). Rows the lead took are in its conversation, which goes
/// on under cue-host (or resumes), so they aren't sent again: sending starts past "sent", and its next turn to end
/// hears them. Rows kept in Cue for its turn end are still kept (a session's kept message is saved with it), and go
/// from "heard" again if that message is dropped (`kept_check`). Rows it was handed but never took (its agent may have
/// ended with Cue) go again from "heard", under the same numbers.
pub(crate) fn restored(st: &mut Store) {
    let sessions = &st.sessions;
    for f in st.desk.feed.values_mut() {
        let kept = sessions.held(&f.sent.lead).is_some_and(|h| h.text.contains(feed::NUMBERS));
        if f.sent.n <= f.heard.n || f.sent.lead.is_empty() || !(kept || took(sessions, &f.sent.lead, f.heard.n)) {
            f.sent = f.heard.clone();
            continue;
        }
        (f.sent_turn, f.sent_kept) = (sessions.turn_ends(&f.sent.lead), kept);
    }
}

/// Whether `lead` took the feed's last message to it: the last one in its chat numbers rows past "heard" (`heard`;
/// messages go one at a time, in order), and isn't still on its way.
fn took(sessions: &crate::sessions::Sessions, lead: &str, heard: u64) -> bool {
    let Some(s) = sessions.get(lead) else { return false };
    let Some(e) = s.thread.iter().rev().find(|e| e.text.contains(feed::NUMBERS)) else { return false };
    let numbers = e.text.rsplit(feed::NUMBERS).next().unwrap_or("").split(')').next().unwrap_or("");
    let past = numbers.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u64>().ok()).any(|n| n > heard);
    !e.pending && !e.unsent && past
}

/// Desk `desk`'s sent rows were kept for its lead's turn end, and that kept message is gone without going (taken back,
/// its session ended or resumed afresh): sent again from "heard". A kept message that goes leaves in the same write
/// as `kept_went`, so one gone here never went.
fn kept_check(st: &mut Store, desk: &str) {
    let Some(f) = st.desk.feed.get(desk).filter(|f| f.sent_kept) else { return };
    let still = st.sessions.held(&f.sent.lead).is_some_and(|h| h.text.contains(feed::NUMBERS));
    if !still {
        if let Some(f) = st.desk.feed.get_mut(desk) {
            f.kept_dropped();
        }
    }
}

/// The message kept for session `sid` (`text`) went to it, in this write: on each Desk it leads where rows sent were
/// kept in it, the turn it starts is the one that hears them.
pub(crate) fn kept_went(st: &mut Store, sid: &str, text: &str) {
    if !text.contains(feed::NUMBERS) {
        return;
    }
    let turn = st.sessions.turn_ends(sid);
    for f in st.desk.feed.values_mut().filter(|f| f.sent.lead == sid && f.sent.n > f.heard.n) {
        f.kept_went(turn);
    }
}

/// What the sender hands over once the store is let go.
struct Go {
    lead: String,
    parked: bool,
    /// A new lead (the feed went to another before): the Desk's summary first.
    summary: bool,
    text: String,
    told: Vec<DeskItem>,
    marks: (Mark, Mark),
}

impl Hub {
    /// Each Desk with rows past its marks: its lead sent them, as it's free to hear them.
    pub(crate) fn desk_feed_send(self: &Arc<Self>) {
        let desks: Vec<String> = self.read(|st| st.desk.feed.iter().filter(|(_, f)| !f.rows.is_empty()).map(|(d, _)| d.clone()).collect());
        for desk in desks {
            self.desk_feed_send_to(&desk);
        }
    }

    /// Rows numbered but not saved yet (none, once every change goes through `desk_done`): saved now, in order.
    pub(crate) fn desk_feed_flush(&self) {
        self.desk_saving(|| {
            let rows = self.write(unsaved);
            if let Err(e) = crate::db::desk_save(&[], &[], &rows) {
                eprintln!("cue: desk: couldn't save {} change(s): {e}", rows.len());
            }
        });
    }

    /// Desk `desk`'s rows its lead is free to hear, sent. One send at a time per Desk (`Feed::sending`): one that
    /// finds another under way leaves its rows to it, and it looks again once done.
    fn desk_feed_send_to(self: &Arc<Self>, desk: &str) {
        self.desk_feed_flush();
        let now = now_ms();
        let (go, quiet) = self.write(|st| feed_go(st, desk, now));
        if !quiet.is_empty() {
            self.desk_saving(|| quiet.iter().for_each(crate::db::desk_put_decision));
            self.redraw();
        }
        let Some(go) = go else { return };
        // Only the marks moved (nothing left that applies).
        if go.text.is_empty() {
            return self.desk_feed_save(desk, &go.told, &go.marks);
        }
        let sent = self.desk_feed_tell(desk, &go);
        let (marks, again) = self.write(|st| sent_marks(st, desk, &go.lead, &sent));
        if let Err(e) = &sent {
            eprintln!("cue: desk: {desk}'s lead wasn't sent its Desk changes: {e}");
        }
        // Saved once they went (#2185): a restart from then on doesn't send them again (`restored`), and one before
        // it sends them from "heard".
        let now = self.read(|st| st.desk.feed.get(desk).map(|f| (f.sent.clone(), f.heard.clone())));
        self.desk_feed_save(desk, &go.told, &marks.or(now).unwrap_or(go.marks));
        if again {
            self.later(0, |h| h.desk_feed_send());
        }
    }

    /// The message of `go` to Desk `desk`'s lead: what sending it said.
    fn desk_feed_tell(self: &Arc<Self>, desk: &str, go: &Go) -> Result<String, String> {
        if go.parked {
            // Resumed with the Desk's summary, then its rows.
            return super::send::desk_send_cue(self, desk, &go.text, crate::sessions::Kind::Desk);
        }
        // A lead that took over from one the feed went to hears the Desk's summary first, then the rows that still
        // apply. A Desk's first lead was given the summary as it started.
        let text = if go.summary {
            let (summary, failed) = self.desk_block(desk, &go.lead, &go.text, false, false);
            self.desk_told(&failed);
            super::send::desk_message(&summary, &go.text)
        } else {
            go.text.clone()
        };
        self.tell(&go.lead, &text, crate::sessions::Kind::Desk)
    }

    fn desk_feed_save(&self, desk: &str, items: &[DeskItem], (sent, heard): &(Mark, Mark)) {
        self.desk_saving(|| {
            if let Err(e) = crate::db::desk_save(items, &[], &[]) {
                eprintln!("cue: desk: couldn't save the items {desk}'s lead was told of: {e}");
            }
            if let Err(e) = crate::db::desk_feed_marks(desk, sent, heard) {
                eprintln!("cue: desk: couldn't save {desk}'s feed marks: {e}");
            }
        });
    }

    /// Session `sid`'s turn ended cleanly: on each Desk it leads, what was sent to it before that turn is heard, and
    /// rows that came meanwhile go now that it's free.
    pub(crate) fn desk_feed_turn_ended(&self, sid: &str) {
        let (heard, any): (Vec<(String, Mark, Mark)>, bool) = self.write(|st| {
            let desks: Vec<String> = st.desk.lead.iter().filter(|(_, l)| l.sid == sid).map(|(d, _)| d.clone()).collect();
            let mut heard = Vec::new();
            let mut any = false;
            let turn = st.sessions.turn_ends(sid);
            for d in desks {
                kept_check(st, &d);
                let Some(f) = st.desk.feed.get_mut(&d) else { continue };
                if f.heard_by(sid, turn) {
                    heard.push((d, f.sent.clone(), f.heard.clone()));
                }
                any |= !f.rows.is_empty();
            }
            (heard, any)
        });
        for (d, sent, heard) in heard {
            self.desk_feed_save(&d, &[], &(sent, heard));
        }
        if any {
            self.later(0, |h| h.desk_feed_send());
        }
    }

    /// How far item `id` has finished (`finished`), raised outside a change: saved with the item.
    pub(crate) fn desk_finished(&self, id: &str, how: &str) {
        let now = now_ms();
        if self.write(|st| finished(st, id, how, now)) {
            self.desk_done(crate::desk::hub::core::desk::Effects { items: vec![id.to_string()], ..Default::default() });
        }
        if how == "landed" {
            // Cue's own main line moved: its full run is due (desk/hub/landing/full_run.rs).
            self.later(0, |h| h.full_run_now());
        }
    }

    /// Session `sid` finished compacting. A Desk's lead at its prompt with no message on its way (Cue compacted it
    /// between turns, #1362) is sent the Desk's whole summary now, at this quiet moment, rather than with your next
    /// message, which would then carry the big block. A lead mid-turn, or with a message waiting, gets it with that.
    pub(crate) fn desk_lead_compacted(self: &Arc<Self>, sid: &str) {
        let desk = self.read(|st| {
            let s = st.sessions.get(sid)?;
            let quiet = matches!(s.state.as_str(), "" | "idle" | "waiting") && s.compacting_ms == 0 && s.held.is_none() && s.queued.is_none()
                && !st.sessions.has_unread(sid);
            quiet.then(|| st.desk.lead_of(sid)).flatten()
        });
        let Some(desk) = desk else { return };
        if let Err(e) = super::send::desk_send_cue(self, &desk, LEAD_COMPACTED, crate::sessions::Kind::Desk) {
            eprintln!("cue: desk: {desk}'s lead wasn't sent its Desk after compacting: {e}");
        }
    }

    /// Away turned on or off (`off`) on Desk `desk` (`words`, what its lead is to know): a row of the Desk's own, in
    /// order with the rest, while it has a lead. Off is keyed so it never wakes the lead by itself (#1400).
    pub(crate) fn desk_feed_away(&self, desk: &str, words: &str, off: bool) {
        let key = if off { format!("{}{}", feed::AWAY_OFF, now_ms()) } else { now_ms().to_string() };
        self.desk_feed_line(desk, ChangeKind::Away, words, &key);
    }

    /// A row of Desk `desk`'s own (about no item), in order with the rest, while it has a lead; `key`: what makes a
    /// repeat of it the same row.
    pub(crate) fn desk_feed_line(&self, desk: &str, kind: ChangeKind, words: &str, key: &str) {
        let now = now_ms();
        let added = self.write(|st| st.desk.lead_sid(desk).is_some() && feed::add(&mut st.desk.feed, desk, "", kind, words.to_string(), key, now).is_some());
        if added {
            self.desk_feed_flush();
            self.later(0, |h| h.desk_feed_send());
        }
    }

    /// The finishing tick's look for what time raises (`watch`): its rows saved with their items.
    pub(crate) fn desk_feed_watch(&self) {
        let now = now_ms();
        let items = self.write(|st| watch(st, now));
        if !items.is_empty() {
            self.desk_done(crate::desk::hub::core::desk::Effects { items, ..Default::default() });
        }
        // Machines taking no work asked again a minute on, so they come back by themselves (#1398).
        self.desk_health_tick();
        // Build files kept from filling the disk (#1426): looked at, and trimmed when nothing builds.
        self.desk_disk_tick();
    }

    /// The finishing tick's backstop: rows past "sent" anywhere, so a missed wake-up costs at most a tick.
    pub(crate) fn desk_feed_tick(&self) {
        let due = self.read(|st| st.desk.feed.iter().any(|(d, f)| st.desk.lead_sid(d).is_some_and(|l| f.rows.iter().any(|r| r.n > f.from_for(l)))));
        if due {
            self.later(0, |h| h.desk_feed_send());
        }
    }
}

/// Under the store's lock: Desk `desk`'s rows its lead is to be sent now, its marks moved to them and the stops in
/// them marked told (no text: only the marks moved, past rows that no longer apply); None when nothing goes (no rows, the lead not free, nothing that wakes it yet).
fn feed_go(st: &mut Store, desk: &str, now: u64) -> (Option<Go>, Vec<DeskDecision>) {
    let quiet = sort_quiet(st, desk, now);
    (go_now(st, desk, now), quiet)
}

/// Under the store's lock, whatever the lead is doing: Desk `desk`'s rows not sorted yet sorted (`Feed::sort`, #1866),
/// each quiet one put in Activity as Cue's (the lead never hears it in a message of the feed; its next Desk block
/// carries it). Those moves, to be saved.
fn sort_quiet(st: &mut Store, desk: &str, now: u64) -> Vec<DeskDecision> {
    let Some(lead) = st.desk.lead_sid(desk).map(str::to_string) else { return Vec::new() };
    let away = crate::desk::hub::away::away::away_in_force(st, desk);
    let Some(f) = st.desk.feed.get(desk) else { return Vec::new() };
    let from = f.from_for(&lead).max(f.sorted);
    let pending: Vec<Change> = f.rows.iter().filter(|r| r.n > from).cloned().collect();
    let Some(last) = pending.last().map(|r| r.n) else { return Vec::new() };
    let live: Vec<&Change> = feed::still_apply(&pending, |r| applies(st, r));
    let quiet: Vec<(Option<String>, String)> = match st.desk.feed.get_mut(desk) {
        Some(f) => f.sort(&live, last, away).into_iter().map(|r| (Some(r.item.clone()).filter(|i| !i.is_empty()), crate::owner::in_prompt(r.words.lines().next().unwrap_or("").trim()))).collect(),
        None => return Vec::new(),
    };
    quiet
        .into_iter()
        .map(|(item_id, text)| {
            let id = st.desk.decision_id(now);
            let d = DeskDecision { id, project: desk.to_string(), item_id, by: "Cue".into(), text, at: now / 1000, undo: "none".into(), act: "cue".into(), ..Default::default() };
            st.desk.decisions.push(d.clone());
            d
        })
        .collect()
}

/// `feed_go`'s send: the rows the lead is to hear now, the quiet ones left out.
fn go_now(st: &mut Store, desk: &str, now: u64) -> Option<Go> {
    let (lead, parked) = match lead_of(st, desk)? {
        Lead::Free(sid) => (sid, false),
        Lead::Parked(sid) => (sid, true),
        Lead::Busy => return None,
    };
    kept_check(st, desk);
    let f = st.desk.feed.get(desk).filter(|f| !f.sending)?;
    let from = f.from_for(&lead);
    let pending: Vec<Change> = f.rows.iter().filter(|r| r.n > from).cloned().collect();
    let last = pending.last()?.n;
    let live: Vec<&Change> = feed::still_apply(&pending, |r| applies(st, r)).into_iter().filter(|r| !f.quiet.contains(&r.n)).collect();
    // Nothing left that applies: the marks move past them, with nothing to send or hear.
    if live.is_empty() {
        let f = st.desk.feed.get_mut(desk)?;
        let nothing_out = f.sent.n <= f.heard.n || f.sent.lead != lead;
        f.sent = Mark { n: last, lead: lead.clone() };
        if nothing_out {
            f.heard = f.sent.clone();
            f.drop_heard();
        }
        return Some(Go { lead, parked, summary: false, text: String::new(), told: Vec::new(), marks: (f.sent.clone(), f.heard.clone()) });
    }
    let away = crate::desk::hub::away::away::away_in_force(st, desk);
    if !feed::wakes(&live, now, away) || (parked && !live.iter().any(|r| r.wake_in(away) == Wake::AtOnce)) {
        return None;
    }
    // What to do with the new items among them is said once, after them all.
    let news: Vec<&DeskItem> = live.iter().filter(|r| r.kind == ChangeKind::NewItem).filter_map(|r| st.desk.item(&r.item)).collect();
    // A new lead hears the Desk's summary first; a parked one is resumed with it.
    let summary = st.desk.feed.get(desk).is_some_and(|f| [&f.sent.lead, &f.heard.lead].iter().any(|l| !l.is_empty()) && f.sent.lead != lead && f.heard.lead != lead);
    let mut tail = if news.is_empty() { String::new() } else { crate::desk::new_items_tail(&news) };
    // New items to route, without the summary (#995): the Desk's routes with them, each idle one's size, cache and
    // last finished items, so the lead routes by what each session knows, not only by the long message's list.
    if !news.is_empty() && !summary && !parked {
        let mut routes = String::new();
        crate::desk::hub::lead::run::summary_routes(st, desk, &lead, &mut routes, now);
        tail.push('\n');
        tail.push_str(routes.trim_end());
    }
    let open = open_question_words(st, &lead);
    if !open.is_empty() {
        tail = if tail.is_empty() { open } else { format!("{tail}\n\n{open}") };
    }
    let text = feed::message(&live, &tail);
    let stops: Vec<(String, u64)> = live.iter().filter(|r| r.kind == ChangeKind::Stopped).filter_map(|r| Some((r.item.clone(), r.key.parse().ok()?))).collect();
    let mut told = Vec::new();
    for (id, updated) in stops {
        if let Some(it) = st.desk.item_mut(&id) {
            it.told = Some(updated);
            told.push(it.clone());
        }
    }
    let f = st.desk.feed.get_mut(desk)?;
    f.sent = Mark { n: last, lead: lead.clone() };
    (f.sent_turn, f.sent_kept, f.sending) = (st.sessions.turn_ends(&lead), false, true);
    Some(Go { lead, parked, summary, text, told, marks: (f.sent.clone(), f.heard.clone()) })
}

/// Under the store's lock, once Desk `desk`'s send to `lead` said `sent`: its send is over, and its marks follow what
/// happened (kept in Cue for the lead's turn end while still kept, or not sent: tried again from "heard"). The marks
/// to save, if they moved, and whether rows came meanwhile (they go now, once this one went).
fn sent_marks(st: &mut Store, desk: &str, lead: &str, sent: &Result<String, String>) -> (Option<(Mark, Mark)>, bool) {
    let held = st.sessions.held(lead).is_some_and(|h| h.text.contains(feed::NUMBERS));
    let Some(f) = st.desk.feed.get_mut(desk) else { return (None, false) };
    f.sending = false;
    let again = f.rows.iter().any(|r| r.n > f.sent.n);
    if f.sent.lead != lead {
        return (None, again);
    }
    match sent {
        // Kept, and not gone already (it left in the same write as `kept_went`).
        Ok(said) => {
            f.sent_kept = crate::hub::team::kept(said) && held;
            (None, again)
        }
        // Not tried again at once (the tick, the lead's next turn end): it may fail the same way.
        Err(_) => {
            f.sent = f.heard.clone();
            (Some((f.sent.clone(), f.heard.clone())), false)
        }
    }
}
