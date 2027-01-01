//! One piece of work from one message is filed once (#2127), on a Claude Code, Codex and Pi lead alike: the item filed
//! from your message is done, the lead is compacted, and its line for the same work from that message files nothing
//! new; after Cue restarts, the same.

use super::rig::{Day, Setup};
use crate::hosted::Agent;

/// Lead `d` writes the line for `title` again: the Desk's items don't grow, and it's told `id` has it.
fn again(d: &Day, id: &str, title: &str, what: &str) {
    let before = d.desk()["items"].as_array().unwrap().len();
    let sent = d.sent(&d.lead()).len();
    // Words of its own each time: the same reply word for word is that turn read again, its lines carried out once.
    d.lead_says(&format!("Filing what was asked ({what}).\nITEM: bug | {title} | done when: it's right"));
    let told = d.sent(&d.lead())[sent..].join("\n---\n");
    assert_eq!(d.desk()["items"].as_array().unwrap().len(), before, "{}: {what}: nothing new filed: {told}", d.s.name);
    assert!(told.contains(&format!("#{id} already (")), "{}: {what}: told which item has it: {told}", d.s.name);
}

#[test]
fn a_lead_of_each_kind_files_nothing_again_from_a_message_after_a_compaction_or_a_restart() {
    for (name, lead) in [("Claude Code lead, refiled", Agent::Claude), ("Codex lead, refiled", Agent::Codex), ("Pi lead, refiled", Agent::Pi)] {
        let mut d = Day::start(Setup { lead, ..Setup::alone(name) });
        let id = d.files("Header jumps", None);
        d.w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
        d.w.hub().write(|st| st.sessions.set_compacted(&d.lead(), crate::clock::now_ms() + 1));
        again(&d, &id, "Header jumps", "after a compaction");
        again(&d, &id, "The header jumps", "worded differently");
        d.restart();
        again(&d, &id, "Header jumps", "after Cue restarted");
    }
}
