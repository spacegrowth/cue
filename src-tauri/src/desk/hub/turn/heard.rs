//! What the Desk reads from other sessions at a turn's end (desk/hub/core/desk.rs): any session's ITEM lines, design
//! lines, replies on an item, and a holder's lines (DONE, DECIDED); and a new item.

use crate::desk::hub::prelude::*;
use crate::desk::parse::{self, Line};
use crate::desk::DeskItem;
use crate::desk::hub::core::desk::{Effects, secs, shown_name};
use crate::desk::hub::turn::route::decide_call;
use crate::desk::hub::turn::once::{self, sent_once};
use crate::desk::hub::turn::said::item_said;

/// Session `sid` (not its project's lead) said `text`: its ITEM: lines are new items of its project, from it, which
/// the lead is told of to route. A session on an item (at work on it, or it's to check) keeps its own fixes and next
/// steps in that item: an ITEM: line from it without a `why:` (how it's separate) isn't added, and it's told so.
pub(crate) fn session_items(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    let Some((project, name)) = st.sessions.get(sid).map(|s| (s.project.clone(), shown_name(s))).filter(|(p, _)| !p.is_empty()) else { return };
    let scopes = st.desk.scopes(sid, &project);
    if scopes.len() != 1 {
        if parse::lines(text).iter().any(|line| matches!(line, Line::Item { .. })) {
            fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), "Several Desks could receive this item. Add it through the intended Desk so it reaches the right lead.".into()), crate::sessions::Kind::Answer));
        }
        return;
    }
    let project = scopes[0].clone();
    let told = st.desk.lead_sid(&project).is_some();
    let on = |i: &&DeskItem| matches!(i.state.as_str(), "working" | "finishing" | "to_check") && i.holder.as_ref().is_some_and(|h| h.is(sid));
    let mine = st.desk.items.iter().filter(on).max_by_key(|i| i.updated).map(|i| i.id.clone());
    let (mut kept, mut reused, mut seen) = (Vec::new(), Vec::new(), Vec::new());
    for line in once::lines(st, sid, "items", text) {
        let Line::Item { kind, title, see, done_when, why, follows, .. } = line else { continue };
        if let Some(mine) = mine.as_ref().filter(|_| why.trim().is_empty()) {
            kept.push(format!("Not added as a new item: {}. Its fix or next step stays in #{mine}, the item you're on: do it there, or say it in your reply.", title.trim()));
            continue;
        }
        let (id, fresh) = item_said(st, &project, &kind, &title, &see, &done_when, &name, now, fx);
        // An item there already (#1583): it's told which, not left to think it filed one.
        reused.extend(crate::desk::hub::turn::said::reused_answer(st, sid, &id, &title, fresh, &mut seen));
        if fresh {
            // Filed to follow another item (`from: #<id>`, #1886): it works where that one did.
            let source = st.desk.item(follows.trim()).filter(|f| f.project == project).map(|f| f.in_repo.clone());
            let repo = source.unwrap_or_else(|| filer_repo(st, &project, sid));
            if let Some(it) = st.desk.item_mut(&id) {
                it.why = why.trim().to_string();
                it.in_repo = repo;
            }
        }
        if fresh && told {
            fx.news.push((project.clone(), id));
        }
    }
    if !kept.is_empty() {
        kept.push(SEPARATE_ITEM_WORDS.into());
    }
    kept.extend(reused);
    if !kept.is_empty() {
        fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), kept.join("\n")), crate::sessions::Kind::Answer));
    }
}

/// The repository an item filed by session `sid` on Desk `project` works in (#1832): the other repository its own
/// latest item there was routed to (`repo:`), else, for a session on this Mac, the one of the Desk's items in other
/// repositories its folder is in. None: the Desk's own. Without it an other-repo session's item got a copy of the Desk's
/// repository and needed a second route. Only names Cue has: no folder is looked at here.
fn filer_repo(st: &Store, project: &str, sid: &str) -> Option<crate::desk::InRepo> {
    let s = st.sessions.get(sid)?;
    let of_desk = || st.desk.items.iter().filter(|i| i.project == project && i.in_repo.is_some());
    let held = of_desk().filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid))).max_by_key(|i| i.updated);
    if let Some(r) = held.and_then(|i| i.in_repo.clone()) {
        return Some(r);
    }
    let cwd = s.origin.cwd.trim_end_matches('/');
    let inside = |repo: &str| {
        let repo = repo.trim_end_matches('/');
        !repo.is_empty() && (cwd == repo || cwd.starts_with(&format!("{repo}/")))
    };
    s.origin.machine.is_empty().then(|| of_desk().filter_map(|i| i.in_repo.clone()).find(|r| inside(&r.repo))).flatten()
}

