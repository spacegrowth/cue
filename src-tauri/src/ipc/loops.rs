//! Loops: the definitions the Loops tab lists, saves and deletes (db/loops.rs), the checks a project's folder
//! suggests for a new one, and their runs: Start (a hosted Claude session for it, or the one it names) and what
//! you do on a run's card. The runner itself is the hub's (hub/loops/runner.rs).

use crate::ipc::{blocking, with_hub, StartOpts};
use crate::db::{self, Loop, Run};
use crate::hub::Hub;
use std::path::Path;
use std::sync::Arc;
use tauri::State;

/// The most rounds a loop may be given.
const MAX_ROUNDS: u32 = 10;
/// The most characters "may do alone" and "asks you first" keep (each goes into every run's round-1 message).
pub(crate) const RULE_MAX: usize = 500;

/// Every saved loop, the newest first.
#[tauri::command]
pub(crate) async fn loops_list() -> Result<Vec<Loop>, String> {
    blocking(db::loops).await
}

/// A loop saved (a new one when it has no id; Edit's changes to one when it has), as kept. The same things the form
/// asks for are checked here too.
#[tauri::command]
pub(crate) async fn loop_save(l: Loop) -> Result<Loop, String> {
    blocking(move || save_checked(l)).await?
}

/// `loop_save`'s work. An edit keeps the loop's id, its creation time and its runs (they point at its id), and the
/// scheduler's marks the form never sees (when it last ran, the HEAD it last saw), so editing a scheduled loop
/// never sets it off at once.
pub(crate) fn save_checked(mut l: Loop) -> Result<Loop, String> {
    if !l.id.is_empty() {
        let was = db::loops().into_iter().find(|k| k.id == l.id).ok_or("that loop is gone")?;
        // A run of it under way (or paused) keeps the loop as it was started: edit it once that run is over.
        if db::runs().iter().any(|r| r.loop_id == l.id && r.live()) {
            return Err("It's running: stop it or let it finish before editing it.".to_string());
        }
        keep_watch_place(&mut l, &was);
        l.more.fired_ms = was.more.fired_ms;
        l.more.seen_head = was.more.seen_head;
        // Closed or open is the "…" menu's (`loop_close`): an edit never changes it.
        l.more.closed_ms = was.more.closed_ms;
        // Its rules in your words are the band's (`loop_rules`): the form doesn't have them.
        l.more.alone = was.more.alone;
        l.more.asks = was.more.asks;
        // The Desk it was drafted on: the form doesn't have it.
        if l.more.desk.is_empty() {
            l.more.desk = was.more.desk;
        }
    }
    save_valid(l)
}

/// What `loop_save_live` did: the loop as kept, in words what happened, and the round its run takes the edit from
/// (None: no run of it was under way, a plain save).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct LiveSaved {
    #[serde(rename = "loop")]
    pub saved: Loop,
    pub said: String,
    pub from_round: Option<u32>,
}

/// Edit's Save while a run of the loop is live (`save_checked` refuses that): the loop saved, and that run's own copy
/// of what the form edits changed too, from its next round. The round under way goes on as it started; the next
/// round's message tells its lead what changed. With no run live it's `loop_save`.
#[tauri::command]
pub(crate) async fn loop_save_live(l: Loop) -> Result<LiveSaved, String> {
    blocking(move || save_live(l)).await?
}

/// `loop_save_live`'s work.
pub(crate) fn save_live(l: Loop) -> Result<LiveSaved, String> {
    let live = if l.id.is_empty() { None } else { db::runs().into_iter().find(|r| r.loop_id == l.id && r.live()) };
    match live {
        Some(run) => save_to_run(l, run),
        None => save_checked(l).map(|saved| LiveSaved { saved, said: "Saved.".into(), from_round: None }),
    }
}

