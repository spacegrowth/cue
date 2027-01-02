//! How a Desk item is shown (desk/hub/core/desk.rs): its holder as it is now, its files and sources, when its
//! holder held it, a page of done items, and `state.desk`.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskDecision, DeskItem, Holder};
use crate::sessions::Session;
use crate::desk::hub::core::desk::{ask_of, ask_view, at_work, crew_parts, secs, shown_name};

/// `it` as `shown`, with its pieces when it's a feature (#282).
pub(crate) fn with_pieces(st: &Store, it: &DeskItem) -> DeskItem {
    let mut out = shown(st, it);
    out.pieces = crate::desk::hub::turn::features::pieces_shown(st, it, |p| shown(st, p));
    out
}

/// `it` as the window shows it: its holder as it is now (name, lead or not), waiting on you when its holder is,
/// with its holder's latest and files.
pub(crate) fn shown(st: &Store, it: &DeskItem) -> DeskItem {
    let mut out = shown_now(st, it);
    // Your Dismiss on it (#2072) only while it shows the same thing.
    crate::desk::hub::core::dismiss::keep_current(st, it, &mut out);
    out
}

fn shown_now(st: &Store, it: &DeskItem) -> DeskItem {
    let mut out = it.clone();
    out.stints = stints(st, it);
    // The way it landed by (desk/ways.rs), once it's landing or on main: "Landed · Quick, not checked".
    out.landed_way = it.finish.as_ref().filter(|_| matches!(it.state.as_str(), "finishing" | "to_check" | "done")).map(|f| f.way.clone()).unwrap_or_default();
    // Waiting for a free copy (#401): which items are using them.
    if it.tree_wait && it.state == "queued" {
        out.copy_users = st.desk.items.iter().filter(|i| i.tree.as_ref().is_some_and(|t| t.repo == it.tree_wait_repo)).map(|i| i.id.clone()).collect();
        out.copy_users.sort_by_key(|x| (x.parse::<u64>().unwrap_or(u64::MAX), x.clone()));
    }
    // Waiting for room (#776): where it may start, in words; the machine is picked as it starts.
    out.machine_wait = if it.room_wait && it.holder.is_none() && it.state == "queued" { crate::desk::hub::landing::remote_item::room_words(st, it) } else { String::new() };
    // Every one of those places takes no work now (#1398): why, in place of "waits for room".
    out.machine_off = if out.machine_wait.is_empty() { String::new() } else { crate::desk::hub::landing::remote_item::off_words(st, it) };
    out.giving_out = giving_out(st, it);
    // Waiting for your answer to its lead's question (#2181): the one thing it waits for, said.
    out.lead_asks = crate::desk::hub::lead::feed::waits_on_leads_question(st, it);
    // Waiting for a free slot (#798): the row says so first, not when a fresh session takes it.
    out.slot_wait = crate::desk::hub::turn::slots::waits(st, it);
    // Start now would go past the limit on items at once (#712): the window warns first.
    out.start_full = crate::desk::hub::landing::remote_item::start_full(st, it);
    // Next for a busy session (#576): its name as shown now, and when it goes to a fresh session.
    if let Some(n) = out.next_for.as_mut() {
        if let Some(s) = st.sessions.get(&n.sid).filter(|_| n.lead_sid.is_empty()) {
            n.name = shown_name(s);
        }
        out.fresh_at = crate::desk::hub::turn::queue::fresh_at(it).filter(|_| !out.slot_wait);
    }
    // The machine its holder is on (#500), and how long one with its work has been quiet.
    crate::desk::hub::landing::remote_item::shown_machine(st, &mut out);
    // Paused before it started (#1727): off the queue, held, and shown paused.
    if it.state == "held" && it.held.is_none() && it.paused.is_some() {
        out.state = "paused".into();
    }
    let Some(h) = it.holder.as_ref() else { return out };
    let mut h = h.clone();
    holder_view(st, it, &mut h, &mut out);
    at_work_view(st, it, &h, &mut out);
    asks_view(st, it, &h, &mut out);
    stops_view(st, it, &h, &mut out);
    out.holder = Some(h);
    out
}

/// Whether `it`'s lead is giving it out now (#948): it's new and nobody has it, the feed row saying so went to the
/// lead and isn't heard yet (its turn with it hasn't ended), and the lead is mid-turn. Its row says "Cue is giving it
/// out" with the turning mark till the lead routes it, or its turn ends without doing so.
fn giving_out(st: &Store, it: &DeskItem) -> bool {
    if it.state != "new" || it.holder.is_some() || it.next_for.is_some() {
        return false;
    }
    let Some(lead) = st.desk.lead_sid(&it.project) else { return false };
    if st.sessions.get(lead).is_none_or(|s| s.state != "working") {
        return false;
    }
    let Some(f) = st.desk.feed.get(&it.project) else { return false };
    f.sent.lead == lead
        && f.sent.n > f.heard.n
        && f.rows.iter().any(|r| r.item == it.id && r.kind == crate::desk::feed::ChangeKind::NewItem && r.n > f.heard.n && r.n <= f.sent.n)
}

/// The first line of a session's last words.
/// At work on a turn: only this turn's words (#484: what it said last round isn't what it's doing now).
fn last_words(s: &Session) -> String {
    let from = if s.state == "working" { s.since_ms } else { 0 };
    crate::desk::hub::stall::stall::last_said(s).filter(|e| e.at_ms >= from).and_then(|e| e.text.lines().map(str::trim).find(|l| !l.is_empty())).unwrap_or("").chars().take(160).collect()
}

/// Its holder as shown: a teammate's or a session's name, and what it's at on this item (its latest, its files).
fn holder_view(st: &Store, it: &DeskItem, h: &mut Holder, out: &mut DeskItem) {
    if let Some((lead, agent)) = crew_parts(h) {
        out.now_on = it.state == "working";
        if let Some(t) = st.sessions.get(lead).and_then(|s| s.team.iter().find(|t| t.agent_id == agent || t.call == agent)) {
            h.name = t.name.clone();
            out.latest = t.step.clone();
            out.files = inside(t.files.iter());
        }
    } else if let Some(s) = st.sessions.get(&h.sid) {
        h.name = shown_name(s);
        h.kind = if s.team.is_empty() { "session".into() } else { "lead".into() };
        // Its words and its work are the item's only while it's on this one (#176): it can hold several.
        out.now_on = it.state == "working" && crate::desk::hub::stall::stall::now_on(st, &h.sid).as_deref() == Some(it.id.as_str());
        out.latest = if !out.now_on { String::new() } else if s.doing.is_empty() { last_words(s) } else { s.doing.clone() };
        out.now_words = if out.now_on && s.state == "working" { s.gist.clone() } else { String::new() };
        // Given to a teammate of its (ROUTE: … -> me | crew: <name>): that teammate's own latest and files, once it's
        // there (none till then: no guess by time).
        if it.crew.is_empty() {
            out.files = session_files(st, s, it);
        } else if let Some(t) = crew_named(s, &it.crew) {
            out.crew = t.name.clone();
            if !t.step.is_empty() {
                out.latest = t.step.clone();
            }
            out.files = inside(t.files.iter());
        } else {
            out.files = Vec::new();
        }
    }
}

