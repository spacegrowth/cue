//! What you do on a run's card (`loop_act`, runner.rs): use its proposed check, commit, more rounds, pause and
//! resume, answer its question, send fixes, discard.

use crate::hub::*;
use super::loop_spend::usd;
use crate::db::{self, Round, Run};
use super::runner::*;
use super::loop_round::{files_words, own_and_left, theirs};

impl Hub {
    /// What you did on a run's card or view: pause, resume, stop, commit (on a new branch `text`, when given), fixes
    /// (with `text`), aside, discard; and on a stop's card: more (one more round, 15 more minutes, or the spend
    /// raised to `text`), allow (the files it's about), leave (put those files back, as another round), takeover
    /// (paused for you to drive its lead; Resume carries on); let_next (its loop's next scheduled run goes though it
    /// waits on you). Each only from where it makes sense; what it did, said back.
    pub(crate) fn loop_act(&self, id: &str, act: &str, text: &str) -> Result<String, String> {
        // One act on a run at a time: a double click's second finds the first under way and does nothing.
        let Some(_acting) = super::loop_decisions::Claim::take(format!("act:{id}")) else { return Ok("Already on it".into()) };
        let run = db::run(id).ok_or("that run is gone")?;
        let said = match (act, run.status.as_str()) {
            // The same fixes again (a second click after the first's round began): that round has them.
            ("fixes", "working") if run.rounds.last().is_some_and(|r| !r.notes.is_empty() && r.notes.starts_with(text.trim())) => "Already sent: it's working on those".to_string(),
            ("pause", "working" | "limited") => self.loop_pause(run),
            // Pause before its next round: the round under way goes on; its end pauses the run (Up next).
            ("pause_next", "working" | "checking" | "reviewing" | "limited") => {
                let on = !run.pause_next;
                db::update_run(&run.id, |r| r.pause_next = on);
                if on { "It pauses before its next round".to_string() } else { "It goes on to its next round".to_string() }
            }
            ("resume", "paused") => self.loop_resume(run),
            ("stop", "working" | "checking" | "reviewing" | "limited" | "paused" | "committing" | "held") => {
                if self.read(|st| st.sessions.state(&run.session_id).as_deref() == Some("working")) {
                    let _ = self.interrupt(&run.session_id);
                }
                let why = format!("You stopped it in round {}.", run.round);
                self.loop_stop_as(run, "you", &why);
                "Stopped".to_string()
            }
            ("commit", "green") | ("commit", "stopped") if run.status == "green" || run.stop == "reviewer" => self.loop_commit_act(run, text)?,
            ("fixes", "green" | "stopped" | "aside" | "committed") => self.loop_fixes(run, text)?,
            ("takeover", "stopped" | "working" | "limited") => {
                let mut run = run;
                run.status = "paused".into();
                run.why = "You took over: type to its lead in its chat, then Resume.".into();
                run.step = String::new();
                run.ended_ms = None;
                self.loop_save(&run);
                "Taken over: it's yours until you Resume".to_string()
            }
            ("aside", "green" | "stopped" | "paused" | "held") => {
                self.loop_end_as(run, "aside");
                "Set aside: its changes stay in the folder".to_string()
            }
            ("discard", "green" | "stopped" | "paused" | "aside" | "held") => self.loop_discard(run)?,
            ("let_next", "stopped") => self.loop_let_next(run)?,
            (_, "stopped") => self.loop_stop_act(run, act, text)?,
            (_, st) => return Err(format!("not while it's {st}")),
        };
        self.loops_changed();
        Ok(said)
    }

