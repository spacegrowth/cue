//! A loop's check, as Cue runs it (docs/cue-loops.md §3.2): the command in the loop's folder through your login
//! shell (so it finds what your terminal finds), its exit code, how long it took, the last lines of what it said, and
//! the test counts when its output says them. The checks are the loop's floor: Cue runs them, never the lead.

use std::io::Read;
use std::process::{Command, Stdio};

/// The last this many lines of a check's output go back to the lead and onto its round.
const TAIL_LINES: usize = 40;
/// ...and no more than this many bytes of them (a line can be a whole minified file).
const TAIL_BYTES: usize = 6000;
/// A check still running after this long is ended (a watch mode, a test waiting on input): it failed. A loop's own
/// check gets its time limit instead when that's longer (`loop_limit_ms`): a full test run can take longer than this.
const CHECK_LIMIT_MS: u64 = 20 * 60_000;
/// The most of a check's output kept (its end): a check can print for minutes.
const KEEP_BYTES: usize = 64 * 1024;
/// Once the check has ended, how long its output may be quiet, not yet closed, before it's taken as all there.
const AFTER_EXIT_MS: u64 = 500;
/// And how long it's read in all, when something that left the check's process group goes on writing to it.
const AFTER_EXIT_MOST_MS: u64 = 10_000;

/// What one check said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// None: it was ended for running too long, or couldn't start.
    pub exit: Option<i32>,
    pub tail: String,
    pub ms: u64,
    pub passed: Option<u32>,
    pub failed: Option<u32>,
    /// The failing tests its output names (cargo, pytest, jest/vitest, go), sorted, at most 50.
    pub failing: Vec<String>,
    /// Ended by Cue for running past its limit: that limit, in ms (0: it ended by itself, or couldn't start).
    pub ended_at_limit_ms: u64,
}

impl Checked {
    pub fn pass(&self) -> bool {
        self.exit == Some(0)
    }
}

/// The script `cmd` runs first when that's a path (`./score.sh`, `scripts/run.sh`) and it isn't there in `cwd`: the
/// path as written, without a leading `./`. None: its first word isn't a path, or the file is there.
pub fn missing_script(cmd: &str, cwd: &str) -> Option<String> {
    let word = first_word(cmd).filter(|w| w.contains('/') && !w.starts_with('-'))?;
    let path = match word.strip_prefix("~/") {
        Some(rest) => std::path::Path::new(&std::env::var("HOME").unwrap_or_default()).join(rest),
        None if word.starts_with('/') => std::path::PathBuf::from(&word),
        None => std::path::Path::new(cwd).join(&word),
    };
    (!path.is_file()).then(|| word.strip_prefix("./").unwrap_or(&word).to_string())
}

/// Whether `cmd` is a command Cue can run in `cwd` (Err: why not, in plain words). Its first word (past any `NAME=value`)
/// must be a program, a builtin or a shell word your login shell knows (`command -v` there, as the check itself runs),
/// or a script that's there. A sentence ("I want the sync to come up green…") never is: it's what "done when" says,
/// for the reviewer or a proposed command to prove, and is never run in a shell.
pub fn runnable(cmd: &str, cwd: &str) -> Result<(), String> {
    let Some(word) = first_word(cmd) else { return Err("there's no command".into()) };
    if word.starts_with('-') {
        return Err(format!("“{word}” isn't a program"));
    }
    if word.contains('/') {
        let home = std::env::var("HOME").unwrap_or_default();
        let path = match word.strip_prefix("~/") {
            Some(rest) => std::path::Path::new(&home).join(rest),
            None if word.starts_with('/') => std::path::PathBuf::from(&word),
            None => std::path::Path::new(cwd).join(&word),
        };
        return if path.is_file() { Ok(()) } else { Err(format!("there's no script {word} here")) };
    }
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
    let dir = if std::path::Path::new(cwd).is_dir() { cwd.to_string() } else { std::env::var("HOME").unwrap_or_else(|_| "/".into()) };
    // The word goes in as $1, never as part of the script.
    let out = Command::new(&shell).args(["-lc", "command -v \"$1\"", "cue-check", &word]).current_dir(&dir).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let found = out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let known = match found.as_str() {
        "" => false,
        // A path: the file as named, case and all (this Mac's disk finds /usr/bin/Make for "Make").
        p if p.starts_with('/') => exact_name(p),
        _ => true,
    };
    if known { Ok(()) } else { Err(format!("“{word}” isn't a program your shell knows")) }
}

