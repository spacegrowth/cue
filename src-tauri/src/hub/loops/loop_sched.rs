//! Loops beyond one Start (docs/cue-loops.md §2, §4.4, L5): recurring loops on Cue's own scheduler, and a
//! loop drafted from a hosted chat or from a lead's team ("Make this a loop").
//!
//! The scheduler runs on the loops' tick and once at launch. A loop runs once (at a time), daily, weekly, or when
//! its folder's HEAD changes; each run starts its own hosted session. A run that's still going (running, paused, or
//! stopped on a question for you) holds the next one back: runs of one loop never overlap. A result waiting for your
//! review doesn't: the next run goes ahead and the window counts the results waiting. A time missed while Cue was closed
//! runs at the next launch, once.

use crate::hub::*;
use crate::db::{self, Loop, Mate, Schedule};

impl Hub {
    /// Each scheduled loop that's due, and has no open run, started. Whether any was.
    pub(crate) fn loops_schedule(&self, now: u64) -> bool {
        // One pass at a time (the tick and Cue's launch can meet): a second finds the first's marks, or does nothing.
        let Some(_pass) = super::loop_decisions::Claim::take("schedule".into()) else { return false };
        let runs = db::runs();
        let mut started = false;
        for mut l in db::loops().into_iter().filter(|l| l.more.closed_ms == 0) {
            let Some(s) = l.more.schedule.clone().filter(|s| !s.paused && !s.every.is_empty()) else { continue };
            let open = runs.iter().any(|r| r.loop_id == l.id && r.holds_next());
            // Read from the repo's files, no git process: this runs on the watcher's tick.
            let head = if s.every == "head" { crate::changes::loops::head_fast(&l.more.cwd) } else { String::new() };
            let due = match s.every.as_str() {
                "head" if l.more.seen_head.is_empty() => {
                    // The HEAD it starts from: a change from here on runs it.
                    l.more.seen_head = head.clone();
                    db::save_loop(&l);
                    false
                }
                "head" => !head.is_empty() && head != l.more.seen_head,
                _ => next_due(&s, l.more.fired_ms.max(l.created_ms)).is_some_and(|t| t <= now),
            };
            if !due || open {
                continue;
            }
            l.more.fired_ms = now;
            if s.every == "head" {
                l.more.seen_head = head;
            }
            db::save_loop(&l);
            let (id, cwd) = (l.id.clone(), l.more.cwd.clone());
            self.later(0, move |h| h.loop_sched_start(h, &id, &cwd));
            started = true;
        }
        started
    }

    /// The folders of the sessions Cue has in hand (live, parked, ended while it ran), for finding a loop's folder
    /// (ipc/loop_folder.rs): each with its machine, project, and when it was last seen.
    pub(crate) fn loop_known_folders(&self) -> Vec<crate::ipc::Seen> {
        self.read(|st| {
            let seen = |s: &crate::sessions::Session, at: u64| crate::ipc::Seen { cwd: s.origin.cwd.clone(), machine: s.origin.machine.clone(), project: s.project.clone(), at_ms: at };
            let mut out: Vec<crate::ipc::Seen> = st.sessions.all().iter().map(|s| seen(s, s.since_ms)).collect();
            out.extend(st.parked.iter().map(|p| seen(&p.session, p.parked_ms)));
            out.extend(st.ended.iter().map(|(at, s)| seen(s, *at)));
            out
        })
    }

    /// Let tonight's run go, on a run that waits on you: its loop's next scheduled run starts at its time anyway (one
    /// due meanwhile, at the next tick), this one still waiting for your answer.
    pub(super) fn loop_let_next(&self, run: db::Run) -> Result<String, String> {
        if !run.waits_on_you() {
            return Err("only a run that waits on you holds the next back".into());
        }
        let scheduled = db::loops().into_iter().find(|l| l.id == run.loop_id).and_then(|l| l.more.schedule).is_some_and(|s| !s.paused && !s.every.is_empty());
        if !scheduled {
            return Err("its loop has no next run scheduled".into());
        }
        db::update_run(&run.id, |r| r.lets_next = true);
        Ok("Its next run goes at its time".to_string())
    }

    /// A scheduled run of loop `id` started, in a new hosted session in `cwd`.
    fn loop_sched_start(&self, me: &Arc<Hub>, id: &str, cwd: &str) {
        // Its start handed in twice (or after a run of it began another way): runs of one loop never overlap.
        if db::runs().iter().any(|r| r.loop_id == id && r.holds_next()) {
            return;
        }
        match crate::ipc::start_loop_fresh(me, id, cwd) {
            Ok(mut run) => {
                run.scheduled = true;
                db::save_run(&run);
                self.loops_changed();
            }
            Err(e) => {
                eprintln!("cue: scheduled loop {id} couldn't start: {e}");
                self.notify_about(&format!("loop-sched:{id}"), "A scheduled loop couldn't start", &e);
            }
        }
    }