    /// The choices only a stop's card has: one more round (more), Allow / Fine, continue / Go ahead anyway (allow),
    /// put the files back (leave), Retry review (rereview), Wait for the other side (wait), Pause it (pause_other).
    pub(super) fn loop_stop_act(&self, run: Run, act: &str, text: &str) -> Result<String, String> {
        let files_stop = matches!(run.stop.as_str(), "scope" | "tests" | "shared" | "outside");
        let other_run = run.stop == "shared" && !run.stop_with_id.is_empty() && !run.stop_with_id.starts_with("team:");
        Ok(match act {
            "more" => self.loop_more(run, text)?,
            "allow" if files_stop => self.loop_allow(run),
            "leave" if files_stop => {
                let files = run.stop_files.iter().filter(|f| !f.starts_with('@')).cloned().collect::<Vec<_>>().join(", ");
                self.loop_fixes(run, &format!("Put these back as they were before this loop: {files}. They're not this loop's to change."))?;
                "Sent: put those files back, as another round".to_string()
            }
            "answer" if run.stop == "ask" => self.loop_answer_ask(run, text)?,
            "usecheck" if run.stop == "check" => self.loop_use_check(run, text)?,
            "judge" if run.stop == "check" => self.loop_use_check(run, "")?,
            "rereview" if run.stop == "reviewer" => {
                let mut run = run;
                run.status = "reviewing".into();
                run.step = "the reviewer is reading the diff".into();
                run.stop.clear();
                run.why = String::new();
                run.ended_ms = None;
                run.tick_ms = now_ms();
                self.loop_save(&run);
                let id = run.id.clone();
                self.later(0, move |h| h.loop_review(&id));
                "Asked the reviewer again".to_string()
            }
            "wait" if run.stop == "shared" && !run.stop_with_id.is_empty() => self.loop_hold(run),
            "pause_other" if other_run => {
                let other = db::run(&run.stop_with_id).ok_or("the other loop is gone")?;
                let name = other.goal.clone();
                if matches!(other.status.as_str(), "working" | "limited") {
                    self.loop_pause(other);
                }
                self.loop_allow(run);
                format!("Paused {name}; this one carries on")
            }
            _ => return Err("not while it's stopped".into()),
        })
    }

    /// Its lead's answer before round 1 (`said`): the check command it proposes, which waits for you (a "check" stop:
    /// Use this, Edit, or Let the reviewer judge).
    /// A run that only reports and is told no command proves it (CHECK: none) goes on testing, as one started with no
    /// check does: nothing to ask you (#971).
    pub(super) fn loop_proposed(&self, mut run: Run, said: &str) {
        let cmd = proposed_check(said);
        if run.report && cmd.is_none() {
            // A send that fails stops it there, with why.
            let _ = self.loop_use_check(run, "");
            return;
        }
        run.proposed = cmd.clone().unwrap_or_default();
        let why = match &cmd {
            Some(_) => "Its lead proposes this command to tell when it's done. Use it, edit it, or let the reviewer judge.".to_string(),
            None => "Its lead found no command that proves it's done. Write one, or let the reviewer judge.".to_string(),
        };
        self.loop_stop_as(run, "check", &why);
    }

    /// Use this (a check command `cmd`, as proposed or edited) or Let the reviewer judge (`cmd` ""): kept on the loop,
    /// so its next Start doesn't ask, and round 1 starts.
    pub(super) fn loop_use_check(&self, run: Run, cmd: &str) -> Result<String, String> {
        let cmd = cmd.trim().trim_matches('`').trim();
        if !cmd.is_empty() {
            crate::loop_check::runnable(cmd, &run.cwd).map_err(|why| format!("Cue can't run that: {why}"))?;
        }
        if let Some(mut l) = db::loops().into_iter().find(|l| l.id == run.loop_id) {
            l.check_cmd = cmd.to_string();
            l.more.judge = cmd.is_empty();
            db::save_loop(&l);
        }
        let now = now_ms();
        // On the run as kept (an edit of its loop meanwhile stays), only what Use this changes.
        let run = db::update_run(&run.id, |r| {
            r.check_cmd = cmd.to_string();
            r.round = 1;
            r.rounds = vec![Round { n: 1, started_ms: now, ..Default::default() }];
            r.status = "working".into();
            r.step = "working on it".into();
            r.stop.clear();
            r.why = String::new();
            r.ended_ms = None;
            r.tick_ms = now;
        })
        .ok_or("that run is gone")?;
        if let Err(e) = self.loop_send(&run, &first_message(&run, self.loop_crew_lines(&run)), crate::sessions::Kind::Brief) {
            let why = format!("Couldn't send round 1 to the lead: {e}");
            self.loop_stop_as(run, "error", &why);
            return Err(e);
        }
        self.loops_changed();
        Ok(if cmd.is_empty() { "Started: the reviewer judges when it's done".to_string() } else { format!("Started: Cue runs {cmd} after each round") })
    }

