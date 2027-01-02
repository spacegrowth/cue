//! An item's line in its Desk's block (run.rs): its kind, state, holder and wait, what it waits on you for, in full or
//! short, and the routes Cue couldn't make for it.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use super::run::NEW_SESSION;

/// Item `it` paused or parked in any state (#1727), for its line: the pause and why (finishing or to check keep their
/// state, with the pause after it), a park waiting for a safe point, and what a parked one comes back as and who had it.
fn pause_park_words(it: &DeskItem) -> String {
    let mut out = String::new();
    if let Some((_, why)) = it.paused.as_ref().filter(|_| it.park_due.is_none()) {
        out.push_str(&if why.is_empty() { " | RESUME it when it should go on".to_string() } else { format!(" | paused: {why}") });
    }
    if it.park_due.is_some() {
        out.push_str(" | being parked: its landing stops at its next safe point");
    }
    if let Some(f) = it.parked_from.as_ref().filter(|_| it.state == "held" || it.state == "paused") {
        let who = f.holder.as_ref().map(|h| format!(", held by {}", h.name)).unwrap_or_default();
        out.push_str(&format!(" | comes back as {}{who}", f.state.replace('_', " ")));
    }
    out
}

/// Item `it`'s line in the Desk's block: in full (`full`: with when it's done, what you'll see and its files), else
/// short (#818). With the routes it couldn't make (into `failed`) and what the lead is told of them (into `told`).
pub(super) fn item_lines(st: &Store, it: &DeskItem, full: bool, failed: &mut Vec<(String, String)>, told: &mut Vec<String>) -> String {
    let mut out = String::new();
    let kind = if it.kind.is_empty() { "no kind yet" } else { &it.kind };
    let status = match (it.stopped, it.loose.is_empty()) {
        (true, false) => "stopped, not committed".into(),
        (true, true) => "stopped".into(),
        _ if !it.waiting.is_empty() => format!("waiting: {}", it.waiting),
        _ if it.state == "held" => match it.held.as_ref().filter(|h| !h.2.is_empty()) {
            Some(h) => format!("parked: {}", h.2),
            None => "parked".into(),
        },
        // Waiting for the user's Looks right before it lands (#1483).
        _ if crate::desk::hub::landing::try_first::waits_to_try(it) => crate::desk::hub::landing::try_first::lead_words(it),
        _ => it.state.replace('_', " "),
    };
    out.push_str(&format!("- #{} {kind}: {} | {status}", it.id, it.title));
    if let Some(h) = &it.holder {
        out.push_str(&format!(" | held by {} ({})", h.name, h.kind));
        if !it.crew.is_empty() {
            out.push_str(&format!(" → {} (crew)", it.crew));
        }
    }
    // What its session is doing on it now, in its own words (#1350): read from its log, the same line its row shows.
    if it.state == "working" && !it.now_words.is_empty() {
        out.push_str(&format!(" | doing now: \"{}\"", it.now_words));
    }
    // At work, but its session sits waiting at its prompt (#1400): what it said last, cut short, so the lead needn't
    // read its chat or files to find a question it asked there.
    if let Some(reply) = crate::desk::hub::stall::stall::waiting_reply(st, it) {
        out.push_str(&format!(" | its session waits at its prompt; its last reply: \"{reply}\""));
    }
    // What you wrote its session since the lead's last turn (#2069): it gets no copy of those words otherwise.
    out.push_str(&crate::desk::hub::turn::talk::block_words(st, it));
    if let Some(n) = it.next_for.as_ref().filter(|_| it.holder.is_none()) {
        out.push_str(&format!(" | next for {}", n.name));
    }
    // Cue is starting a new session for it (#656): taken, not waiting for a route.
    if it.holder.is_none() && st.desk.run.new_starts.contains(&it.id) {
        out.push_str(" | a new session is starting for it");
    }
    out.push_str(&after_and_branch(it));
    out.push_str(&crate::desk::hub::turn::features::feature_words(st, it));
    out.push_str(&pause_park_words(it));
    out.push_str(&crate::desk::hub::landing::in_app::lead_words(it));
    out.push_str(&yours_set(it));
    item_wait(st, it, &mut out);
    out.push_str(&main_behind_words(st, it));
    item_question(st, it, full, &mut out);
    if full {
        item_details(it, &mut out);
        item_answer(it, &mut out);
    } else {
        item_short(it, &mut out)
    }
    item_refused(it, failed, told);
    out
}

