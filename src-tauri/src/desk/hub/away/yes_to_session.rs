//! Your yes to an item's session itself counts as your Allow for the step it asked about (#2009). A session whose
//! delete, push or release was held (Away on: away_holds.rs) or is still to come asks you about it: on a question card
//! ("May I delete the temporary test file?") or in its reply, and you answer it there, not in the lead's chat. Before,
//! that yes reached only the session: it tried again and Cue held the step again. Now, when your answer says yes and
//! the question names that kind of step (or quotes its command): its held step of that kind is allowed as on Waiting on
//! you, and the yes is kept on its item for two hours (yes_by_lead.rs), so a try that comes after, or with its command
//! changed, goes ahead too. Never on a question that names another kind of step, nor on an answer that doesn't say yes.

use crate::desk::hub::prelude::*;

/// The steps your `answer` to `asked` (the session's question) says yes to: those the question names that your answer
/// allows, and any held step whose command it quotes. Only the sentences of it that ask (#2080): a reply that says
/// "then I'll push and release" without asking takes no yes for them. None: no clear yes, or no step asked about.
fn kinds_said(asked: &str, answer: &str, held: &[(String, Vec<String>, String)]) -> Vec<String> {
    use crate::desk::hub::away::yes_by_lead::{allows, named};
    let Some(yes) = allows(answer) else { return vec![] };
    let asking = crate::desk::hub::away::yes_words::asking(asked);
    if asking.trim().is_empty() {
        return vec![];
    }
    let mut kinds: Vec<String> = named(&asking).into_iter().filter(|k| yes.contains(k)).map(str::to_string).collect();
    for (_, of, command) in held {
        if !command.trim().is_empty() && asked.contains(command.trim()) {
            kinds.extend(of.iter().filter(|k| yes.contains(&k.as_str()) && !kinds.contains(k)).cloned().collect::<Vec<_>>());
        }
    }
    kinds
}

/// The question a session asks on card `id`: each of its questions on a line, each read whole as asking (#2080), even
/// in more than one sentence ("The release is built. Ready") or without a "?".
pub(crate) fn question_of(st: &Store, id: &str) -> Option<(String, String)> {
    let it = st.items.iter().find(|i| i.id == id && i.kind == "question" && !i.desk)?;
    let qs = it.tool_input["questions"].as_array()?;
    let one = |q: &str| format!("{}?", q.split_whitespace().collect::<Vec<_>>().join(" ").replace(['?', '!'], ";").replace(". ", "; ").trim_end_matches(['.', ';']));
    let asked = qs.iter().map(|q| one(q["question"].as_str().unwrap_or(""))).collect::<Vec<_>>().join("\n");
    Some((it.origin.session_id.clone(), asked))
}

/// Your answer on a question card, as words: the options you picked, then anything you typed.
pub(crate) fn answer_of(d: &Decision) -> String {
    let picked: Vec<String> = d.answers.as_ref().and_then(Value::as_object).map(|a| a.values().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect()).unwrap_or_default();
    let mut out = picked.join("; ");
    if let Some(m) = d.message.as_deref().filter(|m| !m.trim().is_empty()) {
        out = if out.is_empty() { m.to_string() } else { format!("{out}. {m}") };
    }
    out.trim().to_string()
}

/// The words of session `sid`'s last reply: what a message you type to it answers.
pub(crate) fn last_reply(st: &Store, sid: &str) -> String {
    st.sessions.get(sid).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent")).map(|e| e.text.clone()).unwrap_or_default()
}

impl Hub {
    /// You answered session `sid`'s question `asked` with `answer` (on its card, or typed to it): the steps it says yes
    /// to are allowed, held ones at once and ones to come kept on its item. Only for a session holding a Desk item.
    pub(crate) fn desk_yes_to_session(&self, sid: &str, asked: &str, answer: &str) {
        let held: Vec<(String, Vec<String>, String)> = crate::desk::hub::away::away_holds::unanswered_with_commands(&[sid]);
        let kinds = kinds_said(asked, answer, &held);
        if kinds.is_empty() {
            return;
        }
        let now = now_ms();
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        let kept = self.write(|st| {
            let it = st.desk.items.iter_mut().find(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid)))?;
            it.yes_ahead = Some(crate::desk::model::YesAhead { kinds: kinds.clone(), at: now, said: answer.to_string() });
            let (id, project) = (it.id.clone(), it.project.clone());
            let what = format!("#{id} may {} on your answer to its question, for the next two hours: {}", crate::desk::hub::away::away_holds::plain(&kinds), crate::desk::hub::stall::unstick::quoted(answer));
            crate::desk::hub::turn::route::decide(st, &project, Some(id.clone()), "You", "", &what, "your yes to its question", now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
                d.act = "allow".into();
            }
            fx.items.push(id);
            Some(())
        });
        if kept.is_none() {
            return;
        }
        self.desk_done(fx);
        for (h, of, _) in held.iter().filter(|(_, of, _)| of.iter().all(|k| kinds.contains(k))) {
            if let Err(e) = self.desk_held_answer(h, true) {
                eprintln!("cue: desk: couldn't allow a held step on your answer to its session ({}): {e}", of.join(", "));
            }
        }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::kinds_said;

    #[test]
    fn your_answer_says_yes_to_the_step_its_question_names() {
        assert_eq!(kinds_said("May I delete the temporary test file?", "Yes", &[]), vec!["data"]);
        assert_eq!(kinds_said("May I delete the temporary test file?", "No, keep it", &[]), Vec::<String>::new());
        assert_eq!(kinds_said("Shall I carry on with the tests?", "Yes", &[]), Vec::<String>::new(), "names no step");
        assert_eq!(kinds_said("May I push the fix?", "Yes, delete it", &[]), Vec::<String>::new(), "a yes to another step");
        let held = vec![("held-1".to_string(), vec!["data".to_string()], "rm /tmp/t.txt".to_string())];
        assert_eq!(kinds_said("Cue held `rm /tmp/t.txt`. Run it?", "Yes", &held), vec!["data"], "its command quoted");
    }

    /// #2080: only a reply that asks about a step takes a yes for it, and only a clear yes.
    #[test]
    fn a_reply_that_only_mentions_a_step_takes_no_yes() {
        let none = Vec::<String>::new();
        assert_eq!(kinds_said("Two layouts are ready: the shorter one or the full one. Then I'll push and release.", "i'd rather go with the shorter one now", &[]), none, "the case on 27 Dec, in words of the same shape");
        assert_eq!(kinds_said("Fixed the header. The push and the release wait for your check.", "ok", &[]), none, "it mentions them, asks nothing");
        assert_eq!(kinds_said("Fixed the header; I'll push next. Shall I also tidy the tests?", "yes", &[]), none, "its question is about the tests");
        assert_eq!(kinds_said("The header is fixed. Shall I push and release it?", "ok, release it", &[]), vec!["release", "push", "main"]);
        assert_eq!(kinds_said("The header is fixed. Shall I push and release it?", "fine by me", &[]), vec!["release", "push", "main"]);
        let held = vec![("held-1".to_string(), vec!["data".to_string()], "rm /tmp/t.txt".to_string())];
        assert_eq!(kinds_said("Cue held `rm /tmp/t.txt`. I'll look at it later.", "ok", &held), none, "its command quoted, asking nothing");
    }
}