/// Session `sid` said what follows each option of the items it holds (IF PICKED: lines, #543): an item's lines in
/// this turn replace any it had. Lines about an item it doesn't hold (nor leads the Desk of) are left alone.
pub(crate) fn next_said(st: &mut Store, sid: &str, text: &str, fx: &mut Effects) {
    let mut said: Vec<(String, crate::desk::model::FollowUp)> = Vec::new();
    for line in parse::lines(text) {
        if let Line::IfPicked { id, next } = line {
            said.push((st.desk.canon(&id), next));
        }
    }
    let lead = st.desk.lead_of(sid);
    let mut ids: Vec<String> = said.iter().map(|(i, _)| i.clone()).collect();
    ids.dedup();
    for id in ids {
        let Some(it) = st.desk.item_mut(&id) else { continue };
        let mine = it.holder.as_ref().is_some_and(|h| h.is(sid)) || lead.as_ref() == Some(&it.project);
        if !mine || !it.picked.is_empty() || matches!(it.state.as_str(), "done" | "dropped") {
            continue;
        }
        it.next = said.iter().filter(|(i, _)| *i == id).map(|(_, n)| n.clone()).collect();
        fx.items.push(id);
    }
}

/// Session `sid` reported your pick, made in words in its chat (PICKED: lines, #864): each item it holds (or leads the
/// Desk of) is picked as that option's Pick would, what you asked for besides going with what follows. Read after
/// this turn's IF PICKED: lines, so those count. One it can't pick (picked already, dropped) comes back to it saying why.
pub(crate) fn picked_said(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    let lead = st.desk.lead_of(sid);
    let mut back = Vec::new();
    for line in once::lines(st, sid, "picked", text) {
        let Line::Picked { id, option, extras } = line else { continue };
        let id = st.desk.canon(&id);
        let Some(it) = st.desk.item(&id) else {
            back.push(format!("PICKED: not done: #{id} isn't an item on any Desk."));
            continue;
        };
        let mine = it.holder.as_ref().is_some_and(|h| h.is(sid)) || lead.as_ref() == Some(&it.project);
        if !mine {
            back.push(format!("PICKED: not done: #{id} isn't yours. Only its holder or its Desk lead reports a pick on it."));
            continue;
        }
        if let Err(why) = crate::desk::hub::turn::pick::pick_into(st, &id, &option, &extras, now, fx) {
            back.push(format!("PICKED: not done on #{id}: {why}."));
        }
    }
    if !back.is_empty() {
        fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), back.join("\n")), crate::sessions::Kind::Answer));
    }
}

/// Session `sid` said where items' designs are (DESIGNS: #id <link>): each item of its project gets that link, a newer
/// one replacing the last (designs moved).
pub(crate) fn designs_said(st: &mut Store, sid: &str, text: &str, fx: &mut Effects) {
    let Some(project) = st.sessions.get(sid).map(|s| s.project.clone()).filter(|p| !p.is_empty()).or_else(|| st.desk.lead_of(sid)) else { return };
    let scopes = st.desk.scopes(sid, &project);
    for line in parse::lines(text) {
        let Line::Designs { id, url } = line else { continue };
        let id = st.desk.canon(&id);
        let Some(it) = st.desk.item_mut(&id).filter(|i| scopes.contains(&i.project) && i.designs != url) else { continue };
        it.designs = url;
        fx.items.push(id);
    }
}

