//! A loop that finds and reports instead of fixing (More `report`): its lead does the testing the goal asks for and
//! writes a `FOUND:` line per problem, changing nothing. At the round's end (loop_round.rs `loop_check`, after the
//! gates) there's no reviewer, no next round and no commit: what it found, and what its check command says failed, go
//! to the Desk lead of the loop's project, who decides what becomes an item.

use crate::hub::*;
use crate::db::{self, Run};
use super::runner::{first_line, plural, short, ASK_RULE, INBOX_RULE};

/// The most lines of a failing check's output the Desk lead gets.
const TAIL_LINES: usize = 40;

impl Hub {
    /// The round of a run that only reports is over (`checked`, or `judged`: no check command ran): nothing failed, it
    /// ends there; else what failed goes to the Desk lead and it ends. No Desk to tell (or several) stops it.
    /// `changed`: what a gate said of the files changed in its folder meanwhile (#994), told beside what it found.
    pub(super) fn loop_report(self: &std::sync::Arc<Self>, mut run: Run, checked: &crate::loop_check::Checked, flaky: Option<&crate::loop_check::Checked>, judged: bool, changed: Option<&str>) {
        // Its log watcher (#1407): what its rules flag since the last run joins the lead's own lines; the place in the
        // log is kept only once the Desk lead has them (or nothing failed), so a run that couldn't tell reads them again.
        let (log, watched) = (super::loop_watch::log_of(&run), super::loop_watch::watch(&run));
        let round = run.round;
        if let Some(r) = run.rounds.iter_mut().find(|r| r.n == round).filter(|_| !watched.found.is_empty()) {
            r.found.extend(watched.found.iter().cloned());
        }
        let found: Vec<String> = run.rounds.iter().flat_map(|r| r.found.iter().cloned()).collect();
        let failed = !judged && !checked.pass();
        // Its check command failed once and passed when Cue ran it again (`flaky`, #1406): told, as flaky.
        if found.is_empty() && !failed && flaky.is_none() {
            let why = changed.map_or("Nothing failed.".to_string(), |c| format!("Nothing failed. {c}"));
            // Pass twice (#1406): a clean run counts toward each fixed item's "passes again".
            if let Ok(desk) = self.loop_desk(&run) {
                self.loop_good_run(&run, &desk, true);
            }
            super::loop_watch::keep_place(&run, watched.place, &log);
            return self.loop_reported(run, &why);
        }
        let desk = match self.loop_desk(&run) {
            Ok(d) => d,
            Err(why) => return self.loop_stop_as(run, "error", &why),
        };
        let head = crate::changes::loops::branch_and_head(&run.cwd).1;
        let held = self.loop_failed_again(&run, &desk);
        self.loop_good_run(&run, &desk, !failed && flaky.is_none());
        let mut text = report_message(&run, &found, &held, failed.then_some(checked), flaky, short(&head));
        if let Some(c) = changed {
            text.push_str(&format!("\n\nWhile it ran: {c} It was told to change nothing, so this may be another session's work in {}.", run.cwd));
        }
        // A FOUND line often is the check's failure in words: the check counts only when its lead found nothing.
        let n = if !found.is_empty() { found.len() } else if failed { checked.failing.len().max(1) } else { 1 };
        match crate::desk::hub::lead::desk_send_cue(self, &desk, &text, crate::sessions::Kind::Question) {
            Ok(_) => {
                super::loop_watch::keep_place(&run, watched.place, &log);
                self.loop_reported(run, &format!("Told the Desk lead: {n} problem{}.", plural(n as u32)))
            }
            Err(e) => self.loop_stop_as(run, "error", &format!("Couldn't tell the Desk lead: {}", first_line(&e))),
        }
    }

