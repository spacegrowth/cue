//! What Cue sets going when it opens: the Tauri app itself (its plugins, commands, menu and window events,
//! here), then, once the window exists, everything that runs alongside it, in this order: the window's own
//! setup (window.rs), Cue's folder and hooks, the hub, the watchers that bring sessions and machines back
//! (watchers.rs), the background tickers (tickers.rs), voice and the work done only outside a quiet test
//! instance.

mod tickers;
mod watchers;
mod edit;
mod guard;
mod start_colour;
pub(crate) mod web_store;
pub(crate) mod window;

use crate::hub::Hub;
use crate::ipc::*;
use crate::terminal::{self, dictation};
use crate::{config, db, extensions, hook, logs, notify, quit, server, voice::talk};
use std::sync::Arc;
use tauri::Manager;

// E2E_DEBUG_ONLY: a release build never carries the end-to-end tests' WebDriver server.
#[cfg(all(feature = "e2e", not(debug_assertions)))]
compile_error!("the `e2e` feature puts a WebDriver server in the app: debug builds only");

/// The app, built: its plugins, the window's commands, what runs once the window exists (`setup`), the menu
/// bar and what closing the window does.
/// Set by an update that starts Cue while another app is in front (scripts/self-install.sh, install.sh, and the
/// built-in updater in ipc/updates.rs): Cue starts behind that app, never taking the front window or the keyboard.
pub(crate) const STARTED_BEHIND: &str = "CUE_LAUNCH_BACKGROUND";

/// Whether `STARTED_BEHIND`'s value says to start behind: "1" only.
pub(crate) fn started_behind(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|v| v == "1")
}

/// `behind`: started behind the app in front (`STARTED_BEHIND`): Cue doesn't bring itself forward as it opens.
pub(crate) fn build(behind: bool) -> tauri::App {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!behind);
    #[cfg(not(target_os = "macos"))]
    let _ = behind;
    // The end-to-end tests (tests/e2e) drive this window through a WebDriver server inside the app, on
    // 127.0.0.1 at TAURI_WEBDRIVER_PORT. Only a debug build with the `e2e` feature has it (see E2E_DEBUG_ONLY).
    #[cfg(feature = "e2e")]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    let commands = commands();
    // The optional add-on (built in with the `ext` feature): its own commands, if any, and its part of the window's files.
    #[cfg(feature = "ext")]
    let commands = crate::ext::handler(commands);
    // A mini window calls only what it needs of them (guard.rs).
    let commands = guard::mini_kept_to_theirs(commands);
    // The window's files: a copy taken from the main line in place of the built-in ones, when one is served (live_ui.rs).
    let mut context = crate::install::live_ui::wrap(tauri::generate_context!());
    // A Cue with a folder of its own keeps what its window remembers apart from every other's: its window is
    // made in `setup`, with that store, not from the config (web_store.rs).
    web_store::hold_windows(&mut context);
    #[cfg(feature = "ext")]
    let context = crate::ext::with_ui(context);
    builder
        .manage(dictation::Dictation::default())
        .manage(terminal::speak::Speak::default())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Cue reopens its main window at the size and place you left it; no other window is kept (window.rs).
        .plugin(window::saved_places().build())
        // Extension pages: cueext://localhost/<name>/…, from <Cue's folder>/extensions (extensions.rs).
        .register_uri_scheme_protocol("cueext", |_ctx, req| extensions::serve(req))
        // Cue's windows go nowhere but Cue's own pages (guard.rs).
        .plugin(guard::navigation())
        .invoke_handler(commands)
        .setup(setup)
        .menu(window::app_menu)
        .on_menu_event(window::on_menu_event)
        // Which windows have their page in (edit.rs: an Edit command to one still loading is skipped, not crashed on).
        // and, for the main window, which process its page runs in (sampled when the main thread stalls, locking/sample.rs).
        .on_page_load(|webview, payload| {
            let finished = matches!(payload.event(), tauri::webview::PageLoadEvent::Finished);
            edit::page_load(webview.label(), finished);
            #[cfg(target_os = "macos")]
            if finished && webview.label() == "main" {
                let _ = webview.with_webview(|wv| crate::locking::sample::page_process(crate::locking::sample::pid_of(wv.inner())));
            }
        })
        .on_window_event(window::on_window_event)
        .build(context)
        .expect("error while building Cue")
}

