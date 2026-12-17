//! Loops: the definitions you saved (a goal, the check that says it's done, how many rounds it may take), and
//! their runs (hub/loops/runner.rs drives them): each kept whole, so a run carries on from its round after a restart.

use super::with;
use crate::model::now_ms;
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// Loops' tables, made with Cue's own when the database opens (schema.rs `set_up`).
pub(super) const SCHEMA: &str = r#"
-- Loops (see hub/loops/runner.rs): a goal, the command that says it is done, and how it may go round. Each start is a run
-- (loop_runs).
CREATE TABLE IF NOT EXISTS loops (
  id            TEXT PRIMARY KEY,
  project       TEXT NOT NULL DEFAULT '',
  session_id    TEXT,                    -- the session it works in; NULL: a new hosted one
  goal          TEXT NOT NULL,
  check_cmd     TEXT NOT NULL,           -- exit 0 = pass
  max_rounds    INTEGER NOT NULL DEFAULT 5,
  on_green      TEXT NOT NULL DEFAULT 'wait', -- 'wait' | 'commit'
  reviewer_model TEXT,                   -- NULL: the lead's
  created_ms    INTEGER NOT NULL,
  updated_ms    INTEGER NOT NULL,
  data          TEXT NOT NULL DEFAULT '{}' -- what later versions add (folder, stops, schedule), as JSON
);
CREATE INDEX IF NOT EXISTS loops_created ON loops(created_ms);

