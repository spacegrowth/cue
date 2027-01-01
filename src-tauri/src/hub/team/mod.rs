//! A hosted lead's team in the hub (docs/dev/cue-teams.md §3–§5): its teammates kept on its record from its stream
//! (sessions/team.rs), and what you do with each: Review (the lead reviews it through a fork, through Review's queue),
//! Diff, Commit (its files only, in its worktree when it has one), Send fixes (the findings back to it, through the
//! lead), Resume and Stop (through the lead), Set aside; and a teammate gone quiet (sessions/quiet.rs), seen to once.

use super::*;
use crate::hosted::HostedEvent;
use crate::sessions::quiet::Quiet;
use crate::sessions::crew_log::Decided;
use crate::sessions::team::{add_files, Teammate};
use self::tidy::{settled, Settled};

pub(crate) mod crew_close;
mod crew_quiet;
pub(crate) mod crew_set;
pub(crate) mod members;
pub(crate) mod out;
pub(super) mod review;
mod tidy;

/// A teammate's review in Review's queue goes by this key: `team:<lead>:<agent id>`.
pub(super) const KEY: &str = "team:";

/// How often the watcher's tick looks for quiet teammates.
const QUIET_CHECK_MS: u64 = 15_000;

/// What its lead is asked when you Resume a quiet teammate.
fn resume_words(name: &str) -> String {
    format!("Your teammate {name} has gone quiet. Ask it where it is and to carry on with its part, with SendMessage (to: \"{name}\").")
}

/// A teammate's row while its fixes are kept for its busy lead (once they went: FIXES_SENT, sessions/team.rs).
const FIXES_KEPT: &str = "Fixes go to its lead when its turn ends";
use crate::sessions::team::{FIXES_RESTART, FIXES_SENT};

/// How Cue's Send fixes for teammate `name` starts (the `(to: "<name>")` after it closes it).
fn fixes_words(name: &str) -> String {
    format!("Send your teammate {name} its review's findings with SendMessage (to: \"")
}

/// Whether `text` (a message to a lead) carries Cue's Send fixes for teammate `name`: its own, or the one that starts
/// it again after a handoff.
fn carries_fixes(text: &str, name: &str) -> bool {
    text.contains(&format!("{}{name}\")", fixes_words(name))) || text.contains(&format!("Your teammate {name} (carried over from the session before you)"))
}

/// What `send_to_session` said: the message was kept for the busy session, not sent (send.rs `keep`).
pub(crate) fn kept(said: &str) -> bool {
    said.starts_with("kept in Cue")
}

/// The most of a diff the window is handed.
const DIFF_LIMIT: usize = 200_000;

/// `key` as (lead, agent id) when it's a teammate's.
pub(super) fn teammate_key(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix(KEY)?.rsplit_once(':')
}

