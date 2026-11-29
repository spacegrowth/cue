//! What a loop carries to its next run (docs/cue-loops.md §8.17): notes you gave it, and what its lead learned. Each
//! run's lead gets them with round 1, with the loop's rules (what it may do alone, what it asks you first). The lead
//! adds one by writing a line of its own in a reply, `NOTE FOR NEXT TIME: what a later run should know`: Cue keeps it
//! on the loop (db `loop_notes`), from that run, once (the same words twice are one note). You add, edit and remove
//! them on the loop's band (ipc/loops.rs `loop_note`).

use crate::hub::*;
use crate::db::{self, Run};

/// The words that start a lead's note.
const MARK: &str = "note for next time";
/// The most notes a run's lead may leave (more lines in its replies are passed over).
pub(crate) const LEAD_NOTES_PER_RUN: usize = 3;
/// The most notes round 1 carries: the newest.
pub(crate) const CARRIED_MAX: usize = 20;

/// The `NOTE FOR NEXT TIME:` lines in `text` (any case; a list mark or bold around it is fine), their words only.
pub(crate) fn notes_in(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| {
        let l = line.trim().trim_start_matches(['-', '*', '>', '`', ' ']).trim();
        let head = l.get(..MARK.len())?;
        if !head.eq_ignore_ascii_case(MARK) {
            return None;
        }
        let body = l[MARK.len()..].trim_start().strip_prefix(':')?.trim().trim_start_matches("**").trim().trim_end_matches(['*', '`']).trim();
        // The instructions' own placeholder, said back, isn't a note.
        (!body.is_empty() && !body.eq_ignore_ascii_case("what a later run should know")).then(|| body.to_string())
    }).collect()
}

/// What round 1's message adds for a run: the loop's rules in your words, the notes it carries (yours to follow,
/// what earlier runs learned), and how its lead leaves one for the next run.
pub(super) fn carried_message(run: &Run) -> String {
    let mut text = String::new();
    if !run.alone.trim().is_empty() {
        text.push_str(&format!("\n\nYou may do this on your own: {}.", run.alone.trim().trim_end_matches('.')));
    }
    if !run.asks.trim().is_empty() {
        text.push_str(&format!("\n\nAsk the user first, as a one-way DECISION line (then end your turn), before: {}.", run.asks.trim().trim_end_matches('.')));
    }
    // The newest CARRIED_MAX, oldest first, so the message stays short however many a loop keeps.
    let newest = &run.notes[run.notes.len().saturating_sub(CARRIED_MAX)..];
    let list = |by: &str| newest.iter().filter(|n| (n.by == "lead") == (by == "lead")).map(|n| format!("- {}", n.text)).collect::<Vec<_>>();
    let (yours, learned) = (list("you"), list("lead"));
    if !yours.is_empty() {
        text.push_str(&format!("\n\nThe user's notes for every run of this loop (follow them):\n{}", yours.join("\n")));
    }
    if !learned.is_empty() {
        text.push_str(&format!("\n\nWhat earlier runs of this loop learned:\n{}", learned.join("\n")));
    }
    text.push_str("\n\nWhen you learn something a later run of this loop should know (a trap in this code, what fixed it), write it once, on a line of its own in your reply:\nNOTE FOR NEXT TIME: what a later run should know\nCue keeps it for the next runs. Don't note what the goal or the notes above already say.");
    text
}

impl Hub {
    /// Something hosted session `sid` said (its lead's own words: `agent` None): each `NOTE FOR NEXT TIME:` line is
    /// kept on the loop of the run it leads, from that run, up to LEAD_NOTES_PER_RUN a run, each cut to db::NOTE_MAX.
    pub(crate) fn loop_learned(&self, sid: &str, text: &str, agent: Option<&str>) {
        if agent.is_some() || !text.to_ascii_lowercase().contains(MARK) {
            return;
        }
        let notes = notes_in(text);
        let Some(run) = (!notes.is_empty()).then(|| db::runs().into_iter().find(|r| r.session_id == sid && !r.closed())).flatten() else { return };
        // At most LEAD_NOTES_PER_RUN from a run, counting the ones it left already.
        let had = db::notes(&run.loop_id).iter().filter(|n| n.by == "lead" && n.run_id == run.id).count();
        let added = notes.iter().take(LEAD_NOTES_PER_RUN.saturating_sub(had)).filter(|n| db::add_note(&run.loop_id, n, "lead", &run.id).is_some()).count();
        if added > 0 {
            self.loop_notes_changed();
        }
    }

