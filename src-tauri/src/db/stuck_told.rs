//! The Desk items whose holder the lead was told is stuck (#2174, desk/hub/stall/stuck.rs): kept over a restart, so
//! the same quiet spell isn't told again once Cue is back.

use super::with;
use rusqlite::params;
use std::collections::HashMap;

pub(super) const SCHEMA: &str = "
-- Each item the lead was told is stuck: its holder then, and the stuck spell (when it last showed output, or the
-- prompt it sits on).
CREATE TABLE IF NOT EXISTS stuck_told (
  item        TEXT PRIMARY KEY,
  holder      TEXT NOT NULL,
  spell       TEXT NOT NULL
);
";

/// Item → (its holder, the spell told), as last kept.
pub fn stuck_told() -> HashMap<String, (String, String)> {
    with(|c| {
        let mut q = c.prepare("SELECT item, holder, spell FROM stuck_told")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?;
        rows.collect()
    })
    .unwrap_or_default()
}

/// What's told now, in place of what was kept.
pub fn put_stuck_told(told: &HashMap<String, (String, String)>) {
    with(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute("DELETE FROM stuck_told", [])?;
        for (item, (holder, spell)) in told {
            tx.execute("INSERT INTO stuck_told (item, holder, spell) VALUES (?1, ?2, ?3)", params![item, holder, spell])?;
        }
        tx.commit()
    });
}
