//! A lead's NOTE, ANSWER or ROUTE back to a session you wrote to after its last block was made (#2069, turn/talk.rs):
//! it goes as it always did, and the lead is told once, straight after, with your words, that they win in that
//! session's chat, so it can correct with a NOTE or STOP when its line went against them. Nothing is held back.

use super::*;
use crate::desk::hub::turn::talk;

/// What `before` noted of a line for `after`: the sends there were before it was read, and the session it goes to
/// with what the lead is told once it went there.
pub(super) struct Mark {
    sends: usize,
    told: Option<(String, u64, String)>,
}

/// The session line `line` goes to (its item's holder), since when that session has been on the item, and what the
/// line is in words for the lead. None for any other line, and for a ROUTE handing an item to a session that doesn't
/// hold it (new work: nothing you told it about this item to go against).
fn target(st: &Store, project: &str, line: &Line) -> Option<(String, u64, String)> {
    let (id, kind) = match line {
        Line::Note { id, .. } => (id, "NOTE"),
        Line::Answer { id, .. } => (id, "ANSWER"),
        Line::Route { id, .. } => (id, "ROUTE"),
        _ => return None,
    };
    let id = st.desk.canon(id);
    let it = st.desk.item(&id).filter(|i| i.project == project)?;
    let h = it.holder.as_ref()?;
    if let Line::Route { to, .. } = line {
        resolve(st, project, to).filter(|r| r.to() == h.to())?;
    }
    Some((h.to().to_string(), talk::since_held(it, h.to()), format!("your {kind} to {} on #{id}", h.name)))
}

/// Before the lead's `line` is read: whether you wrote the session it goes to after the lead's last block was made
/// (words it wasn't told of already), and if so what the lead is told once it went.
pub(super) fn before(st: &Store, project: &str, line: &Line, now: u64, fx: &Effects) -> Mark {
    let mut mark = Mark { sends: fx.sends.len(), told: None };
    let Some((to, since, what)) = target(st, project, line) else { return mark };
    let after = talk::seen_till(st, project, &to, now).max(since);
    if let Some((at, words)) = talk::yours(st, &to, after) {
        let told = format!(
            "Sent: {what}. The user wrote to that session while you worked ({}): \"{}\". Their words in its chat win over yours, and it's told so; if yours goes against them, correct it with a NOTE, or STOP it.",
            talk::ago(at, now),
            talk::short(&words)
        );
        mark.told = Some((to, at, told));
    }
    mark
}

/// After the line `before` marked was read: the lead told, once its message did go to that session; those words are
/// never told again (a second line to it, a later turn).
pub(super) fn after(st: &mut Store, mark: Mark, fx: &Effects, answers: &mut Vec<String>) {
    let Some((to, at, told)) = mark.told else { return };
    if fx.sends[mark.sends.min(fx.sends.len())..].iter().any(|(s, _, _)| *s == to) {
        answers.push(told);
        st.desk.run.talk_told.insert(to, at);
    }
}