/// Whether the file at absolute `path` is there under exactly that name.
fn exact_name(path: &str) -> bool {
    let p = std::path::Path::new(path);
    let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else { return false };
    std::fs::read_dir(dir).map(|it| it.flatten().any(|e| e.file_name() == name)).unwrap_or(false)
}

/// A command's first word: past `NAME=value` settings (a value can be `$(…)`, quoted, spaces and all), the
/// operators between commands (`&&`, `||`, `;`, `|`) and an opening `(` or `{`, quotes taken off.
fn first_word(cmd: &str) -> Option<String> {
    let setting = |w: &str| w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let operator = |w: &str| matches!(w, "&&" | "||" | ";" | "|" | "!");
    let w = words(cmd).into_iter().find(|w| !w.is_empty() && !setting(w) && !operator(w) && w != "{")?;
    // A group, `( … )`: its first command's word.
    if let Some(inner) = w.strip_prefix('(') {
        return first_word(inner.strip_suffix(')').unwrap_or(inner));
    }
    Some(w.trim_start_matches('{').trim_matches(['"', '\'']).to_string()).filter(|w| !w.is_empty())
}

/// A shell line's words as the shell splits them, roughly: at spaces outside quotes and outside `$(…)` / `(…)`.
fn words(cmd: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut depth) = (vec![], String::new(), None::<char>, 0u32);
    for c in cmd.chars() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, c) if c.is_whitespace() && depth == 0 => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                continue;
            }
            _ => {}
        }
        word.push(c);
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Plain words, not a command, at a glance (no shell asked): a sentence (a capital first, three words or more) with
/// nothing a shell line would have. What an older loop kept as its check when it was really its "done when".
pub fn looks_like_words(text: &str) -> bool {
    let t = text.trim();
    t.chars().next().is_some_and(|c| c.is_uppercase()) && t.split_whitespace().count() >= 3 && !t.contains(['|', '&', ';', '<', '>', '$', '`', '\\', '=', '*'])
}

/// `cmd` run in `cwd` (this Mac) until it ends, or CHECK_LIMIT_MS (the tests' way in; a loop's go by its time limit).
#[cfg(test)]
pub fn run(cwd: &str, cmd: &str) -> Checked {
    run_for(cwd, cmd, CHECK_LIMIT_MS, &|_| {})
}

/// The limit for a loop's check, given the loop's time limit in minutes: that time, or CHECK_LIMIT_MS when it's
/// shorter. A check can't usefully run longer than the loop may work, and one that's slow but within it isn't ended
/// (#1685: a 25-minute full test run was ended at 20 minutes before Start and every round).
pub fn loop_limit_ms(time_min: u32) -> u64 {
    (u64::from(time_min) * 60_000).max(CHECK_LIMIT_MS)
}

/// A loop's check: `cmd` run in `cwd` until it ends, or past its loop's time limit (`loop_limit_ms`).
pub fn run_for_loop(cwd: &str, cmd: &str, time_min: u32) -> Checked {
    run_for(cwd, cmd, loop_limit_ms(time_min), &|_| {})
}

/// `cmd` run within `limit_ms`, each piece of what it writes handed to `seen` as it comes (a draft's Start shows it
/// live).
pub fn run_watched(cwd: &str, cmd: &str, limit_ms: u64, seen: &dyn Fn(&[u8])) -> Checked {
    run_for(cwd, cmd, limit_ms, seen)
}

fn run_for(cwd: &str, cmd: &str, limit_ms: u64, seen: &dyn Fn(&[u8])) -> Checked {
    let start = std::time::Instant::now();
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
    let mut c = Command::new(&shell);
    // One stream, in the order it was written; its own process group, so ending the check ends what it started.
    c.arg("-lc").arg(format!("exec 2>&1\n{cmd}")).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => return Checked { exit: None, tail: format!("couldn't run it in {cwd}: {e}"), ms: 0, ..Default::default() },
    };
    // Read on a thread of its own, in chunks: the reading can't hold the check up, and what's kept stays small.
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while let Ok(n) = out.read(&mut chunk) {
                if n == 0 || tx.send(chunk[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
    }
    let mut kept = Output::default();
    let mut ended_for_time = false;
    let exit = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code(),
            Ok(None) if start.elapsed().as_millis() as u64 > limit_ms => {
                end_group(&mut child);
                let _ = child.wait();
                ended_for_time = true;
                break None;
            }
            // The wait between looks is spent taking what it wrote.
            Ok(None) => {
                if let Ok(bytes) = rx.recv_timeout(std::time::Duration::from_millis(100)) {
                    seen(&bytes);
                    kept.push(&bytes);
                }
            }
            Err(_) => break None,
        }
    };
    // The check has ended: whatever it left running (a server, a watcher started with `&`) ends with it, or it would
    // hold the output open and the round would wait on it for ever. What's still on its way is read for a moment.
    end_group(&mut child);
    take_last(&rx, &mut kept, seen);
    let (text, passed, failed) = kept.done();
    let mut tail = tail(&text);
    if ended_for_time {
        tail.push_str(&format!("\n[Cue ended it: still running after {} minutes]", limit_ms / 60_000));
    }
    let ended_at_limit_ms = if ended_for_time { limit_ms } else { 0 };
    Checked { exit, tail, ms: start.elapsed().as_millis() as u64, passed, failed, failing: if exit == Some(0) { vec![] } else { failing(&text) }, ended_at_limit_ms }
}

