//! A teammate or background agent gone quiet: no line from it for QUIET_MS. What its last line was says which
//! of three it is, so Cue acts once and calmly rather than only showing "quiet":
//! - its own words (a summary, an answer): it finished and lingers in the list; it's done.
//! - a tool call with no result yet: a long run (a test suite, a build); it's left to it ("running … for 12m").
//! - a tool's result, and nothing after: stuck; its lead is nudged once for that quiet stretch (hub/team/mod.rs).

/// No line for this long: quiet, and judged by its last line. The one threshold, for teams, background agents and
/// the add-on alike. A debug build can set it shorter with CUE_TEST_QUIET_MS (the real-CLI tests: a minute, not 15).
pub const QUIET_MS: u64 = 15 * 60_000;

/// The threshold in force: QUIET_MS, or (debug builds only) CUE_TEST_QUIET_MS.
pub fn quiet_ms() -> u64 {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("CUE_TEST_QUIET_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|ms| *ms > 0) {
        return ms;
    }
    QUIET_MS
}

/// What a teammate's or agent's last line was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    /// Its own words.
    Said,
    /// A tool call, its result not in yet.
    Call,
    /// A tool's result (or its start): it was to go on from there.
    Result,
}

impl Last {
    /// As a teammate keeps it ("said", "call", "result"; anything else: a result).
    pub fn from_word(w: &str) -> Last {
        match w {
            "said" => Last::Said,
            "call" => Last::Call,
            _ => Last::Result,
        }
    }
}

/// Where a quiet one stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// Lines came within the threshold.
    Active,
    /// Its last line was its own words: it finished, and only lingers.
    Finished,
    /// A tool call is open: a long run, left to it.
    Tool,
    /// Nothing open and nothing said: stuck.
    Stuck,
}

impl Quiet {
    /// As the window reads it: "" (active), "done", "tool", "stuck".
    pub fn word(self) -> &'static str {
        match self {
            Quiet::Active => "",
            Quiet::Finished => "done",
            Quiet::Tool => "tool",
            Quiet::Stuck => "stuck",
        }
    }
}

/// One at work whose last line was `last`, `silent` ms ago (only time its machine was awake, slept.rs).
pub fn judge(last: Last, silent: u64) -> Quiet {
    if silent < quiet_ms() {
        return Quiet::Active;
    }
    match last {
        Last::Said => Quiet::Finished,
        Last::Call => Quiet::Tool,
        Last::Result => Quiet::Stuck,
    }
}

/// What a notice about a quiet helper ends on (#2125): it wakes its session, which needn't answer Cue.
pub const NO_REPLY: &str = "No reply needed.";

/// Worth a notice about a helper judged stuck, quiet for `quiet_for` ms, after `times` notices before about it: the
/// first at once, then a quiet spell twice the threshold, then four times, and so on (#2125: a helper that writes
/// again and goes quiet anew is told of once more, with growing gaps, never once a minute).
pub fn worth_telling(quiet_for: u64, times: u32) -> bool {
    times == 0 || quiet_for >= quiet_ms() << times.min(6)
}

/// The quiet background agents a session was told about (#2125), one by one, kept on its record so each is told of once
/// a quiet spell, through its own turns (the notice wakes it) and a restart. Per agent, never per session: told about a
/// first, a second gone quiet later is news of its own, and the first isn't named again (#2128's long test).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Told {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<ToldOf>,
}

/// One agent a session was told looks stuck: by its id (never its description: two can share one).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ToldOf {
    pub id: String,
    /// When it had last been heard of, as told: heard of since, it's quiet anew.
    #[serde(default)]
    pub heard_ms: u64,
    /// How many notices named it (the gaps grow with it).
    #[serde(default)]
    pub times: u32,
    /// Its session has taken a turn since (the notice woke it): still silent, it isn't waited on any more.
    #[serde(default)]
    pub answered: bool,
}

/// Agents remembered per session: the oldest told go first.
const TOLD_KEPT: usize = 24;

impl Told {
    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    fn of(&self, id: &str) -> Option<&ToldOf> {
        self.agents.iter().find(|a| a.id == id)
    }

    /// Agent `id`, last heard of at `heard`, is let go: told about, answered, and silent since.
    pub fn lets_go(&self, id: &str, heard: u64) -> bool {
        self.of(id).is_some_and(|a| a.answered && heard <= a.heard_ms)
    }

    /// Whether agent `id`, quiet since `heard` (`quiet_for` ms), is news now: never told of, or quiet anew since and
    /// for long enough after the notices that named it before.
    pub fn tells(&self, id: &str, heard: u64, quiet_for: u64) -> bool {
        match self.of(id) {
            None => worth_telling(quiet_for, 0),
            Some(a) => heard > a.heard_ms && worth_telling(quiet_for, a.times),
        }
    }

    /// Agent `id`, last heard of at `heard`, named in a notice just now.
    pub fn told(&mut self, id: &str, heard: u64) {
        let times = self.of(id).map_or(0, |a| a.times) + 1;
        self.agents.retain(|a| a.id != id);
        self.agents.push(ToldOf { id: id.to_string(), heard_ms: heard, times, answered: false });
        let over = self.agents.len().saturating_sub(TOLD_KEPT);
        self.agents.drain(..over);
    }

    /// Its session took a turn: each agent told of so far has been seen to.
    pub fn answered(&mut self) {
        for a in &mut self.agents {
            a.answered = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_is_judged_by_its_last_line_once_the_threshold_is_past() {
        for last in [Last::Said, Last::Call, Last::Result] {
            assert_eq!(judge(last, QUIET_MS - 1), Quiet::Active, "{last:?}: not quiet yet");
        }
        assert_eq!(judge(Last::Said, QUIET_MS), Quiet::Finished);
        assert_eq!(judge(Last::Call, QUIET_MS), Quiet::Tool);
        assert_eq!(judge(Last::Result, QUIET_MS), Quiet::Stuck);
        assert_eq!((Last::from_word("said"), Last::from_word("call"), Last::from_word("")), (Last::Said, Last::Call, Last::Result));
    }

    #[test]
    fn a_quiet_helper_is_told_of_once_a_spell_with_growing_gaps_and_let_go_once_answered() {
        assert!(worth_telling(QUIET_MS, 0));
        assert!(!worth_telling(2 * QUIET_MS - 1, 1) && worth_telling(2 * QUIET_MS, 1));
        assert!(!worth_telling(4 * QUIET_MS - 1, 2) && worth_telling(4 * QUIET_MS, 2));
        let mut told = Told::default();
        assert!(told.tells("a1", 100, QUIET_MS), "never told of: news");
        told.told("a1", 100);
        assert!(!told.tells("a1", 100, 10 * QUIET_MS), "the spell it was told of");
        assert!(!told.tells("a1", 101, QUIET_MS) && told.tells("a1", 101, 2 * QUIET_MS), "heard of since, and quiet twice as long");
        assert!(told.tells("a3", 101, QUIET_MS), "another agent is news of its own");
        assert!(!told.lets_go("a1", 100), "not answered yet");
        told.answered();
        assert!(told.lets_go("a1", 100) && !told.lets_go("a1", 101) && !told.lets_go("a2", 50), "by id, silent since");
        told.told("a2", 200);
        assert!(told.lets_go("a1", 100) && !told.lets_go("a2", 200), "a new notice leaves what was answered answered");
    }
}
