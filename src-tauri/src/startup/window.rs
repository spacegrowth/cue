//! The window's side of starting and running: its first setup, the menu bar, what closing it does, and
//! what Cue does when it's reopened from the Dock or quits.

use crate::{hub, locking};
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

/// The window's first setup: the main thread watched, no WebRTC, the text size you chose.
pub(super) fn prepare(app: &tauri::App) {
    // A main thread that stops answering (the beachball) is logged with the locks held at the time.
    let main = app.handle().clone();
    locking::probe::watch_main(Box::new(move |f| main.run_on_main_thread(f).is_ok()));
    // No WebRTC in Cue's web view: Cue doesn't use it, and it's the one way out an extension's page
    // would otherwise have (a STUN or TURN request to a server of its choosing, which no page policy
    // stops). Extensions can read your code (git.read); nothing they read may leave this Mac.
    #[cfg(target_os = "macos")]
    if let Some(w) = app.get_webview_window("main") {
        no_webrtc(&w);
        swipe_back_forward(&w);
    }
    crate::apply_zoom(app.handle());
}

/// The window whose size and place Cue keeps and puts back at the next start.
const KEEPS_PLACE: &str = "main";

/// Cue reopens its main window at the size and place you left it, and only that one (#2145). The window-state
/// plugin shows and focuses, as it is made, a window it kept as shown: any other window (the notch's, which place
/// themselves at their display's top, #1795; a helper made hidden) would come up in front of you by itself.
pub(crate) fn saved_places() -> tauri_plugin_window_state::Builder {
    tauri_plugin_window_state::Builder::default().with_filter(|label| label == KEEPS_PLACE)
}

/// Hide the window (a quiet test instance).
pub(super) fn hide(app: &tauri::App) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// A two-finger swipe on the trackpad goes back and forward, as in Safari (#998): WebKit's own gesture over the
/// web view's history, which the window fills with the places you went to (ui/app/goback.js).
#[cfg(target_os = "macos")]
fn swipe_back_forward(w: &tauri::WebviewWindow) {
    let _ = w.with_webview(|wv| unsafe {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};
        let wk = wv.inner() as *mut AnyObject;
        if wk.is_null() {
            return;
        }
        let has: bool = msg_send![&*wk, respondsToSelector: sel!(setAllowsBackForwardNavigationGestures:)];
        if has {
            let _: () = msg_send![&*wk, setAllowsBackForwardNavigationGestures: true];
        }
    });
}

/// Switch WebRTC off for this web view (WebKit's peer-connection preference), where WebKit has it.
#[cfg(target_os = "macos")]
fn no_webrtc(w: &tauri::WebviewWindow) {
    let _ = w.with_webview(|wv| unsafe {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};
        let wk = wv.inner() as *mut AnyObject;
        if wk.is_null() {
            return;
        }
        let config: *mut AnyObject = msg_send![&*wk, configuration];
        let prefs: *mut AnyObject = if config.is_null() { std::ptr::null_mut() } else { msg_send![&*config, preferences] };
        if prefs.is_null() {
            return;
        }
        let has: bool = msg_send![&*prefs, respondsToSelector: sel!(_setPeerConnectionEnabled:)];
        if has {
            let _: () = msg_send![&*prefs, _setPeerConnectionEnabled: false];
        }
    });
}

/// The menu bar's menus: Tauri's default ones, but Close (⌘W) is Cue's own: it goes to the window
/// ("close-key"), where inside Cue's terminal it closes the tab you're in, elsewhere it hides the window
/// as before. (Cue's terminal's shells run in tmux: quitting never asks, they carry on.) Cut, Copy, Paste and
/// Select All are Cue's own too, guarded against a page still loading (edit.rs). Go has Back (⌘[) and Forward (⌘]),
/// as in Finder: they go to the window ("go-back" / "go-forward"), which steps through the places you went to
/// (ui/app/goback.js). The window takes the keys itself first, so in a box you're typing in they stay the box's.
pub(super) fn app_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    let pkg = app.package_info();
    let about = AboutMetadata { name: Some(pkg.name.clone()), version: Some(pkg.version.to_string()), ..Default::default() };
    Menu::with_items(app, &[
        &Submenu::with_items(app, pkg.name.clone(), true, &[
            &P::about(app, None, Some(about))?,
            &P::separator(app)?,
            &P::services(app, None)?,
            &P::separator(app)?,
            &P::hide(app, None)?,
            &P::hide_others(app, None)?,
            &P::separator(app)?,
            &MenuItem::with_id(app, "app-quit", "Quit Cue", true, Some("CmdOrCtrl+Q"))?,
        ])?,
        &Submenu::with_items(app, "File", true, &[&MenuItem::with_id(app, "app-close", "Close", true, Some("CmdOrCtrl+W"))?])?,
        &edit_menu(app)?,
        &Submenu::with_items(app, "View", true, &[&P::fullscreen(app, None)?])?,
        &Submenu::with_items(app, "Go", true, &[
            &MenuItem::with_id(app, "go-back", "Back", true, Some("CmdOrCtrl+["))?,
            &MenuItem::with_id(app, "go-forward", "Forward", true, Some("CmdOrCtrl+]"))?,
        ])?,
        &Submenu::with_items(app, "Window", true, &[&P::minimize(app, None)?, &P::maximize(app, None)?])?,
    ])
}

