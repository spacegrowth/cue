//! The Inbox's messages (the inbox table, hub/inbox.rs writes them): a loop's run that ended, a message a session
//! was asked to send, a permission or one-way decision you answered. Each kept whole as JSON beside the columns a
//! list needs. One you archived (`done_ms`, the Inbox's Archive) is kept for good and can be restored; nothing is
//! dropped. One left three days archives itself, unless it's a question still waiting on you (#1673). One said again
//! folds into the newer one (inbox_fold.rs, #1674): put away and listed nowhere, its title kept on the newer one.

use super::with;
use crate::model::asks_you;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

/// The Inbox's table, made with Cue's own when the database opens (schema.rs `set_up`).
pub(super) const SCHEMA: &str = r#"
-- The Inbox's messages (see hub/inbox.rs): when each came, when it was archived (NULL: not yet), and the message
-- whole as JSON.
CREATE TABLE IF NOT EXISTS inbox (
  id            TEXT PRIMARY KEY,
  at_ms         INTEGER NOT NULL,
  done_ms       INTEGER,
  data          TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS inbox_at ON inbox(at_ms);
"#;

/// How long a message stays in the Inbox before it archives itself (a question still waiting on you never does).
pub const INBOX_ARCHIVE_MS: u64 = 3 * 24 * 3600 * 1000;
/// The most archived messages the window is handed, the newest first: older ones stay kept, only not listed.
pub const ARCHIVE_SHOWN: usize = 500;
/// The start of the id of Cue's own message about a machine (#1855, desk/hub/landing/machine_inbox.rs): one per
/// machine, archived by Cue once what it says clears, never by itself after three days.
pub const MACHINE_MSG: &str = "cue:machine:";
/// How long a message you asked to be told (`told`) stays once you've read it: long enough to finish with it (#2007).
pub const TOLD_READ_MS: u64 = 5 * 60 * 1000;

/// One message in the Inbox (the inbox table).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InboxMsg {
    /// `loop:<run id>`, `msg:<session id>:<when>:<n>` or `ask:<what was asked>`.
    pub id: String,
    /// "loop" (a run ended or stopped), "msg" (a session was asked to send it), "ask" (an answer you gave).
    pub kind: String,
    /// The run it's about ("" none) and the session it came from.
    pub run_id: String,
    pub session_id: String,
    pub title: String,
    pub body: String,
    /// Your answer to an "ask" ("Allowed", "Denied", "Approved"…); "" otherwise.
    pub said: String,
    pub at_ms: u64,
    /// When you read it, and when it was archived (Archive, Clear all, or by itself after three days).
    pub read_ms: Option<u64>,
    pub done_ms: Option<u64>,
    /// It archived itself after three days (not by your hand).
    pub auto_archived: bool,
    /// When you last brought it back from the Archive: its three days count from then.
    pub restored_ms: Option<u64>,
    /// The files it came with (a message's `ATTACH:` lines), copied into Cue's own folder (`inbox_files_dir`) so they
    /// outlive the run. Empty for most.
    pub attachments: Vec<InboxFile>,
    /// What the same sender said about the same thing before, folded into this one (inbox_fold.rs, #1674), oldest
    /// first. Empty for most.
    pub earlier: Vec<InboxEarlier>,
    /// The newer message this one was folded into: put away, and off the list and the Archive. "" for most.
    pub folded_into: String,
    /// What only you can do before the work goes on, as its sender said it (`| needs: …`, #2007): it stays till that's
    /// settled. "" for a question (its words ask) and for news.
    pub needs: String,
    /// News you asked to be told: it stays till you've read it, then goes by itself (`TOLD_READ_MS`).
    pub told: bool,
    /// Your words that asked for it, as its sender quoted them ("" when it answered them in the same turn).
    pub asked: String,
    /// The locked screen it waits on, "screen:<machine>" ("here" for this Mac), so two messages about one screen are
    /// one (inbox_fold.rs). "" for most.
    pub about: String,
}

