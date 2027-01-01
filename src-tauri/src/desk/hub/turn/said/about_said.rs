//! The lead's plain description of an item (#2088, desk/summary.rs): its `ABOUT: #<id> | …` line, or `| about: …` on
//! the ITEM line that filed it. A newer one replaces it; only the lead's counts (a session's ABOUT is never read).

use super::*;

/// A lead's ITEM line (filed by said.rs `new_item_said`, then its `| about: …` on that item) or ABOUT line.
pub(in crate::desk::hub::turn::said) fn line(st: &mut Store, r: &mut Reading<'_>, line: Line, loops: &[(String, Option<String>)], fx: &mut Effects) {
    match line {
        Line::Item { kind, title, see, done_when, why, follows, picked, way, from_loop, checks, about } => {
            let before = r.last_new.clone();
            new_item_said(st, r, (&kind, &title, &see, &done_when), (&follows, &picked, &way, &why), (&from_loop, &checks, loops), fx);
            on_filed(st, r, before, &about, fx);
        }
        Line::About { id, text } => r.answers.extend(said(st, r.project, &id, &text, r.now, fx).err()),
        _ => {}
    }
}

/// The lead's ABOUT on item `id` of `project`. Err: what the lead is told.
pub(super) fn said(st: &mut Store, project: &str, id: &str, about: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let id = st.desk.canon(id);
    let it = st.desk.item_mut(&id).filter(|i| i.project == project).ok_or_else(|| format!("Refused: ABOUT #{id}: this Desk has no item #{id}."))?;
    let about = about.trim();
    if !about.is_empty() && it.summary.about != about {
        it.summary.about = about.into();
        it.updated = secs(now);
        fx.items.push(id);
    }
    Ok(())
}

/// An ITEM line's `| about: …`, on the item it filed or named: the reply's last ITEM once it's read, not one a line
/// before it filed (`before`, as it was).
pub(super) fn on_filed(st: &mut Store, r: &mut Reading<'_>, before: Option<String>, about: &str, fx: &mut Effects) {
    let Some(id) = r.last_new.clone().filter(|n| !about.trim().is_empty() && before.as_ref() != Some(n)) else { return };
    r.answers.extend(said(st, r.project, &id, about, r.now, fx).err());
}