    /// Commit (on green, or Commit anyway after a review that couldn't run): on its branch, or on a new branch
    /// `text` (made from here). Commit anyway on main asks for a branch: it never commits there unreviewed.
    pub(super) fn loop_commit_act(&self, run: Run, text: &str) -> Result<String, String> {
        let branch = if text.trim().is_empty() {
            let b = crate::changes::loops::branch_and_head(&run.cwd).0;
            if run.stop == "reviewer" && (b == "main" || b == "master") {
                return Err(format!("it's on {b}: name a new branch to commit on"));
            }
            b
        } else {
            crate::changes::loops::new_branch(&run.cwd, text.trim())?;
            text.trim().to_string()
        };
        if branch.is_empty() {
            return Err("its folder isn't on a branch".into());
        }
        self.loop_ask_commit(run, &branch);
        Ok(format!("Asked it to commit on {branch}"))
    }

    /// One more round (or 15 more minutes, or more to spend): the budget it hit raised, and it carries on from
    /// where it stopped: the last round's failures (or findings) go back as the next round.
    pub(super) fn loop_more(&self, run: Run, text: &str) -> Result<String, String> {
        // The budget raised on the run as kept (an edit of its loop meanwhile stays).
        let mut said = "One more round".to_string();
        let stop = run.stop.clone();
        let run = db::update_run(&run.id, |r| match stop.as_str() {
            "time" => {
                r.time_min += 15;
                said = "15 more minutes".to_string();
            }
            "spend" => {
                let per_round = r.spent_usd / f64::from(r.round.max(1));
                let asked: Option<f64> = text.trim().trim_start_matches('$').parse().ok();
                let to = asked.filter(|v| *v > r.spent_usd).unwrap_or(r.spent_usd + per_round.max(1.0));
                r.spend_usd = (to * 100.0).round() / 100.0;
                r.spend_warned = false;
                said = format!("Spend raised to {}", usd(r.spend_usd));
            }
            _ => {}
        })
        .ok_or("that run is gone")?;
        let last = run.rounds.iter().find(|r| r.n == run.round).cloned().unwrap_or_default();
        let notes = if let Some(review) = last.review.as_ref().filter(|r| !r.blocking().is_empty()) {
            format!("The reviewer's blocking findings:\n\n{}", review_message(review))
        } else if last.pass == Some(false) {
            format!("`{}` still fails. The end of its output:\n\n```\n{}\n```", run.check_cmd, last.tail)
        } else {
            format!("Carry on with: {}", run.goal)
        };
        self.loop_fixes(run, &notes)?;
        Ok(said)
    }

    /// Wait for the other side of a shared-files stop: held (no clock) until that loop's round ends (or it ends), or
    /// until that teammate is committed or set aside; then its round's check runs again (`loops_tick`).
    pub(super) fn loop_hold(&self, mut run: Run) -> String {
        run.wait_round = db::run(&run.stop_with_id).map(|o| o.round).unwrap_or(0);
        run.status = "held".into();
        run.step = format!("waiting for {}", run.stop_with.split(" · ").next().unwrap_or("the other"));
        run.why = String::new();
        run.ended_ms = None;
        self.loop_save(&run);
        format!("Waiting: it carries on when {} is done with those files", run.stop_with.split(" · ").next().unwrap_or("the other"))
    }

    /// A held run whose other side is done with its files goes on: its round's check runs again.
    pub(super) fn loop_held_over(&self, mut run: Run) -> bool {
        let done = if let Some(rest) = run.stop_with_id.strip_prefix("team:") {
            let (lead, call) = rest.rsplit_once(':').unwrap_or((rest, ""));
            !self.read(|st| st.sessions.team(lead)).iter().any(|t| t.call == call && !matches!(t.state.as_str(), "committed" | "aside"))
        } else {
            db::run(&run.stop_with_id).is_none_or(|o| !(o.active() || o.status == "paused") || o.round > run.wait_round)
        };
        if !done {
            return false;
        }
        run.stop.clear();
        run.stop_files.clear();
        run.tick_ms = now_ms();
        self.loop_to_check(run);
        true
    }

