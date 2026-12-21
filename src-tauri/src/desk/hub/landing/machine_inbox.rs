//! Cue's own message about a machine in your Inbox (#1855). A machine that takes no work for a reason only you can
//! fix (its disk nearly full, its new sessions failing to start, as when it's signed out) was told to each Desk that
//! sends work there (health.rs `set`), and each Desk's lead sent you its own message: three Desks, three notes about
//! one disk, none of which went when the disk had room again. Now Cue sends one, `cue:machine:<machine>`, and archives
//! it itself once the machine takes work again; the leads are told it's sent, and not to send their own. A machine
//! that only didn't answer (asleep, off its network) isn't one: it comes back by itself.

use super::health::{shown, Off, DISK, START};
use crate::db::{self, InboxMsg, MACHINE_MSG};
use crate::desk::hub::prelude::*;

/// What a Desk's lead is told beside a machine going off for a reason that reaches your Inbox.
pub(crate) const LEAD_WORDS: &str = "Cue has put this in the user's Inbox itself, one message for this machine, and archives it once the machine takes work again: don't send an INBOX line about it.";

/// Whether a machine off for `kind` reaches your Inbox: only you can fix it.
pub(crate) fn to_inbox(kind: &str) -> bool {
    kind == DISK || kind == START
}

/// The id of the message about `machine` ("" for this Mac).
pub(crate) fn msg_id(machine: &str) -> String {
    format!("{MACHINE_MSG}{}", if machine.is_empty() { "here" } else { machine })
}

/// The message about `machine`, off as `o`, at `now`.
pub(crate) fn message(machine: &str, o: &Off, now: u64) -> InboxMsg {
    use crate::hub::inbox::{cut, BODY_MAX, TITLE_MAX};
    let title = match o.kind {
        DISK => format!("{} is nearly out of disk space", shown(machine)),
        _ => format!("{} can't start new sessions", shown(machine)),
    };
    let body = format!("{}: {}.\n\nNo new session starts there till it's fixed; work goes to another machine or waits. Cue archives this message by itself once it takes work again.", shown(machine), o.why);
    InboxMsg { id: msg_id(machine), kind: "msg".into(), title: cut(&title, TITLE_MAX), body: cut(&body, BODY_MAX), at_ms: now, ..Default::default() }
}

/// What the Inbox should hold for the machines as they stand: the message for each off for a reason that reaches it,
/// and the machines heard from since Cue started that aren't (their message, if any, goes).
pub(crate) fn wanted(st: &Store, now: u64) -> (Vec<InboxMsg>, Vec<String>) {
    let up: Vec<InboxMsg> = st.desk.run.machine_off.iter().filter(|(_, o)| to_inbox(o.kind)).map(|(m, o)| message(m, o, now)).collect();
    let gone = st.desk.run.machine_heard.iter().map(|m| msg_id(m)).filter(|id| !up.iter().any(|u| &u.id == id)).collect();
    (up, gone)
}

/// The message `m` put up, unless the Inbox has it open already with the same title (only the free space changed).
fn put(m: &InboxMsg) -> bool {
    db::inbox_change(&m.id, |was| match was {
        Some(w) if w.done_ms.is_none() && w.title == m.title => None,
        _ => Some(m.clone()),
    })
}

impl Hub {
    /// The Inbox put in step with the machines, when a change of theirs is due (health.rs `set`): one message per
    /// machine that takes no work for a reason only you can fix, archived once it takes work again.
    pub(crate) fn desk_machine_inbox(&self) {
        let now = now_ms();
        let Some((up, gone)) = self.write(|st| std::mem::take(&mut st.desk.run.machine_inbox_due).then(|| wanted(st, now))) else { return };
        let mut changed = false;
        for m in &up {
            changed |= put(m);
        }
        for id in &gone {
            changed |= db::inbox_mark(id, true, true, now);
        }
        if changed {
            self.inbox_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn off(kind: &'static str, why: &str) -> Off {
        Off { kind, why: why.into(), since: 1, asked: 1 }
    }

    #[test]
    fn one_message_per_machine_off_for_what_only_you_can_fix() {
        let mut st = Store::default();
        st.desk.run.machine_off.insert(String::new(), off(DISK, "only 0.4 GB free on its disk (a new session there needs 10 GB)"));
        st.desk.run.machine_off.insert("box".into(), off(START, "its last new session failed to start (Not logged in)"));
        st.desk.run.machine_off.insert("lap".into(), off(super::super::health::ANSWER, "it didn't answer"));
        st.desk.run.machine_heard.extend(["".to_string(), "box".into(), "lap".into(), "old".into()]);
        let (mut up, mut gone) = wanted(&st, 5);
        up.sort_by(|a, b| a.id.cmp(&b.id));
        gone.sort();
        assert_eq!(up.iter().map(|m| (m.id.as_str(), m.title.as_str())).collect::<Vec<_>>(), [("cue:machine:box", "box can't start new sessions"), ("cue:machine:here", "this Mac is nearly out of disk space")]);
        assert!(up[0].body.contains("Not logged in") && up[1].body.contains("archives this message by itself"), "{:?}", up[1].body);
        assert_eq!(gone, ["cue:machine:lap", "cue:machine:old"], "asleep or fine again: its message goes");
        assert!(db::fold_key(&up[0]).is_none() && !db::inbox_waits_on_you(&up[0]));
    }
}