/// The item at work, by what its holder is doing on it: an ask, a stop, or its crew at work.
fn at_work_view(st: &Store, it: &DeskItem, h: &Holder, out: &mut DeskItem) {
    // Only the item at work: a queued one's holder asks about the item before it. Waiting on you while its holder
    // asks, or while its holder's turn ended on it (with no DONE, or it would be to check): its last line then.
    // Waiting on you only with one plain thing to do (#182): its ask (Answer, Pick, Allow), or the question its turn
    // ended on (Answer). A stop with nothing to ask you goes to the Desk lead to settle: shown as stopped, not red,
    // until the lead asks you about it (ASK: #id …) or its time is up (desk/hub/stall/stall.rs).
    if it.state == "working" && out.now_on {
        if let Some(a) = ask_of(st, h) {
            out.state = "needs_you".into();
            out.ask = Some(ask_view(a));
        } else if let Some(s) = crate::desk::hub::stall::stall::stalled(st, it, h) {
            match crate::desk::hub::stall::stall::stop_shown(st, it, s, now_ms()) {
                // Paused (#2175: answered while its Desk is paused, the answer waits for Resume): not asking you.
                crate::desk::hub::stall::stall::Stop::Asks(_) if it.paused.is_some() => {}
                crate::desk::hub::stall::stall::Stop::Asks(q) => {
                    out.state = "needs_you".into();
                    out.latest = q;
                }
                crate::desk::hub::stall::stall::Stop::Waits(w) => {
                    out.waiting = w.clone();
                    out.latest = w;
                }
                crate::desk::hub::stall::stall::Stop::Lead => {
                    out.stopped = true;
                    out.latest = match it.loose.is_empty() {
                        true => crate::desk::hub::stall::stall::last_line(s),
                        false => crate::desk::hub::stall::stall::not_committed(&it.loose),
                    };
                }
            }
        } else if let Some(crew) = crew_parts(h).is_none().then(|| crate::desk::hub::stall::stall::runs_on(st, &h.sid)).flatten() {
            // Idle only because its own teammates, or its tests or build, are at work (#511, #556): at work on it, and
            // it says so.
            out.latest = crew;
        }
    }
}

/// Holder `h` (a session of its own) is at work on a turn it began after `at` (ms): past what it asked then (#559).
pub(crate) fn carried_on(st: &Store, h: &Holder, at: u64) -> bool {
    crew_parts(h).is_none() && st.sessions.get(&h.sid).is_some_and(|s| matches!(s.state.as_str(), "working" | "agent") && s.since_ms > at)
}

/// Asks that make it wait on you: its holder's question (#475), a queued item's ask, the lead's ASK.
fn asks_view(st: &Store, it: &DeskItem, h: &Holder, out: &mut DeskItem) {
    // Its holder asked you something (#475): waiting on you with that while it's live (#559). Not once its holder
    // is at work on a newer turn: it carried on past it, and that turn's end asks again if it still needs you.
    let live = it.asks.as_ref().filter(|(_, at)| it.state == "working" && !carried_on(st, h, *at));
    if let Some((q, _)) = live.filter(|_| it.paused.is_none() && out.ask.is_none()) {
        out.state = "needs_you".into();
        (out.latest, out.stopped, out.act) = (q.clone(), false, None);
        out.waiting.clear();
    }
    if live.is_none() {
        out.asks = None;
    }
    // Queued, but its holder is on it anyway (#342): its ask, or the question its turn ended on, waits on you here
    // too, not only in its own chat. A stop with no question stays the lead's (it's queued, not stalled). Not once you
    // sent it back and it waits for a free working folder (#419): your Send back is the answer, it goes with it.
    let back_waits = it.tree_wait && !it.back_waiting.is_empty();
    if it.state == "queued" && !back_waits && crew_parts(h).is_none() && crate::desk::hub::stall::stall::on_queued(st, &h.sid, &it.id) {
        if let Some(a) = ask_of(st, h) {
            out.state = "needs_you".into();
            out.ask = Some(ask_view(a));
        } else if let Some(q) = crate::desk::hub::stall::stall::stalled(st, it, h).and_then(crate::desk::hub::stall::stall::last_said).and_then(|e| crate::desk::hub::stall::stall::question_in(&e.text)) {
            out.state = "needs_you".into();
            out.latest = q;
        }
    }
    // The lead's ASK about this item: it waits on you with it.
    if matches!(it.state.as_str(), "new" | "queued" | "working" | "finishing") && out.ask.is_none() {
        if let Some(a) = st.items.iter().find(|i| i.desk && i.status == "pending" && i.tool_input["desk_item"].as_str() == Some(it.id.as_str())) {
            out.state = "needs_you".into();
            out.stopped = false;
            out.ask = Some(ask_view(a));
        }
    }
}

/// Finishing and stopped, paused by the lead, or to resume; and what its holder did last while at work.
fn stops_view(st: &Store, it: &DeskItem, h: &Holder, out: &mut DeskItem) {
    // Finishing and stopped (a word, a conflict, a long wait, a failed install): stopped while its Desk lead has it
    // (#483), else it needs you; the lead's ASK about it waits on you whatever.
    if let Some(f) = it.finish.as_ref().filter(|f| it.state == "finishing" && !f.question.is_empty()) {
        out.latest = f.question.clone();
        // Tried once more by itself in a moment (#1731, retry.rs): still finishing, nobody's to settle yet.
        if f.wait == crate::desk::hub::landing::retry::RETRYING {
            out.latest = format!("{} Trying once more.", f.question.trim_end_matches('.'));
        } else if f.lead && crate::desk::hub::stall::stall::lead_live(st, &it.project) && out.ask.is_none() {
            out.stopped = true;
        } else if out.ask.is_none() {
            out.state = "needs_you".into();
        }
    }
    // Paused by the lead (#365): it keeps its place, its holder stopped (or stopping) at a clean point; not stopped,
    // waiting or to resume, and nothing for you unless something asks you (its holder's ask, the lead's ASK).
    if it.state == "working" && it.paused.is_some() && out.ask.is_none() {
        out.state = "paused".into();
        out.stopped = false;
        out.waiting.clear();
    }
    // Its machine hasn't answered since Cue restarted (#2122): at work as far as anyone knows. An item with work there
    // says so by its machine (`quiet_since`), any other here.
    let unheard = st.sessions.get(h.to()).filter(|s| crate::hub::not_heard_since_restart(st, s));
    if let Some(s) = unheard.filter(|_| out.remote.is_none() && out.state == "working") {
        out.waiting = format!("{} isn't answering; Cue picks it up again once it does", crate::machines::display_name(&s.origin.machine));
        out.latest = out.waiting.clone();
    }
    if out.state == "working" && !out.stopped && out.waiting.is_empty() && held_for_connection(st, h, out) {
        out.waiting = OFFLINE_WAIT.into();
        out.latest = out.waiting.clone();
    }
    if out.state == "working" && !out.stopped && out.waiting.is_empty() && unheard.is_none() {
        // Work handed to a live session is under way while it takes the message, or while its crew finishes.
        let active = if crew_parts(h).is_some() {
            at_work(st, h)
        } else {
            // Or a note of yours waits for it, kept in Cue or queued in its box (#419): it goes in next.
            crate::desk::hub::stall::stall::still_at_it(st, &h.sid) || (out.now_on && st.sessions.get(&h.sid).is_some_and(|s| {
                s.state != "stopped" && (s.held.is_some() || !s.running.is_empty() || s.queued.is_some() || s.thread.last().is_some_and(|e| e.role == "you" && e.pending))
            }))
        };
        if !active && !wrote_just_now(st, h) && crate::desk::hub::landing::trees::in_line(it) {
            // Started early and in line for a free copy (#633): it waits for that, nothing to resume.
            out.waiting = crate::desk::hub::landing::trees::copy_wait_line(st, it);
            out.latest = out.waiting.clone();
        } else if !active && !wrote_just_now(st, h) {
            out.state = "needs_resume".into();
            if !it.restart.is_empty() {
                out.latest = it.restart.clone();
            }
        }
    }
    // At work on it: what its holder did last, and when, so its row shows whether it's moving or stalled (#285).
    if out.state == "working" && out.now_on && !out.stopped && out.waiting.is_empty() && out.ask.is_none() {
        out.act = crate::desk::hub::stall::stall::act_of(st, h);
    }
}

