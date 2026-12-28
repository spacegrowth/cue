//! All the tests run once, after landing (docs/faster-checks-plan.md): on Cue's own project, when its main line has
//! moved since the last full run, one run of every test is started at its head (full_run_kit.rs `FullRunner`), on this
//! machine or the one picked for it (`project.lands.<project>.full_run_on`), one at a time. Its end is one line for
//! the Desk's lead; a failure traced to an item's commit opens that item again with its holder and, on a Desk that installs right away
//! (#1731), takes that change back off main and puts the app back on what passed (take_back.rs), else holds the install for four hours at most; a failure no item caused holds
//! nothing (install_pick.rs). What's kept between
//! launches is in Cue's own folder (full_run_kit.rs `FullRunState`).

use crate::desk::feed::ChangeKind;
use crate::desk::hub::landing::finish::Claim;
use crate::desk::hub::landing::full_run_kit::{self as kit, Culprit, FullRunAsk, FullRunEnd, FullRunResult, FullRunState, FullRunner, Running, Traced};
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::install_pick::{pick, Pick};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use std::sync::Arc;

/// The last commit of `repo`'s main line (its main checkout's folder) that passed a full run, if one has.
pub(crate) fn last_passed(repo: &str) -> Option<String> {
    kit::load_known(repo).map(|s| s.passed).filter(|p| !p.is_empty())
}

/// Which commit an install of `repo` (Desk `desk`'s) builds now, its main line at `tip` (install_pick.rs). It reads a
/// file and asks git: never with the hub's store held. A World with no runner makes no full run, so its installs take
/// the tip. Install: Right away (#1731) takes the tip too, unless a failed run's change couldn't be taken back off main
/// (take_back.rs): then it holds as After the full test run passes does.
pub(crate) fn install_pick(desk: &str, repo: &str, tip: &str, now: u64) -> Pick {
    let Some(runner) = full_runner() else { return Pick::Tip };
    let state = kit::load_known(repo);
    if crate::desk::lands::installs_right_away(desk) && !state.as_ref().is_some_and(|s| s.held_since > 0) {
        return Pick::Tip;
    }
    let going = state.is_none() && runner.going(repo);
    pick(state.as_ref(), going, tip, |passed| crate::install::self_install::is_ancestor(repo, passed, tip), now)
}

/// Whether a failed full run traced to an item holds `repo`'s installs on the last commit that passed now (install_pick.rs:
/// four hours at most from that failure). A World with no runner makes no full run: nothing holds.
pub(crate) fn held(repo: &str, now: u64) -> bool {
    if repo.is_empty() || full_runner().is_none() {
        return false;
    }
    kit::load_known(repo).is_some_and(|s| s.held_since > 0 && now.saturating_sub(s.held_since) < crate::desk::hub::landing::install_pick::HELD_FOR_MS)
}

/// What makes the runs: the app's own; a test's World its own, and none at all unless it gave one.
pub(crate) fn full_runner() -> Option<Arc<dyn FullRunner>> {
    #[cfg(test)]
    return kit::fake();
    #[cfg(not(test))]
    Some(crate::desk::hub::landing::full_run_script::runner())
}

/// What a run's end comes to, told once its state is kept.
struct Told {
    kind: ChangeKind,
    words: String,
    /// The items opened again, with what each holder reads: (id, what, more).
    reopen: Vec<(String, String, String)>,
    /// Items already open: what each holder is told, and where (to, words).
    note: Vec<(String, String)>,
    /// The same failure the lead was told of last: not told again (#820).
    quiet: bool,
    /// Told, but it asks nothing of the lead (#1866): no item reopened, main still open. Activity and its next Desk
    /// block carry it; it never wakes the lead.
    calm: bool,
    /// Traced to an item: it always wakes the lead, never taken for a repeat.
    traced: bool,
}

impl Told {
    fn line(kind: ChangeKind, words: String) -> Told {
        Told { kind, words, reopen: Vec::new(), note: Vec::new(), quiet: false, calm: false, traced: false }
    }

    /// The feed row's key: its words, keyed quiet when it's `calm`, traced when it's `traced`.
    fn key(&self) -> String {
        use crate::desk::feed::{QUIET, TRACED};
        let head = if self.calm { QUIET } else if self.traced { TRACED } else { "" };
        format!("{head}{}", self.words)
    }
}

/// How many of a failed run's last lines its row for the lead carries (#820): the rest is in its log.
const ROW_TAIL_LINES: usize = 6;

