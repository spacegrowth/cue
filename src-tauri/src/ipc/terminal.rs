//! Cue's own shells (the floating terminal), the window's own commands, and dictation.

use super::blocking;
use crate::terminal::shells;
use crate::terminal::term;
use crate::terminal::dictation;
use crate::hub::Hub;
use std::sync::Arc;
use tauri::{Emitter, Manager};

/// The mic button: start or stop dictating (words arrive as "dictation" events). Starting starts a helper; `turns`
/// (hands-free, #1921): one that also says, at each pause, whether you've finished; `only_me` (hands-free, #1923):
/// one that writes down only your voice.
#[tauri::command]
pub(crate) async fn dictate_start(app: tauri::AppHandle, run: Option<u64>, turns: Option<bool>, only_me: Option<bool>) -> Result<(), String> {
    let (turns, only_me) = (turns.unwrap_or(false), only_me.unwrap_or(false));
    blocking(move || dictation::start(app.clone(), &app.state::<dictation::Dictation>(), run.unwrap_or(0), turns, only_me)).await?
}

/// Settings → Voice → Hands-free → Learn my voice (#1923): cue-voice learns it from a line you read aloud, each of its
/// lines a "voice-enroll" event for the window. True once learned, false when cancelled; the window redraws after,
/// so its voice.enrolled is as it is now.
#[tauri::command]
pub(crate) async fn voice_enroll(app: tauri::AppHandle, hub: tauri::State<'_, Arc<Hub>>) -> Result<bool, String> {
    let hub = hub.inner().clone();
    blocking(move || {
        let r = crate::voice::print::enroll(|line| {
            let _ = app.emit("voice-enroll", line);
        });
        hub.changed();
        r
    })
    .await?
}

/// Cancel learning your voice: nothing is saved.
#[tauri::command]
pub(crate) async fn voice_enroll_cancel() -> Result<(), String> {
    blocking(crate::voice::print::cancel).await
}

/// Forget my voice: the voice print goes, and hands-free writes down whoever it hears again.
#[tauri::command]
pub(crate) async fn voice_forget(hub: tauri::State<'_, Arc<Hub>>) -> Result<(), String> {
    let hub = hub.inner().clone();
    blocking(move || {
        let r = crate::voice::print::forget();
        hub.changed();
        r
    })
    .await?
}

#[tauri::command]
pub(crate) async fn dictate_stop(app: tauri::AppHandle) -> Result<(), String> {
    blocking(move || dictation::stop(&app.state::<dictation::Dictation>())).await
}

/// Listen's natural voices: a line to cue-speak (its lines come back as "speak" events), written to its
/// stdin (a pipe, which waits while the helper is busy).
#[tauri::command]
pub(crate) async fn speak_send(app: tauri::AppHandle, line: serde_json::Value) -> Result<(), String> {
    blocking(move || crate::terminal::speak::send(app.clone(), &app.state::<crate::terminal::speak::Speak>(), &line)).await?
}

/// A turn of hands-free's, in the voice log by name (voice/turn_log.rs, #2057): never what was said.
#[tauri::command]
pub(crate) async fn hands_free_log(event: String, turn: u64) -> Result<(), String> {
    blocking(move || crate::voice::turn_log::write(&event, turn)).await?
}

/// Listen started: whatever is playing (a video, music) paused while it reads (terminal/music.rs).
#[tauri::command]
pub(crate) async fn music_hold() -> Result<(), String> {
    blocking(crate::terminal::music::hold).await
}

/// Listen is done: what it paused plays again.
#[tauri::command]
pub(crate) async fn music_release() -> Result<(), String> {
    blocking(crate::terminal::music::release).await
}