/// What an item says while what its session goes on with is held for the connection (#2209).
const OFFLINE_WAIT: &str = "its session can't be reached just now; it goes on by itself once the connection is back";

/// Holder `h` sits at its prompt, and what it's to go on with (the Desk's carry-on, a note of yours) is held for the
/// connection to it (#2209): nothing of it is at work till that's back. An item whose machine is known not to answer
/// says that instead (`quiet_since`).
fn held_for_connection(st: &Store, h: &Holder, out: &DeskItem) -> bool {
    crew_parts(h).is_none()
        && !out.remote.as_ref().is_some_and(|r| r.quiet_since > 0)
        && !crate::desk::hub::stall::stall::still_at_it(st, &h.sid)
        && st.sessions.pending_at(&h.sid, "connection")
}

/// Holder `h`, a session on this Mac, wrote to its conversation within the last minute: at work, whatever its state
/// says (#291). As of the last second's look (`holder_logs`): the file isn't read here, under the store's lock.
fn wrote_just_now(st: &Store, h: &Holder) -> bool {
    st.holder_logs.get(&h.sid).is_some_and(|&at| crate::hub::activity::wrote_lately(at, now_ms()))
}

/// The conversations to look at for `wrote_just_now`: each open item's holder on this Mac (session, its log).
pub(crate) fn holder_logs(st: &Store) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for h in st.desk.items.iter().filter(|i| i.state != "done").filter_map(|i| i.holder.as_ref()) {
        let Some(s) = st.sessions.get(&h.sid).filter(|s| s.origin.machine.is_empty() && !s.origin.transcript_path.is_empty()) else { continue };
        if !out.iter().any(|(sid, _)| sid == &h.sid) {
            out.push((h.sid.clone(), s.origin.transcript_path.clone()));
        }
    }
    out
}

/// Lead `s`'s teammate named `name` (any case): the latest started, when it named more than one so.
fn crew_named<'a>(s: &'a Session, name: &str) -> Option<&'a crate::sessions::team::Teammate> {
    s.team.iter().filter(|t| t.name.eq_ignore_ascii_case(name.trim())).max_by_key(|t| t.started_ms)
}

/// Of `files`, those inside the folder they were changed in (kept relative to it; one outside is absolute), each once.
fn inside<'a>(files: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in files.filter(|f| !f.is_empty() && !f.starts_with('/') && !f.starts_with('~') && !std::path::Path::new(f.as_str()).components().any(|c| c == std::path::Component::ParentDir)) {
        if !out.contains(f) {
            out.push(f.clone());
        }
    }
    out
}

/// The files changed for `it` by its holder `s` (a plain session or a lead): its crew's own files, of members started
/// after the item went to it and before its next item did, that hold no item of their own. Its own turns' changes
/// aren't counted: git sees the whole folder, other sessions' edits too. None when another of its items was at work
/// then as well (whose files they are can't be told), or the item has no start for this holder.
fn session_files(st: &Store, s: &Session, it: &DeskItem) -> Vec<String> {
    inside(session_mates(st, s, it).into_iter().flat_map(|t| t.files.iter()))
}

/// The crew members of holder `s` whose files are `it`'s (`session_files`).
fn session_mates<'a>(st: &Store, s: &'a Session, it: &DeskItem) -> Vec<&'a crate::sessions::team::Teammate> {
    let sid = &s.origin.session_id;
    let Some((from, until)) = held_window(st, sid, it) else { return Vec::new() };
    let holds = |t: &crate::sessions::team::Teammate| st.desk.items.iter().any(|o| holds_as_crew(o, sid, t, o.id != it.id));
    s.team.iter().filter(|t| t.started_ms >= from && t.started_ms < until && !holds(t)).collect()
}

/// Teammate `t` of session `sid` holds item `o` as a crew member, or (`once`) did before it moved on (#302): still that
/// item's.
fn holds_as_crew(o: &DeskItem, sid: &str, t: &crate::sessions::team::Teammate, once: bool) -> bool {
    // One named for an item not done (an old item's name may be given again).
    let named = !o.crew.is_empty() && o.state != "done" && o.crew.eq_ignore_ascii_case(&t.name);
    let is_t = |a: &str| !a.is_empty() && (a == t.agent_id || a == t.call);
    once && o.held_before.iter().any(|(by, _, _)| is_t(by)) || o.holder.as_ref().is_some_and(|h| crew_parts(h).is_some_and(|(_, a)| is_t(a)) || (h.sid == sid && named))
}

/// Whose helper `agent` is, for item `it` (#2054).
pub(crate) enum HelperOf {
    /// One of its holders', now or before.
    Its,
    /// Another item's, though one of its holders started it.
    Another,
    /// Session `.0`'s, which never held it.
    Session(String),
    /// No session Cue has started it.
    Unknown,
}

/// The sessions that hold or held item `it`, a crew holder's lead among them.
pub(crate) fn holders_of(it: &DeskItem) -> Vec<String> {
    let now = it.holder.iter().flat_map(|h| [h.sid.clone(), h.lead_sid.clone()]);
    let stamped = it.held_from.iter().map(|(by, _)| by.clone()).chain(it.held_before.iter().map(|(by, _, _)| by.clone()));
    now.chain(stamped).filter(|s| !s.is_empty()).collect()
}

