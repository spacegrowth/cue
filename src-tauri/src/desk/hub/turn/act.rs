//! What you do to a Desk item from the window (desk/hub/core/desk.rs): add, give, act on it (looks right, reopen,
//! send back, start now, put before, pick an option, drop) and undo.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskDecision, DeskItem, Holder, KeptTree};
use crate::desk::hub::core::members::join;
use crate::desk::hub::core::desk::{Effects, NewStart, at_work, holder_of, rule_of, secs};
use crate::desk::hub::turn::route::{decide, give, hand_on, let_go, release, release_kept, send_step, start_released};
use crate::desk::hub::turn::heard::new_item;
// Picking an option lives in pick.rs; kept reachable here, where the rest of the Desk looks for it.
pub(crate) use crate::desk::hub::turn::pick::{letter_of, pick, pick_letters};

/// What you did to item `id` ("looks_right" | "reopen" | "send_back" | "start_now" | "put_before" | "hold" | "pause" |
/// "resume" | "drop"), in the store.
fn act_on(st: &mut Store, id: &str, act: &str, text: &str, now: u64) -> Result<Effects, String> {
    // ⌘↵ in an item's box (#861): a note as any other, but it goes now, mid-turn, as a session's ⌘↵ does.
    let at_once = act == "note_now";
    let act = if at_once { "note" } else { act };
    let mut fx = act_on_with(st, id, act, text, now)?;
    if at_once {
        let to: Vec<String> = fx.sends.iter().map(|(to, _, _)| to.clone()).collect();
        fx.now.extend(to);
    }
    Ok(fx)
}

fn act_on_with(st: &mut Store, id: &str, act: &str, text: &str, now: u64) -> Result<Effects, String> {
    // What you did, for the lead's picture: read first, as a drop removes the item.
    // Words on its page (a note) to check or done that ask something are a question (#475): said to the lead as such
    // (#567). Any other note is a note, never a Send back (#584).
    let said = match st.desk.item(id).filter(|i| act == "note" && i.holder.is_some()) {
        Some(i) if crate::desk::hub::turn::asked::is_question(text) && asks_it(i) => "ask",
        _ => act,
    };
    let did = crate::desk::hub::lead::feed::you_did(st, id, said, text);
    let mut fx = acted_on(st, id, act, text, now)?;
    if let Some((project, words)) = did.filter(|(p, _)| st.desk.lead_sid(p).is_some()) {
        crate::desk::feed::add(&mut st.desk.feed, &project, id, crate::desk::feed::ChangeKind::YouDid, words, &now.to_string(), now);
    }
    // Anything you did to it but write to its lead answers what its holder asked you (#475). Park doesn't (#1782): the
    // question is still there when Start brings it back.
    if !matches!(act, "retry" | "wrote_lead" | "park" | "hold") &&st.desk.item_mut(id).and_then(|i| i.asks.take()).is_some() {
        fx.items.push(id.to_string());
    }
    Ok(fx)
}

fn acted_on(st: &mut Store, id: &str, act: &str, text: &str, now: u64) -> Result<Effects, String> {
    if act == "pick" {
        return pick(st, id, text, now);
    }
    let mut fx = Effects::default();
    // A note from its page (#437): to whoever holds it, at any stage. To check, it stays to check (#584: "ok testing
    // now" isn't a Send back); only Send back reopens it. With nobody holding it, the window sends it to the lead.
    // A question there (#475) isn't a Send back: its holder answers it, and the item stays where it was unless that
    // answer changes its code.
    // A quick phrase clicked on its page (#488, "Go ahead", "Commit"): a note to its holder at any stage, never a Send
    // back, so the item stays to check.
    let phrase = act == "phrase";
    let act = if phrase { "note" } else { act };
    let question = act == "note" && crate::desk::hub::turn::asked::is_question(text);
    // Sent back or asked while its install is under way (#1420): that install finishes first; your words are done
    // once it's over (finish.rs `desk_back_after_install`).
    if (act == "send_back" || question) && !text.trim().is_empty() && st.desk.item(id).is_some_and(|i| i.holder.is_some() && crate::desk::hub::landing::install_back::install_going(i)) {
        return after_install(st, id, act, text, now);
    }
    if question && st.desk.item(id).is_some_and(|i| asks_it(i) && i.holder.is_some()) {
        return crate::desk::hub::turn::asked::ask(st, id, text, now);
    }
    if act == "retry" {
        return crate::desk::hub::turn::resend::retry(st, id, text, now);
    }
    // Parked (#385, #391, #1727): Park puts an item in any state there; Start on a held one puts it back where it was.
    let held = st.desk.item(id).is_some_and(|i| i.state == "held");
    // "park" (#391); "hold", its first name, still works.
    let act = if act == "park" { "hold" } else { act };
    if act == "hold" || (act == "start_now" && held) {
        park(st, id, act, text, now, &mut fx)?;
        return Ok(fx);
    }
    let stamp = apply(st, id, act, text, now, &mut fx)?;
    if !stamp {
        return Ok(fx);
    }
    if let Some(it) = st.desk.item_mut(id) {
        it.updated = secs(now);
    }
    fx.items.push(id.to_string());
    Ok(fx)
}

/// Whether your question on item `it` puts it to work answering it, back where it was if no code changes (#475): to
/// check, done, or only waiting for an install that hasn't started (#1420).
fn asks_it(it: &DeskItem) -> bool {
    matches!(it.state.as_str(), "to_check" | "done") || crate::desk::hub::landing::install_back::waits_to_install(it)
}

/// Your Send back or question (`act`, `text`) on item `id` while its install is under way (#1420): kept on it, done
/// once that install is over; the item as it is till then.
fn after_install(st: &mut Store, id: &str, act: &str, text: &str, now: u64) -> Result<Effects, String> {
    let mut fx = Effects::default();
    let it = item_of(st, id)?;
    it.back_after_install = Some((act.to_string(), text.trim().to_string()));
    it.updated = secs(now);
    let project = it.project.clone();
    let what = if act == "send_back" { "goes back to work" } else { "goes to its session" };
    you_wrote(st, &project, id, crate::desk::your_words(text).0.trim(), &format!("{what} once its install is done"), now, &mut fx);
    fx.items.push(id.to_string());
    Ok(fx)
}