    /// A run that only reports, stopped by its time or spend limit (#1013, docs/loops-getting-value.md §8.1): the
    /// Desk lead still gets what it found (kept from its cut-off turn by `keep_cut_off`), marked as stopped early, or
    /// that it stopped before it found anything. The stop stays yours to act on (more time, more spend); its reason
    /// says whether the lead was told.
    pub(crate) fn loop_report_stopped(self: &std::sync::Arc<Self>, id: &str) {
        let Some(mut run) = db::run(id).filter(|r| r.report && r.status == "stopped" && stops_early(&r.stop)) else { return };
        let found: Vec<String> = run.rounds.iter().flat_map(|r| r.found.iter().cloned()).collect();
        let told = match self.loop_desk(&run) {
            Err(why) => format!("Couldn't tell the Desk lead: {why}"),
            Ok(desk) => {
                let held = self.loop_failed_again(&run, &desk);
                let text = stopped_message(&run, &found, &held);
                match crate::desk::hub::lead::desk_send_cue(self, &desk, &text, crate::sessions::Kind::Question) {
                    Ok(_) if found.is_empty() => "Told the Desk lead it stopped before finding anything.".to_string(),
                    Ok(_) => format!("Told the Desk lead what it found by then: {} problem{}.", found.len(), plural(found.len() as u32)),
                    Err(e) => format!("Couldn't tell the Desk lead: {}", first_line(&e)),
                }
            }
        };
        // Read again: you may have acted on the stop meanwhile; only its reason gets the line, and only while stopped.
        if let Some(now) = db::run(id).filter(|r| r.status == "stopped") {
            run = now;
            run.why = format!("{} {told}", run.why);
            self.loop_save(&run);
        }
        self.loops_changed();
    }

    /// Each check a problem of run `run` breaks that an item of Desk `desk` holds already, as Cue, not the lead, puts
    /// it there however the run worded it: an open item gets it as "failed again" (#1404, once per run); one whose fix
    /// landed is marked "Repeated", and its whole problem goes to a review by a session that built none of it (#1405,
    /// desk/one_cause.rs `repeat`). Each as (check, what the lead's message says of it).
    fn loop_failed_again(&self, run: &Run, desk: &str) -> Vec<Held> {
        use crate::desk::one_cause;
        // A check whose every problem was flaky (#1406) neither fails again nor repeats: the lead is told so.
        let (checks, flaky) = super::loop_twice::checks_of(run);
        let mut held: Vec<Held> = flaky.into_iter().map(|c| (c, super::loop_twice::FLAKY_HELD.to_string())).collect();
        if checks.is_empty() {
            return held;
        }
        let now = now_ms();
        let name = loop_name(run);
        let seen = one_cause::RunSeen { id: &run.id, name: &name, started: run.created_ms };
        let (fx, more) = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let mut held = vec![];
            for c in &checks {
                if let Some(id) = one_cause::holder(&st.desk.items, desk, std::slice::from_ref(c)).map(|i| i.id.clone()) {
                    let Some(it) = st.desk.item_mut(&id) else { continue };
                    if one_cause::failed_again(it, &run.id, c, now) {
                        it.updated = crate::desk::hub::core::desk::secs(now);
                        fx.items.push(id.clone());
                    }
                    held.push((c.clone(), again_words(&id, &it.title)));
                } else if let Some(r) = one_cause::repeat(&mut st.desk, desk, &seen, c, now) {
                    fx.items.extend([r.fixed.clone(), r.review.clone()].into_iter().filter(|i| !i.is_empty()));
                    held.push((c.clone(), repeat_words(&r)));
                }
            }
            (fx, held)
        });
        self.desk_done(fx);
        held.extend(more);
        held
    }

    /// A run that only reports ends, finished, for `why`: nothing waits on you, nothing is committed.
    fn loop_reported(&self, mut run: Run, why: &str) {
        run.status = "reported".into();
        run.why = why.to_string();
        run.step = String::new();
        run.ended_ms = Some(now_ms());
        run.changes = self.loop_changes(&run);
        self.loop_save(&run);
        super::loop_owner::turn_over(&run.session_id);
        self.inbox_run_ended(&run);
        self.notify_about(&format!("loop:{}", run.id), "Loop done", why);
    }

    /// The Desk run `run` reports to: the one its loop was drafted on, when that Desk is still here (#994); else the
    /// Desks on its project (as the Desk finds one for a session with no item, desk/model.rs `scopes`), else the older
    /// Desk named for it; of several, the one whose folder is the run's. Exactly one, or why not.
    fn loop_desk(&self, run: &Run) -> Result<String, String> {
        let project = run.project.as_str();
        let drafted_on = db::loops().into_iter().find(|l| l.id == run.loop_id).map(|l| l.more.desk).unwrap_or_default();
        let (ids, names) = self.read(|st| {
            let d = &st.desk;
            if !drafted_on.is_empty() && (d.spaces.contains_key(&drafted_on) || d.lead.contains_key(&drafted_on)) {
                return (vec![drafted_on.clone()], vec![]);
            }
            let mut ids: Vec<String> = d.spaces.values().filter(|s| s.project == project).map(|s| s.id.clone()).collect();
            let legacy = !project.is_empty() && (d.lead.contains_key(project) || d.members.get(project).is_some_and(|m| !m.is_empty()) || d.items.iter().any(|i| i.project == project));
            if legacy {
                ids.push(project.to_string());
            }
            ids.sort();
            ids.dedup();
            // Several: the one whose folder the run is in (a Desk named for the project has no folder of its own).
            if ids.len() > 1 {
                let cwd = std::path::Path::new(&run.cwd);
                let here: Vec<String> = ids.iter().filter(|i| d.spaces.get(*i).is_some_and(|s| !s.folder.is_empty() && cwd.starts_with(&s.folder))).cloned().collect();
                if here.len() == 1 {
                    ids = here;
                }
            }
            let names: Vec<String> = ids.iter().map(|i| d.name_of(i).to_string()).collect();
            (ids, names)
        });
        let what = if project.is_empty() { "this loop's project".to_string() } else { project.to_string() };
        match ids.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(format!("No Desk for {what}: there's no Desk lead to tell what it found.")),
            _ => Err(format!("Several Desks on {what} ({}); Cue can't tell which one's lead to tell.", names.join(", "))),
        }
    }
}