/// Whose helper `agent` (its agent id) is, by the teams of every session Cue has: live, parked or ended.
pub(crate) fn helper_of(st: &Store, it: &DeskItem, agent: &str) -> HelperOf {
    let all = st.sessions.iter().chain(st.parked.iter().map(|p| &p.session)).chain(st.ended.iter().map(|(_, s)| s));
    let found: Vec<(&str, &crate::sessions::team::Teammate)> = all.flat_map(|s| s.team.iter().map(move |t| (s.origin.session_id.as_str(), t))).filter(|(_, t)| t.agent_id == agent).collect();
    let others = || st.desk.items.iter().filter(|o| o.id != it.id);
    if found.iter().any(|(sid, t)| holds_as_crew(it, sid, t, true)) {
        return HelperOf::Its;
    }
    if found.iter().any(|(sid, t)| others().any(|o| holds_as_crew(o, sid, t, true))) {
        return HelperOf::Another;
    }
    let holders = holders_of(it);
    let Some((sid, t)) = found.iter().find(|(sid, _)| holders.iter().any(|h| h == sid)) else {
        return found.first().map_or(HelperOf::Unknown, |(sid, _)| HelperOf::Session(sid.to_string()));
    };
    // Started before its session first had this item, while on another one: that one's.
    let on = |o: &DeskItem| stints(st, o).into_iter().filter(|s| s.sid == *sid).collect::<Vec<_>>();
    let before = on(it).iter().map(|s| s.from).min().is_some_and(|first| t.started_ms < first);
    if before && others().any(|o| on(o).iter().any(|s| s.from <= t.started_ms && s.until.is_none_or(|u| t.started_ms < u))) {
        return HelperOf::Another;
    }
    HelperOf::Its
}

/// When `it` was session `sid`'s to work on (ms): from when it went to it until its next item did (u64::MAX while
/// none has), counting an item that went to it and has since moved on (#302). None when another of its items was at
/// work then as well (whose work is whose can't be told), or the item has no start for `sid`.
pub(crate) fn held_window(st: &Store, sid: &str, it: &DeskItem) -> Option<(u64, u64)> {
    let (_, from) = it.held_from.as_ref().filter(|(by, _)| by == sid)?;
    let mut until = u64::MAX;
    for o in st.desk.items.iter().filter(|o| o.id != it.id) {
        if let Some(at) = o.held_before.iter().filter(|(by, at, _)| by == sid && at > from).map(|(_, at, _)| *at).min() {
            until = until.min(at);
        }
        let Some((by, at)) = &o.held_from else { continue };
        if by != sid {
            continue;
        }
        if at > from {
            until = until.min(*at);
        } else if o.state == "working" && o.holder.as_ref().is_some_and(|h| h.sid == sid) {
            return None;
        }
    }
    Some((*from, until))
}

/// Item `it`'s stints, oldest first (#575): each session it went to at work, from then until that session's next item
/// went to it at work, the item went to another holder, or you said it looks right (whichever came first; open while
/// none has), and the item it moved on to. Its page draws that session's chat for those times only.
pub(crate) fn stints(st: &Store, it: &DeskItem) -> Vec<crate::desk::Stint> {
    let own = it.held_before.iter().map(|(by, from, until)| (by, *from, Some(*until))).chain(it.held_from.iter().map(|(by, from)| (by, *from, None)));
    let checked = (it.state == "done").then(|| it.done_at.map(|s| s * 1000)).flatten();
    own.map(|(sid, from, until)| {
        // The first item the same session went on to after this one, and when.
        let next = st.desk.items.iter().filter(|o| o.id != it.id).flat_map(|o| {
            o.held_before.iter().map(|(by, at, _)| (by, *at)).chain(o.held_from.iter().map(|(by, at)| (by, *at))).filter(|(by, at)| *by == sid && *at > from).map(move |(_, at)| (at, o.id.as_str()))
        }).min();
        let ends = [until, next.map(|(at, _)| at), checked.filter(|&c| c > from)];
        let end = ends.iter().flatten().min().copied();
        let next = next.filter(|(at, _)| Some(*at) == end).map_or(String::new(), |(_, id)| id.to_string());
        crate::desk::Stint { sid: sid.clone(), from, until: end, next, harness: stint_harness(st, it, sid) }
    }).collect()
}

/// What session `sid`, a holder of `it`, was (#1713), as the earlier leads' path tells a closed lead's (lead/run.rs):
/// open or parked, its own; gone, what was recorded as its stint started (`held_harness`). A stint from before that
/// was recorded: the agent the item was routed to (`agent:`), else its Desk lead's, as a new session for it would
/// have been (no_pi.rs `agent_of`); "" only with no lead to tell.
fn stint_harness(st: &Store, it: &DeskItem, sid: &str) -> String {
    let parked = st.parked.iter().find(|p| p.session.origin.session_id == sid).map(|p| &p.session);
    if let Some(s) = st.sessions.get(sid).or(parked) {
        return s.origin.harness.clone();
    }
    if let Some(h) = it.held_harness.get(sid) {
        return h.clone();
    }
    if !it.agent.is_empty() {
        return it.agent.clone();
    }
    st.desk.lead.get(&it.project).map(|l| st.sessions.origin(&l.sid).map(|o| o.harness).unwrap_or_else(|| l.harness.clone())).unwrap_or_default()
}

/// Where `it`'s files (as `shown` gives them) were changed: the machine, and each folder with its files in it (paths
/// relative to that folder), for Looks right's commit (desk/hub/landing/commit.rs).
pub(crate) fn item_sources(st: &Store, it: &DeskItem) -> (String, Vec<(String, Vec<String>)>) {
    let Some(h) = it.holder.as_ref() else { return (String::new(), Vec::new()) };
    let lead = crew_parts(h).map_or(h.sid.as_str(), |(l, _)| l);
    let Some(s) = st.sessions.get(lead) else { return (String::new(), Vec::new()) };
    let mates: Vec<&crate::sessions::team::Teammate> = if let Some((_, agent)) = crew_parts(h) {
        s.team.iter().filter(|t| t.agent_id == agent || t.call == agent).take(1).collect()
    } else if it.crew.is_empty() {
        session_mates(st, s, it)
    } else {
        crew_named(s, &it.crew).into_iter().collect()
    };
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for t in mates {
        let folder = t.folder(&s.origin.cwd).to_string();
        let files = inside(t.files.iter());
        match out.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, have)) => {
                for f in files {
                    if !have.contains(&f) {
                        have.push(f);
                    }
                }
            }
            None if !files.is_empty() => out.push((folder, files)),
            None => {}
        }
    }
    (s.origin.machine.clone(), out)
}

/// The copies of their own item `it`'s helpers work in, and the machine they're on: teammates its holder started for
/// it, never the one that holds the item, or that its holder gave it to (that copy is where the item's own work is).
pub(crate) fn helper_copies(st: &Store, it: &DeskItem) -> (String, Vec<String>) {
    let holder = it.holder.as_ref().filter(|h| crew_parts(h).is_none() && it.crew.is_empty());
    let Some(s) = holder.and_then(|h| st.sessions.get(&h.sid)) else { return Default::default() };
    let mut out: Vec<String> = Vec::new();
    for t in session_mates(st, s, it).into_iter().filter(|t| !t.worktree.is_empty()) {
        if !out.contains(&t.worktree) {
            out.push(t.worktree.clone());
        }
    }
    (s.origin.machine.clone(), out)
}

impl Hub {
    /// Item `id` as the window shows it, with when its holder last wrote looked at first (off the store's lock).
    pub(crate) fn item_shown(&self, id: &str) -> Option<DeskItem> {
        self.look_at_holder_logs(now_ms());
        self.read(|st| st.desk.item(id).map(|i| shown(st, i)))
    }