/// Act `act` (as `acted_on` settled it) done on item `id`: whether the item is stamped as changed afterwards.
fn apply(st: &mut Store, id: &str, act: &str, text: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let busy = st.desk.item(id).and_then(|i| i.holder.as_ref()).filter(|h| at_work(st, h)).map(|h| h.name.clone());
    // Picked, but its build item dropped since: it can be undone, and picked again.
    let build_gone = st.desk.item(id).is_some_and(|i| !i.built_as.is_empty() && st.desk.item(&i.built_as).is_none());
    let pr_open = crate::desk::hub::landing::pr::pr_open(st, id, act);
    let rule = st.desk.item(id).map(|i| rule_of(st, &i.project)).unwrap_or_default();
    let holder = st.desk.item(id).ok_or("no such item")?.holder.clone();
    // Whether the item is stamped as changed afterwards: the acts that answer at once say false.
    let stamp = match act {
        "looks_right" => looks_right(st, id, now, fx)?,
        "skip_install" => skip_install(st, id, holder, now, fx)?,
        "reopen" => reopen(st, id, build_gone, now, fx)?,
        "send_back" => send_back(st, id, holder, text, &pr_open, now, fx)?,
        "note" => note_to_holder(st, id, holder, text, now, fx)?,
        "start_now" => start_now(st, id, holder, busy, &rule, now, fx)?,
        "wrote_lead" | "wrote_holder" => wrote(st, id, act, holder, text, now, fx)?,
        "put_before" => {
            put_before(st, id, now, fx)?;
            true
        }
        "reorder" => {
            reorder(st, id, text, fx)?;
            false
        }
        "drop" => drop_item(st, id, &pr_open, now, fx),
        // Pause and Resume in its ⋯ menu (#982): the lead's PAUSE: / RESUME: on it, as yours.
        "pause" | "resume" => {
            pause_or_resume(st, id, act, now, fx)?;
            false
        }
        _ => return Err(format!("unknown act: {act}")),
    };
    Ok(stamp)
}

/// Item `id`, to change: an act's own step finds it again, as `acted_on` found it.
fn item_of<'a>(st: &'a mut Store, id: &str) -> Result<&'a mut DeskItem, String> {
    st.desk.item_mut(id).ok_or_else(|| "no such item".to_string())
}

/// Pause on an item at work, or Resume on a paused one, from its ⋯ menu (#982): the same per-item pause as the lead's
/// PAUSE: / RESUME: lines (desk/hub/stall/unstick.rs): its holder stops at a clean point and keeps it and its copy;
/// Resume tells it to carry on. Paused this way, its why is `YOU_PAUSED_WHY`. What can't be done says why, without
/// the lead's "#id not paused:" start.
fn pause_or_resume(st: &mut Store, id: &str, act: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let project = st.desk.item(id).ok_or("no such item")?.project.clone();
    let by = crate::desk::hub::turn::route::By { name: "You", sid: "" };
    let why = if act == "pause" { YOU_PAUSED_WHY } else { "" };
    crate::desk::hub::stall::unstick::unstick(st, &project, &by, act, id, "", why, now, fx).map_err(|e| e.split_once(": ").map_or(e.clone(), |(_, w)| w.to_string()))
}

/// Why an item you paused from its ⋯ menu is paused (#982; ui/desk/away.js DESK_YOU_PAUSED_WHY).
pub(crate) const YOU_PAUSED_WHY: &str = "you paused it";

/// Park (`hold`) item `id`, in any state (#1727), or Start on a parked one: back where it was as it was parked.
fn park(st: &mut Store, id: &str, act: &str, text: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let project = st.desk.item(id).ok_or("no such item")?.project.clone();
    let (words, whom) = if act == "hold" {
        let done = crate::desk::hub::stall::park::hold(st, "You", id, text, now, fx).map_err(|e| e.split_once(": ").map_or(e.clone(), |(_, w)| w.to_string()))?;
        if done.starts_with("Parking") { ("Park", "its landing stops at its next safe point, then it's parked") } else { ("Parked it", "nothing starts it till you press Start") }
    } else {
        let back = st.desk.item(id).map_or("", crate::desk::hub::stall::park::back_words);
        crate::desk::hub::stall::park::unhold(st, id, now, fx)?;
        ("Start", if back.starts_with("it's new") { "no longer parked: queued as a new item" } else { back })
    };
    you_wrote(st, &project, id, words, whom, now, fx);
    Ok(())
}

/// Item `id` is no longer done or landed (Undo, Reopen, Send back): those its Looks right or landing let go wait for
/// it again, while none has started (no holder yet, #576). Those started stay on its list, for a later Send back.
fn hold_released(st: &mut Store, id: &str, now: u64, fx: &mut Effects) {
    let Some(ids) = st.desk.item_mut(id).map(|i| std::mem::take(&mut i.released)) else { return };
    let mut kept = vec![];
    for w in ids {
        let Some(it) = st.desk.item_mut(&w).filter(|i| i.holder.is_none() && i.state == "queued" && i.after.is_none()) else {
            kept.push(w);
            continue;
        };
        it.after = Some(id.to_string());
        it.updated = secs(now);
        fx.items.push(w);
    }
    if let Some(i) = st.desk.item_mut(id) {
        i.released = kept;
    }
    fx.items.push(id.to_string());
}

/// Item `id` sent back with your `words`: each item its landing or Looks right let go that's at work now gets a note
/// (on its own Steps) to bring the fix in once it's on main (#808).
fn tell_released(st: &mut Store, id: &str, words: &str, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item(id) else { return };
    let title = it.title.clone();
    let at: Vec<(String, String, Holder)> = it
        .released
        .iter()
        .filter_map(|w| st.desk.item(w))
        .filter(|w| matches!(w.state.as_str(), "working" | "needs_you" | "finishing"))
        .filter_map(|w| w.holder.clone().map(|h| (w.id.clone(), w.project.clone(), h)))
        .collect();
    let said = crate::desk::your_words(words).0.trim().to_string();
    for (w, project, h) in at {
        let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        let message = format!(
            "{crew}Note from Cue on Desk item #{w}: #{id} ({title}), which #{w} started after, was sent back for a fix: \"{said}\". Your work may build on what changes. Once #{id}'s fix is on main, rebase #{w}'s work on main to take it in, and check yours still holds."
        );
        decide(st, &project, Some(w.clone()), "Cue", "", &format!("#{id} was sent back: rebase on its fix once it's on main"), &format!("note to {}", h.name), now, fx);
        if let Some(step) = st.desk.decisions.last_mut() {
            step.undo = "none".into();
        }
        send_step(st, &w, h.to(), message, now, fx);
    }
}

fn looks_right(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let it = item_of(st, id)?;
    it.state = "done".into();
    it.after = None;
    it.close_on_check = false;
    it.done_at = Some(secs(now));
    crate::desk::hub::landing::left_over::let_go_closed(it, fx);
    release_kept(st, id, now, fx);
    Ok(true)
}

// Skip install (#490): landed on main and waiting for its install, it's done now with no install of its
// own. Its work stays on main, so the next install (whatever starts it) has it; its holder is told.
fn skip_install(st: &mut Store, id: &str, holder: Option<Holder>, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let it = item_of(st, id)?;
    if !(it.state == "finishing" && it.finish.as_ref().is_some_and(|f| f.step == "queued")) {
        return Err("It isn't waiting for an install".into());
    }
    if let Some(f) = it.finish.as_mut() {
        (f.step, f.at, f.now, f.question, f.wait) = ("checked".into(), now, false, String::new(), String::new());
    }
    (it.state, it.after, it.close_on_check, it.done_at) = ("done".into(), None, false, Some(secs(now)));
    crate::desk::hub::landing::left_over::let_go_closed(it, fx);
    let (title, project) = (it.title.clone(), it.project.clone());
    release_kept(st, id, now, fx);
    you_wrote(st, &project, id, "Skip", "closed without an install", now, fx);
    if let Some(h) = holder {
        let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        let message = format!("{crew}Desk item #{id} ({title}) is done: closed without an install, none is needed for it. Its work stays on main and goes into the next install. Nothing more to do on it.");
        send_step(st, id, h.to(), message, now, fx);
    }
    Ok(true)
}

