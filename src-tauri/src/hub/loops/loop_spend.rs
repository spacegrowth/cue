//! What a loop's run spends (hub/loops/runner.rs): its lead's turns, counted from the process's running cost and the tokens
//! its transcript wrote since last counted.

use crate::hub::*;
use crate::db::{self, Run};

impl Hub {
    /// What the lead's turns cost since last counted: its process's running total moved on (a new process counts
    /// from zero), and the tokens its transcript wrote since.
    pub(super) fn loop_count_spend(&self, run: &mut Run) {
        let total = self.read(|st| st.costs.get(&run.session_id).copied()).unwrap_or(0.0);
        let spent = if total >= run.cost_seen { total - run.cost_seen } else { total };
        add_spend(run, spent);
        run.live_usd = 0.0;
        run.cost_seen = total;
        let log = self.read(|st| st.sessions.origin(&run.session_id)).map(|o| o.transcript_path).unwrap_or_default();
        let (tokens, at) = tokens_since(&log, run.log_at);
        run.tokens += tokens;
        run.log_at = at;
    }
}

/// What its lead's turn cost (`spent`), on the run and in the part it was spent in: the commit turn after green, before
/// round 1 (its lead proposing a check), or the round under way. The parts add up to `spent_usd` (`Run::spend_parts`).
pub(super) fn add_spend(run: &mut Run, spent: f64) {
    run.spent_usd += spent;
    let n = run.round;
    if run.status == "committing" {
        run.commit_usd += spent;
    } else if let Some(r) = run.rounds.iter_mut().find(|r| r.n == n) {
        r.usd += spent;
    } else if n == 0 || run.rounds.is_empty() {
        run.before_usd += spent;
    } else if let Some(r) = run.rounds.last_mut() {
        r.usd += spent;
    }
}

/// What a reviewer's pass cost (`usd`), on the run and its round under way's `review_usd`; with no such round (a
/// review is always of one, but a run read back without it must still add up), before round 1.
pub(super) fn add_review_spend(run: &mut Run, usd: f64) {
    run.spent_usd += usd;
    let n = run.round;
    match run.rounds.iter_mut().find(|r| r.n == n) {
        Some(r) => r.review_usd += usd,
        None => run.before_usd += usd,
    }
}

/// The tokens a Claude Code transcript's turns used after byte `at` (each message once: Claude Code writes one line
/// per block, each with the message's usage), and where its last whole line ends: a line still being written is
/// read next time, from its start.
fn tokens_since(path: &str, at: u64) -> (u64, u64) {
    use std::io::{Read, Seek};
    let Ok(mut f) = std::fs::File::open(path) else { return (0, at) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = if at > len { 0 } else { at };
    let mut bytes = vec![];
    if f.seek(std::io::SeekFrom::Start(from)).is_err() || f.read_to_end(&mut bytes).is_err() {
        return (0, from);
    }
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let text = String::from_utf8_lossy(&bytes[..whole]);
    let mut seen = std::collections::HashSet::new();
    let mut tokens = 0;
    for line in text.lines().filter(|l| l.contains("\"usage\"")) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let id = v.pointer("/message/id").and_then(Value::as_str).unwrap_or("").to_string();
        if !id.is_empty() && !seen.insert(id) {
            continue;
        }
        let u = |k: &str| v.pointer(&format!("/message/usage/{k}")).and_then(Value::as_u64).unwrap_or(0);
        tokens += u("input_tokens") + u("output_tokens") + u("cache_creation_input_tokens") + u("cache_read_input_tokens");
    }
    (tokens, from + whole as u64)
}

#[cfg(test)]
mod spend_tests {
    use super::tokens_since;

    #[test]
    fn a_line_still_being_written_is_counted_once_it_is_whole() {
        let p = std::env::temp_dir().join(format!("cue-tokens-{}.jsonl", std::process::id()));
        let line = |id: &str, n: u64| format!("{{\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":{n},\"output_tokens\":0}}}}}}\n");
        let first = line("m1", 10);
        let second = line("m2", 5);
        std::fs::write(&p, format!("{first}{}", &second[..20])).unwrap();
        let (n, at) = tokens_since(&p.to_string_lossy(), 0);
        assert_eq!((n, at), (10, first.len() as u64), "the cut-off line isn't counted, and the offset stays at its start");
        std::fs::write(&p, format!("{first}{second}")).unwrap();
        let (n, at) = tokens_since(&p.to_string_lossy(), at);
        assert_eq!((n, at), (5, (first.len() + second.len()) as u64));
        let _ = std::fs::remove_file(&p);
    }
}

pub(super) fn usd(v: f64) -> String {
    if v.fract() == 0.0 { format!("${v:.0}") } else { format!("${v:.2}") }
}

