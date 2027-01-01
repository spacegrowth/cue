//! The open feeds, one per session log someone reads, and what the rest of Cue asks of them: the steps,
//! the background work running, the model, the last words, a hand-off note, the context; and the window
//! Claude Code's status line says, taken by the feeds that have that session open.

use super::feed::Feed;
use super::helper::{Helper, TaskFailure};
use crate::sessions::quiet::Told;
use super::kind::Kind;
use super::model::{Item, Turn};
use super::reading::{Applied, ROUNDS};
use super::windows::{remember_window, InsightState};
use super::FORGET;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// How Cue's own hand-off ask starts (hub/hand_off_note.rs HANDOFF_ASK): a turn it began is the note's turn.
pub const HANDOFF_ASK_START: &str = "Hand off: write a short note";

/// One open feed: the feed under a lock of its own, where its log is read, and when it was last asked for.
struct Open {
    feed: Arc<Mutex<Feed>>,
    used: Instant,
}

/// The open feeds, by log path. Held only to find, file or forget one: never while a log is read, so a
/// log that's slow to read (a big one, a stalled disk) holds up only the queries about its own session.
static FEEDS: Mutex<Option<HashMap<String, Open>>> = Mutex::new(None);

/// The open feed for `path`, if there is one (`touch`: it's been asked for now). Feeds unasked for past
/// FORGET are dropped first.
fn find(path: &str, touch: bool) -> Option<Arc<Mutex<Feed>>> {
    let mut table = crate::locking::lock(&FEEDS, "FEEDS");
    let feeds = table.get_or_insert_with(HashMap::new);
    feeds.retain(|_, o| o.used.elapsed() < FORGET);
    let open = feeds.get_mut(path)?;
    if touch {
        open.used = Instant::now();
    }
    Some(open.feed.clone())
}

/// The feed for `path`, opened if none is (its log's start read with no lock held), and whether it's new.
fn open(path: &str) -> (Arc<Mutex<Feed>>, bool) {
    if let Some(feed) = find(path, true) {
        return (feed, false);
    }
    let new = Arc::new(Mutex::new(Feed::open(path, 1)));
    let mut table = crate::locking::lock(&FEEDS, "FEEDS");
    let open = table.get_or_insert_with(HashMap::new).entry(path.to_string()).or_insert(Open { feed: new, used: Instant::now() });
    (open.feed.clone(), true)
}

/// `f` on the feed for `path` (opened if need be, and whether it's new), caught up with its log (read with
/// its lock let go: `reading`).
fn caught_up<R>(path: &str, f: impl FnOnce(&mut Feed, bool) -> R) -> R {
    let (feed, fresh) = open(path);
    catch_up_shared(&feed);
    let mut feed = crate::locking::lock(&feed, "a session's feed");
    f(&mut feed, fresh)
}

/// Catch the shared feed up, its lock taken only to plan and to put in: never while a file is read. A read
/// dropped because another went in first is tried once more: the one that went in may have read less than
/// this one saw, and the caller would answer a poll late.
pub(super) fn catch_up_shared(feed: &Mutex<Feed>) {
    let mut retried = false;
    for _ in 0..ROUNDS + 1 {
        let plan = crate::locking::lock(feed, "a session's feed").plan();
        let reads = plan.fetch();
        match crate::locking::lock(feed, "a session's feed").apply(reads) {
            Applied::Again => {}
            Applied::Stale if !retried => retried = true,
            Applied::Done | Applied::Stale => return,
        }
    }
}

/// `f` on a feed kept elsewhere (a session's history), caught up with its log first.
pub(super) fn with_caught_up<R>(feed: &Mutex<Feed>, f: impl FnOnce(&Feed) -> R) -> R {
    catch_up_shared(feed);
    let feed = crate::locking::lock(feed, "a session's feed");
    f(&feed)
}

/// The open feeds whose log paths `pick` picks, for what looks across them.
fn all(pick: impl Fn(&str) -> bool) -> Vec<Arc<Mutex<Feed>>> {
    crate::locking::lock(&FEEDS, "FEEDS").get_or_insert_with(HashMap::new).iter().filter(|(p, _)| pick(p)).map(|(_, o)| o.feed.clone()).collect()
}