// Undo on a done item: back to waiting on you, nothing in the work touched (a commit made stays; one still
// waiting isn't made).
fn reopen(st: &mut Store, id: &str, build_gone: bool, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let it = item_of(st, id)?;
    if it.state != "done" {
        return Err("It isn't done: nothing to undo".into());
    }
    // Done by your pick: what it filed carries it on.
    if !it.picked.is_empty() && !build_gone {
        return Err(format!("Option {} is picked: it's being built as #{}", it.picked, it.built_as));
    }
    (it.picked, it.built_as) = (String::new(), String::new());
    (it.state, it.done_at, it.commit_wait) = ("to_check".into(), None, None);
    // Still landed where waiting items start then (#808): those it let go keep going.
    if !let_go(st, id) {
        hold_released(st, id, now, fx);
    }
    Ok(true)
}

/// Where Send back, or Reopen on a done item, takes item `id` (#577): back to `h`, the session that held it, unless it's
/// closed. Err: why not, in words for its page and the fresh session ("cue-268 is closed"). A done item whose session
/// has moved on to another item queues for it (#576, `send_back`).
fn back_to(st: &Store, h: &Holder) -> Result<(), String> {
    match st.sessions.get(h.to()) {
        None => Err(format!("{} is closed", h.name)),
        Some(_) => Ok(()),
    }
}

/// Send back (or Reopen on a done item): item `id` is at work again on what you said isn't right, with whoever can
/// take it: its session once it's free, a fresh session, or its own session now.
fn send_back(st: &mut Store, id: &str, holder: Option<Holder>, text: &str, pr_open: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let h = holder.ok_or("nobody holds it yet")?;
    let words = text.trim().to_string();
    let done = can_send_back(st, id, &words)?;
    // What its Looks right or landing let go (#808): those at work told to take its fix in once it's on main, those
    // not started yet waiting for it again.
    if done || !item_of(st, id)?.released.is_empty() {
        tell_released(st, id, &words, now, fx);
        hold_released(st, id, now, fx);
    }
    let gone = back_to(st, &h).err().filter(|_| item_of(st, id).is_ok_and(|i| i.tree.is_none()));
    // Done, and its session has moved on to another item (one item per session, #576): it waits for that session.
    let busy = crate::desk::hub::turn::queue::busy_with(st, &h, id).filter(|_| done && gone.is_none() && item_of(st, id).is_ok_and(|i| i.tree.is_none()));
    let again = at_work_again(item_of(st, id)?, done, &words);
    // Reopen pressed on a closed item's page (#955): no words yet, they follow in its chat once it's back.
    let words = if words.is_empty() { REOPEN_NO_WORDS.to_string() } else { words };
    let back = Back { id, h: &h, words: &words, done, again, pr_open };
    if let Some(x) = busy {
        next_once_free(st, &back, &x, now, fx)?;
    } else if let Some(why) = gone {
        to_fresh_session(st, &back, &why, now, fx)?;
    } else {
        back_to_same(st, &back, now, fx)?;
    }
    Ok(true)
}

/// What its session is told when a done item is reopened with no words (#955): they come next, in its chat.
const REOPEN_NO_WORDS: &str = "nothing said yet: the user reopened it from its page and writes what to change next, in this chat. Wait for that message before changing anything.";

/// A Send back on its way: the item, whom it goes back from, your words, whether it was done, the words for its
/// cleared IF PICKED: lines (`again`) and for its open pull request (`pr_open`).
struct Back<'a> {
    id: &'a str,
    h: &'a Holder,
    words: &'a str,
    done: bool,
    again: &'static str,
    pr_open: &'a str,
}

impl Back<'_> {
    /// What it says on its Steps: "reopened" for a done item, else "sent back".
    fn did(&self) -> &'static str {
        if self.done { "reopened" } else { "sent back" }
    }

    /// Your words as the Desk's Activity shows them: "Reopen" when you pressed it with none (#955).
    fn said(&self) -> String {
        if self.words == REOPEN_NO_WORDS { "Reopen".into() } else { crate::desk::your_words(self.words).0.trim().to_string() }
    }

    /// "For your teammate X: " when it goes to a teammate, else nothing.
    fn crew(&self) -> String {
        if self.h.kind == "crew" { format!("For your teammate {}: ", self.h.name) } else { String::new() }
    }
}

/// Whether item `id` can be sent back with `words`: some words said, and not done by a pick still being built. Ok:
/// whether it was done (a Reopen).
fn can_send_back(st: &mut Store, id: &str, words: &str) -> Result<bool, String> {
    let done = item_of(st, id)?.state == "done";
    // A done item reopens with one press (#955): what to change is written in its chat after.
    if words.is_empty() && !done {
        let what = if done { "Reopen" } else { "Send back" };
        return Err(format!("Say what isn't right first: type it in the box, then {what}"));
    }
    // Done by your pick: what it filed carries it on, as for Undo (`reopen`).
    let built = st.desk.item(id).map(|i| i.built_as.clone()).filter(|b| st.desk.item(b).is_some());
    if let Some(b) = built.filter(|_| done) {
        return Err(format!("Option {} is picked: it's being built as #{b}", item_of(st, id)?.picked));
    }
    Ok(done)
}

/// Item `it` at work again: no longer done or finishing, its IF PICKED: lines cleared, and your `words` kept on the
/// DONE they answer. The words that tell its session those lines are cleared ("" when it had none).
fn at_work_again(it: &mut DeskItem, done: bool, words: &str) -> &'static str {
    if done {
        (it.picked, it.built_as, it.commit_wait) = (String::new(), String::new(), None);
    }
    let unseen = it.state == "finishing";
    (it.state, it.done_at, it.finish, it.close_on_check, it.check) = ("working".into(), None, None, false, None);
    crate::desk::hub::landing::try_first::at_work_again(it);
    // Sent back while its holder answered your question on it (#721): that answer's end no longer puts it back to check.
    it.asked = None;
    // What follows each option was said for the round being redone (#619): it goes, and the redone round's ask names its own.
    let again = if it.next.is_empty() { "" } else { "\nThe IF PICKED: lines you gave were for the options being redone, so they're cleared: when you ask for a pick again, give them again for the options you ask about." };
    it.mark_reopened_unseen(unseen);
    it.next.clear();
    // Kept on the DONE it answers, so its card says why (the pictures, added by ipc desk_item_act, counted).
    if let Some(c) = it.checks.last_mut() {
        let (why, pics) = crate::desk::your_words(words);
        (c.back, c.back_pics, c.back_by) = (why.trim().to_string(), pics.len(), "You".into());
    }
    again
}

