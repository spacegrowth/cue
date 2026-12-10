//! An ITEM line said by any session (said.rs reads a lead's, heard.rs any other's): the item it files, or the one
//! there already, and what the session is told when it was there already (#1583).

use super::*;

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

/// What session `sid` is told of its ITEM line for `title` that came to item `id` (#1583): nothing when it filed it
/// (`fresh`); "ITEM: <title> is #<id> already (<state>); nothing new filed" when the item was there already. Said
/// once a turn, so a turn read again as it grows isn't answered for the item it filed itself; said twice in one
/// reading (`seen`: the items this reading's ITEM lines named), the second line is answered too.
pub(crate) fn reused_answer(st: &mut Store, sid: &str, id: &str, title: &str, fresh: bool, seen: &mut Vec<String>) -> Option<String> {
    let again = seen.iter().any(|s| s == id);
    seen.push(id.to_string());
    let first = crate::desk::hub::turn::heard::sent_once(st, sid, &format!("item|{id}"));
    if fresh || !(first || again && crate::desk::hub::turn::heard::sent_once(st, sid, &format!("item again|{id}"))) {
        return None;
    }
    let state = crate::desk::hub::stall::unstick::shown_state(st, id);
    Some(format!("ITEM: {} is #{id} already ({state}); nothing new filed.", title.trim()))
}