/// Tests: the feed for `path` forgotten, as one unasked for a while is.
#[cfg(test)]
pub(super) fn forget(path: &str) {
    crate::locking::lock(&FEEDS, "FEEDS").get_or_insert_with(HashMap::new).remove(path);
}

/// Tests: `feed` open for `path`, as if read there.
#[cfg(test)]
pub(super) fn put(path: &str, feed: Feed) {
    crate::locking::lock(&FEEDS, "FEEDS").get_or_insert_with(HashMap::new).insert(path.to_string(), Open { feed: Arc::new(Mutex::new(feed)), used: Instant::now() });
}

/// A session's background agent is still finished (not put back to work since); also when its feed is gone.
pub(super) fn helper_done(path: &str, id: &str) -> bool {
    let Some(feed) = find(path, false) else { return true };
    let feed = crate::locking::lock(&feed, "a session's feed");
    feed.helpers.iter().find(|h| h.id == id).is_none_or(|h| h.finished_ms != 0)
}

/// The session's turns and steps, newest last. `known`: the version the caller already has; when
/// nothing changed, only the version comes back.
pub fn steps(path: &str, known: u64) -> Value {
    // A feed nobody asked for in a while is dropped: a fresh one starts mid-file and counts its version
    // from 1 again. Its count can land exactly on the version the caller already has, and the "nothing
    // changed" answer would leave the caller's model and steps stale forever. A fresh feed answers in
    // full, whatever its count, so the caller redraws from what's there now.
    caught_up(path, |feed, fresh| {
        if feed.version == known && !fresh {
            return json!({ "version": feed.version });
        }
        let turns: Vec<&Turn> = feed.turns.iter().filter(|t| !t.items.is_empty()).collect();
        let meta = (!feed.meta.model.is_empty() || feed.meta.context > 0).then_some(&feed.meta);
        // Each helper with whether it's still at work, and stuck (read from its log and the clock, not fields).
        let now = crate::model::now_ms();
        let helpers: Vec<Value> = feed.helpers.iter().map(|h| helper_json(h, now)).collect();
        // `partial`: older turns than these may be in the log (steps_before reads them when the chat shows that far back).
        json!({ "version": feed.version, "turns": turns, "meta": meta, "helpers": helpers, "partial": feed.partial })
    })
}

/// A helper as the window reads it: with whether it's still at work, and stuck (read from its log and the
/// clock, not fields).
pub(super) fn helper_json(h: &Helper, now: u64) -> Value {
    let mut v = serde_json::to_value(h).unwrap_or(Value::Null);
    v["running"] = json!(h.running());
    v["stuck"] = json!(h.stuck(now));
    // Quiet (sessions/quiet.rs): "tool" with the step it has open, or "stuck".
    v["quiet"] = json!(h.quiet(now));
    v["quiet_what"] = json!(h.open_step());
    v
}

/// The background agents a Claude Code session has running right now: their descriptions.
/// (The session is at its prompt while they run; Claude Code wakes it when they report.)
pub fn running_helpers(path: &str) -> Vec<String> {
    caught_up(path, |feed, _| {
        feed.helpers.iter().filter(|h| h.running() && !h.script).map(|h| h.desc.clone()).collect()
    })
}

/// `running_helpers`, less those started before `ended_ms`: they ran inside a process of its that has ended since, and
/// ended with it though no notice came (#2049). Nor those its session was told look stuck and has answered since, with
/// no line from them after (`told`, #2125): it isn't left waiting on them for good.
pub fn running_helpers_since(path: &str, ended_ms: u64, told: &Told) -> Vec<String> {
    caught_up(path, |feed, _| feed.helpers.iter().filter(|h| waited_on(h, told) && h.started_ms >= ended_ms).map(|h| h.desc.clone()).collect())
}

/// An agent (not a script) at work that its session still waits on: not one it was told of, answered, silent since.
fn waited_on(h: &Helper, told: &Told) -> bool {
    h.running() && !h.script && !told.lets_go(&h.id, h.heard_ms())
}

