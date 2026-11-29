//! A loop that finds and reports instead of fixing (More `report`): its lead does the testing the goal asks for and
//! writes a `FOUND:` line per problem, changing nothing. At the round's end (loop_round.rs `loop_check`, after the
//! gates) there's no reviewer, no next round and no commit: what it found, and what its check command says failed, go
//! to the Desk lead of the loop's project, who decides what becomes an item.

use crate::hub::*;
use crate::db::{self, Run};
use super::runner::{first_line, plural, short, ASK_RULE};

/// The most lines of a failing check's output the Desk lead gets.
const TAIL_LINES: usize = 40;

impl Hub {
    /// The round of a run that only reports is over (`checked`, or `judged`: no check command ran): nothing failed, it
    /// ends there; else what failed goes to the Desk lead and it ends. No Desk to tell (or several) stops it.
    /// `changed`: what a gate said of the files changed in its folder meanwhile (#994), told beside what it found.
    pub(super) fn loop_report(&self, run: Run, checked: &crate::loop_check::Checked, judged: bool, changed: Option<&str>) {
        let found: Vec<String> = run.rounds.iter().flat_map(|r| r.found.iter().cloned()).collect();
        let failed = !judged && !checked.pass();
        if found.is_empty() && !failed {
            let why = changed.map_or("Nothing failed.".to_string(), |c| format!("Nothing failed. {c}"));
            return self.loop_reported(run, &why);
        }
        let desk = match self.loop_desk(&run) {
            Ok(d) => d,
            Err(why) => return self.loop_stop_as(run, "error", &why),
        };
        let head = crate::changes::loops::branch_and_head(&run.cwd).1;
        let mut text = report_message(&run, &found, failed.then_some(checked), short(&head));
        if let Some(c) = changed {
            text.push_str(&format!("\n\nWhile it ran: {c} It was told to change nothing, so this may be another session's work in {}.", run.cwd));
        }
        // A FOUND line often is the check's failure in words: the check counts only when its lead found nothing.
        let n = if found.is_empty() { checked.failing.len().max(1) } else { found.len() };
        let Some(h) = self.shared() else { return self.loop_stop_as(run, "error", "Couldn't tell the Desk lead: Cue isn't running a window.") };
        match crate::desk::hub::lead::desk_send_cue(&h, &desk, &text, crate::sessions::Kind::Question) {
            Ok(_) => self.loop_reported(run, &format!("Told the Desk lead: {n} problem{}.", plural(n as u32))),
            Err(e) => self.loop_stop_as(run, "error", &format!("Couldn't tell the Desk lead: {}", first_line(&e))),
        }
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

/// Round 1 of a run that only reports: the goal, and that it tests, changes nothing and writes a FOUND line per problem.
pub(super) fn first_message(run: &Run) -> String {
    let check = if run.check_cmd.is_empty() {
        String::new()
    } else {
        format!(" When you end your turn, Cue also runs `{}` in {} itself, and reports what it says failed beside your lines.", run.check_cmd, run.cwd)
    };
    let mut text = format!(
        "{}\n\nThis is a loop Cue runs, in {}, to find problems and report them, not to fix them. Do the testing the goal asks for. Don't fix anything and don't change files: no edits, no new files, no commits. For each problem you find, write a line of its own:\nFOUND: what failed, where, and how to see it\nThen end your turn.{check} Cue sends what was found to the Desk lead, who decides what to do about it.",
        run.goal, run.cwd
    );
    text.push_str(&full_run_words(&run.cwd));
    text.push_str("\n\n");
    text.push_str(ASK_RULE);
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
/// bold that closes the text's own stays), empty ones left out.
pub(super) fn found_lines(said: &str) -> Vec<String> {
    said.lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '>', ' ']).trim())
        .filter_map(|l| l.get(..6).filter(|p| p.eq_ignore_ascii_case("found:")).map(|_| l[6..].trim_start_matches('*').trim().to_string()))
        .filter(|f| !f.is_empty())
        .collect()
}

/// What the Desk lead is told: which loop, what it found, and (its check failed) the failing tests, the end of the
/// output and the HEAD it ran on.
pub(super) fn report_message(run: &Run, found: &[String], failed: Option<&crate::loop_check::Checked>, head: &str) -> String {
    let name = if run.goal.is_empty() { "a loop" } else { first_line(&run.goal) };
    let name = db::loops().into_iter().find(|l| l.id == run.loop_id).map(|l| l.more.name).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| name.chars().take(60).collect());
    let mut text = format!("[From loop {name}] It found these problems. Add, update or drop items as you see fit; it doesn't fix them. On each ITEM line you file for one of them, add `| loop: {}`, so its item links back to this loop.", run.id);
    if !found.is_empty() {
        text.push_str("\n\n");
        text.push_str(&found.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"));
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
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_lines_are_read_from_a_turns_words() {
        let said = "Ran the suite.\nFOUND: login page 500s on submit (src/login.rs, POST /login)\n- **FOUND:** the export button does nothing\nFOUND: x **bold**\nfound:\nNo more.";
        assert_eq!(found_lines(said), ["login page 500s on submit (src/login.rs, POST /login)", "the export button does nothing", "x **bold**"]);
    }
}