/// Its session is at work on item `x`: it's next for that session once it's free, told then; a fresh session's
/// hand-off if it stays busy 20 minutes.
fn next_once_free(st: &mut Store, b: &Back, x: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let (id, h, crew) = (b.id, b.h, b.crew());
    let it = item_of(st, id)?;
    let (title, project) = (it.title.clone(), it.project.clone());
    let message = format!("{crew}Desk item #{id} ({title}) isn't done (you said it looks right, and now it's reopened): {}\nIts fixes stay in #{id}; don't add new items for them. Say DONE: #{id} when it is.{}\n{}{}", crate::desk::with_your_pictures(b.words), b.again, crate::desk::check_words(id), b.pr_open);
    let hand = reopen_handoff(it, h, &format!("{} is at work on #{x}", h.name), b.words, "the user's");
    it.sent_back_from(h, &h.name, &b.said(), now);
    (it.moved_from, it.reopen_note, it.back_message) = (Some(h.clone()), hand, message);
    (it.holder, it.state, it.after, it.next_for, it.queued_at) = (None, "queued".into(), None, Some(h.clone()), now);
    it.crew.clear();
    you_wrote(st, &project, id, &b.said(), &format!("{}: next for {} once it's free (at work on #{x})", b.did(), h.name), now, fx);
    Ok(())
}

/// Its session can't take it back (`why`): a fresh one does, with a hand-off (#577).
fn to_fresh_session(st: &mut Store, b: &Back, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let (id, h, did) = (b.id, b.h, b.did());
    let it = item_of(st, id)?;
    let project = it.project.clone();
    let hand = reopen_handoff(it, h, why, b.words, "the user's");
    it.sent_back_from(h, "", &b.said(), now);
    (it.moved_from, it.reopen_note) = (Some(h.clone()), hand);
    (it.holder, it.state, it.after) = (None, "new".into(), None);
    it.crew.clear();
    you_wrote(st, &project, id, &b.said(), &format!("{did} for a fresh session: {why}"), now, fx);
    let why = format!("{did} from the Desk; {why}, so a fresh session takes it");
    fx.starts.push(NewStart { project, id: id.into(), why, by: "You".into(), by_sid: String::new() });
    Ok(())
}

/// Back to the session that held it, sent your words now.
fn back_to_same(st: &mut Store, b: &Back, now: u64, fx: &mut Effects) -> Result<(), String> {
    let (id, h, crew) = (b.id, b.h, b.crew());
    let it = item_of(st, id)?;
    let (title, project) = (it.title.clone(), it.project.clone());
    // Back to the same session after it moved on: a new stint, so its page shows this part of its chat too (#575).
    if b.done { it.held_by(&h.sid, now) }
    it.moved("sent_back", &h.name, &h.name, &b.said(), now);
    you_wrote(st, &project, id, &b.said(), &format!("{} to {}", b.did(), h.name), now, fx);
    // Your pictures go as pictures (desk_send_out), not as paths in its words (#541).
    let words = crate::desk::with_your_pictures(b.words);
    let was = if b.done { " (you said it looks right, and now it's reopened)" } else { "" };
    let message = format!("{crew}Desk item #{id} ({title}) isn't done{was}: {words}\nIts fixes stay in #{id}; don't add new items for them. Say DONE: #{id} when it is.{}\n{}{}", b.again, crate::desk::check_words(id), b.pr_open);
    fx.backs.push((id.to_string(), message.clone()));
    send_step(st, id, h.to(), message, now, fx);
    Ok(())
}

/// What a fresh session taking item `it` back from `h` (closed, or busy: `why`) is told first (#577): what the item
/// was, who did it and what's on main, its files, and your words. Its holder's note or last reply follow
/// (route.rs `handoff_words`). `whose`: whose words they are ("the user's", or the lead's when it sent it back, #784).
pub(crate) fn reopen_handoff(it: &DeskItem, h: &Holder, why: &str, words: &str, whose: &str) -> String {
    let id = &it.id;
    let mut out = format!("Hand-off: #{id} was done by {} and is reopened; {why}, so it's yours now.", h.name);
    let commits: Vec<&str> = it.commit_in.iter().map(|(_, c)| c.as_str()).chain(it.commit.split_whitespace()).collect();
    let mut seen = Vec::new();
    for c in commits {
        if !seen.contains(&c) {
            seen.push(c);
        }
    }
    if !seen.is_empty() {
        out.push_str(&format!(" Its work so far is on main: {} (git show them first).", seen.join(", ")));
    }
    let files = it.checks.last().map(|c| c.files.as_slice()).filter(|f| !f.is_empty()).unwrap_or(&it.files);
    if !files.is_empty() {
        let shown: Vec<&str> = files.iter().take(12).map(String::as_str).collect();
        out.push_str(&format!(" Its files: {}{}.", shown.join(", "), if files.len() > 12 { ", …" } else { "" }));
    }
    let said = crate::desk::with_your_pictures(words);
    out.push_str(&format!("\nWhat isn't right, in {whose} words: {said}"));
    out
}

// A note from its page to whoever holds it (#437), at any stage (to check too, #584: it stays to check): noted on
// it first, then sent as about the item ("About #12 (…): …"), kept in Cue while that session works, and how
// it went kept on its step, so the page says when it didn't go and offers Retry.
fn note_to_holder(st: &mut Store, id: &str, holder: Option<Holder>, text: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let words = text.trim().to_string();
    if words.is_empty() {
        return Err("nothing written".into());
    }
    // Nobody holds it yet (#1260): kept on it, waiting, for whoever takes it.
    if holder.is_none() && keeps_yours(item_of(st, id)?) {
        return keep_yours(st, id, &words, now, fx);
    }
    let it = item_of(st, id)?;
    let h = holder.filter(|_| !matches!(it.state.as_str(), "done" | "dropped")).ok_or("nobody holds it: it goes to the lead")?;
    // Its holder asked you something as its turn ended: the answer goes where that ask came from.
    let ask = it.ask.as_ref().and_then(|a| a.get("sid")).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
    let to = ask.unwrap_or_else(|| h.to().to_string());
    let mate = if h.kind == "crew" { format!(", for {}", h.name) } else { String::new() };
    let mut message = format!("About #{id} ({}){mate}: {}", it.title, crate::desk::with_your_pictures(&words));
    // To check, it stays so (#584), unless its holder says your words leave more to do (#627).
    if it.state == "to_check" {
        message.push_str(&format!("\n{}", crate::desk::not_done_words(id)));
    }
    let project = it.project.clone();
    you_wrote(st, &project, id, crate::desk::your_words(&words).0.trim(), &format!("to {}", h.name), now, fx);
    send_step(st, id, &to, message, now, fx);
    fx.items.push(id.to_string());
    Ok(false)
}

/// Whether what you type into item `it`'s chat while nobody holds it is kept for whoever takes it (#1260): not once
/// it's closed, nor while it waits on your answer to the lead (that goes to the lead).
pub(crate) fn keeps_yours(it: &DeskItem) -> bool {
    it.holder.is_none() && !matches!(it.state.as_str(), "done" | "dropped" | "needs_you")
}