    /// How work lands on Desk `desk`, saved from the window's setting (desk/lands.rs), for the folder the Desk works in.
    /// Kept per Desk, the key its items land by (`it.project`), so a Desk on another repository never shares Cue's
    /// own (#460). Returns it as the Desk shows it.
    /// Desk `desk`'s default model for new sessions set (#620; "" or "default": Claude Code's pick). Returns it.
    pub(crate) fn desk_model_set(&self, desk: &str, model: &str) -> Result<String, String> {
        let m = crate::desk::model_pick::set_default(desk, model)?;
        self.changed();
        Ok(m)
    }

    /// What Desk `desk`'s landing runs, resolved (#1128, desk/lands_plan.rs): each step's command and where it comes
    /// from, the scripts it runs that its repository doesn't have, how it goes onto main and when it's sent. Read from
    /// the Desk's folder on this Mac only (a folder on another machine is never looked at here); never with a lock held.
    pub(crate) fn desk_lands_plan(&self, desk: &str) -> Result<Value, String> {
        let folder = self.read(|st| desk_folder(st, desk));
        if !folder.is_empty() {
            crate::logs::repos::first_look(&folder);
        }
        let top = crate::logs::repos::facts(&folder).and_then(|f| f.top).map(|t| t.to_string_lossy().to_string()).unwrap_or_default();
        let place = crate::desk::lands::place_of(&folder);
        let cue = !top.is_empty() && crate::desk::hub::lead::checks::builds_this_cue(&top);
        Ok(crate::desk::lands_plan::plan_in(&crate::config::load(), desk, place, &top, cue))
    }

    /// Desk `desk`'s setting as the window shows it (lands::desk_view), its Ask me before read under its folder's
    /// project and its rows saying where it is.
    fn desk_lands_view(&self, desk: &str, folder: &str) -> Value {
        let (asks, here) = self.read(|st| (st.desk.project_of(desk).to_string(), here_of(st, desk)));
        crate::desk::lands::desk_view(desk, folder, &asks, &here)
    }

    /// Lead hands work off (#1864) from `lands`, saved first: yours alone, from the settings screen (the lead's LANDS:
    /// lines never reach it). The answer when nothing else is in `lands`, or it couldn't be saved; else None.
    fn hands_off_alone(&self, desk: &str, folder: &str, lands: &mut Value) -> Option<Result<Value, String>> {
        let o = lands.as_object_mut()?;
        let on = o.remove("lead_hands_off")?;
        let saved = on.as_bool().ok_or_else(|| "Lead hands work off is on or off".to_string()).and_then(|on| crate::desk::hub::lead::lead_guard::set_hands_off(desk, on).map_err(|e| format!("lead hands work off: {e}")));
        if let Err(e) = saved {
            return Some(Err(e));
        }
        o.is_empty().then(|| {
            self.changed();
            Ok(self.desk_lands_view(desk, folder))
        })
    }

    /// With `machine` (and `machine_folder`) in it, where the Desk's new sessions start is saved first (#597,
    /// desk/machine_pref.rs); sent with nothing else, how work lands is left as it is. Sending to GitHub changes only
    /// when `chosen` (the parts you changed on the screen) names push (#1273): any other save keeps it as saved, so a
    /// screen showing an old value, or a save of other parts, never turns it on.
    pub(crate) fn desk_lands_set(&self, desk: &str, lands: &Value) -> Result<Value, String> {
        let folder = self.read(|st| desk_folder(st, desk));
        let mut lands = lands.clone();
        let chosen = lands.as_object_mut().and_then(|o| o.remove("chosen"));
        let push_chosen = chosen.as_ref().and_then(Value::as_array).is_some_and(|a| a.iter().any(|k| k.as_str() == Some("push")));
        if let Some(done) = self.hands_off_alone(desk, &folder, &mut lands) { return done; }
        if let Some(o) = lands.as_object_mut() {
            let machine = o.remove("machine");
            let at = o.remove("machine_folder");
            // Several machines ticked (#661): its new items spread over them.
            let many = o.remove("machines");
            let folders = o.remove("machine_folders");
            // The machine its work lands on (#1020): a name ("" for this Mac), or null for where its folder is.
            if let Some(on) = o.remove("lands_on") {
                let on = on.as_str().map(str::to_string);
                let has = |m: &str| self.read(|st| crate::desk::hub::landing::lands_on::folder_on(st, desk, m).is_some());
                crate::desk::machine_pref::save_lands_on(desk, on.as_deref(), has).map_err(|e| format!("where its work lands: {e}"))?;
                if o.is_empty() {
                    self.changed();
                    return Ok(self.desk_lands_view(desk, &folder));
                }
            }
            // How many items at once on each machine (#711), saved with them.
            if let Some(ns) = o.remove("machine_at_once") {
                let ns: std::collections::BTreeMap<String, u32> = ns.as_object().ok_or("items at once on each machine is machine: number")?.iter().map(|(k, v)| (k.clone(), v.as_u64().unwrap_or(0).min(u32::MAX as u64) as u32)).collect();
                crate::desk::machine_pref::save_at_once(desk, &ns).map_err(|e| format!("where new sessions start: {e}"))?;
                if o.is_empty() && many.is_none() && machine.is_none() {
                    self.changed();
                    return Ok(self.desk_lands_view(desk, &folder));
                }
            }
            if let Some(list) = many {
                let list: Vec<String> = list.as_array().ok_or("where new sessions start: machines is a list")?.iter().map(|m| m.as_str().unwrap_or("").to_string()).collect();
                let folders: std::collections::BTreeMap<String, String> = folders.as_ref().and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
                crate::desk::machine_pref::save_many(desk, &list, &folders).map_err(|e| format!("where new sessions start: {e}"))?;
                if o.is_empty() {
                    self.changed();
                    return Ok(self.desk_lands_view(desk, &folder));
                }
            } else if let Some(m) = machine {
                crate::desk::machine_pref::save(desk, m.as_str().unwrap_or(""), at.as_ref().and_then(Value::as_str)).map_err(|e| format!("where new sessions start: {e}"))?;
                if o.is_empty() {
                    self.changed();
                    return Ok(self.desk_lands_view(desk, &folder));
                }
            }
        }
        // Push as saved unless it was chosen: none saved, none sent, so its default stays.
        if let (Some(o), false) = (lands.as_object_mut(), push_chosen) {
            match crate::desk::lands::stored(&crate::config::load(), desk).and_then(|s| s.get("push")).cloned() {
                Some(push) => o.insert("push".into(), push),
                None => o.remove("push"),
            };
        }
        crate::desk::lands::save(desk, crate::desk::lands::place_of(&folder), &lands)?;
        self.changed();
        Ok(self.desk_lands_view(desk, &folder))
    }

