//! What's kept so a line of an agent's is carried out once, across restarts (#2073): the turn ends Cue has handled, by
//! their host's record, and the lines each session's last turns sent (desk/hub/turn/once.rs).

use super::with;
use crate::desk::hub::turn::once::SaidTurn;
use crate::model::now_ms;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

pub(super) const SCHEMA: &str = "
-- The turn ends of hosted sessions Cue has carried out, each by the name of its host's record.
CREATE TABLE IF NOT EXISTS turn_ends (
  record      TEXT PRIMARY KEY,
  session_id  TEXT NOT NULL,
  at_ms       INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS turn_ends_at ON turn_ends(at_ms);
-- What each session's last turns said and which of their lines were carried out, as JSON.
CREATE TABLE IF NOT EXISTS turns_said (
  session_id  TEXT PRIMARY KEY,
  at_ms       INTEGER NOT NULL,
  turns       TEXT NOT NULL
);
";

/// How long either is kept: as long as cue-host keeps a session's log, which is all an old line can be read from.
const KEPT_MS: u64 = 30 * super::DAY_MS;

/// Whether the turn that ended in record `record` was carried out.
pub fn turn_end_done(record: &str) -> bool {
    with(|c| c.query_row("SELECT 1 FROM turn_ends WHERE record = ?1", params![record], |_| Ok(())).optional()).flatten().is_some()
}

/// Session `sid`'s turn that ended in record `record` is carried out.
pub fn put_turn_end(record: &str, sid: &str) {
    with(|c| c.execute("INSERT OR IGNORE INTO turn_ends (record, session_id, at_ms) VALUES (?1, ?2, ?3)", params![record, sid, now_ms() as i64]));
}

/// Session `sid`'s last turns as they are now.
pub fn put_turns_said(sid: &str, turns: &[SaidTurn]) {
    let Ok(data) = serde_json::to_string(turns) else { return };
    with(|c| c.execute("INSERT OR REPLACE INTO turns_said (session_id, at_ms, turns) VALUES (?1, ?2, ?3)", params![sid, now_ms() as i64, data]));
}

/// Every session's last turns, at launch; what's too old to be read again is let go.
pub fn turns_said() -> HashMap<String, Vec<SaidTurn>> {
    let old = now_ms().saturating_sub(KEPT_MS) as i64;
    with(|c| {
        c.execute("DELETE FROM turn_ends WHERE at_ms < ?1", params![old])?;
        c.execute("DELETE FROM turns_said WHERE at_ms < ?1", params![old])?;
        let mut q = c.prepare("SELECT session_id, turns FROM turns_said")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.flatten().filter_map(|(sid, data)| Some((sid, serde_json::from_str(&data).ok()?))).collect())
    })
    .unwrap_or_default()
}