/// `save_live` with `run` the loop's run found live: the loop saved, and the run's copy changed when it's still live
/// as it's written (it may have ended since it was found: then the edit is the next run's, and it says so).
pub(crate) fn save_to_run(mut l: Loop, run: Run) -> Result<LiveSaved, String> {
    let was = db::loops().into_iter().find(|k| k.id == l.id).ok_or("that loop is gone")?;
    if l.max_rounds < run.round {
        return Err(format!("It's on round {0} now: give it at least {0} rounds.", run.round));
    }
    let check = l.check_cmd.trim();
    if check.is_empty() && !run.check_cmd.is_empty() {
        return Err("It's running with a check command: keep one, or stop it before taking it out.".into());
    }
    if !check.is_empty() && check != run.check_cmd {
        if let Err(why) = crate::loop_check::runnable(check, &run.cwd) {
            return Err(format!("The check command isn't one Cue can run in its folder: {why}."));
        }
    }
    // As save_checked keeps them: its rules in your words are the band's, the scheduler's marks as they are now.
    l.more.alone = was.more.alone;
    l.more.asks = was.more.asks;
    if l.more.desk.is_empty() {
        l.more.desk = was.more.desk.clone();
    }
    keep_marks(&mut l);
    let saved = save_valid(l)?;
    // Only while it's still live as it's written: one that ended since it was found is left as it ended.
    let kept = db::update_run_if(&run.id, |r| r.live() && {
        take_edit(r, &saved);
        true
    });
    let kept = match kept {
        Some(Ok(Some(kept))) => kept,
        Some(Ok(None)) => return Err("The loop was saved, but Cue couldn't change its run: it goes on as it started. Try Save again.".into()),
        None | Some(Err(_)) => return Ok(LiveSaved { saved, said: "Saved. Its run has ended: the next run uses it.".into(), from_round: None }),
    };
    let n = from_round(&kept);
    let said = n.map_or_else(|| "Saved. Changes apply from the next round.".to_string(), |n| format!("Saved. Changes apply from round {n}."));
    Ok(LiveSaved { saved, said, from_round: n })
}

/// The round whose message tells run `r` (as kept just after the edit) of it: round 1 before any; the round held
/// for Resume; else the one after the round it's on, when its lead is in that round (at work, paused, waiting out a
/// limit or held). None while a round's end is being worked out (its check, its review, a commit): whether the next
/// round has begun can't be known from here.
fn from_round(r: &Run) -> Option<u32> {
    match r.status.as_str() {
        _ if r.round == 0 => Some(1),
        "paused" if !r.held_round.is_empty() => Some(r.round),
        "working" | "limited" | "paused" | "held" => Some(r.round + 1),
        _ => None,
    }
}

/// Run `r`'s own copy of what the form edits set from loop `l` as saved, stamped so an older copy of the run saved
/// later doesn't undo it (db `Run::take_edit`). What changed is kept for its lead's next round, unless it hasn't had
/// round 1 yet: that message carries the run as it is. Its rounds limit never goes below the round it's on.
fn take_edit(r: &mut Run, l: &Loop) {
    let mut changed: Vec<&str> = vec![];
    let mut set = |key: &'static str, differs: bool| {
        if differs {
            changed.push(key);
        }
        differs
    };
    if set("goal", r.goal != l.goal) {
        r.goal = l.goal.clone();
    }
    if set("done_when", r.done_when != l.more.done_when) {
        r.done_when = l.more.done_when.clone();
    }
    if set("check_cmd", r.check_cmd != l.check_cmd) {
        r.check_cmd = l.check_cmd.clone();
    }
    let max = l.max_rounds.max(r.round).max(1);
    if set("max_rounds", r.max_rounds != max) {
        r.max_rounds = max;
    }
    if set("time_min", r.time_min != l.more.time_min) {
        r.time_min = l.more.time_min;
    }
    if set("spend_usd", r.spend_usd != l.more.spend_usd) {
        // Raised, it warns again at 80% of the new budget.
        if l.more.spend_usd > r.spend_usd {
            r.spend_warned = false;
        }
        r.spend_usd = l.more.spend_usd;
    }
    if set("scope", r.scope != l.more.scope) {
        r.scope = l.more.scope.clone();
    }
    if set("signoff", r.signoff != l.more.signoff) {
        r.signoff = l.more.signoff.clone();
    }
    if set("on_green", r.on_green != l.on_green) {
        r.on_green = l.on_green.clone();
    }
    let reviewer = l.reviewer_model.clone().unwrap_or_default();
    if set("reviewer_model", r.reviewer_model != reviewer) {
        r.reviewer_model = reviewer;
    }
    if set("decide", r.decide != l.more.decide) {
        r.decide = l.more.decide.clone();
    }
    r.edited_ms = crate::model::now_ms().max(r.edited_ms + 1);
    if r.round > 0 {
        for key in changed {
            if !r.edited.iter().any(|k| k == key) {
                r.edited.push(key.to_string());
            }
        }
    }
}

