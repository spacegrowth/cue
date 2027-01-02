//! Everything Cue keeps lives in one SQLite file, cue.db in Cue's data folder: answered history, live sessions
//! (so a restart or crash doesn't forget them), every session's full conversation, and your
//! unsent drafts. Settings stay in config.json (the Pi extension and hooks read it directly) and
//! images stay as files in uploads/ (rows hold their paths).
//!
//! Sessions are never deleted, only marked ended, and `exchanges` is an append-only log of every
//! session's back-and-forth (the window shows the last few). Both are there for the agents that
//! drive other agents (a lead and its helpers): who led whom, and what each one said.
//!
//! Here: the one connection and how every call runs on it. Opening it and its tables are in `schema`; the
//! queries live by area in `items`, `live`, `search`, `drafts`, `commands`, `handoffs` and `insights`.

mod commands;
mod desk;
pub use self::desk::{desk_put_space, desk_spaces, desk_delete, desk_holds, desk_save_holds, desk_bands, desk_save_bands, desk_asked, desk_save_asked, desk_lead_relays, desk_lead_yours, session_names};
#[cfg(test)]
pub use self::desk::desk_bands_forget;
mod drafts;
mod handoffs;
mod insights;
mod items;
mod live;
// Cue's folder and files made yours alone (0700 / 0600).
pub(crate) mod modes;
pub use self::modes::{private_dir, private_file, write_private, tighten_modes};
mod machines_off;
pub use self::machines_off::{machines_off, save_machines_off};
mod answers_on_way;
#[cfg(test)]
pub use self::answers_on_way::answer_on_way_kept;
pub use self::answers_on_way::{drop_answers_on_way, put_answer_on_way, take_answer_on_way};
mod push_waits;
pub use self::push_waits::{drop_push_wait, push_waits, put_push_wait};
mod said_once;
mod stuck_told;
pub use self::stuck_told::{put_stuck_told, stuck_told};
pub use self::said_once::{turn_end_done, put_turn_end, put_turns_said, turns_said};
mod schema;
#[cfg(test)]
pub use self::schema::tests_seam;
mod search;
// Loops' tables and queries: the loops and their notes (loops.rs), their runs (loop_runs.rs).
pub(crate) mod loops;
pub use self::loops::*;
mod loop_runs;
pub use self::loop_runs::*;
// The Inbox's table and queries.
mod inbox;
pub use self::inbox::*;
// Repeats folded into one (#1674).
mod inbox_fold;
pub use self::inbox_fold::*;

pub use self::commands::{commands, set_commands, all_commands, stale_commands};
pub use self::desk::{desk_put_item, desk_save, desk_number_high, desk_feed_marks, desk_feed_load, desk_put_numbered, desk_get_item, desk_pieces, desk_put_kept, desk_drop_kept, desk_kept, desk_put_decision, desk_sent_to, desk_put_lead, desk_drop_lead, desk_unpast_lead, desk_lead_before, session_log_span, desk_load, desk_all_items, desk_step_history, desk_done_page, desk_moves_page, desk_moves_clear, desk_moves_cleared, desk_put_member, desk_drop_member, desk_retire_member, desk_worked, desk_members};
pub use self::drafts::{draft_text, draft_typed_since, drafts, set_draft, review_queue, queue_review, unqueue_review};
#[cfg(test)]
pub use self::drafts::draft_aged;
pub use self::handoffs::{handoff_sent, handoff_drop, ahead_watch, ahead_watched, handoff_noted, handoff_continued, Handoff, handoff, handoffs, handoff_counts};
pub use self::insights::{insight_event, insight_counts, turns_read, TurnsOf, save_turns, StoredTurn, turns_since, turns_of, auto_compacts, start_contexts};
#[cfg(test)]
pub use self::insights::insight_events_of;
pub use self::items::{save_answered, history, DAY_MS, answers_since};
#[cfg(test)]
pub use self::live::sync_live;
pub use self::live::{save_live, LiveSave, save_ended, live, park, parked, unpark, closed, closed_ids, ended_session, delete_session, session_harness};
pub use self::search::{search, known_session_ids, session_log, session_log_page};

#[cfg(test)]
use self::handoffs::{AHEAD_WATCHED, HANDOFFS};
use self::schema::open;
use rusqlite::{params, Connection};
use std::sync::Mutex;

static DB: Mutex<Option<Connection>> = Mutex::new(None);

