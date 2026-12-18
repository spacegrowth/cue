//! A report loop's log watcher (#1407, docs/reviews/bug-loop-approach.md A6): Cue itself reads a log the loop names,
//! from where it stopped last run, and flags lines by the loop's rules: a pattern, and optionally a number in the line
//! and a limit (`> 10000`). It groups: one problem per rule per run, with how many lines, the first and last time and
//! one sample, never one per line. What it flags goes to the Desk lead beside its lead's own FOUND lines
//! (loop_report.rs), under the rule's name as its check, so a kind the checks page lacks comes as "new".

use crate::db::{self, Run};
use regex::Regex;
use std::sync::OnceLock;

/// The most of a log one run reads; the rest waits for the next run (Cue keeps the place).
const READ_MAX: u64 = 64 * 1024 * 1024;

/// One rule: its short name, its pattern, and the limit a number in the line must be over (None: any match counts).
pub(crate) struct Rule {
    pub name: String,
    pub re: Regex,
    pub over: Option<f64>,
}

/// The rules in `text`, one a line: `<name>: <pattern>`, then optionally `> <limit>` or `over <limit>` and a unit
/// (`slow-send: total=(\d+)ms > 10000 ms`). Blank lines and `#` lines are skipped. Each line that can't be used, in
/// words, beside the ones that can.
pub(crate) fn rules(text: &str) -> (Vec<Rule>, Vec<String>) {
    static LIMIT: OnceLock<Regex> = OnceLock::new();
    let limit = LIMIT.get_or_init(|| Regex::new(r"\s+(?:>|over)\s+(\d+(?:\.\d+)?)\s*[A-Za-z%]*\s*$").unwrap());
    let (mut out, mut bad) = (vec![], vec![]);
    for (i, line) in text.lines().enumerate() {
        let l = line.trim().trim_start_matches(['-', '*']).trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = l.split_once(':').map(|(n, r)| (n.trim().trim_matches('`'), r.trim())) else {
            bad.push(format!("rule line {} has no name (write `name: pattern`)", i + 1));
            continue;
        };
        if name.is_empty() || name.contains(char::is_whitespace) || rest.is_empty() {
            bad.push(format!("rule line {} isn't `name: pattern` (a name with no spaces, then the pattern)", i + 1));
            continue;
        }
        let (pattern, over) = match limit.captures(rest) {
            Some(c) => (rest[..c.get(0).unwrap().start()].trim(), c[1].parse::<f64>().ok()),
            None => (rest, None),
        };
        match Regex::new(pattern.trim_matches('`')) {
            Ok(re) => out.push(Rule { name: name.to_string(), re, over }),
            Err(e) => bad.push(format!("rule {name}'s pattern can't be read ({})", e.to_string().lines().last().unwrap_or("").trim().trim_start_matches("error:").trim())),
        }
    }
    (out, bad)
}

/// What one rule flagged in one run: how many lines, the first and last time seen in them ("" when a line has none),
/// the highest number over its limit, and the first line as a sample.
#[derive(Debug, PartialEq)]
pub(crate) struct Hit {
    pub rule: String,
    pub count: usize,
    pub first: String,
    pub last: String,
    pub highest: Option<f64>,
    pub sample: String,
    /// Each flagged line's time, in order (#1411: what to look up by hand), up to TIMES_KEPT.
    pub times: Vec<String>,
}

/// The most times a problem lists; more say how many more.
const TIMES_KEPT: usize = 12;

/// The lines of `text` each rule flags, one `Hit` per rule that flagged any, in the rules' order.
pub(crate) fn scan(text: &str, rules: &[Rule]) -> Vec<Hit> {
    let mut hits: Vec<Option<Hit>> = rules.iter().map(|_| None).collect();
    for line in text.lines() {
        for (rule, hit) in rules.iter().zip(hits.iter_mut()) {
            let Some(n) = flags(rule, line) else { continue };
            let at = time_of(line);
            let h = hit.get_or_insert_with(|| Hit { rule: rule.name.clone(), count: 0, first: at.clone(), last: String::new(), highest: None, sample: line.trim().chars().take(200).collect(), times: vec![] });
            h.count += 1;
            if !at.is_empty() {
                if h.first.is_empty() {
                    h.first = at.clone();
                }
                if h.times.len() < TIMES_KEPT {
                    h.times.push(at.clone());
                }
                h.last = at;
            }
            if let Some(n) = n {
                h.highest = Some(h.highest.map_or(n, |x: f64| x.max(n)));
            }
        }
    }
    hits.into_iter().flatten().collect()
}