/// How a report run's lead writes each problem (#1061): how bad, then one short plain line anyone can read, then
/// where and a guess at the fix (#1403: a guess, never a fix brief), which Cue folds under that line. Read back by `finding`.
pub(super) const FOUND_FORMAT: &str = "FOUND: <high, medium or low> | <what's wrong, in plain words anyone can read, under 12 words, no file names or code> | where: <file, page, test or command> | guess: <what you think might fix it>\n(A FOUND line is one problem only: never a heading, a list's title or a summary. Before you write one, try what failed once more: one that passed the second time still gets its line, ending `| flaky`.)";

/// `FOUND_FORMAT` for run `run`: with a checks page (#1402), each line also names the check it breaks.
pub(super) fn found_format(run: &Run) -> String {
    if run.checks.is_empty() {
        return FOUND_FORMAT.to_string();
    }
    FOUND_FORMAT.replacen("| guess: <what you think might fix it>", "| guess: <what you think might fix it> | check: <its check's name on the checks page, or new>", 1)
}

/// Round 1 of a run that only reports: the goal, and that it tests, changes nothing and writes a FOUND line per problem.
pub(super) fn first_message(run: &Run) -> String {
    let check = if run.check_cmd.is_empty() {
        String::new()
    } else {
        format!(" When you end your turn, Cue also runs `{}` in {} itself, and reports what it says failed beside your lines.", run.check_cmd, run.cwd)
    };
    let mut text = format!(
        "{}\n\nThis is a loop Cue runs, in {}, to find problems and report them, not to fix them. Do the testing the goal asks for. Don't fix anything and don't change files: no edits, no new files, no commits. For each problem you find, write a line of its own:\n{}\nThen end your turn.{check} Cue sends what was found to the Desk lead, who decides what to do about it.",
        run.goal, run.cwd, found_format(run)
    );
    text.push_str(&super::loop_checks::lead_words(&run.cwd, &run.checks));
    text.push_str(&super::loop_watch::lead_words(run));
    text.push_str(&full_run_words(&run.cwd));
    text.push_str("\n\n");
    text.push_str(ASK_RULE);
    text.push_str(INBOX_RULE);
    text.push_str(&super::loop_notes::carried_message(run));
    text
}

/// Where Cue's last full run of every test of the project in `cwd` is, and to read it before running any test
/// (docs/loops-getting-value.md §8.3): "" when Cue keeps none for that project.
pub(super) fn full_run_words(cwd: &str) -> String {
    let Some(file) = crate::desk::hub::landing::full_run_kit::result_file_for(cwd) else { return String::new() };
    format!(
        "\n\nCue already runs every test of this project once after each landing, in a clean copy of its own. That run's result is in {}: the last commit that passed, the latest run's result (what failed, the commit that broke it, what's flaky) and when. Read it before running any test. Take what it says failed as given rather than running the whole suite again; run only the few tests you need to look at something closely. If the commit you're asked about hasn't finished a run there yet, say so instead of running the suite.",
        file.display()
    )
}

/// The stops that cut a report-only run's turn short (its time, its spend): what it found so far still goes to the
/// Desk lead. A usage limit isn't one: the run waits it out and carries on, and its lines are kept meanwhile.
pub(super) fn stops_early(kind: &str) -> bool {
    matches!(kind, "time" | "spend")
}