/// The window's commands.
fn commands() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        // Read's Ask (#1016): which session wrote a doc. On a line of its own, off the long list below.
        doc_writer,
        // Hands-free's turns in the voice log (#2057).
        hands_free_log,
        // Settings' Hear it, for the sound when a session needs you (#2010).
        hear_needs_sound,
        // Cancel on a message still on its way (#1790).
        cancel_send,
        // Dismiss on a message that didn't go (#2196).
        dismiss_unsent,
        // Edit and Cancel on a message queued in a Claude Code session Cue runs (#2023).
        take_back_queued,
        move_to_cue, move_to_terminal, park_session, resume_parked, unpark_session, closed_sessions, closed_ids, resume_closed, park_closed, machines_list, machine_add, machine_remove, machine_rename, machine_set, machine_check, machine_login, machine_setup, machine_install, run_line, unhold_message,send_held_now, send_at, send_at_drop, send_at_now, hide_window, set_fullscreen, is_fullscreen, term_write, term_resume, term_resize, term_close, shell_open, shell_list, shell_name, shell_clear, adopt_session, session_command, session_commands, models_list, set_later, set_watch, set_starred, set_pinned, btw, connect_agent, update_check, update_install, session_steps, session_steps_before, step_detail, session_bg_history, session_bg_helper, insight_state, insight_log, insight_counts, insights_summary, insight_delegate, insight_host_skills, handoff_sent, handoff_cue, handoff_continue, handoff_fresh, handoff_keep, ahead_watch, mcp_for, mcp_set, mcp_restart, restart_session, mcp_apply, mcp_apply_clear, mcp_live, mcp_act, mcp_signed_in, mcp_set_up, mcp_for_folder, mcp_set_folder, folders_under, folders_existing, send_queued_now, ext_settings, ext_set, push_words_found, team_action, team_diff_stat, team_diff, team_mode, crew_commit, crew_review, crew_go_back, desk_send, desk_set_lead, desk_set_lead_machine, desk_lead_before, desk_start, desk_reopen, desk_rename, desk_set_folder, desk_delete, desk_close, ask_before_set, desk_lands_set, desk_lands_plan, desk_lands_undo, desk_card_set, desk_look, desk_look_rows, desk_model_set, desk_old_copies, desk_old_copies_list, desk_build_files, desk_build_files_set, desk_away_set, desk_away_sweep, desk_held_answer, desk_give_finding, desk_pause, desk_give, desk_member, desk_add, desk_item_act, desk_install_now, desk_install_log, desk_looks_right, desk_clear_checks, desk_clear_undo, desk_commit_undo,desk_item_diff, desk_item_way, desk_preview, desk_done, desk_all, desk_moves, desk_moves_clear, desk_calls_keep, desk_undo, team_hand_out_preview, team_hand_out, focus_live, close_session, delete_session, new_session, fork_session, agents_installed, search, session_log, session_log_page, transcript_page, resume_session, rename_session, rename_dismiss, dictate_start, dictate_stop, voice_enroll, voice_enroll_cancel, voice_forget, speak_send, quit_check, quit_now, host_status, host_restart, music_hold, music_release, interrupt_session, slow_send, open_link, read_doc, write_doc, peek_file, recent_docs, image_data, get_state, state_drawn, history_item, respond, dismiss, send_to_back, unqueue_review, forget_session, focus_session, focus_session_id, choose_option, send_to_session, reply, clipboard_image, clipboard_files, clipboard_has_picture, copy_text, page_look_said, set_setting, get_drafts, set_draft, test_notification, extensions::ext_list, extensions::ext_log, extensions::ext_enable, extensions::ext_activity, extensions::ext_reveal, extensions::ext_git, extensions::diff_git, extensions::ext_program, project_for_folder, crate::mini::mini_shape, crate::mini::mini_key, crate::mini::mini_open_in_cue, crate::mini::mini_reading, chats_open, loops_list, loop_save, loop_save_live, loop_rules, loop_note, loop_note_del, loop_delete, loop_close, loop_pin, loop_checks, loop_runs, loop_run_diff, loop_start, loop_act, loop_decide, loop_templates, loop_draft, loop_draft_steps, loop_start_draft, loop_ready_draft, loop_draft_progress, inbox_list, inbox_mark, inbox_clear, inbox_restore, inbox_dismiss, pick_folder, pick_file]
}