    /// Allow: the files the stop was about are the loop's to change from now on, and the round's check is looked at again.
    pub(super) fn loop_allow(&self, mut run: Run) -> String {
        let files = std::mem::take(&mut run.stop_files);
        run.allowed.extend(files.iter().cloned());
        run.status = "checking".into();
        run.stop.clear();
        run.why = String::new();
        run.ended_ms = None;
        run.tick_ms = now_ms();
        run.step = checking_step(&run);
        self.loop_save(&run);
        let id = run.id.clone();
        self.later(0, move |h| h.loop_check(&id));
        format!("Allowed {}: it carries on", files_words(&files.into_iter().filter(|f| !f.starts_with('@')).collect::<Vec<_>>()).trim_start_matches("the file ").trim_start_matches("the files "))
    }

    /// Pause: its lead's turn under way stops where it is, as Cue's own Stop stops it (a usage limit's wait is
    /// dropped too). Saved paused first, so the stopped turn's end is no round's end.
    pub(super) fn loop_pause(&self, mut run: Run) -> String {
        let busy = run.status == "working" && self.loop_lead_busy(&run);
        if busy {
            // Its stopped turn's end is still to come: Resume waits for it (loop_owner.rs). Marked before the save
            // and the stop, so an end that comes in between still clears it.
            super::loop_owner::turn_out(&run.session_id);
        }
        run.status = "paused".into();
        run.why = "You paused it.".into();
        run.step = String::new();
        run.resume_ms = None;
        self.loop_save(&run);
        if busy {
            let _ = self.interrupt(&run.session_id);
        }
        "Paused: its lead stopped where it was. Resume carries on".to_string()
    }

    /// Resume: its lead is told to carry on with the round it was in. A turn that ended while paused (stopped by
    /// Pause, or one you started) is no round's end: no check runs for it. A turn still to end (its lead at work, or
    /// the turn Pause stopped whose end hasn't come): the run stays paused until it ends, then carries on.
    pub(super) fn loop_resume(&self, run: Run) -> String {
        if self.loop_turn_under_way(&run) || super::loop_owner::turn_still_out(&run.session_id) {
            super::loop_owner::resume_after(&run.session_id);
            // Looked at again once marked: with no turn under way (it ended between the look and the mark, the stop
            // never took, its lead exited), no turn's end is left to carry it on, so it goes now.
            if !self.loop_turn_under_way(&run) {
                // Unless that end came after the mark after all and carried it on itself.
                if !super::loop_owner::turn_over(&run.session_id) {
                    return "Resumed".to_string();
                }
                return self.loop_carry_on(run);
            }
            // Only while still paused: the turn's end may have carried it on meanwhile.
            db::update_run(&run.id, |r| {
                if r.status == "paused" {
                    r.why = "Resumes once its lead's turn ends.".into();
                    r.step = String::new();
                }
            });
            return "Resumes once its lead's turn ends".to_string();
        }
        self.loop_carry_on(run)
    }

    /// Its lead's turn is under way: at work, or a turn Cue stopped whose end is still to come (its process alive).
    pub(super) fn loop_turn_under_way(&self, run: &Run) -> bool {
        let sid = &run.session_id;
        self.loop_lead_busy(run) || (self.read(|st| st.hosted_stopped.contains_key(sid)) && self.hosted().running(sid))
    }