/// Your words in item `id`'s chat, nobody holding it (#1260): a step on its Thread marked waiting, kept on the item,
/// and sent to the first session that takes it (route.rs `deliver_kept_notes`, `deliver_yours`).
fn keep_yours(st: &mut Store, id: &str, words: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let project = item_of(st, id)?.project.clone();
    you_wrote(st, &project, id, crate::desk::your_words(words).0.trim(), "to whoever takes it", now, fx);
    let step = st.desk.decisions.last_mut().map(|d| {
        d.delivery = Some(crate::desk::model::DeskDelivery { session_id: String::new(), text: words.to_string(), at_ms: now, went: "waiting".into() });
        d.id.clone()
    }).unwrap_or_default();
    let it = item_of(st, id)?;
    it.notes_waiting.push(crate::desk::model::KeptNote { from: project, by_name: "You".into(), by_sid: String::new(), words: words.to_string(), step });
    fx.items.push(id.to_string());
    Ok(false)
}

/// Your note `n`, kept on item `id` while nobody held it (#1260), sent now to the session that took it, as a note from
/// its chat goes ("About #12 (…): …"), on the step that said it was waiting.
pub(crate) fn deliver_yours(st: &mut Store, id: &str, n: &crate::desk::model::KeptNote, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item(id) else { return };
    let Some(h) = it.holder.clone() else { return };
    let mate = if h.kind == "crew" { format!(", for {}", h.name) } else { String::new() };
    let message = format!("About #{id} ({}){mate}: {}", it.title, crate::desk::with_your_pictures(&n.words));
    let (to, project) = (h.to().to_string(), it.project.clone());
    let Some(step) = st.desk.decisions.iter_mut().find(|d| d.id == n.step) else {
        // Its step is gone (aged off the Thread): a new one, so it still goes.
        you_wrote(st, &project, id, crate::desk::your_words(&n.words).0.trim(), &format!("to {}", h.name), now, fx);
        send_step(st, id, &to, message, now, fx);
        return;
    };
    step.why = format!("to {}", h.name);
    step.delivery = Some(crate::desk::model::DeskDelivery { session_id: to.clone(), text: message.clone(), at_ms: now, went: "sending".into() });
    fx.went.push((step.id.clone(), to.clone(), id.to_string()));
    fx.decisions.push(step.id.clone());
    fx.sends.push(crate::desk::hub::core::desk::kinded((to, message), crate::sessions::Kind::Note));
}

fn start_now(st: &mut Store, id: &str, holder: Option<Holder>, busy: Option<String>, rule: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    // Next for a session (#576): it starts there if that one's free, else in a fresh session with a hand-off.
    // Never past the limit on items at once (#712): you raise it first (Start now's warning), or it waits its turn.
    if let Some(f) = st.desk.item(id).and_then(|i| crate::desk::hub::landing::remote_item::start_full(st, i)) {
        return Err(crate::desk::hub::landing::remote_item::start_full_words(&f));
    }
    let project = item_of(st, id)?.project.clone();
    if holder.is_none() && crate::desk::hub::turn::queue::start_next_now(st, &project, id, "", ("You", ""), now, fx) {
        you_wrote(st, &project, id, "Start now", "without waiting", now, fx);
        return Ok(true);
    }
    let it = item_of(st, id)?;
    // Waiting for a free copy (#401), its holder's (sent back, or given out with all copies in use): one is free now
    // (none free is refused above, #712), and it starts in it, with its words and your Send back's. Not past the
    // count as the lead's START goes: should that copy be taken meanwhile, it waits for the next.
    if it.state == "queued" && it.tree_wait && holder.is_some() {
        (it.after, it.tree_wait, it.state) = (None, false, "working".into());
        it.tree_wait_repo.clear();
        let words = crate::desk::handed_words(it, "", rule);
        let (to, project) = (holder.as_ref().map(|h| h.to().to_string()).unwrap_or_default(), it.project.clone());
        fx.sends.push(crate::desk::hub::core::desk::kinded((to, words), crate::sessions::Kind::Brief));
        you_wrote(st, &project, id, "Start now", "without waiting for a free working folder", now, fx);
    // Nobody holds it yet: a new session of its project takes it (desk_start_new).
    } else if holder.is_none() {
        // Tried again: "couldn't start" goes until this try says how it went.
        it.start_failed.clear();
        it.after = None;
        let s = NewStart { project: it.project.clone(), id: id.into(), why: String::new(), by: "You".into(), by_sid: String::new() };
        fx.starts.push(s);
    // Queued after another item, for its holder: it starts now with that holder, handed the item as a
    // release would (it never began, so it isn't a Resume); the item it waited on is left as it is.
    } else if it.state == "queued" && holder.is_some() {
        (it.after, it.state) = (None, "working".into());
        let words = crate::desk::handed_words(it, "", rule);
        let (to, project) = (holder.as_ref().map(|h| h.to().to_string()).unwrap_or_default(), it.project.clone());
        fx.sends.push(crate::desk::hub::core::desk::kinded((to, words), crate::sessions::Kind::Brief));
        you_wrote(st, &project, id, "Start now", "without waiting for the item ahead", now, fx);
    } else {
        resume(st, id, holder, busy, now, fx)?;
    }
    Ok(true)
}

// Resume (an item at work whose holder isn't on it: cut off by a crash, a quit, or a turn that ended short of
// DONE): its holder's own session is woken to pick up where it left off (#375), not handed the item afresh.
fn resume(st: &mut Store, id: &str, holder: Option<Holder>, busy: Option<String>, now: u64, fx: &mut Effects) -> Result<(), String> {
    let it = item_of(st, id)?;
    let h = holder.ok_or("nobody holds it yet")?;
    if let Some(name) = busy.filter(|_| it.state == "working") {
        return Err(format!("{name} is at work on it now"));
    }
    it.after = None;
    it.state = "working".into();
    it.restart = format!("Resume: waking {}", h.name);
    it.check = None;
    let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
    let words = format!("{crew}Desk item #{id} ({}): you stopped before it was done. Pick up where you left off.\nSay DONE: #{id} on a line of its own when it's done.\n{}", it.title, crate::desk::check_words(id));
    let project = it.project.clone();
    you_wrote(st, &project, id, "Resume", &format!("to {}", h.name), now, fx);
    fx.restarts.push((id.to_string(), h.to().to_string(), h.name.clone()));
    fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), words), crate::sessions::Kind::Route));
    Ok(())
}