/// Whether `rule` flags `line`: None it doesn't; Some(None) it does (no limit); Some(Some(n)) its number `n` is over
/// the limit. The number is the pattern's first group, else the first number in the match, else the first after it.
fn flags(rule: &Rule, line: &str) -> Option<Option<f64>> {
    let c = rule.re.captures(line)?;
    let Some(limit) = rule.over else { return Some(None) };
    let m = c.get(0)?;
    let n = c.get(1).and_then(|g| first_number(g.as_str())).or_else(|| first_number(m.as_str())).or_else(|| first_number(&line[m.end()..]))?;
    (n > limit).then_some(Some(n))
}

fn first_number(s: &str) -> Option<f64> {
    static NUM: OnceLock<Regex> = OnceLock::new();
    NUM.get_or_init(|| Regex::new(r"-?\d+(?:\.\d+)?").unwrap()).find(s)?.as_str().parse().ok()
}

/// The time a log line says, to the second (`2026-12-05 18:06:12`, `2026-12-05T18:06:12`, or `18:06:12`), "" none.
fn time_of(line: &str) -> String {
    static AT: OnceLock<Regex> = OnceLock::new();
    let re = AT.get_or_init(|| Regex::new(r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}(?::\d{2})?|\b\d{2}:\d{2}:\d{2}\b").unwrap());
    re.find(line).map(|m| m.as_str().replace('T', " ")).unwrap_or_default()
}

/// The new part of log `path` since place (`at` bytes read of the file `ino`): its whole lines, and the place after
/// them. A log that's another file now, or shorter than the place (rotated, cleared), is read from its start.
pub(crate) fn read_new(path: &std::path::Path, at: u64, ino: u64) -> Result<(String, u64, u64), String> {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    let mut file = std::fs::File::open(path).map_err(|e| format!("couldn't read it ({e})"))?;
    let meta = file.metadata().map_err(|e| format!("couldn't read it ({e})"))?;
    let from = if (ino != 0 && meta.ino() != ino) || meta.len() < at { 0 } else { at };
    file.seek(SeekFrom::Start(from)).map_err(|e| format!("couldn't read it ({e})"))?;
    let mut bytes = vec![];
    file.take(READ_MAX).read_to_end(&mut bytes).map_err(|e| format!("couldn't read it ({e})"))?;
    // A line still being written waits for the next run.
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    Ok((String::from_utf8_lossy(&bytes[..whole]).into_owned(), from + whole as u64, meta.ino()))
}

/// Log `path` of a loop in `cwd`: from `cwd` unless it's a full path, `~/` from home.
fn full_path(cwd: &str, path: &str) -> std::path::PathBuf {
    let p = path.trim();
    match p.strip_prefix("~/") {
        Some(rest) => std::env::var("HOME").map(|h| std::path::Path::new(&h).join(rest)).unwrap_or_else(|_| p.into()),
        None => std::path::Path::new(cwd).join(p),
    }
}

/// What the watcher found for a run: FOUND lines (loop_report.rs `FOUND_FORMAT`), and the place to keep once the Desk
/// lead has them (None: nothing read).
pub(crate) struct Watched {
    pub found: Vec<String>,
    pub place: Option<(u64, u64)>,
}

/// The loop `run` belongs to, when it watches a log.
fn watching(run: &Run) -> Option<db::Loop> {
    db::loops().into_iter().find(|l| l.id == run.loop_id).filter(|l| !l.more.watch_log.trim().is_empty())
}

/// The watcher over run `run`'s loop's log since its last run: one FOUND line per rule that flagged lines, and one for
/// rules it couldn't use or a log it couldn't read. Nothing when the loop watches no log.
pub(crate) fn watch(run: &Run) -> Watched {
    let Some(l) = watching(run) else { return Watched { found: vec![], place: None } };
    let cwd = if l.more.cwd.is_empty() { run.cwd.as_str() } else { l.more.cwd.as_str() };
    watch_log(&full_path(cwd, &l.more.watch_log), &l.more.watch_rules, (l.more.watch_at, l.more.watch_ino), !run.checks.is_empty())
}

/// `watch` over log `path` with rules `rules_text` from place `place`; `checks`: the run has a checks page, so each
/// line names its rule as its check.
pub(crate) fn watch_log(path: &std::path::Path, rules_text: &str, place: (u64, u64), checks: bool) -> Watched {
    let shown = path.display().to_string();
    let (rules, bad) = rules(rules_text);
    let mut found = vec![];
    if !bad.is_empty() {
        found.push(format!("low | Some log watch rules can't be used | where: {shown} | guess: {}", bad.join("; ").replace('|', "/")));
    }
    let (text, at, ino) = match read_new(path, place.0, place.1) {
        Ok(r) => r,
        Err(why) => {
            found.push(format!("medium | The watched log can't be read | where: {shown} | guess: Cue {why}"));
            return Watched { found, place: None };
        }
    };
    for h in scan(&text, &rules) {
        let over = rules.iter().find(|r| r.name == h.rule).and_then(|r| r.over).map_or(String::new(), |o| format!(" over {}", num(o)));
        let mut line = format!("medium | Log rule {} matched {} line{}{over} | where: {shown}", h.rule, h.count, if h.count == 1 { "" } else { "s" });
        if !h.first.is_empty() {
            line.push_str(&format!(" | first: {} | last: {}", h.first, h.last));
        }
        // More than two: each one's time, to look them up by hand.
        if h.times.len() > 2 {
            let more = h.count.saturating_sub(h.times.len());
            line.push_str(&format!(" | at: {}{}", h.times.iter().map(|t| clock_part(t)).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }));
        }
        if let Some(n) = h.highest {
            line.push_str(&format!(" | highest: {}", num(n)));
        }
        line.push_str(&format!(" | sample: {}", h.sample.replace('|', "/")));
        if checks {
            line.push_str(&format!(" | check: {}", h.rule));
        }
        found.push(line);
    }
    Watched { found, place: Some((at, ino)) }
}