/// Session `sid` said its plan for an item (PLAN: #id | …, #2088): only for an item it holds (or its crew does), kept
/// with when and its name; the plan it replaces goes to `plans_was`.
pub(crate) fn plan_said(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    for line in parse::lines(text) {
        let Line::Plan { id, text } = line else { continue };
        let id = st.desk.canon(&id);
        let held = |i: &&mut DeskItem| i.holder.as_ref().is_some_and(|h| h.is(sid));
        let name = st.sessions.get(sid).map(shown_name).filter(|n| !n.is_empty());
        let Some(it) = st.desk.item_mut(&id).filter(held) else { continue };
        // A crew member's plan, said through its lead's session, goes by the member's name.
        let crew = it.holder.as_ref().filter(|h| h.kind == "crew").map(|h| h.name.clone());
        let by = crew.or(name).or_else(|| it.holder.as_ref().map(|h| h.name.clone())).unwrap_or_default();
        if it.plan_is(&text, &by, now) {
            it.updated = secs(now);
            fx.items.push(id);
        }
    }
}

/// Session `sid` said where its item's app answers (PREVIEW: #id <ports>, #1484): only for an item it holds, and only
/// while that item is open; its ports replace the last ones (none: it stopped).
pub(crate) fn preview_said(st: &mut Store, sid: &str, text: &str, fx: &mut Effects) {
    for line in parse::lines(text) {
        let Line::Preview { id, ports } = line else { continue };
        let id = st.desk.canon(&id);
        let open = |i: &&mut DeskItem| i.holder.as_ref().is_some_and(|h| h.is(sid)) && !matches!(i.state.as_str(), "done" | "dropped");
        let Some(it) = st.desk.item_mut(&id).filter(open).filter(|i| i.preview != ports) else { continue };
        it.preview = ports;
        fx.items.push(id);
    }
}

/// Session `sid` (not a lead) wrote TO LEAD: lines (#474): each goes to the lead of its item's Desk, as from it and
/// that item, on whichever Desk that is (#714). Without #<id>, the item it's on (the one it holds that changed last);
/// holding none, its one Desk. An item no Desk has, or words with no Desk to go to, come back to it saying why.
pub(crate) fn to_lead_said(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    let wants: Vec<(Option<String>, String)> = parse::lines(text).into_iter().filter_map(|l| if let Line::ToLead { id, text } = l { Some((id, text)) } else { None }).collect();
    if wants.is_empty() || st.desk.lead_of(sid).is_some() {
        return;
    }
    let Some((project, name)) = st.sessions.get(sid).map(|s| (s.project.clone(), shown_name(s))) else { return };
    let scopes = st.desk.scopes(sid, &project);
    let held = |i: &&DeskItem| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid));
    let on = st.desk.items.iter().filter(held).max_by_key(|i| (i.state == "working", i.updated)).map(|i| i.id.clone());
    let mut back = Vec::new();
    for (id, words) in wants {
        let id = id.map(|i| st.desk.canon(&i)).or_else(|| on.clone());
        let it = id.as_deref().and_then(|i| st.desk.item(i));
        let message = match (&id, it) {
            // An item on any Desk (#714): to that Desk's lead.
            (Some(_), Some(it)) => (
                it.project.clone(),
                crate::desk::relay_words(&name, Some((&it.id, &it.title)), &words),
            ),
            (Some(i), _) => {
                back.push(format!("TO LEAD: not sent: #{i} isn't an item on any Desk. Name one you're on, or leave the # out."));
                continue;
            }
            (None, _) if scopes.len() == 1 => (scopes[0].clone(), crate::desk::relay_words(&name, None, &words)),
            (None, _) => {
                back.push("TO LEAD: not sent: you hold no item and aren't on one Desk. Add #<id> for the item it's about.".into());
                continue;
            }
        };
        // Sent once (#1172): this turn read again (it stopped again with no new prompt) doesn't send it again.
        if !sent_once(st, sid, &format!("to lead|{}|{}", id.as_deref().unwrap_or(""), words.trim())) {
            continue;
        }
        // A note on another Desk's item (#1123): a band on that Desk till you dismiss it, and in its Activity.
        if let (Some(i), false) = (id.as_deref(), scopes.contains(&message.0)) {
            let from = scopes.iter().find(|d| st.desk.lead.contains_key(*d) || st.desk.spaces.contains_key(*d)).cloned().unwrap_or_default();
            let b = crate::desk::tell::note_band(st, &from, &project, &name, sid, &message.0, i, &words, now, fx);
            let said = format!("Note from {} on #{i}: {}", crate::desk::tell::sender_words(&b), words.trim());
            crate::desk::hub::turn::route::decide_call(st, &message.0, Some(i.to_string()), &name, sid, (&said, "", true), false, now, fx);
        }
        // Kept as a band both chats draw (#1172): on its way, then delivered to the lead it reached.
        let from = scopes.iter().find(|d| st.desk.lead.contains_key(*d) || st.desk.spaces.contains_key(*d)).cloned().unwrap_or_default();
        let band = crate::desk::tell::lead_band(st, &from, &name, sid, &message.0, id.as_deref(), &words, now, fx);
        // An answer to what the lead asked it while answering you (#1624): it carries your question back.
        if let Some(i) = id.as_deref() {
            crate::desk::hub::turn::for_you::answer_back(st, i, &message.1);
        }
        fx.to_lead.push((message.0, sid.to_string(), message.1, words, band));
    }
    if !back.is_empty() {
        fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), back.join("\n")), crate::sessions::Kind::Answer));
    }
}

