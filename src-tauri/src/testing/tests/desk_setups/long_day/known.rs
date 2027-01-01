//! The faults the long day finds that are on the Desk already, each by its item. One of these doesn't fail a day and
//! doesn't end it, so a new one behind it is still found. Whoever fixes it takes its rows out, once its short day
//! (`OPEN`) passes, and nobody else does.

use super::rules::Fault;

pub(super) struct Known {
    pub(super) item: &'static str,
    pub(super) rule: &'static str,
    /// Words of the fault that tell it from others the same rule finds.
    pub(super) says: &'static [&'static str],
}

// One line a fault, by its item: an item may have several, and be done with some of them only.
const SENT_BACK: &str = "#2176: sent back with every copy in use, your words go twice";
const NUMBER_AGAIN: &str = "#2199: a dropped item's number is given to the next after a restart";
const NOT_SENT: &str = "#2196: a message that didn't go stops saying so after a few more in its chat";
const BUILD_FILES: &str = "#2200: a restart has the lead told again that build files can't be cleared";
const AWAY_STUCK: &str = "#2198: sent back while its machine is away, an item is called stuck at once";
const CUE_ASKED: &str = "#2174: a restart with a question of Cue's own open in the lead's chat shows the lead as stopped";
const HANDED_OFF: &str = "#2195: an answer given with the Desk paused is lost when its session is handed off before it resumes";
const AWAY_STOPPED: &str = "#2174: restarted while a machine is away, its sessions show as stopped and their items as working";
const HELPER_AGAIN: &str = "#2125: a second helper goes quiet, and the session is told it's the first again";
const LEFT_THERE: &str = "#2194: started again while its machine is away, an item goes on here without its work, and nothing says so";

/// The shortest day that shows each. The long run plays them too, and says when one has gone: its rows come out then.
pub(super) const OPEN: &[(&str, &str)] = &[
    (SENT_BACK, "here: file 2/0; done 2/0; file 4/0; file 6/0; file 8/0; back 2/0; done 4/0; quiet 2/0; wait 0/2"),
    // The Desk paused, and your words not read at once.
    (SENT_BACK, "here: file 1/0; done 1/0; file 3/0; file 5/0; file 7/0; stop 0/0; line-down 0/0; back 1/0; wait 0/3; go 0/0; wait 0/2"),
    (NUMBER_AGAIN, "here: file 1/0; drop 1/0; restart 0/0; file 2/0"),
    (NOT_SENT, "box: file 3/0; file 4/0; ask 4/0; box-away 0/0; answer 4/0; box-back 0/0; start 4/0; talk 4/0; quiet 4/0; talk 4/0; quiet 4/0; wait 0/15"),
    (BUILD_FILES, "box: two 3/0; done 3/0; done 4/0; restart 0/0; two 5/0; done 5/0; done 6/0; wait 0/2"),
    (AWAY_STUCK, "box: file 8/0; file 9/0; done 9/0; talk 9/0; wait 0/25; box-away 0/0; back 9/0; wait 0/2"),
    (CUE_ASKED, "box: file 3/0; file 4/0; done 4/0; right 4/0; wait 0/30; restart 0/0; lead-compacts 0/0; wait 0/10"),
    (HANDED_OFF, "here: file 1/0; ask 1/0; stop 0/0; answer 1/0; hands-off 1/0; go 0/0; wait 0/15"),
    (AWAY_STOPPED, "box: file 4/0; file 5/0; box-away 0/0; restart 0/0; wait 0/5"),
    (HELPER_AGAIN, "here: file 2/0; helper 2/9; wait 0/18; helper 2/22; wait 0/24; helper-stops 2/33; wait 0/34"),
    (LEFT_THERE, "box: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; lead-compacts 0/10; box-away 0/0; start 11/0; wait 0/3"),
];

const STOPPED: &str = "working with nothing running, or stopped while at work";

pub(super) const KNOWN: &[Known] = &[
    // Sent back with every copy in use: your words go at once, and again with the item once a copy is free.
    Known { item: SENT_BACK, rule: "your message twice, or lost", says: &["was sent 2 times, first while its item waited for a copy"] },
    // The newest item dropped, and Cue restarted: the next one filed has its number.
    Known { item: NUMBER_AGAIN, rule: "one number, two items", says: &["Cue restarted in between"] },
    // Not sent, it says so with Send again; its chat's card keeps the last few entries, and saved ones don't say it.
    Known { item: NOT_SENT, rule: "your message twice, or lost", says: &["never reached", ", said not to have gone before"] },
    Known { item: BUILD_FILES, rule: "said again with nothing new", says: &["Cue restarted in between", "Cue can't clear build files on"] },
    // Your words can't get to its session: the lead is told it's stuck, its minutes counted from long before.
    Known { item: AWAY_STUCK, rule: "told what isn't so", says: &["has been quiet for", "and you sent it back"] },
    // That question is made again later, and not shown meanwhile: the lead is taken for gone until you write to it.
    Known { item: CUE_ASKED, rule: "an item with nobody and no reason", says: &["is new", "a question of Cue's own open in its chat then"] },
    // Its memory shortened after that, it's shown as working, at its prompt.
    Known { item: CUE_ASKED, rule: STOPPED, says: &["nothing of it runs, stopped by a restart before, a question of Cue's own open"] },
    Known { item: CUE_ASKED, rule: "shown differs from the record", says: &["no lead to settle it", "a question of Cue's own open in its chat then"] },
    Known { item: CUE_ASKED, rule: "needs you with nothing to answer", says: &["no lead to settle it", "a question of Cue's own open in its chat then"] },
    // What you answered waits for the Desk to resume, kept for a session that's gone by then.
    Known { item: HANDED_OFF, rule: "your message twice, or lost", says: &["never reached", ", handed off while the Desk was stopped"] },
    // Right again once the machine answers; until then nothing on the item says it can't be reached.
    Known { item: AWAY_STOPPED, rule: STOPPED, says: &["its session isn't at work since Cue was restarted, box away"] },
    // Told as the new one goes quiet, the notice names the oldest still there.
    Known { item: HELPER_AGAIN, rule: "said again with nothing new", says: &["another helper of its begun in between"] },
    // Taken off its session there (the lead routed it again) with work not pushed: the next one starts from nothing.
    Known { item: LEFT_THERE, rule: "work gone", says: &["is left on box, and it goes on without it"] },
];

/// The item `f` is known by, unless this run counts known ones as new (CUE_DAY_KNOWN=0).
pub(super) fn item(f: &Fault) -> Option<&'static str> {
    if std::env::var("CUE_DAY_KNOWN").as_deref() == Ok("0") {
        return None;
    }
    among(KNOWN, f)
}

/// The item of the one of `rows` that `f` is, if any.
pub(super) fn among(rows: &[Known], f: &Fault) -> Option<&'static str> {
    rows.iter().find(|k| k.rule == f.rule && k.says.iter().all(|w| f.words.contains(w))).map(|k| k.item)
}