    /// "Make this a loop" on hosted session `sid`: a loop drafted from its conversation (the goal from your last
    /// message, the check from a test command it ran, else one its folder has, the scope from the files it changed),
    /// and from its team when it leads one (each teammate still open a step, owning its files). Each line says where
    /// it came from. Not saved: New loop opens with it, and nothing starts until you press Start.
    pub(crate) fn loop_draft(&self, sid: &str) -> Result<Loop, String> {
        let o = self.hosted_origin(sid).filter(|o| crate::ipc::LEADS.contains(&o.harness.as_str())).ok_or("Make this a loop works in a Claude Code, Pi or Codex session that runs in Cue")?;
        if !o.machine.is_empty() {
            return Err("loops run on this Mac for now: this session is on a machine".into());
        }
        let project = self.read(|st| st.sessions.all().into_iter().find(|s| s.origin.session_id == sid).map(|s| s.project)).unwrap_or_default();
        let seen = read_chat(&o.transcript_path, &o.cwd);
        let mut l = Loop { project, session_id: Some(sid.to_string()), max_rounds: db::DEFAULT_ROUNDS, on_green: "wait".into(), ..Default::default() };
        l.more.cwd = o.cwd.clone();
        // A Pi chat's loop runs on Pi, a Codex chat's on Codex, its later runs' new sessions too (#1683, #1713).
        if o.harness != "claude" {
            l.more.agent = o.harness.clone();
        }
        // A Codex reports no cost: its loop stops on rounds and time, not spend (#1713, ipc::CODEX_NO_SPEND).
        if o.harness == "codex" {
            l.more.spend_usd = 0.0;
        }
        if let Some((goal, at)) = seen.goal {
            l.goal = goal;
            l.more.sources.insert("goal".into(), format!("your message at {}", hhmm(at)));
        }
        if let Some((cmd, at)) = seen.check {
            l.check_cmd = cmd;
            l.more.sources.insert("check".into(), format!("seen run in this chat at {}", hhmm(at)));
        } else if let Some((cmd, from)) = crate::ipc::checks_in(std::path::Path::new(&o.cwd)).into_iter().next() {
            l.check_cmd = cmd;
            l.more.sources.insert("check".into(), format!("this folder's {from}"));
        }
        let mut scope = seen.files;
        let team = self.read(|st| st.sessions.team(sid));
        let open: Vec<_> = team.iter().filter(|t| !matches!(t.state.as_str(), "committed" | "aside" | "reviewed")).collect();
        // Teammates only for a loop on Claude Code: a Pi or Codex runs none (ipc `mates_refused`, #1713).
        if !open.is_empty() && crate::ipc::mates_refused(&l.more.agent, &[Mate::default()]).is_none() {
            l.more.mates = open.iter().map(|t| Mate { name: t.name.clone(), what: t.what.clone(), files: t.files.clone() }).collect();
            l.more.sources.insert("mates".into(), "the team now".into());
            let kept: Vec<String> = team.iter().filter(|t| matches!(t.state.as_str(), "committed" | "reviewed")).map(|t| t.name.clone()).collect();
            if !kept.is_empty() {
                l.more.sources.insert("keep".into(), format!("{} done and reviewed: kept, not redone", kept.join(", ")));
            }
            for t in &team {
                scope.extend(t.files.iter().cloned());
            }
        }
        scope.sort();
        scope.dedup();
        if !scope.is_empty() {
            l.more.sources.insert("scope".into(), if open.is_empty() { "files this chat changed".into() } else { "files the team touched".into() });
            l.more.scope = scope;
        }
        l.more.sources.insert("reviewer".into(), "the lead's model".into());
        l.more.sources.insert("stops".into(), "your defaults".into());
        Ok(l)
    }
}

/// When a schedule next runs after `after` (ms): None for one that won't again ("once" already past it).
pub(crate) fn next_due(s: &Schedule, after: u64) -> Option<u64> {
    match s.every.as_str() {
        "once" => (s.at_ms > after).then_some(s.at_ms),
        "daily" | "weekly" => {
            let secs = after / 1000;
            for add in 0..=8 {
                let mut tm = crate::logs::usage::local_tm(secs);
                tm.tm_mday += add;
                tm.tm_hour = (s.at_min / 60) as i32;
                tm.tm_min = (s.at_min % 60) as i32;
                tm.tm_sec = 0;
                let t = crate::logs::usage::to_epoch(&mut tm)? * 1000;
                let wday_ok = s.every == "daily" || crate::logs::usage::local_tm(t / 1000).tm_wday as u32 == s.day % 7;
                if t > after && wday_ok {
                    return Some(t);
                }
            }
            None
        }
        _ => None,
    }
}

/// What a chat's transcript says a loop could be: your last message, the last test command it ran, the files it changed.
#[derive(Default)]
struct Seen {
    goal: Option<(String, u64)>,
    check: Option<(String, u64)>,
    files: Vec<String>,
}

/// Commands that look like a test run.
fn testish(cmd: &str) -> bool {
    let c = cmd.trim();
    ["cargo test", "npm test", "npm run test", "pnpm test", "yarn test", "pytest", "go test", "npx jest", "npx vitest", "make test", "make check", "tests/run.sh", "bun test"].iter().any(|t| c.starts_with(t) || c.contains(&format!("&& {t}")))
}

