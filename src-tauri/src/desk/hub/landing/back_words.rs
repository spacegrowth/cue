//! Your words on an item that waits for a free copy of its repository (split from trees.rs). They go to its session at
//! once (#567), told to change nothing till its copy is ready, and are kept on the item till then (`back_waiting`, #396).
//! Once it has its copy, that session gets only what never reached it (#2176: it got the same words twice, and could do
//! the work twice); another session that took the item meanwhile gets them whole.

use crate::desk::hub::core::desk::{kinded, Effects, DeskSend};
use crate::desk::hub::landing::tree_files::names_item;
use crate::desk::hub::landing::trees::in_line;
use crate::desk::hub::prelude::*;
use crate::desk::ItemTree;
use crate::sessions::Kind;

/// How `wait_words` begins and ends, around the repository's folder.
const WAITS: &str = "\nIt waits for a free copy of ";
const TILL: &str = ": every copy is in use. Don't change any files until Cue sends you where its copy is; reading, planning and answering now are fine.";

/// Said with an item's copy when its session has your words already: what to do there.
const HAS_THEM: &str = "You have the user's words on it already, sent when they sent it back: carry on with those now, in its copy.";

/// What a message on an item waiting for a free copy of `repo` ends with: wait for it before changing files.
pub(crate) fn wait_words(repo: &str) -> String {
    format!("{WAITS}{repo}{TILL}")
}

/// Item `id` just queued for a copy (`claim_tree` found none free), held by session `to`: the messages in `fx.sends`
/// that carry someone's words on it (your Send back or question, the lead's note: steps in `fx.went`) still go now
/// (#567), each told it waits for a copy, so nobody's words sit unseen in the line. Your words wake its lead too.
/// The messages that go, as they now read.
pub(super) fn words_now(st: &mut Store, fx: &mut Effects, id: &str, to: &str) -> Vec<String> {
    let Some(it) = st.desk.item(id) else { return Vec::new() };
    let (project, title, repo) = (it.project.clone(), it.title.clone(), it.tree_wait_repo.clone());
    let wait = wait_words(&repo);
    let steps: Vec<String> = fx.went.iter().filter(|(_, s, i)| s == to && i == id).map(|(step, ..)| step.clone()).collect();
    let mut now_ones = Vec::new();
    let mut yours = Vec::new();
    for d in st.desk.decisions.iter_mut().filter(|d| steps.contains(&d.id)) {
        let Some(del) = d.delivery.as_mut() else { continue };
        let Some((_, text, _)) = fx.sends.iter_mut().find(|(s, text, _)| s == to && *text == del.text) else { continue };
        if !text.contains(&wait) {
            text.push_str(&wait);
        }
        del.text = text.clone();
        now_ones.push(text.clone());
        if d.by == "You" {
            yours.push((d.id.clone(), d.why.clone(), d.text.clone()));
        }
    }
    for (step, why, words) in yours {
        let row = format!(
            "#{id} ({title}): the user's words, {why}: \"{}\". It waits for a free copy of {repo} (every copy is in use); Cue sent its holder the words now, told not to change files until its copy is ready. If it can't wait, free a copy or start it now.",
            words.trim()
        );
        if crate::desk::hub::lead::feed::note(st, &project, id, crate::desk::feed::ChangeKind::WordsWait, row, &step, now_ms()) {
            fx.items.push(id.to_string());
        }
    }
    now_ones
}

/// Message `m`, held for a paused Desk's Resume, as it goes: about an item its session waits for a copy with, it's told
/// to wait, as one sent at once is.
pub(crate) fn told_to_wait(st: &Store, mut m: DeskSend) -> DeskSend {
    let waits = st.desk.items.iter().find(|i| in_line(i) && i.holder.as_ref().is_some_and(|h| h.to() == m.0) && names_item(&m.1, &i.id));
    if let Some(wait) = waits.map(|i| wait_words(&i.tree_wait_repo)).filter(|w| !m.1.contains(w.as_str())) {
        m.1.push_str(&wait);
    }
    m
}

/// Message `text` as it was before `wait_words` was put on its end.
fn without_wait(text: &str) -> &str {
    text.strip_suffix(TILL).and_then(|t| t.rfind(WAITS).map(|at| &t[..at])).unwrap_or(text)
}

/// Your Send backs kept on an item, as it gets its copy.
#[derive(Default)]
struct Kept {
    /// Some reached its session already (or are on their way to it: kept for its turn's end, or a paused Desk's Resume).
    has_some: bool,
    /// Steps whose message never got there, sent again now: (step, message).
    again: Vec<(String, String)>,
    /// What no step carried to this session: Cue's reopening, or yours when another session holds the item now.
    rest: String,
}

/// The messages kept on item `id`, off it now that it's at work with session `to`, sorted by whether `to` has them.
/// None: none kept, or it waits still (queued), so they stay on it.
fn take_kept(st: &mut Store, id: &str, to: &str, now: u64) -> Option<Kept> {
    let it = st.desk.item_mut(id).filter(|i| i.state == "working" && !i.back_waiting.is_empty())?;
    let mut kept = Kept { rest: std::mem::take(&mut it.back_waiting), ..Default::default() };
    for d in st.desk.decisions.iter_mut().filter(|d| d.item_id.as_deref() == Some(id)) {
        let Some(del) = d.delivery.as_mut().filter(|del| del.session_id == to) else { continue };
        let whole = without_wait(&del.text).to_string();
        if whole.is_empty() || !kept.rest.contains(&whole) {
            continue;
        }
        kept.rest = kept.rest.replacen(&whole, "", 1);
        if del.went.starts_with("failed") {
            (del.text, del.went, del.at_ms) = (whole.clone(), "sending".into(), now);
            kept.again.push((d.id.clone(), whole));
        } else {
            kept.has_some = true;
        }
    }
    kept.rest = kept.rest.trim().to_string();
    Some(kept)
}

/// `words` at the end of the message on item `id` going to `to`, or as a message of their own.
fn add_to_its_message(sends: &mut Vec<DeskSend>, id: &str, to: &str, words: &str) {
    match sends.iter_mut().find(|(s, text, _)| *s == to && names_item(text, id)) {
        Some((_, text, _)) => {
            text.push_str("\n\n");
            text.push_str(words);
        }
        None => sends.push(kinded((to.to_string(), words.to_string()), Kind::Route)),
    }
}

impl Hub {
    /// Item `id` at work now (in a copy, or none needed), its message going to `to`: what was kept on it while it waited
    /// goes too, but never words that session has (#2176).
    pub(super) fn desk_tree_back(&self, fx: &mut Effects, id: &str, to: &str, claimed: &Option<Option<ItemTree>>) {
        if matches!(claimed, Some(None)) {
            return;
        }
        let now = now_ms();
        let Some(kept) = self.write(|st| take_kept(st, id, to, now)) else { return };
        if !kept.rest.is_empty() {
            add_to_its_message(&mut fx.sends, id, to, &kept.rest);
        }
        // Only on a message that goes anyway (its brief, or where its copy is, which follows): nothing to say alone.
        if kept.has_some && fx.sends.iter().any(|(s, text, _)| *s == to && names_item(text, id)) {
            add_to_its_message(&mut fx.sends, id, to, HAS_THEM);
        }
        // Yours still, on the step you sent it back with: its page no longer offers Send again.
        for (step, message) in kept.again {
            fx.went.push((step.clone(), to.to_string(), id.to_string()));
            fx.decisions.push(step);
            fx.sends.push(kinded((to.to_string(), message), Kind::Note));
        }
    }
}