/// A report-only run's turn cut short (a stop, or a usage limit): the FOUND lines it has written so far, read from
/// its transcript, kept on its round.
/// `at`: where that turn began in it (`log_at` before its end was counted).
pub(super) fn keep_cut_off(hub: &Hub, run: &mut Run, at: u64) {
    let log = hub.read(|st| st.sessions.origin(&run.session_id)).map(|o| o.transcript_path).unwrap_or_default();
    let said = said_since(&log, at);
    keep_found(run, &said);
}

/// The lead's own words (its text blocks, not a teammate's) in transcript `path` from byte `at` on, whole lines only.
/// A Pi log or a Codex rollout is read in Claude Code's shape (steps' `shaped_lines`), so a loop led by a Codex keeps
/// what it said too (#1713).
pub(super) fn said_since(path: &str, at: u64) -> String {
    let Ok(bytes) = std::fs::read(path) else { return String::new() };
    let from = if at as usize > bytes.len() { 0 } else { at as usize };
    let rest = &bytes[from..];
    let whole = rest.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let lines: String = String::from_utf8_lossy(&rest[..whole]).lines().filter(|l| l.contains("\"assistant\"")).flat_map(|l| [l, "\n"]).collect();
    let mut said = vec![];
    for v in crate::logs::steps::shaped_lines(path, &lines) {
        if v["type"] != "assistant" || v["isSidechain"].as_bool() == Some(true) {
            continue;
        }
        for c in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
            if c["type"] == "text" {
                said.push(c["text"].as_str().unwrap_or("").to_string());
            }
        }
    }
    said.join("\n")
}

/// What the Desk lead is told when a report-only run stopped at its limit: what it found by then (`found`), marked
/// as stopped early, or that it found nothing before it stopped: so a cut-off sweep is never taken for a clean one.
pub(super) fn stopped_message(run: &Run, found: &[String], held: &[Held]) -> String {
    let limit = if run.stop == "spend" { "spend" } else { "time" };
    let mut text = format!("{} It stopped early at its {limit} limit ({}).", header(run), run.why.trim_end_matches('.'));
    if found.is_empty() {
        text.push_str(" It hadn't written a FOUND line by then, so nothing it was asked to test is known to pass or fail.");
    } else {
        text.push_str(&format!(" These are the problems it found by then, not a full pass{}. Add, update or drop items as you see fit; it doesn't fix them.{}\n\n", how_bad(found), loop_tag(run)));
        text.push_str(&found_under_checks(run, found, held));
    }
    text
}

/// A check of a run's problems that an item holds (#1404, #1405): (check, what the lead is told of it after its name).
pub(super) type Held = (String, String);

/// An open item holds the check (#1404): Cue noted it there.
fn again_words(id: &str, title: &str) -> String {
    format!(" · failed again: already #{id} ({title}), and Cue noted it there; file nothing for it")
}

/// The check's item had landed its fix (#1405): a repeat, which stops the line.
fn repeat_words(r: &crate::desk::one_cause::Repeat) -> String {
    let (id, title) = (&r.fixed, &r.title);
    if r.before_fix {
        return format!(" · this run started before #{id} ({title}) landed its fix, so it tested the old code: no repeat; file nothing for it");
    }
    let review = &r.review;
    let start = if r.filed { format!("Cue filed #{review} for a session that built none of #{id} to review the whole problem; route it to new (a session that worked on #{id} can't take it)") } else { format!("Cue put it on #{review}, the review of it already open") };
    format!(" · repeated after its fix: #{id} ({title}) had landed, and Cue marked it Repeated. A repeat stops the line: {start}. Don't fix it again and file no fix item for it: once the review says why the fix didn't hold, ask the user before anything is fixed again")
}

/// The name of run `run`'s loop, else the start of its goal.
fn loop_name(run: &Run) -> String {
    let name = if run.goal.is_empty() { "a loop" } else { first_line(&run.goal) };
    db::loops().into_iter().find(|l| l.id == run.loop_id).map(|l| l.more.name).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| name.chars().take(60).collect())
}

/// `[From loop <name>, run <id>]`: which loop, and which run of it, so the lead can say where an item came from.
fn header(run: &Run) -> String {
    format!("[From loop {}, run {}]", loop_name(run), run.id)
}