/// The rules the loop's band edits in place (`key`: "goal" the job, "done_when", "alone", "asks", "on_green"), saved
/// to the loop as the form's Save would check them. Allowed while a run of it is under way: that run keeps the loop
/// as it was started (db `Run` holds its own copy), so the change is the next run's.
#[tauri::command]
pub(crate) async fn loop_rules(id: String, key: String, text: String) -> Result<Loop, String> {
    blocking(move || set_rule(&id, &key, &text)).await?
}

/// `loop_rules`' work.
pub(crate) fn set_rule(id: &str, key: &str, text: &str) -> Result<Loop, String> {
    let l = db::loops().into_iter().find(|k| k.id == id).ok_or("that loop is gone")?;
    apply_rule(l, key, text)
}

/// Rule `key` of loop `l` (as read, maybe a moment ago) set to `text` and saved, the scheduler's marks taken as they
/// are now (keep_marks), not as `l` had them.
pub(crate) fn apply_rule(mut l: Loop, key: &str, text: &str) -> Result<Loop, String> {
    let text = text.trim().to_string();
    match key {
        "goal" => l.goal = text,
        "done_when" => l.more.done_when = text,
        "alone" | "asks" if text.chars().count() > RULE_MAX => return Err(format!("Keep it under {RULE_MAX} characters: its lead gets it every run.")),
        "alone" => l.more.alone = text,
        "asks" => l.more.asks = text,
        "on_green" => l.on_green = text,
        _ => return Err(format!("no rule {key}")),
    }
    keep_marks(&mut l);
    save_valid(l)
}

/// The scheduler's marks (when it last fired, the HEAD it last saw) as kept now, read again just before a save: a save
/// that read the loop earlier never writes back marks the scheduler moved meanwhile, so it doesn't set it off again.
fn keep_marks(l: &mut Loop) {
    if let Some(now) = db::loops().into_iter().find(|k| k.id == l.id) {
        keep_watch_place(l, &now);
        l.more.fired_ms = now.more.fired_ms;
        l.more.seen_head = now.more.seen_head;
    }
}

/// Cue's place in the log a loop watches (#1407), which the form never sees: kept while the log stays the same, from
/// its start for another log.
fn keep_watch_place(l: &mut Loop, was: &Loop) {
    let same = l.more.watch_log.trim() == was.more.watch_log.trim();
    l.more.watch_at = if same { was.more.watch_at } else { 0 };
    l.more.watch_ino = if same { was.more.watch_ino } else { 0 };
}

/// A note of yours kept on loop `loop_id` (a new one with no `id`; else that one's words changed), for its next runs.
#[tauri::command]
pub(crate) async fn loop_note(hub: State<'_, Arc<Hub>>, loop_id: String, id: Option<String>, text: String) -> Result<(), String> {
    with_hub(&hub, move |h| keep_note(h, &loop_id, id.as_deref().unwrap_or(""), &text)).await?
}

/// `loop_note`'s work (the window's and any other caller's): `id` "" a new note.
pub(crate) fn keep_note(h: &Hub, loop_id: &str, id: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Say what it should keep in mind.".to_string());
    }
    if text.trim().chars().count() > db::NOTE_MAX {
        return Err(format!("Keep a note under {} characters.", db::NOTE_MAX));
    }
    if id.is_empty() {
        db::add_note(loop_id, text, "you", "").map(|_| ()).ok_or("Couldn't keep it")?;
    } else {
        db::edit_note(loop_id, id, text).then_some(()).ok_or("that note is gone")?;
    }
    h.loop_notes_changed();
    Ok(())
}

/// Note `id` of loop `loop_id` removed: its next runs don't get it.
#[tauri::command]
pub(crate) async fn loop_note_del(hub: State<'_, Arc<Hub>>, loop_id: String, id: String) -> Result<(), String> {
    with_hub(&hub, move |h| drop_note(h, &loop_id, &id)).await
}

/// `loop_note_del`'s work.
pub(crate) fn drop_note(h: &Hub, loop_id: &str, id: &str) {
    db::delete_note(loop_id, id);
    h.loop_notes_changed();
}

