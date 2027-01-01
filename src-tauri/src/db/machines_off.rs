//! The machines taking no new session, and why (#2118, desk/hub/landing/health.rs): kept over a restart, so the Desks
//! told one went off are told it's back, whenever it is.

use super::with;
use crate::desk::hub::landing::health::{kind_named, Off};
use rusqlite::params;
use std::collections::HashMap;

pub(super) const SCHEMA: &str = "
-- Each machine taking no new session now ('' for this Mac): what's wrong, in words, and since when (ms).
CREATE TABLE IF NOT EXISTS machines_off (
  machine     TEXT PRIMARY KEY,
  kind        TEXT NOT NULL,
  why         TEXT NOT NULL,
  since_ms    INTEGER NOT NULL
);
";

/// The machines off as Cue last saved them, each due to be asked again at once.
pub fn machines_off() -> HashMap<String, Off> {
    with(|c| {
        let mut q = c.prepare("SELECT machine, kind, why, since_ms FROM machines_off")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?;
        Ok(rows.flatten().filter_map(|(m, kind, why, since)| Some((m, Off { kind: kind_named(&kind)?, why, since: since as u64, asked: 0 }))).collect())
    })
    .unwrap_or_default()
}

/// The machines off now, saved whole in place of what was, in one transaction.
pub fn save_machines_off(off: &HashMap<String, Off>) -> Result<(), String> {
    with(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute("DELETE FROM machines_off", [])?;
        for (m, o) in off {
            tx.execute("INSERT INTO machines_off (machine, kind, why, since_ms) VALUES (?1, ?2, ?3, ?4)", params![m, o.kind, o.why, o.since as i64])?;
        }
        tx.commit()
    })
    .ok_or_else(|| "the database refused it".to_string())
}
