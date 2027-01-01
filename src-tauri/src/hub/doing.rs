//! A working session's label (#2038): what it's doing, from its live stream where Cue has one (a hosted session's), else
//! from the end of its log (activity.rs); how long it has been quiet; and what Cue can't hear it through. Each change
//! of a label goes in labels.log, with when it happened and when Cue read it: the gap tells a slow model from a late
//! copy of its log.

use super::*;
use crate::hosted::{HostedEvent, Live};
use crate::transcript::{describe_tool, describe_writing, REPLY_WRITTEN};

/// Thinking or writing with nothing new for this long: said, with for how long.
const QUIET_AFTER_MS: u64 = 25_000;
/// More of a block it's still writing is noted this often at most.
const MORE_EVERY_MS: u64 = 5_000;

/// Whether `doing` is a tool at work: silent until it's done, so its own time says enough.
fn runs_a_tool(doing: &str) -> bool {
    ["Running", "Using", "Delegating", "Reading", "Searching", "Finding", "Looking"].iter().any(|w| doing.starts_with(w))
}

/// A line of labels.log. A command is left out (it can hold a secret): what kind of step it was is enough here.
fn label_line(sid: &str, from: &str, doing: &str, happened: u64, read: u64) -> String {
    let at = crate::send_timing::stamp;
    let label = if doing.starts_with("Running: ") { "Running a command" } else { doing };
    format!("{} {} label={label:?} from={from} happened={} read-after={}ms", at(read), sid.get(..8).unwrap_or(sid), at(happened), read as i64 - happened as i64)
}

pub(super) fn log_label(sid: &str, from: &str, doing: &str, happened: u64, read: u64) {
    // A line with no time of its own happened as it was read, as far as Cue can tell.
    crate::send_timing::write_in("labels.log", &label_line(sid, from, doing, if happened == 0 { read } else { happened }, read));
}

impl Hub {
    /// What a hosted session is writing just now, said by its live stream as it begins each block.
    pub(super) fn hosted_live(&self, sid: &str, live: &Live) {
        let now = now_ms();
        // Words from the API: a request it was retrying got through (#2043).
        self.retrying(sid, None);
        let doing = match live {
            Live::Thinking => "Thinking…".to_string(),
            Live::Reply => "Writing its reply…".to_string(),
            Live::Tool { name, file } => describe_writing(name, file),
            Live::Done => REPLY_WRITTEN.to_string(),
            Live::More => {
                if self.read(|st| st.sessions.get(sid).is_some_and(|s| now.saturating_sub(s.heard_ms) >= MORE_EVERY_MS)) {
                    self.write(|st| st.sessions.live_doing(sid, None, now));
                }
                return;
            }
        };
        self.live_label(sid, &doing, now);
    }

    /// The same from a hosted Claude Code's or Codex's whole steps: a tool it called now runs, one that came back
    /// leaves it thinking, and so do words it has finished.
    pub(super) fn hosted_step_label(&self, origin: &Origin, e: &HostedEvent) {
        if !matches!(origin.harness.as_str(), "claude" | "codex") {
            return;
        }
        let doing = match e {
            HostedEvent::ToolCall { name, input, .. } if name == "apply_patch" => {
                let file = input["file_path"].as_str().unwrap_or_default();
                describe_writing("Edit", file)
            }
            HostedEvent::ToolCall { name, input, .. } => describe_tool(&serde_json::json!({ "name": name, "input": input })),
            HostedEvent::ToolResult { .. } | HostedEvent::Said { .. } => "Thinking…".to_string(),
            _ => return,
        };
        self.live_label(&origin.session_id, &doing, now_ms());
    }

    /// Session `sid` retrying a request Claude couldn't get through (`r`), or not (None: it got through, from its live
    /// stream or its log). While it retries its label is only that ("No connection · try 4 of 10", #2043).
    pub(super) fn retrying(&self, sid: &str, r: Option<crate::logs::usage::Retry>) {
        let r = r.map(|r| self.named_down(sid, r));
        let line = r.as_ref().map(|r| r.line());
        if !self.write(|st| st.sessions.set_retry(sid, r)) {
            return;
        }
        if let Some(line) = line {
            log_label(sid, "retry", &line, now_ms(), now_ms());
        }
        self.changed();
    }