-- A loop's runs (see hub/loops/runner.rs): the loop, the hosted session it drives, where it stands ('working', 'checking',
-- 'limited', 'paused', 'committing', 'green', 'stopped', 'committed', 'aside', 'discarded'), and the rest (its
-- rounds and their checks, why it stopped) as JSON: what the runner needs to carry on after Cue restarts.
CREATE TABLE IF NOT EXISTS loop_runs (
  id            TEXT PRIMARY KEY,
  loop_id       TEXT NOT NULL,
  session_id    TEXT NOT NULL DEFAULT '',
  status        TEXT NOT NULL,
  created_ms    INTEGER NOT NULL,
  updated_ms    INTEGER NOT NULL,
  data          TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS loop_runs_created ON loop_runs(created_ms);

-- What a loop carries from run to run (see loop_notes.rs): notes you gave it, and what its lead learned at the end of
-- a run (a "NOTE FOR NEXT TIME:" line). Each run's lead gets them all at its start. Kept apart from the loop's row, so
-- a save of the loop (the form, the scheduler's marks) never loses one written meanwhile.
CREATE TABLE IF NOT EXISTS loop_notes (
  id            TEXT PRIMARY KEY,
  loop_id       TEXT NOT NULL,
  text          TEXT NOT NULL,
  by            TEXT NOT NULL DEFAULT 'you', -- 'you' | 'lead'
  run_id        TEXT NOT NULL DEFAULT '',    -- the run its lead learned it in ('' yours)
  at_ms         INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS loop_notes_loop ON loop_notes(loop_id, at_ms);

-- The loops you pinned on the Loops screen (#1516: its Pinned group and the top bar's chips), and when, in the order
-- pinned. Kept apart from the loop's row, as its notes are, so a save from the form never drops a pin.
CREATE TABLE IF NOT EXISTS loop_pins (
  loop_id       TEXT PRIMARY KEY,
  at_ms         INTEGER NOT NULL
);
"#;

/// One saved loop (see the loops table).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    /// "" for a new loop: `save_loop` gives it one.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project: String,
    /// The session it works in; None: a new hosted one.
    #[serde(default)]
    pub session_id: Option<String>,
    pub goal: String,
    pub check_cmd: String,
    #[serde(default = "five")]
    pub max_rounds: u32,
    /// "wait" (for you) or "commit" (on your branch).
    #[serde(default = "wait")]
    pub on_green: String,
    #[serde(default)]
    pub reviewer_model: Option<String>,
    #[serde(default)]
    pub created_ms: u64,
    #[serde(default)]
    pub updated_ms: u64,
    /// Budgets, scope, sign-off paths, schedule and teammates: kept as JSON in the row's data column.
    #[serde(flatten)]
    pub more: More,
    /// What it carries to its next run (the loop_notes table), oldest first: read with the loop, never written by
    /// `save_loop` (notes change only through `add_note`, `edit_note`, `delete_note`).
    #[serde(default)]
    pub notes: Vec<Note>,
    /// When you pinned it on the Loops screen (the loop_pins table); 0: not pinned. Read with the loop, never written
    /// by `save_loop` (only `pin_loop` changes it).
    #[serde(default)]
    pub pinned_ms: u64,
}

/// A note a loop carries to its next runs: yours ("you"), or one its lead learned in run `run_id` ("lead").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub text: String,
    pub by: String,
    pub run_id: String,
    pub at_ms: u64,
}

/// What a loop has beyond its columns (the data column, JSON): its budgets, where it may change files, what
/// commit-on-green waits for, its schedule and its teammates, and the scheduler's own marks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct More {
    /// What a person calls it, in a few words ("Chart-line corrections"); "" for a loop saved before names: the list
    /// says the start of its goal.
    pub name: String,
    /// What it's for, in one plain line, for a person (the goal is the AI's instructions).
    pub summary: String,
    /// Its plan in a few short plain steps, as the card shows them ("Make one small change for it").
    pub plan: Vec<String>,
    /// When it's done, in plain words ("the sync shows green in the menu bar"): what the check command proves, or, with
    /// none, what the reviewer judges each round against. Required for a loop saved from now on.
    pub done_when: String,
    /// No check command, by your choice: the reviewer judges from `done_when` each round (its verdict is the gate).
    pub judge: bool,
    /// Wall time it may take, minutes (a question it asks you pauses the clock).
    pub time_min: u32,
    /// What it may spend, in dollars (its lead's turns and its reviewer).
    pub spend_usd: f64,
    /// Paths it may change (globs: `src/**`, `*.md`); none: anywhere in its folder.
    pub scope: Vec<String>,
    /// Paths that make commit-on-green wait for you (migrations, schema files by default).
    pub signoff: Vec<String>,
    /// When it runs by itself; None: only when you press Start.
    pub schedule: Option<Schedule>,
    /// Named teammates its work is split into, each owning its files (L4); none: the lead does it.
    pub mates: Vec<Mate>,
    /// Which of its lead's judgment calls wait for you before it acts (hub/loops/loop_decisions.rs): "oneway" (the default:
    /// those that can't be undone from its folder), "every" (all of them), "none" (it decides everything and logs it;
    /// Cue's own stops still stop it).
    pub decide: String,
    /// The folder it runs in on this Mac, for a scheduled run (each starts its own hosted session there).
    pub cwd: String,
    /// The template it came from, and where each drafted line came from ("goal": "your message at 13:40").
    pub template: String,
    pub sources: std::collections::BTreeMap<String, String>,
    /// The scheduler's marks: when it last started a run, and the HEAD it last saw (an "on HEAD change" loop).
    pub fired_ms: u64,
    pub seen_head: String,
    /// Its rules beyond the goal and "done when", in your words ("" says what its settings already do): what it may
    /// do alone, and what it asks you before. Its lead gets them with round 1.
    pub alone: String,
    pub asks: String,
    /// When something fails: false (the default) its lead fixes it, round after round; true it only finds and reports:
    /// its lead tests and writes a FOUND line per problem, changes nothing, and Cue tells the Desk lead of the loop's
    /// project what it found (hub/loops/loop_report.rs).
    pub report: bool,
    /// A loop that only reports: its checks page (#1402, hub/loops/loop_checks.rs), a file listing what must work, its
    /// path from the loop's folder; each problem is reported under one of its check names. "" none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub checks: String,
    /// A loop that only reports: a log Cue reads itself each run, from where it stopped last time (#1407,
    /// hub/loops/loop_watch.rs), its path from the loop's folder; "" none. `watch_rules`: one rule a line
    /// (`slow-send: total=(\d+)ms > 10000`). `watch_at`/`watch_ino`: Cue's place in it (bytes read, the file read).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub watch_log: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub watch_rules: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub watch_at: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub watch_ino: u64,
    /// The Desk it was drafted on (a Desk lead's LOOP line, #994): what it finds goes to that Desk's lead, even with
    /// several Desks on its project. "" for one made elsewhere: the Desk is found from its project and folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub desk: String,
    /// When you closed it (#1508, the "…" menu's Close, as a Desk is closed): it runs no more, by schedule or Start,
    /// and sits under Closed in the list until you open it again. 0: open. Nothing of it is deleted.
    #[serde(skip_serializing_if = "is_zero")]
    pub closed_ms: u64,
    /// What a new session for it is (#1683, #1713): "pi", "codex", or "" Claude Code. A loop on a session already open runs on that.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agent: String,
}

/// The limits every way of starting a loop begins with (New loop's form, "Make this a loop", a chat's loop card), in
/// one place: rounds, minutes of work, dollars. A template fills in its own (`templates`). The window's form has the
/// same three (ui/loops/core.js LP_ROUNDS, LP_TIME, LP_SPEND); a test holds them equal.
pub const DEFAULT_ROUNDS: u32 = 5;
pub const DEFAULT_TIME_MIN: u32 = 45;
pub const DEFAULT_SPEND_USD: f64 = 10.0;

impl Default for More {
    fn default() -> Self {
        More { name: String::new(), summary: String::new(), plan: vec![], done_when: String::new(), judge: false, time_min: DEFAULT_TIME_MIN, spend_usd: DEFAULT_SPEND_USD, scope: vec![], signoff: signoff_default(), schedule: None, mates: vec![], decide: "oneway".into(), cwd: String::new(), template: String::new(), sources: Default::default(), fired_ms: 0, seen_head: String::new(), alone: String::new(), asks: String::new(), report: false, checks: String::new(), watch_log: String::new(), watch_rules: String::new(), watch_at: 0, watch_ino: 0, desk: String::new(), closed_ms: 0, agent: String::new() }
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// The sign-off paths a new loop starts with: migrations and schema files.
pub fn signoff_default() -> Vec<String> {
    ["**/migrations/**", "migrations/**", "**/*.sql", "**/schema.prisma"].map(String::from).to_vec()
}

/// When a loop runs by itself: "once" (at `at_ms`), "daily" (at `at_min` past local midnight), "weekly" (on `day`,
/// 0 = Sunday, at `at_min`), "head" (when its folder's HEAD changes).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub every: String,
    pub at_min: u32,
    pub day: u32,
    pub at_ms: u64,
    /// Paused: it keeps its schedule but doesn't run.
    pub paused: bool,
}

/// One teammate of a loop's work step: its name, what it does, and the files it owns (no two share one).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mate {
    pub name: String,
    pub what: String,
    pub files: Vec<String>,
}

fn five() -> u32 {
    DEFAULT_ROUNDS
}
fn wait() -> String {
    "wait".into()
}

/// `path` (from the repo's root) matched by `glob`: `**` any folders, `*` any characters but `/`, a pattern
/// ending in `/` or naming a folder matches everything under it.
pub fn glob_match(glob: &str, path: &str) -> bool {
    fn m(g: &[u8], p: &[u8]) -> bool {
        match g.first() {
            None => p.is_empty(),
            Some(b'*') if g.get(1) == Some(&b'*') => {
                let rest = if g.get(2) == Some(&b'/') { &g[3..] } else { &g[2..] };
                if rest.is_empty() {
                    return true;
                }
                (0..=p.len()).any(|i| (i == 0 || p[i - 1] == b'/') && m(rest, &p[i..])) || m(rest, p)
            }
            Some(b'*') => (0..=p.len()).take_while(|i| *i == 0 || p[*i - 1] != b'/').any(|i| m(&g[1..], &p[i..])),
            Some(c) => p.first() == Some(c) && m(&g[1..], &p[1..]),
        }
    }
    let g = glob.trim().trim_start_matches("./");
    if g.is_empty() {
        return false;
    }
    let g = g.trim_end_matches('/');
    m(g.as_bytes(), path.as_bytes()) || path.starts_with(&format!("{g}/"))
}

/// The paths of `files` no glob of `globs` matches.
pub fn outside<'a>(files: impl IntoIterator<Item = &'a str>, globs: &[String]) -> Vec<String> {
    files.into_iter().filter(|f| !globs.iter().any(|g| glob_match(g, f))).map(String::from).collect()
}

