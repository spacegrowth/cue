//! Repeats folded into one (#1674). A message that says again what one still in the Inbox says (the same sender
//! about the same thing) takes its place: the new one comes in unread, carrying the earlier ones' titles
//! (`InboxMsg::earlier`), and each earlier one is put away (`folded_into`), off the list and off the Archive.
//! The same sender: one Desk's lead, or one session. The same thing: one high-risk call that asks you, the item a
//! message names in its title ("#12", or the item a `when #12` message waited on), else the same title. The same
//! locked screen is one thing whoever says it and however (`InboxMsg::about`, #2007). A loop's run has one message
//! already, and an answer you gave never folds.

use super::inbox::{inbox_asks, inbox_change, InboxEarlier, InboxMsg};
use super::with;

/// The most earlier titles one message carries: the oldest drop off.
pub const EARLIER_MAX: usize = 5;
/// The most files one folded message keeps from all it folded.
const FILES_KEPT: usize = 12;

/// Who sent message `m` and what it's about, as folding reads them; None for one that never folds.
pub fn fold_key(m: &InboxMsg) -> Option<(String, String)> {
    if m.kind != "msg" || m.id.starts_with(super::inbox::MACHINE_MSG) {
        return None;
    }
    let (from, rest) = match m.id.strip_prefix("desk:") {
        Some(rest) => {
            let (desk, rest) = rest.split_once(':')?;
            (format!("desk:{desk}"), rest)
        }
        None => (format!("msg:{}", m.session_id), ""),
    };
    let topic = if rest.starts_with("decision:") {
        rest.to_string()
    } else if let Some(n) = rest.strip_prefix("when:").and_then(|r| r.split(':').next()).filter(|n| !n.is_empty()) {
        format!("#{n}")
    } else if let Some(n) = item_named(&m.title) {
        format!("#{n}")
    } else {
        format!("title:{}", m.title.trim().to_lowercase())
    };
    Some((from, topic))
}