    fn live_label(&self, sid: &str, doing: &str, now: u64) {
        if self.write(|st| st.sessions.live_doing(sid, Some(doing), now)) {
            log_label(sid, "stream", doing, now, now);
            self.changed();
        }
    }

    /// Every second, for each working session: whether it has gone quiet, and whether Cue can hear it at all.
    pub(super) fn note_silence(&self, now: u64) {
        let working: Vec<crate::sessions::Session> = self.read(|st| st.sessions.all().into_iter().filter(|s| s.state == "working").collect());
        // Looked at with the store let go: these read other locks.
        let seen: Vec<(String, u64, &'static str)> = working.iter().map(|s| (s.origin.session_id.clone(), quiet_from(s, now), self.unheard_through(s))).collect();
        let changed = self.write(|st| {
            seen.iter().fold(false, |any, (sid, quiet, unheard)| {
                // One that left "working" since has nothing to say here.
                let still = st.sessions.state(sid).as_deref() == Some("working");
                still && (st.sessions.set_quiet(sid, *quiet) | st.sessions.set_unheard(sid, unheard, now)) || any
            })
        });
        if changed {
            self.changed();
        }
    }

    /// What stands between Cue and working session `s` now: the connection to its machine, or the copy of its log
    /// (not while its live stream says what it does), or Cue's own answer to its step not getting there (#2079). "":
    /// nothing.
    fn unheard_through(&self, s: &crate::sessions::Session) -> &'static str {
        let machine = s.origin.machine.as_str();
        if machine.is_empty() {
            return "";
        }
        let down = crate::hosted::link_down(machine);
        // One Cue hosts there is heard over that connection alone, whatever the machine's own check says.
        let lost = if s.origin.hosted && down.is_some() { down == Some(true) } else { self.read(|st| machine_quiet_since(st, machine)).is_some() };
        if lost {
            "connection"
        } else if !s.doing_live && crate::machines::log_mirror::copy_stopped(&s.origin.transcript_path) {
            "log"
        } else if crate::machines::hooks::answer_late(&s.origin.session_id) {
            "answer"
        } else {
            ""
        }
    }
}

/// Since when `s` has been quiet, as its line says it: 0 while it isn't, or while a tool or a compaction runs.
fn quiet_from(s: &crate::sessions::Session, now: u64) -> u64 {
    if s.compacting_ms > 0 || runs_a_tool(&s.doing) {
        return 0;
    }
    let heard = s.heard_ms.max(s.doing_ms).max(s.since_ms);
    let quiet = crate::slept::awake_ms(&s.origin.machine, heard, now);
    if quiet >= QUIET_AFTER_MS { heard } else { 0 }
}

