//! The Inbox's messages (the inbox table, hub/inbox.rs writes them): a loop's run that ended, a message a session
//! was asked to send, a permission or one-way decision you answered. Each kept whole as JSON beside the columns a
//! list needs; one you marked Done stays a week (under Earlier), then goes.

use super::with;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

/// The Inbox's table, made with Cue's own when the database opens (schema.rs `set_up`).
pub(super) const SCHEMA: &str = r#"
-- The Inbox's messages (see hub/inbox.rs): when each came, when you marked it Done (NULL: not yet), and the message
-- whole as JSON.
CREATE TABLE IF NOT EXISTS inbox (
  id            TEXT PRIMARY KEY,
  at_ms         INTEGER NOT NULL,
  done_ms       INTEGER,
  data          TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS inbox_at ON inbox(at_ms);
"#;

/// How long a message you marked Done stays (under Earlier) before it's dropped.
pub const INBOX_KEEP_MS: u64 = 7 * 24 * 3600 * 1000;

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
    /// When you read it, and when you marked it Done.
    pub read_ms: Option<u64>,
    pub done_ms: Option<u64>,
    /// The files it came with (a message's `ATTACH:` lines), copied into Cue's own folder (`inbox_files_dir`) so they
    /// outlive the run. Empty for most.
    pub attachments: Vec<InboxFile>,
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

/// The Inbox at `now`, the newest first: every message not Done, and those marked Done within the last week. Older
/// Done ones are dropped from the table here, and the files they came with from Cue's folder.
pub fn inbox_list(now: u64) -> Vec<InboxMsg> {
    let before = now.saturating_sub(INBOX_KEEP_MS) as i64;
    with(|c| {
        let mut old = c.prepare("SELECT id FROM inbox WHERE done_ms IS NOT NULL AND done_ms < ?1")?;
        for id in old.query_map(params![before], |r| r.get::<_, String>(0))?.flatten() {
            let _ = std::fs::remove_dir_all(inbox_files_dir(&id));
        }
        c.execute("DELETE FROM inbox WHERE done_ms IS NOT NULL AND done_ms < ?1", params![before])?;
        let mut q = c.prepare("SELECT data FROM inbox ORDER BY at_ms DESC, id DESC")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
    .iter()
    .filter_map(|d| serde_json::from_str(d).ok())
    .collect()
}

/// Message `id` marked at `now`: `read` sets when you read it; `done` marks it Done, and read too. Each only once:
/// one already read or Done keeps its time (its week under Earlier isn't started over). Neither: it's marked as
/// unread again, while it isn't Done (Done is never cleared). Whether anything changed.
pub fn inbox_mark(id: &str, read: bool, done: bool, now: u64) -> bool {
    inbox_change(id, |was| {
        let mut m = was?;
        let before = (m.read_ms, m.done_ms);
        if read || done {
            m.read_ms.get_or_insert(now);
        } else if m.done_ms.is_none() {
            // Marked as unread: only while it's still in the Inbox (one put away stays read).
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
    fn messages_list_newest_first_and_a_done_one_goes_after_a_week() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("list");
        let day = 24 * 3600 * 1000;
        let now = 100 * day;
        assert!(inbox_put(&msg("a", now - 3 * day)) && inbox_put(&msg("b", now - 2 * day)) && inbox_put(&msg("c", now - 30 * day)));
        assert_eq!(inbox_list(now).iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["b", "a", "c"], "an old one not done stays");
        // Read once: a second read keeps the first time. Done marks it read too.
        assert!(inbox_mark("a", true, false, now - day));
        assert!(!inbox_mark("a", true, false, now), "nothing changed");
        // Marked as unread, then read again: one still in the Inbox goes back and forth.
        assert!(inbox_mark("a", false, false, now) && inbox_get("a").unwrap().read_ms.is_none());
        assert!(!inbox_mark("a", false, false, now), "unread already");
        assert!(inbox_mark("a", true, false, now - day));
        assert!(inbox_mark("b", false, true, now - 8 * day));
        assert!(inbox_mark("c", false, true, now - 6 * day));
        // Done again: its week isn't started over. And nothing is cleared by a false.
        assert!(!inbox_mark("c", true, true, now) && !inbox_mark("c", false, false, now));
        assert!(!inbox_mark("gone", true, true, now));
        let kept = inbox_list(now);
        assert_eq!(kept.iter().map(|m| (m.id.as_str(), m.read_ms, m.done_ms)).collect::<Vec<_>>(), [("a", Some(now - day), None), ("c", Some(now - 6 * day), Some(now - 6 * day))]);
        assert_eq!(inbox_get("b"), None, "done over a week ago: dropped from the table");
        // The same id again takes its place.
        assert!(inbox_put(&InboxMsg { title: "Build is red".into(), ..msg("a", now) }));
        assert_eq!(inbox_list(now).iter().map(|m| (m.id.as_str(), m.title.as_str(), m.read_ms)).collect::<Vec<_>>()[0], ("a", "Build is red", None));
        leave(&dir);
    }

    #[test]
    fn a_message_kept_before_files_reads_with_none_and_a_dropped_ones_files_go_with_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = home("files");
        let day = 24 * 3600 * 1000;
        // As #1513 wrote it: no attachments field.
        let old: InboxMsg = serde_json::from_str(r#"{"id":"o","kind":"msg","title":"Old","at_ms":1}"#).unwrap();
        assert!(old.attachments.is_empty());
        let files = inbox_files_dir("msg:s1:5:0");
        assert!(files.starts_with(dir.join("inbox")) && !files.file_name().unwrap().to_string_lossy().contains(':'), "{files:?}");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::write(files.join("0-chart.svg"), "<svg/>").unwrap();
        let file = InboxFile { name: "chart.svg".into(), path: files.join("0-chart.svg").to_string_lossy().into(), kind: "svg".into(), size: 6 };
        assert!(inbox_put(&InboxMsg { attachments: vec![file.clone()], ..msg("msg:s1:5:0", 10 * day) }));
        assert_eq!(inbox_get("msg:s1:5:0").unwrap().attachments, vec![file]);
        assert!(inbox_mark("msg:s1:5:0", false, true, 10 * day));
        inbox_list(12 * day);
        assert!(files.exists(), "Done two days ago: kept");
        inbox_list(18 * day);
        assert!(inbox_get("msg:s1:5:0").is_none() && !files.exists(), "dropped, and its files too");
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