/// The first item a title names ("Task #1670 waits on you" is "1670"), if any.
fn item_named(title: &str) -> Option<String> {
    title.match_indices('#').find_map(|(i, _)| {
        let id: String = title[i + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
        (!id.is_empty()).then_some(id)
    })
}

/// Whether message `m` may take the place of `o`, still in the Inbox: a question gives way only to another question,
/// and what only you can do only to a question or to what only you can do now. News never hides either.
fn takes_place(m: &InboxMsg, o: &InboxMsg) -> bool {
    inbox_asks(m) || (!inbox_asks(o) && (!m.needs.is_empty() || o.needs.is_empty()))
}

/// Message `m` kept at `now`, folding into it every message still in the Inbox that says the same (`fold_key`, or the
/// same locked screen) and may give way to it (`takes_place`). Whether `m` was kept.
pub fn inbox_put_folding(m: &InboxMsg, now: u64) -> bool {
    let Some(key) = fold_key(m) else { return inbox_change(&m.id, |_| Some(m.clone())) };
    let mut m = m.clone();
    let same = |o: &InboxMsg| fold_key(o).as_ref() == Some(&key) || (!m.about.is_empty() && o.about == m.about);
    let repeats: Vec<InboxMsg> = open_msgs().into_iter().filter(|o| o.id != m.id && same(o) && takes_place(&m, o)).collect();
    for o in &repeats {
        m.earlier.extend(o.earlier.iter().cloned());
        m.earlier.push(InboxEarlier { title: o.title.clone(), body: o.body.clone(), at_ms: o.at_ms });
        for f in &o.attachments {
            if m.attachments.len() < FILES_KEPT && !m.attachments.contains(f) {
                m.attachments.push(f.clone());
            }
        }
    }
    m.earlier.sort_by_key(|e| e.at_ms);
    let over = m.earlier.len().saturating_sub(EARLIER_MAX);
    m.earlier.drain(..over);
    if !inbox_change(&m.id, |_| Some(m.clone())) {
        return false;
    }
    for o in &repeats {
        inbox_change(&o.id, |was| {
            let mut was = was.filter(|w| w.done_ms.is_none())?;
            (was.done_ms, was.folded_into) = (Some(now), m.id.clone());
            was.read_ms.get_or_insert(now);
            Some(was)
        });
    }
    true
}

/// Every message still in the Inbox about `key` (`fold_key`: one sender, one thing) archived at `now`, read too, with no
/// new message for it (#1855: `INBOX DONE:`, an item closed). `keep` leaves those it says to keep. The ids it moved.
pub fn inbox_settle(key: &(String, String), keep: impl Fn(&InboxMsg) -> bool, now: u64) -> Vec<String> {
    inbox_settle_where(|k| k == key, keep, now)
}

/// The same for every message whose sender and thing `about` says.
pub fn inbox_settle_where(about: impl Fn(&(String, String)) -> bool, keep: impl Fn(&InboxMsg) -> bool, now: u64) -> Vec<String> {
    let ids: Vec<String> = open_msgs().into_iter().filter(|m| fold_key(m).is_some_and(|k| about(&k)) && !keep(m)).map(|m| m.id).collect();
    ids.into_iter()
        .filter(|id| {
            inbox_change(id, |was| {
                let mut m = was.filter(|m| m.done_ms.is_none())?;
                m.done_ms = Some(now);
                m.read_ms.get_or_insert(now);
                Some(m)
            })
        })
        .collect()
}

/// Every message still in the Inbox that says what only you can do about one of `ready` (`fold_key`, and when that got
/// where nothing waits on you, #2007), sent before then, archived at `now`. One that also asks you something stays. The
/// ids it moved.
pub fn inbox_settle_needs(ready: &[((String, String), u64)], now: u64) -> Vec<String> {
    let over = |m: &InboxMsg| !m.needs.is_empty() && !inbox_asks(m) && fold_key(m).is_some_and(|k| ready.iter().any(|(r, since)| *r == k && m.at_ms < *since));
    let ids: Vec<String> = open_msgs().into_iter().filter(|m| over(m)).map(|m| m.id).collect();
    ids.into_iter().filter(|id| super::inbox::inbox_mark(id, true, true, now)).collect()
}

/// Every message waiting on the locked screen `about` ("screen:<machine>") archived at `now`: it's unlocked (#2007).
/// One that also asks you something stays. The ids it moved.
pub fn inbox_settle_screen(about: &str, came_before: u64, now: u64) -> Vec<String> {
    let ids: Vec<String> = open_msgs().into_iter().filter(|m| m.about == about && m.at_ms <= came_before && !inbox_asks(m)).map(|m| m.id).collect();
    ids.into_iter().filter(|id| super::inbox::inbox_mark(id, true, true, now)).collect()
}

/// Every message still in the Inbox (not archived), as kept.
pub fn open_msgs() -> Vec<InboxMsg> {
    with(|c| {
        let mut q = c.prepare("SELECT data FROM inbox WHERE done_ms IS NULL")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
    .iter()
    .filter_map(|d| serde_json::from_str(d).ok())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn lead(id: &str, title: &str, at_ms: u64) -> InboxMsg {
        InboxMsg { id: id.into(), kind: "msg".into(), session_id: "lead".into(), title: title.into(), at_ms, ..Default::default() }
    }

    #[test]
    fn what_a_message_is_about() {
        assert_eq!(fold_key(&lead("desk:cue:decision:k1", "High risk: Push it", 1)), Some(("desk:cue".into(), "decision:k1".into())), "each call its own: one that asks never hides another");
        assert_eq!(fold_key(&lead("desk:cue:when:1561:9:0", "Feature is done", 1)), Some(("desk:cue".into(), "#1561".into())));
        assert_eq!(fold_key(&lead("desk:cue:123:0", "Task #1670 waits on you", 1)), Some(("desk:cue".into(), "#1670".into())));
        assert_eq!(fold_key(&lead("desk:cue:123:0", "The iMac is offline ", 1)), Some(("desk:cue".into(), "title:the imac is offline".into())));
        assert_eq!(fold_key(&lead("msg:s1:5:0", "hi", 1)), Some(("msg:lead".into(), "title:hi".into())));
        assert_eq!(fold_key(&InboxMsg { kind: "loop".into(), ..lead("loop:r1", "x", 1) }), None);
        assert_eq!(fold_key(&InboxMsg { kind: "ask".into(), ..lead("ask:1", "x", 1) }), None);
        assert_eq!(fold_key(&lead("cue:machine:box", "box is nearly out of disk space", 1)), None, "one per machine already");
    }

    #[test]
    fn a_repeat_takes_the_place_of_the_one_before_and_carries_its_title() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-inbox-fold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        let file = InboxFile { name: "a.png".into(), path: "/x/a.png".into(), kind: "image".into(), size: 1 };
        assert!(inbox_put_folding(&InboxMsg { attachments: vec![file.clone()], ..lead("desk:cue:1:0", "Task #12 waits on you", 10) }, 10));
        assert!(inbox_put_folding(&lead("desk:cue:2:0", "Mocks ready", 20), 20));
        assert!(inbox_put_folding(&lead("desk:cue:when:12:30:0", "Task #12 is done", 30), 30));
        assert!(inbox_put_folding(&lead("desk:other:4:0", "Task #12 waits on you", 40), 40), "another Desk's lead: not a repeat");
        let shown = inbox_list(50);
        assert_eq!(shown.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["desk:other:4:0", "desk:cue:when:12:30:0", "desk:cue:2:0"], "the folded one is off the list and the Archive");
        let m = &shown[1];
        assert_eq!((m.earlier.clone(), m.attachments.clone(), m.read_ms), (vec![InboxEarlier { title: "Task #12 waits on you".into(), body: String::new(), at_ms: 10 }], vec![file], None));
        let gone = inbox_get("desk:cue:1:0").unwrap();
        assert_eq!((gone.folded_into.as_str(), gone.done_ms, gone.read_ms), ("desk:cue:when:12:30:0", Some(30), Some(30)), "kept, put away");
        // A question still waiting folds only into another question.
        assert!(inbox_put_folding(&lead("desk:cue:5:0", "Release 0.2, yes?", 50), 50));
        assert!(inbox_put_folding(&lead("desk:cue:6:0", "Release 0.2, yes?", 60), 60));
        assert!(inbox_put_folding(&InboxMsg { body: "Done.".into(), ..lead("desk:cue:7:0", "Release 0.2, yes?", 70) }, 70));
        let q = inbox_list(80).into_iter().filter(|m| m.title.starts_with("Release")).map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(q, ["desk:cue:7:0"], "the same question asked again is one");
        // Of what only you can do: news never takes its place, nor does it take a question's; a newer need does.
        let needs = |id: &str, title: &str, at: u64| InboxMsg { needs: "sign in".into(), ..lead(id, title, at) };
        assert!(inbox_put_folding(&needs("desk:cue:a1:0", "#30 needs you", 90), 90) && inbox_put_folding(&lead("desk:cue:when:30:91:0", "#30 is done", 91), 91));
        assert!(inbox_get("desk:cue:a1:0").unwrap().done_ms.is_none(), "news hides nothing that waits");
        assert!(inbox_put_folding(&needs("desk:cue:a2:0", "#30 still needs you", 92), 92));
        assert_eq!(inbox_get("desk:cue:a1:0").unwrap().folded_into, "desk:cue:a2:0");
        assert!(inbox_put_folding(&lead("desk:cue:a3:0", "#31 serif or sans?", 93), 93) && inbox_put_folding(&needs("desk:cue:a4:0", "#31 needs you", 94), 94));
        assert!(inbox_get("desk:cue:a3:0").unwrap().done_ms.is_none(), "the question still shows");
        // One locked screen is one message, whatever its title and whichever Desk says it.
        let screen = |id: &str, title: &str, at: u64| InboxMsg { about: "screen:here".into(), ..needs(id, title, at) };
        assert!(inbox_put_folding(&screen("desk:cue:b1:0", "This Mac's screen is locked", 95), 95) && inbox_put_folding(&screen("desk:other:b2:0", "Unlock this Mac when you're back", 96), 96));
        assert_eq!(inbox_get("desk:cue:b1:0").unwrap().folded_into, "desk:other:b2:0");
        assert!(inbox_settle_screen("screen:here", 95, 97).is_empty(), "it came later");
        assert_eq!(inbox_settle_screen("screen:here", 96, 97), ["desk:other:b2:0"]);
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
