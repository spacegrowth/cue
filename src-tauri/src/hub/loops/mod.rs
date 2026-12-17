//! Loops (docs/cue-loops.md): a goal Cue drives a hosted Claude lead toward, round after round, until its check
//! passes. Mounted inside `crate::hub` so the runner reaches the hub's own state. The hub calls the hooks below; the
//! runner itself is runner.rs and the loop_*.rs beside it.

mod loop_acts;
mod loop_close;
mod loop_crew;
pub(crate) mod loop_checks;
mod loop_decisions;
pub(crate) mod loop_free;
mod loop_from_chat;
pub(crate) mod loop_jobs;
mod loop_ready;
pub(crate) mod loop_notes;
pub(crate) mod loop_oneway;
mod loop_outside;
pub(crate) mod loop_progress;
mod loop_owner;
mod loop_quiet;
mod loop_report;
pub(crate) mod loop_review;
mod loop_round;
mod loop_sched;
mod loop_spend;
mod loop_twice;
pub(crate) mod loop_watch;
#[cfg(test)]
mod loop_watch_cue;
mod runner;

pub(crate) use loop_decisions::Claim;
pub(crate) use runner::LoopTurn as TurnEnd;
#[cfg(test)]
pub(crate) use loop_owner::{turn_out, BEFORE_RESUME_MARK};

use super::Hub;

impl Hub {
    /// Once the hub is up and the hosted sessions cue-host kept are picked up: loops that were running carry on from
    /// the round they were in.
    pub(crate) fn loops_hub_up(&self) {
        self.loops_carry_on();
    }

    /// The watcher's tick (every second): the loops' clocks and their schedules, every half minute.
    pub(crate) fn loops_each_second(&self) {
        self.loops_tick_due();
    }

    /// One event of a hosted session's stream (after its team's own reading, before the hub's): a judgment call it (or
    /// a teammate) wrote down is kept on the loop it leads (loop_decisions.rs), and a note for the loop's next run too, a shell command that can't be undone
    /// stops that loop for you (loop_oneway.rs), and a write outside its folder goes on its run (loop_outside.rs), and what it runs in the background holds its round's
    /// check (loop_jobs.rs).
    pub(crate) fn loops_on_hosted(&self, origin: &crate::model::Origin, e: &crate::hosted::HostedEvent) {
        // A Pi or Codex loop's teammate, a crew member in a session of its own: its events are its lead's run's.
        if self.loop_member_sees(origin, e) {
            return;
        }
        match e {
            crate::hosted::HostedEvent::Said { text, agent } => {
                self.loop_said(&origin.session_id, text, agent.as_deref());
                // A note its lead leaves for the loop's next run (loop_notes.rs).
                self.loop_learned(&origin.session_id, text, agent.as_deref());
                // A run that only reports keeps each FOUND line as it's said (loop_report.rs).
                self.loop_found_said(&origin.session_id, text, agent.as_deref());
            }
            // A shell command that can't be undone from its loop's folder stops the loop for you (loop_oneway.rs).
            crate::hosted::HostedEvent::ToolCall { name, input, agent, .. } if name == "Bash" || name == "bash" => {
                if let Some(cmd) = input.get("command").and_then(|v| v.as_str()) {
                    self.loop_sees_command(&origin.session_id, cmd, agent.as_deref());
                }
            }
            // A message its lead took that Cue didn't send: you wrote to it, and that turn is yours (loop_owner.rs).
            crate::hosted::HostedEvent::Taken { text } => self.loop_taken(&origin.session_id, text),
            // What it still runs in the background: a round's check waits for it (loop_jobs.rs).
            crate::hosted::HostedEvent::Task { what, detail } if what == "background_tasks_changed" => self.loop_jobs_changed(&origin.session_id, detail),
            crate::hosted::HostedEvent::Exited { .. } => loop_jobs::gone(&origin.session_id),
            _ => {}
        }
        self.loop_sees(&origin.session_id, e);
    }

    /// Teammate `t` of lead `sid` went quiet with nothing running (hub/team/mod.rs, once a quiet stretch): a loop's
    /// teammate is the loop's to see to (loop_quiet.rs). Whether it took it.
    pub(crate) fn loops_mate_quiet(&self, sid: &str, t: &crate::sessions::team::Teammate) -> bool {
        self.loop_mate_quiet(sid, t)
    }

