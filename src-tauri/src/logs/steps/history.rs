//! A session's whole transcript read on demand: its background work, for the Background tab's Show earlier, and its
//! turns older than its feed keeps, for a chat showing replies from that far back (after a restart, say).

use super::feed::Feed;
use super::model::{Item, Turn};
use super::queries::{helper_json, with_caught_up};
use super::FORGET;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Every piece of background work a session ran, read from its whole transcript (its feed reads only the
/// last START_BYTES and keeps MAX_HELPERS): read when asked for (the Background tab's Show earlier), kept
/// FORGET after the last ask. The table's lock is held only to find, file or forget one; each is read with
/// its own lock let go (`with_caught_up`).
static HISTORY: Mutex<Option<HashMap<String, (Arc<Mutex<Feed>>, Instant)>>> = Mutex::new(None);

/// The history feed for `path`, made (its log's first line read with no lock held) if there's none.
fn history_feed(path: &str) -> Arc<Mutex<Feed>> {
    let found = {
        let mut guard = crate::locking::lock(&HISTORY, "HISTORY");
        let all = guard.get_or_insert_with(HashMap::new);
        all.retain(|_, (_, used)| used.elapsed() < FORGET);
        all.get_mut(path).map(|(feed, used)| {
            *used = Instant::now();
            feed.clone()
        })
    };
    if let Some(feed) = found {
        return feed;
    }
    let new = Arc::new(Mutex::new(Feed { max_helpers: usize::MAX, max_turns: usize::MAX, ..Feed::start(path, 1, 0) }));
    let mut guard = crate::locking::lock(&HISTORY, "HISTORY");
    guard.get_or_insert_with(HashMap::new).entry(path.to_string()).or_insert((new, Instant::now())).0.clone()
}

fn with_history<T>(path: &str, f: impl FnOnce(&Feed) -> T) -> T {
    with_caught_up(&history_feed(path), f)
}

/// A session's background work, all of it, oldest first: each one as `steps` gives it, but without its
/// steps or output (`latest`: the newest thing it did, in a few words). Opening one asks `history_helper`.
pub fn history(path: &str) -> Value {
    let now = crate::model::now_ms();
    with_history(path, |f| {
        Value::Array(f.helpers.iter().map(|h| {
            let mut v = helper_json(h, now);
            v["latest"] = json!(h.latest());
            v["items"] = json!([]);
            v["output"] = json!([]);
            v
        }).collect())
    })
}

/// One piece of a session's background work in full (its full view), from its history.
pub fn history_helper(path: &str, id: &str) -> Value {
    let now = crate::model::now_ms();
    with_history(path, |f| f.helpers.iter().find(|h| h.id == id).map(|h| helper_json(h, now)).unwrap_or(Value::Null))
}

/// At most this many older turns come back at once (the newest of them): a chat pages its messages in far fewer.
const BEFORE_TURNS: usize = 200;

/// A session's turns that started before `before_ms` (the first turn its feed has) and were still going at or after
/// `from_ms` (the first message its chat shows), oldest first, as `steps` gives turns: read from the whole log, as
/// its feed keeps only its last turns from the end of the log. The newest one may be the whole of the feed's first
/// turn, when the feed started inside it.
pub fn steps_before(path: &str, from_ms: u64, before_ms: u64) -> Value {
    with_history(path, |f| {
        let end = |t: &Turn| t.items.last().map_or(t.at_ms, |x| match x { Item::Say { at_ms, .. } | Item::Step { at_ms, .. } => *at_ms });
        let turns: Vec<&Turn> = f.turns.iter().filter(|t| !t.items.is_empty() && t.at_ms < before_ms && end(t) >= from_ms).collect();
        json!(turns[turns.len().saturating_sub(BEFORE_TURNS)..])
    })
}