/// A hosted Claude's window by the model it was started on (it has no status line to say it): known when the model's
/// name says it; on another model than its log's last, not known until it says (its first turn's end).
pub(super) fn window_at_launch(sid: &str, spec: &crate::hosted::Spec, log: &str) {
    let in_args = || spec.args.iter().position(|a| a == "--model").and_then(|i| spec.args.get(i + 1));
    let Some(model) = spec.model.as_ref().filter(|m| !m.is_empty()).or_else(in_args) else { return };
    if let Some(window) = crate::hosted::window_named(model) {
        crate::logs::steps::set_window(sid, window);
    } else if crate::logs::steps::model_as_logged(log).is_some_and(|was| was != *model) {
        crate::logs::steps::set_window(sid, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_label_change_is_logged_with_when_it_happened_and_when_it_was_read() {
        let l = label_line("0123456789", "log", "Thinking…", 1_000_000, 1_042_500);
        assert!(l.contains(" 01234567 label=\"Thinking…\" from=log happened=") && l.ends_with(" read-after=42500ms"), "{l}");
        assert!(l.contains(&crate::send_timing::stamp(1_000_000)) && l.starts_with(&crate::send_timing::stamp(1_042_500)), "both times: {l}");
        // A machine whose clock is ahead: the gap is under zero, and says so.
        assert!(label_line("s", "log", "Thinking…", 2_000, 1_000).ends_with("read-after=-1000ms"));
        assert!(!label_line("s", "log", "Running: deploy --token abc", 1, 2).contains("abc"), "never the command itself");
    }

    /// A working Claude session with an empty log, Cue's clock frozen at the real time (the log's own time is real).
    /// Most of these are #2036's tests that failed before the fix, by what they show.
    fn working(tag: &str, hosted: bool, machine: &str, run: impl FnOnce(&Hub, &Origin, &std::path::Path, &crate::clock::fake::Fake)) {
        let dir = std::env::temp_dir().join(format!("cue-doing-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let real = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let clock = crate::clock::fake::Fake::frozen(real);
        clock.install();
        let hub = Hub::new(None);
        let path = dir.join(format!("s-{tag}.jsonl"));
        std::fs::write(&path, "").unwrap();
        let o = Origin { session_id: format!("s-{tag}"), harness: "claude".into(), cwd: "/x/proj".into(), transcript_path: path.to_string_lossy().into(), hosted, machine: machine.into(), ..Default::default() };
        hub.mark_state(&o, "working");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&hub, &o, &path, &clock)));
        crate::clock::fake::Fake::uninstall();
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
        if let Err(e) = ran {
            std::panic::resume_unwind(e);
        }
    }

    fn add(path: &std::path::Path, mut line: serde_json::Value) {
        use std::io::Write;
        line["timestamp"] = crate::testing::transcript::iso(now_ms()).into();
        writeln!(std::fs::OpenOptions::new().append(true).open(path).unwrap(), "{line}").unwrap();
    }

    fn yours(path: &std::path::Path, text: &str) {
        add(path, json!({ "type": "user", "message": { "content": text } }));
    }

    fn says(path: &std::path::Path, text: &str, stop: &str) {
        add(path, json!({ "type": "assistant", "message": { "stop_reason": stop, "content": [{ "type": "text", "text": text }] } }));
    }

    fn of(hub: &Hub, o: &Origin) -> crate::sessions::Session {
        hub.read(|st| st.sessions.get(&o.session_id).cloned()).unwrap()
    }

    fn live(hub: &Hub, o: &Origin, l: Live) {
        hub.on_hosted(o, 0.0, HostedEvent::Live(l));
    }

    #[test]
    fn a_finished_line_isnt_called_writing_and_its_silence_is_said_after_25_seconds() {
        working("long", false, "", |hub, o, path, clock| {
            yours(path, "yes");
            clock.advance(3000);
            says(path, "On it.", "tool_use");
            let wrote = now_ms();
            hub.refresh_activity();
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).quiet_ms), ("Thinking…", 0));
            clock.advance(24_000);
            hub.refresh_activity();
            assert_eq!(of(hub, o).quiet_ms, 0, "not yet");
            clock.advance(2_000);
            hub.refresh_activity();
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).quiet_ms), ("Thinking…", wrote), "quiet since its last line");
            // A tool at work is silent till it's done: its own time says enough.
            add(path, json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "cargo test" } }] } }));
            hub.refresh_activity();
            clock.advance(60_000);
            hub.refresh_activity();
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).quiet_ms), ("Running: cargo test", 0));
        });
    }

    #[test]
    fn a_message_it_takes_while_working_clears_the_label_before_it() {
        working("prompt", false, "", |hub, o, path, clock| {
            add(path, json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "ls" } }] } }));
            hub.refresh_activity();
            assert_eq!(of(hub, o).doing, "Running: ls");
            clock.advance(5000);
            yours(path, "the second");
            let at = now_ms();
            hub.refresh_activity();
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).doing_ms), ("Thinking…", at), "timed from your message");
        });
    }

    #[test]
    fn a_label_from_before_a_compact_doesnt_come_back_after_it() {
        for hosted in [false, true] {
            working(&format!("compact-{hosted}"), hosted, "", |hub, o, path, clock| {
                add(path, json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t", "name": "Bash", "input": { "command": "ls" } }] } }));
                hub.refresh_activity();
                assert_eq!(of(hub, o).doing, "Running: ls");
                if hosted {
                    hub.on_hosted(o, 0.0, HostedEvent::Compacting { done: false });
                } else {
                    hub.event(o.clone(), "compacting", String::new(), vec![], "");
                }
                clock.advance(30_000);
                add(path, json!({ "type": "system", "subtype": "compact_boundary", "compactMetadata": { "trigger": "auto", "postTokens": 9000 } }));
                add(path, json!({ "type": "user", "isCompactSummary": true, "message": { "content": "This session is being continued." } }));
                if hosted {
                    hub.on_hosted(o, 0.0, HostedEvent::Compacting { done: true });
                }
                let done = now_ms();
                hub.refresh_activity();
                clock.advance(3000);
                hub.refresh_activity();
                let s = of(hub, o);
                assert_eq!((s.compacting_ms, s.doing.as_str(), s.doing_ms), (0, "Thinking…", done), "hosted: {hosted}");
            });
        }
    }

    #[test]
    fn a_turn_end_that_never_comes_is_noticed_within_two_minutes() {
        working("end", true, "", |hub, o, path, clock| {
            yours(path, "yes");
            clock.advance(2000);
            says(path, "Done.", "end_turn");
            hub.refresh_activity();
            assert_eq!(of(hub, o).doing, REPLY_WRITTEN);
            clock.advance(120_000);
            hub.refresh_activity();
            assert_eq!(of(hub, o).state, "waiting", "its reply ended two minutes ago: its turn is over (#2039)");
        });
    }

    #[test]
    fn a_hosted_sessions_label_follows_its_live_stream_not_its_log() {
        working("stream", true, "", |hub, o, path, clock| {
            says(path, "On it.", "tool_use");
            hub.refresh_activity();
            clock.advance(20_000);
            hub.on_hosted(o, 0.0, HostedEvent::ToolCall { id: "t1".into(), name: "Bash".into(), input: json!({ "command": "cargo test" }), agent: None });
            clock.advance(60_000);
            hub.refresh_activity();
            assert_eq!(of(hub, o).doing, "Running: cargo test", "its log hasn't got that line yet");
            hub.on_hosted(o, 0.0, HostedEvent::ToolResult { id: "t1".into(), output: json!("ok"), failed: false, agent: None });
            assert_eq!(of(hub, o).doing, "Thinking…");
            live(hub, o, Live::Reply);
            assert_eq!(of(hub, o).doing, "Writing its reply…");
            hub.on_hosted(o, 0.0, HostedEvent::Said { text: "I'll write it down.".into(), agent: None });
            assert_eq!(of(hub, o).doing, "Thinking…", "those words are whole: it isn't writing them any more");
            live(hub, o, Live::Tool { name: "Write".into(), file: String::new() });
            assert_eq!(of(hub, o).doing, "Writing a file…");
            live(hub, o, Live::Tool { name: "Write".into(), file: "/x/notes.md".into() });
            let began = now_ms();
            // A long file: pieces keep coming, so it isn't quiet; then they stop.
            for _ in 0..8 {
                clock.advance(6_000);
                live(hub, o, Live::More);
            }
            hub.refresh_activity();
            let s = of(hub, o);
            assert_eq!((s.doing.as_str(), s.doing_ms, s.quiet_ms), ("Writing notes.md", began, 0));
            clock.advance(26_000);
            hub.refresh_activity();
            assert_eq!(of(hub, o).quiet_ms, now_ms() - 26_000, "nothing new since the last piece");
            // The next turn starts with nothing of this one.
            hub.mark_state(o, "waiting");
            hub.mark_state(o, "working");
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).doing_live, of(hub, o).quiet_ms), ("", false, 0));
        });
    }

    #[test]
    fn a_step_you_said_yes_to_is_what_it_goes_on_with() {
        working("asked", true, "", |hub, o, _, clock| {
            hub.on_hosted(o, 0.0, HostedEvent::ToolCall { id: "t1".into(), name: "Bash".into(), input: json!({ "command": "make" }), agent: None });
            hub.mark_state(o, "deciding");
            assert_eq!(of(hub, o).doing, "", "it's waiting on you");
            hub.mark_state(o, "working");
            clock.advance(60_000);
            hub.refresh_activity();
            assert_eq!((of(hub, o).doing.as_str(), of(hub, o).quiet_ms), ("Running: make", 0));
            // A new turn starts with nothing.
            hub.mark_state(o, "waiting");
            hub.mark_state(o, "working");
            assert_eq!(of(hub, o).doing, "");
        });
    }

    #[test]
    fn a_lost_connection_and_a_stopped_log_copy_are_said_and_so_is_their_end() {
        working("unheard", false, "box", |hub, o, path, clock| {
            hub.write(|st| machine_quiet_from(st, "box", now_ms()));
            let lost = now_ms();
            hub.note_silence(now_ms());
            assert_eq!(of(hub, o).unheard, "", "a moment's drop isn't worth a word");
            clock.advance(6_000);
            hub.note_silence(now_ms());
            assert_eq!((of(hub, o).unheard.as_str(), of(hub, o).unheard_ms), ("connection", lost));
            hub.write(|st| machine_back(st, "box"));
            hub.note_silence(now_ms());
            assert_eq!((of(hub, o).unheard.as_str(), of(hub, o).unheard_ms), ("", 0));
            crate::machines::log_mirror::a_stopped_copy(&path.to_string_lossy());
            hub.note_silence(now_ms());
            clock.advance(6_000);
            hub.note_silence(now_ms());
            assert_eq!(of(hub, o).unheard, "log");
        });
    }

    #[test]
    fn a_hosted_session_starts_with_its_launch_models_window() {
        working("launch", true, "", |_, o, path, _| {
            add(path, json!({ "type": "assistant", "message": { "model": "claude-doing-l", "content": [], "usage": { "input_tokens": 170_000 } } }));
            let log = path.to_string_lossy().into_owned();
            let on = |model: &str| {
                let spec = crate::hosted::Spec { agent: crate::hosted::Agent::Claude, cwd: "/x".into(), start: crate::hosted::Start::Resume(o.session_id.clone()), permissions: String::new(), model: None, args: vec!["--model".into(), model.into()], program: crate::hosted::Program::Agent, machine: String::new() };
                window_at_launch(&o.session_id, &spec, &log);
                crate::logs::steps::context_pct(&log)
            };
            assert_eq!(on("claude-doing-l"), None, "its name doesn't say");
            assert_eq!(on("claude-doing-l[1m]"), Some(17));
            assert_eq!(on("claude-doing-l"), Some(17), "the same model: what it said still holds");
            assert_eq!(on("claude-other"), None, "another model: not known until it says");
        });
    }

    #[test]
    fn a_hosted_session_is_measured_by_the_window_it_says_itself() {
        working("window", true, "", |hub, o, path, _| {
            add(path, json!({ "type": "assistant", "message": { "model": "claude-doing-w", "content": [], "usage": { "input_tokens": 170_000 } } }));
            let pct = || crate::logs::steps::context_pct(&path.to_string_lossy());
            crate::logs::steps::set_window("another-on-the-same-model", 1_000_000);
            assert_eq!(pct(), None, "tokens until it's known");
            hub.on_hosted(o, 0.0, HostedEvent::Window { tokens: 200_000 });
            assert_eq!(pct(), Some(85));
        });
    }
}
