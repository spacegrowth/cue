//! The lead's lines that fit the moment (#1032, per #1005's "show rare commands only when they apply"): its Desk
//! block names the basic lines every time and, from the Desk's state, only the other forms it can use now: SPLIT,
//! TITLE and MERGE while new items wait, LOOKS RIGHT while one is to check, ANSWER and PASS while a holder asks, TAKE
//! COPY and START while one is stuck, RUN AGAIN while one waits or stopped after landing (#1580), HOLD and TELL DESK
//! while another Desk shares the repository, and so on. Cue still reads every line whenever it's written; this only
//! keeps what the lead reads each turn short.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// What's happening on a Desk, as far as which lines fit.
#[derive(Default, Debug, Clone)]
pub(crate) struct Moment {
    /// Items waiting for a route.
    pub new_items: bool,
    /// Items waiting for the user's check.
    pub to_check: bool,
    /// An item's holder asks a question (it waits on the user, or on the lead to clear its landing).
    pub asks: bool,
    /// An item waits on the user (Asking you), by a card or the question its holder's turn ended on (#1782).
    pub asking: bool,
    /// An item's holder waits on a permission prompt (#1582): the lead passes the user's Allow on, quoted.
    pub prompt: bool,
    /// An item stopped, needs resuming, or its holder stalled on it.
    pub stuck: bool,
    /// An item waits for a free copy of its repository.
    pub copy_wait: bool,
    /// Two or more items finishing at once: a landing line to order.
    pub landing_line: bool,
    /// An item waits after another.
    pub waiting_after: bool,
    /// An item paused, or the whole Desk.
    pub paused: bool,
    /// An item parked.
    pub parked: bool,
    /// An item offers options for the user to pick.
    pub picks: bool,
    /// Another Desk works on this Desk's repository.
    pub other_desks: bool,
    /// Another of the user's machines is set up in Cue.
    pub machines: bool,
    /// An item on main waits for, or stopped in, its steps after landing or its install (#1580).
    pub after_landing: bool,
}

/// The lines every block names: enough to file, route, message and ask.
const BASIC: &[(&str, &str)] = &[
    ("route", "ROUTE: #<id> -> <session name, or new> | why: <one short reason>"),
    ("note", "NOTE: #<id> | <words>"),
    ("item", "ITEM: <bug|feature|task> | <title> | you'll see: <…> | done when: <…>   (one open already, or from the same message: none filed, Cue names it; in a code block or > quote: skipped)"),
    ("see", "SEE: #<id> | <what the owner sees when it's done> | done when: <the check>"),
    ("about", "ABOUT: #<id> | <2-3 plain sentences: what's wrong or wanted, what will change>"),
    ("done", "DONE: #<id>"),
    ("ask", "ASK: <question> | choices: <A> / <B>"),
];

/// The other forms, each with the moment it fits.
fn extra(m: &Moment) -> Vec<(&'static str, &'static str)> {
    let mut out = vec![];
    let mut add = |on: bool, key: &'static str, line: &'static str| {
        if on {
            out.push((key, line));
        }
    };
    add(m.new_items, "title", "TITLE: #<id> | <short plain title>      (a title that isn't short and plain)");
    add(m.new_items, "split", "SPLIT: #<id> | <title> | <title>      (an item holding separate problems: Cue numbers the rest; route them all then)");
    add(m.new_items || m.to_check, "merge", "MERGE: #<id> into #<other id> | why: <reason>      (it repeats #<other id>, or changes an item still to check)");
    add(m.to_check, "looks_right", "LOOKS RIGHT: #<id> | why: <reason>      (only when the owner says so in the message you're answering; \"clear all\" is their Clear button)");
    add(m.asks, "answer", "ANSWER: #<id> | <a choice's number, or your words>      (a holder's question you can answer: it goes to the holder as the owner's answer)");
    add(m.prompt, "allow", "ANSWER: #<id> | the owner said “<their words>”      (a holder waiting on a permission prompt: Cue answers Allow only when you quote the owner's yes from the message you're answering, never on your own judgment; a NOTE waits till the prompt is answered)");
    add(m.asks, "pass", "PASS: #<id> | why: <reason>      (a holder's question only the owner can decide)");
    add(m.asks || m.asking || m.prompt, "park", "PARK: #<id> | why: <reason>      (only when the owner asks, wherever they write from: an item asking them or at work parks too; one asking keeps its question for when it's back, one at work stops at a clean point first, keeping its copy; more in desk:pause-park)");
    add(m.stuck || m.copy_wait, "take_copy", "TAKE COPY: #<id> | why: <reason>      (a stuck or finished item's copy back, its work kept; desk:landing)");
    add(m.stuck, "land", "LAND: #<id> | why: <reason>      (a stopped item, work committed in its copy: to Landing; Undo puts it back)");
    add(m.copy_wait, "copy_first", "COPY FIRST: #<id> | why: <reason>      (move an item waiting for a free copy to the front of that line)");
    add(m.copy_wait || m.waiting_after, "start", "START: #<id> | why: <reason>      (start a waiting item now: not after the item it waits on, nor for a free copy)");
    add(m.after_landing, "run_again", "RUN AGAIN: #<id>      (an item on main whose steps after landing or install never ran or stopped: run them now; more in desk:landing)");
    add(m.landing_line, "land_first", "LAND FIRST: #<id> | why: <reason>      (move an item waiting in the landing line up, so it lands next)");
    add(m.paused, "resume", "RESUME: #<id> | why: <reason>      (a paused item carries on; RESUME: why: … with no #<id> picks a paused Desk back up; more in desk:pause-park)");
    add(m.parked, "unpark", "UNPARK: #<id> — why: “<their words>”      (only when the owner asks in the message you're answering, quoting the words that ask for it: a parked item goes back where it was; one that was new you route)");
    add(m.picks, "picked", "PICKED: #<id> | <option> | add: <anything more they asked for>      (the owner picked an option of an item in words, in your chat; more in desk:picks)");
    add(m.other_desks, "hold", "HOLD: #<id> | area: <files or globs> | till: <it lands, or a time> | why: <reason>      (an item will move or rewrite that part of the code another Desk on this repository may touch; UNHOLD: #<id> lifts it; more in desk:other-desks)");
    add(m.other_desks, "tell_desk", "TELL DESK: <Desk's name> | <words>      (to another Desk's lead, on any repository; TELL DESKS: <words> to all on this one)");
    add(m.machines, "on_machine", "ROUTE: #<id> -> new | on: <machine> | in: <folder there> | why: <reason>      (a new session on another of the owner's machines; ask the owner before a Desk's first item there; more in desk:machines)");
    out
}