/// The lines any session's turn may say, lead or not: DESIGNS:, PREVIEW: (#1484, its holder's), PLAN: (#2088, its holder's), IF PICKED: (#543), PICKED: (#864) and TO LEAD:.
pub(crate) fn any_session_said(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    designs_said(st, sid, text, fx);
    preview_said(st, sid, text, fx);
    plan_said(st, sid, text, now, fx);
    next_said(st, sid, text, fx);
    picked_said(st, sid, text, now, fx);
    crate::desk::hub::turn::pick_explain::pick_explained(st, sid, text, fx);
    to_lead_said(st, sid, text, now, fx);
    crate::desk::hub::turn::peer::peer_said(st, sid, text, now, fx);
}

/// A turn's words as a reply keeps them: the Desk's own lines left out, cut to `SAID_CHARS`.
pub(crate) fn said_words(text: &str) -> String {
    let words: Vec<&str> = text.lines().filter(|l| !desk_line_start(l)).collect();
    let words = words.join("\n").trim().to_string();
    match words.char_indices().nth(crate::desk::model::SAID_CHARS) {
        Some((cut, _)) => format!("{}…", words[..cut].trim_end()),
        None => words,
    }
}

/// A holder ended a turn at work on items `on`, saying `text` (in parts, `turn`): its words kept on each as a reply
/// on its Thread, marked done for one its DONE line names. What a Stop hook made it write after its answer is kept
/// apart, folded under the reply (#310); a turn no hook sent back is its words whole.
pub(crate) fn replied(st: &mut Store, sid: &str, text: &str, turn: &[crate::model::TurnPart], on: &[String], now: u64, fx: &mut Effects) {
    use crate::desk::model::{Said, SAID_KEPT};
    let part = |hooked: bool| turn.iter().filter(|p| p.hooked == hooked).map(|p| p.text.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    let (words, after) = if turn.iter().any(|p| p.hooked) { (said_words(&part(false)), said_words(&part(true))) } else { (said_words(text), String::new()) };
    // Nothing before the hook (a turn that was all follow-up): what it wrote is the reply.
    let (words, after) = if words.is_empty() { (after, String::new()) } else { (words, after) };
    let done: Vec<String> = parse::lines(text).into_iter().filter_map(|l| if let Line::Done { ids } = l { Some(ids) } else { None }).flatten().map(|i| st.desk.canon(&i)).collect();
    let last = last_message(turn, &words);
    for id in on {
        let Some(it) = st.desk.item_mut(id) else { continue };
        // Its answer is here (#2098): the box shows it, not "not in yet". A DONE with no words of its own is an
        // answer too, an empty one: nothing more is coming.
        if it.answer_due && (!words.is_empty() || done.contains(id)) {
            it.answer_due = false;
            fx.items.push(id.clone());
        }
        // A new answer's options are its own: what followed each option of an older one goes, and this turn's IF
        // PICKED: lines (read after this, `next_said`) put back any it offers.
        if done.contains(id) && !it.next.is_empty() && it.picked.is_empty() {
            it.next.clear();
            fx.items.push(id.clone());
        }
        if words.is_empty() {
            continue;
        }
        let by = it.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default();
        // The same turn's words again, with more after them (a turn that ended on a usage limit is told twice): one
        // reply, the longer words.
        let again = it.said.last_mut().filter(|s| s.by == by && words.starts_with(s.text.trim_end_matches('…')));
        if let Some(s) = again {
            s.text = words.clone();
            s.after = after.clone();
            s.last = last.clone();
            s.at = now;
            s.done |= done.contains(id);
            s.sid = sid.to_string();
            fx.said.push(id.clone());
            continue;
        }
        it.said.push(Said { at: now, by, text: words.clone(), after: after.clone(), last: last.clone(), done: done.contains(id), sid: sid.to_string() });
        let over = it.said.len().saturating_sub(SAID_KEPT);
        it.said.drain(..over);
        fx.said.push(id.clone());
    }
}

/// A turn's last message (#1584), as a reply keeps it: the last part written before any Stop hook sent it back with
/// words of its own left, when the turn said more than that (`words`, the reply whole); else "" (the reply is it).
fn last_message(turn: &[crate::model::TurnPart], words: &str) -> String {
    let last = turn.iter().rev().filter(|p| !p.hooked).map(|p| said_words(&p.text)).find(|t| !t.is_empty()).unwrap_or_default();
    if last == words.trim() { String::new() } else { last }
}

/// Items finishing or to check whose newest answer is from before their last DONE's round (#2098: until then, a turn
/// that said DONE after the item was sent back mid-turn kept no answer, as #2095's three didn't): that DONE's words
/// taken from its holder's thread when it still has them, else the item marked as waiting for its answer, so nothing
/// shows the older round's as this one's, each saved. Run as the Desk is loaded, its sessions' threads restored.
pub(crate) fn mend_answers(st: &mut Store) {
    use crate::desk::model::{Said, SAID_KEPT};
    let stale = |i: &DeskItem| {
        let [.., before, _] = i.checks.as_slice() else { return false };
        matches!(i.state.as_str(), "finishing" | "to_check") && !i.answer_due && i.said.last().is_some_and(|s| s.at <= before.at)
    };
    let ids: Vec<String> = st.desk.items.iter().filter(|i| stale(i)).map(|i| i.id.clone()).collect();
    for id in &ids {
        let Some(it) = st.desk.item(id) else { continue };
        let (since, sid, by) = (it.checks[it.checks.len() - 2].at, it.holder.as_ref().map(|h| h.sid.clone()).unwrap_or_default(), it.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default());
        let names = |text: &str| parse::lines(text).into_iter().any(|l| matches!(l, Line::Done { ids } if ids.iter().any(|i| st.desk.canon(i) == *id)));
        let found = st.sessions.get(&sid).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent" && e.at_ms > since && names(&e.text))).map(|e| (e.at_ms, said_words(&e.text)));
        let Some(it) = st.desk.item_mut(id) else { continue };
        match found.filter(|(_, words)| !words.is_empty()) {
            Some((at, text)) => {
                // Its thread keeps the turn whole, not its parts: the whole turn is the answer (`last` empty).
                it.said.push(Said { at, by, text, after: String::new(), last: String::new(), done: true, sid });
                let over = it.said.len().saturating_sub(SAID_KEPT);
                it.said.drain(..over);
            }
            None => it.answer_due = true,
        }
        crate::db::desk_put_item(it);
    }
}

/// The items session `sid`'s turn saying `text` is a reply on: `on` (at work with it, the one it's on), and each item
/// its DONE lines name that it holds, open (not done or dropped). A DONE's turn is that item's answer (#2098) whatever
/// happened to the item as it worked: sent back meanwhile by you or the lead (so it isn't counted at work for this
/// turn's stall), or already finishing or to check.
pub(crate) fn answered_on(st: &Store, sid: &str, text: &str, on: &[String]) -> Vec<String> {
    let mut out: Vec<String> = on.to_vec();
    for line in parse::lines(text) {
        let Line::Done { ids } = line else { continue };
        for id in ids.iter().map(|i| st.desk.canon(i)) {
            let held = st.desk.item(&id).is_some_and(|i| !matches!(i.state.as_str(), "done" | "dropped") && i.holder.as_ref().is_some_and(|h| h.is(sid)));
            if held && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// How a session on an item adds one that's truly separate (said after an ITEM: line Cue didn't add).
const SEPARATE_ITEM_WORDS: &str = "Only something truly separate from it is a new item, with why in one line: ITEM: <bug|feature|task> | <title> | you'll see: <what the user sees when it's done, plain words, an item never a card> | done when: <the check> | why: <how it's separate>";

/// Holder `sid` said `text` at its turn's end: items it says are done go to you to check (and what was queued after
/// them starts), and (unless it's the lead, whose DECIDED lines are the lead's) its DECIDED lines are decisions on
/// the item it holds.
pub(crate) fn holder_said(st: &mut Store, sid: &str, text: &str, decided: bool, now: u64, fx: &mut Effects) {
    // Its crew or background agents still at work: not done yet, whatever it says. The item stays at work; a DONE
    // said meanwhile is held, and acted on once they've finished (`held_done`), so it needn't be said again (#393).
    let finished = if crate::desk::hub::stall::stall::still_at_it(st, sid) {
        let held = |i: &DeskItem| i.holder.as_ref().is_some_and(|h| h.is(sid)) && matches!(i.state.as_str(), "working" | "queued");
        let names_held = parse::lines(text).into_iter().any(|l| matches!(l, Line::Done { ref ids } if ids.iter().any(|id| st.desk.item(&st.desk.canon(id)).is_some_and(held))));
        if names_held {
            st.desk.run.done_held.insert(sid.to_string(), text.to_string());
        }
        // A CHECK for an item already finishing or to check still counts (#526); one with a held DONE waits with it.
        checks(st, sid, text, now, fx);
        None
    } else {
        dones(st, sid, text, now, fx)
    };
    after_dones(st, sid, text, decided, finished, now, fx);
}

/// Holder `sid`'s turn that said DONE while its crew or background agents were at work (`done_held`): once they've
/// finished, that DONE goes ahead (what it named still at work with it goes to you to check). Before then, nothing.
pub(crate) fn held_done(st: &mut Store, sid: &str, now: u64, fx: &mut Effects) {
    if !st.desk.run.done_held.contains_key(sid) || crate::desk::hub::stall::stall::still_at_it(st, sid) {
        return;
    }
    let Some(text) = st.desk.run.done_held.remove(sid) else { return };
    dones(st, sid, &text, now, fx);
}

/// The items holder `sid`'s DONE lines in `text` name go to you to check: the last one, if any.
fn dones(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let mut finished: Option<String> = None;
    let mut said_done: Vec<String> = Vec::new();
    let here = st.sessions.get(sid).is_some_and(|s| s.origin.machine.is_empty());
    for line in parse::lines(text) {
        let Line::Done { ids } = line else { continue };
        for said in ids {
            let id = st.desk.canon(&said);
            // At work, or finishing and stopped on a question (a word in it, a conflict, a failed build): finishing
            // (again), its commit made a moment later (desk/hub/landing/finish.rs), and what waits on it started once it is.
            // Or waiting for its branch on another machine: a DONE naming its new commit is tried at once (#596).
            let waits = |i: &DeskItem| i.remote.as_ref().is_some_and(|r| !r.wait.is_empty());
            let again = |i: &DeskItem| i.state == "finishing" && (i.finish.as_ref().is_some_and(|f| !f.question.is_empty()) || waits(i));
            // Finishing already, its work on another machine, and this DONE names a newer commit there (#1877): kept,
            // so its landing (which checks the branch there first, went_on.rs) fetches and lands that commit.
            let held = |i: &DeskItem| i.state == "finishing" && i.holder.as_ref().is_some_and(|h| h.is(sid)) && !again(i);
            if let Some(r) = st.desk.item_mut(&id).filter(|i| held(i)).and_then(|i| i.remote.as_mut()) {
                if let Some(names) = parse::done_names(text, &said).filter(|(_, c)| !c.is_empty()) {
                    (r.said_branch, r.said_commit) = names;
                }
            }
            // The commit it names, or a DONE again after the item landed or closed (#2103): never left behind unsaid.
            if let Some(i) = st.desk.item_mut(&id).filter(|i| i.state != "dropped" && i.holder.as_ref().is_some_and(|h| h.is(sid))) {
                crate::desk::hub::landing::late::heard(i, text, &said);
                fx.items.push(id.clone());
                fx.late.push(id.clone());
            }
            let Some(it) = st.desk.item_mut(&id).filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid)) && (matches!(i.state.as_str(), "working" | "queued") || again(i))) else { continue };
            it.made = parse::made_in(text, here);
            // Files it changed for an item that said it changes nothing go into the project (#2101).
            if crate::desk::hub::landing::no_code::said_land(text, &said) {
                (it.no_code.land, it.no_code.names, it.mocks_only) = (true, parse::done_names(text, &said), false);
            }
            // Work on another machine: the branch and commit its DONE names are the ones Cue lands (#596).
            if let Some(r) = it.remote.as_mut() {
                (r.said_branch, r.said_commit) = parse::done_names(text, &said).unwrap_or_default();
            }
            let by = if it.crew.is_empty() { it.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default() } else { it.crew.clone() };
            begin_finishing(it, by, now);
            fx.checked.push(id.clone());
            fx.items.push(id.clone());
            crate::desk::hub::lead::feed::finished(st, &id, "said", now);
            said_done.push(id.clone());
            finished = Some(id);
        }
    }
    // How each lands, worked out once now and saved on it (#1333): a change to the Desk's settings from here on is
    // for items that finish afterwards.
    for id in &said_done {
        crate::desk::hub::answer::save_on(st, id, now);
    }
    checks(st, sid, text, now, fx);
    for id in said_done {
        check_back(st, sid, &id, fx);
    }
    finished
}

/// Item `it` from work to finishing (its commit, then the landing line), as a DONE sends it: its holder's, or the
/// lead's LAND (#1882). `by`: who finished it, on its new check round.
pub(crate) fn begin_finishing(it: &mut DeskItem, by: String, now: u64) {
    it.checks.push(crate::desk::model::DeskCheck { at: now, by, ..Default::default() });
    it.state = "finishing".into();
    // A new DONE: last round's CHECK line is gone; this turn's (`checks`, after) is the one shown (#526).
    (it.paused, it.asks, it.check, it.check_back) = (None, None, None, false);
    it.finish = Some(crate::desk::hub::landing::finish::begun(now, it.finish.as_ref()));
    // The lead's LAND FIRST while it was at work (#1397): it lands next, as one moved up in the line does.
    if it.land_next > 0 {
        if let Some(f) = it.finish.as_mut() {
            f.first = it.land_next;
        }
        it.land_next = 0;
    }
    it.after = None;
    it.updated = secs(now);
}

/// Item `id`'s holder `sid` just said DONE (#668): its check line comes back to it once when it gave no steps, or its
/// words aren't plain (Desk words, code names); else nothing. A CHECK said after that is kept as it is.
fn check_back(st: &mut Store, sid: &str, id: &str, fx: &mut Effects) {
    let Some(it) = st.desk.item_mut(id).filter(|i| !i.check_back) else { return };
    let Some(words) = crate::desk::check_back_words(id, it.check.as_ref()) else { return };
    it.check_back = true;
    fx.items.push(id.to_string());
    fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), words), crate::sessions::Kind::FollowUp));
}