// What you wrote on its page, to its lead or its holder (sent by the window): one of its Steps, with whom it
// went to. Nothing else about it changes (nor `updated`: it isn't news to you).
fn wrote(st: &mut Store, id: &str, act: &str, holder: Option<Holder>, text: &str, now: u64, fx: &mut Effects) -> Result<bool, String> {
    let it = item_of(st, id)?;
    let words = text.trim().to_string();
    if words.is_empty() {
        return Err("nothing written".into());
    }
    let project = it.project.clone();
    // To its holder, about an item at work: the turn it ended on before your note is no longer what it waits
    // on (#419). A stall (a question, a stop) counts from here, so it leaves Waiting on you for at work while
    // your note waits to go in or is read; a turn that ends on it after that is new.
    if act == "wrote_holder" && it.state == "working" {
        if let Some(sid) = holder.as_ref().filter(|h| h.kind != "crew").map(|h| h.sid.clone()) {
            st.desk.run.sent_at.insert(id.to_string(), (sid, now));
        }
    }
    let to = if act == "wrote_lead" { st.desk.lead.get(&project).map(|l| l.name.clone()) } else { holder.map(|h| h.name) };
    you_wrote(st, &project, id, &words, &to.map_or(String::new(), |n| format!("to {n}")), now, fx);
    Ok(false)
}

/// Item `id` dropped by its lead as you asked (DROP, desk/hub/stall/unstick.rs, #544): as your Drop does it.
pub(crate) fn drop_as_asked(st: &mut Store, id: &str, now: u64, fx: &mut Effects) {
    let pr_open = crate::desk::hub::landing::pr::pr_open(st, id, "drop");
    drop_item(st, id, &pr_open, now, fx);
}

fn drop_item(st: &mut Store, id: &str, pr_open: &str, now: u64, fx: &mut Effects) -> bool {
    let gone = st.desk.items.iter().position(|i| i.id == id).map(|p| st.desk.items.remove(p));
    if let Some(h) = gone.as_ref().and_then(|g| g.holder.as_ref().filter(|_| g.state == "working")) {
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{id} was dropped: stop work on it.")), crate::sessions::Kind::Route));
    }
    // Queued for a session that hasn't started it: off its list, so it never does (#544).
    if let Some((h, title)) = gone.as_ref().and_then(|g| g.holder.as_ref().filter(|_| g.state == "queued").map(|h| (h, &g.title))) {
        let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("{who}Desk item #{id} ({title}) was dropped: it's off your list. Don't start it.")), crate::sessions::Kind::Route));
    }
    // What a pick filed: once none of it is left, the picked item is no longer picked, so it can be picked again.
    let built = gone.as_ref().map(|g| g.builds.clone()).filter(|b| !b.is_empty());
    let other = built.as_deref().and_then(|b| st.desk.items.iter().find(|i| i.builds == b).map(|i| i.id.clone()));
    if let (Some(o), Some(m)) = (other, built.as_deref().and_then(|b| st.desk.item_mut(b)).filter(|m| m.built_as == id)) {
        m.built_as = o;
    }
    if let Some(m) = built.as_deref().and_then(|b| st.desk.item_mut(b)).filter(|m| m.built_as == id) {
        let (project, mid, option) = (m.project.clone(), m.id.clone(), std::mem::take(&mut m.picked));
        (m.built_as, m.updated) = (String::new(), secs(now));
        fx.items.push(mid.clone());
        you_wrote(st, &project, &mid, &format!("Dropped #{id}, the build of option {option}"), "it can be picked again", now, fx);
    }
    if let Some(g) = gone.as_ref().filter(|_| !pr_open.is_empty()) {
        let project = g.project.clone();
        you_wrote(st, &project, id, &format!("Dropped #{id}.{pr_open}"), "", now, fx);
    }
    // What waited on it waits on what it waited on, or starts now.
    let ahead = gone.as_ref().and_then(|g| g.after.clone());
    fx.trees_gone.extend(gone.filter(|g| g.tree.is_some() || g.kept_copy.is_some()));
    fx.dropped.push(id.to_string());
    hand_on(st, id, ahead.as_deref(), now, fx);
    false
}

/// Your words about item `id`, as one of its Steps (`whom`: where they went), by you: nothing to undo.
pub(crate) fn you_wrote(st: &mut Store, project: &str, id: &str, words: &str, whom: &str, now: u64, fx: &mut Effects) {
    decide(st, project, Some(id.to_string()), "You", "", words, whom, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
    }
}

/// Your drag in the Queued list (#387): `order`, the queued items' ids top first as the list now shows them (`id`, the
/// one you moved, among them). Each takes its place (`queue_order`), unless one would sit above the item it waits
/// on: then nothing moves, and why says so in plain words. Not news to anyone: `updated` stays.
fn reorder(st: &mut Store, id: &str, order: &str, fx: &mut Effects) -> Result<(), String> {
    let ids: Vec<&str> = order.split([' ', ',', '\n']).map(|x| x.trim().trim_start_matches('#')).filter(|x| !x.is_empty()).collect();
    let project = st.desk.item(id).ok_or("no such item")?.project.clone();
    if !ids.contains(&id) {
        return Err(format!("#{id} isn't in that order"));
    }
    for x in &ids {
        let it = st.desk.item(x).ok_or_else(|| format!("#{x} isn't an item any more"))?;
        if it.project != project {
            return Err(format!("#{x} is on another Desk"));
        }
        // Running ones keep their place: only what hasn't started moves.
        if !matches!(it.state.as_str(), "new" | "queued") {
            return Err(format!("#{x} has started, so it can't move"));
        }
    }
    for (k, x) in ids.iter().enumerate() {
        let Some(on) = st.desk.item(x).and_then(|i| i.after.clone()) else { continue };
        if ids[k + 1..].contains(&on.as_str()) {
            return Err(format!("#{x} waits on #{on}, so it can't go above it"));
        }
    }
    for (k, x) in ids.iter().enumerate() {
        if let Some(it) = st.desk.item_mut(x) {
            it.queue_order = Some(k as u32 + 1);
            fx.items.push(x.to_string());
        }
    }
    Ok(())
}

/// Where a queued item stands in its Desk's queue (#387): those you placed first, in your order, then the rest oldest
/// first.
pub(crate) fn queue_key(i: &DeskItem) -> (u32, u64) {
    (i.queue_order.unwrap_or(u32::MAX), i.created)
}

/// Item `id` put before the one it waits on, in the queue: it takes that one's place (starting now when that one
/// waited on nothing), that one waits on it, and what waited on `id` waits on that one instead.
fn put_before(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let (other, why) = st.desk.item(id).and_then(|it| it.after.clone().map(|a| (a, it.after_why.clone()))).ok_or("it isn't waiting on another item")?;
    let rule = st.desk.item(id).map(|i| rule_of(st, &i.project)).unwrap_or_default();
    let lead = st.desk.item(id).and_then(|i| st.desk.lead.get(&i.project)).cloned();
    // What that one waits on, if it hasn't had Looks right yet (#576): this one waits on it in its place.
    let open = |a: &String| st.desk.item(a).is_some_and(|w| w.state != "done");
    let ahead = st.desk.item(&other).and_then(|o| o.after.clone()).filter(open);
    let o = st.desk.item_mut(&other).ok_or("the item it waited on is gone")?;
    if o.state == "working" && o.holder.is_some() {
        // Already at work: only stopping it would put this first.
        return Err("the item it waits on is already being worked on".into());
    }
    let mut place = None;
    if (o.holder.is_some() || o.state == "queued") && !matches!(o.state.as_str(), "finishing" | "to_check" | "done") {
        place = ahead.map(|a| (a, o.after_why.clone()));
        o.after = Some(id.to_string());
        o.after_why = why;
        o.state = "queued".into();
        o.updated = secs(now);
        // Those queued after `id` stay behind both.
        for w in st.desk.items.iter_mut().filter(|w| w.id != other && w.after.as_deref() == Some(id)) {
            w.after = Some(other.clone());
            w.updated = secs(now);
            fx.items.push(w.id.clone());
        }
    }
    fx.items.push(other);
    let it = st.desk.item_mut(id).ok_or("no such item")?;
    match place {
        Some((a, a_why)) => {
            it.after = Some(a);
            it.after_why = a_why;
            it.state = "queued".into();
        }
        None => {
            it.after = None;
            start_released(it, &rule, lead.as_ref(), now, fx);
        }
    }
    Ok(())
}

