//! A stand-in for Claude Code in its headless mode (hosted/), for tests: a shell script that plays a script of
//! steps (say a line, wait for one of Cue's, write to its error output, pause, exit), notes the arguments it
//! was started with and every line Cue writes to it, and then, like Claude, keeps reading until its input
//! closes. No model, no network, no ~/.claude: what a test checks is Cue's side of the conversation.

use serde_json::Value;
use std::path::PathBuf;

pub struct FakeClaude {
    dir: PathBuf,
    steps: Vec<String>,
}

impl FakeClaude {
    pub fn new() -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("cue-fake-claude-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        FakeClaude { dir, steps: vec![] }
    }

    /// Write `line` to its output.
    pub fn say(self, line: Value) -> Self {
        self.step(format!("printf '%s\\n' {}", q(&line.to_string())))
    }

    /// Write `text` to its output as it is (not JSON: a shell's greeting, say).
    pub fn say_text(self, text: &str) -> Self {
        self.step(format!("printf '%s\\n' {}", q(text)))
    }

    /// Write a line to its output that isn't UTF-8 (a stray byte in what a tool printed, say).
    pub fn say_not_utf8(self) -> Self {
        self.step("printf 'odd \\377 byte\\n'".into())
    }

    /// Write `text` to its error output.
    pub fn complain(self, text: &str) -> Self {
        self.step(format!("printf '%s\\n' {} >&2", q(text)))
    }

    /// Wait for a line from Cue that contains `part` (noting every line read on the way).
    pub fn wait_for(self, part: &str) -> Self {
        self.step(format!("upto {}", q(part)))
    }

    pub fn pause_ms(self, ms: u64) -> Self {
        self.step(format!("sleep {}", ms as f64 / 1000.0))
    }

    /// Start a long `sleep` of its own in the background, its pid noted (`child_pid`): something it started,
    /// which closing the session must not leave behind.
    pub fn start_child(self) -> Self {
        self.step("sleep 60 & echo $! > \"$DIR/child\"".into())
    }

    /// Ignore the polite request to end (SIGTERM), as a stuck process would.
    pub fn ignore_term(self) -> Self {
        self.step("trap '' TERM".into())
    }

    /// Exit with `code` there and then, input still open.
    pub fn exit(self, code: i32) -> Self {
        self.step(format!("exit {code}"))
    }

    fn step(mut self, s: String) -> Self {
        self.steps.push(s);
        self
    }

    /// The script, written: the program to start in Claude's place. Not a new program of its own each time: macOS
    /// checks every program it hasn't run before, one at a time, and with the whole suite starting stand-ins at
    /// once a fresh one waited seconds before its first line ran (#1248: one closed at once outlived Cue's grace).
    /// So it's a link to one program, checked once, that runs this stand-in's steps (a file it reads, never runs).
    /// Started at once, it can also be gone before Cue writes its set-up line: one that exits should first wait for
    /// "initialize", as Claude reads that before anything.
    pub fn program(&self) -> PathBuf {
        std::fs::write(self.dir.join("steps"), self.script()).unwrap();
        let path = self.dir.join("claude");
        let _ = std::fs::remove_file(&path);
        std::os::unix::fs::symlink(runner(), &path).unwrap();
        path
    }

    /// The stand-in as one script of its own (for a machine, where it's copied as `claude`).
    pub fn script(&self) -> String {
        format!(
            "#!/bin/sh\nDIR={dir}\nprintf '%s\\n' \"$@\" > \"$DIR/args\"\nprintf '%s\\n' \"${{CUE_HOSTED:-}}\" \"${{TMUX:-}}\" > \"$DIR/env\"\n: > \"$DIR/input\"\n\
             one() {{ IFS= read -r l || exit 0; printf '%s\\n' \"$l\" >> \"$DIR/input\"; }}\n\
             upto() {{ while one; do case \"$l\" in *\"$1\"*) return ;; esac; done; }}\n\
             {steps}\nwhile one; do :; done\n",
            dir = q(&self.dir.to_string_lossy()),
            steps = self.steps.join("\n"),
        )
    }

    /// The arguments it was started with.
    pub fn args(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("args")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// What it found set: (CUE_HOSTED, TMUX), each empty when unset.
    pub fn env(&self) -> (String, String) {
        let text = std::fs::read_to_string(self.dir.join("env")).unwrap_or_default();
        let mut l = text.lines().map(str::to_string);
        (l.next().unwrap_or_default(), l.next().unwrap_or_default())
    }

    /// The pid of the child `start_child` started.
    pub fn child_pid(&self) -> Option<i32> {
        std::fs::read_to_string(self.dir.join("child")).ok()?.trim().parse().ok()
    }

    /// Every line Cue wrote to it so far, parsed.
    pub fn heard(&self) -> Vec<Value> {
        std::fs::read_to_string(self.dir.join("input")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }
}

impl Drop for FakeClaude {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The one program every stand-in links to: it runs the steps beside the link it was started by (`$0`). Kept in the
/// temp folder under a fixed name (a new one if its text changes), so every run, and every copy of the tests at once, starts the same
/// program macOS has already checked. Written whole, then renamed into place, so it's never seen half written.
fn runner() -> PathBuf {
    static RUNNER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    RUNNER
        .get_or_init(|| {
            let text = "#!/bin/sh\nexec /bin/sh \"${0%/*}/steps\" \"$@\"\n";
            let path = std::env::temp_dir().join("cue-fake-claude-run").join("claude-1");
            if !path.exists() {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                let part = path.with_extension(format!("part-{}", std::process::id()));
                std::fs::write(&part, text).unwrap();
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).unwrap();
                std::fs::rename(&part, &path).unwrap();
            }
            path
        })
        .clone()
}

/// Single-quoted for sh.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