    /// A hosted session's turn ended (`how`): a loop it leads goes on from here (runner.rs).
    pub(crate) fn loops_turn_ended(&self, sid: &str, how: TurnEnd) {
        self.loop_turn_ended(sid, how);
    }

    /// Lead `sid` runs a loop now: its crew is the loop's to review (Cue's own review on finish leaves it be).
    pub(crate) fn leads_loop(&self, sid: &str) -> bool {
        crate::db::runs().iter().any(|r| r.live() && r.session_id == sid)
    }

    /// The last of lead `sid`'s teammates still at work has finished: a loop whose round waits on its teammates goes
    /// on to its check.
    pub(crate) fn loops_mates_done(&self, sid: &str) {
        self.loop_mates_done(sid);
    }

    /// The files a running loop in folder `cwd` is changing, each with who changes it, for a task dropped on a lead
    /// there (team/out.rs `hand_out_preview`).
    pub(crate) fn loops_touching(&self, cwd: &str) -> Vec<(String, String)> {
        let mut touched = vec![];
        for run in crate::db::runs().into_iter().filter(|r| r.active() && super::team_out::same_folder(&r.cwd, cwd)) {
            let changed = run.base.clone().and_then(|b| serde_json::from_value::<crate::changes::Base>(b).ok()).and_then(|b| crate::changes::since(&b)).or_else(|| run.changes.clone().and_then(|c| serde_json::from_value(c).ok()));
            for f in changed.map(|c: crate::changes::Changes| c.files).unwrap_or_default() {
                touched.push((f.path, format!("the loop “{}” is changing it", run.goal)));
            }
        }
        touched
    }
}

/// Loops' rules in the team skill every hosted Claude lead starts with (team/out.rs TEAM_SKILL), after its
/// first: in a loop, teammates work in the loop's own folder, where its check runs; asked for a loop, it drafts one as
/// a ```cue-loop block (loop_from_chat.rs).
macro_rules! team_rules {
    () => {
        "- In a loop Cue runs (your task says \"This is a loop Cue runs\"), leave `isolation` out: teammates work in the loop's own folder, where Cue runs its check, each on its own files.\n\
         - When the user asks for a loop, don't tell them what to type into New loop: write one fenced ```cue-loop block holding JSON {\"name\" (2 to 4 words a person would call it, like \"Chart-line corrections\"), \"summary\" (what it's for in one plain sentence, no paths or commands), \"plan\" (3 or 4 short plain steps; with decisions other than \"none\", the last says it asks before anything goes live), \"goal\" (the full instructions for the AI that runs it), \"done_when\" (plain words; goal and done_when required), \"project\", \"folder\" (where it runs), \"check\" (a shell command, or \"\"), \"decisions\" (\"one-way\" | \"every\" | \"none\"), \"report\" (true only when it should find and report problems to the Desk lead, not fix them), \"rounds\", \"time_min\", \"spend_usd\", \"agent\" (\"pi\" or \"codex\" only when the user asks for it to run on Pi or Codex), \"setup\": [{\"run\", \"in\", \"why\"}], and only when asked for it to repeat \"schedule\": {\"every\": \"daily\" | \"weekly\" | \"head\" (each time the folder's HEAD moves), \"at\": \"HH:MM\", \"day\": 0-6 for weekly}}; Cue shows it as a card with Start. Setup steps only for what must exist before its folder can (like `git worktree add`, from the project's local main, never origin's).\n"
    };
}
pub(crate) use team_rules;

#[cfg(test)]
mod tests {
    use crate::hub::team_out::TEAM_SKILL;

    #[test]
    fn only_a_loop_drops_the_worktree_from_the_team_skill() {
        // A plain team: each teammate in a worktree of its own. A loop: in the loop's folder, where its check runs;
        // the loop's first message (runner.rs) carries the words the skill keys on.
        assert!(TEAM_SKILL.contains("`run_in_background: true` and `isolation: \"worktree\"`"));
        assert!(TEAM_SKILL.contains("(your task says \"This is a loop Cue runs\"), leave `isolation` out"));
        // Right after the first rule, as it always was.
        let rules: Vec<&str> = TEAM_SKILL.lines().filter(|l| l.starts_with("- ")).collect();
        assert!(rules[1].starts_with("- In a loop Cue runs"), "{rules:?}");
        // Asked for a loop, the lead drafts one as a block Cue draws as a card (loop_from_chat.rs).
        assert!(rules[2].starts_with("- When the user asks for a loop") && rules[2].contains("```cue-loop"), "{rules:?}");
    }
}