impl Hub {
    /// Its spend, watched while its lead's turn runs (the tick, every half minute): what the turn has used so far,
    /// priced from its transcript, on top of what it spent before, kept as `live_usd` so the window's Money moves
    /// during a round (told when it moved a cent or more). Past its limit it stops at once (its turn stopped too); at
    /// 80% you're told, once.
    pub(crate) fn loop_spend_watch(&self, id: &str) {
        let Some(mut run) = db::run(id).filter(|r| r.status == "working") else { return };
        let log = self.read(|st| st.sessions.origin(&run.session_id)).map(|o| o.transcript_path).unwrap_or_default();
        let live = priced_since(&log, run.log_at);
        let so_far = run.spent_usd + live;
        if (live - run.live_usd).abs() >= 0.01 {
            // Only that field: the run as kept may have moved on since it was read (a Pause, its turn's end, which
            // counts the turn and puts it back to 0).
            let log_at = run.log_at;
            db::update_run(&run.id, |r| {
                if r.status == "working" && r.log_at == log_at {
                    r.live_usd = live;
                }
            });
            run.live_usd = live;
            if run.spend_usd <= 0.0 || so_far < run.spend_usd {
                self.loops_changed();
            }
        }
        if run.spend_usd <= 0.0 {
            return;
        }
        if so_far >= run.spend_usd {
            // Read again: the transcript took a while, and a Pause or its turn's end may have come meanwhile. Stopped
            // only while still at work, from the run as kept now.
            let Some(run) = db::run(id).filter(|r| r.status == "working") else { return };
            let busy = self.loop_lead_busy(&run);
            let why = format!("It passed its {} during round {}: Cue stopped its turn.", usd(run.spend_usd), run.round);
            // Stopped first: the turn's end that follows is no round's end (its cost is still counted then).
            let sid = run.session_id.clone();
            self.loop_stop_as(run, "spend", &why);
            if busy {
                let _ = self.interrupt(&sid);
            }
            self.loops_changed();
        } else if self.loop_spend_warn(&mut run, so_far) {
            self.loops_changed();
        }
    }

    /// At 80% of its spend (`so_far` used) and under it, you're told, once a run (kept on it, saved). Whether it told
    /// you now. The tick watches a turn under way; a turn's end looks too, for a turn too short for the tick.
    pub(super) fn loop_spend_warn(&self, run: &mut Run, so_far: f64) -> bool {
        if run.spend_warned || run.spend_usd <= 0.0 || so_far < run.spend_usd * 0.8 || so_far >= run.spend_usd {
            return false;
        }
        run.spend_warned = true;
        // Only that field is saved: the run as kept may have moved on since `run` was read (a Pause, its turn's end).
        let mut first = false;
        db::update_run(&run.id, |r| {
            first = !r.spend_warned;
            r.spend_warned = true;
        });
        if !first {
            return false;
        }
        let body = format!("{}: about {} of its {} used", run.goal, usd((so_far * 100.0).round() / 100.0), usd(run.spend_usd));
        self.notify_about(&format!("loop-spend:{}", run.id), "A loop is near its spend limit", &body);
        true
    }
}

/// What the replies a Claude Code transcript holds after byte `at` cost at list prices (each message once, by its
/// model; one Cue can't price counts nothing). Whole lines only; nothing is marked as read.
fn priced_since(path: &str, at: u64) -> f64 {
    use std::io::{Read, Seek};
    let Ok(mut f) = std::fs::File::open(path) else { return 0.0 };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = if at > len { 0 } else { at };
    let mut bytes = vec![];
    if f.seek(std::io::SeekFrom::Start(from)).is_err() || f.read_to_end(&mut bytes).is_err() {
        return 0.0;
    }
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let text = String::from_utf8_lossy(&bytes[..whole]);
    let mut seen = std::collections::HashSet::new();
    let mut total = 0.0;
    for line in text.lines().filter(|l| l.contains("\"usage\"")) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let id = v.pointer("/message/id").and_then(Value::as_str).unwrap_or("").to_string();
        if !id.is_empty() && !seen.insert(id) {
            continue;
        }
        let u = |k: &str| v.pointer(&format!("/message/usage/{k}")).and_then(Value::as_u64).unwrap_or(0);
        let written = u("cache_creation_input_tokens");
        let h1 = u("cache_creation/ephemeral_1h_input_tokens").min(written);
        let tokens = crate::logs::steps::Usage { fresh: u("input_tokens"), output: u("output_tokens"), read: u("cache_read_input_tokens"), write_5m: written - h1, write_1h: h1, ..Default::default() };
        let model = v.pointer("/message/model").and_then(Value::as_str).unwrap_or("");
        total += crate::logs::prices::cost(model, &tokens).unwrap_or(0.0);
    }
    total
}
