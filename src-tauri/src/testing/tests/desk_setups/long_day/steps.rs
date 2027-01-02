//! The long day's steps: what can happen on a Desk, one at a time, as a day is written down ("file 1; done 1; restart").
//! A step names the item, or the session holding it, by the order you asked for it, never by what Cue called it, so a
//! day with steps taken out still means the same items.

use std::fmt;

/// One kind of step: how a day writes it, how often it's picked, and whether it's about an item.
pub(super) struct Kind {
    pub(super) what: What,
    pub(super) name: &'static str,
    pub(super) weight: usize,
    pub(super) item: bool,
}

macro_rules! kinds {
    ($($(#[$doc:meta])* $what:ident $name:literal $weight:literal $item:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(super) enum What { $($(#[$doc])* $what,)* }
        pub(super) const KINDS: &[Kind] = &[$(Kind { what: What::$what, name: $name, weight: $weight, item: $item },)*];
    };
}

kinds! {
    /// You ask the lead for something new in its chat; it files it and hands it to a new session (`with` odd: after
    /// the newest item still open).
    File "file" 14 false,
    /// You ask for two things in one message.
    Two "two" 3 false,
    /// You add an item on the Desk yourself; its lead hands it out.
    Add "add" 3 false,
    /// You ask for an item you asked for before, again.
    Again "again" 2 true,
    /// Its session changes its file and goes on.
    Write "write" 6 true,
    /// Its session changes a file (`with` a fourth of the time the one every item shares) and says it's done.
    Done "done" 18 true,
    /// It says it's done with work the project's own check fails (`with` even), or with nothing changed.
    Bad "bad" 2 true,
    /// Its session's turn ends on a question for you.
    Ask "ask" 5 true,
    /// You answer it on the item's page.
    Answer "answer" 9 true,
    /// Its session needs your permission for a command.
    Permit "permit" 3 true,
    /// You allow it, or don't (`with` odd).
    Allow "allow" 8 true,
    /// You write in its session's own chat.
    Talk "talk" 4 true,
    /// You write in the lead's chat and it asks you something back.
    LeadAsk "lead-ask" 2 false,
    /// You answer the lead's question.
    LeadAnswer "lead-answer" 6 false,
    /// You send a finished item back.
    Back "back" 4 true,
    /// Looks right.
    Right "right" 10 true,
    /// You undo your Looks right.
    Undo "undo" 2 true,
    /// You drop it.
    Drop "drop" 2 true,
    Pause "pause" 2 true,
    Resume "resume" 7 true,
    /// Its session's turn ends with neither a question nor a DONE.
    Quiet "quiet" 4 true,
    /// Its session's process dies.
    Die "die" 2 true,
    /// You press Start now.
    Start "start" 5 true,
    /// Its session starts a helper in the background (`with` odd: named as its others are) and its turn ends.
    Helper "helper" 6 true,
    /// A helper of its writes another line.
    HelperWrites "helper-writes" 3 true,
    /// A helper of its reports back.
    HelperEnds "helper-ends" 5 true,
    /// Its session stops a helper, and its turn ends (`with` odd: it starts another in its place first).
    HelperStops "helper-stops" 4 true,
    /// The lead's memory is shortened; told how the Desk stands, it files again what you last asked for (`with` % 3: 1 in
    /// the same words, 2 in others).
    LeadCompacts "lead-compacts" 3 false,
    /// The lead routes it to a new session on purpose, with a new reason (`with` odd: after the newest other item open).
    /// Only in days written out (0: never picked), so the days each seed plays stay as they were.
    Reroute "reroute" 0 true,
    /// The copy Cue keeps here of its session's log on the other machine stops growing: what it says still comes, its log
    /// doesn't. Only in days written out, as `reroute` is.
    LogStops "log-stops" 0 true,
    /// Its session's memory is shortened.
    Compacts "compacts" 3 true,
    /// The lead hands the Desk to a fresh session.
    LeadHandsOff "lead-hands-off" 1 false,
    /// Its session hands off to a fresh one.
    HandsOff "hands-off" 2 true,
    /// Cue quits and opens again.
    Restart "restart" 3 false,
    /// The connection to the sessions' host drops, and is back.
    LineDown "line-down" 2 false,
    LineUp "line-up" 12 false,
    /// The other machine stops answering, and is back.
    BoxAway "box-away" 3 false,
    BoxBack "box-back" 10 false,
    /// Away on, or off.
    Away "away" 2 false,
    /// The whole Desk paused, or going again.
    Stop "stop" 1 false,
    Go "go" 8 false,
    /// A session's turn end comes to Cue a second time, as after a dropped connection.
    Reread "reread" 2 true,
    /// Nothing happens for `with` minutes.
    Wait "wait" 14 false,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Step {
    pub(super) what: What,
    /// The item it's about, by the order you asked for it (0: none). For the steps that ask for one: its own number.
    pub(super) on: usize,
    /// What varies it: see each kind.
    pub(super) with: usize,
}

impl Step {
    pub(super) fn kind(self) -> &'static Kind {
        KINDS.iter().find(|k| k.what == self.what).unwrap()
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}/{}", self.kind().name, self.on, self.with)
    }
}

/// A day written down: where its sessions run, then its steps ("box: file 1/0; wait 0/20").
pub(super) fn written(place: &str, steps: &[Step]) -> String {
    format!("{place}: {}", steps.iter().map(Step::to_string).collect::<Vec<_>>().join("; "))
}

/// A day read back from `written`'s words.
pub(super) fn read(day: &str) -> Result<(String, Vec<Step>), String> {
    let (place, steps) = day.split_once(':').ok_or("a day starts with where it's played: \"here: …\"")?;
    let steps = steps.split(';').map(str::trim).filter(|s| !s.is_empty()).map(|s| {
        let (name, rest) = s.split_once(' ').ok_or(format!("no numbers in \"{s}\""))?;
        let what = KINDS.iter().find(|k| k.name == name).ok_or(format!("no step called \"{name}\""))?.what;
        let (on, with) = rest.split_once('/').ok_or(format!("no / in \"{s}\""))?;
        let n = |t: &str| t.trim().parse().map_err(|_| format!("not a number in \"{s}\""));
        Ok::<_, String>(Step { what, on: n(on)?, with: n(with)? })
    });
    Ok((place.trim().to_string(), steps.collect::<Result<_, _>>()?))
}

#[test]
fn a_day_written_down_reads_back_the_same() {
    let steps: Vec<Step> = KINDS.iter().enumerate().map(|(n, k)| Step { what: k.what, on: n, with: n * 7 }).collect();
    assert_eq!(read(&written("box", &steps)), Ok(("box".to_string(), steps)));
    assert!(read("here: fly 1/2").is_err_and(|e| e.contains("fly")));
}