    /// The window told a loop's notes changed ("loop-notes"): it reads the loops again.
    pub(crate) fn loop_notes_changed(&self) {
        if let Some(app) = &self.app {
            let _ = app.emit("loop-notes", ());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{reset, Loop, Note, TEST_LOCK};

    #[test]
    fn a_note_for_next_time_is_read_off_the_leads_reply() {
        let text = "Round 2 is green.\nNOTE FOR NEXT TIME: limits drifts back to per IP when the cache is touched\n- **Note for next time: the date tests need a fixed clock**\nA note for next time: not at the line's start\nNOTE FOR NEXT TIME: what a later run should know";
        assert_eq!(notes_in(text), ["limits drifts back to per IP when the cache is touched", "the date tests need a fixed clock"]);
        assert!(notes_in("NOTE FOR NEXT TIME:").is_empty());
    }

    #[test]
    fn the_lead_gets_the_rules_and_the_notes_at_the_start_and_how_to_leave_one() {
        let run = Run {
            alone: "Edit api/, run the tests".into(), asks: "Push, a new package".into(),
            notes: vec![Note { text: "never skip a test".into(), by: "you".into(), ..Default::default() }, Note { text: "the date tests need a fixed clock".into(), by: "lead".into(), run_id: "r1".into(), ..Default::default() }],
            ..Default::default()
        };
        let m = carried_message(&run);
        assert!(m.contains("You may do this on your own: Edit api/, run the tests."), "{m}");
        assert!(m.contains("before: Push, a new package."), "{m}");
        assert!(m.contains("The user's notes for every run of this loop (follow them):\n- never skip a test"), "{m}");
        assert!(m.contains("What earlier runs of this loop learned:\n- the date tests need a fixed clock"), "{m}");
        assert!(m.contains("NOTE FOR NEXT TIME: what a later run should know"), "{m}");
        // However many it keeps, round 1 carries the newest CARRIED_MAX.
        let many = Run { notes: (0..CARRIED_MAX + 5).map(|i| Note { text: format!("note number {i}"), by: "you".into(), ..Default::default() }).collect(), ..Default::default() };
        let m = carried_message(&many);
        assert!(!m.contains("- note number 4\n") && m.contains("- note number 5\n") && m.contains(&format!("- note number {}", CARRIED_MAX + 4)), "{m}");
        assert_eq!(m.matches("- note number").count(), CARRIED_MAX);
        // With none, only how to leave one.
        let bare = carried_message(&Run::default());
        assert!(!bare.contains("notes for every run") && !bare.contains("on your own") && bare.contains("NOTE FOR NEXT TIME:"), "{bare}");
    }

    #[test]
    fn notes_are_kept_on_the_loop_once_edited_removed_and_survive_a_save_of_the_loop() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        let l = db::save_loop(&Loop { goal: "Keep api green".into(), check_cmd: "npm test".into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() }).expect("saved");
        let mine = db::add_note(&l.id, " never skip a test ", "you", "").expect("kept");
        let learned = db::add_note(&l.id, "the date tests need a fixed clock", "lead", "r9").expect("kept");
        assert_eq!(db::add_note(&l.id, "The date tests need a fixed clock.", "lead", "r10").map(|n| n.id), Some(learned.id.clone()), "the same words are one note");
        assert!(db::add_note(&l.id, "  ", "you", "").is_none());
        // Read with the loop, oldest first; a save of the loop (as the form sends it, with no notes) keeps them.
        let kept = db::loops().into_iter().find(|k| k.id == l.id).unwrap();
        assert_eq!(kept.notes.iter().map(|n| (n.text.as_str(), n.by.as_str(), n.run_id.as_str())).collect::<Vec<_>>(), [("never skip a test", "you", ""), ("the date tests need a fixed clock", "lead", "r9")]);
        db::save_loop(&Loop { goal: "Keep api green, quietly".into(), notes: vec![], ..kept });
        assert_eq!(db::notes(&l.id).len(), 2);
        assert!(db::edit_note(&l.id, &mine.id, "never skip or delete a test"));
        db::delete_note(&l.id, &learned.id);
        assert_eq!(db::notes(&l.id).iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["never skip or delete a test"]);
        // A note is cut to NOTE_MAX characters, added or edited.
        let long = "x".repeat(db::NOTE_MAX + 50);
        let cut = db::add_note(&l.id, &long, "you", "").expect("kept");
        assert_eq!(cut.text.chars().count(), db::NOTE_MAX);
        assert!(db::edit_note(&l.id, &cut.id, &format!("y{long}")));
        assert_eq!(db::notes(&l.id).iter().find(|n| n.id == cut.id).map(|n| n.text.chars().count()), Some(db::NOTE_MAX));
        db::delete_loop(&l.id);
        assert!(db::notes(&l.id).is_empty(), "they go with the loop");
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_runs_lead_leaves_at_most_three_notes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-db-lead-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        reset();
        let l = db::save_loop(&Loop { goal: "Keep api green".into(), check_cmd: "npm test".into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() }).expect("saved");
        let run = db::save_run(&Run { loop_id: l.id.clone(), session_id: "lead1".into(), status: "working".into(), ..Default::default() }).expect("kept");
        let hub = Hub::new(None);
        hub.loop_learned("lead1", "NOTE FOR NEXT TIME: one\nNOTE FOR NEXT TIME: two", None);
        hub.loop_learned("lead1", "NOTE FOR NEXT TIME: three\nNOTE FOR NEXT TIME: four\nNOTE FOR NEXT TIME: five", None);
        hub.loop_learned("lead1", "NOTE FOR NEXT TIME: a teammate's", Some("call-1"));
        let kept = db::notes(&l.id);
        assert_eq!(kept.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["one", "two", "three"]);
        assert!(kept.iter().all(|n| n.by == "lead" && n.run_id == run.id));
        std::env::remove_var("CUE_HOME");
        reset();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
