//! A loop lead's background jobs (docs/cue-loops.md): a long command it started with `run_in_background`, a
//! Monitor, a background agent. Claude Code lists what still runs in each `background_tasks_changed` it reports; the
//! last list per lead is kept here, in memory. A round whose lead ends its turn while one still runs ("I'll pick up
//! when it finishes") isn't done: its check waits. Claude Code wakes the lead when the job finishes, and the end of
//! that turn is the round's (hub/loops/runner.rs), as with teammates. Should no turn come, the check runs anyway a little
//! after the last job ends.

use crate::db;
use crate::hub::*;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;

/// One job still running.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Job {
    /// Claude Code's kind: "local_bash", "local_agent", …
    pub kind: String,
    /// Its own words for it.
    pub what: String,
}

/// Per lead: the jobs its last `background_tasks_changed` listed (none kept for a lead with none).
static JOBS: Mutex<Option<HashMap<String, Vec<Job>>>> = Mutex::new(None);

/// How long after its last job ends a round still waiting goes to its check without the lead's turn.
pub(crate) const WAKE_GRACE_MS: u64 = 90_000;

/// Lead `sid`'s list from a `background_tasks_changed` (`detail`): kept. Whether it ran some and runs none now.
fn seen(sid: &str, detail: &Value) -> bool {
    let jobs: Vec<Job> = detail
        .get("tasks")
        .and_then(Value::as_array)
        .map(|ts| {
            ts.iter()
                .map(|t| Job {
                    kind: t.get("task_type").and_then(Value::as_str).unwrap_or_default().to_string(),
                    what: t.get("description").and_then(Value::as_str).unwrap_or_default().trim().to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut all = crate::locking::lock(&JOBS, "loop leads' jobs");
    let map = all.get_or_insert_with(HashMap::new);
    let had = map.get(sid).is_some_and(|j| !j.is_empty());
    if jobs.is_empty() {
        map.remove(sid);
    } else {
        map.insert(sid.to_string(), jobs);
    }
    had && !map.contains_key(sid)
}

/// Lead `sid`'s process ended: its jobs ended with it.
pub(super) fn gone(sid: &str) {
    let mut all = crate::locking::lock(&JOBS, "loop leads' jobs");
    if let Some(map) = all.as_mut() {
        map.remove(sid);
    }
}

/// The jobs lead `sid` still runs. A background agent counts unless the run has named teammates (those it waits for
/// by name, hub/loops/runner.rs `loop_mates_working`).
pub(super) fn running(sid: &str, with_agents: bool) -> Vec<Job> {
    let all = crate::locking::lock(&JOBS, "loop leads' jobs");
    let jobs = all.as_ref().and_then(|m| m.get(sid)).cloned().unwrap_or_default();
    drop(all);
    jobs.into_iter().filter(|j| with_agents || j.kind != "local_agent").collect()
}

/// What a round waits for, in words: its teammates by name, then its lead's jobs.
pub(super) fn waiting_for(mates: &[String], jobs: &[Job]) -> Option<String> {
    let mut parts: Vec<String> = mates.to_vec();
    match jobs {
        [] => {}
        [one] if !one.what.is_empty() => parts.push(format!("its background job “{}”", one.what)),
        [_] => parts.push("its background job".into()),
        more => parts.push(format!("its {} background jobs", more.len())),
    }
    (!parts.is_empty()).then(|| format!("waiting for {}", parts.join(", ")))
}

impl Hub {
    /// Lead `sid` reported what it runs in the background (`detail`). A round waiting on its jobs says what's left;
    /// once none is left, it waits for the lead's turn (Claude Code wakes it), or goes to its check without one.
    pub(super) fn loop_jobs_changed(&self, sid: &str, detail: &Value) {
        let ended = seen(sid, detail);
        let Some(mut run) = db::runs().into_iter().find(|r| r.session_id == sid && r.status == "working" && r.step.starts_with("waiting for")) else { return };
        let mates = self.loop_mates_working(&run);
        let jobs = running(sid, run.mates.is_empty());
        run.step = waiting_for(&mates, &jobs).unwrap_or_else(|| "its background work is done; the lead is wrapping up".into());
        self.loop_save(&run);
        self.loops_changed();
        if ended && mates.is_empty() && jobs.is_empty() {
            let (id, round, step) = (run.id.clone(), run.round, run.step.clone());
            self.later(WAKE_GRACE_MS, move |h| h.loop_jobs_no_wake(&id, round, &step));
        }
    }

    /// Its jobs ended a while ago and its lead took no turn since: the round goes to its check.
    pub(super) fn loop_jobs_no_wake(&self, id: &str, round: u32, step: &str) {
        let Some(run) = db::run(id) else { return };
        if run.status != "working" || run.round != round || run.step != step || self.loop_lead_busy(&run) {
            return;
        }
        if !self.loop_mates_working(&run).is_empty() || !running(&run.session_id, run.mates.is_empty()).is_empty() {
            return;
        }
        self.loop_to_check(run);
        self.loops_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_a_round_waits_for_reads_plainly() {
        let job = |w: &str| Job { kind: "local_bash".into(), what: w.into() };
        assert_eq!(waiting_for(&[], &[]), None);
        assert_eq!(waiting_for(&["alpha".into()], &[]).unwrap(), "waiting for alpha");
        assert_eq!(waiting_for(&[], &[job("Run the sector backtest")]).unwrap(), "waiting for its background job “Run the sector backtest”");
        assert_eq!(waiting_for(&["alpha".into()], &[job("a"), job("b")]).unwrap(), "waiting for alpha, its 2 background jobs");
    }

    #[test]
    fn the_last_list_is_kept_and_agents_count_only_without_named_teammates() {
        let sid = "jobs-test-lead";
        assert!(!seen(sid, &json!({ "tasks": [{ "task_type": "local_bash", "description": "Run it" }, { "task_type": "local_agent", "description": "Helper" }] })));
        assert_eq!(running(sid, true).len(), 2);
        assert_eq!(running(sid, false), [Job { kind: "local_bash".into(), what: "Run it".into() }]);
        assert!(seen(sid, &json!({ "tasks": [] })), "it ran some and runs none now");
        assert!(running(sid, true).is_empty());
        assert!(!seen(sid, &json!({ "tasks": [] })));
    }
}