    /// Back at work: its lead is told to carry on with the round it was in (before round 1: to propose its check).
    pub(super) fn loop_carry_on(&self, mut run: Run) -> String {
        run.why = String::new();
        run.tick_ms = now_ms();
        run.status = "working".into();
        run.step = "carrying on".into();
        if !run.held_round.is_empty() {
            // Paused before this round: it starts now, with the round's own message.
            // Its rounds limit as it is now: an edit while it was paused may have changed it.
            let held = rounds_of(&std::mem::take(&mut run.held_round), run.round, run.max_rounds);
            let (msg, changes) = self.loop_with_changes(&run, held);
            run.step = "fixing".into();
            self.loop_save(&run);
            if let Err(e) = self.loop_send_round(&run, &msg, changes) {
                let why = format!("Couldn't send round {} to the lead: {e}", run.round);
                self.loop_stop_as(run, "error", &why);
                return format!("Couldn't resume: {e}");
            }
            return "Resumed".to_string();
        }
        self.loop_save(&run);
        let msg = if run.round == 0 {
            propose_message(&run, &crate::ipc::checks_in(std::path::Path::new(&run.cwd)))
        } else {
            carry_on(&run)
        };
        if let Err(e) = self.loop_send(&run, &msg, crate::sessions::Kind::Nudge) {
            let why = format!("Couldn't tell the lead to carry on: {e}");
            self.loop_stop_as(run, "error", &why);
            return format!("Couldn't resume: {e}");
        }
        "Resumed".to_string()
    }

    /// Your answer to the question its lead ended its turn on (an "ask" stop): it goes to the lead, which carries on
    /// with the same round (no round of the budget is used).
    pub(super) fn loop_answer_ask(&self, mut run: Run, text: &str) -> Result<String, String> {
        let answer = text.trim();
        if answer.is_empty() {
            return Err("Write your answer first".into());
        }
        let asked = run.why.strip_prefix("It asks you: ").unwrap_or("").to_string();
        run.status = "working".into();
        run.stop.clear();
        run.why = String::new();
        run.ended_ms = None;
        run.tick_ms = now_ms();
        run.step = "carrying on with your answer".into();
        // Its next turn carries your answer: its words don't replace the round's story.
        run.answering = true;
        if let Some(rd) = run.rounds.iter_mut().find(|rd| rd.n == run.round) {
            rd.notes = if rd.notes.is_empty() { answer.to_string() } else { format!("{}\n\n{answer}", rd.notes) };
            // The question with your answer, kept on its round: the Loops page shows it where it was asked.
            rd.asked.push(db::Asked { q: asked.clone(), answer: answer.to_string(), at_ms: now_ms() });
        }
        self.loop_save(&run);
        let q = if asked.is_empty() { String::new() } else { format!("You asked: {asked}\n\n") };
        let msg = format!("{q}The user answered:\n\n{answer}\n\n{}", carry_on(&run));
        if let Err(e) = self.loop_send(&run, &msg, crate::sessions::Kind::Note) {
            let why = format!("Couldn't send your answer to the lead: {e}");
            self.loop_stop_as(run, "error", &why);
            return Err(e);
        }
        Ok("Sent your answer".to_string())
    }

    /// Whether its lead is in a turn now.
    pub(super) fn loop_lead_busy(&self, run: &Run) -> bool {
        self.read(|st| st.sessions.state(&run.session_id).as_deref() == Some("working"))
    }

    /// A turn of lead `sid` that wasn't a round's ended: what it cost goes on the run it was cut short on (paused,
    /// or stopped in the last minute: Pause, time or spend stopped it), never on a result long since done.
    pub(super) fn loop_count_stray(&self, sid: &str) {
        let now = now_ms();
        let recent = |r: &Run| r.status == "paused" || (r.status == "stopped" && r.ended_ms.is_some_and(|t| now.saturating_sub(t) < 60_000));
        let Some(mut run) = db::runs().into_iter().filter(|r| r.session_id == sid && recent(r)).max_by_key(|r| r.created_ms) else { return };
        self.loop_count_spend(&mut run);
        self.loop_save(&run);
        self.loops_changed();
    }

