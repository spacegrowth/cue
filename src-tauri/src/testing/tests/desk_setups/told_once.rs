//! After Cue restarts while box is away, the lead is told each thing once (#2185): a holder's question to you and
//! that Cue can't clear build files there, neither twice nor lost, the same once box is back and over two restarts.
//! The lead took what it was sent and was still on it as Cue restarted (one it never took goes again: desk_feed.rs).
//! Builds on #2073 (lines carried out once) and #2174 (what was going on carries on).

use super::machines::on_box;
use super::rig::{At, Day};

const ASKS: &str = "asks the owner: \"Which colour should it be?\"";
const CANT: &str = "Cue can't clear build files on box";

/// How many messages to the lead say `what`.
fn told(d: &Day, what: &str) -> usize {
    d.sent(&d.lead()).iter().filter(|t| t.contains(what)).count()
}

#[track_caller]
fn once_each(d: &Day, when: &str) {
    assert_eq!((told(d, ASKS), told(d, CANT)), (1, 1), "{when}: {:#?}", d.sent(&d.lead()));
}

/// Cue's look at box's build files finds it out of reach, as the disk tick does.
fn cant_reach(d: &Day) {
    d.w.hub().desk_disk_cant("box", &d.project, "Cue couldn't reach it (ssh: connect to host box: timed out)");
    d.w.settle();
}

/// Two items on box, one asks you and the lead is on it, box goes away (Cue can't clear its build files there), and
/// Cue restarts `restarts` times; then the lead's turn ends.
fn away_over(restarts: usize) -> Day {
    let mut d = Day::start(on_box("Told once over a restart", At::Sessions));
    let (header, footer) = (d.files("Header jumps", None), d.files("Footer is cut off", None));
    d.writes(&header, "header.txt", "fixed\n");
    d.holder_says(&footer, "Which colour should it be?");
    // A question to you alone goes to the lead five minutes on.
    d.minutes(6);
    assert_eq!(told(&d, ASKS), 1, "told of the question: {:?}", d.sent(&d.lead()));
    d.takes(&d.lead());
    d.goes_away();
    d.minutes(3);
    cant_reach(&d);
    for _ in 0..restarts {
        d.restart();
        d.minutes(3);
        d.finds_its_lead();
        // The look after the restart finds box away again: the same, not new.
        cant_reach(&d);
    }
    d.lead_says("Noted.");
    d.minutes(2);
    d
}

/// Then the lead is on the build files notice as Cue restarts once more, and box comes back.
fn back_after_another(mut d: Day) {
    d.takes(&d.lead());
    d.restart();
    d.comes_back();
    d.minutes(6);
    d.lead_says("Fine.");
    d.minutes(2);
    once_each(&d, "box is back");
}

#[test]
fn after_a_restart_while_box_is_away_the_lead_is_told_each_thing_once() {
    let d = away_over(1);
    once_each(&d, "after the restart");
    d.look("Cue restarted while box is away");
    back_after_another(d);
}

#[test]
fn and_over_two_restarts_in_a_row() {
    let d = away_over(2);
    once_each(&d, "after two restarts");
    back_after_another(d);
}

/// Raised while the lead is mid-turn, so not sent yet when Cue restarts: it isn't lost, and goes once its turn ends.
#[test]
fn a_notice_not_sent_yet_at_the_restart_still_reaches_the_lead_once() {
    let mut d = Day::start(on_box("Not sent yet at the restart", At::Sessions));
    d.files("Header jumps", None);
    d.goes_away();
    d.minutes(3);
    crate::ipc::desk_send_with(d.w.hub(), &d.project, "how is it going?").unwrap();
    d.w.settle();
    d.takes(&d.lead());
    // Another reason than the disk look's own (box out of reach), so a notice of its own.
    const NONE: &str = "this Desk has no build folders to clear";
    d.w.hub().desk_disk_cant("box", &d.project, NONE);
    d.w.settle();
    assert_eq!(told(&d, NONE), 0, "the lead is mid-turn: {:#?}", d.sent(&d.lead()));
    d.restart();
    d.lead_says("All on track.");
    d.minutes(2);
    assert_eq!(told(&d, NONE), 1, "{:#?}", d.sent(&d.lead()));
    d.takes(&d.lead());
    d.restart();
    d.minutes(3);
    assert_eq!(told(&d, NONE), 1, "not again after another restart: {:#?}", d.sent(&d.lead()));
}
