//! The Desk lead's high-risk calls in your Inbox (#1610). A DECIDED line of the lead's that the Decisions list tags
//! High (ui/desk/decisions.js `deskDecRisk`: one that can't be taken back, or about a step that leaves the Mac: a
//! push, a release, a publish, deleted files or data) is also an Inbox message only when it asks you something
//! (#2007), from the Desk lead, its id naming the call (`desk:<Desk>:decision:<call>`). One that asks nothing holds
//! nothing up: it's on the Desk's Decisions list, tagged High, with its Undo. So is what a lead told another Desk's
//! lead, whatever its words speak of, and a call that only holds work until you answer ("Leave #12 until …", #1674):
//! the lead's own message asks you. It turns read by itself once you've dealt with the call: its Undo or your answer
//! on the Decisions list, or your Keep; your next message in the lead's chat answers it. The record is the one the
//! Inbox keeps for every device, so each shows it read.

use crate::db::{self, InboxMsg};
use crate::desk::hub::prelude::*;
use crate::desk::DeskDecision;

/// The words of a step that leaves the Mac, as `deskDecRisk` reads them.
const OUT: &[&str] = &["push", "pushes", "pushed", "pushing", "release", "releases", "released", "releasing", "publish", "publishes", "published", "publishing"];
const DELETE: &[&str] = &["delete", "deletes", "deleted", "deleting"];
const DELETED: &[&str] = &["file", "files", "data", "folder", "folders", "history", "branch", "branches", "table", "tables"];

/// Whether call `d` is one the Decisions list tags High when it's made: one that can't be undone, or whose words
/// (its text and why) are about a step that leaves the Mac. (Three landed items built on it come later.)
pub(crate) fn high_risk(d: &DeskDecision) -> bool {
    let w: Vec<String> = format!("{} {}", d.text, d.why).to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_string).collect();
    let at = |i: usize, set: &[&str]| w.get(i).is_some_and(|x| set.contains(&x.as_str()));
    !d.told_a_lead() && (d.undo == "one_way"
        || w.iter().any(|x| OUT.contains(&x.as_str()))
        || w.windows(2).any(|p| p[0] == "private" && (p[1] == "word" || p[1] == "words"))
        || w.windows(2).any(|p| (p[0] == "go" || p[0] == "goes") && p[1] == "public")
        // "delete files", "delete the old data": a word between at most.
        || (0..w.len()).any(|i| at(i, DELETE) && (at(i + 1, DELETED) || at(i + 2, DELETED))))
}

/// Whether call `d` asks you something: a sentence of the lead's own DECIDED line ends in "?". A step Cue noted by itself
/// (its act set: a done when changed "on your word …") only quotes your words, a question of yours among them.
fn asks(d: &DeskDecision) -> bool {
    matches!(d.act.as_str(), "" | "call") && (crate::model::asks_you(&d.text) || crate::model::asks_you(&d.why))
}

/// Whether call `d` only holds work back until you answer ("Leave #12 until …", "Hold the release until …"): nothing
/// to undo, and the lead's own message already asks you (#1674). It stays on the Decisions list, out of the Inbox.
pub(crate) fn only_holds(d: &DeskDecision) -> bool {
    let w: Vec<String> = d.text.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_string).collect();
    w.first().is_some_and(|x| matches!(x.as_str(), "leave" | "hold" | "wait" | "pause" | "park")) && w.iter().any(|x| x == "until")
}

/// The Inbox message for call `d`'s id.
pub(crate) fn inbox_id(d: &DeskDecision) -> String {
    format!("desk:{}:decision:{}", d.project, d.id)
}

/// The message for the lead's high-risk call `d`, made at `now`.
fn message(d: &DeskDecision, now: u64) -> InboxMsg {
    use crate::hub::inbox::{cut, BODY_MAX, TITLE_MAX};
    let why = if d.why.trim().is_empty() { String::new() } else { format!("Why: {}\n\n", d.why.trim()) };
    let body = format!("{why}A high-risk call: undo it or answer it on the Desk's Decisions list, or reply in the lead's chat.");
    InboxMsg { id: inbox_id(d), kind: "msg".into(), session_id: d.sid.clone(), title: cut(&format!("High risk: {}", d.text.trim()), TITLE_MAX), body: cut(&body, BODY_MAX), at_ms: now, ..Default::default() }
}

