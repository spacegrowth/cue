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
    /// Asked what it is before a session starts on a machine (hosted/agent_check.rs): a version, and help naming the
    /// options Cue starts Claude Code with.
    pub const ASKED: &str = "case \"${1:-}\" in --version) echo '2.1.999 (Claude Code)'; exit 0 ;; --help) echo '  --input-format --output-format --verbose --include-partial-messages --replay-user-messages --permission-prompts --permission-prompt-tool --session-id -r, --resume --permission-mode --model --settings'; exit 0 ;; esac";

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

    /// Say Claude's first line (`init`) for the conversation it was started on (`--session-id` or `--resume`).
    pub fn say_init(self) -> Self {
        self.step(r#"sid=$(awk 'p{print;exit} /^--session-id$|^--resume$/{p=1}' "$DIR/args"); printf '{"type":"system","subtype":"init","session_id":"%s","model":"claude-haiku-5-5"}\n' "$sid""#.into())
    }

    /// Wait for Cue's next message and take it, echoing it back as Claude does (`--replay-user-messages`).
    pub fn take(self) -> Self {
        self.step(r#"upto '"type":"user"'; printf '%s\n' "$l" | sed 's/^{/{"isReplay":true,/'"#.into())
    }

    /// Run `cmd` (sh) in the folder it was started in, as a tool call would; what it printed kept in `$DIR/ran`.
    pub fn run(self, cmd: &str) -> Self {
        self.step(format!("( {cmd} ) >>\"$DIR/ran\" 2>&1"))
    }

    /// End the turn saying `text`, which the shell expands inside double quotes first (so `$(git rev-parse HEAD)`
    /// names the commit just made); `\n` in it is a JSON newline. No `"` or `'` in it.
    pub fn finish_sh(self, text: &str) -> Self {
        let said = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"@T@"}]}}"#;
        let result = r#"{"type":"result","subtype":"success","result":"@T@","total_cost_usd":0.01}"#;
        // Each line single-quoted for sh, the text spliced in double-quoted (expanded).
        let line = |l: &str| format!("'{}'", l.replace("@T@", "'\"$t\"'"));
        self.step(format!("t=\"{text}\"; printf '%s\\n' {} {}", line(said), line(result)))
    }

    /// About to run Bash `cmd`: asks Cue first (a `can_use_tool` request `id`, then waits for the answer) unless what
    /// Claude Code goes by says not to ask: `--permission-mode` or `--dangerously-skip-permissions` on its line,
    /// else `permissions.defaultMode` from --settings or the settings files (bypassPermissions or dontAsk: no ask), or an allow
    /// entry `Bash(<cmd>…)` in the user's or the folder's settings. Whether it asked: `$DIR/asked` ("yes"/"no").
    pub fn bash_unless_settings_allow(self, id: &str, cmd: &str) -> Self {
        let ask = serde_json::json!({ "type": "control_request", "request_id": id, "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": cmd }, "tool_use_id": format!("t-{id}") } });
        // Claude Code's order: the launch line (--permission-mode, --settings as JSON or a file, --allowedTools) over
        // the folder's local and shared settings over the user's.
        let script = r#"flagset=$(awk 'p{print;exit} /^--settings$/{p=1}' "$DIR/args"); case "$flagset" in "{"*) printf '%s\n' "$flagset" > "$DIR/flag-settings" ;; "") : > "$DIR/flag-settings" ;; *) cat "$flagset" > "$DIR/flag-settings" 2>/dev/null ;; esac
awk 'p&&/^--/{exit} p{print} /^--allowedTools$|^--allowed-tools$/{p=1}' "$DIR/args" > "$DIR/allowed-tools"
modeof() { grep -o '"defaultMode"[^,}]*' "$1" 2>/dev/null | head -1 | sed 's/.*: *"//; s/".*//'; }
mode=$(awk 'p{print;exit} /^--permission-mode$/{p=1}' "$DIR/args"); grep -qx -- --dangerously-skip-permissions "$DIR/args" && mode=bypassPermissions
for f in "$DIR/flag-settings" .claude/settings.local.json .claude/settings.json "$HOME/.claude/settings.json"; do [ -n "$mode" ] || mode=$(modeof "$f"); done
echo "$mode" > "$DIR/mode"
allowed=no; cat "$DIR/flag-settings" "$DIR/allowed-tools" .claude/settings.local.json .claude/settings.json "$HOME/.claude/settings.json" 2>/dev/null | grep -qF @PAT@ && allowed=yes
grep -qF @BARE@ "$DIR/allowed-tools" && allowed=yes
case "$mode" in bypassPermissions|dontAsk) allowed=yes ;; esac
if [ "$allowed" = yes ]; then echo no > "$DIR/asked"; else echo yes > "$DIR/asked"; printf '%s\n' @ASK@; upto control_response; fi"#;
        self.step(script.replace("@PAT@", &q(&format!("\"Bash({cmd}"))).replace("@BARE@", &q(&format!("Bash({cmd}"))).replace("@ASK@", &q(&ask.to_string())))
    }

    /// Wait for a request of Cue's own containing `part` (a `control_request`), then after `ms` answer it, as Claude
    /// Code does, with `response` under the request's own id.
    pub fn answer_control(self, part: &str, ms: u64, response: Value) -> Self {
        let line = serde_json::json!({ "type": "control_response", "response": { "subtype": "success", "request_id": "@ID@", "response": response } }).to_string();
        let (before, after) = line.split_once("@ID@").unwrap_or((&line, ""));
        self.step(format!(
            "upto {}; id=$(printf '%s' \"$l\" | sed 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/'); sleep {}; printf '%s%s%s\\n' {} \"$id\" {}",
            q(part),
            ms as f64 / 1000.0,
            q(before),
            q(after)
        ))
    }

    /// Exit with `code` there and then, input still open.
    pub fn exit(self, code: i32) -> Self {
        self.step(format!("exit {code}"))
    }

    fn step(mut self, s: String) -> Self {
        self.steps.push(s);
        self
    }

    /// Its folder here (what it hears is kept in it when it runs here).
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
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
            "#!/bin/sh\n{asked}\nDIR={dir}\nprintf '%s\\n' \"$@\" > \"$DIR/args\"\nprintf '%s\\n' \"${{CUE_HOSTED:-}}\" \"${{TMUX:-}}\" > \"$DIR/env\"\n: > \"$DIR/input\"\n\
             one() {{ IFS= read -r l || exit 0; printf '%s\\n' \"$l\" >> \"$DIR/input\"; }}\n\
             upto() {{ while one; do case \"$l\" in *\"$1\"*) return ;; esac; done; }}\n\
             {steps}\nwhile one; do :; done\n",
            dir = q(&self.dir.to_string_lossy()),
            steps = self.steps.join("\n"),
            asked = Self::ASKED,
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

/// The one program every stand-in links to: it runs the steps beside the link it was started by (`$0`). Kept in your
/// temp folder, not the run's own, which goes with the run (scripts/test-runner.sh says yours in CUE_TEST_KEPT_TMP,
/// #1997), under a fixed name (a new one if its text changes), so every run, and every copy of the tests at once, starts the same
/// program macOS has already checked. Written whole, then renamed into place, so it's never seen half written.
pub(crate) fn runner() -> PathBuf {
    static RUNNER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    RUNNER
        .get_or_init(|| {
            let text = "#!/bin/sh\nexec /bin/sh \"${0%/*}/steps\" \"$@\"\n";
            let kept = std::env::var_os("CUE_TEST_KEPT_TMP").map_or_else(std::env::temp_dir, PathBuf::from);
            let path = kept.join("cue-fake-claude-run").join("claude-1");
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