/// What you set on item `it` that the lead should know: its Inbox notice (#1761: Cue sends it itself, so the lead
/// needn't set or promise one again), and what you dismissed on it (#2072: hidden from you, so it isn't raised again).
fn yours_set(it: &DeskItem) -> String {
    let inbox = if it.inbox_when.is_empty() { "" } else { " | the user hears in their Inbox when it lands (set)" };
    format!("{inbox}{}", crate::desk::hub::core::dismiss::lead_words(it))
}

/// What item `it` waits on (` | after #<id>`), and the branch COPY set it to stay on (#1687): every round of it works
/// and commits there, never on main. An add-on copy lands on the add-on's main line, so it isn't one.
fn after_and_branch(it: &DeskItem) -> String {
    let mut out = String::new();
    if let Some(a) = &it.after {
        out.push_str(&format!(" | after #{a}"));
    }
    if let Some(c) = it.copy_on.as_ref().filter(|c| c.cue.is_empty()) {
        out.push_str(&format!(" | stays on branch {}, never main", c.branch));
    }
    out
}

/// How many lines of a finished item's answer the Desk shows (`answer_lines`), and how long each is at most (chars).
const ANSWER_LINES: usize = 4;
const ANSWER_LINE_CHARS: usize = 200;

/// Item `it`'s answer, readable from the Desk (#1584): for a question or a check (a task, or work with no files of
/// its own), its holder's last reply (the one that said DONE, else the newest), that turn's last message only, never
/// the progress notes before it (`Said::last`), its first few lines each cut short,
/// " …" when there were more lines. None for work with code to land (it's checked by trying it) or with no reply.
pub(crate) fn answer_lines(it: &DeskItem) -> Option<String> {
    // Sent back since its last answer, the new one not in yet (#2098): never the older round's.
    if it.answer_due || (it.kind != "task" && !it.files.is_empty()) {
        return None;
    }
    let said = it.said.iter().rev().find(|s| s.done).or(it.said.last())?;
    // The turn's last message alone when it said more (its progress notes on the way left out).
    let words = if said.last.is_empty() { &said.text } else { &said.last };
    // Short + full (reply_style.rs): its short lines, " …" when a full reply is folded under them.
    let (short, full) = match crate::reply_style::split(words) {
        ("", full) => (full.unwrap_or(""), None),
        split => split,
    };
    let all: Vec<&str> = short.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut more = all.len() > ANSWER_LINES || full.is_some_and(|f| !f.is_empty());
    let lines: Vec<String> = all.iter().take(ANSWER_LINES).map(|l| {
        let mut c = l.chars();
        let mut out: String = c.by_ref().take(ANSWER_LINE_CHARS).collect();
        if c.next().is_some() {
            out.push('…');
        }
        out
    }).collect();
    if lines.is_empty() {
        return None;
    }
    let mut text = lines.join("\n");
    more &= !text.ends_with('…');
    if more {
        text.push_str(" …");
    }
    Some(text)
}

/// Item `it` finished and to check: its answer (`answer_lines`) on one line, for its full line (SHOW: #id).
fn item_answer(it: &DeskItem, out: &mut String) {
    if it.state != "to_check" {
        return;
    }
    if it.answer_due {
        out.push_str(" | its new answer isn't in yet (sent back since the last)");
    } else if let Some(a) = answer_lines(it) {
        out.push_str(&format!(" | its answer: \"{}\"", a.replace('\n', " / ")));
    }
}

