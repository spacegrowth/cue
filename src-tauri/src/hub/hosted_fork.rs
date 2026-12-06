//! Forks of hosted sessions not yet written (hub/hosted.rs starts them): kept in Settings until Claude writes the
//! fork's own conversation.

use super::*;

/// A fork not yet written (`hosted.forked_from` in Settings): the session it forks, and its name. A fork is a copy of
/// that session only once Claude has written the fork's own conversation, which it does with the first message it
/// takes; until then a fork started again is forked again (`resume_hosted_as`).
pub(crate) struct Fork {
    pub from: String,
    pub name: String,
}

/// Fork `sid` of `from`, named `name`, kept until its conversation is written. Forks noted more than `CLOSED_DAYS`
/// ago go: Closed no longer offers them.
pub(crate) fn note_fork(sid: &str, from: &str, name: &str) {
    let now = now_ms();
    let _ = crate::config::update_with("hosted.forked_from", |c| {
        let mut all = c.pointer("/hosted/forked_from").and_then(Value::as_object).cloned().unwrap_or_default();
        all.retain(|_, v| v["at"].as_u64().is_some_and(|at| now.saturating_sub(at) < super::CLOSED_DAYS * 86_400_000));
        all.insert(sid.to_string(), json!({ "from": from, "name": name, "at": now }));
        Ok((Some(Value::Object(all)), ()))
    });
}

pub(crate) fn fork_entry(sid: &str) -> Option<Fork> {
    let v = crate::config::load().pointer("/hosted/forked_from").and_then(|m| m.get(sid)).cloned()?;
    Some(Fork { from: v["from"].as_str()?.to_string(), name: v["name"].as_str().unwrap_or_default().to_string() })
}

/// Fork `sid`'s entry gone: its conversation is written, or it was deleted.
pub(crate) fn forget_fork(sid: &str) {
    if fork_entry(sid).is_none() {
        return;
    }
    let _ = crate::config::update_with("hosted.forked_from", |c| {
        let mut all = c.pointer("/hosted/forked_from").and_then(Value::as_object).cloned().unwrap_or_default();
        Ok((all.remove(sid).map(|_| Value::Object(all)), ()))
    });
}

/// The conversation a fork of `origin`'s session is copied from: `from`, or, when `from` is itself a fork not yet
/// written, the one it forks, and so on to the first written one.
pub(crate) fn fork_source(origin: &Origin, from: String) -> String {
    let mut from = from;
    for _ in 0..20 {
        match fork_entry(&from) {
            Some(f) if written_as(origin, &from) != Some(true) => from = f.from,
            Some(_) => {
                forget_fork(&from);
                break;
            }
            None => break,
        }
    }
    from
}

/// Whether Claude has written conversation `id` beside `origin`'s (a fork's is in the same folder, here or on its
/// machine).
pub(super) fn written_as(origin: &Origin, id: &str) -> Option<bool> {
    let mine = if origin.transcript_path.is_empty() { crate::live::claude_transcript_path(&origin.cwd, &origin.session_id) } else { origin.transcript_path.clone().into() };
    let path = mine.with_file_name(format!("{id}.jsonl"));
    if origin.machine.is_empty() {
        return Some(path.is_file());
    }
    super::hosted::written_on_machine_known(&Origin { transcript_path: path.to_string_lossy().into_owned(), ..origin.clone() })
}