/// A session's agents that all look stuck (`helpers_stuck`): when the last of them was heard of, and each of them
/// (id, what it was asked, when it was last heard of), oldest first.
#[derive(Debug, PartialEq)]
pub struct Stuck {
    pub heard_ms: u64,
    pub agents: Vec<(String, String, u64)>,
}

/// A session's background agents at work, every one of them quiet with nothing open as of `now` (sessions/quiet.rs):
/// when the last of them was heard of, and each of them. None while one is at work (lines still coming, a
/// long tool call open), or one Cue has no log of: nothing says it stopped (#2049). One its session stopped has
/// finished; one it was told of and answered, silent since, is let go (`told`, #2125).
pub fn helpers_stuck(path: &str, now: u64, told: &Told) -> Option<Stuck> {
    caught_up(path, |feed, _| {
        let at_work: Vec<&Helper> = feed.helpers.iter().filter(|h| waited_on(h, told)).collect();
        let all = !at_work.is_empty() && at_work.iter().all(|h| h.logged() && h.stuck(now));
        all.then(|| Stuck { heard_ms: at_work.iter().map(|h| h.heard_ms()).max().unwrap_or(0), agents: at_work.iter().map(|h| (h.id.clone(), h.desc.clone(), h.heard_ms())).collect() })
    })
}

/// The agent a session's turn waits on (an Agent call under way), from the newest written of the logs beside its
/// session's (`<session>/subagents/agent-*.jsonl`): when it was last heard of, and its last line's kind. Written within
/// the quiet threshold as of `now`, it's at work (its lines aren't read: a result, so it's judged by its time alone);
/// quiet longer, its log's end is read for what it was on. None: no such log.
pub fn delegate_last(path: &str, now: u64) -> Option<(u64, crate::sessions::quiet::Last)> {
    use crate::sessions::quiet::{quiet_ms, Last};
    let dir = std::path::Path::new(path.strip_suffix(".jsonl")?).join("subagents");
    let (at, log) = std::fs::read_dir(dir).ok()?.flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("agent-") && n.ends_with(".jsonl")))
        .filter_map(|e| super::helper::mtime_ms(&e.path()).map(|at| (at, e.path())))
        .max_by_key(|(at, _)| *at)?;
    if now.saturating_sub(at) < quiet_ms() {
        return Some((at, Last::Result));
    }
    // Its end only: what it last did is all that's asked.
    let len = std::fs::metadata(&log).map_or(0, |m| m.len());
    let mut feed = Feed::helper_tail(&log.to_string_lossy(), len.saturating_sub(64 * 1024));
    feed.catch_up();
    (feed.last_line.0 > 0).then_some(feed.last_line)
}

/// How many background tasks a Claude Code session has running right now: its agents and its shell
/// commands in the background alike (the session's card counts them).
pub fn running_background(path: &str) -> usize {
    caught_up(path, |feed, _| {
        feed.helpers.iter().filter(|h| h.running()).count()
    })
}

/// When a Claude Code session's background work still running (its shell commands and agents) last showed output:
/// a command's output file last written, an agent's newest line. 0 when none runs.
pub fn background_heard_ms(path: &str) -> u64 {
    caught_up(path, |feed, _| feed.helpers.iter().filter(|h| h.running()).map(|h| h.heard_ms()).max().unwrap_or(0))
}

/// `running_background`, and its background shell commands still running among them (each one's description, else
/// its command), with those started before `ended_ms` left out: they ran in a process of its that has ended since
/// (#1732), so they ended with it, though no notice came. Nor those last heard of before `quiet_before` (0: none such):
/// silent that long while their session sat at its prompt, their end was missed (Claude Code wakes it when one ends).
pub fn background_since(path: &str, ended_ms: u64, quiet_before: u64) -> (usize, Vec<String>) {
    caught_up(path, |feed, _| {
        let gone = |h: &Helper| h.script && (h.started_ms < ended_ms || h.heard_ms() < quiet_before);
        let live: Vec<&Helper> = feed.helpers.iter().filter(|h| h.running() && !gone(h)).collect();
        let scripts = live.iter().filter(|h| h.script).map(|h| if h.desc.trim().is_empty() { h.command.clone() } else { h.desc.clone() }).collect();
        (live.len(), scripts)
    })
}