/// Item `it` (as shown) waiting on the user: what it waits on, said (#1136), so the lead can answer it (ANSWER) or
/// bring it to the user without opening the session's chat. Its holder's question or card with its choices, the
/// question its turn ended on, or the lead's own ASK; in its short line cut to a few hundred characters.
fn item_question(st: &Store, it: &DeskItem, full: bool, out: &mut String) {
    if it.state != "needs_you" {
        return;
    }
    let lead = st.desk.lead.get(&it.project).map(|l| l.sid.as_str()).unwrap_or("");
    let (who, text, choices) = match &it.ask {
        Some(a) => {
            let sid = a["sid"].as_str().unwrap_or("");
            let who = if !lead.is_empty() && sid == lead { "your ASK" } else if a["kind"] == "question" { "its session asks" } else { "its session asks to allow" };
            let choices: Vec<&str> = a["choices"].as_array().map(|c| c.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            (who, a["text"].as_str().unwrap_or("").to_string(), choices)
        }
        None => ("its session asks", it.latest.clone(), vec![]),
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return;
    }
    const SHORT: usize = 300;
    let text = if !full && text.chars().count() > SHORT {
        format!("{}… (SHOW: #{} for all of it)", text.chars().take(SHORT).collect::<String>(), it.id)
    } else {
        text
    };
    out.push_str(&format!(" | {who}: \"{text}\""));
    if !choices.is_empty() {
        out.push_str(&format!(" (choices: {})", choices.join(" / ")));
    }
}

/// Item `it`'s own wait, said (#340): with nothing else shown it read as free to start, and was nudged by hand.
/// Waiting for a slot with its session, or next for one (#798); one with no session yet is said as waiting for room.
fn item_wait(st: &Store, it: &DeskItem, out: &mut String) {
    if crate::desk::hub::turn::slots::waits(st, it) && !(it.holder.is_none() && it.room_wait) {
        let m = crate::desk::hub::turn::slots::machine_of(st, it);
        let n = crate::desk::hub::landing::remote_item::machine_cap(st, &it.project, &m).unwrap_or(0);
        let on = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(&m) };
        let to = it.holder.as_ref().or(it.next_for.as_ref()).map_or("a new session".to_string(), |h| h.name.clone());
        out.push_str(&format!(" | waiting for a free slot on {on}, then to {to}: {n} of this Desk's items are at work there, its at once (the owner's setting); it starts by itself as one finishes, in queue order"));
    } else if it.state == "queued" && it.holder.is_none() && it.room_wait {
        use crate::desk::hub::landing::remote_item::{machine_cap, start_places};
        let places = start_places(st, it);
        let each: Vec<String> = places.iter().map(|m| {
            let name = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) };
            format!("{name}: {}", machine_cap(st, &it.project, m).unwrap_or(0))
        }).collect();
        let name = crate::desk::hub::landing::remote_item::room_words(st, it).replace("This Mac", "this Mac");
        out.push_str(&format!(" | waiting for room on {name} (the owner's setting for this Desk's items at once there: {}): it starts by itself on whichever has room first, picked then{}", each.join(", "), crate::desk::hub::landing::work_there::lead_words(it)));
    } else if it.state == "queued" && it.tree_wait {
        out.push_str(&format!(" | {}", crate::desk::hub::landing::trees::copy_wait(st, &it.project, &it.tree_wait_repo)));
    } else if it.state == "working" && it.tree_wait && it.tree.is_none() {
        // At work without a copy (#566): in line for the next free one.
        out.push_str(&format!(" | at work where its holder is, in line for the next free copy of its repository ({}); COPY FIRST puts it first in that line", it.tree_wait_repo));
    }
}

/// Item `it` merged on GitHub but not on this Mac's main yet (#1581, landing/catch_up.rs): in review saying why, or
/// done through the merge queue with main here behind it. "" otherwise.
pub(super) fn main_behind_words(st: &Store, it: &DeskItem) -> String {
    let wait = it.finish.as_ref().filter(|f| it.state == "finishing" && f.step == "review").map(|f| f.wait.as_str()).unwrap_or("");
    if wait.starts_with("Merged; waiting to bring it onto") {
        return format!(" | its pull request is merged, but this Mac's main can't come up to it yet ({wait}); Cue tries each minute and tells you what's in the way if it still can't");
    }
    if st.desk.run.queue_behind.contains_key(&it.id) {
        return " | merged by GitHub's merge queue, but this Mac's main isn't up to it yet; Cue tries each minute".into();
    }
    // Its pull request open (#2013): what it waits for and who acts, so a green one never sits unsaid.
    if let Some(f) = it.finish.as_ref().filter(|f| it.state == "finishing" && f.step == "review" && f.queue.is_empty() && !f.pr.is_empty()) {
        let who = if f.you { "; it waits on the user, on GitHub: neither you nor its session waits on Cue for it" } else { "" };
        let wait = if f.wait.is_empty() { "Cue hasn't read it yet" } else { f.wait.as_str() };
        return format!(" | its pull request {} is open: {wait}{who}", f.pr);
    }
    String::new()
}