/// The loop saved: a new one (no id) gets an id and its creation time; one with an id replaces that row's fields
/// (its creation time kept). Returns the loop as kept, None when the database couldn't take it.
pub fn save_loop(l: &Loop) -> Option<Loop> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = now_ms();
    let mut l = l.clone();
    if l.id.is_empty() {
        l.id = format!("l{now}-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    }
    let data = serde_json::to_string(&l.more).unwrap_or_else(|_| "{}".into());
    with(|c| c.execute(
        "INSERT INTO loops (id, project, session_id, goal, check_cmd, max_rounds, on_green, reviewer_model, created_ms, updated_ms, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET project = ?2, session_id = ?3, goal = ?4, check_cmd = ?5, max_rounds = ?6, on_green = ?7, reviewer_model = ?8, updated_ms = ?9, data = ?10",
        params![l.id, l.project, l.session_id, l.goal, l.check_cmd, l.max_rounds, l.on_green, l.reviewer_model, now as i64, data],
    ))?;
    loops().into_iter().find(|k| k.id == l.id)
}

/// Every saved loop, the newest first. One kept from before "done when" whose check is plain words, not a command
/// (`loop_check::looks_like_words`), is brought up to date as it's read, once: the words become its "done when" and its
/// check command is empty (Start then has its lead propose one). Its runs are left as they were.
pub fn loops() -> Vec<Loop> {
    let mut all = stored_loops();
    for l in all.iter_mut().filter(|l| l.more.done_when.trim().is_empty() && crate::loop_check::looks_like_words(&l.check_cmd)) {
        l.more.done_when = std::mem::take(&mut l.check_cmd).trim().to_string();
        let data = serde_json::to_string(&l.more).unwrap_or_else(|_| "{}".into());
        with(|c| c.execute("UPDATE loops SET check_cmd = '', data = ?2 WHERE id = ?1", params![l.id, data]));
    }
    all
}

/// The loops as their rows have them.
fn stored_loops() -> Vec<Loop> {
    with(|c| {
        let mut q = c.prepare("SELECT id, project, session_id, goal, check_cmd, max_rounds, on_green, reviewer_model, created_ms, updated_ms, data FROM loops ORDER BY created_ms DESC, id DESC")?;
        let rows = q.query_map([], |r| Ok(Loop {
            id: r.get(0)?, project: r.get(1)?, session_id: r.get(2)?, goal: r.get(3)?, check_cmd: r.get(4)?,
            max_rounds: r.get(5)?, on_green: r.get(6)?, reviewer_model: r.get(7)?,
            created_ms: r.get::<_, i64>(8)? as u64, updated_ms: r.get::<_, i64>(9)? as u64,
            more: serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or_default(),
            notes: vec![],
            pinned_ms: 0,
        }))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
    .into_iter()
    .map(|l| Loop { notes: notes(&l.id), pinned_ms: pinned_at(&l.id), ..l })
    .collect()
}

/// When loop `loop_id` was pinned; 0: it isn't.
fn pinned_at(loop_id: &str) -> u64 {
    with(|c| c.query_row("SELECT at_ms FROM loop_pins WHERE loop_id = ?1", params![loop_id], |r| r.get::<_, i64>(0)))
        .map_or(0, |n| n as u64)
}

/// Loop `loop_id` pinned (`on`; one already pinned keeps its place) or unpinned.
pub fn pin_loop(loop_id: &str, on: bool) {
    if on {
        with(|c| c.execute("INSERT OR IGNORE INTO loop_pins (loop_id, at_ms) VALUES (?1, ?2)", params![loop_id, now_ms() as i64]));
    } else {
        with(|c| c.execute("DELETE FROM loop_pins WHERE loop_id = ?1", params![loop_id]));
    }
}

/// Loop `loop_id`'s notes, oldest first.
pub fn notes(loop_id: &str) -> Vec<Note> {
    with(|c| {
        let mut q = c.prepare("SELECT id, text, by, run_id, at_ms FROM loop_notes WHERE loop_id = ?1 ORDER BY at_ms, id")?;
        let rows = q.query_map(params![loop_id], |r| Ok(Note { id: r.get(0)?, text: r.get(1)?, by: r.get(2)?, run_id: r.get(3)?, at_ms: r.get::<_, i64>(4)? as u64 }))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
}

/// The most characters a note keeps (each one goes into every run's round-1 message).
pub const NOTE_MAX: usize = 300;

/// `text` trimmed and cut to at most `max` characters.
pub fn capped(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect::<String>().trim_end().to_string()
}

/// A note kept on loop `loop_id` (`by` "you" or "lead", learned in run `run_id`), cut to NOTE_MAX characters. One that
/// says what a note of the loop already says (the same words, case and marks aside) isn't kept twice: that one is
/// returned. None: no words, or the database couldn't take it.
pub fn add_note(loop_id: &str, text: &str, by: &str, run_id: &str) -> Option<Note> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let text = capped(text, NOTE_MAX);
    let text = text.as_str();
    if text.is_empty() {
        return None;
    }
    if let Some(same) = notes(loop_id).into_iter().find(|n| same_words(&n.text) == same_words(text)) {
        return Some(same);
    }
    let now = now_ms();
    let n = Note { id: format!("n{now}-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)), text: text.into(), by: if by == "lead" { "lead" } else { "you" }.into(), run_id: run_id.into(), at_ms: now };
    with(|c| c.execute("INSERT INTO loop_notes (id, loop_id, text, by, run_id, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![n.id, loop_id, n.text, n.by, n.run_id, n.at_ms as i64]))?;
    Some(n)
}

/// Note `id` of loop `loop_id` says `text` now, cut to NOTE_MAX characters (who wrote it and when stay). Whether it was
/// there to change.
pub fn edit_note(loop_id: &str, id: &str, text: &str) -> bool {
    with(|c| c.execute("UPDATE loop_notes SET text = ?3 WHERE loop_id = ?1 AND id = ?2", params![loop_id, id, capped(text, NOTE_MAX)])).is_some_and(|n| n > 0)
}

/// Note `id` of loop `loop_id` gone.
pub fn delete_note(loop_id: &str, id: &str) {
    with(|c| c.execute("DELETE FROM loop_notes WHERE loop_id = ?1 AND id = ?2", params![loop_id, id]));
}

/// Words compared between notes: lower case, letters and digits only.
fn same_words(s: &str) -> String {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A loop deleted.
pub fn delete_loop(id: &str) {
    with(|c| c.execute("DELETE FROM loops WHERE id = ?1", params![id]));
    with(|c| c.execute("DELETE FROM loop_notes WHERE loop_id = ?1", params![id]));
    pin_loop(id, false);
}

/// The four loops you'd run (docs/cue-loops.md §1.4), as New loop starts from them: fix until green, build from
/// a spec, a bug bash over a list, keep a branch green. Each leaves blank what only you can say.
pub fn templates() -> Vec<Loop> {
    let t = |template: &str, goal: &str, check: &str, rounds: u32, time_min: u32, spend_usd: f64, on_green: &str| Loop {
        goal: goal.into(), check_cmd: check.into(), max_rounds: rounds, on_green: on_green.into(),
        more: More { time_min, spend_usd, template: template.into(), ..Default::default() }, ..Default::default()
    };
    let mut keep = t("Keep a branch green", "Keep this branch green: when the suite is red, fix it", "", 2, 30, 3.0, "commit");
    keep.more.schedule = Some(Schedule { every: "daily".into(), at_min: 2 * 60, ..Default::default() });
    let mut spec = t("Build from a spec", "", "", 4, 90, 20.0, "wait");
    spec.more.mates = vec![Mate { name: "first".into(), ..Default::default() }, Mate { name: "second".into(), ..Default::default() }];
    vec![
        t("Fix until green", "Make the suite pass on this branch; don't change what the tests assert", "", 3, 30, 6.0, "wait"),
        spec,
        t("Bug bash over a list", "Fix each of these issues: ", "", 2, 60, 12.0, "wait"),
        keep,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::loop_runs::*;
    use crate::db::{draft_text, path, reset, TEST_LOCK};
    use rusqlite::Connection;

    #[test]
    fn a_loop_saved_is_listed_updated_and_deleted() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-loops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        assert!(loops().is_empty());
        let new = Loop { project: "cue".into(), goal: "Make the suite pass".into(), check_cmd: "cargo test".into(), max_rounds: 5, on_green: "wait".into(), ..Default::default() };
        let a = save_loop(&new).expect("saved");
        assert!(!a.id.is_empty() && a.created_ms > 0 && a.session_id.is_none(), "{a:?}");
        let b = save_loop(&Loop { session_id: Some("s1".into()), goal: "Another".into(), on_green: "commit".into(), ..new.clone() }).expect("saved");
        assert_ne!(a.id, b.id);
        // Both come back as saved, the newest first; a session and the commit choice survive.
        let all = loops();
        assert_eq!(all.iter().map(|l| l.goal.as_str()).collect::<Vec<_>>(), ["Another", "Make the suite pass"]);
        assert_eq!((all[0].session_id.as_deref(), all[0].on_green.as_str(), all[0].max_rounds), (Some("s1"), "commit", 5));
        assert_eq!(all[1], a);
        // Saving it again with its id changes it in place and keeps when it was made.
        let edited = save_loop(&Loop { goal: "Make the suite pass, quietly".into(), max_rounds: 3, ..a.clone() }).expect("saved");
        assert_eq!((edited.id.as_str(), edited.created_ms, edited.max_rounds), (a.id.as_str(), a.created_ms, 3));
        assert_eq!(loops().len(), 2);
        delete_loop(&a.id);
        assert_eq!(loops().iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), [b.id.as_str()]);
        // Kept across the database being opened again.
        reset();
        assert_eq!(loops().len(), 1);
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pinned_loop_stays_pinned_through_a_save_and_a_restart_until_unpinned_or_deleted() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-loop-pins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        let a = save_loop(&Loop { goal: "a".into(), ..Default::default() }).unwrap();
        let b = save_loop(&Loop { goal: "b".into(), ..Default::default() }).unwrap();
        assert_eq!(a.pinned_ms, 0, "not pinned to begin with");
        pin_loop(&a.id, true);
        let at = loops().into_iter().find(|l| l.id == a.id).unwrap().pinned_ms;
        assert!(at > 0);
        // Pinned again: it keeps its place. A save from the form (its copy says 0) doesn't unpin it.
        pin_loop(&a.id, true);
        save_loop(&Loop { goal: "a, edited".into(), pinned_ms: 0, ..a.clone() }).unwrap();
        let pinned = |id: &str| loops().into_iter().find(|l| l.id == id).map(|l| l.pinned_ms);
        assert_eq!((pinned(&a.id), pinned(&b.id)), (Some(at), Some(0)));
        // Kept across Cue starting again.
        reset();
        assert_eq!(pinned(&a.id), Some(at));
        pin_loop(&a.id, false);
        assert_eq!(pinned(&a.id), Some(0));
        // A deleted loop takes its pin with it.
        pin_loop(&b.id, true);
        delete_loop(&b.id);
        let left: i64 = with(|c| c.query_row("SELECT count(*) FROM loop_pins", [], |r| r.get(0))).unwrap();
        assert_eq!(left, 0);
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_database_from_before_loops_gains_the_table_and_keeps_what_it_had() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-before-loops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        // An older file: a draft saved, no loops table.
        {
            let c = Connection::open(path()).unwrap();
            c.execute_batch("CREATE TABLE drafts (key TEXT PRIMARY KEY, text TEXT NOT NULL DEFAULT '', images TEXT NOT NULL DEFAULT '[]', updated_ms INTEGER NOT NULL);
                INSERT INTO drafts (key, text, updated_ms) VALUES ('s:x', 'kept', 1);
                PRAGMA user_version = 6;").unwrap();
            let has: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'loops'", [], |r| r.get(0)).unwrap();
            assert_eq!(has, 0, "the old file has no loops table");
        }
        reset();
        assert!(loops().is_empty(), "opens, and the table is there");
        let saved = save_loop(&Loop { goal: "g".into(), check_cmd: "c".into(), max_rounds: 5, on_green: "wait".into(), ..Default::default() });
        assert!(saved.is_some());
        assert_eq!(loops().len(), 1);
        assert_eq!(draft_text("s:x"), "kept");
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_save_that_would_lose_a_change_written_meanwhile_is_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-save-unless-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        let run = save_run(&Run { loop_id: "l1".into(), status: "checking".into(), round: 1, decisions: vec![Decision { id: "d1".into(), status: "open".into(), ..Default::default() }], ..Default::default() }).unwrap();
        // The runner's copy, read before you changed d1: green, as it would save it.
        let stale = Run { status: "green".into(), ..run.clone() };
        update_run(&run.id, |r| r.decisions[0] = Decision { id: "d1".into(), status: "changed".into(), change: "UTC".into(), ..Default::default() });
        let waits = |r: &Run| r.decisions.iter().any(|d| d.status == "changed" && d.applied_round == 0);
        let kept = save_run_unless(&stale, waits).unwrap_err();
        assert_eq!((kept.status.as_str(), kept.decisions[0].change.as_str()), ("checking", "UTC"), "not saved green: the change waits for its round");
        // Nothing waiting: saved, the decisions as kept.
        update_run(&run.id, |r| r.decisions[0].applied_round = 2);
        let saved = save_run_unless(&stale, waits).unwrap().unwrap();
        assert_eq!((saved.status.as_str(), saved.decisions[0].applied_round), ("green", 2));
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_loop_kept_with_words_as_its_check_has_them_as_done_when_once_read_and_its_runs_stay_as_they_were() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-done-when-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        assert!(loops().is_empty());
        // Rows as Cue keeps them today: the check holds the dictated sentence; its data has no "done when"; its stopped
        // run (the sentence run in a shell, exit 127 both rounds) is in loop_runs. Beside it, a loop with a real command.
        let words = "I want the sync to come up as green on the menu bar, working everything perfectly.";
        let data = r#"{"time_min":45,"spend_usd":10.0,"scope":[],"signoff":["**/migrations/**"],"schedule":null,"mates":[],"cwd":"/work/menu-plugins","template":"","sources":{},"fired_ms":0,"seen_head":""}"#;
        let run = r#"{"id":"r1","loop_id":"l1","session_id":"s1","status":"stopped","stop":"progress","why":"Round 2 changed nothing in the folder.","round":2,"check_cmd":"I want the sync to come up as green on the menu bar, working everything perfectly.","rounds":[{"n":1,"exit":127,"pass":false,"tail":"zsh:2: command not found: I"},{"n":2,"exit":127,"pass":false,"tail":"zsh:2: command not found: I"}],"created_ms":5,"updated_ms":6}"#;
        with(|c| {
            c.execute("INSERT INTO loops (id, project, goal, check_cmd, max_rounds, on_green, created_ms, updated_ms, data) VALUES ('l1', 'menu-plugins', 'Make sure the sync plugins all work', ?1, 5, 'wait', 1, 2, ?2)", params![words, data])?;
            c.execute("INSERT INTO loops (id, project, goal, check_cmd, max_rounds, on_green, created_ms, updated_ms, data) VALUES ('l2', 'api', 'Fix the parser', 'cargo test parser', 3, 'wait', 0, 0, '{}')", [])?;
            c.execute("INSERT INTO loop_runs (id, loop_id, session_id, status, created_ms, updated_ms, data) VALUES ('r1', 'l1', 's1', 'stopped', 5, 6, ?1)", params![run])
        })
        .unwrap();
        let before_runs = runs();
        let all = loops();
        let l1 = all.iter().find(|l| l.id == "l1").unwrap();
        assert_eq!((l1.check_cmd.as_str(), l1.more.done_when.as_str(), l1.more.judge), ("", words, false));
        // Nothing else of it lost.
        assert_eq!((l1.goal.as_str(), l1.project.as_str(), l1.max_rounds, l1.updated_ms, l1.more.cwd.as_str(), l1.more.time_min), ("Make sure the sync plugins all work", "menu-plugins", 5, 2, "/work/menu-plugins", 45));
        let l2 = all.iter().find(|l| l.id == "l2").unwrap();
        assert_eq!((l2.check_cmd.as_str(), l2.more.done_when.as_str()), ("cargo test parser", ""), "a command stays the check");
        // Kept so, once: the row itself changed.
        let row: (String, String) = with(|c| c.query_row("SELECT check_cmd, data FROM loops WHERE id = 'l1'", [], |r| Ok((r.get(0)?, r.get(1)?)))).unwrap();
        assert_eq!(row.0, "");
        assert!(row.1.contains("\"done_when\":\"I want the sync"), "{}", row.1);
        // Its run, as it was.
        assert_eq!(runs(), before_runs);
        let r = super::super::loop_runs::run("r1").unwrap();
        assert_eq!((r.status.as_str(), r.stop.as_str(), r.check_cmd.as_str(), r.rounds.len(), r.rounds[1].exit), ("stopped", "progress", words, 2, Some(127)));
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_database_from_before_loop_runs_gains_the_table_and_keeps_its_loops() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-before-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        // An older file, as the first cut of loops left it: the loops table with a loop in it, no loop_runs.
        {
            let c = Connection::open(path()).unwrap();
            c.execute_batch("CREATE TABLE loops (id TEXT PRIMARY KEY, project TEXT NOT NULL DEFAULT '', session_id TEXT, goal TEXT NOT NULL,
                  check_cmd TEXT NOT NULL, max_rounds INTEGER NOT NULL DEFAULT 5, on_green TEXT NOT NULL DEFAULT 'wait', reviewer_model TEXT,
                  created_ms INTEGER NOT NULL, updated_ms INTEGER NOT NULL, data TEXT NOT NULL DEFAULT '{}');
                INSERT INTO loops (id, project, goal, check_cmd, created_ms, updated_ms) VALUES ('l1', 'cue', 'Make the suite pass', 'cargo test', 1, 1);
                PRAGMA user_version = 8;").unwrap();
            let has: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'loop_runs'", [], |r| r.get(0)).unwrap();
            assert_eq!(has, 0, "the old file has no loop_runs table");
        }
        reset();
        assert!(runs().is_empty(), "opens, and the table is there");
        let kept = loops();
        assert_eq!(kept.iter().map(|l| (l.id.as_str(), l.goal.as_str(), l.max_rounds)).collect::<Vec<_>>(), [("l1", "Make the suite pass", 5)]);
        let run = save_run(&Run { loop_id: "l1".into(), session_id: "s1".into(), status: "working".into(), round: 1, ..Default::default() }).expect("saved");
        assert_eq!(runs(), vec![run.clone()]);
        assert_eq!(super::super::loop_runs::run(&run.id).map(|r| r.status), Some("working".to_string()));
        // Kept across the database being opened again.
        reset();
        assert_eq!((runs().len(), loops().len()), (1, 1));
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