/// Holder `sid`'s CHECK lines in `text` (#526): what you check on an item it said DONE for, in this turn or before,
/// kept on it (the last one said wins). One for an item it doesn't hold, or that isn't done by it yet, does nothing.
fn checks(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    for line in parse::lines(text) {
        let Line::Check { id, kind, text, steps } = line else { continue };
        let id = st.desk.canon(&id);
        let Some(it) = st.desk.item_mut(&id).filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid)) && matches!(i.state.as_str(), "finishing" | "to_check")) else { continue };
        let [at, act, expect] = <[String; 3]>::try_from(steps).unwrap_or_default();
        let check = Some(crate::desk::model::Check { kind, text, at, act, expect });
        if it.check != check {
            it.check = check;
            it.updated = secs(now);
            fx.items.push(id);
        }
    }
}

/// Its DECIDED lines, as decisions on the item it's at (`finished`: the one this turn said DONE for).
fn after_dones(st: &mut Store, sid: &str, text: &str, decided: bool, finished: Option<String>, now: u64, fx: &mut Effects) {
    let calls = if decided { once::calls(st, sid, text) } else { return };
    if calls.is_empty() {
        return;
    }
    // The item it's at: the one this turn said DONE (not the next, which that just started), else the one it holds
    // that changed last, at work before done.
    let held = |i: &&DeskItem| i.holder.as_ref().is_some_and(|h| h.is(sid)) && i.state != "done";
    let at = |i: &&DeskItem| finished.as_ref().map_or(i.state == "working", |f| &i.id == f);
    let Some((id, project, by)) = st.desk.items.iter().filter(held).max_by_key(|i| (at(i), i.updated)).map(|i| (i.id.clone(), i.project.clone(), i.holder.as_ref().map(|h| if h.sid == sid { h.name.clone() } else { String::new() }).unwrap_or_default())) else { return };
    let by = if by.is_empty() { st.sessions.get(sid).map(shown_name).unwrap_or_default() } else { by };
    for (what, why, minor) in calls {
        decide_call(st, &project, Some(id.clone()), &by, sid, (&what, &why, minor), false, now, fx);
    }
}