impl Hub {
    /// An item of yours on `project`'s Desk. Held by live session `holder` (of the project) when given: at work on
    /// it, and sent nothing (it's already its work). Else new, and the lead (if any) told of it to route, with
    /// others added within a moment in the same message.
    /// Pictures you attached are kept with the item (uploads.rs `save_kept`) and named to whoever takes it.
    pub(crate) fn desk_add_with(&self, project: &str, kind: &str, title: &str, see: &str, done_when: &str, holder: Option<&str>, images: &[crate::model::Upload]) -> Result<DeskItem, String> {
        if project.trim().is_empty() || title.trim().is_empty() {
            return Err("an item needs a project and a title".into());
        }
        let images: Vec<String> = crate::uploads::save_kept(images)?.into_iter().map(|s| s.path).collect();
        let it = self.write(|st| -> Result<(DeskItem, Effects), String> {
            if project.starts_with("desk-") && !st.desk.spaces.contains_key(project) { return Err("no such Desk".into()); }
            let mut it = new_item(st, project, kind, title, done_when, "you", now_ms());
            it.see = see.trim().into();
            it.images = images.clone();
            let mut fx = Effects { items: vec![it.id.clone()], ..Default::default() };
            match holder {
                Some(sid) => {
                    // Given by hand: you override one item per session (#576), so a busy session takes it as another item.
                    let h = holder_of(st, sid).ok_or("that session isn't open")?;
                    if st.sessions.get(sid).is_some_and(|s| s.project != st.desk.project_of(project)) {
                        return Err(format!("{} isn't a session of {}", h.name, st.desk.project_of(project)));
                    }
                    if st.desk.lead_of(sid).is_some_and(|id| id != project) {
                        return Err("that session runs another Desk".into());
                    }
                    it.holder = Some(h);
                    it.state = "working".into();
                    join(st, project, sid, &mut fx);
                }
                None if st.desk.lead_sid(project).is_some() => fx.news.push((project.to_string(), it.id.clone())),
                None => {}
            }
            st.desk.items.push(it.clone());
            Ok((it, fx))
        })?;
        self.desk_done(it.1);
        Ok(it.0)
    }

    /// The same with no pictures, as the tests add.
    #[cfg(test)]
    pub(crate) fn desk_add(&self, project: &str, kind: &str, title: &str, done_when: &str, holder: Option<&str>) -> Result<DeskItem, String> {
        self.desk_add_with(project, kind, title, "", done_when, holder, &[])
    }

    /// Pick up again (#608): dropped item `id` back on its Desk from its kept copy, new, for the lead to route (as an
    /// item you add). The copy, its branch and work as they were, goes back to it once its holder gets a working slot
    /// (desk/hub/landing/trees.rs); off the Kept copies list now.
    pub(crate) fn desk_kept_pickup(&self, id: &str) -> Result<DeskItem, String> {
        let now = now_ms();
        let fx = self.write(|st| -> Result<Effects, String> {
            let k = st.desk.kept.iter().find(|k| k.id == id).cloned().ok_or("no such kept copy")?;
            if st.desk.item(id).is_some() {
                return Err(format!("#{id} is on the Desk already"));
            }
            let was = k.item.as_deref().cloned().unwrap_or_default();
            let it = DeskItem {
                id: id.to_string(),
                project: k.project.clone(),
                kind: if was.kind.is_empty() { "task".into() } else { was.kind.clone() },
                title: if was.title.is_empty() { k.title.clone() } else { was.title.clone() },
                done_when: was.done_when.clone(),
                see: was.see.clone(),
                images: was.images.clone(),
                filed_from: was.filed_from.clone(),
                from: if was.from.is_empty() { "you".into() } else { was.from.clone() },
                created: if was.created == 0 { secs(now) } else { was.created },
                updated: secs(now),
                state: "new".into(),
                kept_copy: Some(KeptTree { item: None, ..k.clone() }),
                ..Default::default()
            };
            let mut fx = Effects { items: vec![id.to_string()], ..Default::default() };
            if st.desk.lead_sid(&k.project).is_some() {
                fx.news.push((k.project.clone(), id.to_string()));
            }
            st.desk.kept.retain(|x| x.id != id);
            st.desk.items.push(it);
            you_wrote(st, &k.project, id, &format!("Picked #{id} up again, with its kept copy (branch {})", k.branch), "to the lead to route", now, &mut fx);
            Ok(fx)
        })?;
        crate::db::desk_drop_kept(id);
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }

