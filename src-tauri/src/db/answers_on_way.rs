//! Your answers to a session's questions that wait for its machine's connection (#2126, hub/no_link.rs): kept over a
//! restart of Cue, so the question, asked again as the session is picked up, is answered and not put to you again.

use super::with;
use rusqlite::{params, OptionalExtension};

pub(super) const SCHEMA: &str = "
-- Each answer handed over while its session's machine was out of reach: the session, its request, the answer (JSON).
CREATE TABLE IF NOT EXISTS answers_on_way (
  session_id  TEXT NOT NULL,
  request_id  TEXT NOT NULL,
  answer      TEXT NOT NULL,
  PRIMARY KEY (session_id, request_id)
);
";

pub fn put_answer_on_way(session_id: &str, request_id: &str, answer: &str) {
    with(|c| c.execute("INSERT OR REPLACE INTO answers_on_way (session_id, request_id, answer) VALUES (?1, ?2, ?3)", params![session_id, request_id, answer]));
}

/// The answer to `request_id`, taken: it's used once.
pub fn take_answer_on_way(session_id: &str, request_id: &str) -> Option<String> {
    let found = with(|c| c.query_row("SELECT answer FROM answers_on_way WHERE session_id = ?1 AND request_id = ?2", params![session_id, request_id], |r| r.get(0)).optional()).flatten();
    if found.is_some() {
        with(|c| c.execute("DELETE FROM answers_on_way WHERE session_id = ?1 AND request_id = ?2", params![session_id, request_id]));
    }
    found
}

/// Session `session_id`'s turn is over: what it asked in it is no more.
pub fn drop_answers_on_way(session_id: &str) {
    with(|c| c.execute("DELETE FROM answers_on_way WHERE session_id = ?1", params![session_id]));
}

/// Whether an answer to `request_id` is kept (a test's).
#[cfg(test)]
pub fn answer_on_way_kept(session_id: &str, request_id: &str) -> bool {
    with(|c| c.query_row("SELECT 1 FROM answers_on_way WHERE session_id = ?1 AND request_id = ?2", params![session_id, request_id], |_| Ok(())).optional()).flatten().is_some()
}