/// Edit: WebKit's Undo and Redo, then Cue's own guarded Cut, Copy, Paste and Select All (edit.rs).
fn edit_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Submenu<tauri::Wry>> {
    use tauri::menu::{IsMenuItem, MenuItem, PredefinedMenuItem as P, Submenu};
    let fixed = [P::undo(app, None)?, P::redo(app, None)?, P::separator(app)?];
    let own = super::edit::ITEMS.iter().map(|(id, title, key, _)| MenuItem::with_id(app, *id, *title, true, Some(*key))).collect::<tauri::Result<Vec<_>>>()?;
    let mut items: Vec<&dyn IsMenuItem<tauri::Wry>> = fixed.iter().map(|i| i as &dyn IsMenuItem<tauri::Wry>).collect();
    items.extend(own.iter().map(|i| i as &dyn IsMenuItem<tauri::Wry>));
    Submenu::with_items(app, "Edit", true, &items)
}

/// Quit Cue (⌘Q), pass Close (⌘W), Back (⌘[) or Forward (⌘]) to the window, or a guarded Edit command (edit.rs).
pub(super) fn on_menu_event(app: &tauri::AppHandle, event: tauri::menu::MenuEvent) {
    if super::edit::on_menu(app, event.id().as_ref()) {
        return;
    }
    match event.id().as_ref() {
        "app-quit" => quit_asked(app),
        "app-close" => {
            use tauri::Emitter;
            let _ = app.emit_to("main", "close-key", ());
        }
        id @ ("go-back" | "go-forward") => {
            use tauri::Emitter;
            let _ = app.emit_to("main", id, ());
        }
        _ => {}
    }
}

/// ⌘Q: Cue quits, unless that would end sessions it runs itself (`asks_before_quitting`).
fn quit_asked(app: &tauri::AppHandle) {
    if !asks_before_quitting(app) {
        app.exit(0);
    }
}

/// Quitting would end sessions Cue runs itself (cue-host couldn't be reached when they started): the window comes
/// forward and asks, naming them (hub/quitting.rs), and true. False: nothing would end, quit away.
fn asks_before_quitting(app: &tauri::AppHandle) -> bool {
    let ends = app.try_state::<Arc<hub::Hub>>().map(|h| h.ends_with_cue()).unwrap_or_default();
    if ends.is_empty() {
        return false;
    }
    use tauri::Emitter;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    let _ = app.emit_to("main", "quit-ask", ends);
    true
}

/// Closing the window keeps Cue running (it must stay up to receive requests).
pub(super) fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if window.label() != "main" {
            return;
        }
        api.prevent_close();
        let _ = window.hide();
    }
}

/// Cue quitting, or opened again from the Dock.
pub(crate) fn on_run_event(handle: &tauri::AppHandle, event: RunEvent) {
    match event {
        // Quit from the Dock, or at logout (Cue's own exits carry a code, ⌘Q asks in quit_asked): held, and the
        // window asks, when it would end sessions Cue runs itself.
        RunEvent::ExitRequested { code: None, api, .. } => {
            if asks_before_quitting(handle) {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            // What changed since the last draw is saved before Cue goes.
            if let Some(hub) = handle.try_state::<Arc<hub::Hub>>() {
                // The lines an agent just wrote are carried out first (#2073).
                hub.carried_before_quit();
                hub.save_live_and_wait();
                // Hosted sessions cue-host runs go on (the next Cue picks them up); any run as Cue's own children end
                // with it (their conversations stay: each comes back paused).
                hub.hosted().close_all();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => {
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    use tauri_plugin_window_state::{AppHandleExt, StateFlags};

    /// #2145: with the plugin Cue starts with, only the main window is kept. A window made hidden (a notch window, a
    /// helper) is never tracked, so nothing of it is saved, and nothing puts it back, shows it or brings it to the front.
    #[test]
    fn only_the_main_window_keeps_its_place() {
        let file = std::env::temp_dir().join(format!("cue-window-places-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let plugin = super::saved_places().with_filename(file.to_string_lossy()).build();
        let app = tauri::test::mock_builder().plugin(plugin).build(tauri::test::mock_context(tauri::test::noop_assets())).unwrap();
        for label in ["main", "mini", "mini-2", "helper"] {
            WebviewWindowBuilder::new(&app, label, WebviewUrl::default()).visible(false).focused(false).build().unwrap();
        }
        app.handle().save_window_state(StateFlags::all()).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let _ = std::fs::remove_file(&file);
        let kept: Vec<&String> = saved.as_object().unwrap().keys().collect();
        assert_eq!(kept, ["main"], "the main window comes back where it was; no other window is kept or put back");
    }
}