impl Hub {
    /// What one event of a hosted session's stream changes in its team; drawn when it changes anything. A teammate
    /// that just finished gets the size of what it changed, read off the stream's thread; one in a worktree of its
    /// own whose Bash call just ended gets what git says changed there (`team_scan`).
    pub(super) fn team_sees(&self, origin: &Origin, e: &HostedEvent) {
        let sid = origin.session_id.as_str();
        let now = now_ms();
        let finished = |t: &Teammate| matches!(t.state.as_str(), "done" | "stopped");
        let changed = self.write(|st| {
            let team = st.sessions.team(sid);
            let before: Vec<String> = team.iter().filter(|t| finished(t)).map(|t| t.call.clone()).collect();
            let bash_ended = match e {
                HostedEvent::ToolResult { id, agent: Some(call), .. } => team.iter().any(|t| t.call == *call && t.bash_calls.contains(id)).then(|| call.clone()),
                _ => None,
            };
            if !st.sessions.team_sees(sid, e, now) {
                return None;
            }
            let ended: Vec<Teammate> = st.sessions.team(sid).into_iter().filter(|t| finished(t) && !before.contains(&t.call)).collect();
            Some((ended, bash_ended))
        });
        let Some((ended, bash_ended)) = changed else { return };
        self.changed();
        // SHORTCUT: after each command here only; on a machine its files come at its finish (below), so a remote
        // worktree teammate's shell writes show late, not live. Upgrade: a throttled scan (one in flight a teammate).
        if let Some(call) = bash_ended.filter(|_| origin.machine.is_empty()) {
            self.team_scan(sid, &call);
        }
        if ended.is_empty() {
            return;
        }
        self.loops_mates_done(sid);
        let (sid, cwd, machine) = (sid.to_string(), origin.cwd.clone(), origin.machine.clone());
        let origin = origin.clone();
        self.later(0, move |h| {
            for t in &ended {
                let c = changes(&machine, &cwd, t).ok();
                h.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| finished_files(m, c.as_ref())));
            }
            // Stopped having written nothing: nothing to review or commit, so it leaves the crew (set aside).
            for t in &ended {
                let aside = h.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| {
                    let aside = m.state == "stopped" && m.files.is_empty();
                    if aside {
                        m.state = "aside".into();
                        m.step = "Stopped having written nothing".into();
                    }
                    aside
                }));
                if aside == Some(true) {
                    h.crew_note(&sid, Decided::about(t, "aside", "set aside: it stopped having written nothing"));
                }
            }
            h.changed();
            // Its review runs by itself: there's nothing for you to decide before it (docs/dev/cue-teams.md §5).
            for t in ended {
                h.review_on_finish(&sid, &origin, &t.call);
            }
        });
    }

    /// What git says changed in teammate `call`'s own worktree (its shell commands' changes too) added to its files,
    /// read off the caller's thread: git is never waited on here.
    fn team_scan(&self, sid: &str, call: &str) {
        let (sid, call) = (sid.to_string(), call.to_string());
        self.later(0, move |h| {
            if h.team_scan_now(&sid, &call) {
                h.changed();
            }
        });
    }

    /// The same, at once, on this thread: whether its files grew.
    fn team_scan_now(&self, sid: &str, call: &str) -> bool {
        let Some(origin) = self.session_origin(sid) else { return false };
        let Some(t) = self.read(|st| st.sessions.team(sid)).into_iter().find(|t| t.call == call) else { return false };
        let Some(files) = worktree_files(&origin.machine, &origin.cwd, &t) else { return false };
        self.write(|st| st.sessions.with_teammate(sid, call, |m| add_files(m, files, false))).unwrap_or(false)
    }

    /// Every teammate of `sid` in a worktree of its own (still in the team) with what git says it changed there, at
    /// once: for work that runs off the hub's threads (a loop's, hub/loops/runner.rs).
    pub(super) fn team_rescan(&self, sid: &str) {
        let calls: Vec<String> = self.read(|st| st.sessions.team(sid)).into_iter().filter(|t| t.in_team() && has_worktree(t)).map(|t| t.call).collect();
        let mut grew = false;
        for call in calls {
            grew |= self.team_scan_now(sid, &call);
        }
        if grew {
            self.changed();
        }
    }

    /// Send fixes to a teammate carried over a handoff: its process ended with its old lead, so the lead starts a new one
    /// under its name with the findings.
    fn fixes_carried_over(&self, lead: &str, t: &Teammate) -> Result<String, String> {
        let text = format!(
            "Your teammate {name} (carried over from the session before you) can't be messaged: start a new background teammate named \"{name}\" (Agent tool, `name: \"{name}\"`, `run_in_background: true`{iso}) to fix its review's findings in its files, and don't fix them yourself.\nWhat it was asked: {what}\nIts files: {files}\nThe findings:\n{}",
            if t.findings.is_empty() { "(the review listed none: ask it to check its work against what it was asked)".to_string() } else { t.findings.join("\n") },
            name = t.name,
            iso = if t.worktree.is_empty() { "" } else { ", `isolation: \"worktree\"`" },
            what = if t.what.is_empty() { first(&t.asked) } else { t.what.clone() },
            files = if t.files.is_empty() { "(none)".to_string() } else { t.files.join(", ") },
        );
        let kept = kept(&self.tell(lead, &text, crate::sessions::Kind::Crew)?);
        self.set_teammate(lead, &t.call, |m| {
            m.fix_rounds += 1;
            m.step = if kept { FIXES_KEPT } else { FIXES_RESTART }.into();
            m.step_ms = now_ms();
            if kept {
                m.fixes_kept_ms = m.step_ms;
            }
        });
        Ok(if kept { format!("Cue sends {}'s fixes to its lead when its turn ends", t.name) } else { format!("Asked its lead to start {} again with the fixes", t.name) })
    }

    /// Send fixes: its lead sends it its review's findings with SendMessage. Sent, it's at work again; kept for its
    /// busy lead (it goes when the lead's turn ends), it waits on its lead until then (`team_kept_left`).
    fn send_fixes(&self, lead: &str, t: &Teammate) -> Result<String, String> {
        let text = format!(
            "{}{name}\") and let it fix them; don't fix them yourself:\n{}",
            fixes_words(&t.name),
            if t.findings.is_empty() { "(the review listed none: ask it to check its work against what it was asked)".to_string() } else { t.findings.join("\n") },
            name = t.name
        );
        let kept = kept(&self.tell(lead, &text, crate::sessions::Kind::Crew)?);
        self.set_teammate(lead, &t.call, |m| {
            let now = now_ms();
            if kept {
                m.fixes_kept_ms = now;
            } else {
                crate::sessions::team::back_at_work(m, now);
            }
            m.fix_rounds += 1;
            m.step = if kept { FIXES_KEPT } else { FIXES_SENT }.into();
            m.step_ms = now;
        });
        Ok(if kept { format!("Cue sends {}'s fixes to its lead when its turn ends", t.name) } else { format!("Sent the fixes to {}", t.name) })
    }

    /// The message kept for lead `lead` (`text`) left Cue: sent (`went`), or taken back into your box. A teammate whose
    /// fixes it carried is at work once they went (its lead has them now; one carried over a handoff once its lead
    /// starts it again, team::started), and ready again (Send fixes) when they were taken back.
    pub(super) fn team_kept_left(&self, lead: &str, text: &str, went: bool) {
        let mates: Vec<String> = self.read(|st| st.sessions.team(lead)).into_iter().filter(|t| t.fixes_kept_ms > 0 && carries_fixes(text, &t.name)).map(|t| t.call).collect();
        if mates.is_empty() {
            return;
        }
        let now = now_ms();
        self.write(|st| {
            for call in &mates {
                st.sessions.with_teammate(lead, call, |m| {
                    if !went {
                        return crate::sessions::team::fixes_not_sent(m, "Its fixes were taken back: not sent", now);
                    }
                    m.fixes_kept_ms = 0;
                    m.step_ms = now;
                    m.step = if m.from.is_empty() { FIXES_SENT } else { FIXES_RESTART }.into();
                    if m.from.is_empty() {
                        crate::sessions::team::back_at_work(m, now);
                    }
                });
            }
        });
        self.changed();
    }

    /// One of a teammate's buttons: review, diff, commit, fixes (Send fixes), stop, aside (Set aside). What to say,
    /// or why not; Diff answers with the diff itself.
    pub fn team_action(&self, lead: &str, agent: &str, action: &str) -> Result<String, String> {
        let (origin, t) = self.read(|st| (st.sessions.origin(lead), st.sessions.team(lead).into_iter().find(|t| t.agent_id == agent || t.call == agent)));
        let origin = origin.ok_or("that session is gone")?;
        let t = t.ok_or("Cue doesn't know that teammate")?;
        // A Pi or Codex lead's member, a session of its own (#1711): Stop, Resume and Send fixes go straight to it.
        if let Some(r) = self.crew_member_action(lead, &t, action) {
            return r;
        }
        match action {
            "review" => self.review_teammate(lead, &origin, &t),
            "diff" => changes(&origin.machine, &origin.cwd, &t).map(|c| c.diff),
            "commit" | "branch" => {
                // Commit refused on main (or a detached HEAD): "branch" makes a new branch for it there, then commits.
                let said = self.commit_teammate(lead, &origin, &t, action == "branch")?;
                self.crew_committed(lead, &t, &said, true);
                Ok(said)
            }
            "fixes" if !t.from.is_empty() => self.fixes_carried_over(lead, &t),
            "fixes" => self.send_fixes(lead, &t),
            // Carried over a handoff: its process ended with its old lead.
            "resume" | "stop" if !t.from.is_empty() => Err(format!("{} stopped with the lead it was carried over from", t.name)),
            // Gone quiet with nothing running: its lead asks it where it is, and to carry on.
            "resume" => {
                // At once: its lead's turn waits on this very teammate, so a message kept for the turn's end never goes.
                self.tell_now(lead, &resume_words(&t.name), true, crate::sessions::Kind::Nudge)?;
                Ok(format!("Asked its lead to wake {}", t.name))
            }
            "stop" => {
                // At once, as Resume: a stuck teammate holds its lead's turn open, so a kept message would never go.
                self.tell_now(lead, &format!("Stop your teammate {} now (TaskStop, task id {}), and say so.", t.name, t.agent_id), true, crate::sessions::Kind::Nudge)?;
                Ok(format!("Asked its lead to stop {}", t.name))
            }
            "aside" => {
                self.set_teammate(lead, &t.call, |m| m.state = "aside".into());
                Ok(format!("Set {} aside", t.name))
            }
            _ => Err(format!("Cue can't “{action}” a teammate")),
        }
    }

    /// Teammate `agent` of lead `lead`'s changes, as its Diff reads them.
    fn mate_changes(&self, lead: &str, agent: &str) -> Result<Changes, String> {
        let (origin, t) = self.read(|st| (st.sessions.origin(lead), st.sessions.team(lead).into_iter().find(|t| t.agent_id == agent || t.call == agent)));
        let origin = origin.ok_or("that session is gone")?;
        let t = t.ok_or("Cue doesn't know that teammate")?;
        changes(&origin.machine, &origin.cwd, &t)
    }

    /// Each file teammate `agent` changed, with its lines added and removed, in its diff's order.
    pub fn team_diff_stat(&self, lead: &str, agent: &str) -> Result<Vec<FileStat>, String> {
        Ok(diff_files(&self.mate_changes(lead, agent)?.diff).into_iter().map(|(stat, _)| stat).collect())
    }

    /// File `path`'s part of teammate `agent`'s diff; "" when it isn't in it.
    pub fn team_diff(&self, lead: &str, agent: &str, path: &str) -> Result<String, String> {
        Ok(diff_files(&self.mate_changes(lead, agent)?.diff).into_iter().find(|(s, _)| s.path == path).map(|(_, text)| text).unwrap_or_default())
    }

    /// The watcher's tick: each teammate at work that has gone quiet (sessions/quiet.rs), seen to once a quiet stretch.
    /// Finished but lingering: done. A long tool call open: left to it, its row says so. Stuck: its row says so, and
    /// its lead is nudged once (a hosted lead's: Cue never types into a terminal unasked). Loops see a
    /// stuck one first (a loop's teammate is the loop's to see to, hub/loops/loop_quiet.rs). At most every QUIET_CHECK_MS.
    pub(crate) fn team_quiet_tick(&self) {
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = now_ms();
        let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
        if now >= last && now - last < QUIET_CHECK_MS {
            return;
        }
        LAST.store(now, std::sync::atomic::Ordering::Relaxed);
        self.team_quiet_check(now);
        self.crew_overtime_check(now);
        self.asked_overdue(now);
        self.team_tidy_tick(now);
    }

    /// The quiet teammates seen to as of `now` (the tick's work, unthrottled).
    pub(crate) fn team_quiet_check(&self, now: u64) {
        let leads: Vec<(Origin, Vec<Teammate>)> = self.read(|st| st.sessions.all().into_iter().filter(|s| s.team.iter().any(Teammate::working)).map(|s| (s.origin.clone(), s.team.clone())).collect());
        let mut changed = false;
        for (origin, team) in leads {
            let sid = origin.session_id.clone();
            for t in team.iter().filter(|t| t.working()) {
                match t.quiet_now(&origin.machine, now) {
                    Quiet::Active => {}
                    Quiet::Finished => {
                        self.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| {
                            m.state = "done".into();
                            m.step.clear();
                            m.quiet.clear();
                            m.ended_ms = now;
                        }));
                        changed = true;
                    }
                    Quiet::Tool if t.quiet != "tool" => {
                        self.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| m.quiet = "tool".into()));
                        changed = true;
                    }
                    Quiet::Tool => {}
                    // Silent for want of a connection (#2126, hub/no_link.rs): not stuck.
                    Quiet::Stuck if self.no_way(&origin.machine, &origin.harness) => {}
                    Quiet::Stuck => {
                        if t.quiet != "stuck" {
                            self.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| m.quiet = "stuck".into()));
                            changed = true;
                        }
                        // Once a quiet stretch, kept on its row (its lead's own turns and a restart don't reset it),
                        // each later stretch longer before its lead hears of it again (#2125).
                        if t.nudged_ms != t.step_ms && self.team_quiet_nudge(&origin, t, now) {
                            let stretch = t.step_ms;
                            self.write(|st| st.sessions.with_teammate(&sid, &t.call, |m| {
                                m.nudged_ms = stretch;
                                m.nudges += 1;
                            }));
                            changed = true;
                        }
                    }
                }
            }
        }
        if changed {
            self.changed();
        }
        self.crew_sessions_quiet(now);
    }

    /// Stuck teammate `t` of lead `origin`, once for its quiet stretch: a loop's to see to when it takes it (woken
    /// once, then the loop stops), else a short line to its lead asking it to check on it (a hosted lead's only), each
    /// later stretch longer before it goes (#2125). Whether the stretch is seen to (false: not yet, for the gap).
    fn team_quiet_nudge(&self, origin: &Origin, t: &Teammate, now: u64) -> bool {
        if self.loops_mate_quiet(&origin.session_id, t) {
            return true;
        }
        let quiet = crate::slept::awake_ms(&origin.machine, t.step_ms, now);
        if !crate::sessions::quiet::worth_telling(quiet, t.nudges) {
            return false;
        }
        if !origin.hosted || origin.harness != "claude" || !t.from.is_empty() {
            return true;
        }
        let mins = quiet / 60_000;
        let text = format!("(Cue) Your teammate {name} has been quiet for {mins} min with nothing running. Ask it where it is with SendMessage (to: \"{name}\"); if it doesn't answer, stop it. {}", crate::sessions::quiet::NO_REPLY, name = t.name);
        // At once: its lead's turn waits on this teammate, so a message kept for that turn's end would never go.
        if let Err(e) = self.tell_now(&origin.session_id, &text, true, crate::sessions::Kind::Nudge) {
            eprintln!("cue: couldn't tell {} about its quiet teammate {}: {e}", origin.session_id, t.name);
        }
        true
    }

    /// `f` on the teammate, saved with its lead's record and drawn.
    pub(super) fn set_teammate(&self, lead: &str, call: &str, f: impl FnOnce(&mut Teammate)) {
        self.write(|st| st.sessions.with_teammate(lead, call, f));
        self.changed();
    }

    /// Commit: the teammate's files only, `git commit --only -- <its files>`, in its worktree when it has one; held
    /// while another teammate in the same folder has uncommitted changes in one of them. Nothing of any other
    /// teammate's goes in, staged or not. Files in more than one repository: each repo's are committed in that repo,
    /// with the same message, and what happened is said per repo.
    /// `branch`: on main, master or a detached HEAD, the commit goes on a new branch crew/<name> made at HEAD
    /// (`commit_to_new_branch`); the folder stays where it is.
    pub(super) fn commit_teammate(&self, lead: &str, origin: &Origin, t: &Teammate, branch: bool) -> Result<String, String> {
        if t.working() || t.agent_id.is_empty() {
            return Err(format!("{} is still working", t.name));
        }
        if let Some(other) = t.also.first() {
            return Err(format!("Held: {other} has uncommitted changes in one of {}'s files", t.name));
        }
        // Files Cue never saw (shell commands outside its lead's folder): its lead commits them (`commit_reply`).
        if t.files.is_empty() && t.worktree.is_empty() {
            return self.ask_lead_to_commit(lead, t);
        }
        let c = changes(&origin.machine, &origin.cwd, t)?;
        let todo: Vec<&RepoChanges> = c.repos.iter().filter(|r| !r.files.is_empty()).collect();
        // Its files git couldn't read, or that are in no repository: never committed, and said so.
        let unread = c.unread.iter().map(|f| format!("{f}: git couldn't read its repository, not committed"));
        let left: Vec<String> = unread.chain(c.outside.iter().map(|f| format!("{f}: not in a git repository, not committed"))).collect();
        if todo.is_empty() {
            // Its work committed already (by you, elsewhere; this Mac's git only): it leaves as committed, as the tidy has it.
            if let (true, Some(Settled::Committed(sha))) = (origin.machine.is_empty(), settled(&origin.cwd, t)) {
                self.set_teammate(lead, &t.call, |m| {
                    m.state = "committed".into();
                    m.commit = sha.clone();
                    m.step = "Committed outside Cue".into();
                });
                return Ok(format!("{}'s work is already committed ({sha})", t.name));
            }
            let why = if left.is_empty() { String::new() } else { format!("\n{}", left.join("\n")) };
            return Err(format!("{} has nothing to commit in git{why}", t.name));
        }
        let m = origin.machine.as_str();
        let single = todo.len() == 1;
        let mut said: Vec<String> = vec![];
        let mut shas: Vec<String> = vec![];
        let mut failed = false;
        for r in todo {
            let place = if single { String::new() } else { format!("In {}: ", r.name()) };
            match commit_in(m, &r.top, t, &r.files, branch) {
                Ok((line, sha)) => {
                    said.push(format!("{place}{line}"));
                    shas.push(sha);
                }
                Err(e) => {
                    failed = true;
                    said.push(format!("{place}{e}"));
                }
            }
        }
        said.extend(left);
        // One repo's commit failed, or one couldn't be read: said as such, beside what the others committed, and it
        // stays uncommitted (Commit again does the rest).
        if failed || !c.unread.is_empty() {
            return Err(said.join("\n"));
        }
        let sha = shas.join(" ");
        self.set_teammate(lead, &t.call, |mate| {
            mate.state = "committed".into();
            mate.commit = sha;
        });
        Ok(said.join("\n"))
    }
}