/// What the ended check wrote last, taken until its output closes, or is quiet for AFTER_EXIT_MS. Not AFTER_EXIT_MS in
/// all: on a busy Mac what had already arrived took longer than that to read, and its last lines were dropped (#1997).
fn take_last(rx: &std::sync::mpsc::Receiver<Vec<u8>>, kept: &mut Output, seen: &dyn Fn(&[u8])) {
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < u128::from(AFTER_EXIT_MOST_MS) {
        let Ok(bytes) = rx.recv_timeout(std::time::Duration::from_millis(AFTER_EXIT_MS)) else { break };
        seen(&bytes);
        kept.push(&bytes);
    }
}

/// The failing tests named in a check's output: cargo's `test a::b ... FAILED`, pytest's `FAILED path::name`,
/// jest's and vitest's `✕ name` / `× name` / `FAIL file`, go's `--- FAIL: Name`. Sorted, each once, at most 50.
pub fn failing(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let t = l.trim();
            if let Some(name) = t.strip_prefix("test ").and_then(|r| r.strip_suffix(" ... FAILED")) {
                return Some(name.trim().to_string());
            }
            if let Some(r) = t.strip_prefix("FAILED ") {
                return Some(r.split(" - ").next().unwrap_or(r).trim().to_string());
            }
            if let Some(r) = t.strip_prefix("--- FAIL: ") {
                return Some(r.split_whitespace().next().unwrap_or(r).to_string());
            }
            if let Some(r) = t.strip_prefix("✕ ").or_else(|| t.strip_prefix("× ")).or_else(|| t.strip_prefix("FAIL ")) {
                // jest's and vitest's lines end with the time it took: "(12 ms)".
                let r = r.rsplit_once(" (").filter(|(_, ms)| ms.ends_with("ms)")).map_or(r, |(n, _)| n);
                return Some(r.trim().to_string());
            }
            None
        })
        .filter(|n| !n.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out.truncate(50);
    out
}

/// Every process left in the check's group ended: its group is its own (spawned with `process_group(0)`), named by
/// the check's own pid, which can't be handed to another process while the group still has one in it. Asked first,
/// killed only past a moment's grace (#2055): a git the check ran then takes its lock file away.
fn end_group(child: &mut std::process::Child) {
    crate::terminal::focus::end_gently(child.id() as i32, true, Some(child));
}

/// What a check wrote, as it comes: its last KEEP_BYTES, and its test counts read line by line over all of it (cargo
/// prints a summary per test binary, the first ones long before the end).
#[derive(Default)]
struct Output {
    kept: Vec<u8>,
    line: Vec<u8>,
    counts: Counts,
}

impl Output {
    fn push(&mut self, bytes: &[u8]) {
        self.kept.extend_from_slice(bytes);
        if self.kept.len() > 2 * KEEP_BYTES {
            self.kept.drain(..self.kept.len() - KEEP_BYTES);
        }
        for b in bytes {
            if *b == b'\n' {
                self.counts.line(&String::from_utf8_lossy(&self.line));
                self.line.clear();
            } else if self.line.len() < KEEP_BYTES {
                self.line.push(*b);
            }
        }
    }

    /// The last KEEP_BYTES as text, and the counts.
    fn done(mut self) -> (String, Option<u32>, Option<u32>) {
        self.counts.line(&String::from_utf8_lossy(&self.line));
        let from = self.kept.len().saturating_sub(KEEP_BYTES);
        let (passed, failed) = self.counts.said();
        (String::from_utf8_lossy(&self.kept[from..]).into_owned(), passed, failed)
    }
}