    /// `project`'s done items older than `before` (updated ms, id), newest first, `take` of them, as the Desk shows
    /// them: the ones Cue holds as it holds them, the rest as saved. The list loads them as you scroll.
    pub(crate) fn desk_done_page(&self, project: &str, before: Option<(u64, &str)>, take: u32) -> Vec<DeskItem> {
        let saved = crate::db::desk_done_page(project, before, take.min(100));
        // A feature done long ago: its pieces from the disk (#282), read before the store is.
        let pieces: std::collections::HashMap<String, Vec<DeskItem>> = saved.iter().filter(|i| i.kind == "feature").map(|i| (i.id.clone(), crate::db::desk_pieces(&i.id))).collect();
        self.read(|st| saved.iter().map(|i| {
            let mut out = with_pieces(st, st.desk.item(&i.id).filter(|x| x.state == "done").unwrap_or(i));
            if out.pieces.is_empty() {
                out.pieces = pieces.get(&i.id).into_iter().flatten().map(|p| shown(st, st.desk.item(&p.id).unwrap_or(p))).collect();
                out.pieces.sort_by_key(|p| (p.id.parse::<u64>().unwrap_or(u64::MAX), p.created));
            }
            out
        }).collect())
    }

    /// Every item `project` has ("" for every Desk's: All items filters by Desk, #1024), done ones too, newest first,
    /// each as one short row for All items: its Desk, what it is,
    /// where it stands, the machine it ran on, the loop it came from and its steps' times. The ones Cue holds as it
    /// holds them, the rest as saved.
    pub(crate) fn desk_all(&self, project: &str) -> Vec<AllRow> {
        let saved = crate::db::desk_all_items(project);
        self.read(|st| {
            let mut seen = std::collections::HashSet::new();
            let mut out: Vec<AllRow> = st.desk.items.iter().filter(|i| project.is_empty() || i.project == project).map(|i| { seen.insert(i.id.clone()); all_row(&shown(st, i)) }).collect();
            out.extend(saved.iter().filter(|i| !seen.contains(&i.id)).map(|i| {
                let mut it = i.clone();
                crate::desk::hub::landing::remote_item::shown_machine(st, &mut it);
                all_row(&it)
            }));
            out.sort_by_key(|r| std::cmp::Reverse((r.created, r.id.parse::<u64>().unwrap_or(0))));
            out
        })
    }

    /// `project`'s lead's own moves (#374) older than `before` (ms, id), newest first, `take` of them: the "What the
    /// lead moved" list loads them as you scroll (today's come with `decisions`).
    pub(crate) fn desk_moves_page(&self, project: &str, before: Option<(u64, &str)>, take: u32) -> Vec<DeskDecision> {
        crate::db::desk_moves_page(project, before, take.min(100))
    }

    /// `project`'s "What the lead moved" list cleared: it shows only the moves after now.
    pub(crate) fn desk_moves_clear(&self, project: &str) -> Result<(), String> {
        let now = crate::clock::now_ms();
        crate::db::desk_moves_clear(project, now)?;
        self.write(|st| st.desk.moves_cleared.insert(project.to_string(), now));
        self.changed();
        Ok(())
    }

    /// `state.desk`: each project with items or a lead, its lead ({ sid, name, state: live | parked | ended }), its
    /// items (not done, or done today) and today's decisions, newest first.
    pub(crate) fn desk_view(st: &Store, now: u64) -> Value {
        let today = secs(crate::hub::today::local_start(now, false));
        let mut projects: Vec<String> = st.desk.spaces.keys().cloned().chain(st.desk.items.iter().map(|i| i.project.clone())).chain(st.desk.lead.keys().cloned()).chain(st.desk.members.iter().filter(|(_, m)| !m.is_empty()).map(|(p, _)| p.clone())).collect();
        projects.sort();
        projects.dedup();
        let list: Vec<Value> = projects
            .iter()
            .map(|p| {
                let items: Vec<DeskItem> = st.desk.items.iter().filter(|i| &i.project == p && (i.state != "done" || i.done_at.unwrap_or(i.updated) >= today)).map(|i| with_pieces(st, i)).collect();
                // While Away is on, the decisions since it started too (an overnight Away keeps them).
                let from = crate::desk::hub::away::away::away_since(p).map_or(today, |since| today.min(secs(since)));
                let decisions: Vec<&DeskDecision> = st.desk.decisions.iter().rev().filter(|d| &d.project == p && d.at >= from).collect();
                // Older steps and calls on the items shown, for their pages' Thread (today's are in `decisions`).
                let older: Vec<&DeskDecision> = st.desk.decisions.iter().filter(|d| &d.project == p && d.at < from && d.item_id.as_ref().is_some_and(|i| items.iter().any(|it| &it.id == i))).collect();
                let members = st.desk.members.get(p).cloned().unwrap_or_default();
                let work_history = crate::desk::hub::core::members::work_history(st, p);
                // Its sessions of any age still in Cue (#921): the Board leaves them to the Desk.
                let mut worked: Vec<&String> = st.desk.worked.get(p).into_iter().flatten().filter(|sid| st.sessions.get(sid.as_str()).is_some()).collect();
                worked.sort();
                // The sessions its lists show (#363); the rest fold into one "older" line. Its bands with other Desks
                // (sent or got, the last day's) go too: its lead's chat says whether each was answered (#640).
                let with_work = crate::desk::hub::core::members::with_work(st, p, now);
                // What Clear on Ready to check closes and keeps (#1785).
                let clear = crate::desk::hub::core::clear::view(st, &items);
                let mut v = json!({ "with_work": with_work, "work_history": work_history, "worked": worked, "id": p, "project": p, "name": st.desk.spaces.get(p).map(|d| &d.name), "independent": st.desk.spaces.contains_key(p), "workspace_project": st.desk.project_of(p), "folder": st.desk.spaces.get(p).map(|d| &d.folder), "machine": st.desk.spaces.get(p).map(|d| &d.machine), "lead_machine": crate::desk::hub::lead::lead_place::lead_machine(st, p), "stand_in": crate::desk::hub::lead::lead_place::stand_in(st, p),"lead": Self::desk_lead_view(st, p), "items": items, "left": crate::desk::hub::core::time_left::view(st, p, now), "decisions": decisions, "older": older, "moves_cleared": st.desk.moves_cleared.get(p).copied().unwrap_or(0), "members": members, "checks": crate::desk::hub::lead::checks::checks_view(st, p), "kept": st.desk.kept.iter().filter(|k| &k.project == p).collect::<Vec<_>>(), "waits": crate::desk::hub::core::waits::waits_view(st, p), "circles": crate::desk::hub::core::waits::circles_view(st, p), "ask_before": crate::desk::one_way::desk_view(st.desk.project_of(p)), "away": crate::desk::hub::away::away::away_view(st, p), "held": crate::desk::hub::away::away_holds::held_view(st, p), "away_log": crate::desk::hub::away::away_log::log_view(st, p), "paused": crate::desk::hub::away::pause::pause_view(st, p), "closed": crate::desk::hub::core::close::is_closed(p), "closed_at": crate::desk::hub::core::close::closed_at(p), "lands": crate::desk::lands::desk_view(p, &desk_folder(st, p), st.desk.project_of(p), &here_of(st, p)), "hello": crate::desk::hub::lead::hello_shown(p), "card": card_view(st, p), "landing_now": crate::desk::hub::landing::now_line::view(p), "awake": crate::desk::hub::landing::keep_awake::view(st, p), "disk": crate::desk::hub::landing::disk::view(st, p), "machines": crate::desk::machine_pref::desk_view_landing(p, &st.desk.spaces.get(p).map(|d| d.machine_folders.clone()).unwrap_or_default(), &crate::desk::hub::landing::lands_on::lands_on(st, p), &crate::desk::hub::landing::lands_on::default_lands_on(st, p)), "model": crate::desk::model_pick::default_of(p), "lands_undo": crate::desk::hub::lead::lands::undo_ids(p), "holds": crate::desk::holds::holds_view(st, p), "bands": st.desk.bands.iter().filter(|b| &b.from == p || &b.to == p).collect::<Vec<_>>() });
                v["clear"] = clear;
                v["tell_done"] = crate::desk::hub::lead::desk_done::view(st, p);
                v["folder_seems"] = json!(crate::desk::hub::core::project_folder::seems(st, p));
                v
            })
            .collect();
        json!({ "projects": list, "installed_ms": crate::desk::hub::lead::checks::installed_ms(), "install_at": crate::desk::hub::landing::steps_queue::install_at(st), "install_due": crate::desk::hub::landing::steps_queue::install_due(st), "steps_due": crate::desk::hub::landing::steps_queue::steps_due(st), "install":st.desk.run.install_shown })
    }
}