/// What a failed run's row for the lead ends with: its output's last few lines, each cut short, and where its log is
/// (on the machine it ran on). The holder of an item it's traced to reads the longer tail (`tail_words`).
fn row_tail(res: &FullRunResult, r: &Running) -> String {
    let mut out = String::new();
    if let Some(t) = res.tail.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        let lines: Vec<&str> = t.lines().collect();
        let last: Vec<String> = lines[lines.len().saturating_sub(ROW_TAIL_LINES)..].iter().map(|l| cut(l, 200)).collect();
        out.push_str(&format!("\nThe end of its output:\n{}", last.join("\n")));
    }
    let log = res.failed_log();
    if !log.is_empty() {
        let on = if r.on.is_empty() { String::new() } else { format!(" on {}", crate::machines::display_name(&r.on)) };
        out.push_str(&format!("\nThe whole log: {log}{on}"));
    }
    out
}

/// `line` cut to `n` characters at most, with "…" when cut.
fn cut(line: &str, n: usize) -> String {
    let mut c = line.chars();
    let mut s: String = c.by_ref().take(n).collect();
    if c.next().is_some() {
        s.push('…');
    }
    s
}

/// How many failed tests a failed run's row names one by one with their item (#1400); the rest are counted.
const ROW_TESTS: usize = 15;

/// "\nFailed tests, each with the item it was traced to:\n- <test>: #<id> (<title>)" for run `res`, its commits
/// `found`; a test traced to no item says "not traced" and why (#1400), so the lead needn't read the log to know whose
/// each is. Empty when it didn't say what failed.
fn traced_words(res: &FullRunResult, found: &[Found]) -> String {
    if res.failed.is_empty() {
        return String::new();
    }
    let whose = |name: &str| {
        // Each test is blamed on one commit (#1381); a result from an older script blames all on its one culprit.
        let hit = found.iter().find(|(c, ..)| c.failed.iter().any(|f| f == name)).or_else(|| found.iter().find(|(c, ..)| c.failed.is_empty()));
        let flaky = if res.flaky.iter().any(|f| f == name) { " (it passed when run once more)" } else { "" };
        match hit {
            Some((_, Some(it), _)) => format!("#{} ({}){flaky}", it.id, it.title),
            Some((c, None, true)) => format!("not traced: the search ended on commit {}, which changed only documents{flaky}", short(&c.commit)),
            Some((c, None, false)) => format!("not traced: commit {} broke it, which is no item's{flaky}", short(&c.commit)),
            None => format!("not traced{flaky}"),
        }
    };
    let mut lines: Vec<String> = res.failed.iter().take(ROW_TESTS).map(|t| format!("- {}: {}", cut(t, 160), whose(t))).collect();
    if res.failed.len() > ROW_TESTS {
        lines.push(format!("- and {} more (in its log)", res.failed.len() - ROW_TESTS));
    }
    format!("\nFailed tests, each with the item it was traced to:\n{}", lines.join("\n"))
}

/// What makes two failed runs the same failure for the lead: what failed, and the commits blamed.
fn failure_key(res: &FullRunResult) -> String {
    let mut failed = res.failed.clone();
    failed.sort();
    let blamed: Vec<String> = res.traced().into_iter().map(|t| t.commit).collect();
    format!("{}\n{}", blamed.join(" "), failed.join("\n"))
}

/// Run `r` failed with no item to blame (no commit found, or one that is no item's landed commit): nothing holds the
/// install, its commit is built as one that passed, and that its tests failed is kept apart. One whose build failed
/// is no commit to install (#1254: 7ed3b52 didn't build, a run on it blamed no item, and the install built it): the
/// install stays on what it had till a later commit builds and passes, or main stands two hours with none.
/// `found`: the commits it was traced to, none an item's; the last changing only documents means it can't have broken
/// anything.
fn failed_on_nobody(s: &mut FullRunState, r: &Running, res: &FullRunResult, found: &[Found]) -> Told {
    let docs_only = found.last().is_some_and(|(_, _, docs)| *docs);
    let unbuilt = unbuilt(res);
    if !unbuilt {
        (s.good, s.failing, s.unrun_since) = (r.at.clone(), r.at.clone(), 0);
        (s.held_since, s.held_item) = (0, String::new());
    }
    let why = match res.culprit.as_ref().filter(|c| !c.commit.is_empty()) {
        Some(c) if docs_only => format!("the search ended on commit {} ({}), which changed only documents, so what failed fails only sometimes", short(&c.commit), c.subject),
        Some(c) => format!("commit {} ({}) broke it, which is no item's landed commit on this Desk", short(&c.commit), c.subject),
        None => res.culprit_note.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("the commit that broke it wasn't found").to_string(),
    };
    let after = if unbuilt { format!("No item was reopened; main at {} doesn't build, so the app isn't updated to it.", short(&r.at)) } else { "No item was reopened and the app still updates.".to_string() };
    let shut = if crate::desk::hub::landing::main_closed::shuts(res, &|_| docs_only) { crate::desk::hub::landing::main_closed::closed_words(None) } else { String::new() };
    let words = format!("Full run failed on main, on tests no item in this batch caused: {}. Why: {why}. {after}{shut}{}{}{}", kit::failed_words(&res.failed), instead_words(r), traced_words(res, found), row_tail(res, r));
    // Main still open and still building: nothing for the lead to settle (#1866).
    let calm = shut.is_empty() && !unbuilt;
    Told { calm, ..Told::line(ChangeKind::FullRunFailed, words) }
}

