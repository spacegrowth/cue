//! A hook run that took over a second, in hooks.log (#1469, from #1466's fix 4): how long each of its steps took, so the
//! next slow one says whether Cue's own hook was slow and what it waited on (the program starting, Cue's settings, the
//! voice note, ps or tmux, Cue's socket, the transcript). A run still going near its limit is written then too: Claude
//! Code cancels a hook at its timeout (5 s for the prompt hook), and a cancelled run would otherwise leave nothing.
//! Runs under a second write nothing. ~/Library/Logs/Cue/hooks.log (Cue's own folder when CUE_HOME points elsewhere),
//! kept under 1 MB plus the one before. docs/dev/send-timing.md says how to read it.
//!
//! Only the events that tell Cue something and return are timed: an ask or a guard waits on you, and the status
//! line's usage runs on every refresh.

use std::sync::Mutex;

/// A run that took longer than this is written.
pub(crate) const SLOW_MS: u64 = 1_000;
/// A run still going this long after its program started is written then, before its agent's 5 s limit cancels it.
const STILL_GOING_MS: u64 = 4_000;
/// How big hooks.log gets before it becomes hooks.log.1 (replacing the one there).
const CAP: u64 = 1 << 20;

/// The hook events timed.
fn timed(event: &str) -> bool {
    matches!(event, "prompt" | "stop" | "end" | "compact" | "notice" | "failure")
}

/// One hook run: its steps so far, each with how long it took (ms), in order.
#[derive(Debug, Default)]
struct Run {
    event: String,
    harness: String,
    session: String,
    hosted: bool,
    /// When the last step ended (Cue's monotonic ms).
    last: u64,
    steps: Vec<(&'static str, u64)>,
    /// Written already (finished, or written as still going): a run is written once.
    written: bool,
}

impl Run {
    fn total(&self) -> u64 {
        self.steps.iter().map(|(_, ms)| ms).sum()
    }

    /// The step that took longest.
    fn slowest(&self) -> Option<(&'static str, u64)> {
        self.steps.iter().copied().max_by_key(|(_, ms)| *ms)
    }

    /// Its line in hooks.log; `going`: the step it is in now, for a run written before it finished.
    fn line(&self, at: &str, load: Option<[f64; 3]>, going: Option<(&str, u64)>) -> String {
        let who = [self.harness.as_str(), if self.hosted { "hosted" } else { "" }].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
        let session = if self.session.is_empty() { String::new() } else { format!(", session {}", self.session.get(..8).unwrap_or(&self.session)) };
        let mut steps: Vec<String> = self.steps.iter().map(|(s, ms)| format!("{s} {ms} ms")).collect();
        let head = match going {
            Some((step, ms)) => {
                steps.push(format!("{step} {ms} ms so far"));
                format!("STILL GOING after {} ms, waiting on {step}", self.total() + ms)
            }
            None => {
                let (step, ms) = self.slowest().unwrap_or(("nothing", 0));
                format!("took {} ms, waited on {step} ({ms} ms)", self.total())
            }
        };
        let load = load.map(|l| format!(" · load {:.1} {:.1} {:.1}", l[0], l[1], l[2])).unwrap_or_default();
        format!("{at} {} ({who}{session}) {head} · {}{load}", self.event, steps.join(", "))
    }
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn with_run<T>(f: impl FnOnce(&mut Option<Run>) -> T) -> T {
    f(&mut crate::locking::lock(&RUN, "hook run timing"))
}

/// The hook began (`cue hook <event> <harness>`): time it, its first step the program starting, and watch for it
/// running long.
pub(crate) fn start(event: &str, harness: &str) {
    if !timed(event) {
        return;
    }
    let started = since_process_start();
    begin(event, harness, started);
    std::thread::spawn(move || {
        crate::clock::sleep_ms(STILL_GOING_MS.saturating_sub(started.unwrap_or(0)));
        if let Some(line) = still_going_line(&now_stamp(), load()) {
            keep(&path(), &line);
        }
    });
}

fn begin(event: &str, harness: &str, started: Option<u64>) {
    let mut run = Run { event: event.into(), harness: harness.into(), last: crate::clock::now_mono_ms(), ..Run::default() };
    if let Some(ms) = started {
        run.steps.push(("the program starting", ms));
    }
    with_run(|r| *r = Some(run));
}

/// A step of the run ended: the time since the one before goes to it. Nothing when no run is timed (the app itself).
pub(crate) fn step(name: &'static str) {
    with_run(|r| {
        if let Some(run) = r {
            let now = crate::clock::now_mono_ms();
            run.steps.push((name, now.saturating_sub(run.last)));
            run.last = now;
        }
    });
}

/// What the run is about: its session (from the hook's input), and whether Cue hosts it.
pub(crate) fn about(session: &str, hosted: bool) {
    with_run(|r| {
        if let Some(run) = r {
            run.session = session.to_string();
            run.hosted = hosted;
        }
    });
}

/// The run ended: written to hooks.log when it took over SLOW_MS.
pub(crate) fn finish() {
    if let Some(line) = finished_line(&now_stamp(), load()) {
        keep(&path(), &line);
    }
}

/// Something the hook couldn't find out and what it did instead, written to hooks.log at once, slow or not.
pub(crate) fn note(what: &str) {
    keep(&path(), &format!("{} {what}", now_stamp()));
}

/// The finished run's line, when it was slow and not written yet.
fn finished_line(at: &str, load: Option<[f64; 3]>) -> Option<String> {
    with_run(|r| {
        let run = r.as_mut().filter(|run| !run.written)?;
        run.written = true;
        (run.total() > SLOW_MS).then(|| run.line(at, load, None))
    })
}

/// The line for a run still going: the step it is in, and how long that has taken so far. None once it finished.
fn still_going_line(at: &str, load: Option<[f64; 3]>) -> Option<String> {
    with_run(|r| {
        let run = r.as_mut().filter(|run| !run.written)?;
        run.written = true;
        let next = next_step(run);
        Some(run.line(at, load, Some((next, crate::clock::now_mono_ms().saturating_sub(run.last)))))
    })
}

/// The step after the run's last, by the order the hook takes them.
fn next_step(run: &Run) -> &'static str {
    const ORDER: [&str; 9] = ["the program starting", "reading settings", "reading its input", "the voice note", "reading the transcript", "connecting to Cue", "finding its process", "asking its terminal", "telling Cue"];
    let last = run.steps.last().map(|(s, _)| *s);
    let i = last.and_then(|l| ORDER.iter().position(|s| *s == l)).map_or(0, |i| i + 1);
    ORDER.get(i).copied().unwrap_or("finishing")
}

/// How long ago this process started (ms), from the kernel: the time to load and start the program before its
/// first line ran.
fn since_process_start() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
        // SAFETY: proc_pidinfo fills at most `size` bytes of `info`, a local of that size.
        let n = unsafe { libc::proc_pidinfo(std::process::id() as i32, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) };
        let began = info.pbi_start_tvsec * 1000 + info.pbi_start_tvusec / 1000;
        (n == size).then(|| crate::clock::now_ms().saturating_sub(began))
    }
    #[cfg(not(target_os = "macos"))]
    None
}