    /// Send fixes: your notes go to the lead as one more round (the round limit raised to take it).
    pub(super) fn loop_fixes(&self, run: Run, text: &str) -> Result<String, String> {
        if text.trim().is_empty() && !self.loop_change_waits(&run.id) {
            return Err("Say what to fix".into());
        }
        let head = crate::changes::loops::branch_and_head(&run.cwd).1;
        // The round begun on the run as kept (an edit of its loop meanwhile stays): only what it changes.
        let run = db::update_run(&run.id, |r| {
            r.round += 1;
            r.max_rounds = r.max_rounds.max(r.round);
            r.rounds.push(Round { n: r.round, started_ms: now_ms(), notes: text.trim().to_string(), ..Default::default() });
            r.status = "working".into();
            r.step = "working on your fixes".into();
            r.why = String::new();
            r.stop.clear();
            r.stop_files.clear();
            r.ended_ms = None;
            r.tick_ms = now_ms();
            r.head = head;
        })
        .ok_or("that run is gone")?;
        // Changes of yours to its decisions waiting for a round go with it (into the round's notes once sent), and
        // so does an edit of its loop.
        let changes = self.loop_take_changes(&run.id, run.round);
        let notes = [text.trim(), changes.as_deref().unwrap_or("")].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
        let edit = self.loop_take_edit(&run.id, run.round);
        let end = if run.report { super::runner::end_turn(&run) } else { format!("End your turn when they're done and you think {}; Cue looks then.", passes(&run)) };
        let mut msg = format!("Round {} of {}, with these notes from me:\n\n{notes}\n\n{end}", run.round, run.max_rounds);
        let changes = match edit {
            Some(e) => {
                msg = format!("{msg}\n\n{e}");
                Some(changes.map_or_else(|| e.clone(), |c| format!("{c}\n\n{e}")))
            }
            None => changes,
        };
        if let Err(e) = self.loop_send_round(&run, &msg, changes) {
            // Not sent: it stops on that (the changes wait again), rather than looking at work on nothing.
            let why = format!("Couldn't send round {} to the lead: {e}", run.round);
            self.loop_stop_as(run, "error", &why);
            return Err(e);
        }
        Ok("Sent: another round".to_string())
    }

    /// Discard: the run's own files put back as they were when it started (the folder's whole diff for a run from
    /// before it kept them); what the folder held kept in git. What another session changed there meanwhile stays.
    pub(super) fn loop_discard(&self, mut run: Run) -> Result<String, String> {
        let base: crate::changes::Base = run.base.clone().and_then(|b| serde_json::from_value(b).ok()).ok_or("it has no start to go back to (its folder isn't a git repo)")?;
        let changed: Vec<String> = crate::changes::since(&base).map(|c| c.files.into_iter().map(|f| f.path).collect()).unwrap_or_default();
        // What changed as it is now (a paused run may have changed more since its last check): its result says it.
        run.changes = self.loop_changes(&run);
        let (own, left) = own_and_left(&run, &changed);
        // A later run in this folder (the next scheduled one goes ahead of your review) changed one of its files since:
        // putting those back would undo that one's work too. A run from before runs kept their own files puts the whole
        // folder back, so any later run's work there stops it.
        if db::runs().iter().any(|r| later_work(&run, r) && (!run.own_kept || theirs(r).iter().any(|f| own.contains(f)))) {
            return Err("a later run changed this folder since: discarding this one would undo its work too. Set it aside instead".into());
        }
        run.kept = if run.own_kept { crate::changes::loops::restore_files(&base, &own)? } else { crate::changes::loops::restore(&base)? };
        run.left = left.clone();
        // Files it changed outside its folder are as it left them: said, never glossed over.
        let reset = if !run.outside.is_empty() { "its folder is reset" } else if left.is_empty() { "its folder is back as it was" } else { "its files are back as they were" };
        let mut folder = if own.is_empty() && left.is_empty() {
            "Ended: nothing in its folder to undo".to_string()
        } else if own.is_empty() {
            "Ended: nothing of its own in its folder to undo".to_string()
        } else if run.kept.is_empty() {
            format!("Discarded: {reset}")
        } else {
            format!("Discarded: {reset}; what it changed is kept in git as {}", short(&run.kept))
        };
        if !left.is_empty() {
            folder = format!("{folder}. Left as they are, changed by another session: {}", files_words(&left).trim_start_matches("the file ").trim_start_matches("the files "));
        }
        let said = if run.outside.is_empty() { folder } else { format!("{folder}. Not undone, outside its folder: {}", run.outside.join(", ")) };
        self.loop_end_as(run, "discarded");
        Ok(said)
    }

}