/// Pause the loop (its schedule, its times kept: `paused` true) or run it on its schedule again (false), saved as the
/// window's Pause the loop saves it (`loop_save` with the schedule's `paused` set). Set, not flipped: a retry or a
/// second tap leaves it as asked. What it did, in words.
#[cfg_attr(not(feature = "ext"), allow(dead_code))] // the optional add-on's caller
pub(crate) fn pause_schedule(id: &str, paused: bool) -> Result<String, String> {
    let mut l = db::loops().into_iter().find(|k| k.id == id).ok_or("that loop is gone")?;
    let s = l.more.schedule.as_mut().filter(|s| !s.every.is_empty()).ok_or("It has no schedule: start it with Run now.")?;
    let said = if paused { "Schedule paused" } else { "Its schedule runs again" };
    if s.paused == paused {
        return Ok(said.into());
    }
    s.paused = paused;
    save_checked(l)?;
    Ok(said.into())
}

/// A loop as `save_checked` keeps it once what only an edit needs is settled: its fields checked and saved.
fn save_valid(mut l: Loop) -> Result<Loop, String> {
    l.goal = l.goal.trim().to_string();
    l.check_cmd = l.check_cmd.trim().to_string();
    l.session_id = l.session_id.filter(|s| !s.is_empty());
    l.reviewer_model = l.reviewer_model.filter(|s| !s.is_empty());
    if l.goal.is_empty() {
        return Err("Say what the loop is for.".to_string());
    }
    l.more.done_when = l.more.done_when.trim().to_string();
    if l.more.done_when.is_empty() {
        return Err("Say when it's done, in plain words.".to_string());
    }
    // A check command is optional (Start then has the lead propose one), but one given must be a command: it's run in
    // a shell, and a sentence there only ever fails.
    if !l.check_cmd.is_empty() {
        if let Err(why) = crate::loop_check::runnable(&l.check_cmd, &l.more.cwd) {
            return Err(format!("The check command isn't one Cue can run: {why}. Say it in plain words under Done when, and leave Check command empty (the lead proposes one at Start) or write a command."));
        }
        l.more.judge = false;
    }
    // Which decisions wait for you: one-way ones unless it says otherwise (a loop from before the setting has none).
    if !matches!(l.more.decide.as_str(), "oneway" | "every" | "none") {
        l.more.decide = "oneway".into();
    }
    if !(1..=MAX_ROUNDS).contains(&l.max_rounds) {
        return Err(format!("Rounds: 1 to {MAX_ROUNDS}."));
    }
    if l.on_green != "wait" && l.on_green != "commit" {
        return Err("On green: wait for you, or commit.".to_string());
    }
    check_more(&mut l.more)?;
    db::save_loop(&l).ok_or_else(|| "Couldn't save it".to_string())
}

/// A loop's budgets, scope, sign-off paths, schedule and teammates, tidied and checked: what's wrong, said.
pub(crate) fn check_more(m: &mut db::More) -> Result<(), String> {
    let tidy = |v: &mut Vec<String>| {
        *v = v.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    };
    tidy(&mut m.scope);
    tidy(&mut m.signoff);
    if !(1..=24 * 60).contains(&m.time_min) {
        return Err("Time: 1 minute to 24 hours.".into());
    }
    // A loop on Codex has no spend limit (#1713): Codex reports no cost, so none could be kept to.
    if m.agent == "codex" {
        if m.spend_usd != 0.0 {
            return Err(CODEX_NO_SPEND.into());
        }
    } else if !(m.spend_usd > 0.0 && m.spend_usd <= 1000.0) {
        return Err("Spend: more than $0, up to $1000.".into());
    }
    if let Some(s) = &m.schedule {
        if !matches!(s.every.as_str(), "" | "once" | "daily" | "weekly" | "head") {
            return Err("Runs: once, daily, weekly or when HEAD changes.".into());
        }
        if s.at_min >= 24 * 60 || s.day > 6 {
            return Err("Pick a time of day (and a day of the week).".into());
        }
        if !s.every.is_empty() && m.cwd.trim().is_empty() {
            return Err("A scheduled loop needs a folder on this Mac: start a session in its project once.".into());
        }
    }
    if m.schedule.as_ref().is_some_and(|s| s.every.is_empty()) {
        m.schedule = None;
    }
    m.mates.retain(|t| !t.name.trim().is_empty());
    if let Some(no) = mates_refused(&m.agent, &m.mates) {
        return Err(no);
    }
    for t in &mut m.mates {
        t.name = t.name.trim().to_string();
        tidy(&mut t.files);
        if t.files.is_empty() {
            return Err(format!("Teammate {}: give it the files it owns.", t.name));
        }
    }
    for (i, a) in m.mates.iter().enumerate() {
        for b in &m.mates[i + 1..] {
            if a.name == b.name {
                return Err(format!("Two teammates are called {}.", a.name));
            }
            let shared = a.files.iter().find_map(|f| b.files.iter().find_map(|g| if g == f || db::glob_match(g, f) { Some(f.clone()) } else if db::glob_match(f, g) { Some(g.clone()) } else { None }));
            if let Some(f) = shared {
                return Err(format!("{} and {} would share {f}: each file has one owner.", a.name, b.name));
            }
        }
    }
    Ok(())
}