/// The last TAIL_LINES lines (TAIL_BYTES at most), with the terminal's colour codes taken out.
pub fn tail(text: &str) -> String {
    let clean = strip_ansi(text);
    let lines: Vec<&str> = clean.trim_end().lines().collect();
    let mut t = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    if t.len() > TAIL_BYTES {
        let mut cut = t.len() - TAIL_BYTES;
        while !t.is_char_boundary(cut) {
            cut += 1;
        }
        t = format!("…{}", &t[cut..]);
    }
    t
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Passed and failed tests, summed over every summary line the output has (cargo prints one per test binary):
/// cargo's `test result: ok. 12 passed; 1 failed`, pytest's `== 3 failed, 10 passed in 0.5s ==`, jest's and
/// vitest's `Tests:  1 failed, 4 passed, 5 total` / `Tests  1 failed | 4 passed (5)`, node's runner's `# pass 4` /
/// `# fail 1`. None when nothing says.
pub fn counts(text: &str) -> (Option<u32>, Option<u32>) {
    let mut c = Counts::default();
    for line in text.lines() {
        c.line(line);
    }
    c.said()
}

/// Test counts summed line by line (see `counts`).
#[derive(Default)]
struct Counts {
    passed: u32,
    failed: u32,
    seen: bool,
}

impl Counts {
    fn line(&mut self, raw: &str) {
        let clean = strip_ansi(raw);
        let l = clean.trim().trim_matches('=').trim();
        let low = l.to_lowercase();
        let summary = low.starts_with("test result:")
            || low.starts_with("tests:")
            || low.starts_with("tests ")
            || (low.contains(" in ") && (low.contains(" passed") || low.contains(" failed")) && !low.starts_with("test ") && clean.trim_start().starts_with('='))
            || low.starts_with("# pass")
            || low.starts_with("# fail")
            || low.starts_with("ℹ pass")
            || low.starts_with("ℹ fail");
        if !summary {
            return;
        }
        if let Some(n) = number_before(&low, "passed").or_else(|| number_after(&low, "pass")) {
            self.passed += n;
            self.seen = true;
        }
        if let Some(n) = number_before(&low, "failed").or_else(|| number_after(&low, "fail")) {
            self.failed += n;
            self.seen = true;
        }
    }

    fn said(&self) -> (Option<u32>, Option<u32>) {
        if self.seen { (Some(self.passed), Some(self.failed)) } else { (None, None) }
    }
}

/// "12 passed" → 12: the number right before the word (cargo's "test result: FAILED. 2 passed; 1 failed" has the
/// word once with no number before it).
fn number_before(l: &str, word: &str) -> Option<u32> {
    let words: Vec<&str> = l.split_whitespace().collect();
    words.windows(2).find_map(|w| (w[1].trim_end_matches(|c: char| !c.is_alphabetic()) == word).then(|| w[0].parse().ok()).flatten())
}

/// "# pass 4" → 4 (node's runner: its word first).
fn number_after(l: &str, word: &str) -> Option<u32> {
    let rest = l.split_once(&format!("{word} "))?.1;
    rest.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_runnable_and_a_sentence_never_is() {
        let dir = std::env::temp_dir().join(format!("cue-runnable-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/check.sh"), "exit 0\n").unwrap();
        let d = dir.to_string_lossy().to_string();
        // As a lead proposed one live: a setting from a command's output, then the command that checks it.
        let proposed = r#"out=$(node strings.test.js) && printf '%s\n' "$out" | grep -qx ok"#;
        for cmd in ["ls -la", "test -f fixed", "if test -f fixed; then echo ok; fi", "FOO=1 ls", "(cd sub && ls)", "./scripts/check.sh", "scripts/check.sh --fast", "'ls' -1", proposed, "A=\"two words\" ls"] {
            assert_eq!(runnable(cmd, &d), Ok(()), "{cmd}");
        }
        for words in ["I want the sync to come up as green on the menu bar", "Make sure it works", "Test that it passes", "./scripts/missing.sh", "", "-x"] {
            assert!(runnable(words, &d).is_err(), "{words}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_words_are_told_from_a_command_line_at_a_glance() {
        assert!(looks_like_words("I want the sync to come up as green on the menu bar, working everything perfectly."));
        assert!(looks_like_words("Make sure the tests pass"));
        for cmd in ["cargo test", "npm test", "Rscript test.R", "FOO=1 make check", "make test && echo ok", "Test", "Run it now | tee x"] {
            assert!(!looks_like_words(cmd), "{cmd}");
        }
    }

    #[test]
    fn failing_tests_are_named_from_each_runners_words() {
        let out = "test hub::a_works ... ok\ntest hub::b_breaks ... FAILED\nFAILED tests/test_x.py::test_y - assert 1 == 2\n--- FAIL: TestZ (0.00s)\n  ✕ adds numbers (3 ms)\n";
        assert_eq!(failing(out), ["TestZ", "adds numbers", "hub::b_breaks", "tests/test_x.py::test_y"]);
        assert!(failing("all good").is_empty());
    }

    #[test]
    fn test_counts_come_from_the_summaries_of_the_usual_runners() {
        let cargo = "running 3 tests\ntest a ... ok\ntest result: FAILED. 2 passed; 1 failed; 0 ignored\n\nrunning 4 tests\ntest result: ok. 4 passed; 0 failed; 0 ignored";
        assert_eq!(counts(cargo), (Some(6), Some(1)));
        assert_eq!(counts("============ 1 failed, 2 passed in 0.03s ============"), (Some(2), Some(1)));
        assert_eq!(counts("========== 3 passed in 0.01s =========="), (Some(3), Some(0)));
        assert_eq!(counts("Tests:       1 failed, 4 passed, 5 total"), (Some(4), Some(1)));
        assert_eq!(counts("\u{1b}[2m Tests \u{1b}[22m 2 failed | 7 passed (9)"), (Some(7), Some(2)));
        assert_eq!(counts("# tests 5\n# pass 4\n# fail 1"), (Some(4), Some(1)));
        assert_eq!(counts("ℹ tests 2\nℹ pass 2\nℹ fail 0"), (Some(2), Some(0)));
        // A test's own name with "passed" in it is no summary.
        assert_eq!(counts("test parser::it_passed_before ... FAILED\nsomething else"), (None, None));
    }

    /// Read slower than it's written, as on a busy Mac (#1997): its last lines were dropped, half a second after its end.
    #[test]
    fn a_check_whose_output_is_read_slowly_keeps_its_last_lines_and_counts() {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let cmd = "yes padding-line | head -c 300000; echo; echo 'test result: FAILED. 1 passed; 2 failed'; echo last";
        let slow = run_for(&dir, cmd, 60_000, &|_| std::thread::sleep(std::time::Duration::from_millis(40)));
        assert_eq!((slow.passed, slow.failed), (Some(1), Some(2)));
        assert!(slow.tail.ends_with("last"), "{:?}", &slow.tail[slow.tail.len().saturating_sub(80)..]);
    }

    #[test]
    fn a_check_runs_in_its_folder_and_says_its_exit_and_the_end_of_its_output() {
        let dir = std::env::temp_dir().join(format!("cue-loop-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_string_lossy();
        let ok = run(&d, "pwd; echo out; echo err >&2");
        assert_eq!(ok.exit, Some(0));
        assert!(ok.tail.ends_with("out\nerr") && ok.tail.contains("cue-loop-check"), "{:?}", ok.tail);
        let bad = run(&d, "seq 1 100; exit 3");
        assert_eq!(bad.exit, Some(3));
        assert!(bad.tail.starts_with("61\n") && bad.tail.ends_with("100"), "the last 40 lines: {:?}", bad.tail);
        // Something it left running holds its output open: the check is still over when it ends.
        let t = std::time::Instant::now();
        let left = run(&d, "echo started; sleep 300 & exit 1");
        assert_eq!((left.exit, left.tail.as_str()), (Some(1), "started"));
        assert!(t.elapsed().as_millis() < 5000, "{:?}", t.elapsed());
        // A long output: its end kept, its counts read over all of it.
        let long = run(&d, "echo 'test result: ok. 3 passed; 0 failed'; yes padding-line | head -c 300000; echo; echo 'test result: FAILED. 1 passed; 2 failed'; echo last");
        assert_eq!((long.passed, long.failed), (Some(4), Some(2)));
        assert!(long.tail.ends_with("last"), "{:?}", &long.tail[long.tail.len().saturating_sub(80)..]);
        let slow = run_for(&d, "sleep 30", 300, &|_| {});
        assert_eq!(slow.exit, None);
        assert!(slow.tail.contains("Cue ended it") && slow.ms < 5000, "{slow:?}");
        assert_eq!(slow.ended_at_limit_ms, 300);
        assert_eq!(run(&d, "exit 3").ended_at_limit_ms, 0);
        // A loop's check gets its time limit, never less than Cue's own.
        assert_eq!((loop_limit_ms(45), loop_limit_ms(5)), (45 * 60_000, CHECK_LIMIT_MS));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