/// What links an item the lead files from run `run` back to it (#1013 with the loop tag on items).
fn loop_tag(run: &Run) -> String {
    // With a checks page (#1404): the item keeps the checks it covers, so a later run's failure of one finds it.
    let checks = if run.checks.is_empty() { "" } else { " Add `| check: <the problem's check>` too: one cause is one item, so one cause behind several checks is one ITEM line naming them all (`check: a, b`); a problem under \"new\" gets none. A check an open item already holds goes onto that item, never a second one." };
    format!(" On each ITEM line you file for one of them, add `| loop: {}`, so its item links back to this loop.{checks} Each such item starts as \"find the cause\": title it \"Find why <the problem>\", and its holder makes the fault happen on purpose and shows why before anything is fixed (Cue words it so if you don't); a problem's guess is the tester's guess, not the fix to brief. When you tell the user, use each problem's short line and how bad it is; the details under it are for the items.", run.id)
}

impl Hub {
    /// Its lead's words as it says them (`agent` None; a teammate's are its own to report): a run that only reports
    /// keeps each `FOUND:` line at once, not at its turn's end, so a turn cut short (a time or spend stop) still has
    /// them, and its Now tab counts them as they come ("3 found so far").
    pub(crate) fn loop_found_said(&self, sid: &str, text: &str, agent: Option<&str>) {
        if agent.is_some() || !text.to_ascii_lowercase().contains("found:") || found_lines(text).is_empty() {
            return;
        }
        let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.report && r.active()) else { return };
        let count = |r: &Run| r.rounds.iter().map(|x| x.found.len()).sum::<usize>();
        let kept = db::update_run_if(&run.id, |r| {
            let before = count(r);
            keep_found(r, text);
            count(r) > before
        });
        if matches!(kept, Some(Ok(Some(_)))) {
            self.loops_changed();
        }
    }
}

/// The `FOUND:` lines of a turn's words `said` kept on the run's round under way (each once).
pub(super) fn keep_found(run: &mut Run, said: &str) {
    let n = run.round;
    let Some(r) = run.rounds.iter_mut().find(|r| r.n == n) else { return };
    for f in found_lines(said) {
        if !r.found.contains(&f) {
            r.found.push(f);
        }
    }
}

/// The words of each `FOUND:` line in `said` (any case, list marks and bold around the mark allowed: `**FOUND:**`;
/// bold that closes the text's own stays), empty ones and headings (ending in ":") left out.
pub(super) fn found_lines(said: &str) -> Vec<String> {
    said.lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '>', ' ']).trim())
        .filter_map(|l| l.get(..6).filter(|p| p.eq_ignore_ascii_case("found:")).map(|_| l[6..].trim_start_matches('*').trim().to_string()))
        // A FOUND line that only heads a list ("Low-risk notes, one item:") is no problem of its own (#1061).
        .filter(|f| !f.is_empty() && !f.ends_with(':'))
        .collect()
}

/// One FOUND line read as its parts (#1061, `FOUND_FORMAT`): how bad ("high", "medium", "low", or "" when its lead
/// didn't say), the short plain line, and the rest ("where: …", "guess: …") as written; a "fix: …" is told as the
/// "guess: …" it is (#1403), since the tester only saw the fault. A line in the older free form is all title.
/// `flaky` (#1406): it failed, then passed when its lead tried it once more (a `| flaky` part, taken out of `more`).
pub(crate) struct Finding {
    pub sev: &'static str,
    pub title: String,
    pub more: Vec<String>,
    pub flaky: bool,
}

pub(crate) fn finding(f: &str) -> Finding {
    let mut parts = f.split('|').map(str::trim).filter(|p| !p.is_empty());
    let first = parts.next().unwrap_or("");
    let sev = match first.trim_matches(['[', ']', '(', ')', '*']).to_ascii_lowercase().as_str() {
        "high" | "serious" | "critical" => "high",
        "medium" | "med" => "medium",
        "low" | "minor" => "low",
        _ => "",
    };
    let title = if sev.is_empty() { first.to_string() } else { parts.next().unwrap_or("").to_string() };
    let guess = |p: &str| match p.split_once(':') {
        Some((k, v)) if k.trim().eq_ignore_ascii_case("fix") => format!("guess:{v}"),
        _ => p.to_string(),
    };
    let (flaky, more): (Vec<&str>, Vec<&str>) = parts.partition(|p| super::loop_twice::is_flaky_part(p));
    Finding { sev, title, more: more.into_iter().map(guess).collect(), flaky: !flaky.is_empty() }
}