/// Why a loop on Codex takes no Spend limit (#1713), as its form says under Runs on.
pub(crate) const CODEX_NO_SPEND: &str = "Codex doesn't report cost, so a Codex loop stops on rounds and time, not spend: leave Spend empty for it.";

/// Why a loop led by `agent` ("pi", "codex", or "claude"/"" for Claude Code) can't have teammates `mates` (#1713):
/// a loop's teammates are Claude Code's own, which the round waits on and owns files by; Pi's and Codex's crew members
/// (#1711) aren't. None: it may.
pub(crate) fn mates_refused(agent: &str, mates: &[db::Mate]) -> Option<String> {
    let name = match agent {
        "pi" => "Pi",
        "codex" => "Codex",
        _ => return None,
    };
    (!mates.is_empty()).then(|| format!("Teammates: a loop on {name} can't have any yet: a loop's teammates are Claude Code's own. Take them out, or run it on Claude Code."))
}

/// The four templates New loop starts from (the Loops tab's empty state).
#[tauri::command]
pub(crate) async fn loop_templates() -> Result<Vec<Loop>, String> {
    Ok(db::templates())
}

/// "Make this a loop" on a hosted chat (and "Make this team a loop" on a lead with a team): the draft New loop opens with.
#[tauri::command]
pub(crate) async fn loop_draft(hub: State<'_, Arc<Hub>>, session_id: String) -> Result<Loop, String> {
    with_hub(&hub, move |h| h.loop_draft(&session_id)).await?
}

/// A loop drafted in a chat's reply (a ```cue-loop block): its setup steps as its card shows them, each with why it
/// can't be undone when it can't (hub/loops/loop_from_chat.rs).
#[tauri::command]
pub(crate) async fn loop_draft_steps(hub: State<'_, Arc<Hub>>, draft: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    with_hub(&hub, move |h| h.loop_draft_steps(&draft)).await
}

/// Start loop on that card: its setup and check run once (refused when the check can't run), then the loop saved and started in that chat (a new hosted session in its
/// folder when the chat can't lead it: hub/loops/loop_from_chat.rs `lead_here`).
/// A one-way setup step runs only with `approve` (the card's Approve and start).
/// → the Run, with `skipped`: the setup steps it skipped, each said with why (a worktree a first Start made).
#[tauri::command]
pub(crate) async fn loop_start_draft(hub: State<'_, Arc<Hub>>, session_id: String, draft: serde_json::Value, approve: Option<bool>) -> Result<serde_json::Value, String> {
    let d = with_hub(&hub, move |h| h.loop_start_draft(&session_id, &draft, approve.unwrap_or(false))).await??;
    let mut v = serde_json::to_value(&d.run).map_err(|e| e.to_string())?;
    v["skipped"] = serde_json::json!(d.skipped);
    Ok(v)
}

/// Check again on a card whose Start was stopped: its setup and check run, nothing started → what to show as ready
/// (its Start then starts it without running them again: hub/loops/loop_from_chat.rs `loop_ready_draft`).
#[tauri::command]
pub(crate) async fn loop_ready_draft(hub: State<'_, Arc<Hub>>, session_id: String, draft: serde_json::Value, approve: Option<bool>) -> Result<String, String> {
    with_hub(&hub, move |h| h.loop_ready_draft(&session_id, &draft, approve.unwrap_or(false))).await?
}