/// A time as `time_of` gives it, without its date (`18:06:05`): the problem's first and last carry the dates.
fn clock_part(t: &str) -> &str {
    t.rsplit(' ').next().unwrap_or(t)
}

fn num(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

/// Run `run`'s loop keeps place `place` in its log: its next run reads only what came after. Not when the log was
/// changed meanwhile (an edit starts the new log from its beginning).
pub(crate) fn keep_place(run: &Run, place: Option<(u64, u64)>, log: &str) {
    let Some((at, ino)) = place else { return };
    let Some(mut l) = watching(run).filter(|l| l.more.watch_log == log) else { return };
    l.more.watch_at = at;
    l.more.watch_ino = ino;
    db::save_loop(&l);
}

/// The log run `run`'s loop watches as saved ("" none): `keep_place` keeps the place only for that same log.
pub(crate) fn log_of(run: &Run) -> String {
    watching(run).map(|l| l.more.watch_log).unwrap_or_default()
}

/// What a report loop's lead is told of the watcher in round 1: Cue reads that log itself. "" with none.
pub(crate) fn lead_words(run: &Run) -> String {
    match watching(run) {
        Some(l) => format!("\n\nCue also reads the log {} itself with this loop's rules and reports what they flag beside your lines: don't go through that log for them.", l.more.watch_log.trim()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "# Cue's send log\nslow-send: total=(\\d+)ms > 10000 ms\nnever-taken: taken=never\n\nbad rule: x\nbroken: (unclosed\n";

    #[test]
    fn rules_are_a_name_a_pattern_and_an_optional_limit() {
        let (r, bad) = rules(RULES);
        assert_eq!(r.iter().map(|r| (r.name.as_str(), r.over)).collect::<Vec<_>>(), [("slow-send", Some(10000.0)), ("never-taken", None)]);
        assert_eq!(r[0].re.as_str(), "total=(\\d+)ms");
        assert_eq!(bad.len(), 2, "{bad:?}");
        assert!(bad[0].starts_with("rule line 5 ") && bad[1].starts_with("rule broken's pattern can't be read"), "{bad:?}");
    }

    #[test]
    fn a_sample_log_flags_exactly_what_the_rules_match_one_problem_per_rule_then_only_new_lines() {
        let dir = std::env::temp_dir().join(format!("cue-log-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("sends.log");
        let day1 = concat!(
            "2026-12-05 09:01:12.100 a1 from=cue total=92ms taken=+62ms\n",
            "2026-12-05 16:45:03.000 a2 from=cue total=12000ms taken=+663ms\n",
            "2026-12-05 18:06:40.500 a3 from=cue total=41210ms taken=never\n",
            "2026-12-05 18:30:00.000 a4 from=cue total=10000ms taken=never\n",
            "2026-12-05 19:00:00.000 a5 from=cue total=15000ms taken=+1ms\n",
            "2026-12-05 19:10:00.000 a6 from=cue total=20ms taken=",
        );
        std::fs::write(&log, day1).unwrap();
        let w = watch_log(&log, RULES, (0, 0), true);
        let shown = log.display().to_string();
        assert_eq!(w.found, [
            "low | Some log watch rules can't be used | where: X | guess: rule line 5 isn't `name: pattern` (a name with no spaces, then the pattern); rule broken's pattern can't be read (unclosed group)".replace('X', &shown),
            "medium | Log rule slow-send matched 3 lines over 10000 | where: X | first: 2026-12-05 16:45:03 | last: 2026-12-05 19:00:00 | at: 16:45:03, 18:06:40, 19:00:00 | highest: 41210 | sample: 2026-12-05 16:45:03.000 a2 from=cue total=12000ms taken=+663ms | check: slow-send".replace('X', &shown),
            "medium | Log rule never-taken matched 2 lines | where: X | first: 2026-12-05 18:06:40 | last: 2026-12-05 18:30:00 | sample: 2026-12-05 18:06:40.500 a3 from=cue total=41210ms taken=never | check: never-taken".replace('X', &shown),
        ]);
        // The half-written last line isn't read yet.
        let (at, ino) = w.place.unwrap();
        assert_eq!(at as usize, day1.rfind('\n').unwrap() + 1);
        // The next run: only what came after; the lines flagged before aren't flagged again.
        let rules_ok = "slow-send: total=(\\d+)ms > 10000\nnever-taken: taken=never";
        std::fs::write(&log, format!("{day1}never\n2026-12-06 08:00:00.000 a7 from=cue total=20ms taken=+1ms\n")).unwrap();
        let w2 = watch_log(&log, rules_ok, (at, ino), false);
        assert_eq!(w2.found, [format!("medium | Log rule never-taken matched 1 line | where: {shown} | first: 2026-12-05 19:10:00 | last: 2026-12-05 19:10:00 | sample: 2026-12-05 19:10:00.000 a6 from=cue total=20ms taken=never")]);
        let place = w2.place.unwrap();
        assert!(watch_log(&log, rules_ok, place, false).found.is_empty());
        // A log replaced by a shorter one (rotated) is read from its start.
        std::fs::write(&log, "2026-12-07 01:00:00 b1 total=50000ms\n").unwrap();
        assert_eq!(watch_log(&log, rules_ok, place, false).found.len(), 1);
        // One that can't be read says so and keeps no place.
        let gone = watch_log(&dir.join("none.log"), rules_ok, (0, 0), false);
        assert!(gone.place.is_none() && gone.found[0].starts_with("medium | The watched log can't be read"), "{:?}", gone.found);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_line_with_no_time_still_counts_and_a_limit_needs_a_number() {
        let (r, _) = rules("err: ERROR\nslow: took > 5");
        let hits = scan("ERROR one\nok\nERROR two took 9 s\ntook a while\n", &r);
        assert_eq!(hits[0], Hit { rule: "err".into(), count: 2, first: String::new(), last: String::new(), highest: None, sample: "ERROR one".into(), times: vec![] });
        assert_eq!((hits[1].count, hits[1].highest), (1, Some(9.0)));
    }
}