/// An item's kind as kept: "bug" | "feature" | "task", or "" (one you added: the lead says what it is as it routes
/// it); anything else is a task.
pub(crate) fn kind_of(kind: &str) -> &str {
    if matches!(kind, "bug" | "feature" | "task" | "") { kind } else { "task" }
}

pub(crate) fn new_item(st: &Store, project: &str, kind: &str, title: &str, done_when: &str, from: &str, now: u64) -> DeskItem {
    let kind = kind_of(kind);
    DeskItem {
        id: st.desk.new_id(),
        project: project.into(),
        kind: kind.into(),
        title: title.trim().into(),
        done_when: done_when.trim().into(),
        state: "new".into(),
        created: secs(now),
        updated: secs(now),
        from: from.into(),
        ..Default::default()
    }
}

/// The words that start one of the Desk's lines, the one list of them: the window hides each from the lead's chat by
/// its own copy (ui/core/md.js MD_DESK_WORDS), which a test keeps the same as this one. DECIDED is read in any case.
pub(crate) const DESK_WORDS: &[&str] = &[
    "ITEM", "ROUTE", "ASK", "DONE", "NOT DONE", "CHECK", "CONTEXT", "DESIGNS", "IF PICKED", "PICKED", "TITLE", "SEE", "SPLIT", "CUT", "MERGE", "NOTE", "FEATURE", "CLOSE", "LOOKS RIGHT", "TAKE COPY",
    "LAND FIRST", "LAND", "COPY FIRST", "START", "PARK", "HOLD", "UNHOLD", "TELL DESK", "TELL DESKS", "FINDING", "DISAGREE", "UNPARK", "DROP", "PAUSE", "RESUME", "ANSWER", "PASS", "LANDS", "TO LEAD",
    "COPY", "LOOP", "MOVE", "SHOW", "INSTALL", "RUN AGAIN", "PREVIEW", "ASK ITEM", "REPLY ITEM", "CHOICE", "RENAME", "STOP", "PUT BACK", "ABOUT", "PLAN",
];