/// The longest a statement waits for another connection's write to finish (sqlite3 in a terminal, a backup).
/// It waits with DB let go (`with`), so no other caller queues behind it.
const BUSY_WAIT: std::time::Duration = std::time::Duration::from_secs(1);
/// How often a statement that found the database busy tries again, within BUSY_WAIT.
const BUSY_RETRY_MS: u64 = 25;

pub(crate) fn path() -> std::path::PathBuf {
    crate::server::cue_dir().join("cue.db")
}

/// Run `f` on the open database. A database that can't be opened is logged once and every call
/// becomes a no-op: Cue keeps working from memory rather than refusing to start. Another connection
/// holding it (SQLITE_BUSY, at once: the connection doesn't wait) has `f` tried again every BUSY_RETRY_MS
/// for up to BUSY_WAIT, with DB let go in between: one write waiting on another program never holds up
/// every other caller. (`f` runs whole each time: a transaction it began rolled back when it failed.) A long
/// hold is counted by the line that asked (`track_caller`, locking::stats).
#[track_caller]
fn with<T>(f: impl Fn(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    // The clock reads whole ms, so `start` can be up to 1 ms behind the real start: given up only once more
    // than BUSY_WAIT has passed by it, which is never short of the whole BUSY_WAIT.
    let start = crate::clock::now_mono_ms();
    loop {
        match attempt(&f)? {
            Ok(v) => return Some(v),
            Err(e) if busy(&e) && crate::clock::now_mono_ms() - start <= BUSY_WAIT.as_millis() as u64 => crate::clock::sleep_ms(BUSY_RETRY_MS),
            Err(e) => {
                eprintln!("cue: database: {e}");
                return None;
            }
        }
    }
}

/// `f` once on the open database (opened first if it isn't), under DB; None when it can't be opened.
#[track_caller]
fn attempt<T>(f: &impl Fn(&Connection) -> rusqlite::Result<T>) -> Option<rusqlite::Result<T>> {
    let mut guard = crate::locking::lock(&DB, "DB");
    if guard.is_none() {
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        *guard = match open() {
            Ok(c) => Some(c),
            Err(e) => {
                if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    eprintln!("cue: can't open {}: {e}", path().display());
                }
                return None;
            }
        };
    }
    Some(f(guard.as_ref()?))
}

/// SQLite saying another connection holds the database.
fn busy(e: &rusqlite::Error) -> bool {
    matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked))
}

/// After the data folder moved, saved image paths still point at the old one: point them at the new.
pub fn rewrite_paths(old: &str, new: &str) {
    with(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute("UPDATE items SET data = replace(data, ?1, ?2)", params![old, new])?;
        tx.execute("UPDATE sessions SET data = replace(data, ?1, ?2)", params![old, new])?;
        tx.execute("UPDATE exchanges SET images = replace(images, ?1, ?2), text = replace(text, ?1, ?2)", params![old, new])?;
        tx.execute("UPDATE parked SET data = replace(data, ?1, ?2)", params![old, new])?;
        tx.execute("UPDATE drafts SET images = replace(images, ?1, ?2)", params![old, new])?;
        tx.commit()
    });
}

/// Tests that point CUE_HOME somewhere else take this first, so they don't trip over each other.
#[cfg(test)]
pub static TEST_LOCK: Mutex<()> = Mutex::new(());

/// This test's turn at TEST_LOCK, held until the guard goes.
#[cfg(test)]
pub fn test_turn() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tests: the database held, as a slow write holds it: `held` hears once it is, and it's let go when `release`
/// hears (or hangs up).
#[cfg(test)]
pub fn hold(held: std::sync::mpsc::Sender<()>, release: std::sync::mpsc::Receiver<()>) {
    let _db = crate::locking::lock(&DB, "DB");
    let _ = held.send(());
    let _ = release.recv();
}

/// For tests: forget the open connection so the next call opens CUE_HOME's database afresh.
#[cfg(test)]
pub fn reset() {
    *crate::locking::lock(&DB, "DB") = None;
    HANDOFFS.stale();
    AHEAD_WATCHED.stale();
}

/// Tests: `f` on the open database, as every call here runs.
#[cfg(test)]
pub fn raw<T>(f: impl Fn(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    with(f)
}

/// How many exchanges the log holds for a session.
#[cfg(test)]
pub fn exchange_count(session_id: &str) -> i64 {
    with(|c| c.query_row("SELECT COUNT(*) FROM exchanges WHERE session_id = ?1", params![session_id], |r| r.get(0))).unwrap_or(0)
}

#[cfg(test)]
mod tests;