/// A shell of Cue's own (the floating terminal's tabs), `id` from the window, in `cwd` (home when that
/// isn't a folder). Written to, resized and closed with term_write / term_resize / term_close by its id.
/// Its output's generation, this Mac's short host name, for its tab ("mac: ~"), and whether it's in tmux
/// (`kept`: quitting Cue doesn't end it). One still running in tmux is attached again, as it was.
#[tauri::command]
pub(crate) async fn shell_open(app: tauri::AppHandle, id: String, cwd: String, cols: u16, rows: u16) -> Result<serde_json::Value, String> {
    let (gen, kept) = blocking(move || shells::open(app, &id, &cwd, cols, rows)).await??;
    let host = crate::machines::hooks::hostname();
    Ok(serde_json::json!({ "gen": gen, "kept": kept, "host": host.split('.').next().unwrap_or(&host) }))
}

/// The shells still running in tmux, oldest first ({id, name, cwd}), and this Mac's short host name:
/// the window gives each its tab back.
#[tauri::command]
pub(crate) async fn shell_list(app: tauri::AppHandle) -> serde_json::Value {
    let list = blocking(move || shells::list(app)).await.unwrap_or_default();
    let host = crate::machines::hooks::hostname();
    serde_json::json!({ "shells": list, "host": host.split('.').next().unwrap_or(&host) })
}

/// A shell's tab renamed ("" for none): kept with the shell, for the next Cue.
#[tauri::command]
pub(crate) async fn shell_name(id: String, name: String) {
    let _ = blocking(move || shells::rename(&id, &name)).await;
}

/// ⌘K in a shell in tmux.
#[tauri::command]
pub(crate) async fn shell_clear(id: String) -> Result<(), String> {
    blocking(move || shells::clear(&id)).await?
}

// The three window commands below stay sync, on the window's thread: they only ask the window itself
// (AppKit's, main-thread work Tauri would send there anyway) and take no lock of Cue's.

/// ⌘W outside Cue's terminal: the window hides, as closing it does (Cue keeps running).
#[tauri::command]
pub(crate) fn hide_window(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Esc in full screen: the window leaves it (the board follows, as it does for ⌃⌘F).
#[tauri::command]
pub(crate) fn set_fullscreen(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    app.get_webview_window("main").ok_or("no window")?.set_fullscreen(on).map_err(|e| e.to_string())
}

/// Whether the window is full screen, which the board follows (⌃⌘F, the green button, View → Enter Full Screen).
#[tauri::command]
pub(crate) fn is_fullscreen(app: tauri::AppHandle) -> Result<bool, String> {
    app.get_webview_window("main").ok_or("no window")?.is_fullscreen().map_err(|e| e.to_string())
}

/// What you type in the built-in terminal: an error within 2 s when its client isn't reading, and at once
/// after that until term_resume (term::write). Waited for without a thread (not the blocking pool, which a
/// busy hub can fill): a keystroke never queues behind other commands' work. Two writes in flight at once
/// could land in either order: the window sends a terminal's next only once the last is back (ui/invoke.js).
#[tauri::command]
pub(crate) async fn term_write(session_id: String, data: String) -> Result<(), String> {
    term::write(&session_id, &data).await
}

/// Typing into it again after its input stopped (term_write failed): what was waiting to go in is dropped.
#[tauri::command]
pub(crate) async fn term_resume(session_id: String) -> Result<(), String> {
    term::resume(&session_id)
}

/// Its new size: two short locks (the open terminals', its pty's) and an ioctl, never waited on.
#[tauri::command]
pub(crate) async fn term_resize(session_id: String, cols: u16, rows: u16) -> Result<(), String> {
    term::resize(&session_id, cols, rows)
}

/// Close a terminal by its id. A shell's tab closed: the shell ends. `gen`: the opening the window means (the `gen`
/// shell_open answered with), when it has it: then a newer one, opened since, stays (term::close_if); without it,
/// whatever is open or opening goes.
#[tauri::command]
pub(crate) async fn term_close(session_id: String, gen: Option<u64>) -> Result<(), String> {
    blocking(move || match gen {
        _ if session_id.starts_with(shells::PREFIX) => shells::close(&session_id),
        Some(g) if g > 0 => term::close_if(&session_id, g),
        _ => term::close(&session_id),
    })
    .await
}