/// Whether run result `res` failed at its build: its commit doesn't build (scripts/full-run.sh names the step "build").
fn unbuilt(res: &FullRunResult) -> bool {
    !res.passed && res.failed.iter().any(|f| f == "build")
}

/// Whether item `it` has landed with commit `commit` and isn't at work again: checked or to check, or finishing with
/// that very commit, or a merge of this landing before its last (waiting for its install). At work, or landing
/// something newer, it isn't.
fn landed_with(it: &DeskItem, commit: &str) -> bool {
    matches!(it.state.as_str(), "to_check" | "done") || (it.state == "finishing" && it.finish.as_ref().is_some_and(|f| f.commit == commit || f.merges.iter().any(|(_, m)| m == commit)))
}

/// One commit run `r` failed on (`Traced`: what it broke), the item it is if any, and whether it changed only
/// documents.
type Found = (Traced, Option<DeskItem>, bool);

/// Run `r` failed and at least one of the commits it was traced to (`found`, oldest first) is an item's own: the
/// install is held on the last commit that passed (four hours at most from the first such failure), and each such
/// item is opened again for what its commit broke (#1381: each failing test is blamed on the first commit where it
/// fails, so a newer item is named, not only an older one), once per commit and only when it has landed; one at work
/// again has its holder told instead. The newest such item is the one the hold names. With Install: Right away (#1731)
/// their commits were taken back off main (`back`, take_back.rs): all of them, and nothing holds the install or shuts
/// main; the app goes back to the last commit that passed.
fn failed_on_items(s: &mut FullRunState, r: &Running, res: &FullRunResult, found: &[Found], now: u64, back: &crate::desk::hub::landing::take_back::Back) -> Told {
    if back.all() {
        (s.held_since, s.taken_back) = (0, r.at.clone());
    } else if s.held_since == 0 {
        s.held_since = now;
    }
    if back.tried && !s.good().is_empty() {
        if let Some(from) = found.iter().find(|(_, it, _)| it.is_some()).map(|(c, ..)| c.commit.clone()) {
            (s.back_to, s.back_from) = (s.good().to_string(), from);
            s.back_after = back.done.last().map(|(.., b)| b.clone()).unwrap_or_default();
        }
    }
    let mut told = Told { traced: true, ..Told::line(ChangeKind::FullRunFailed, String::new()) };
    let (one, mut said, mut newest) = (found.len() == 1, Vec::new(), String::new());
    for (c, it, docs) in found {
        let broke = if c.failed.is_empty() { &res.failed } else { &c.failed };
        let failed = kit::failed_words(broke);
        let what = if one { "it".to_string() } else { failed.clone() };
        let Some(it) = it.as_ref() else {
            let why = if *docs { "which changed only documents, so that fails only sometimes" } else { "which is no item's landed commit on this Desk" };
            said.push(format!("Commit {} ({}) broke {what}, {why}", short(&c.commit), c.subject));
            continue;
        };
        let id = &it.id;
        newest = id.clone();
        let twice = s.blamed.contains(&c.commit);
        if !twice {
            s.blamed.push(c.commit.clone());
            let extra = s.blamed.len().saturating_sub(50);
            s.blamed.drain(..extra);
        }
        let did = if twice {
            format!("#{id} was already sent back for that commit: not reopened again")
        } else if told.reopen.iter().any(|(i, ..)| i == id) {
            format!("#{id} is open again for that too")
        } else if landed_with(it, &c.commit) {
            // Several commits of it (its helpers' merges, #2037): opened once, for all they broke.
            let failed = kit::failed_words(&broke_by(id, res, found, &s.blamed, &c.commit));
            told.reopen.push((id.clone(), format!("the full run of main failed after it landed ({failed})"), format!("{}{}", tail_words(res), back.words_for(id))));
            format!("#{id} is open again with its holder; the other items stay landed")
        } else {
            let words = format!("Desk item #{id} ({}): the full run of main failed on its commit {} ({failed}). It is open with you already: fix that within #{id} too.{}{}", it.title, short(&c.commit), tail_words(res), back.words_for(id));
            told.note.extend(it.holder.as_ref().map(|h| (h.to().to_string(), words)));
            format!("#{id} is at work already, so it wasn't reopened; its holder was told")
        };
        said.push(format!("Commit {} ({}) broke {what}: {did}", short(&c.commit), c.subject));
    }
    s.held_item = newest.clone();
    let shut = if !back.all() && crate::desk::hub::landing::main_closed::shuts(res, &|_| false) { crate::desk::hub::landing::main_closed::closed_words(Some(newest.as_str())) } else { String::new() };
    let app = if back.all() { "" } else { " The app stays on the last version that passed, for 4 hours at most." };
    told.words = format!("Full run failed on main: {}. {}.{app}{}{}{shut}{}", kit::failed_words(&res.failed), said.join("; "), back.lead_words(), instead_words(r), traced_words(res, found));
    told
}

