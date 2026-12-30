//! The lead's SHOW lines (said.rs reads a turn's lines): items in full, the whole Desk block, and its Desk skills.

use super::*;

/// The lead asked to see more (`SHOW:`, #818): items in full, told with its other answers; the whole Desk block,
/// sent at once as Cue's own message, which carries it whole: an answer like the others (#909), so the lead's chat
/// leaves it for Activity, not another Desk's band.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_said(st: &mut Store, project: &str, lsid: &str, ids: &[String], desk: bool, now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    for id in ids {
        let id = st.desk.canon(id);
        match crate::desk::hub::lead::run::item_in_full(st, project, &id) {
            Some(line) => answers.push(format!("#{id} in full, as you asked:\n{line}")),
            None => answers.push(format!("Refused: SHOW #{id}: there's no #{id} on this Desk.")),
        }
    }
    // Several: when they'll all be done too, for "when will these be done?" (#2084).
    if ids.len() > 1 {
        answers.extend(Some(crate::desk::hub::lead::desk_when::line_of(st, project, ids, now)).filter(|l| !l.is_empty()));
    }
    if desk {
        // The older idle sessions the block only counts (#1378), all of them.
        answers.extend(crate::desk::hub::lead::run::older_routes(st, project, lsid, now));
        Hub::desk_block_whole_next(st, project);
        let words = "Your whole Desk block, as you asked (SHOW: desk).";
        // Cue's answer to the reply's SHOW: it serves that reply's requests of yours (#1534).
        let reqs = st.sessions.reply_reqs(lsid);
        st.sessions.tag_words(words, &reqs);
        fx.tells.push((project.to_string(), words.to_string(), lsid.to_string(), crate::sessions::Kind::Answer));
    }
}

/// The Desk skills the lead asked for (`SHOW: rules <name>`, #1031), told with its other answers; with none or one
/// Cue doesn't have, the names it has.
pub(super) fn rules_said(names: &[String]) -> String {
    let all = || crate::desk::lead_skills::SKILLS.iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
    if names.is_empty() {
        return format!("Refused: SHOW: rules needs a skill's name: {}.", all());
    }
    names.iter().map(|n| match crate::desk::lead_skills::body(n) {
        Some(text) => format!("The {n} rules, as you asked:\n{}", text.trim_end()),
        None => format!("Refused: SHOW: rules {n}: there's no such skill. They are: {}.", all()),
    }).collect::<Vec<_>>().join("\n\n")
}
