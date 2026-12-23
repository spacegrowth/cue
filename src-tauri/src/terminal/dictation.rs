//! Dictation: the mic button in a text box. Runs cue-listen (the Swift helper shipped next to Cue's
//! binary, using Apple's on-device speech recognition) and forwards each update to the window as a
//! "dictation" event: {"text", "final"}, {"listening": true}, {"error"}, and {"done": true} at the end.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

/// The running helper's stdin (closing it tells cue-listen to stop and send its final text), and the run the
/// window started it for: every event of its carries that run.
#[derive(Default)]
pub struct Dictation(Mutex<Option<(ChildStdin, Arc<AtomicU64>)>>);

/// A helper's line with the run it belongs to (#1914): a helper that was stopped still sends its final text and its
/// "done" a moment later, and the window must not take those for the one it started since. 0: no run given.
fn tagged(mut v: serde_json::Value, run: u64) -> serde_json::Value {
    if run != 0 {
        if let Some(o) = v.as_object_mut() {
            o.insert("run".into(), run.into());
        }
    }
    v
}

fn helper() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = exe.parent().ok_or("no app folder")?.join("cue-listen");
    if p.exists() { Ok(p) } else { Err("dictation isn't installed with this build of Cue".into()) }
}

/// `turns`: hands-free's, which also says at each pause whether you've finished ({"turn": …}, #1921). A helper
/// already listening goes on as it was started. `only_me` (#1923): only speech in your voice is written down.
pub fn start(app: AppHandle, d: &Dictation, run: u64, turns: bool, only_me: bool) -> Result<(), String> {
    let mut slot = crate::locking::lock(&d.0, "dictation");
    if let Some((_, tag)) = slot.as_ref() {
        tag.store(run, Ordering::Relaxed); // already listening: its words are this run's from here on
        return Ok(());
    }
    // cue-voice's (NVIDIA's model) once talking is on, else an add-on's own, else cue-listen (all the same lines).
    #[cfg(feature = "ext")]
    let own = crate::voice::talk::dictation(turns, only_me).or_else(crate::ext::dictation);
    #[cfg(not(feature = "ext"))]
    let own = crate::voice::talk::dictation(turns, only_me);
    let mut cmd = match own { Some(c) => c, None => Command::new(helper()?) };
    let mut child: Child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let tag = Arc::new(AtomicU64::new(run));
    *slot = child.stdin.take().map(|i| (i, tag.clone()));
    let out = child.stdout.take().ok_or("no output from the dictation helper")?;
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                let _ = app.emit("dictation", tagged(v, tag.load(Ordering::Relaxed)));
            }
        }
        let _ = child.wait();
        {
            // It may have stopped on its own. Only its own slot: one started since (stop, then start again before
            // this one quit) keeps listening.
            let d = app.state::<Dictation>();
            let mut slot = crate::locking::lock(&d.0, "dictation");
            if slot.as_ref().is_some_and(|(_, t)| Arc::ptr_eq(t, &tag)) {
                slot.take();
            }
        }
        let _ = app.emit("dictation", tagged(serde_json::json!({"done": true}), tag.load(Ordering::Relaxed)));
    });
    Ok(())
}

/// Stop listening; the final text still arrives as an event, then {"done": true}.
pub fn stop(d: &Dictation) {
    crate::locking::lock(&d.0, "dictation").take(); // dropping stdin closes it
}

#[cfg(test)]
mod tests {
    use super::tagged;
    use serde_json::json;

    #[test]
    fn a_helpers_lines_carry_the_run_the_window_started_it_for() {
        assert_eq!(tagged(json!({"text": "keep the gap", "final": true}), 7), json!({"text": "keep the gap", "final": true, "run": 7}));
        assert_eq!(tagged(json!({"done": true}), 7), json!({"done": true, "run": 7}));
        // No run given (an older window): the line as it came.
        assert_eq!(tagged(json!({"done": true}), 0), json!({"done": true}));
    }
}