fn plural_n(n: usize, word: &str) -> String {
    format!("{n} {word}{}", plural(n as u32))
}

/// How bad `found` is, in a few words (": 1 high, 2 low"), "" when none of its lines says.
fn how_bad(found: &[String]) -> String {
    let sevs: Vec<&str> = found.iter().map(|f| finding(f).sev).collect();
    let flaky = super::loop_twice::flaky_words(found);
    if sevs.iter().all(|s| s.is_empty()) {
        return if flaky.is_empty() { String::new() } else { format!(": {flaky}") };
    }
    let mut parts: Vec<String> = ["high", "medium", "low"].iter().map(|k| (k, sevs.iter().filter(|s| *s == k).count())).filter(|(_, n)| *n > 0).map(|(k, n)| format!("{n} {k}")).collect();
    let other = sevs.iter().filter(|s| s.is_empty()).count();
    if other > 0 {
        parts.push(format!("{other} not rated"));
    }
    let flaky = if flaky.is_empty() { flaky } else { format!("; {flaky}") };
    format!(": {}{flaky}", parts.join(", "))
}

/// `found` as the Desk lead reads it: worst first, one short line each with how bad it is, and where and the fix
/// indented under it, so its own words to you can stay as plain.
fn found_list(found: &[String]) -> String {
    let rank = |s: &str| ["high", "medium", "low", ""].iter().position(|k| *k == s).unwrap_or(3);
    let mut list: Vec<Finding> = found.iter().map(|f| finding(f)).collect();
    list.sort_by_key(|f| rank(f.sev));
    list.iter()
        .map(|f| {
            // Flaky (#1406): it passed when tried again, said beside how bad it is.
            let sev = match (f.sev, f.flaky) {
                ("", false) => String::new(),
                ("", true) => " (flaky)".to_string(),
                (s, true) => format!(" ({s}, flaky)"),
                (s, false) => format!(" ({s})"),
            };
            let more = if f.more.is_empty() { String::new() } else { format!("\n  {}", f.more.join(" · ")) };
            format!("- {}{sev}{more}", f.title)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `found` as the Desk lead reads it for run `run`: with no checks page, `found_list`; with one (#1402), each problem
/// under its check's name, in the page's order, then those under "new" (a name the page doesn't have, or none). A
/// check an open item holds (`held`, #1404) says which: Cue put it there, so the lead files nothing for it.
fn found_under_checks(run: &Run, found: &[String], held: &[Held]) -> String {
    use super::loop_checks::{check_of, read, NEW};
    if run.checks.is_empty() {
        return found_list(found);
    }
    let (at, known) = read(&run.cwd, &run.checks);
    let (names, note) = match known {
        Ok(n) => (n, format!("Each problem is under the check it breaks, from the checks page {at}; those under \"{NEW}\" match no check on it, and may be checks to add.")),
        Err(why) => (vec![], format!("The checks page is {at}, but Cue {why}, so every problem is under \"{NEW}\".")),
    };
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    for f in found {
        let mut parts = finding(f);
        let check = check_of(&mut parts, &names);
        let line = std::iter::once(if parts.sev.is_empty() { String::new() } else { parts.sev.to_string() }).chain(std::iter::once(parts.title)).chain(parts.more).chain(parts.flaky.then(|| "flaky".to_string())).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" | ");
        match groups.iter_mut().find(|(c, _)| *c == check) {
            Some((_, g)) => g.push(line),
            None => groups.push((check, vec![line])),
        }
    }
    let rank = |c: &str| names.iter().position(|n| n == c).unwrap_or(usize::MAX);
    groups.sort_by_key(|(c, _)| rank(c));
    let mut text = note;
    for (check, list) in groups {
        let on = held.iter().find(|(c, _)| *c == check).map(|(_, w)| w.as_str()).unwrap_or_default();
        text.push_str(&format!("\n\n**{check}**{on}\n{}", found_list(&list)));
    }
    text
}

/// What the Desk lead is told: which loop, what it found, and (its check failed) the failing tests, the end of the
/// output and the HEAD it ran on; or (#1406) that it failed once and passed when Cue ran it again (`flaky`, its first try).
pub(super) fn report_message(run: &Run, found: &[String], held: &[Held], failed: Option<&crate::loop_check::Checked>, flaky: Option<&crate::loop_check::Checked>, head: &str) -> String {
    let what = if found.is_empty() && failed.is_none() && flaky.is_some() {
        "Its check was flaky".to_string()
    } else if found.is_empty() { "Its check failed".to_string() } else { format!("It found {}{}", plural_n(found.len(), "problem"), how_bad(found)) };
    let mut text = format!("{} {what}. Add, update or drop items as you see fit; it doesn't fix them.{}", header(run), loop_tag(run));
    if !found.is_empty() {
        text.push_str("\n\n");
        text.push_str(&found_under_checks(run, found, held));
    }
    if let Some(c) = failed {
        let exit = c.exit.map_or("it was ended".to_string(), |e| format!("exit {e}"));
        let at = if head.is_empty() { String::new() } else { format!(" at {head}") };
        text.push_str(&format!("\n\n`{}` failed in {}{at} ({exit}).", run.check_cmd, run.cwd));
        if !c.failing.is_empty() {
            text.push_str(&format!(" Failing: {}.", c.failing.join(", ")));
        }
        let lines: Vec<&str> = c.tail.lines().collect();
        let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
        if !tail.trim().is_empty() {
            text.push_str(&format!(" The end of its output:\n\n```\n{tail}\n```"));
        }
    }
    if let Some(first) = flaky {
        text.push_str(&super::loop_twice::cmd_flaky_words(run, first, head));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_lines_are_read_from_a_turns_words() {
        let said = "Ran the suite.\nFOUND: login page 500s on submit (src/login.rs, POST /login)\n- **FOUND:** the export button does nothing\nFOUND: x **bold**\nfound:\nFOUND: Low-risk notes, one item:\nNo more.";
        assert_eq!(found_lines(said), ["login page 500s on submit (src/login.rs, POST /login)", "the export button does nothing", "x **bold**"]);
    }

    #[test]
    fn a_found_line_reads_as_how_bad_a_short_line_and_its_details() {
        let f = finding("high | The login page breaks when you send it | where: src/login.rs, POST /login | fix: check the form's empty fields");
        assert_eq!((f.sev, f.title.as_str(), f.more.len()), ("high", "The login page breaks when you send it", 2));
        // A tester's "fix:" is told as the guess it is (#1403).
        assert_eq!(f.more[1], "guess: check the form's empty fields");
        let old = finding("login page 500s on submit (src/login.rs)");
        assert_eq!((old.sev, old.title.as_str(), old.more.len()), ("", "login page 500s on submit (src/login.rs)", 0));
        let found = vec!["low | Search drops a letter | where: board".to_string(), "high | Login breaks | where: src/login.rs | fix: x".to_string(), "free form".to_string()];
        assert_eq!(how_bad(&found), ": 1 high, 1 low, 1 not rated");
        assert_eq!(found_list(&found), "- Login breaks (high)\n  where: src/login.rs · guess: x\n- Search drops a letter (low)\n  where: board\n- free form");
    }

    #[test]
    fn with_a_checks_page_each_problem_is_told_under_its_checks_name_or_new() {
        let dir = std::env::temp_dir().join(format!("cue-report-checks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checks.md"), "- send-long: a long message is read\n- lead-chat: no message twice\n").unwrap();
        let cwd = dir.to_string_lossy().to_string();
        let found = vec![
            "low | Search drops a letter | where: board | check: search".to_string(),
            "high | Long messages are never read | where: send log | fix: x | check: send-long".to_string(),
            "medium | A reply shows twice | check: lead-chat".to_string(),
            "low | Long ones are slow | check: send-long".to_string(),
        ];
        let run = Run { id: "r7".into(), goal: "Sweep".into(), report: true, cwd: cwd.clone(), checks: "checks.md".into(), ..Default::default() };
        let text = report_message(&run, &found, &[], None, None, "");
        let page = dir.join("checks.md").display().to_string();
        let want = format!("Each problem is under the check it breaks, from the checks page {page}; those under \"new\" match no check on it, and may be checks to add.\n\n**send-long**\n- Long messages are never read (high)\n  where: send log · guess: x\n- Long ones are slow (low)\n\n**lead-chat**\n- A reply shows twice (medium)\n\n**new**\n- Search drops a letter (low)\n  where: board");
        assert!(text.ends_with(&want), "{text}");
        // It's told to name each item's checks, one item per cause (#1404).
        assert!(text.contains("Add `| check: <the problem's check>` too") && text.contains("`check: a, b`"), "{text}");
        // A check an open item holds says so: Cue noted it there, nothing to file (#1404).
        let held = vec![("send-long".to_string(), again_words("12", "Find why long sends are lost"))];
        let text = report_message(&run, &found, &held, None, None, "");
        assert!(text.contains("**send-long** · failed again: already #12 (Find why long sends are lost), and Cue noted it there; file nothing for it\n- Long messages are never read (high)") && text.contains("\n\n**lead-chat**\n- A reply"), "{text}");
        // Its lead is told the page and its names, and to name a check on each line.
        let first = first_message(&run);
        assert!(first.contains("| check: <its check's name on the checks page, or new>") && first.contains("one of: send-long, lead-chat."), "{first}");
        // A page that's gone: every problem is new, and the lead is told why.
        let gone = Run { checks: "gone.md".into(), ..run.clone() };
        let text = report_message(&gone, &found[..1], &[], None, None, "");
        assert!(text.contains("but Cue couldn't read it") && text.ends_with("**new**\n- Search drops a letter (low)\n  where: board"), "{text}");
        // No page: as before.
        let none = Run { checks: String::new(), ..run };
        assert!(report_message(&none, &found[..1], &[], None, None, "").ends_with("\n\n- Search drops a letter (low)\n  where: board · check: search"));
        assert!(!first_message(&none).contains("check:"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_cut_off_turns_words_are_read_from_its_transcript_from_where_it_began() {
        let dir = std::env::temp_dir().join(format!("cue-said-since-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("t.jsonl");
        let before = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"FOUND: an older turn's\"}]}}\n";
        let turn = concat!(
            "{\"type\":\"user\",\"message\":{\"content\":\"FOUND: in the prompt\"}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"Looking.\\nFOUND: one\"},{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"Bash\",\"input\":{}}]}}\n",
            "{\"type\":\"assistant\",\"isSidechain\":true,\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"FOUND: a teammate's\"}]}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"FOUND: two\"}]}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"FOUND: half-writ",
        );
        std::fs::write(&log, format!("{before}{turn}")).unwrap();
        let path = log.to_string_lossy().to_string();
        assert_eq!(found_lines(&said_since(&path, before.len() as u64)), ["one", "two"]);
        assert_eq!(said_since(&dir.join("none").to_string_lossy(), 0), "");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_codex_leads_words_are_read_from_its_rollout_too() {
        let dir = std::env::temp_dir().join(format!("cue-said-since-codex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("rollout.jsonl");
        let before = "{\"timestamp\":\"2026-12-16T10:00:00Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"c1\"}}\n";
        let turn = concat!(
            "{\"timestamp\":\"2026-12-16T10:00:01Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"user_message\",\"message\":\"FOUND: in the prompt\"}}\n",
            "{\"timestamp\":\"2026-12-16T10:00:02Z\",\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"Looking.\\nFOUND: one\"}]}}\n",
            "{\"timestamp\":\"2026-12-16T10:00:03Z\",\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"FOUND: two\"}]}}\n",
        );
        std::fs::write(&log, format!("{before}{turn}")).unwrap();
        assert_eq!(found_lines(&said_since(&log.to_string_lossy(), before.len() as u64)), ["one", "two"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_stopped_runs_message_names_the_run_and_its_limit_with_or_without_found_lines() {
        let run = Run { id: "r42".into(), goal: "Sweep\nmore".into(), stop: "spend".into(), why: "It used its $2 before the check passed.".into(), ..Default::default() };
        let with = stopped_message(&run, &["a".into(), "b".into()], &[]);
        assert_eq!(with, "[From loop Sweep, run r42] It stopped early at its spend limit (It used its $2 before the check passed). These are the problems it found by then, not a full pass. Add, update or drop items as you see fit; it doesn't fix them. On each ITEM line you file for one of them, add `| loop: r42`, so its item links back to this loop. Each such item starts as \"find the cause\": title it \"Find why <the problem>\", and its holder makes the fault happen on purpose and shows why before anything is fixed (Cue words it so if you don't); a problem's guess is the tester's guess, not the fix to brief. When you tell the user, use each problem's short line and how bad it is; the details under it are for the items.\n\n- a\n- b");
        let none = stopped_message(&Run { stop: "time".into(), why: "Ran 60 minutes, its time limit.".into(), ..run }, &[], &[]);
        assert_eq!(none, "[From loop Sweep, run r42] It stopped early at its time limit (Ran 60 minutes, its time limit). It hadn't written a FOUND line by then, so nothing it was asked to test is known to pass or fail.");
    }
}