/// What calls `ids` ask of the Inbox: messages to file (the lead's high-risk calls that ask you something, not filed yet), and the ids of
/// messages to mark read (calls you've undone, answered or kept).
fn changes(st: &Store, ids: &[String], now: u64) -> (Vec<InboxMsg>, Vec<String>) {
    let (mut file, mut read) = (vec![], vec![]);
    for d in st.desk.decisions.iter().filter(|d| ids.contains(&d.id) && d.call && high_risk(d)) {
        if d.undo == "asked" || d.kept {
            read.push(inbox_id(d));
        } else if st.desk.lead_sid(&d.project).is_some_and(|l| l == d.sid) && !only_holds(d) && asks(d) {
            file.push(message(d, now));
        }
    }
    (file, read)
}

impl Hub {
    /// Calls `ids` changed (`desk_done`): the lead's new high-risk ones filed in your Inbox, once; those you've undone,
    /// answered or kept marked read.
    pub(crate) fn desk_risk_inbox(&self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let (file, read) = self.read(|st| changes(st, ids, crate::clock::now_ms()));
        for m in file.into_iter().filter(|m| db::inbox_get(&m.id).is_none()) {
            self.inbox_add(m);
        }
        for id in read {
            self.inbox_mark(&id, true, false);
        }
    }

    /// You wrote to Desk `desk`'s lead in its chat: its high-risk calls in your Inbox are read, and its messages that
    /// asked you something are answered (read and archived), on every device. One that says what only you can do stays:
    /// your words may be about something else, and the lead settles it (INBOX DONE) once it's done.
    pub(crate) fn desk_inbox_replied(&self, desk: &str) {
        let from = format!("desk:{desk}:");
        for m in self.inbox_list().into_iter().filter(|m| m.kind == "msg" && m.id.starts_with(&from) && m.done_ms.is_none()) {
            if db::inbox_asks(&m) {
                self.inbox_mark(&m.id, true, true);
            } else if m.id.starts_with(&format!("{from}decision:")) {
                self.inbox_mark(&m.id, true, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(text: &str, why: &str) -> DeskDecision {
        DeskDecision { id: "d1".into(), project: "p".into(), text: text.into(), why: why.into(), undo: "can".into(), call: true, ..Default::default() }
    }

    #[test]
    fn high_risk_as_the_decisions_list_tags_it() {
        assert!(high_risk(&call("Push the fix to main tonight", "")));
        assert!(high_risk(&call("Ship it", "the release can't wait")));
        assert!(high_risk(&call("Clean up", "delete old files")));
        assert!(!high_risk(&call("Clean up", "delete the old files")), "one word between at most, as the list reads it");
        assert!(high_risk(&call("Check for private words first", "")));
        assert!(high_risk(&DeskDecision { undo: "one_way".into(), ..call("Allowed it", "") }));
        assert!(!high_risk(&call("Route #12 to a new session", "it's free")));
        assert!(!high_risk(&call("Delete the old card style", "")), "deleting a style isn't data");
        assert!(!high_risk(&call("Pushback on the header size", "")));
    }

    #[test]
    fn what_one_lead_told_another_is_no_high_risk_call() {
        let said = |t: &str| DeskDecision { minor: true, ..call(t, "") };
        assert!(!high_risk(&said("Told docs's lead: Good, #12 has the clearing here, so nobody will delete anything")));
        assert!(!high_risk(&said("web's lead told this Desk: please delete the old files, I'll push")));
        assert!(high_risk(&call("Told them the push goes tonight", "")), "a call of its own");
        assert!(asks(&call("Push it tonight", "fine with you?")) && !asks(&call("Push it tonight", "it's ready")));
        let noted = DeskDecision { act: "done_when".into(), ..call("Changed #12's done when on your word “why so slow? push it”", "") };
        assert!(high_risk(&noted) && !asks(&noted), "your own question, quoted");
    }

    #[test]
    fn a_call_that_only_holds_work_until_you_answer_is_no_message() {
        assert!(only_holds(&call("Leave #1670 until you're back", "pushing a branch needs your yes")));
        assert!(only_holds(&call("Hold the 0.2 release until you say yes", "")));
        assert!(!only_holds(&call("Release 0.98 without the test gates", "")));
        assert!(!only_holds(&call("Leave the old branch pushed", "")), "no until: it does something");
        assert!(!only_holds(&call("#1670 may push its branch until it's green", "")));
    }

    #[test]
    fn the_lead_is_told_to_send_inbox_only_for_what_waits_on_you() {
        let core = crate::desk::lead_skills::whole();
        assert!(core.contains("only for what's stuck until they do something only they can do") && core.contains("| needs: ") && core.contains("| asked: ") && core.contains("Never news") && core.contains("replaces the one before"));
    }
}