/// A message folded into a newer one, as that one keeps it: its title, its words and when it came.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InboxEarlier {
    pub title: String,
    pub body: String,
    pub at_ms: u64,
}

/// A file a message came with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InboxFile {
    /// Its file name, as it was sent.
    pub name: String,
    /// Where Cue keeps its copy ("" when it couldn't be read: `kind` is "missing").
    pub path: String,
    /// "image" (png, jpg, gif, webp), "svg", "html", "file" (anything else) or "missing".
    pub kind: String,
    /// Its size in bytes.
    pub size: u64,
}

/// The folder message `id`'s files are copied into: one per message under Cue's own `inbox/`, gone with it.
pub fn inbox_files_dir(id: &str) -> std::path::PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    crate::server::cue_dir().join("inbox").join(safe)
}

/// Message `m` kept: new, or in place of the one with its id. False when the database couldn't take it.
pub fn inbox_put(m: &InboxMsg) -> bool {
    inbox_change(&m.id, |_| Some(m.clone()))
}

/// The message kept under `id` read, changed by `f` and written as one step, so nothing written meanwhile (a mark of
/// yours, its run ending again) is lost between the two. `f` gets it as kept (None: there's none) and gives what to
/// keep under `id`, or None to leave it. Whether anything was written.
pub fn inbox_change(id: &str, f: impl Fn(Option<InboxMsg>) -> Option<InboxMsg>) -> bool {
    with(|c| {
        let tx = c.unchecked_transaction()?;
        let was = tx.query_row("SELECT data FROM inbox WHERE id = ?1", params![id], |r| r.get::<_, String>(0)).optional()?;
        let Some(m) = f(was.and_then(|d| serde_json::from_str(&d).ok())) else { return Ok(false) };
        let data = serde_json::to_string(&m).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        tx.execute(
            "INSERT INTO inbox (id, at_ms, done_ms, data) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET at_ms = ?2, done_ms = ?3, data = ?4",
            params![id, m.at_ms as i64, m.done_ms.map(|d| d as i64), data],
        )?;
        tx.commit()?;
        Ok(true)
    })
    .unwrap_or(false)
}

/// One message by its id.
pub fn inbox_get(id: &str) -> Option<InboxMsg> {
    let data = with(|c| c.query_row("SELECT data FROM inbox WHERE id = ?1", params![id], |r| r.get::<_, String>(0)).map(Some).or_else(|e| if e == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(e) }))??;
    serde_json::from_str(&data).ok()
}

