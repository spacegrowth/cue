//! An ITEM line said by any session (said.rs reads a lead's, heard.rs any other's): the item it files, or the one
//! there already, and what the session is told when it was there already (#1583).

use super::*;
// The lead's ABOUT, and an ITEM line with its `| about: …` (#2088): beside this file, read from said.rs's lead lines.
#[path = "about_said.rs"]
mod about_said;
pub(super) use about_said::line as about_line;

/// An ITEM: line said by session `by` (named `from`): a new item of `project`, or the one of that kind and title
/// not done yet, with you to check too (the line said again). The item's id, and whether it's new.
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_said(st: &mut Store, project: &str, kind: &str, title: &str, see: &str, done_when: &str, from: &str, now: u64, fx: &mut Effects) -> (String, bool) {
    let same_kind = kind_of(kind);
    let open = |i: &&DeskItem| i.project == project && i.kind == same_kind && i.state != "done" && i.title.trim().eq_ignore_ascii_case(title.trim());
    if let Some(open) = st.desk.items.iter().find(open) {
        return (open.id.clone(), false);
    }
    let mut it = new_item(st, project, kind, title, done_when, from, now);
    it.see = see.trim().into();
    let id = it.id.clone();
    fx.items.push(id.clone());
    st.desk.items.push(it);
    (id, true)
}

/// New item `id`, filed by lead `lsid` while its turn answered a message of yours (#1634): that message, your words
/// and pictures, kept on it (`filed_from`), so its page and its holder's chat start with what you asked and its brief
/// carries it. Nothing when the turn answers Cue's words, or the item has its message already.
pub(crate) fn link_your_message(st: &mut Store, lsid: &str, id: &str, now: u64) {
    if st.desk.item(id).is_none_or(|i| i.filed_from.is_some()) {
        return;
    }
    let Some(words) = crate::desk::hub::stall::unstick::yours_answered(st, lsid) else { return };
    let unstick = |text: &str| crate::desk::hub::stall::unstick::your_desk_words(st, lsid, text);
    // The message in its chat (newest first) with those words: its pictures and when you sent it.
    let entry = st.sessions.get(lsid).and_then(|s| s.thread.iter().rev().find(|e| e.role == "you" && !e.cue && unstick(&e.text).as_deref() == Some(words.as_str())));
    let (images, at) = entry.map_or((vec![], now), |e| (e.images.clone(), e.at_ms));
    let images = crate::uploads::keep(&images);
    if let Some(it) = st.desk.item_mut(id) {
        it.filed_from = Some(crate::desk::model::Asked { text: words, images, at });
    }
}

/// What session `sid` is told of its ITEM line for `title` that came to item `id` (#1583): nothing when it filed it
/// (`fresh`); "ITEM: <title> is #<id> already (<state>); nothing new filed" when the item was there already. Said
/// once a turn, so a turn read again as it grows isn't answered for the item it filed itself; said twice in one
/// reading (`seen`: the items this reading's ITEM lines named), the second line is answered too.
pub(crate) fn reused_answer(st: &mut Store, sid: &str, id: &str, title: &str, fresh: bool, seen: &mut Vec<String>) -> Option<String> {
    let again = seen.iter().any(|s| s == id);
    seen.push(id.to_string());
    let first = crate::desk::hub::turn::once::sent_once(st, sid, &format!("item|{id}"));
    if fresh || !(first || again && crate::desk::hub::turn::once::sent_once(st, sid, &format!("item again|{id}"))) {
        return None;
    }
    // In any state, dropped too (#2127); named by its own title when the line worded it differently.
    let (state, theirs) = crate::desk::hub::turn::same_message::state_title(st, id);
    if theirs.eq_ignore_ascii_case(title.trim()) || theirs.is_empty() {
        return Some(format!("ITEM: {} is #{id} already ({state}); nothing new filed.", title.trim()));
    }
    Some(format!("ITEM: {} is #{id} already (\"{theirs}\", {state}), filed from the same message; nothing new filed. If it's different work, say the line again with | why: not #{id}, <how it differs>.", title.trim()))
}