/// What item `id`'s commits among `found` broke in run `res`: `first`, and those not `blamed` before it.
fn broke_by(id: &str, res: &FullRunResult, found: &[Found], blamed: &[String], first: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (c, ..) in found.iter().filter(|(c, it, _)| it.as_ref().is_some_and(|i| i.id == id) && (c.commit == first || !blamed.contains(&c.commit))) {
        for f in if c.failed.is_empty() { &res.failed } else { &c.failed } {
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
    }
    out
}

/// Install: Right away (#1731): the item commits a failed run was traced to (`found`) taken back off `repo`'s main
/// (take_back.rs), each once: one blamed before isn't taken back again. A test that failed on a commit that's no
/// item's isn't mended by it, so main closes all the same.
fn take_back_found(repo: &str, on: &str, s: &FullRunState, found: &[Found]) -> crate::desk::hub::landing::take_back::Back {
    let items: Vec<(String, String, String)> = found.iter().filter(|(c, ..)| !s.blamed.contains(&c.commit)).filter_map(|(c, it, _)| it.as_ref().map(|it| (it.id.clone(), c.commit.clone(), c.subject.clone()))).collect();
    if items.is_empty() {
        return Default::default();
    }
    let mut back = crate::desk::hub::landing::take_back::take_back_all(repo, on, &items);
    if back.failed.is_empty() {
        if let Some((c, ..)) = found.iter().find(|(_, it, docs)| it.is_none() && !docs) {
            back.failed = format!("commit {} broke part of it, which is no item's", short(&c.commit));
        }
    }
    back
}

/// Run `r` couldn't be made on this machine (`why`): not asked for again at its commit (its `started` stays) till
/// main moves, or, when the disk was full, till it has room (#1858); the lead told once. Made again for room and still
/// not made, it waits for main: never a try a minute.
fn not_made_here(s: &mut FullRunState, r: &Running, why: &str) -> Told {
    let again = s.not_made == r.at;
    let space = kit::no_space(why) && !again;
    (s.not_made, s.not_made_space) = (r.at.clone(), space);
    let when = if space { "once main moves or the disk has room again" } else { "once main moves" };
    let mut told = Told::line(ChangeKind::FullRunFailed, format!("Full run couldn't be made on main at {}: {}. Nothing was reopened; it's tried again {when}.", short(&r.at), why.trim()));
    // Nothing reopened, nothing for the lead to do: it's made again by itself (#1866).
    (told.quiet, told.calm) = (again, true);
    told
}

/// Whether a run that couldn't be made at `head` for want of disk space is due again: there's room now (#1858).
fn room_again(s: &FullRunState, head: &str, runner: &dyn FullRunner) -> bool {
    head == s.not_made && head == s.started && s.not_made_space && runner.free_bytes().is_some_and(|b| b >= kit::ROOM_TO_RUN)
}

/// What Activity says of failed run `r` that this Mac slept through.
fn slept_words(r: &Running, slept_now: Option<u64>) -> String {
    let ms = crate::desk::hub::landing::full_run_sleep::slept_between(r.slept, slept_now).unwrap_or(0);
    let mins = ms.div_ceil(60_000);
    let long = if mins == 1 { "a minute".to_string() } else { format!("{mins} minutes") };
    format!("Full run on main at {} doesn't count: this Mac slept for {long} during it, so what failed may only have timed out. No item was reopened and main wasn't closed for it; it runs again now that the Mac is awake.", short(&r.at))
}

/// " <tests> failed once and passed when run again: they fail only sometimes." for a run that passed on the rerun.
fn flaky_words(res: &FullRunResult) -> String {
    if res.flaky.is_empty() { String::new() } else { format!(" {} failed once and passed when run again: they fail only sometimes.", kit::failed_words(&res.flaky)) }
}

/// " It ran on this machine instead: <why>." when it did.
fn instead_words(r: &Running) -> String {
    if r.instead.is_empty() { String::new() } else { format!(" It ran on this machine instead: {}.", r.instead) }
}

/// "\nThe end of its output:\n<tail>" when there's one.
fn tail_words(res: &FullRunResult) -> String {
    res.tail.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|t| format!("\nThe end of its output:\n{t}")).unwrap_or_default()
}