/// How many agents a session has: the background agents and teammates (not its scripts) in its feed, the same
/// list the window shows as its agents. `open`: start its feed
/// when there's none (a session at work); else None while nobody reads it, and a feed only this asks for isn't kept
/// alive by it.
pub fn agent_count(path: &str, open: bool) -> Option<usize> {
    let count = |feed: &mut Feed, _| feed.helpers.iter().filter(|h| !h.script).count();
    if open {
        return Some(caught_up(path, count));
    }
    let feed = find(path, false)?;
    catch_up_shared(&feed);
    let n = count(&mut crate::locking::lock(&feed, "a session's feed"), false);
    Some(n)
}

/// What one of a session's agents goes by (a teammate its name, a background agent its task), by its id; "" when its
/// feed doesn't list it (yet).
pub fn agent_name(path: &str, id: &str) -> String {
    caught_up(path, |feed, _| {
        feed.helpers.iter().find(|h| h.id == id).map(|h| if h.teammate && !h.name.is_empty() { h.name.clone() } else { h.desc.clone() }).unwrap_or_default()
    })
}

/// The background tasks that failed after a while since last asked, across every open feed (each is
/// given out once). Nothing is read here: a failure is noted when its session's feed reads the notice.
pub fn take_task_failures() -> Vec<TaskFailure> {
    all(|_| true).iter().flat_map(|f| std::mem::take(&mut crate::locking::lock(f, "a session's feed").failures)).collect()
}

/// The model a session last answered with ("claude-opus-5-5"), from its transcript.
pub fn model_of(path: &str) -> Option<String> {
    caught_up(path, |feed, _| {
        Some(model_for_window(&feed.meta.model, feed.meta.window)).filter(|m| !m.is_empty())
    })
}

/// The model the log at `path` last names, as it names it: no "[1m]" added for a 1M window (`model_of` adds it for
/// Claude Code), for an agent that takes its model's name alone, as Codex does (#1713).
pub fn model_as_logged(path: &str) -> Option<String> {
    caught_up(path, |feed, _| Some(feed.meta.model.clone()).filter(|m| !m.is_empty()))
}

/// A model to start Claude Code on with the same window: the transcript names a 1M session's model without
/// "[1m]", and `--model` without it starts one on the standard window.
pub(super) fn model_for_window(model: &str, window: u64) -> String {
    if model.is_empty() || window < 1_000_000 || model.ends_with("[1m]") {
        model.to_string()
    } else {
        format!("{model}[1m]")
    }
}

/// What the session last said (its latest turn's last words), for the session that continues its hand-off.
pub fn last_say(path: &str) -> Option<String> {
    caught_up(path, |feed, _| {
        let turn = feed.turns.last()?;
        turn.items.iter().rev().find_map(|i| match i { Item::Say { text, .. } if !text.trim().is_empty() => Some(text.trim().to_string()), _ => None })
    })
}

/// A hand-off note: a file named HANDOFF.md, or any .md whose name says hand-off ("handoff", "hand-off" or
/// "hand_off", in any case), wherever it is. Only the name counts: another file in a handoff/ folder doesn't. The
/// name alone doesn't make it the session's hand-off: only one written while it hands off does (take.rs, #1854).
pub fn is_handoff_note(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    name.ends_with(".md") && ["handoff", "hand-off", "hand_off"].iter().any(|w| name.contains(w))
}