/// What a drafted loop's Start or Check again in chat `session_id` is running now (#1685): `{ what, why, cmd,
/// started_ms, tail }`, or null when nothing is (hub/loops/loop_progress.rs). The card asks while its Start waits.
#[tauri::command]
pub(crate) async fn loop_draft_progress(session_id: String) -> Result<serde_json::Value, String> {
    blocking(move || crate::hub::loops::loop_progress::of(&session_id)).await
}

/// A loop deleted.
#[tauri::command]
pub(crate) async fn loop_delete(hub: State<'_, Arc<Hub>>, id: String) -> Result<String, String> {
    with_hub(&hub, move |h| h.loop_delete(&id)).await?
}

/// A loop pinned on the Loops screen (`pinned` true) or unpinned (#1516): set, not flipped.
#[tauri::command]
pub(crate) async fn loop_pin(id: String, pinned: bool) -> Result<(), String> {
    blocking(move || db::pin_loop(&id, pinned)).await
}

/// Close loop `id` (`open` false, #1508) or open it again (true): what it did, in words (hub/loops/loop_close.rs).
#[tauri::command]
pub(crate) async fn loop_close(hub: State<'_, Arc<Hub>>, id: String, open: Option<bool>) -> Result<String, String> {
    with_hub(&hub, move |h| if open.unwrap_or(false) { h.loop_reopen(&id) } else { h.loop_close(&id) }).await?
}

/// Every run, the newest first.
#[tauri::command]
pub(crate) async fn loop_runs(hub: State<'_, Arc<Hub>>) -> Result<Vec<Run>, String> {
    with_hub(&hub, |h| h.loop_runs()).await
}

/// Run `id`'s changes since it began, as one diff (its Changed files opened in the diff over the page).
#[tauri::command]
pub(crate) async fn loop_run_diff(id: String) -> Result<String, String> {
    blocking(move || {
        let run = db::runs().into_iter().find(|r| r.id == id).ok_or("that run is gone")?;
        let base: crate::changes::Base = run.base.and_then(|b| serde_json::from_value(b).ok()).ok_or("its folder isn't a git repo with a commit")?;
        Ok(crate::changes::loops::diff_for_view(&base))
    })
    .await?
}

/// Start: loop `id` runs, in its session or a new hosted one in `cwd` (the project's folder on this Mac).
#[tauri::command]
pub(crate) async fn loop_start(hub: State<'_, Arc<Hub>>, id: String, cwd: String) -> Result<Run, String> {
    with_hub(&hub, move |h| start_loop(h, &id, &cwd)).await?
}

/// Pause, resume, stop, commit, fixes (with `text`), aside or discard on run `id`: what it did, said as a toast.
#[tauri::command]
pub(crate) async fn loop_act(hub: State<'_, Arc<Hub>>, id: String, act: String, text: Option<String>) -> Result<String, String> {
    with_hub(&hub, move |h| h.loop_act(&id, &act, text.as_deref().unwrap_or(""))).await?
}

/// Keep or Change (to `text`) decision `decision` of run `id`: what it did, said as a toast.
#[tauri::command]
pub(crate) async fn loop_decide(hub: State<'_, Arc<Hub>>, id: String, decision: String, act: String, text: Option<String>) -> Result<String, String> {
    with_hub(&hub, move |h| h.loop_decide(&id, &decision, &act, text.as_deref().unwrap_or(""))).await?
}

/// What Start (and Run now) says when a run of the loop is under way or paused: the window opens that run instead.
pub(crate) const RUNNING: &str = "It's already running: Open it";

/// What Start does. The loop's session must be one Cue hosts on this Mac; with none named, Claude Code is started
/// hosted in `cwd` for it, in auto mode (it works with nobody there to answer), named after the goal.
pub(crate) fn start_loop(h: &Arc<Hub>, id: &str, cwd: &str) -> Result<Run, String> {
    start_with(h, id, cwd, false)
}

/// Start in a new hosted session whatever session the loop names (a scheduled run: each starts its own).
pub(crate) fn start_loop_fresh(h: &Arc<Hub>, id: &str, cwd: &str) -> Result<Run, String> {
    start_with(h, id, cwd, true)
}