/// The chat's log read in Claude Code's shape, whoever wrote it: a Pi log or a Codex rollout (#1713) is put in that
/// shape by steps' `shaped_lines`, so a Codex chat's messages, commands and patches are seen as a Claude chat's are.
fn read_chat(path: &str, cwd: &str) -> Seen {
    let mut seen = Seen::default();
    let Ok(text) = std::fs::read_to_string(path) else { return seen };
    for v in crate::logs::steps::shaped_lines(path, &text) {
        let at = v["timestamp"].as_str().and_then(crate::logs::transcript::iso_ms).unwrap_or(0);
        match v["type"].as_str() {
            Some("user") => {
                if let Some(t) = v.pointer("/message/content").and_then(Value::as_str) {
                    let first = t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                    let cue_said = first.starts_with('<') || first.starts_with("Round ") || first.contains("This is a loop Cue runs") || first.starts_with("Cue restarted");
                    if !first.is_empty() && !cue_said {
                        seen.goal = Some((first.chars().take(160).collect(), at));
                    }
                }
            }
            Some("assistant") => {
                for b in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten().filter(|b| b["type"] == "tool_use") {
                    match b["name"].as_str() {
                        Some("Bash") => {
                            if let Some(cmd) = b.pointer("/input/command").and_then(Value::as_str).filter(|c| testish(c)) {
                                seen.check = Some((cmd.lines().next().unwrap_or(cmd).trim().to_string(), at));
                            }
                        }
                        Some("Edit" | "Write" | "MultiEdit" | "NotebookEdit") => {
                            if let Some(p) = b.pointer("/input/file_path").and_then(Value::as_str) {
                                let rel = p.strip_prefix(cwd).map(|r| r.trim_start_matches('/')).unwrap_or(p);
                                seen.files.push(rel.to_string());
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    seen
}

fn hhmm(ms: u64) -> String {
    if ms == 0 {
        return "earlier".into();
    }
    let tm = crate::logs::usage::local_tm(ms / 1000);
    format!("{}:{:02}", tm.tm_hour, tm.tm_min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_daily_schedule_is_due_at_its_time_after_the_last_run_and_once_only_once() {
        let s = Schedule { every: "daily".into(), at_min: 2 * 60, ..Default::default() };
        let after = 1_794_000_000_000;
        let t = next_due(&s, after).unwrap();
        assert!(t > after && t - after <= 25 * 3600 * 1000, "{t}");
        assert_eq!(crate::logs::usage::local_tm(t / 1000).tm_hour, 2);
        assert!(next_due(&s, t).unwrap() > t, "the next one is the day after");
        let w = Schedule { every: "weekly".into(), at_min: 9 * 60, day: 1, ..Default::default() };
        assert_eq!(crate::logs::usage::local_tm(next_due(&w, after).unwrap() / 1000).tm_wday, 1);
        let once = Schedule { every: "once".into(), at_ms: after + 5, ..Default::default() };
        assert_eq!(next_due(&once, after), Some(after + 5));
        assert_eq!(next_due(&once, after + 5), None);
    }

    #[test]
    fn a_codex_chat_is_read_for_its_goal_check_and_files_as_a_claude_chat_is() {
        use serde_json::json;
        let dir = std::env::temp_dir().join(format!("cue-loop-codex-chat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rollout.jsonl");
        let ts = "2026-12-16T10:00:00.000Z";
        let lines = [
            json!({ "timestamp": ts, "type": "session_meta", "payload": { "id": "c1", "cwd": "/proj" } }),
            json!({ "timestamp": ts, "type": "event_msg", "payload": { "type": "user_message", "message": "Make the chart lines line up" } }),
            json!({ "timestamp": ts, "type": "response_item", "payload": { "type": "function_call", "name": "exec_command", "call_id": "a", "arguments": json!({ "cmd": "cargo test --lib chart" }).to_string() } }),
            json!({ "timestamp": ts, "type": "response_item", "payload": { "type": "custom_tool_call", "name": "apply_patch", "call_id": "b", "input": "*** Begin Patch\n*** Update File: /proj/src/chart.rs\n@@\n-a\n+b\n*** End Patch" } }),
        ];
        std::fs::write(&path, lines.iter().map(|l| l.to_string() + "\n").collect::<String>()).unwrap();
        let seen = read_chat(path.to_str().unwrap(), "/proj");
        assert_eq!(seen.goal.map(|g| g.0).as_deref(), Some("Make the chart lines line up"));
        assert_eq!(seen.check.map(|c| c.0).as_deref(), Some("cargo test --lib chart"));
        assert_eq!(seen.files, ["src/chart.rs"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_commands_are_told_from_others() {
        assert!(testish("cargo test --lib") && testish("cd x && npm test") && testish("pytest -q"));
        assert!(!testish("cargo build") && !testish("git status"));
    }
}
