//! LOOP: from a lead (#583): a loop drafted for you to start, kept on the Desk as one of the lead's moves.

use super::*;

/// The lead's LOOP line (#583): a loop drafted for project `d.project`, kept on the Desk as one of the lead's moves
/// with the draft a loop card reads, in that project's folder (`loops`). Nothing starts: you press Start loop on its
/// card. One with no folder Cue knows, or no goal or done when, is refused and the lead is told why.
#[allow(clippy::too_many_arguments)]
pub(super) fn loop_said(st: &mut Store, project: &str, by: &By, d: crate::desk::parse::LoopDraft, loops: &[(String, Option<String>)], now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let Some(folder) = loops.iter().find(|(k, _)| *k == loop_key(&d)).and_then(|(_, f)| f.clone()) else {
        let no = if d.folder.is_empty() {
            format!("Cue knows no folder of a project by that name on this Mac. You can add its folder to the line (folder: ~/development/{}), or ask the user where it is.", d.project)
        } else {
            format!("{} is no folder on this Mac. You can write its full path after folder:, or ask the user where it is.", d.folder)
        };
        answers.push(format!("Refused: LOOP: {}: {no}", d.project));
        return;
    };
    if d.goal.is_empty() || d.done_when.is_empty() {
        answers.push(format!("Refused: LOOP: {}: a loop needs goal: and done when:. Write the line again with both.", d.project));
        return;
    }
    let mut draft = json!({ "name": d.name, "project": d.project, "folder": folder, "goal": d.goal, "done_when": d.done_when, "check": d.check,
        "decisions": if d.decisions.is_empty() { "one-way" } else { d.decisions.as_str() } });
    for (k, v) in [("rounds", d.rounds.map(Value::from)), ("time_min", d.time_min.map(Value::from)), ("spend_usd", d.spend_usd.map(Value::from))] {
        if let Some(v) = v {
            draft[k] = v;
        }
    }
    // One that only tests and tells the Desk lead what fails (#971): as a chat's cue-loop block says it.
    if d.report {
        draft["report"] = Value::Bool(true);
        // The Desk whose lead drafted it, which hears what it finds (#994): a project can have several Desks.
        draft["desk"] = Value::from(project);
        // Its checks page: each problem it finds comes under a check's name (#1402).
        if !d.checks.is_empty() {
            draft["checks"] = Value::from(d.checks.as_str());
        }
    }
    // Said again in a later reply: the card is there already.
    if st.desk.decisions.iter().any(|x| x.project == project && x.act == "loop" && x.draft.as_ref() == Some(&draft)) {
        return;
    }
    let name = if d.name.is_empty() { "a loop".to_string() } else { format!("\"{}\"", d.name) };
    decide(st, project, None, by.name, by.sid, &format!("Drafted {name} for {}, for you to start", d.project), "", now, fx);
    if let Some(x) = st.desk.decisions.last_mut() {
        x.act = "loop".into();
        x.undo = "none".into();
        x.draft = Some(draft);
    }
}

/// What a LOOP line's folder is found by: its project and the folder it names.
pub(super) fn loop_key(d: &crate::desk::parse::LoopDraft) -> String {
    format!("{}\n{}", d.project, d.folder)
}