/// Whether `line` starts as one of the Desk's lines would (DESK_WORDS, or DECIDED:), after list marks and bold: a cheap
/// look before parsing.
pub(crate) fn desk_line_start(line: &str) -> bool {
    let l = parse::unmarked(line.trim().trim_start_matches('`')).trim_start_matches('`');
    let Some((word, _)) = l.split_once(':') else { return false };
    let word = word.trim_end_matches(['*', '`']).trim();
    DESK_WORDS.contains(&word) || word.eq_ignore_ascii_case("DECIDED")
}

#[cfg(test)]
mod desk_words_tests {
    /// The window's list of Desk words (what the lead's chat hides) is this one: a word added here and not there fails.
    #[test]
    fn the_window_hides_every_word_the_hub_reads() {
        let js = include_str!("../../../../../ui/core/md.js");
        let at = js.find("const MD_DESK_WORDS = new Set([").expect("MD_DESK_WORDS in ui/core/md.js");
        let rest = &js[at..];
        let list = &rest[rest.find('[').unwrap() + 1..rest.find(']').unwrap()];
        let mut ui: Vec<&str> = list.split(',').map(|w| w.trim().trim_matches('"')).filter(|w| !w.is_empty()).collect();
        let mut hub = super::DESK_WORDS.to_vec();
        ui.sort_unstable();
        hub.sort_unstable();
        assert_eq!(ui, hub, "ui/core/md.js MD_DESK_WORDS and heard.rs DESK_WORDS differ");
    }
}