/// Everything that runs once the window exists, in the order it starts.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    web_store::make_held_windows(app)?;
    quit_if_another_cue_runs();
    // Your theme's colour on the window before its first frame (#1079), not a blank white or Moss.
    start_colour::apply(app);
    window::prepare(app);
    settle_folder_and_hooks();
    // The soak's chaos knobs that run on their own (debug builds, when set).
    crate::chaos::start();
    // The words Cue keeps out of pushes by itself, worked out ahead on a thread of their own, so no commit or push
    // waits on GitHub for them (desk/hub/landing/found_words.rs).
    crate::desk::found_words::keep_warm();
    let hub = Arc::new(Hub::new(Some(app.handle().clone())));
    app.manage(hub.clone());
    // A Desk saved with a project that isn't its folder's gets its folder's, once (#1869).
    crate::desk::hub::core::spaces::settle_projects_later(&hub);
    // One made for a folder on another machine before its sessions started there starts them there (#2116).
    crate::desk::hub::lead::start_there::settle_later(&hub);
    quit::on_signals(app.handle().clone());
    // Past its memory limit, or with the test run that started it gone, Cue quits itself (self_watch.rs).
    let quitting = app.handle().clone();
    crate::self_watch::start(move || quitting.exit(0));
    reattach_then_watch(&hub, app.handle().clone());
    talk::start(app, hub.clone());
    #[cfg(feature = "ext")]
    crate::ext::start(app, hub.clone());
    crate::slept::load();
    tauri::async_runtime::spawn(server::watch(hub.clone()));
    if std::env::var_os("CUE_QUIET").is_none() {
        start_background_work(app.handle());
    }
    // What was waiting before the restart: the Dock badge shows it now.
    hub.show_waiting();
    // Up: the commit this Cue runs, for an install that started it to see it came up (self_install; else it puts
    // the old Cue back).
    crate::install::self_install::note_running();
    tickers::usage_file(&hub);
    tickers::install_line(&hub);
    tickers::inbox_sweep(&hub);
    tickers::inbox_screen(&hub);
    if std::env::var_os("CUE_QUIET").is_none() {
        tickers::updates(app.handle());
    }
    // Settings → Mini window: Cue at the edge of your screen (off unless you turned it on).
    crate::mini::apply(app.handle());
    // A quiet test instance keeps its windows out of your way.
    if std::env::var_os("CUE_QUIET").is_some() {
        window::hide(app);
    }
    Ok(())
}

/// Another Cue already runs on this folder (a dev build started without a CUE_HOME of its own): this one goes
/// before it touches anything there, its hooks, sessions or chats (#812).
fn quit_if_another_cue_runs() {
    if server::another_cue_runs(5_000) {
        eprintln!(
            "cue: another Cue already runs on {}; this one quits so it can't overwrite that Cue's chats and sessions. Quit the other first, or give this one its own folder with CUE_HOME.",
            server::cue_dir().display()
        );
        std::process::exit(1);
    }
}

/// Hosted sessions cue-host kept running while Cue was away: picked up before anything can be sent to them
/// (a send meanwhile waits), on a thread of their own: with many it takes seconds, and the window takes no
/// click or key while this thread waits (#456). What came after them still does, in the same order.
fn reattach_then_watch(hub: &Arc<Hub>, handle: tauri::AppHandle) {
    hub.reattach_hosted_then(move |hub| {
        // Loops that were running carry on from the round they were in (hub/loops/).
        hub.loops_hub_up();
        watchers::bring_back(hub);
        // Events from the agents on your machines (+ New → Machine), over SSH, and their sessions' logs.
        // A test instance (CUE_HOME) watches its machines only when asked (CUE_TEST_MACHINES).
        if std::env::var_os("CUE_HOME").is_none() || std::env::var_os("CUE_TEST_MACHINES").is_some() {
            watchers::machines(hub);
        }
        tickers::serve_socket(hub, &handle);
        tickers::local_reads(hub);
        tickers::remote_reads(hub);
    });
}

/// Cue's folder where it belongs and the agents' hooks pointing at this copy of Cue.
fn settle_folder_and_hooks() {
    // One-time move from ~/.cue to Application Support (skipped when CUE_HOME is set).
    if std::env::var_os("CUE_HOME").is_none() {
        let old = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cue");
        if let Some(old) = server::move_from_old_folder(&old, &server::cue_dir()) {
            db::rewrite_paths(&format!("{old}/"), &format!("{}/", server::cue_dir().display()));
            // Its settings moved with it: read from where they are now.
            config::refresh();
        }
    }
    // Point the hook shim at this copy of Cue (wherever the app lives now).
    hook::write_shim();
    // Connected with an older Cue: add the hooks this one needs (a test instance leaves yours alone).
    if std::env::var_os("CUE_QUIET").is_none() && std::env::var_os("CUE_HOME").is_none() {
        config::refresh_hooks();
    }
}

/// What only a real (not quiet) Cue starts: notifications, the background indexes, Open at login.
fn start_background_work(app: &tauri::AppHandle) {
    notify::init(app);
    logs::archive::start(); // older Claude Code sessions, indexed by name in the background
    logs::turns::start(); // every session's turns, for the Insights tab, in the background
    // At launch: Cue turns on "Open at login" the first time (it's the default; Settings can undo it).
    config::login::first_run();
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    #[test]
    fn cue_starts_behind_only_when_an_update_says_so() {
        assert!(super::started_behind(Some(OsStr::new("1"))));
        for no in [None, Some(OsStr::new("")), Some(OsStr::new("0")), Some(OsStr::new("yes"))] {
            assert!(!super::started_behind(no), "{no:?}");
        }
    }
}