fn start_with(h: &Arc<Hub>, id: &str, cwd: &str, fresh: bool) -> Result<Run, String> {
    // One start of a loop at a time (a second click, or Start and its schedule at once), and never a second run
    // alongside one under way. A scheduled start checks this too, before it gets here (hub/loops/loop_sched.rs).
    let _starting = crate::hub::loops::Claim::take(format!("start:{id}")).ok_or(RUNNING)?;
    if db::runs().iter().any(|r| r.loop_id == id && r.live()) {
        return Err(RUNNING.into());
    }
    let l = db::loops().into_iter().find(|l| l.id == id).ok_or("that loop is gone")?;
    if l.more.closed_ms > 0 {
        return Err("It's closed: open it again first.".into());
    }
    if let Some(sid) = l.session_id.as_deref().filter(|_| !fresh) {
        let o = h.hosted_origin(sid).filter(|o| LEADS.contains(&o.harness.as_str())).ok_or("its session isn't a Claude Code, Pi or Codex session that runs in Cue: pick New session in Cue for it")?;
        if !o.machine.is_empty() {
            return Err("loops run on this Mac for now: its session is on a machine".into());
        }
        // A loop in a Pi or Codex session: no loop teammates there, whatever the loop says it runs on (#1713).
        if let Some(no) = mates_refused(&o.harness, &l.more.mates) {
            return Err(no);
        }
        // Nor a spend limit in a Codex session: it reports no cost (#1713).
        if o.harness == "codex" && l.more.spend_usd > 0.0 {
            return Err(CODEX_NO_SPEND.into());
        }
        return h.loop_begin(&l, sid, &o.cwd);
    }
    // Its folder, found harder than "the one the window knew" (ipc/loop_folder.rs), and kept on the loop.
    let dir = super::loop_folder::folder_for(h, &l, cwd).ok_or_else(|| format!("{}Cue couldn't find {}'s folder on this Mac: choose it", super::loop_folder::NO_FOLDER, if l.project.is_empty() { "this loop" } else { l.project.as_str() }))?;
    if l.more.cwd != dir {
        let mut kept = l.clone();
        kept.more.cwd = dir.clone();
        db::save_loop(&kept);
    }
    let dir = dir.as_str();
    // Free days (#1408): a loop that only reports, whose checks a command tests, runs them first with no session.
    if crate::hub::loops::loop_free::checks_first(&l, dir) {
        return h.loop_begin(&l, "", dir);
    }
    let sid = start_lead(h, &l, dir)?;
    h.loop_begin(&l, &sid, dir)
}

/// The agents a loop's lead can be (#1683, Codex #1713): Cue sends it each round and reads its turn's end the same way.
pub(crate) const LEADS: [&str; 3] = ["claude", "pi", "codex"];

/// A new hosted session in `dir` to lead a run of loop `l`: Claude Code in auto mode (it works with nobody there to
/// answer), or Pi or Codex when the loop says so (#1683, #1713), which have no auto mode: Pi with its gate as Settings
/// has it (it asks only before risky commands unless you set it to every one), Codex with the approvals its own config
/// sets; named after the loop: its id.
pub(crate) fn start_lead(h: &Arc<Hub>, l: &db::Loop, dir: &str) -> Result<String, String> {
    let agent = match l.more.agent.as_str() {
        "pi" => crate::hosted::Agent::Pi,
        "codex" => crate::hosted::Agent::Codex,
        _ => crate::hosted::Agent::Claude,
    };
    let perm = if agent == crate::hosted::Agent::Claude { "auto" } else { "" };
    let opts = StartOpts { hosted: true, perm: perm.into(), ..Default::default() };
    // Its lead is named as the loop is (the window marks it with the loop icon: ui/loops/clicks.js addOn.nameMark).
    let called = if l.more.name.trim().is_empty() { l.goal.trim() } else { l.more.name.trim() };
    let name: String = called.chars().take(60).collect();
    let started = crate::ipc::start_hosted(h, agent, dir, "", &name, &opts, &[]).map_err(|e| match e.strip_prefix(crate::ipc::UNTRUSTED) {
        Some(d) => format!("{} hasn't been trusted in {d}: start a session there once (+ New) and trust it", agent.name()),
        None => e,
    })?;
    Ok(started["session_id"].as_str().ok_or("the session didn't start")?.to_string())
}

