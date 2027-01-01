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

/// The quiet background agents a session was last told about (#2125), kept on its record so it's told once a quiet
/// spell, through its own turns (the notice wakes it) and a restart.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Told {
    /// When the last of them had been heard of, as told: one heard of since is quiet anew.
    #[serde(default)]
    pub heard_ms: u64,
    /// How many notices it has had about its quiet agents (the gaps grow with it).
    #[serde(default)]
    pub times: u32,
    /// Which agents, by id (never by description: two can share one).
    #[serde(default)]
    pub ids: Vec<String>,
    /// It has taken a turn since (the notice woke it): those agents, still silent, aren't waited on any more.
    #[serde(default)]
    pub answered: bool,
}

impl Told {
    pub fn is_empty(&self) -> bool {
        self.times == 0
    }

    /// Agent `id`, last heard of at `heard`, is let go: told about, answered, and silent since.
    pub fn lets_go(&self, id: &str, heard: u64) -> bool {
        self.answered && heard <= self.heard_ms && self.ids.iter().any(|i| i == id)
    }

    /// Whether agents `ids`, quiet since `heard`, are worth a notice now, `quiet_for` ms on: not the spell it was told
    /// of, and the gap grown enough for those told of before (one never told of, a replacement say, is new: at once).
    pub fn tells(&self, ids: &[String], heard: u64, quiet_for: u64) -> bool {
        let again = ids.iter().any(|id| self.ids.contains(id));
        heard > self.heard_ms && worth_telling(quiet_for, if again { self.times } else { 0 })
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
        let told = Told { heard_ms: 100, times: 1, ids: vec!["a1".into()], answered: false };
        let a1 = ["a1".to_string()];
        assert!(!told.tells(&a1, 100, 10 * QUIET_MS), "the spell it was told of");
        assert!(!told.tells(&a1, 101, QUIET_MS) && told.tells(&a1, 101, 2 * QUIET_MS), "heard of since, and quiet twice as long");
        assert!(told.tells(&["a3".to_string()], 101, QUIET_MS), "a replacement is new");
        assert!(!told.lets_go("a1", 100), "not answered yet");
        let answered = Told { answered: true, ..told };
        assert!(answered.lets_go("a1", 100) && !answered.lets_go("a1", 101) && !answered.lets_go("a2", 50), "by id, silent since");
    }
}