/// The block's lines of forms for moment `m`: (key, line), the basic ones first.
pub(crate) fn forms(m: &Moment) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = BASIC.iter().map(|(k, l)| (*k, format!("- {l}"))).collect();
    out.extend(extra(m).into_iter().map(|(k, l)| (k, format!("- {l}"))));
    out
}

/// The heading over them.
pub(crate) const HEADING: &str = "Lines that fit now (your rules give the rest; Cue reads any of them whenever you write one):";

/// The moment of Desk `project` from its open items as shown (`items`), whether the Desk is paused, and whether
/// another machine is set up (`machines`), at `now` (ms).
pub(crate) fn moment(st: &Store, project: &str, items: &[DeskItem], desk_paused: bool, machines: bool, now: u64) -> Moment {
    // Not those waiting for you to try them (#1483): they aren't in the line, and LAND FIRST is refused for them.
    let finishing = items.iter().filter(|i| i.state == "finishing" && !crate::desk::hub::landing::try_first::waits_to_try(i)).count();
    let repo = crate::desk::holds::repo_key(st, project);
    Moment {
        new_items: items.iter().any(|i| i.state == "new" && i.holder.is_none()),
        to_check: items.iter().any(|i| i.state == "to_check"),
        asks: items.iter().any(|i| i.ask.is_some()),
        asking: items.iter().any(|i| i.state == "needs_you"),
        prompt: items.iter().filter_map(|i| i.holder.as_ref()).any(|h| !crate::hub::said_yes::permission_cards_of(st, &[h.sid.as_str()]).is_empty()),
        stuck: items.iter().any(|i| i.stopped || i.state == "needs_resume" || i.act.as_ref().is_some_and(|a| a.stalls_at != 0 && now >= a.stalls_at)),
        copy_wait: items.iter().any(|i| crate::desk::hub::landing::trees::in_line(i)),
        landing_line: finishing >= 2,
        waiting_after: items.iter().any(|i| i.after.is_some() && i.holder.is_none()),
        paused: desk_paused || items.iter().any(|i| i.state == "paused" || i.paused.is_some()),
        parked: items.iter().any(|i| i.state == "held"),
        picks: items.iter().any(|i| !i.next.is_empty() && i.picked.is_empty()),
        other_desks: st.desk.spaces.keys().any(|d| d != project && crate::desk::holds::repo_key(st, d) == repo),
        machines,
        after_landing: items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| matches!(f.step.as_str(), "queued" | "after_failed") || (f.steps_wait && f.step == "installing"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(m: &Moment) -> Vec<&'static str> {
        forms(m).into_iter().map(|(k, _)| k).collect()
    }

    const ALWAYS: [&str; 7] = ["route", "note", "item", "see", "about", "done", "ask"];

    #[test]
    fn a_quiet_desk_gets_only_the_basic_lines() {
        assert_eq!(keys(&Moment::default()), ALWAYS.to_vec());
        let lines: Vec<String> = forms(&Moment::default()).into_iter().map(|(_, l)| l).collect();
        for word in ["ROUTE: #<id>", "NOTE: #<id>", "ITEM: ", "SEE: #<id>", "ABOUT: #<id>", "DONE: #<id>", "ASK: "] {
            assert!(lines.iter().any(|l| l.starts_with(&format!("- {word}"))), "{word} in {lines:?}");
        }
    }

    #[test]
    fn each_moment_adds_its_own_lines_and_keeps_the_basic_ones() {
        let cases: Vec<(Moment, &[&str])> = vec![
            (Moment { new_items: true, ..Default::default() }, &["title", "split", "merge"]),
            (Moment { to_check: true, ..Default::default() }, &["merge", "looks_right"]),
            (Moment { asks: true, ..Default::default() }, &["answer", "pass", "park"]),
            (Moment { prompt: true, ..Default::default() }, &["allow", "park"]),
            (Moment { asking: true, ..Default::default() }, &["park"]),
            (Moment { stuck: true, ..Default::default() }, &["take_copy", "land"]),
            (Moment { copy_wait: true, ..Default::default() }, &["take_copy", "copy_first", "start"]),
            (Moment { waiting_after: true, ..Default::default() }, &["start"]),
            (Moment { after_landing: true, ..Default::default() }, &["run_again"]),
            (Moment { landing_line: true, ..Default::default() }, &["land_first"]),
            (Moment { paused: true, ..Default::default() }, &["resume"]),
            (Moment { parked: true, ..Default::default() }, &["unpark"]),
            (Moment { picks: true, ..Default::default() }, &["picked"]),
            (Moment { other_desks: true, ..Default::default() }, &["hold", "tell_desk"]),
            (Moment { machines: true, ..Default::default() }, &["on_machine"]),
        ];
        for (m, extra) in cases {
            let got = keys(&m);
            assert_eq!(&got[..ALWAYS.len()], &ALWAYS, "{m:?}");
            assert_eq!(&got[ALWAYS.len()..], extra, "{m:?}");
        }
    }

    #[test]
    fn every_form_shown_is_one_cue_reads() {
        let all = Moment { new_items: true, to_check: true, asks: true, asking: true, prompt: true, stuck: true, copy_wait: true, landing_line: true, waiting_after: true, paused: true, parked: true, picks: true, other_desks: true, machines: true, after_landing: true };
        for (_, line) in forms(&all) {
            let l = line.trim_start_matches("- ");
            assert!(crate::desk::hub::turn::heard::desk_line_start(l), "{l} isn't a line Cue reads");
        }
    }

    #[test]
    fn the_moment_is_read_from_the_desks_items() {
        let st = Store::default();
        let item = |id: &str, state: &str| DeskItem { id: id.into(), project: "p".into(), state: state.into(), ..Default::default() };
        let m = moment(&st, "p", &[item("1", "new")], false, false, 0);
        assert!(m.new_items && !m.to_check && !m.paused && !m.other_desks && !m.machines, "{m:?}");
        let m = moment(&st, "p", &[item("1", "to_check"), item("2", "held"), item("3", "paused")], false, true, 0);
        assert!(!m.new_items && m.to_check && m.parked && m.paused && m.machines, "{m:?}");
        let m = moment(&st, "p", &[item("1", "finishing"), item("2", "finishing")], true, false, 0);
        assert!(m.landing_line && m.paused && !m.stuck && !m.after_landing, "{m:?}");
        // #1580: one on main waiting for its steps after landing, or stopped on one.
        for step in ["queued", "after_failed"] {
            let it = DeskItem { finish: Some(crate::desk::Finish { step: step.into(), ..Default::default() }), ..item("1", "finishing") };
            assert!(moment(&st, "p", &[it], false, false, 0).after_landing, "{step}");
        }
        // Two waiting for you to try them aren't a landing line (#1483).
        let trying = |id: &str| DeskItem { finish: Some(crate::desk::Finish { step: "try".into(), ..Default::default() }), ..item(id, "finishing") };
        assert!(!moment(&st, "p", &[trying("1"), trying("2")], false, false, 0).landing_line);
        assert!(!moment(&st, "p", &[trying("1"), item("2", "finishing")], false, false, 0).landing_line);
        let mut stopped = item("1", "working");
        stopped.stopped = true;
        let mut after = item("2", "queued");
        after.after = Some("1".into());
        let m = moment(&st, "p", &[stopped, after], false, false, 0);
        assert!(m.stuck && m.waiting_after && !m.landing_line, "{m:?}");
        let mut stalled = item("1", "working");
        stalled.act = Some(crate::desk::Act { stalls_at: 5, ..Default::default() });
        assert!(!moment(&st, "p", std::slice::from_ref(&stalled), false, false, 4).stuck);
        assert!(moment(&st, "p", &[stalled], false, false, 5).stuck);
    }
}