/// The check commands a folder on this Mac suggests, as [{ cmd, from }]. The window asks only for a folder of
/// a session on this Mac: another machine's path is never looked up here (it can stall).
#[tauri::command]
pub(crate) async fn loop_checks(cwd: String) -> Result<Vec<serde_json::Value>, String> {
    blocking(move || checks_in(Path::new(&cwd)).into_iter().map(|(cmd, from)| serde_json::json!({ "cmd": cmd, "from": from })).collect()).await
}

/// The test commands `dir` plainly has: Cargo.toml, a package.json with a "test" script, or pytest's files.
pub(crate) fn checks_in(dir: &Path) -> Vec<(String, String)> {
    let mut out = vec![];
    if dir.join("Cargo.toml").is_file() {
        out.push(("cargo test".to_string(), "Cargo.toml".to_string()));
    }
    let has_test_script = std::fs::read_to_string(dir.join("package.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v["scripts"]["test"].as_str().is_some_and(|s| !s.trim().is_empty()));
    if has_test_script {
        out.push(("npm test".to_string(), "package.json".to_string()));
    }
    let pytest_file = ["pytest.ini", "tox.ini", "conftest.py"].into_iter().find(|f| dir.join(f).is_file());
    if let Some(f) = pytest_file {
        out.push(("pytest".to_string(), f.to_string()));
    } else if std::fs::read_to_string(dir.join("pyproject.toml")).is_ok_and(|t| t.contains("pytest")) {
        out.push(("pytest".to_string(), "pyproject.toml".to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_changes_the_loop_mid_run_for_the_next_run_and_the_form_keeps_it() {
        let _g = db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-loop-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        db::reset();
        let l = db::save_loop(&Loop { goal: "Keep api green".into(), check_cmd: String::new(), max_rounds: 3, on_green: "wait".into(), more: db::More { done_when: "npm test passes".into(), ..Default::default() }, ..Default::default() }).expect("saved");
        let run = db::save_run(&Run { loop_id: l.id.clone(), status: "working".into(), goal: l.goal.clone(), on_green: "wait".into(), ..Default::default() }).expect("kept");
        // The form can't save it while it runs; the band's rules can, and the run keeps what it started with.
        assert!(save_checked(l.clone()).is_err());
        assert_eq!(set_rule(&l.id, "asks", " Push, a new package ").map(|k| k.more.asks), Ok("Push, a new package".to_string()));
        assert_eq!(set_rule(&l.id, "on_green", "commit").map(|k| k.on_green), Ok("commit".to_string()));
        assert!(set_rule(&l.id, "on_green", "maybe").is_err(), "checked as the form's Save checks it");
        assert!(set_rule(&l.id, "done_when", "").is_err());
        assert!(set_rule(&l.id, "alone", &"x".repeat(RULE_MAX + 1)).is_err(), "its lead gets it every run: kept short");
        assert!(set_rule(&l.id, "alone", "").is_ok_and(|k| k.more.alone.is_empty()), "empty: it follows the settings again");
        assert_eq!(db::run(&run.id).map(|r| r.on_green), Some("wait".to_string()), "the run under way is as it started");
        // Once it's over, a save from the form (which has no rules in your words) keeps them.
        db::update_run(&run.id, |r| r.status = "committed".into());
        let kept = db::loops().into_iter().find(|k| k.id == l.id).unwrap();
        let saved = save_checked(Loop { more: db::More { asks: String::new(), ..kept.more.clone() }, ..kept }).expect("saved");
        assert_eq!(saved.more.asks, "Push, a new package");
        std::env::remove_var("CUE_HOME");
        db::reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_suggests_the_tests_it_plainly_has() {
        let dir = std::env::temp_dir().join(format!("cue-loop-checks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(checks_in(&dir).is_empty());
        std::fs::write(dir.join("Cargo.toml"), "[package]").unwrap();
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"test":"vitest"}}"#).unwrap();
        std::fs::write(dir.join("pytest.ini"), "").unwrap();
        let got: Vec<_> = checks_in(&dir).into_iter().map(|(c, _)| c).collect();
        assert_eq!(got, ["cargo test", "npm test", "pytest"]);
        // A package.json with no test script suggests nothing.
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"build":"x"}}"#).unwrap();
        assert!(!checks_in(&dir).iter().any(|(c, _)| c == "npm test"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