    /// You gave item `id` to session `sid`: see `give`. The item as it is now.
    pub(crate) fn desk_give(&self, id: &str, sid: &str) -> Result<DeskItem, String> {
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            give(st, id, sid, now, &mut fx).map(|_| fx)
        })?;
        // As shown once its sends are stamped (desk_done).
        self.desk_done(fx);
        let it = self.item_shown(id);
        it.ok_or_else(|| "no such item".into())
    }

    /// What you did to an item: "looks_right" (done), "send_back" (to its holder again, with `text`), "note" (your
    /// words to its holder, never a Send back, #584; "note_now": sent at once, mid-turn, #861), "phrase" (a quick phrase: a note, #488), "start_now"
    /// (not waiting on another any more), "put_before" (ahead of the item it waited on), "install_now" (its install
    /// starts without waiting, desk/hub/landing/finish.rs), "skip_install" (waiting to install, done now with no install of its own,
    /// #490), "rerun" (its landing run again: a plain retry, offered only when Cue
    /// can name nothing in its way, desk/hub/landing/finish.rs), "to_review" (landed, stopped after: to check as it is, #1127), "clear_land" (its leftover edits in the main folder, already on its
    /// branch, set back to main and its landing run again: desk/hub/landing/clear_land.rs, #659), what clears a wait (desk/hub/core/waits.rs): "cut" (no longer waits on
    /// item `text`), "drop", "start_on" (where its session starts: machine `text`, "" for this Mac, #597), "pause" / "resume" (an item at
    /// work stops at a clean point; a paused one carries on, as the lead's PAUSE: / RESUME:, #982), and "remove_kept" (a dropped item's kept copy deleted, desk/hub/landing/trees.rs: `id` is that item's).
    pub(crate) fn desk_item_act(&self, id: &str, act: &str, text: &str) -> Result<DeskItem, String> {
        match act {
            // Not done while changes on its own branch aren't on main (#448).
            "looks_right" if self.desk_waits_to_try(id) => return self.desk_try_approve(id),
            "looks_right" => {
                let n = self.desk_unlanded(id);
                if n > 0 {
                    return Err(format!("{}: they're still on its branch. Send it back so they land", crate::desk::hub::landing::unlanded::unlanded_words(n)));
                }
            }
            "install_now" => return self.desk_install_now(id),
            "rerun" => return self.desk_rerun_landing(id),
            // Landed, stopped after: to you to review as it is, not landed again (#1127).
            "to_review" => return self.desk_to_review(id),
            "clear_land" => return self.desk_clear_and_land(id),
            "clear_lock" => return self.desk_clear_lock(id),
            "pickup_kept" => return self.desk_kept_pickup(id),
            "start_on" => return self.desk_start_on(id, text),
            // Tell me when it lands, on its page or ⋯ (#1761); Tell me when it's done, its row's ⋯ or ⌘D, and the sign's Stop (#2089).
            "notify_on" | "notify_off" => return self.desk_notify_set(id, act == "notify_on"),
            "tell_done_on" | "tell_done_off" | "tell_done_stop" => return if act == "tell_done_stop" { self.desk_tell_stop(id) } else { self.desk_tell_pick(id, act == "tell_done_on") }.and_then(|_| self.item_shown(id).ok_or_else(|| "no such item".into())),
            // Dismiss on its Needs you row or its Ready to check box (#2072): only hidden.
            "dismiss_ask" | "dismiss_check" => return self.desk_dismiss(id, &act["dismiss_".len()..], text),
            // Cancel beside Send again (#1657, resend.rs).
            "cancel_msg" => return self.desk_cancel_msg(id, text),
            // Start now's warning answered yes (#712): its limit raised by one, then started, unless it started meanwhile.
            "start_now_raise" => return self.desk_start_now_raised(id),
            "remove_kept" => {
                self.desk_kept_remove(id)?;
                return Ok(DeskItem { id: id.to_string(), state: "dropped".into(), ..Default::default() });
            }
            "cut" => {
                self.desk_cut(id, text)?;
                let it = self.item_shown(id);
                return it.ok_or_else(|| "no such item".into());
            }
            _ => {}
        }
        // Its holder closed (idle past its Desk's limit, #1715): your words go to its own conversation, resumed.
        if matches!(act, "send_back" | "note" | "note_now" | "phrase") && !text.trim().is_empty() {
            self.desk_wake_holder(id);
        }
        let now = now_ms();
        let fx = self.write(|st| act_on(st, id, act, text, now))?;
        // As shown once its sends are stamped (desk_done).
        self.desk_done(fx);
        let it = self.item_shown(id);
        Ok(it.unwrap_or_else(|| DeskItem { id: id.to_string(), state: "dropped".into(), ..Default::default() }))
    }

    /// Start now after its warning (#712): the limit on items at once where it waits raised by one (Desk settings →
    /// Machines, as if set there), then started as Start now does. Started meanwhile (a folder came free), only that.
    fn desk_start_now_raised(&self, id: &str) -> Result<DeskItem, String> {
        let full = self.read(|st| st.desk.item(id).map(|i| (i.project.clone(), crate::desk::hub::landing::remote_item::start_full(st, i))));
        let (project, full) = full.ok_or("no such item")?;
        if let Some(f) = full {
            if f.n >= f.max {
                return Err(format!("{} already takes {} of this Desk's items at once, the most it can", f.on, f.n));
            }
            if f.machine.is_empty() {
                let folder = self.read(|st| crate::desk::hub::core::view::desk_folder(st, &project));
                let mut lands = crate::desk::lands::lands_known(&project, &folder).to_json();
                lands["at_once"] = serde_json::json!(f.n + 1);
                crate::desk::lands::save(&project, crate::desk::lands::place_of(&folder), &lands)?;
            } else {
                let n = std::collections::BTreeMap::from([(f.machine.clone(), f.n + 1)]);
                crate::desk::machine_pref::save_at_once(&project, &n)?;
            }
            self.changed();
        }
        let now = now_ms();
        let fx = self.write(|st| match st.desk.item(id).map(|i| i.state.as_str()) {
            Some("queued" | "new") => act_on(st, id, "start_now", "", now),
            _ => Ok(Effects::default()),
        })?;
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }

    /// Undo this: whoever made decision `id` is told to undo it (through the normal send path: kept in Cue while
    /// it's busy), and the decision is marked so. What Cue did.
    pub(crate) fn desk_undo(&self, id: &str) -> Result<String, String> {
        self.desk_undo_with(id, "")
    }

    /// Undo decision `id`, telling whoever made it the user's new `answer` (when given) to take instead.
    pub(crate) fn desk_undo_with(&self, id: &str, answer: &str) -> Result<String, String> {
        if let Some(r) = self.desk_undo_done_when(id) {
            return r;
        }
        // A session the lead added to the Desk (#1747): taken back off here.
        if let Some(r) = self.desk_undo_member(id) {
            return r;
        }
        // A notice Cue set from your words (#1761): taken off here.
        if let Some(r) = self.desk_undo_notify(id) {
            return r;
        }
        // A machine the lead added (#1641): put back here, nothing for the lead to do.
        if let Some(r) = self.desk_undo_change(id) {
            return r;
        }
        // The lead's LAND (#1882): back at work with its session, put back here.
        if let Some(r) = self.desk_undo_land(id) {
            return r;
        }
        let d = self.write(|st| -> Result<DeskDecision, String> {
            let d = st.desk.decisions.iter_mut().find(|d| d.id == id).ok_or("no such decision")?;
            match d.undo.as_str() {
                "can" => {}
                "asked" => return Err("already asked to undo it".into()),
                _ => return Err("this one can't be undone from here".into()),
            }
            d.undo = "asked".into();
            Ok(d.clone())
        })?;
        self.desk_done(Effects { decisions: vec![id.to_string()], ..Default::default() });
        let sent = self.tell(&d.sid, &crate::desk::undo_words_with(&d, answer), crate::sessions::Kind::Route);
        if sent.is_ok() {
            // A keep undone: Cue's own rule holds again for that session.
            self.write(|st| st.desk.run.keep.retain(|_, k| k.1 != d.id));
        }
        match sent {
            Ok(said) if crate::hub::team::kept(&said) => Ok(format!("Cue tells {} to undo this when its turn ends", d.by)),
            Ok(_) => Ok(format!("Asked {} to undo this", d.by)),
            Err(e) => {
                self.write(|st| st.desk.decisions.iter_mut().filter(|x| x.id == id).for_each(|x| x.undo = "can".into()));
                self.desk_done(Effects { decisions: vec![id.to_string()], ..Default::default() });
                Err(e)
            }
        }
    }
}