/// The items landed on `repo`'s main line by run `r`'s commits (after the last that passed; with none, its head's).
fn batch(repo: &str, r: &Running) -> Vec<String> {
    let range = format!("{}..{}", r.since, r.at);
    let said = if r.since.is_empty() { git("", repo, &[], &["log", "-1", "--format=%s", &r.at]) } else { git("", repo, &[], &["log", "--first-parent", "--reverse", "--format=%s", &range]) };
    kit::ids_in(said.unwrap_or_default().lines())
}

impl Hub {
    /// The look at Cue's own projects, after a landing and on the finishing tick: a run that ended is acted on, one
    /// due is started. One look at a time.
    pub(crate) fn full_run_tick(&self) {
        self.full_run_look(false);
    }

    /// The same look at once, whenever the last one was: a landing just moved the main line.
    pub(crate) fn full_run_now(&self) {
        self.full_run_look(true);
    }

    /// The look: `at_once` after a landing; else a project with no run going is looked at once a minute at most
    /// (each look reads files and asks git).
    fn full_run_look(&self, at_once: bool) {
        let Some(runner) = full_runner() else { return };
        let Some(_claim) = Claim::take(self, "full run") else { return };
        let desks: Vec<(String, String)> = self.read(|st| {
            let mut names: Vec<&String> = st.desk.spaces.keys().chain(st.desk.lead.keys()).collect();
            names.sort();
            names.dedup();
            names.into_iter().map(|d| (d.clone(), crate::desk::hub::core::view::desk_folder(st, d))).filter(|(_, f)| !f.is_empty()).collect()
        });
        let (mut seen, now): (Vec<String>, u64) = (Vec::new(), now_ms());
        for (desk, folder) in desks {
            if !at_once && kit::looked_lately(&folder, now) {
                continue;
            }
            let repo = Some(&folder).filter(|f| crate::hub::builds_this_cue(f)).and_then(|f| crate::desk::hub::landing::main_line::main_checkout(f)).map(|(repo, _)| repo);
            let running = match repo.filter(|r| !seen.contains(r) && crate::hub::builds_this_cue(r)) {
                Some(repo) => {
                    seen.push(repo.clone());
                    self.full_run_step(&desk, &repo, &*runner)
                }
                None => false,
            };
            kit::looked(&folder, now, running);
        }
    }

    /// One look at `repo` (Desk `desk`'s main checkout): its run's end taken, a run lost to a quit or to a machine
    /// that stopped answering set to be made again, the next one started; what changed kept before anything is told.
    /// Whether a run is going after it.
    fn full_run_step(&self, desk: &str, repo: &str, runner: &dyn FullRunner) -> bool {
        let was = kit::load(repo);
        let (mut s, now, mut told) = (was.clone(), now_ms(), None);
        if let Some(r) = s.running.clone() {
            match runner.take(repo) {
                Some(end) => {
                    s.running = None;
                    told = self.full_run_ended(desk, repo, &mut s, &r, end, runner.slept_ms(), now);
                }
                // Cue quit under it, and main has moved on since (#1648): a run of main's head takes its place, not
                // one queued behind it. The run left going, its caller gone and a later commit waiting, stops at its
                // next step (scripts/full-run.sh); the new one covers its commits too, from the last that passed.
                None if !runner.going(repo) && moved_past(repo, &crate::desk::hub::answer::desk_onto(desk), &r.at) => (s.running, s.started) = (None, String::new()),
                // Cue quit under it: asked for again, the same commits.
                None if !runner.going(repo) => self.full_run_same(desk, repo, &mut s, runner, &r, now),
                None if !r.on.is_empty() && crate::slept::awake_ms("", r.began, now) > crate::desk::lands::limits::FULL_LIMIT.ms(desk) => {
                    runner.stop(repo);
                    (s.running, s.started) = (None, String::new());
                    s.instead = format!("{} gave no answer", crate::machines::display_name(&r.on));
                }
                None => {}
            }
        }
        if s.running.is_none() {
            self.full_run_next(desk, repo, &mut s, runner, now);
        }
        // The app put back on the last commit that passed while it runs a change the run failed on (#1731).
        self.app_put_back(desk, repo, &mut s, now);
        if s != was {
            kit::save(repo, &s);
        } else if !kit::result_file().exists() {
            kit::write_result_file(repo, &s);
        }
        self.full_run_shown(desk, repo, &s, runner);
        let running = s.running.is_some();
        let Some(t) = told else { return running };
        for (id, what, more) in &t.reopen {
            self.desk_open_again(id, what, "Fix it", more);
        }
        if !t.note.is_empty() {
            let sends = t.note.iter().cloned().map(|n| crate::desk::hub::core::desk::kinded(n, crate::sessions::Kind::FollowUp)).collect();
            self.desk_done(crate::desk::hub::core::desk::Effects { sends, ..Default::default() });
        }
        if !t.quiet {
            self.desk_feed_line(desk, t.kind, &t.words, &t.key());
        }
        running
    }