/// The Mac's load average (1, 5 and 15 minutes): whether everything ran slow together.
fn load() -> Option<[f64; 3]> {
    let mut l = [0f64; 3];
    // SAFETY: getloadavg writes at most 3 values into `l`, which holds 3.
    (unsafe { libc::getloadavg(l.as_mut_ptr(), 3) } == 3).then_some(l)
}

fn now_stamp() -> String {
    crate::send_timing::stamp(crate::clock::now_ms())
}

fn path() -> std::path::PathBuf {
    match std::env::var_os("CUE_HOME") {
        Some(_) => crate::server::cue_dir().join("hooks.log"),
        None => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Logs/Cue/hooks.log"),
    }
}

/// Add `line` to the log at `p`, keeping it under CAP (plus the one before).
fn keep(p: &std::path::Path, line: &str) {
    use std::io::Write;
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(p).map(|m| m.len() > CAP).unwrap_or(false) {
        let _ = std::fs::rename(p, p.with_extension("log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The run is one per process: these tests take turns with it.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A prompt hook run on a fake clock: `steps` each take their ms; then its line, if one is written.
    fn run(steps: &[(&'static str, u64)]) -> Option<String> {
        let _alone = alone();
        let clock = crate::clock::fake::Fake::frozen(1_000_000);
        clock.install();
        begin("prompt", "claude", Some(20));
        about("937b2bc1-aaaa-bbbb", true);
        for (name, ms) in steps {
            clock.advance(*ms);
            step(name);
        }
        let line = finished_line("2026-12-06 07:52:35.000", Some([12.0, 6.5, 3.0]));
        crate::clock::fake::Fake::uninstall();
        line
    }

    /// A run over a second is written, naming each step and the one it waited on; Cue's log gets it.
    #[test]
    fn a_slow_prompt_hook_run_is_logged_with_what_it_waited_on() {
        let line = run(&[("reading settings", 5), ("reading its input", 3), ("the voice note", 7_100)]).expect("a slow run is written");
        assert_eq!(
            line,
            "2026-12-06 07:52:35.000 prompt (claude, hosted, session 937b2bc1) took 7128 ms, waited on the voice note (7100 ms) · the program starting 20 ms, reading settings 5 ms, reading its input 3 ms, the voice note 7100 ms · load 12.0 6.5 3.0"
        );
        let dir = std::env::temp_dir().join(format!("cue-hooks-log-{}", std::process::id()));
        let log = dir.join("hooks.log");
        keep(&log, &line);
        assert_eq!(std::fs::read_to_string(&log).unwrap(), format!("{line}\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A run under a second writes nothing.
    #[test]
    fn a_fast_prompt_hook_run_is_not_logged() {
        assert_eq!(run(&[("reading settings", 2), ("reading its input", 1), ("the voice note", 1), ("connecting to Cue", 10), ("telling Cue", 1)]), None);
    }

    /// A run cancelled at its limit still says where it was: written once, as still going, at the step after its last.
    #[test]
    fn a_run_still_going_near_its_limit_says_what_it_waits_on() {
        let _alone = alone();
        let clock = crate::clock::fake::Fake::frozen(1_000_000);
        clock.install();
        begin("prompt", "claude", Some(30));
        clock.advance(4);
        step("reading settings");
        clock.advance(3_900);
        let line = still_going_line("t", None).expect("written as still going");
        assert_eq!(finished_line("t", None), None, "written once");
        crate::clock::fake::Fake::uninstall();
        assert_eq!(line, "t prompt (claude) STILL GOING after 3934 ms, waiting on reading its input · the program starting 30 ms, reading settings 4 ms, reading its input 3900 ms so far");
    }

    #[test]
    fn only_the_events_that_return_at_once_are_timed() {
        assert!(timed("prompt") && timed("stop"));
        assert!(!timed("permission") && !timed("guard") && !timed("usage"));
    }
}