/// Teammate `t`'s `files` (paths from the top of the repo at `dir`) committed there: on the branch it's on, or, on
/// main, master or a detached HEAD, refused (`branch` false) or on a new branch (`commit_to_new_branch`). What to
/// say, and the commit (short).
fn commit_in(m: &str, dir: &str, t: &Teammate, files: &[String], branch: bool) -> Result<(String, String), String> {
    let filters = crate::safe_git::no_repo_filters(m, dir);
    let git = |args: &[&str]| crate::safe_git::run(m, dir, &filters, args);
    // Never on the main line: a teammate's work goes on a branch of its own (its worktree's, or one you made).
    let on = git(&["symbolic-ref", "--short", "-q", "HEAD"]).map(|(o, _)| o.trim().to_string()).unwrap_or_default();
    if let Some(why) = not_on(&on) {
        if !branch {
            return Err(why);
        }
        return commit_to_new_branch(m, dir, t, files, &on);
    }
    let made = if branch { on } else { String::new() };
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    let add: Vec<&str> = ["add", "-A", "--"].into_iter().chain(paths.iter().copied()).collect();
    let (_, code) = git(&add)?;
    if code != 0 {
        return Err(format!("git couldn't add {}'s files", t.name));
    }
    let message = commit_message(t);
    let commit: Vec<&str> = ["commit", "--only", "-q", "-m", message.as_str(), "--"].into_iter().chain(paths.iter().copied()).collect();
    let (_, code) = git(&commit)?;
    if code != 0 {
        return Err(format!("git didn't commit {}'s files (its hooks, or nothing to commit)", t.name));
    }
    let sha = git(&["rev-parse", "--short", "HEAD"]).map(|(o, _)| o.trim().to_string()).unwrap_or_default();
    let n = files.len();
    let on = if made.is_empty() { String::new() } else { format!(" on {made}") };
    Ok((format!("Committed {}'s {n} file{}{on} ({sha})", t.name, if n == 1 { "" } else { "s" }), sha))
}