/// The Inbox at `now`, the newest first: every message not archived, and the newest ARCHIVE_SHOWN archived ones.
/// Nothing is dropped. Those left three days archive themselves first (`inbox_sweep`).
pub fn inbox_list(now: u64) -> Vec<InboxMsg> {
    inbox_sweep(now);
    with(|c| {
        let mut q = c.prepare(
            "SELECT data FROM (SELECT data, at_ms, id FROM inbox WHERE done_ms IS NULL
               UNION ALL SELECT * FROM (SELECT data, at_ms, id FROM inbox WHERE done_ms IS NOT NULL
                 AND COALESCE(json_extract(data, '$.folded_into'), '') = '' ORDER BY at_ms DESC, id DESC LIMIT ?1))
             ORDER BY at_ms DESC, id DESC",
        )?;
        let rows = q.query_map(params![ARCHIVE_SHOWN as i64], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
    .iter()
    .filter_map(|d| serde_json::from_str(d).ok())
    .collect()
}

/// A message that's a question of the Desk lead's (`desk:` ids), not yet put away. It goes once you answer the lead
/// (inbox/questions.js `inbLeadAsks`, the same rule).
pub fn inbox_asks(m: &InboxMsg) -> bool {
    m.done_ms.is_none() && m.kind == "msg" && m.id.starts_with("desk:") && asks_you(&format!("{}\n{}", m.title, m.body))
}

/// A message work still waits on: a question of the Desk lead's, or one that says what only you can do (`needs`), not
/// yet put away. It never archives itself, nor with Clear all.
pub fn inbox_waits_on_you(m: &InboxMsg) -> bool {
    inbox_asks(m) || (m.done_ms.is_none() && !m.needs.is_empty())
}

/// Whether message `m` has had its time at `now`: one you asked to be told, a while after you read it (never before);
/// any other, three days after it came or you restored it, but one work still waits on and Cue's own message about a
/// machine (it goes once the machine's fixed).
fn over(m: &InboxMsg, now: u64) -> bool {
    if m.done_ms.is_some() || inbox_waits_on_you(m) || m.id.starts_with(MACHINE_MSG) {
        return false;
    }
    let since = m.restored_ms.unwrap_or(0);
    if m.told && since == 0 {
        return m.read_ms.is_some_and(|r| r + TOLD_READ_MS <= now);
    }
    since.max(m.at_ms) < now.saturating_sub(INBOX_ARCHIVE_MS)
}

/// Every message in the Inbox whose time is up (`over`) archived by itself at `now`. The ids it moved.
pub fn inbox_sweep(now: u64) -> Vec<String> {
    let old = with(|c| {
        let mut q = c.prepare("SELECT data FROM inbox WHERE done_ms IS NULL")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default();
    let ids: Vec<String> = old.iter().filter_map(|d| serde_json::from_str::<InboxMsg>(d).ok()).filter(|m| over(m, now)).map(|m| m.id).collect();
    ids.into_iter()
        .filter(|id| {
            inbox_change(id, |was| {
                let mut m = was.filter(|m| over(m, now))?;
                (m.done_ms, m.auto_archived) = (Some(now), true);
                Some(m)
            })
        })
        .collect()
}

/// Every message in the Inbox archived at `now` (Clear all), but what work still waits on. How many moved.
pub fn inbox_clear(now: u64) -> usize {
    let ids = with(|c| {
        let mut q = c.prepare("SELECT id FROM inbox WHERE done_ms IS NULL")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default();
    let clear = |id: &String| {
        inbox_change(id, |was| {
            let mut m = was.filter(|m| m.done_ms.is_none() && !inbox_waits_on_you(m))?;
            m.done_ms = Some(now);
            m.read_ms.get_or_insert(now);
            Some(m)
        })
    };
    ids.iter().filter(|id| clear(id)).count()
}

/// Message `id` brought back from the Archive at `now`: in the Inbox again, read as it was, its three days counted
/// from now. Whether it was archived.
pub fn inbox_restore(id: &str, now: u64) -> bool {
    inbox_change(id, |was| {
        let mut m = was.filter(|m| m.done_ms.is_some())?;
        (m.done_ms, m.auto_archived, m.restored_ms) = (None, false, Some(now));
        Some(m)
    })
}

/// Message `id` marked at `now`: `read` sets when you read it; `done` archives it, and reads it too. Each only once:
/// one already read or archived keeps its time. Neither: it's marked as unread again, while it isn't archived (only
/// `inbox_restore` brings one back). Whether anything changed.
pub fn inbox_mark(id: &str, read: bool, done: bool, now: u64) -> bool {
    inbox_change(id, |was| {
        let mut m = was?;
        let before = (m.read_ms, m.done_ms);
        if read || done {
            m.read_ms.get_or_insert(now);
        } else if m.done_ms.is_none() {
            // Marked as unread: only while it's still in the Inbox (one archived stays read).
            m.read_ms = None;
        }
        if done {
            m.done_ms.get_or_insert(now);
        }
        ((m.read_ms, m.done_ms) != before).then_some(m)
    })
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use rusqlite::Connection;

    /// A fresh data folder for a test named `name`, CUE_HOME pointed at it.
    fn home(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cue-db-inbox-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        dir
    }

    /// The test's data folder put away.
    fn leave(dir: &std::path::Path) {
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(dir);
    }

    fn msg(id: &str, at_ms: u64) -> InboxMsg {
        InboxMsg { id: id.into(), kind: "msg".into(), session_id: "s1".into(), title: "Build is green".into(), at_ms, ..Default::default() }
    }

    #[test]
    fn messages_list_newest_first_and_an_archived_one_is_kept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("list");
        let day = 24 * 3600 * 1000;
        let now = 100 * day;
        assert!(inbox_put(&msg("a", now - day)) && inbox_put(&msg("b", now - 2 * day + 1)) && inbox_put(&msg("c", now - 2 * day)));
        assert_eq!(inbox_list(now).iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        // Read once: a second read keeps the first time. Done (Archive) marks it read too.
        assert!(inbox_mark("a", true, false, now - day));
        assert!(!inbox_mark("a", true, false, now), "nothing changed");
        // Marked as unread, then read again: one still in the Inbox goes back and forth.
        assert!(inbox_mark("a", false, false, now) && inbox_get("a").unwrap().read_ms.is_none());
        assert!(!inbox_mark("a", false, false, now), "unread already");
        assert!(inbox_mark("a", true, false, now - day));
        assert!(inbox_mark("b", false, true, now - day));
        // Archived again: its time isn't started over. And nothing is cleared by a false.
        assert!(!inbox_mark("b", true, true, now) && !inbox_mark("b", false, false, now));
        assert!(!inbox_mark("gone", true, true, now));
        // A year on, it's still kept (the rest archived themselves meanwhile).
        let later = now + 365 * day;
        let kept = inbox_list(later);
        assert_eq!(kept.iter().map(|m| (m.id.as_str(), m.done_ms)).collect::<Vec<_>>(), [("a", Some(later)), ("b", Some(now - day)), ("c", Some(later))]);
        assert!(!kept[1].auto_archived && kept[0].auto_archived);
        // The same id again takes its place.
        assert!(inbox_put(&InboxMsg { title: "Build is red".into(), ..msg("a", later) }));
        assert_eq!(inbox_list(later).iter().map(|m| (m.id.as_str(), m.title.as_str(), m.read_ms)).collect::<Vec<_>>()[0], ("a", "Build is red", None));
        leave(&dir);
    }

    #[test]
    fn three_days_on_a_message_archives_itself_but_a_question_waiting_on_you_stays() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("sweep");
        let day = 24 * 3600 * 1000;
        let now = 100 * day;
        let lead = |id: &str, title: &str, body: &str| InboxMsg { id: id.into(), kind: "msg".into(), title: title.into(), body: body.into(), at_ms: now - 4 * day, ..Default::default() };
        assert!(inbox_put(&msg("fresh", now - 2 * day)) && inbox_put(&msg("old", now - 4 * day)));
        assert!(inbox_put(&lead("desk:p:1:0", "Release 0.2?", "")) && inbox_put(&lead("desk:p:2:0", "Release ready", "Ship it now? Or wait for #12.")));
        assert!(inbox_put(&lead("desk:p:3:0", "Release shipped", "What changed: see notes.md?x=1")));
        assert!(inbox_put(&lead("msg:s1:4:0", "Can I go on?", "")), "a session's question is a message: it archives");
        assert!(inbox_put(&lead("cue:machine:box", "box is nearly out of disk space", "")), "Cue's own about a machine: it goes once fixed");
        let moved = inbox_sweep(now);
        assert_eq!(moved.iter().map(String::as_str).collect::<std::collections::BTreeSet<_>>(), ["desk:p:3:0", "msg:s1:4:0", "old"].into());
        let open: Vec<_> = inbox_list(now).into_iter().filter(|m| m.done_ms.is_none()).map(|m| m.id).collect();
        assert_eq!(open, ["fresh", "desk:p:2:0", "desk:p:1:0", "cue:machine:box"]);
        assert!(inbox_get("old").unwrap().auto_archived && inbox_get("old").unwrap().read_ms.is_none(), "archived, not read");
        assert!(inbox_sweep(now).is_empty(), "once");
        // Restored: in the Inbox again for three days from now, then it goes again.
        assert!(inbox_restore("old", now) && !inbox_restore("old", now) && !inbox_restore("fresh", now));
        let back = inbox_get("old").unwrap();
        assert_eq!((back.done_ms, back.auto_archived, back.restored_ms), (None, false, Some(now)));
        assert!(!inbox_sweep(now + 2 * day).contains(&"old".to_string()), "restored two days ago: stays");
        assert!(inbox_sweep(now + 4 * day).contains(&"old".to_string()));
        // The question answered (the window archives it): archived like any other, and restorable.
        assert!(inbox_mark("desk:p:1:0", true, true, now) && inbox_restore("desk:p:1:0", now));
        leave(&dir);
    }

    #[test]
    fn what_you_asked_to_be_told_goes_once_read_and_what_work_waits_on_stays() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("told");
        let day = 24 * 3600 * 1000;
        let now = 100 * day;
        let old = now - 9 * day;
        assert!(inbox_put(&InboxMsg { told: true, ..msg("desk:p:1:0", old) }) && inbox_put(&InboxMsg { needs: "unlock this Mac".into(), ..msg("desk:p:2:0", old) }));
        assert!(inbox_sweep(now).is_empty(), "news you asked for waits till you read it");
        assert!(inbox_mark("desk:p:1:0", true, false, now) && inbox_mark("desk:p:2:0", true, false, now));
        assert!(inbox_sweep(now + TOLD_READ_MS - 1).is_empty(), "still being read");
        assert_eq!(inbox_sweep(now + TOLD_READ_MS), ["desk:p:1:0"], "read: it goes, what work waits on stays");
        assert_eq!(inbox_clear(now + day), 0, "nor with Clear all");
        assert!(inbox_restore("desk:p:1:0", now + day) && inbox_sweep(now + 2 * day).is_empty(), "brought back: three days again");
        leave(&dir);
    }

    #[test]
    fn a_message_kept_before_the_rule_leaves_only_as_it_did() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("before-rule");
        let day = 24 * 3600 * 1000;
        let now = 100 * day;
        // As #1944's Cue wrote them, read and unread: none of the new fields.
        for (id, read) in [("desk:p:when:7:1:0", "null"), ("desk:p:decision:k1", "8640000000"), ("desk:p:2:0", "8640000000")] {
            let m: InboxMsg = serde_json::from_str(&format!(r#"{{"id":"{id}","kind":"msg","title":"Header is in","at_ms":{},"read_ms":{read}}}"#, now - day)).unwrap();
            assert!(!m.told && m.needs.is_empty() && inbox_put(&m));
        }
        assert!(inbox_sweep(now).is_empty());
        assert_eq!(inbox_list(now).iter().filter(|m| m.done_ms.is_none()).count(), 3);
        assert_eq!(inbox_sweep(now + 3 * day).len(), 3, "after its three days, as before");
        leave(&dir);
    }

    #[test]
    fn clear_all_archives_the_inbox_but_a_question_waiting_on_you() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("clear");
        assert!(inbox_put(&msg("a", 5)) && inbox_put(&msg("b", 6)));
        assert!(inbox_put(&InboxMsg { id: "desk:p:1:0".into(), kind: "msg".into(), title: "Which one, B or C?".into(), at_ms: 7, ..Default::default() }));
        assert!(inbox_mark("b", false, true, 6));
        assert_eq!(inbox_clear(10), 1, "only a: b was archived already, the question stays");
        let a = inbox_get("a").unwrap();
        assert_eq!((a.done_ms, a.read_ms, a.auto_archived), (Some(10), Some(10), false));
        assert_eq!(inbox_get("b").unwrap().done_ms, Some(6));
        assert_eq!(inbox_get("desk:p:1:0").unwrap().done_ms, None);
        assert_eq!(inbox_clear(11), 0);
        leave(&dir);
    }

    #[test]
    fn the_window_is_handed_the_newest_archived_ones_and_the_rest_stay_kept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("shown");
        for n in 0..ARCHIVE_SHOWN + 3 {
            assert!(inbox_put(&InboxMsg { done_ms: Some(1), ..msg(&format!("d{n:04}"), 10 + n as u64) }));
        }
        assert!(inbox_put(&msg("new", 1)));
        let got = inbox_list(100);
        assert_eq!(got.len(), ARCHIVE_SHOWN + 1);
        assert!(got.iter().any(|m| m.id == "new") && !got.iter().any(|m| m.id == "d0000"));
        assert!(inbox_get("d0000").is_some(), "kept, only not listed");
        leave(&dir);
    }

    #[test]
    fn a_message_kept_before_files_reads_with_none_and_an_archived_ones_files_stay() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("files");
        let day = 24 * 3600 * 1000;
        // As #1513 wrote it: no attachments field (nor #1673's archive fields).
        let old: InboxMsg = serde_json::from_str(r#"{"id":"o","kind":"msg","title":"Old","at_ms":1}"#).unwrap();
        assert!(old.attachments.is_empty() && !old.auto_archived && old.restored_ms.is_none());
        let files = inbox_files_dir("msg:s1:5:0");
        assert!(files.starts_with(dir.join("inbox")) && !files.file_name().unwrap().to_string_lossy().contains(':'), "{files:?}");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("0-chart.svg"), "<svg/>").unwrap();
        let file = InboxFile { name: "chart.svg".into(), path: files.join("0-chart.svg").to_string_lossy().into(), kind: "svg".into(), size: 6 };
        assert!(inbox_put(&InboxMsg { attachments: vec![file.clone()], ..msg("msg:s1:5:0", 10 * day) }));
        assert_eq!(inbox_get("msg:s1:5:0").unwrap().attachments, vec![file]);
        assert!(inbox_mark("msg:s1:5:0", false, true, 10 * day));
        inbox_list(400 * day);
        assert!(inbox_get("msg:s1:5:0").is_some() && files.exists(), "archived long ago: kept, and its files too");
        leave(&dir);
    }

    #[test]
    fn a_database_from_before_the_inbox_gains_the_table_and_keeps_what_it_had() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("before");
        // An older file: a loop in it, no inbox table.
        {
            let c = Connection::open(path()).unwrap();
            c.execute_batch("CREATE TABLE loops (id TEXT PRIMARY KEY, project TEXT NOT NULL DEFAULT '', session_id TEXT, goal TEXT NOT NULL,
                  check_cmd TEXT NOT NULL, max_rounds INTEGER NOT NULL DEFAULT 5, on_green TEXT NOT NULL DEFAULT 'wait', reviewer_model TEXT,
                  created_ms INTEGER NOT NULL, updated_ms INTEGER NOT NULL, data TEXT NOT NULL DEFAULT '{}');
                INSERT INTO loops (id, project, goal, check_cmd, created_ms, updated_ms) VALUES ('l1', 'proj', 'Make the suite pass', 'true', 1, 1);
                PRAGMA user_version = 8;").unwrap();
            let has: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'inbox'", [], |r| r.get(0)).unwrap();
            assert_eq!(has, 0, "the old file has no inbox table");
        }
        reset();
        assert!(inbox_list(10).is_empty(), "opens, and the table is there");
        assert_eq!(loops().len(), 1);
        assert!(inbox_put(&msg("a", 5)));
        // Kept across the database being opened again.
        reset();
        assert_eq!(inbox_list(10), vec![msg("a", 5)]);
        leave(&dir);
    }
}
