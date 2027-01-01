//! Pushes that couldn't get through and wait for the connection (#2126, desk/hub/landing/no_link.rs): kept over a
//! restart, so what you said yes to, or what goes by itself after a landing, still goes.

use super::with;
use crate::desk::hub::landing::no_link::PushWait;
use rusqlite::params;

pub(super) const SCHEMA: &str = "
-- Each push waiting for the connection: its Desk, the main checkout, the branch ('' for the main line), the item it's
-- for ('' for none) and, when you were asked, the commit you said yes to.
CREATE TABLE IF NOT EXISTS push_waits (
  desk        TEXT NOT NULL,
  top         TEXT NOT NULL,
  branch      TEXT NOT NULL,
  item        TEXT NOT NULL,
  tip         TEXT NOT NULL,
  PRIMARY KEY (desk, top, branch, item)
);
";

pub fn push_waits() -> Vec<PushWait> {
    with(|c| {
        let mut q = c.prepare("SELECT desk, top, branch, item, tip FROM push_waits")?;
        let rows = q.query_map([], |r| Ok(PushWait { desk: r.get(0)?, top: r.get(1)?, branch: r.get(2)?, item: r.get(3)?, tip: r.get(4)? }))?;
        rows.collect()
    })
    .unwrap_or_default()
}

pub fn put_push_wait(w: &PushWait) {
    with(|c| c.execute("INSERT OR REPLACE INTO push_waits (desk, top, branch, item, tip) VALUES (?1, ?2, ?3, ?4, ?5)", params![w.desk, w.top, w.branch, w.item, w.tip]));
}

pub fn drop_push_wait(w: &PushWait) {
    with(|c| c.execute("DELETE FROM push_waits WHERE desk = ?1 AND top = ?2 AND branch = ?3 AND item = ?4", params![w.desk, w.top, w.branch, w.item]));
}