/// The message a teammate's commit gets: what it was asked (short), and its last words.
fn commit_message(t: &Teammate) -> String {
    let subject = if t.what.is_empty() { format!("{}'s work", t.name) } else { t.what.clone() };
    if t.summary.is_empty() {
        subject
    } else {
        format!("{subject}\n\n{}", t.summary)
    }
}

/// Make a branch and commit, for a repo on main, master or a detached HEAD (often the main checkout, where other
/// sessions keep uncommitted work): crew/<name> made at HEAD with `files` committed on it, through a temporary
/// index. The folder's HEAD, index and files stay as they are; the branch appears only once its commit is made, so a
/// failure leaves none. What to say, and the commit (short).
fn commit_to_new_branch(m: &str, dir: &str, t: &Teammate, files: &[String], on: &str) -> Result<(String, String), String> {
    let filters = crate::safe_git::no_repo_filters(m, dir);
    let git = |args: &[&str]| crate::safe_git::run(m, dir, &filters, args).ok().filter(|(_, code)| *code == 0).map(|(o, _)| o.trim().to_string());
    let head = git(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]).ok_or("Not committed: its folder has no commit yet to make a branch from")?;
    let git_dir = git(&["rev-parse", "--absolute-git-dir"]).ok_or("Not committed: git couldn't find the folder's repository")?;
    let made = free_branch(&t.name, |b| git(&["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_some());
    let index = format!("{}/cue-team-index-{}", git_dir.trim_end_matches('/'), now_ms());
    let with_index = |args: &[&str]| crate::safe_git::run_env(m, dir, &filters, &[("GIT_INDEX_FILE", index.as_str())], args).ok().filter(|(_, code)| *code == 0).map(|(o, _)| o.trim().to_string());
    let message = commit_message(t);
    let add: Vec<&str> = ["add", "-A", "--"].into_iter().chain(files.iter().map(String::as_str)).collect();
    let made_it = with_index(&["read-tree", &head])
        .and_then(|_| with_index(&add))
        .and_then(|_| with_index(&["write-tree"]))
        .and_then(|tree| git(&["commit-tree", &tree, "-p", &head, "-m", &message]))
        .and_then(|commit| git(&["update-ref", "-m", "cue: make a branch and commit", &format!("refs/heads/{made}"), &commit, ""]).map(|_| commit));
    remove_file(m, &index);
    let commit = made_it.ok_or_else(|| format!("Not committed: git couldn't commit {}'s files on a new branch, so none was made", t.name))?;
    let sha: String = commit.chars().take(7).collect();
    let n = files.len();
    let stays = if on.is_empty() { "its detached HEAD".to_string() } else { on.to_string() };
    Ok((format!("Committed {n} file{} to {made} ({sha}); your folder stays on {stays}.", if n == 1 { "" } else { "s" }), sha))
}

/// Remove `path` (a scratch file Cue made) here or on that machine; gone already is fine.
pub(crate) fn remove_file(machine: &str, path: &str) {
    if machine.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = crate::safe_git::on_machine(machine, &format!("rm -f {}", crate::safe_git::sh_quote(path)));
    }
}

/// A branch for teammate `name`'s commit that isn't taken (`taken`): crew/<name>, else crew/<name>-2, -3….
pub(super) fn free_branch(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let slug: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.trim_matches('-');
    let base = format!("crew/{}", if slug.is_empty() { "member" } else { slug });
    (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|b| !taken(b)).unwrap_or(base)
}

/// Why Commit won't go on `branch` (what `git symbolic-ref` says HEAD is): main and master are the main line, and a
/// detached HEAD is no branch at all. None: it's a branch of its own.
fn not_on(branch: &str) -> Option<String> {
    match branch {
        "" => Some("Not committed: its folder isn't on a branch (a detached HEAD). Make a branch and commit puts it on a branch of its own".into()),
        "main" | "master" => Some(format!("Not committed: its folder is on {branch}. Cue commits crew work only on a branch of its own: Make a branch and commit puts it on a new one")),
        _ => None,
    }
}

/// What a teammate changed, as git has it now, per repository its files are in: their diff and its size.
#[derive(Default)]
pub(super) struct Changes {
    repos: Vec<RepoChanges>,
    diff: String,
    added: u64,
    removed: u64,
    /// Its files in a repository git failed to read, as the stream gave them.
    pub(super) unread: Vec<String>,
    /// Its files in no git repository, as the stream gave them.
    outside: Vec<String>,
}

/// One repository's part of a teammate's changes.
struct RepoChanges {
    /// The repo's top folder.
    top: String,
    /// What its paths are shown under: "" in the teammate's own folder's repo, else the repo's folder name.
    label: String,
    /// Its files with changes, from the repo's top (in a worktree of its own, everything changed there).
    files: Vec<String>,
    /// Those of the teammate's files (as the stream gave them) git says changed.
    changed: Vec<String>,
    /// Its own worktree, read whole.
    whole: bool,
}

impl RepoChanges {
    /// What the repo is called when said: its label, else its folder name.
    fn name(&self) -> &str {
        if self.label.is_empty() {
            folder_name(&self.top)
        } else {
            &self.label
        }
    }
}

impl Changes {
    /// Every file with changes, as shown: from its repo's top in the teammate's own repo, else with the repo's
    /// folder name first ("other-repo/mac/ui/addon.js").
    pub(super) fn files(&self) -> Vec<String> {
        self.repos.iter().flat_map(|r| r.files.iter().map(move |f| if r.label.is_empty() { f.clone() } else { format!("{}/{f}", r.label) })).collect()
    }

    /// "2 files +140 −0".
    fn stat(&self) -> String {
        let n: usize = self.repos.iter().map(|r| r.files.len()).sum();
        if n == 0 {
            return String::new();
        }
        format!("{n} file{} +{} −{}", if n == 1 { "" } else { "s" }, self.added, self.removed)
    }
}

/// A teammate in a worktree of its own whose path is known.
fn has_worktree(t: &Teammate) -> bool {
    !t.worktree.is_empty() && t.worktree != "?"
}

/// A worktree of its own that no longer exists on this Mac (Claude Code removes one its agent changed nothing in):
/// nothing in it is its. Never asked of a machine (its folders aren't looked up from here).
pub(super) fn worktree_gone(machine: &str, t: &Teammate) -> bool {
    machine.is_empty() && has_worktree(t) && !std::path::Path::new(&t.worktree).is_dir()
}

/// The files git says changed in `t`'s own worktree (None: it has none, or git couldn't say).
fn worktree_files(machine: &str, lead_cwd: &str, t: &Teammate) -> Option<Vec<String>> {
    if !has_worktree(t) {
        return None;
    }
    status(machine, t.folder(lead_cwd), &[]).ok().map(|(files, _)| files)
}

/// What a teammate that just finished keeps from git's look at its changes (`c`; None when git couldn't say): their
/// size; in its own worktree, every file changed there; elsewhere, its files read off its shell commands that didn't
/// change after all (a command that failed, a file put back) let go.
fn finished_files(m: &mut Teammate, c: Option<&Changes>) {
    let Some(c) = c else {
        m.stat.clear();
        return;
    };
    m.stat = c.stat();
    if has_worktree(m) {
        add_files(m, c.repos.iter().filter(|r| r.whole).flat_map(|r| r.files.iter().cloned()), false);
    } else {
        // A file git couldn't read, or that's in no repository, stays: there's no telling.
        let changed = |f: &String| c.unread.contains(f) || c.outside.contains(f) || c.repos.iter().any(|r| r.changed.contains(f));
        let unchanged: Vec<String> = m.via_shell.iter().filter(|f| !changed(f)).cloned().collect();
        m.files.retain(|f| !unchanged.contains(f));
        m.via_shell.retain(|f| !unchanged.contains(f));
    }
}

/// An untracked folder with more files than this is a build's or a download's (a teammate's own `target-837/`, say),
/// not work: none of its files count (#876: one such folder put 15,785 files on a teammate, and every one of them
/// rode along in each state the window was sent, until Cue grew past its memory limit and quit).
const UNTRACKED_FOLDER_MOST: usize = 200;

/// What `git status` says changed in `dir` (under `only`, when given): every path, and the untracked ones. An
/// untracked folder counts file by file, unless it holds more than UNTRACKED_FOLDER_MOST files.
fn status(machine: &str, dir: &str, only: &[&str]) -> Result<(Vec<String>, Vec<String>), String> {
    let filters = crate::safe_git::no_repo_filters(machine, dir);
    let mut args: Vec<&str> = vec!["status", "--porcelain=v1", "-z", "--untracked-files=normal"];
    if !only.is_empty() {
        args.push("--");
        args.extend(only.iter().copied());
    }
    let (out, code) = crate::safe_git::run(machine, dir, &filters, &args)?;
    if code != 0 {
        return Err(format!("git couldn't read {dir}"));
    }
    let mut files: Vec<String> = vec![];
    let mut untracked: Vec<String> = vec![];
    let mut parts = out.split('\0').filter(|p| p.len() > 3);
    while let Some(p) = parts.next() {
        let (xy, path) = p.split_at(3);
        if xy.starts_with('R') || xy.starts_with('C') {
            parts.next(); // a rename's old path follows it
        }
        if xy.starts_with("??") && path.ends_with('/') {
            for f in untracked_in(machine, dir, &filters, path) {
                untracked.push(f.clone());
                files.push(f);
            }
            continue;
        }
        if xy.starts_with("??") {
            untracked.push(path.to_string());
        }
        files.push(path.to_string());
    }
    Ok((files, untracked))
}

/// The files in untracked folder `folder` (from the repository's top, as `git status` names it), from the top too;
/// none when it holds more than UNTRACKED_FOLDER_MOST, or git can't say.
fn untracked_in(machine: &str, dir: &str, filters: &[String], folder: &str) -> Vec<String> {
    let spec = format!(":(top,literal){folder}");
    let args = ["ls-files", "--others", "--exclude-standard", "--full-name", "-z", "--", spec.as_str()];
    let Ok((out, 0)) = crate::safe_git::run(machine, dir, filters, &args) else { return Vec::new() };
    let found: Vec<String> = out.split('\0').filter(|p| !p.is_empty()).take(UNTRACKED_FOLDER_MOST + 1).map(str::to_string).collect();
    if found.len() > UNTRACKED_FOLDER_MOST { Vec::new() } else { found }
}

/// The top folder of the git repository folder `dir` is in, None when it's in none. Here, the nearest folder of it
/// that exists is asked (a file's folder may be gone); on a machine, `dir` as it is (nothing there is looked up from
/// this Mac).
fn repo_top(machine: &str, dir: &str) -> Option<String> {
    let dir = if machine.is_empty() {
        let mut d = std::path::PathBuf::from(dir);
        while !d.is_dir() {
            d = d.parent()?.to_path_buf();
        }
        d.to_string_lossy().to_string()
    } else {
        dir.to_string()
    };
    let (out, code) = crate::safe_git::run(machine, &dir, &[], &["rev-parse", "--show-toplevel"]).ok()?;
    let top = out.trim();
    (code == 0 && !top.is_empty()).then(|| top.to_string())
}

/// One git repository some of a teammate's files are in (or none).
pub(super) struct Repo {
    /// Its top folder; "" for files in no git repository.
    pub(super) top: String,
    /// What its paths are shown under: "" in the teammate's own folder's repo, else the repo's folder name.
    label: String,
    /// The teammate's files in it, as the stream gave them (absolute, or relative to its folder).
    given: Vec<String>,
    /// The same, absolute: what git is handed, run in `top`.
    pub(super) paths: Vec<String>,
    /// Its own worktree, read whole: everything changed there is its (its files there aren't listed).
    whole: bool,
}

/// `t`'s files grouped by the git repository each is in: its own folder's repo first, then the others, then those in
/// none. `whole`: a teammate in a worktree of its own has that worktree read whole.
pub(super) fn repos(machine: &str, lead_cwd: &str, t: &Teammate, whole: bool) -> Vec<Repo> {
    let folder = t.folder(lead_cwd).trim_end_matches('/');
    let home = repo_top(machine, folder);
    // A gone worktree read whole would be the folder above it: its lead's.
    let whole = whole && !t.worktree.is_empty() && !worktree_gone(machine, t);
    let mut out: Vec<Repo> = vec![];
    if let Some(top) = home.as_ref().filter(|_| whole) {
        out.push(Repo { top: top.clone(), label: String::new(), given: vec![], paths: vec![], whole: true });
    }
    // Each folder asked once.
    let mut asked: Vec<(String, Option<String>)> = vec![];
    for f in &t.files {
        let inside = !f.starts_with('/');
        let abs = if inside { format!("{folder}/{f}") } else { f.clone() };
        let top = if inside {
            home.clone()
        } else {
            let parent = match abs.rsplit_once('/') {
                Some(("", _)) | None => "/".to_string(),
                Some((d, _)) => d.to_string(),
            };
            match asked.iter().find(|(d, _)| *d == parent) {
                Some((_, top)) => top.clone(),
                None => {
                    let top = repo_top(machine, &parent);
                    asked.push((parent, top.clone()));
                    top
                }
            }
        };
        if whole && top.is_some() && top == home {
            continue;
        }
        let top = top.unwrap_or_default();
        let i = match out.iter().position(|r| r.top == top && !r.whole) {
            Some(i) => i,
            None => {
                let mine = top.is_empty() || Some(&top) == home.as_ref();
                let label = if mine { String::new() } else { folder_name(&top).to_string() };
                out.push(Repo { top, label, given: vec![], paths: vec![], whole: false });
                out.len() - 1
            }
        };
        out[i].given.push(f.clone());
        out[i].paths.push(abs);
    }
    tell_apart(&mut out, home.as_deref());
    out.sort_by_key(|r| (r.top.is_empty(), !r.label.is_empty()));
    out
}

/// The last folder of `path` ("app" for /work/app).
fn folder_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// Two repos with the same folder name (two checkouts called "app"): each labelled one that shares its name with
/// another repo (its own folder's repo, `home`, too) gets its parent folder first ("work/app").
fn tell_apart(repos: &mut [Repo], home: Option<&str>) {
    let tops: Vec<String> = repos.iter().map(|r| r.top.clone()).filter(|t| !t.is_empty()).chain(home.map(str::to_string)).collect();
    for r in repos.iter_mut().filter(|r| !r.label.is_empty()) {
        if tops.iter().any(|t| *t != r.top && folder_name(t) == r.label) {
            let parent = r.top.trim_end_matches('/').rsplit_once('/').map_or("", |(p, _)| folder_name(p));
            r.label = format!("{parent}/{}", r.label);
        }
    }
}

/// `path` (absolute) from the top of the repo at `top`, when it's in it. A Mac's /tmp and /var are /private/tmp and
/// /private/var to git (the folder resolved), while a path may come as it was given.
fn from_top(top: &str, path: &str) -> Option<String> {
    let bare = |p: &str| p.strip_prefix("/private").filter(|r| r.starts_with('/')).unwrap_or(p).to_string();
    let (top, path) = (bare(top), bare(path));
    path.strip_prefix(top.trim_end_matches('/')).and_then(|r| r.strip_prefix('/')).map(str::to_string)
}

/// `t`'s changes now, per repository its files are in. Its files as the stream says them (its own edits), or, in a
/// worktree of its own, whatever changed there (its shell commands' changes too). New files count as all added. A
/// file in no repository is said so in the diff; an error only when git failed and nothing else could be said.
pub(super) fn changes(machine: &str, lead_cwd: &str, t: &Teammate) -> Result<Changes, String> {
    let mut c = Changes::default();
    if t.worktree.is_empty() && t.files.is_empty() {
        return Ok(c);
    }
    let mut failed: Option<String> = None;
    for r in repos(machine, lead_cwd, t, true) {
        if r.top.is_empty() {
            for f in &r.given {
                c.diff.push_str(&format!("{f}: not in a git repository\n"));
            }
            c.outside.extend(r.given);
            continue;
        }
        match repo_changes(machine, &r) {
            Ok((part, diff, added, removed)) => {
                c.diff.push_str(&diff);
                c.added += added;
                c.removed += removed;
                c.repos.push(part);
            }
            Err(e) => {
                c.diff.push_str(&format!("{}: {e}\n", if r.label.is_empty() { r.top.as_str() } else { r.label.as_str() }));
                c.unread.extend(r.given);
                failed = Some(e);
            }
        }
    }
    if let Some(e) = failed {
        if c.repos.is_empty() && c.outside.is_empty() {
            return Err(e);
        }
    }
    if c.diff.len() > DIFF_LIMIT {
        let mut cut = DIFF_LIMIT;
        while !c.diff.is_char_boundary(cut) {
            cut -= 1;
        }
        c.diff.truncate(cut);
        c.diff.push_str("\n… (cut here: the rest is in git)\n");
    }
    Ok(c)
}

/// One repo's part of a teammate's changes: what changed, its diff (paths under the repo's label when it has one),
/// lines added and removed.
fn repo_changes(machine: &str, r: &Repo) -> Result<(RepoChanges, String, u64, u64), String> {
    let dir = r.top.as_str();
    let filters = crate::safe_git::no_repo_filters(machine, dir);
    let git = |args: &[&str]| crate::safe_git::run(machine, dir, &filters, args);
    let only: Vec<&str> = r.paths.iter().map(String::as_str).collect();
    // What git says changed: under its files only, or anywhere in its own worktree.
    let (files, untracked) = status(machine, dir, if r.whole { &[] } else { &only })?;
    let tracked: Vec<&str> = files.iter().filter(|f| !untracked.contains(f)).map(String::as_str).collect();
    let prefixes = if r.label.is_empty() { vec![] } else { vec![format!("--src-prefix=a/{}/", r.label), format!("--dst-prefix=b/{}/", r.label)] };
    let prefixes: Vec<&str> = prefixes.iter().map(String::as_str).collect();
    let mut diff = String::new();
    let (mut added, mut removed) = (0, 0);
    if !tracked.is_empty() {
        let q = crate::safe_git::QUIET_DIFF;
        let args: Vec<&str> = ["diff", "HEAD"].into_iter().chain(q).chain(prefixes.iter().copied()).chain(["--"]).chain(tracked.iter().copied()).collect();
        diff.push_str(&git(&args)?.0);
        let args: Vec<&str> = ["diff", "HEAD", "--numstat", "--"].into_iter().chain(tracked.iter().copied()).collect();
        for l in git(&args)?.0.lines() {
            let mut w = l.split('\t');
            added += w.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
            removed += w.next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        }
    }
    for f in &untracked {
        let args: Vec<&str> = ["diff", "--no-index", "--no-color", "--no-ext-diff"].into_iter().chain(prefixes.iter().copied()).chain(["--", "/dev/null", f.as_str()]).collect();
        let (d, _) = git(&args)?;
        added += d.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).count() as u64;
        diff.push_str(&d);
    }
    // Which of its files (as given) changed: by path from the top, else by the end of the path.
    let changed = r
        .given
        .iter()
        .zip(&r.paths)
        .filter(|(_, abs)| match from_top(dir, abs) {
            Some(rel) => files.contains(&rel),
            None => files.iter().any(|g| abs.ends_with(&format!("/{g}"))),
        })
        .map(|(g, _)| g.clone())
        .collect();
    let part = RepoChanges { top: r.top.clone(), label: r.label.clone(), files, changed, whole: r.whole };
    Ok((part, diff, added, removed))
}