/// Desk `desk`'s settings card (#1314, desk/plain.rs card): its rows from the Desk's real settings, `lands` and `onto`
/// (a change not saved yet) in place of how work lands and its branch when given.
pub(crate) fn card_rows(st: &Store, desk: &str, lands: Option<&crate::desk::lands::Lands>, onto: Option<&str>) -> Vec<(&'static str, &'static str, String)> {
    let saved;
    let l = match lands {
        Some(l) => l,
        None => {
            saved = crate::desk::lands::of_in(&crate::config::load(), desk, crate::desk::lands::place_of(&desk_folder(st, desk)));
            &saved
        }
    };
    let onto = onto.map_or_else(|| crate::desk::lands::onto_of(desk), str::to_string);
    let asks = crate::desk::one_way::kinds(st.desk.project_of(desk));
    // A Desk made for a folder on another machine works there; else where its new sessions start.
    let remote = st.desk.spaces.get(desk).map(|d| d.machine.clone()).unwrap_or_default();
    let machines: Vec<String> = if remote.is_empty() {
        crate::desk::machine_pref::of(desk).spread().iter().map(|m| if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) }).collect()
    } else {
        vec![crate::machines::display_name(&remote)]
    };
    let model = crate::desk::model_pick::label(&crate::desk::model_pick::default_of(desk));
    crate::desk::plain::card(l, &onto, &asks, &here_of(st, desk), &model, &machines)
}

/// Desk `desk`'s settings card for the window (#1314; pinned at the top of its lead's chat since #1320, option L of
/// #1316). Each row: key, name, value, the change of yours that set it while it can still be undone (`said`), when
/// and how it last changed (`at` ms, `how` "said" to the lead or "set" on its buttons, `was` what it said before), and for the rows its buttons
/// set, `pick`: the choice on now and each choice as [value, label].
fn card_view(st: &Store, desk: &str) -> Value {
    let said = crate::desk::hub::lead::lands::undo_rows(desk);
    let c = crate::config::load();
    let changed = c.pointer(&format!("/project/card_changed/{}", desk.replace('~', "~0").replace('/', "~1"))).cloned().unwrap_or(Value::Null);
    let l = crate::desk::lands::of_in(&c, desk, crate::desk::lands::place_of(&desk_folder(st, desk)));
    let onto = crate::desk::lands::onto_of(desk);
    let pick = |key: &str| -> Value {
        match key {
            "model" => {
                let m = crate::desk::model_pick::default_of(desk).to_ascii_lowercase();
                json!({ "on": if m.is_empty() { "default".to_string() } else { m }, "of": [["default", "Default"], ["sonnet", "Sonnet"], ["opus", "Opus"]] })
            }
            // Only where GitHub is a choice of its own: not a pull request or your own commit. On another branch that
            // branch is sent (#1457), and nothing runs after it there, so Once my steps pass is only on main.
            "push" if !crate::desk::lands::by_pr(l.how) && l.how != "owner" => {
                let mut of = vec![json!(["never", "Never"]), json!(["ask", "Ask me"]), json!(["after", "Always"])];
                if onto.is_empty() || l.push == "passed" {
                    of.push(json!(["passed", "Once steps pass"]));
                }
                json!({ "on": l.push, "of": of })
            }
            "at_once" => json!({ "on": l.at_once.to_string(), "of": (0..=4.max(l.at_once)).map(|n| [n.to_string(), n.to_string()]).collect::<Vec<_>>() }),
            _ => Value::Null,
        }
    };
    let rows: Vec<Value> = card_rows(st, desk, Some(&l), Some(&onto))
        .into_iter()
        .map(|(key, k, v)| {
            let ch = &changed[key];
            json!({ "key": key, "k": k, "v": v, "said": said.iter().find(|(_, rows)| rows.iter().any(|r| r == key)).map(|(id, _)| id), "at": ch["at"], "how": ch["how"], "was": ch["was"], "pick": pick(key) })
        })
        .collect();
    // Settings the card has no row for, as the lead last changed them (#1747): drawn only as the chat's Settings row.
    let said_of = |key: &str| said.iter().find(|(_, rows)| rows.iter().any(|r| r == key)).map(|(id, _)| id.clone());
    let others = changed.as_object().into_iter().flatten().filter(|(key, ch)| key.starts_with("x:") && ch["k"].is_string());
    let rows: Vec<Value> = rows.into_iter().chain(others.map(|(key, ch)| json!({ "key": key, "k": ch["k"], "v": ch["v"], "said": said_of(key), "at": ch["at"], "how": ch["how"], "was": ch["was"], "pick": Value::Null }))).collect();
    json!({ "rows": rows })
}

/// Where Desk `desk`'s finished work goes, as Settings' rows say it (#1263): ", here on this Mac", or ", on <machine>".
fn here_of(st: &Store, desk: &str) -> String {
    match crate::desk::hub::landing::lands_on::lands_on(st, desk) {
        m if m.is_empty() => ", here on this Mac".into(),
        m => format!(", on {}", crate::machines::display_name(&m)),
    }
}

/// The folder Desk `desk` works in: its own (an independent Desk), else its lead's. "" for a lead on another
/// machine: its folder is never looked at here.
pub(crate) fn desk_folder(st: &Store, desk: &str) -> String {
    if let Some(d) = st.desk.spaces.get(desk) {
        // Made for a folder on another machine (#1020): that folder is never looked at here.
        return if d.machine.is_empty() { d.folder.clone() } else { String::new() };
    }
    st.desk.lead.get(desk).and_then(|l| st.sessions.get(&l.sid)).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone()).unwrap_or_default()
}

/// The folder item `it`'s holder works in on this Mac ("" for none, or one on another machine), for how its work
/// lands (desk/lands.rs).
pub(crate) fn holder_folder(st: &Store, it: &DeskItem) -> String {
    it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone()).unwrap_or_default()
}