/// Item `it`'s short line, on (#818): only what the lead acts on without asking (SEE: for an item missing a line, a
/// start that failed).
fn item_short(it: &DeskItem, out: &mut String) {
    if it.see.is_empty() {
        out.push_str(" | no you'll see yet");
    }
    if it.done_when.is_empty() {
        out.push_str(" | no done when yet");
    }
    if !it.start_failed.is_empty() {
        out.push_str(&format!(" | couldn't start a new session: {}", it.start_failed));
    }
}

/// Item `it`'s line, on: when it's done and what you'll see, its files, a start that failed.
fn item_details(it: &DeskItem, out: &mut String) {
    if !it.done_when.is_empty() {
        out.push_str(&format!(" | done when: {}", it.done_when));
    }
    // Its plain line for the user (#382); an open one without it, or without its check, is said so, for the lead to SEE: it.
    if !it.see.is_empty() {
        out.push_str(&format!(" | you'll see: {}", it.see));
    } else if it.state != "done" {
        out.push_str(" | no you'll see yet");
    }
    if it.done_when.is_empty() && it.state != "done" {
        out.push_str(" | no done when yet");
    }
    // The message of the owner's it was filed from (#1634), cut short: its holder has it whole, pictures too.
    if let Some(m) = &it.filed_from {
        let one = m.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let cut: String = one.chars().take(200).collect();
        let more = if cut.len() < one.len() { "…" } else { "" };
        let pics = match m.images.len() {
            0 => String::new(),
            1 => " (+1 picture)".into(),
            n => format!(" (+{n} pictures)"),
        };
        out.push_str(&format!(" | filed from the owner's message: \"{cut}{more}\"{pics}"));
    }
    if !it.files.is_empty() {
        // Its own files only (desk/hub/core/desk.rs), and a few of them: the rest as a count.
        let more = it.files.len().saturating_sub(5);
        let more = if more > 0 { format!(" +{more} more") } else { String::new() };
        out.push_str(&format!(" | files: {}{more}", it.files.iter().take(5).cloned().collect::<Vec<_>>().join(", ")));
    }
    if !it.start_failed.is_empty() {
        out.push_str(&format!(" | couldn't start a new session: {}", it.start_failed));
    }
    if it.land_next > 0 {
        out.push_str(" | lands next when it finishes");
    }
}

/// The routes, queues and reopens Cue couldn't make for item `it` (into `failed`), and what the lead is told of them.
fn item_refused(it: &DeskItem, failed: &mut Vec<(String, String)>, told: &mut Vec<String>) {
    if !it.route_failed.is_empty() {
        failed.push((it.id.clone(), it.route_failed.clone()));
        // Still new only when nobody holds it; else it stays where it is.
        let stays = match &it.holder {
            Some(h) => format!("It stays with {}.", h.name),
            None => "It's still new.".to_string(),
        };
        let why = match it.route_failed.strip_prefix(NEW_SESSION) {
            Some(e) => format!("Cue couldn't start a new session for #{}: {}. {stays}\n", it.id, e.trim().trim_start_matches('(').trim_end_matches(')')),
            None => format!("Cue couldn't route #{} to \"{}\": no session of this project goes by that name. {stays}\n", it.id, it.route_failed),
        };
        told.push(why);
    }
    if !it.after_refused.is_empty() {
        failed.push((it.id.clone(), it.after_refused.clone()));
        told.push(format!("Cue couldn't queue #{} after {}: it started now. If the two would clash (the same files), say how to order them.\n", it.id, it.after_refused));
    }
    if !it.reopen_refused.is_empty() {
        failed.push((it.id.clone(), it.reopen_refused.clone()));
        told.push(format!("Cue didn't reopen #{}: {}.\n", it.id, it.reopen_refused));
    }
}