/// One file of a teammate's diff: its path (under its repo's label when it has one, as the diff shows it), lines
/// added and removed.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct FileStat {
    pub path: String,
    pub add: u64,
    pub del: u64,
}

/// A unified diff cut into its files, each with its numbers and its own text, in order. A file's path is its `+++ b/`
/// side, else (deleted) its `--- a/` side, else the `diff --git` line's; lines of anything that isn't a file's part (a
/// note Cue wrote into the diff) are left out.
pub(super) fn diff_files(diff: &str) -> Vec<(FileStat, String)> {
    let mut out: Vec<(FileStat, String)> = vec![];
    let mut cur: Option<(FileStat, String, bool)> = None;
    let side = |l: &str, p: &str| l.strip_prefix(p).map(|x| x.trim_end().to_string()).filter(|x| x != "/dev/null");
    for line in diff.split_inclusive('\n') {
        let l = line.trim_end_matches('\n');
        if l.starts_with("diff --git ") {
            if let Some((s, t, _)) = cur.take() {
                out.push((s, t));
            }
            let path = l.rsplit(" b/").next().unwrap_or("").to_string();
            cur = Some((FileStat { path, add: 0, del: 0 }, String::new(), false));
        }
        let Some((s, text, body)) = cur.as_mut() else { continue };
        text.push_str(line);
        if !*body {
            if let Some(p) = side(l, "+++ b/") {
                s.path = p;
            } else if let Some(p) = side(l, "--- a/") {
                s.path = p;
            }
            *body = l.starts_with("@@");
            continue;
        }
        if l.starts_with('+') {
            s.add += 1;
        } else if l.starts_with('-') {
            s.del += 1;
        }
    }
    if let Some((s, t, _)) = cur {
        out.push((s, t));
    }
    out
}

pub(super) fn first(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