/// The name Cue's hand-off ask gives a session's note (hub/hand_off_note.rs note_file): HANDOFF- and the start of
/// its id (up to 8 letters or digits), .md. Written, it's the note Cue asked for, whatever the turn (#1854).
pub(super) fn is_cue_note(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    name.strip_prefix("HANDOFF-").and_then(|n| n.strip_suffix(".md")).is_some_and(|id| (1..=8).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A prompt that tells the session to hand off (#1854): Cue's hand-off ask, or one of yours that starts "hand off",
/// "hand-off", "handoff" or "/handoff" as its own word ("Hand off to a fresh session", not "handoff.rs fails").
pub(super) fn tells_to_hand_off(prompt: &str) -> bool {
    let p = prompt.trim_start().to_lowercase();
    ["hand off", "hand-off", "handoff", "/handoff"].iter().filter_map(|w| p.strip_prefix(w)).any(|rest| {
        rest.is_empty() || rest == "." || rest.starts_with(char::is_whitespace) || rest.starts_with(". ") || rest.starts_with([':', ',', '!', '?', ';'])
    })
}

/// Your latest prompt in a session's log: when, by its clock (0: none read), and whether it was Cue's hand-off ask.
pub fn last_prompt(path: &str) -> (u64, bool) {
    caught_up(path, |feed, _| {
        feed.prompted
    })
}

/// Whether the session's latest prompt was Cue's hand-off ask and the turn it started has ended (its reply's end
/// came after it): a stop that arrives just after the ask is typed is the turn before's, not the ask's (#1290).
pub fn ask_answered(path: &str) -> bool {
    caught_up(path, |feed, _| feed.prompted.1 && feed.answered)
}

/// The hand-off note the session wrote itself, if its last work did: its newest Write of a hand-off note
/// (`is_handoff_note`) that went through, with no prompt of yours after it, written while handing off (Cue's ask,
/// /handoff, or told to) or under Cue's own note's name (#1854). Its path as the log names it
/// (on the session's machine: a string to pass on, never looked up here), and when, by the log's clock.
pub fn handoff_note(path: &str) -> Option<(String, u64)> {
    caught_up(path, |feed, _| {
        feed.note.clone()
    })
}

/// What a session itself says its window is (Claude Code's status line, a hosted one's stream): that session's alone.
/// 0: not known any more. A feed that has it open takes it at once (and counts a new version, so the window redraws
/// its context).
pub fn set_window(session_id: &str, window: u64) {
    // This session's feeds only (a log is named after its session): a feed being read elsewhere holds no one else
    // up. None is held while the window is kept on disk.
    let feeds: Vec<_> = all(|p| std::path::Path::new(p).file_stem().and_then(|s| s.to_str()) == Some(session_id)).into_iter().filter(|f| crate::locking::lock(f, "a session's feed").kind == Kind::Claude).collect();
    remember_window(session_id, window);
    for f in feeds {
        let mut f = crate::locking::lock(&f, "a session's feed");
        if f.meta.window != window {
            f.meta.window = window;
            f.version += 1;
        }
    }
}

pub fn insight_state(path: &str) -> Option<InsightState> {
    caught_up(path, |feed, _| {
        let m = &feed.meta;
        let until = if m.cache_ttl_s > 0 && m.last_call_ms > 0 { m.last_call_ms + m.cache_ttl_s * 1000 } else { 0 };
        let said = feed.turns.iter().rev().find_map(|t| t.items.iter().rev().find_map(|i| match i { Item::Say { text, .. } => first_line(text), _ => None })).unwrap_or_default();
        (m.context > 0).then_some(InsightState { until_ms: until, tokens: m.context, start: m.start_context, window: m.window, last_ms: m.last_call_ms, cold_x: m.cold_x, cold_cents: m.cold_cents, auto_at: m.auto_at, said, model: m.model.clone() })
    })
}

/// A reply's first line with words in it, without its markdown marks (#, >, -, *, `), at most 160 characters; None
/// when it has none.
fn first_line(text: &str) -> Option<String> {
    let line = text.lines().map(|l| l.trim_start_matches(['#', '>', '-', '*', ' ']).replace(['*', '`'], "")).map(|l| l.trim().to_string()).find(|l| !l.is_empty())?;
    Some(if line.chars().count() > 160 { format!("{}…", line.chars().take(159).collect::<String>().trim_end()) } else { line })
}

/// How full the session's context is (the latest reply's tokens, as a share of the model's window), 0–100.
pub fn context_pct(path: &str) -> Option<u8> {
    caught_up(path, |feed, _| {
        let m = &feed.meta;
        (m.window > 0).then(|| (m.context * 100 / m.window).min(100) as u8)
    })
}