impl Hub {
    /// How work lands for item `it`: as its answer at DONE says (#1334); with none, its Desk's setting now, its
    /// holder's folder looked at first if Cue hasn't yet (a short wait, once). Call with no lock held.
    pub(crate) fn item_lands(&self, it: &DeskItem) -> crate::desk::lands::Lands {
        let folder = self.read(|st| holder_folder(st, it));
        crate::desk::hub::answer::lands_for(it, &folder)
    }
}

#[cfg(test)]
mod stint_tests {
    use super::*;
    use crate::desk::Stint;

    fn item(id: &str, state: &str, from: Option<(&str, u64)>, before: Vec<(&str, u64, u64)>) -> DeskItem {
        DeskItem { id: id.into(), state: state.into(), held_from: from.map(|(s, a)| (s.into(), a)), held_before: before.into_iter().map(|(s, a, b)| (s.into(), a, b)).collect(), ..Default::default() }
    }
    fn stint(sid: &str, from: u64, until: Option<u64>, next: &str) -> Stint {
        Stint { sid: sid.into(), from, until, next: next.into(), harness: String::new() }
    }

    #[test]
    fn a_stint_says_what_its_session_was_open_or_gone() {
        let mut st = Store::default();
        let mut it = item("a", "working", Some(("s2", 5_000)), vec![("s1", 1_000, 5_000)]);
        it.agent = "codex".into();
        st.desk.items.push(it);
        // Neither session open any more, nothing recorded (stints from before it was): the item's agent.
        let got = stints(&st, &st.desk.items[0]);
        assert_eq!(got.iter().map(|s| s.harness.as_str()).collect::<Vec<_>>(), ["codex", "codex"]);
        // Routed with no agent: what its Desk's lead is, as a new session for it was (no_pi.rs `agent_of`).
        st.desk.items[0].agent = String::new();
        st.desk.items[0].project = "p".into();
        st.desk.lead.insert("p".into(), crate::desk::Lead { sid: "lead".into(), harness: "codex".into(), ..Default::default() });
        assert_eq!(stints(&st, &st.desk.items[0])[0].harness, "codex");
        // What was recorded as each stint started wins over both: s1 was a Pi, whatever the lead is now.
        st.desk.items[0].held_harness.insert("s1".into(), "pi".into());
        let got = stints(&st, &st.desk.items[0]);
        assert_eq!(got.iter().map(|s| s.harness.as_str()).collect::<Vec<_>>(), ["pi", "codex"]);
        // No lead to tell and nothing recorded: not known, left out (drawn as Claude Code's).
        st.desk.lead.clear();
        assert!(serde_json::to_value(&stints(&st, &st.desk.items[0])[1]).unwrap().get("harness").is_none(), "left out when not known");
    }

    #[test]
    fn a_stints_holder_is_recorded_as_it_starts_and_let_go_with_its_stint() {
        let mut it = item("a", "working", None, vec![]);
        for (i, (sid, harness)) in [("s0", "claude"), ("s1", "pi")].into_iter().enumerate() {
            it.held_by(sid, i as u64);
            it.held_harness_is(sid, harness.into());
        }
        assert_eq!(it.held_harness.get("s0").map(String::as_str), Some("claude"));
        it.held_harness_is("s1", String::new());
        assert_eq!(it.held_harness.get("s1").map(String::as_str), Some("pi"), "a session that can't say leaves what was recorded");
        // Past HELD_KEPT stints, s0's is gone, and what it was with it.
        for n in 0..crate::desk::model::HELD_KEPT {
            let sid = format!("t{n}");
            it.held_by(&sid, 10 + n as u64);
            it.held_harness_is(&sid, "codex".into());
        }
        assert!(!it.held_harness.contains_key("s0"));
        assert_eq!(it.held_harness.len(), crate::desk::model::HELD_KEPT + 1);
    }

    #[test]
    fn an_item_is_its_sessions_from_pick_up_till_its_next_item_another_holder_or_looks_right() {
        let mut st = Store::default();
        // a went to s1, then to s2; s1 moved on to b before a left it; s2 still on a.
        st.desk.items.push(item("a", "working", Some(("s2", 5_000)), vec![("s1", 1_000, 5_000)]));
        st.desk.items.push(item("b", "working", Some(("s1", 3_000)), vec![]));
        assert_eq!(stints(&st, &st.desk.items[0]), vec![stint("s1", 1_000, Some(3_000), "b"), stint("s2", 5_000, None, "")]);
        // b is still on s1: open, nothing after it.
        assert_eq!(stints(&st, &st.desk.items[1]), vec![stint("s1", 3_000, None, "")]);
        // An item s1 had before a doesn't end a's stint.
        st.desk.items.push(item("old", "done", None, vec![("s1", 500, 900)]));
        assert_eq!(stints(&st, &st.desk.items[0])[0], stint("s1", 1_000, Some(3_000), "b"));
        // Looks right on b at 4s: its stint ends there, with no next.
        st.desk.items[1].state = "done".into();
        st.desk.items[1].done_at = Some(4);
        assert_eq!(stints(&st, &st.desk.items[1]), vec![stint("s1", 3_000, Some(4_000), "")]);
        // Shown with it; never on an item with no holder yet.
        assert_eq!(shown(&st, &st.desk.items[0]).stints.len(), 2);
        st.desk.items.push(item("c", "new", None, vec![]));
        assert!(shown(&st, &st.desk.items[3]).stints.is_empty());
    }
}

/// One item as All items shows it (#1024): short, so a Desk's thousand items come at once.
#[derive(serde::Serialize, Clone, Debug, Default)]
pub(crate) struct AllRow {
    pub id: String,
    /// Its Desk.
    pub project: String,
    pub title: String,
    /// "bug" | "feature" | "task"
    pub kind: String,
    /// As saved ("new", "queued", "held", "working", "finishing", "to_check", "done").
    pub state: String,
    /// It asks you something now.
    pub asks: bool,
    /// The machine it ran on, "" on this Mac.
    pub machine: String,
    /// The loop it was filed from: run id and name ("" by hand).
    pub from_loop: String,
    pub from_loop_name: String,
    /// The session that holds or held it.
    pub holder: String,
    pub see: String,
    pub done_when: String,
    /// Seconds.
    pub created: u64,
    pub updated: u64,
    pub done_at: Option<u64>,
    /// Ms each step was reached (0: not), as the Progress view has them.
    pub steps: Vec<u64>,
    /// Times it was sent back.
    pub sent_back: usize,
}

fn all_row(i: &DeskItem) -> AllRow {
    AllRow {
        id: i.id.clone(),
        project: i.project.clone(),
        title: i.title.clone(),
        kind: i.kind.clone(),
        state: i.state.clone(),
        asks: i.ask.is_some(),
        machine: i.machine.clone(),
        from_loop: i.from_loop.clone(),
        from_loop_name: i.from_loop_name.clone(),
        holder: i.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default(),
        see: i.see.clone(),
        done_when: i.done_when.clone(),
        created: i.created,
        updated: i.updated,
        done_at: i.done_at,
        steps: i.steps.clone(),
        sent_back: i.backs.len(),
    }
}