    /// The full run of `repo` going, kept for the items it carries (now_line.rs, each says it's being tested): the
    /// window drawn again when it changed. The run's items are asked of git once per run.
    fn full_run_shown(&self, desk: &str, repo: &str, s: &FullRunState, runner: &dyn FullRunner) {
        let line = s.running.as_ref().map(|r| {
            static ITEMS: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());
            let key = format!("{repo}\n{}..{}", r.since, r.at);
            let known = crate::locking::lock(&ITEMS, "full run items").iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
            let items = match known {
                Some(v) => v,
                None => {
                    let v = batch(repo, r);
                    let mut all = crate::locking::lock(&ITEMS, "full run items");
                    all.retain(|(k, _)| !k.starts_with(&format!("{repo}\n")));
                    all.push((key, v.clone()));
                    v
                }
            };
            let on = if r.on.is_empty() { String::new() } else { crate::machines::display_name(&r.on) };
            let step = if on.is_empty() { runner.step(repo) } else { String::new() };
            (step, on, items)
        });
        let line = line.and_then(|(step, on, items)| crate::desk::hub::landing::now_line::full_line(s, &step, &on, items));
        if crate::desk::hub::landing::now_line::set_full(desk, line) {
            self.redraw();
        }
    }

    /// Run `r` of `repo` (Desk `desk`) ended with `end`: what's kept of it in `s`, and what to tell (nothing when its
    /// machine couldn't make it: it's made here next). `slept_now`: how long this Mac has slept since it started.
    #[allow(clippy::too_many_arguments)]
    fn full_run_ended(&self, desk: &str, repo: &str, s: &mut FullRunState, r: &Running, end: FullRunEnd, slept_now: Option<u64>, now: u64) -> Option<Told> {
        let mut res = match end {
            FullRunEnd::Result(res) => res,
            FullRunEnd::NotMade(why) if !r.on.is_empty() => {
                s.started = String::new();
                s.instead = format!("{} couldn't run it ({})", crate::machines::display_name(&r.on), why.trim());
                return None;
            }
            FullRunEnd::NotMade(why) => return Some(not_made_here(s, r, &why)),
        };
        // All it failed on passed when run once more (#1889: 4b1f4e3766's run, three such Rust tests, was kept and
        // told as a failure): it passed, and its line names them.
        res.passed |= res.only_flaky();
        // It failed here and this Mac slept through it (#1652): its timeouts may be the sleep's, so it counts as not
        // run. Nothing is kept of it, no item is blamed, main isn't closed for it: it's made again at main's head.
        if !res.passed && r.on.is_empty() && crate::desk::hub::landing::full_run_sleep::slept_through(r.slept, slept_now) {
            (s.started, s.again) = (String::new(), true);
            return Some(Told::line(ChangeKind::FullRunSlept, slept_words(r, slept_now)));
        }
        // A run finished on it. The install's two hours start again only when it gave the install a newer commit to
        // build (it passed, or failed on no item): a failure traced to an item leaves that clock alone, so failing
        // runs one after another can't keep both it and the four hours from ever being up.
        s.judged = r.at.clone();
        s.last = Some(res.clone());
        (s.not_made, s.not_made_space) = (String::new(), false);
        if res.passed {
            s.told_failure.clear();
            s.passed_when = if res.ended == 0 { now } else { res.ended };
            (s.passed, s.good, s.failing, s.unrun_since) = (r.at.clone(), r.at.clone(), String::new(), 0);
            (s.held_since, s.held_item) = (0, String::new());
            return Some(Told::line(ChangeKind::FullRunPassed, format!("Full run passed on main{}.{}{}", kit::ids_words(&batch(repo, r)), flaky_words(&res), instead_words(r))));
        }
        // Each commit it was traced to, and the item it is. A commit that changed only documents broke nothing (the
        // script says so too; one on another machine may be older).
        let found: Vec<Found> = res
            .traced()
            .into_iter()
            .map(|t| {
                let docs = only_documents(repo, &t.commit);
                let it = if docs { None } else { self.full_run_blamed(desk, &t.culprit()) };
                (t, it, docs)
            })
            .collect();
        let mut told = if found.iter().any(|(_, it, _)| it.is_some()) {
            let back = if crate::desk::lands::installs_right_away(desk) { take_back_found(repo, &crate::desk::hub::answer::desk_onto(desk), s, &found) } else { Default::default() };
            failed_on_items(s, r, &res, &found, now, &back)
        } else {
            failed_on_nobody(s, r, &res, &found)
        };
        // The same failure as the last the lead heard of (a run on the next commit failing the same way): said once.
        let key = failure_key(&res);
        told.quiet = s.told_failure == key;
        s.told_failure = key;
        Some(told)
    }

    /// The item of Desk `desk` that commit `c` is: the one its subject names, when that item's own landed commit is
    /// `c` (its finishing's commit, or one of those Cue made for it, a helper's merge too); else, its subject naming
    /// none, the one Cue made `c` for (#2037). Any other naming is no item's doing.
    fn full_run_blamed(&self, desk: &str, c: &Culprit) -> Option<DeskItem> {
        let is = |short: &str| !short.is_empty() && c.commit.starts_with(short);
        let made = |i: &DeskItem| i.commit_in.iter().any(|(_, sha)| is(sha)) || i.commit.split_whitespace().any(is) || i.finish.as_ref().is_some_and(|f| f.merges.iter().any(|(_, sha)| *sha == c.commit));
        let named = kit::ids_in([c.subject.as_str()]).into_iter().next();
        self.read(|st| {
            let mut on_desk = st.desk.items.iter().filter(|i| i.project == desk);
            match &named {
                Some(id) => on_desk.find(|i| i.id == *id && (made(i) || i.finish.as_ref().is_some_and(|f| f.commit == c.commit))),
                None => on_desk.find(|i| made(i)),
            }
            .cloned()
        })
    }

    /// Run `r`, cut short when Cue quit, asked for again with the same commits on the same machine: the script makes
    /// no second run of them, it waits for the one left going and answers with its result (scripts/full-run.sh).
    fn full_run_same(&self, desk: &str, repo: &str, s: &mut FullRunState, runner: &dyn FullRunner, r: &Running, now: u64) {
        let mut ask = FullRunAsk { repo: repo.to_string(), at: r.at.clone(), since: r.since.clone(), ..Default::default() };
        let placed = if r.on.is_empty() { Ok(()) } else { self.full_run_place(desk, &r.on).map(|(host, folder)| (ask.machine, ask.host, ask.folder) = (r.on.clone(), host, folder)) };
        match placed.and_then(|()| runner.start(&ask)) {
            // Here, the same run goes on (or this one waits for it, scripts/full-run.sh): its time counts from when
            // it began, so a stuck one stops holding the install (install_pick.rs RUN_LATE_MS) though Cue restarted.
            // On a machine, it's asked for anew there.
            Ok(()) => s.running = Some(Running { began: if r.on.is_empty() && r.began > 0 { r.began } else { now }, ..r.clone() }),
            // It's made anew, from main's head.
            Err(_) => (s.running, s.started) = (None, String::new()),
        }
    }

    /// The next run of `repo`, when its main line's head is one no run was started on: on the machine picked, else
    /// here once nothing of the Desk is being built or installed (or that has taken `QUIET_WAIT_MS`).
    fn full_run_next(&self, desk: &str, repo: &str, s: &mut FullRunState, runner: &dyn FullRunner, now: u64) {
        // On a Desk that sends finished work to a branch of its own (#1746), that branch: what its items install from.
        let Some(head) = crate::desk::hub::landing::in_place::line_head(repo, &crate::desk::hub::answer::desk_onto(desk)) else { return };
        // Only documents changed since the last run, and it passed (#1395): no build or test reads them, so that run
        // stands for this head too and none is made. After a failed run, or with code in the batch, a run is made.
        let stands = !s.passed.is_empty() && head != s.passed && s.judged == s.passed && (s.started.is_empty() || s.started == s.passed);
        if stands && crate::desk::hub::landing::documents::only_documents_between(repo, &s.passed, &head) {
            (s.passed, s.good, s.judged, s.started) = (head.clone(), head.clone(), head.clone(), head);
            (s.passed_when, s.unrun_since, s.wanted_since) = (now, 0, 0);
            return;
        }
        // Since when main's head is a commit no run has finished on: what the install's two hours count from.
        if head == s.good() || head == s.judged {
            s.unrun_since = 0;
        } else if s.unrun_since == 0 {
            s.unrun_since = now;
        }
        if room_again(s, &head, runner) {
            s.started = String::new();
        }
        if head == s.started || head == s.passed {
            s.wanted_since = 0;
            return;
        }
        // Since the last commit that passed, or that failed on tests no item caused: what fails after it is this batch's.
        // After a run this Mac slept through, made anew: the script would hand back that run's result unrun (#1652).
        let mut ask = FullRunAsk { repo: repo.to_string(), at: head.clone(), since: s.good().to_string(), again: s.again, ..Default::default() };
        let machine = if s.instead.is_empty() { crate::desk::hub::answer::desk_full_run_on(desk) } else { String::new() };
        if !machine.is_empty() {
            let there = self.full_run_place(desk, &machine).and_then(|(host, folder)| {
                let on = FullRunAsk { machine: machine.clone(), host, folder, ..ask.clone() };
                runner.start(&on).map_err(|e| format!("{} couldn't start it ({})", crate::machines::display_name(&machine), e.trim()))
            });
            match there {
                Ok(()) => {
                    (s.started, s.wanted_since, s.again) = (head.clone(), 0, false);
                    s.running = Some(Running { at: head, since: ask.since, on: machine, began: now, instead: String::new(), slept: None });
                    return;
                }
                Err(why) => s.instead = why,
            }
        }
        let busy = self.read(|st| st.desk.items.iter().any(|i| i.project == desk && i.finish.as_ref().is_some_and(|f| crate::desk::hub::landing::install::installing(&f.step))));
        if busy {
            if s.wanted_since == 0 {
                s.wanted_since = now;
            }
            if now.saturating_sub(s.wanted_since) < crate::desk::lands::limits::FULL_QUIET.ms(desk) {
                return;
            }
        }
        ask.machine = String::new();
        match runner.start(&ask) {
            Ok(()) => {
                (s.started, s.wanted_since, s.again) = (head.clone(), 0, false);
                s.running = Some(Running { at: head, since: ask.since, on: String::new(), began: now, instead: std::mem::take(&mut s.instead), slept: runner.slept_ms() });
            }
            Err(e) => eprintln!("cue: desk: the full run couldn't start: {e}"),
        }
    }

    /// Where Desk `desk`'s run goes on `machine`: how it's reached and the project's clone there, as Cue has them
    /// (nothing on the machine is looked at). Err: why it can't go there.
    fn full_run_place(&self, desk: &str, machine: &str) -> Result<(String, String), String> {
        let m = crate::machines::get(machine).ok_or(format!("Cue knows no machine named {machine}"))?;
        // What you picked for the Desk first (a file of Cue's, read with the store let go), then its space's.
        let picked = crate::desk::hub::answer::desk_machines(desk).folder(machine).map(str::to_string);
        let folder = picked.or_else(|| self.read(|st| st.desk.spaces.get(desk).and_then(|d| d.machine_folders.get(machine).cloned())));
        let folder = folder.filter(|f| !f.trim().is_empty()).ok_or(format!("the project has no folder on {}", crate::machines::display_name(machine)))?;
        Ok((m.host, folder))
    }
}

/// Whether `commit` of `repo` changed only documents (Markdown, a licence) or nothing, against its first
/// parent: what no test or build reads (scripts/full-run.sh `only_documents`). Unknown to git: no.
pub(crate) fn only_documents(repo: &str, commit: &str) -> bool {
    let Some(files) = crate::install::live_ui::changed_in(repo, commit) else { return false };
    files.iter().map(|f| f.trim()).filter(|f| !f.is_empty()).all(crate::desk::hub::landing::documents::is_document)
}

/// Whether `repo`'s main line has a head other than `at` (a run's commit) with code in what came after it: a run of
/// that head is due. Only documents since: that run still stands for it.
fn moved_past(repo: &str, line: &str, at: &str) -> bool {
    crate::desk::hub::landing::in_place::line_head(repo, line).is_some_and(|head| head != at && !crate::desk::hub::landing::documents::only_documents_between(repo, at, &head))
}

/// A commit's name, short.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}
