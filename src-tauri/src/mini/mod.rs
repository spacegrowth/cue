//! The mini window: Cue at the edge of your screen while you work in another app, so a session that needs you
//! can be read and answered without bringing the whole window forward. Settings → Mini window: Off or the notch (a
//! dark island that drops the chat; the right edge's rail was taken out, #1755). The page is `ui/mini.html`; it
//! gets the same `state` the window gets and calls the same commands (reply, respond), so nothing here knows about
//! sessions.
//!
//! One window per display (`mini`, `mini-1`, …), each its own page, always shown, Cue's window in front or not.
//!
//! The window never takes the app forward: a click in it leaves the app you're in active (macos.rs), and it
//! takes the keyboard only while you're typing in its box.

#[cfg(target_os = "macos")]
mod macos;

use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// The first mini window's label (on the first display, the notch's island); the others are
/// `mini-1`, `mini-2`, … (capabilities/mini.json says what of Tauri's they may use; startup/guard.rs, which of Cue's
/// commands).
pub(crate) const LABEL: &str = "mini";

/// A display (or its room), in points from the main display's top left: left, top, width, height.
type Rect = (f64, f64, f64, f64);

/// Where the mini window lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Off = 0,
    Notch = 1,
}

/// The shape open now (Off: none).
static OPEN: AtomicU8 = AtomicU8::new(Mode::Off as u8);
/// The pointer-watching thread is running (started once, with the first mini window).
static FOLLOWING: AtomicBool = AtomicBool::new(false);

/// Each mini window open now, by label.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// The display it's on.
    display: Rect,
    /// Where it is now (as mini_shape placed it; None: hidden). Kept here so the pointer watch never asks the
    /// window (each ask is a round trip through the main thread).
    frame: Option<Rect>,
    /// The display's menu bar as last looked at (None: hidden, as in a full-screen app's Space). When it comes back
    /// or goes, the window is placed again (#1795).
    bar: Option<f64>,
}
static SLOTS: Mutex<Option<HashMap<String, Slot>>> = Mutex::new(None);

fn slots<R>(f: impl FnOnce(&mut HashMap<String, Slot>) -> R) -> R {
    let mut g = crate::locking::lock(&SLOTS, "mini windows");
    f(g.get_or_insert_with(HashMap::new))
}

/// Its page (the hash names the shape for the page).
const PAGE: &str = "mini.html#notch";

/// Settings → Mini window (`mini.mode`): "off" (the default) or "notch" (a saved "rail" is the notch now).
pub(crate) fn mode() -> Mode {
    if crate::config::mini_mode_of(&crate::config::load()) == "notch" { Mode::Notch } else { Mode::Off }
}

fn label_for(i: usize) -> String {
    if i == 0 { LABEL.to_string() } else { format!("{LABEL}-{i}") }
}

/// Is `label` a mini window's (`mini`, `mini-1`, …)?
pub(crate) fn is_mini(label: &str) -> bool {
    label == LABEL || label.strip_prefix("mini-").is_some_and(|n| n.parse::<usize>().is_ok())
}

/// The mini window as the setting has it now: opened or closed.
pub(crate) fn apply(app: &AppHandle) {
    let want = mode();
    let open = OPEN.load(Ordering::SeqCst);
    if open == want as u8 && (want == Mode::Off || app.get_webview_window(LABEL).is_some()) {
        return;
    }
    close_all(app);
    OPEN.store(Mode::Off as u8, Ordering::SeqCst);
    if want == Mode::Off || std::env::var_os("CUE_QUIET").is_some() {
        return;
    }
    OPEN.store(want as u8, Ordering::SeqCst);
    // One window on each display, the notch's island: opening a chat on one folds any other
    // (mini_reading), so only one is ever open.
    reconcile(app);
    #[cfg(target_os = "macos")]
    if !FOLLOWING.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        let _ = std::thread::Builder::new().name("cue-mini-follow".into()).spawn(move || follow(app));
    }
}

fn close_all(app: &AppHandle) {
    for (label, w) in app.webview_windows() {
        if is_mini(&label) {
            let _ = w.destroy();
        }
    }
    slots(|s| s.clear());
}

/// The displays, in order (left to right, then top to bottom), each with its room.
fn displays(app: &AppHandle) -> Vec<(Rect, Rect)> {
    let mut all: Vec<(Rect, Rect)> = app.available_monitors().ok().unwrap_or_default().iter().map(|m| (points(m), room(m))).collect();
    all.sort_by(|a, b| a.0 .0.total_cmp(&b.0 .0).then(a.0 .1.total_cmp(&b.0 .1)));
    all
}

/// The notch: a window on each display there is now (one opened for a display that came, closed for one that
/// went), each told to place itself again. True when anything changed.
fn reconcile(app: &AppHandle) -> bool {
    if OPEN.load(Ordering::SeqCst) != Mode::Notch as u8 {
        return false;
    }
    let all = displays(app);
    // None while the displays sleep: the windows stay as they are, and are looked at again a few seconds on.
    if all.is_empty() {
        return false;
    }
    let mut changed = false;
    for (i, (d, r)) in all.iter().enumerate() {
        let label = label_for(i);
        let bar = shown_bar(*d, *r);
        let had = slots(|s| s.get(&label).copied());
        let open = app.get_webview_window(&label).is_some();
        if open && had.is_some_and(|h| h.display == *d && h.bar == bar) {
            keep_in_place(app, &label);
            continue;
        }
        if open && had.is_some_and(|h| h.display == *d) {
            // The same display, its menu bar back or gone (a full-screen app's Space, a display waking): placed and
            // measured again, so the island never keeps a height or a place from while the menu bar was hidden.
            eprintln!("[cue] mini window {label}: the menu bar is {bar:?} now, placed again");
        } else {
            changed = true;
            eprintln!("[cue] mini window {label}: on the display at {},{} ({}×{})", d.0, d.1, d.2, d.3);
        }
        if open {
            slots(|s| s.insert(label.clone(), Slot { display: *d, frame: None, bar }));
            use tauri::Emitter;
            let _ = app.emit_to(label.as_str(), "mini-place", ());
        } else if let Err(e) = open_window(app, &label, *d, bar) {
            eprintln!("[cue] mini window: {e}");
        }
    }
    for (label, w) in app.webview_windows() {
        let n = label.strip_prefix("mini-").and_then(|n| n.parse::<usize>().ok());
        if n.is_some_and(|n| n >= all.len()) {
            let _ = w.destroy();
            slots(|s| s.remove(&label));
            changed = true;
        }
    }
    changed
}

/// How often the pointer is looked for while it isn't over a mini window.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(700);
/// How often while it's over one: its page is told where, for hovering.
const TRACK_EVERY: std::time::Duration = std::time::Duration::from_millis(120);
/// The displays are looked at every so many looks.
const LOOKS_PER_CHECK: u32 = 7;

/// Watches the pointer for the pages (a window that doesn't take the keyboard gets no hover from WebKit until
/// it's clicked): over which mini window, and where. Every few looks: the displays (a window for each).
#[cfg(target_os = "macos")]
fn follow(app: AppHandle) {
    use tauri::Emitter;
    let (mut over, mut asked): (Option<String>, u32) = (None, 0);
    loop {
        std::thread::sleep(if over.is_some() { TRACK_EVERY } else { LOOK_EVERY });
        if OPEN.load(Ordering::SeqCst) == Mode::Off as u8 {
            over = None;
            continue;
        }
        let p = macos::pointer();
        let frames: Vec<(String, Rect)> = slots(|s| s.iter().filter_map(|(l, x)| Some((l.clone(), x.frame?))).collect());
        let now = frames.iter().find_map(|(l, f)| inside(*f, p).map(|xy| (l.clone(), xy)));
        if let Some(was) = over.as_ref().filter(|w| now.as_ref().map(|n| &n.0) != Some(*w)) {
            let _ = app.emit_to(was.as_str(), "mini-pointer", serde_json::json!({ "out": true }));
        }
        if let Some((l, (x, y))) = &now {
            let _ = app.emit_to(l.as_str(), "mini-pointer", serde_json::json!({ "x": x, "y": y }));
        }
        over = now.map(|n| n.0);
        if over.is_some() {
            continue;
        }
        asked = (asked + 1) % LOOKS_PER_CHECK;
        if asked == 0 {
            reconcile(&app);
        }
    }
}

fn inside((x, y, w, h): Rect, (px, py): (f64, f64)) -> Option<(f64, f64)> {
    (px >= x && px < x + w && py >= y && py < y + h).then_some((px - x, py - y))
}

fn open_window(app: &AppHandle, label: &str, display: Rect, bar: Option<f64>) -> tauri::Result<()> {
    slots(|s| s.insert(label.to_string(), Slot { display, frame: None, bar }));
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(PAGE.into()));
    // The main window's store, so the mini window remembers what it does (startup/web_store.rs).
    if let Some(id) = crate::startup::web_store::id() {
        b = b.data_store_identifier(id);
    }
    let w = b
        .title("Cue")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false)
        .inner_size(4.0, 200.0)
        .build()?;
    #[cfg(target_os = "macos")]
    macos::settle(&w);
    Ok(())
}

/// A frame between Cue's coordinates (from the main display's top left, down) and AppKit's (from its bottom left,
/// up), either way: `main_h` is the main display's height.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn flip((x, y, w, h): Rect, main_h: f64) -> Rect {
    (x, main_h - y - h, w, h)
}

/// A window is somewhere other than where it was put (macOS moved it: a display gone and back, waking, a Space
/// change), by more than a point.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn moved(want: Rect, now: Rect) -> bool {
    let far = |a: f64, b: f64| (a - b).abs() > 1.0;
    far(want.0, now.0) || far(want.1, now.1) || far(want.2, now.2) || far(want.3, now.3)
}

/// The window `label` back where it was put, when macOS has moved it since (#1857: placed once, the island was
/// never looked at again until its size changed, and stayed halfway down the screen).
fn keep_in_place(app: &AppHandle, label: &str) {
    let Some(want) = slots(|s| s.get(label).and_then(|x| x.frame)) else { return };
    let Some(w) = app.get_webview_window(label) else { return };
    #[cfg(target_os = "macos")]
    if let Some(now) = macos::frame_now(&w) {
        if moved(want, now) {
            eprintln!("[cue] mini window {label}: found at {now:?}, not {want:?}: placed again");
            macos::frame(&w, want);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (w, want);
}

fn points(m: &tauri::Monitor) -> Rect {
    let s = m.scale_factor();
    let (p, z) = (m.position(), m.size());
    (p.x as f64 / s, p.y as f64 / s, z.width as f64 / s, z.height as f64 / s)
}

/// A display's room: without the menu bar and the Dock.
fn room(m: &tauri::Monitor) -> Rect {
    let s = m.scale_factor();
    let a = m.work_area();
    (a.position.x as f64 / s, a.position.y as f64 / s, a.size.width as f64 / s, a.size.height as f64 / s)
}

/// A window's display is no longer one of the displays there are now (none at all: asleep, so kept as it is).
fn stale(display: Rect, now: &[Rect]) -> bool {
    !now.is_empty() && !now.contains(&display)
}

/// Where a window `w` wide goes on `display`: centred at its top, under the notch.
fn place((x, y, sw, _): Rect, w: f64) -> (f64, f64) {
    (x + (sw - w) / 2.0, y)
}

/// Move and size a mini window, in points.
fn set_frame(win: &tauri::WebviewWindow, r: Rect) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    macos::frame(win, r);
    #[cfg(not(target_os = "macos"))]
    {
        win.set_size(tauri::LogicalSize::new(r.2, r.3)).map_err(|e| e.to_string())?;
        win.set_position(tauri::LogicalPosition::new(r.0, r.1)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The page's size for what it shows now (the island, the chat), in points; `show` false hides it. Placed at the
/// top of its own display; says the notch it grows out of (`notch`), for the page.
#[tauri::command]
pub(crate) async fn mini_shape(app: AppHandle, window: tauri::WebviewWindow, w: f64, h: f64, show: bool) -> Result<Value, String> {
    let r = shape(&app, &window, w, h, show);
    if let Err(e) = &r {
        eprintln!("[cue] mini window {}: couldn't place it: {e}", window.label());
    }
    r
}

fn shape(app: &AppHandle, window: &tauri::WebviewWindow, w: f64, h: f64, show: bool) -> Result<Value, String> {
    let app = app.clone();
    let window = window.clone();
    let label = window.label().to_string();
    let hide = |win: &tauri::WebviewWindow| {
        slots(|s| s.get_mut(&label).map(|x| x.frame = None));
        win.hide().map_err(|e| e.to_string())
    };
    if !show {
        hide(&window)?;
        return Ok(serde_json::json!({}));
    }
    let mut display = slots(|s| s.get(&label).map(|x| x.display)).ok_or("not a mini window")?;
    // The displays changed since the window was given its own (one gone, the arrangement moved, waking): taken
    // again first, so the island is never placed by a display's old place (#1857).
    let now: Vec<Rect> = displays(&app).iter().map(|(d, _)| *d).collect();
    if stale(display, &now) {
        reconcile(&app);
        display = slots(|s| s.get(&label).map(|x| x.display)).ok_or("not a mini window")?;
    }
    let (w, h) = (w.clamp(1.0, display.2), h.clamp(1.0, display.3));
    let (x, y) = place(display, w);
    #[cfg(debug_assertions)]
    eprintln!("[cue] mini window {label} {w}×{h} at {x},{y}");
    set_frame(&window, (x, y, w, h))?;
    // Always there, Cue in front or not. Shown without ever taking the keyboard: Tauri's show() makes it the key
    // window, and when that ran each time Cue's window came forward, the two took focus from each other and you
    // couldn't type in Cue.
    slots(|s| s.get_mut(&label).map(|sl| sl.frame = Some((x, y, w, h))));
    #[cfg(target_os = "macos")]
    macos::show_quietly(&window);
    #[cfg(not(target_os = "macos"))]
    window.show().map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "notch": notch_of(&app, &window, display) }))
}

/// A display without a notch gets one of Cue's own, this wide, as tall as its menu bar.
const OWN_NOTCH_W: f64 = 185.0;

/// What macOS says about a display's top (macos.rs screen_top), in points from its left edge unless said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ScreenTop {
    /// Its size, in points.
    frame: (f64, f64),
    /// Pixels per point.
    scale: f64,
    /// safeAreaInsets.top: the strip the camera sits in (0: no notch on the screen).
    inset_top: f64,
    /// auxiliaryTopLeftArea and auxiliaryTopRightArea: (left edge, width) of the menu bar either side of the camera.
    left: (f64, f64),
    right: (f64, f64),
    /// The built-in panel's own size in pixels (None: not a built-in display).
    panel: Option<(f64, f64)>,
}

/// The top of a display, as the island takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Notch {
    /// A notch on the screen: the gap between the menu bar's halves, as wide and as tall as the camera's strip.
    Real { w: f64, h: f64 },
    /// A notched panel set to a size that keeps the screen below the camera (#1759): the camera is above the
    /// screen's top edge, in the black strip, so there's nothing on the screen to cover.
    BelowCamera,
    /// No notch at all (an external display, a Mac without one).
    None,
}

/// The notch from what macOS says. A notched panel's own pixels are taller for their width than the screen's points
/// when the screen stops below the camera (a 3024×1964 panel showing 1800×1125: about 74 pixels left above it).
fn notch_from(t: &ScreenTop) -> Notch {
    let gap = t.right.0 - (t.left.0 + t.left.1);
    if t.inset_top > 0.0 && t.left.1 > 0.0 && t.right.1 > 0.0 && gap > 0.0 {
        return Notch::Real { w: gap, h: t.inset_top };
    }
    match t.panel {
        Some((pw, ph)) if pw > 0.0 && t.frame.0 > 0.0 && ph / pw > t.frame.1 / t.frame.0 + 0.01 => Notch::BelowCamera,
        _ => Notch::None,
    }
}

/// The last measures logged for each display, so each is said once (and again when it changes).
static LOGGED: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// Each display's menu bar height as last seen shown, kept for while it's hidden.
static BARS: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);

/// The menu bar's height on `display` from its room (the screen without the menu bar and the Dock); None when it isn't
/// shown: a full-screen app's Space, a menu bar set to hide, a display waking, before macOS has measured it.
fn shown_bar(display: Rect, room: Rect) -> Option<f64> {
    Some(room.1 - display.1).filter(|h| (20.0..=44.0).contains(h))
}

/// The height the island takes from the menu bar: the one shown now, else the one last seen on that display (#1795:
/// read while the menu bar was hidden, the island took a guessed 24 points and kept it under a 30-point menu bar),
/// else 24, a Mac's menu bar without a notch.
fn menu_bar_height(shown: Option<f64>, last: Option<f64>) -> f64 {
    shown.or(last).unwrap_or(24.0)
}

/// The notch the island grows out of on `display`: { w, h, real, above }. A display without one gets Cue's own,
/// drawn at its top as tall as its menu bar; `above`: a notched Mac whose screen stops below the camera, where the
/// island shows nothing until something needs you (its counts) or you point at it.
fn notch_of(app: &AppHandle, window: &tauri::WebviewWindow, display: Rect) -> Value {
    #[cfg(target_os = "macos")]
    let top = macos::screen_top(window, (display.0, display.2, display.3));
    #[cfg(not(target_os = "macos"))]
    let top: Option<ScreenTop> = {
        let _ = window;
        None
    };
    let notch = top.as_ref().map(notch_from).unwrap_or(Notch::None);
    let shown = displays(app).iter().find(|(d, _)| *d == display).and_then(|(d, r)| shown_bar(*d, *r));
    let menu_bar = {
        let mut g = crate::locking::lock(&BARS, "mini menu bars");
        let seen = g.get_or_insert_with(HashMap::new);
        let key = format!("{display:?}");
        let h = menu_bar_height(shown, seen.get(&key).copied());
        seen.insert(key, h);
        h
    };
    let said = format!("{top:?} → {notch:?}, menu bar {menu_bar} (shown: {shown:?})");
    let was = {
        let mut g = crate::locking::lock(&LOGGED, "mini notch log");
        g.get_or_insert_with(HashMap::new).insert(format!("{display:?}"), said.clone())
    };
    if was.as_deref() != Some(said.as_str()) {
        eprintln!("[cue] mini window: the top of the display at {display:?}: {said}");
    }
    island_size(notch, menu_bar)
}

/// The island's size for `notch`: the notch's own, else Cue's own as tall as the menu bar.
fn island_size(notch: Notch, menu_bar: f64) -> Value {
    match notch {
        // The menu bar can stop a point below the camera's strip (a 16-inch Pro: strip 38, menu bar 39): the island
        // reaches the menu bar's bottom edge, so no sliver of menu bar shows under it (#1784).
        Notch::Real { w, h } => serde_json::json!({ "w": w, "h": h.max(menu_bar), "real": true, "above": false }),
        Notch::BelowCamera => serde_json::json!({ "w": OWN_NOTCH_W, "h": menu_bar, "real": false, "above": true }),
        Notch::None => serde_json::json!({ "w": OWN_NOTCH_W, "h": menu_bar, "real": false, "above": false }),
    }
}

/// The mini window takes the keyboard (you clicked into its box) or hands it back to the app you were in.
#[tauri::command]
pub(crate) async fn mini_key(window: tauri::WebviewWindow, on: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    macos::key(&window, on);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, on);
    Ok(())
}

/// The session whose chat this mini window shows now (None: folded): nothing about it is notified meanwhile.
/// Opened: the other displays' mini windows fold theirs, so only one chat is ever open.
#[tauri::command]
pub(crate) async fn mini_reading(app: AppHandle, window: tauri::WebviewWindow, session_id: Option<String>) -> Result<(), String> {
    use tauri::Emitter;
    let opened = session_id.as_deref().is_some_and(|s| !s.is_empty());
    let seen = crate::notify::reading(window.label(), session_id);
    if !seen.is_empty() {
        use tauri::Manager;
        let hub = app.state::<std::sync::Arc<crate::hub::Hub>>().inner().clone();
        hub.chats_seen(&seen);
    }
    if opened {
        let others: Vec<String> = slots(|s| s.keys().filter(|l| *l != window.label()).cloned().collect());
        for other in others {
            let _ = app.emit_to(other.as_str(), "mini-fold", ());
        }
    }
    Ok(())
}

/// Cue's own window, on a session's chat (the mini window's ⤢) or as it was (Open Cue); with `doc`, a markdown
/// file a reply named, open in its reader (a link clicked in the mini window); with `desk`, that Desk (the Desk
/// tab's ⤢ Open Desk), on its item `item` when given (a row of it clicked).
#[tauri::command]
pub(crate) async fn mini_open_in_cue(app: AppHandle, session_id: Option<String>, doc: Option<String>, desk: Option<String>, item: Option<String>) -> Result<(), String> {
    crate::show_main(&app, open_in_cue_select(session_id, doc, desk, item));
    Ok(())
}

/// What Cue's window is told to show (its "select" event): "k:{desk, item}" a Desk, "d:{sid, path}" a reply's
/// file, "s:<session>" a chat; None, the window as it was.
fn open_in_cue_select(session_id: Option<String>, doc: Option<String>, desk: Option<String>, item: Option<String>) -> Option<String> {
    let sid = session_id.filter(|s| !s.is_empty());
    match (desk.filter(|d| !d.is_empty()), &sid, doc) {
        (Some(d), _, _) => Some(format!("k:{}", serde_json::json!({ "desk": d, "item": item.unwrap_or_default() }))),
        (None, Some(s), Some(path)) => Some(format!("d:{}", serde_json::json!({ "sid": s, "path": path }))),
        (None, _, _) => sid.map(|s| format!("s:{s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f64, f64, f64, f64) = (0.0, 0.0, 1512.0, 982.0);

    #[test]
    fn open_in_cue_names_a_desk_a_file_or_a_chat() {
        let s = |x: &str| Some(x.to_string());
        // What it names, its kind and its words (their order in the line doesn't matter to Cue's window).
        let named = |line: Option<String>| {
            let line = line.expect("names something");
            let (kind, rest) = line.split_once(':').unwrap();
            (kind.to_string(), serde_json::from_str::<serde_json::Value>(rest).unwrap())
        };
        assert_eq!(named(open_in_cue_select(None, None, s("cue"), s("239"))), ("k".into(), serde_json::json!({ "desk": "cue", "item": "239" })));
        assert_eq!(named(open_in_cue_select(s("a"), None, s("cue"), None)), ("k".into(), serde_json::json!({ "desk": "cue", "item": "" })), "a Desk comes first");
        assert_eq!(named(open_in_cue_select(s("a"), s("x.md"), None, None)), ("d".into(), serde_json::json!({ "sid": "a", "path": "x.md" })));
        assert_eq!(open_in_cue_select(s("a"), None, s(""), None).as_deref(), Some("s:a"));
        assert_eq!(open_in_cue_select(None, None, None, None), None);
    }

    #[test]
    fn each_display_has_a_window_of_its_own() {
        assert_eq!((label_for(0), label_for(2)), ("mini".to_string(), "mini-2".to_string()));
        assert!(is_mini("mini") && is_mini("mini-3"));
        assert!(!is_mini("main") && !is_mini("mini-x") && !is_mini("minimal"));
    }

    /// Placing or showing the mini window never takes the keyboard (Cue's own window lost it at once, every
    /// time it came forward): no show() (Tao's is makeKeyAndOrderFront) and no focus anywhere here, and the one
    /// makeKeyAndOrderFront is in `key`, which runs only on a click into its box.
    #[test]
    fn placing_the_mini_window_never_takes_the_keyboard() {
        let here = include_str!("mod.rs");
        let mac = include_str!("macos.rs");
        let code = |src: &'static str| src.split("#[cfg(test)]").next().unwrap();
        for (name, src) in [("mod.rs", code(here)), ("macos.rs", code(mac))] {
            for banned in ["set_focus(", "makeKeyWindow", "activateIgnoringOtherApps"] {
                assert!(!src.contains(banned), "{name} has {banned}");
            }
        }
        let shows: Vec<_> = code(here).lines().filter(|l| l.contains(".show()") && !l.trim_start().starts_with("//")).collect();
        assert!(shows.iter().all(|l| l.trim_start().starts_with("window.show().map_err")), "{shows:?}");
        assert_eq!(code(here).matches("window.show()").count(), 1, "show() only off macOS");
        let lines: Vec<&str> = code(here).lines().collect();
        let at = lines.iter().position(|l| l.contains("window.show()")).unwrap();
        assert!(lines[at - 1].contains(r#"#[cfg(not(target_os = "macos"))]"#), "the one show() is the non-macOS path: {}", lines[at - 1]);
        let key_fn = mac.split("pub(super) fn key(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert_eq!(code(mac).matches("makeKeyAndOrderFront").count(), 1);
        assert!(key_fn.contains("makeKeyAndOrderFront"), "only `key` makes it the key window");
    }

    #[test]
    fn the_pointer_inside_the_window_is_given_from_its_corner() {
        let island = (4780.0, 564.0, 28.0, 161.0);
        assert_eq!(inside(island, (4790.0, 600.0)), Some((10.0, 36.0)));
        assert_eq!(inside(island, (4779.0, 600.0)), None);
        assert_eq!(inside(island, (4790.0, 725.0)), None, "just below it");
    }

    /// A display's top as macOS gives it: `frame` in points, a notch between menu bar halves `left` and `right`
    /// (left edge, width) in a strip `inset` tall, and the built-in panel's own pixels.
    fn top(frame: (f64, f64), inset: f64, left: (f64, f64), right: (f64, f64), panel: Option<(f64, f64)>) -> ScreenTop {
        ScreenTop { frame, scale: 2.0, inset_top: inset, left, right, panel }
    }

    /// #1759: a notch on the screen gives the island exactly the gap between the menu bar's halves and the strip's
    /// height, wherever it is and however big the screen is set.
    #[test]
    fn a_notch_on_the_screen_is_the_gap_between_the_menu_bar_halves() {
        // Apple publishes no notch sizes. Heights: a 13-inch MacBook Air (M4, panel 2560×1664) measured with its
        // strip 38 points tall at 1470×956 (its usual setting), 32 at 1280×832, 44 at 1710×1112; a 16-inch Pro at
        // 2056×1329 measured 220×38 with 918-point halves. Widths of the Air's halves aren't published: examples.
        let air = top((1470.0, 956.0), 38.0, (0.0, 642.0), (828.0, 642.0), Some((2560.0, 1664.0)));
        assert_eq!(notch_from(&air), Notch::Real { w: 186.0, h: 38.0 });
        let smaller = top((1280.0, 832.0), 32.0, (0.0, 547.0), (733.0, 547.0), Some((2560.0, 1664.0)));
        assert_eq!(notch_from(&smaller), Notch::Real { w: 186.0, h: 32.0 });
        let more = top((1710.0, 1112.0), 44.0, (0.0, 765.0), (945.0, 765.0), Some((2560.0, 1664.0)));
        assert_eq!(notch_from(&more), Notch::Real { w: 180.0, h: 44.0 });
        // A 15-inch Air (panel 2880×1864) at 1710×1107: nothing published or measured for its strip; an example.
        let air15 = top((1710.0, 1107.0), 38.0, (0.0, 762.0), (948.0, 762.0), Some((2880.0, 1864.0)));
        assert_eq!(notch_from(&air15), Notch::Real { w: 186.0, h: 38.0 });
        let pro16 = top((2056.0, 1329.0), 38.0, (0.0, 918.0), (1138.0, 918.0), Some((3456.0, 2234.0)));
        assert_eq!(notch_from(&pro16), Notch::Real { w: 220.0, h: 38.0 });
        assert_eq!(island_size(notch_from(&air), 38.0), serde_json::json!({ "w": 186.0, "h": 38.0, "real": true, "above": false }));
    }

    /// #1795, a 14-inch Pro set below the camera (1800×1125, menu bar 30) and a 3008×1692 display beside it: looked
    /// at while the menu bar was hidden (a full-screen app's Space, a display waking), the room reaches the screen's
    /// top, and the island took a guessed 24 points and kept it, hanging out of place under a 30-point menu bar.
    #[test]
    fn the_island_keeps_the_menu_bars_height_while_the_menu_bar_is_hidden() {
        let (built_in, wide) = ((0.0, 0.0, 1800.0, 1125.0), (1800.0, 0.0, 3008.0, 1692.0));
        let shown = shown_bar(built_in, (0.0, 30.0, 1800.0, 1095.0));
        assert_eq!(shown, Some(30.0));
        assert_eq!(shown_bar(wide, (1800.0, 30.0, 3008.0, 1662.0)), Some(30.0));
        let hidden = shown_bar(built_in, built_in);
        assert_eq!(hidden, None, "no menu bar in the room: hidden, not measured");
        let h = menu_bar_height(hidden, Some(menu_bar_height(shown, None)));
        assert_eq!(island_size(Notch::BelowCamera, h)["h"], 30.0, "the height last seen, not 24");
        assert_eq!(island_size(Notch::None, menu_bar_height(hidden, Some(30.0)))["h"], 30.0);
        // Never seen shown (Cue started in a full-screen Space): a Mac's usual menu bar, until it shows.
        assert_eq!(menu_bar_height(None, None), 24.0);
        assert_eq!(menu_bar_height(Some(30.0), Some(24.0)), 30.0, "shown wins over the one kept");
        // A Dock on the left moves the room's side, not its top: the menu bar is still read.
        assert_eq!(shown_bar(built_in, (70.0, 30.0, 1730.0, 1095.0)), Some(30.0));
    }

    /// The notch's windows place themselves: the window-state plugin neither keeps nor puts back their size and
    /// place (#1795: one saved 32 points tall mid-screen came back, shown, on each new window). Since #2145 it keeps
    /// only the main window's, so every mini label is left out.
    #[test]
    fn the_notch_windows_are_left_out_of_the_saved_window_places() {
        let startup = include_str!("../startup/mod.rs");
        assert!(startup.contains(".plugin(window::saved_places().build())"));
        let window = include_str!("../startup/window.rs");
        assert!(window.contains("tauri_plugin_window_state::Builder::default().with_filter(|label| label == KEEPS_PLACE)"));
        assert!(window.contains("const KEEPS_PLACE: &str = \"main\";"));
        assert!(is_mini("mini") && is_mini("mini-3") && !is_mini("main"), "no mini window is the one kept");
    }

    /// #1784: the 16-inch Pro measured its menu bar at 39 points under a 38-point strip. The island reaches the menu
    /// bar's bottom edge (at backing scale 2, 78 pixels, not 76), so no sliver of menu bar shows under it.
    #[test]
    fn the_island_reaches_the_menu_bars_bottom_edge() {
        let pro16 = top((2056.0, 1329.0), 38.0, (0.0, 918.0), (1138.0, 918.0), Some((3456.0, 2234.0)));
        let size = island_size(notch_from(&pro16), 39.0);
        assert_eq!(size, serde_json::json!({ "w": 220.0, "h": 39.0, "real": true, "above": false }));
        assert_eq!(size["h"].as_f64().unwrap() * pro16.scale, 78.0);
        // A menu bar no taller than the strip leaves the strip's height.
        assert_eq!(island_size(Notch::Real { w: 186.0, h: 38.0 }, 38.0)["h"], 38.0);
    }

    /// #1759, measured on a 14-inch MacBook Pro (Mac16,8) set to 1800×1125: no notch area (inset 0, no menu bar
    /// halves), its panel 3024×1964 pixels. The camera is above the screen: nothing to cover.
    #[test]
    fn a_screen_set_below_the_camera_has_nothing_to_cover() {
        let pro = top((1800.0, 1125.0), 0.0, (0.0, 0.0), (0.0, 0.0), Some((3024.0, 1964.0)));
        assert_eq!(notch_from(&pro), Notch::BelowCamera);
        assert_eq!(island_size(Notch::BelowCamera, 30.0), serde_json::json!({ "w": OWN_NOTCH_W, "h": 30.0, "real": false, "above": true }));
    }

    /// No notch: a Mac without one (its panel as tall for its width as the screen), an external display (no panel).
    #[test]
    fn no_notch_gets_cues_own_as_tall_as_the_menu_bar() {
        let old = top((1440.0, 900.0), 0.0, (0.0, 0.0), (0.0, 0.0), Some((2880.0, 1800.0)));
        assert_eq!(notch_from(&old), Notch::None);
        let external = top((2560.0, 1440.0), 0.0, (0.0, 0.0), (0.0, 0.0), None);
        assert_eq!(notch_from(&external), Notch::None);
        assert_eq!(island_size(Notch::None, 24.0), serde_json::json!({ "w": OWN_NOTCH_W, "h": 24.0, "real": false, "above": false }));
    }

    /// #1857: a 14-inch Pro (1800×1125) beside a 3008×1692 display that has the menu bar, the built-in's top 567
    /// points below the other's. Flipped against the built-in's own height instead of the main display's, the island
    /// went 567 points down: about halfway down the built-in screen. Against the main display's, it's at the top.
    #[test]
    fn the_island_is_flipped_against_the_main_displays_height() {
        let built_in = (-1800.0, 567.0, 1800.0, 1125.0);
        let (x, y) = place(built_in, 186.0);
        let island = (x, y, 186.0, 38.0);
        let main_h = 1692.0;
        // AppKit's: the built-in spans 0..1125 from the bottom; the island's top edge is the built-in's top.
        let appkit = flip(island, main_h);
        assert_eq!(appkit.1 + appkit.3, 1125.0, "its top edge is the built-in screen's top");
        assert_eq!(flip(appkit, main_h), island, "read back, the same place");
        let wrong = flip(island, 1125.0);
        assert_eq!(1125.0 - (wrong.1 + wrong.3), 567.0, "the old mistake: 567 points down, half the screen");
    }

    /// #1857: a window macOS moved (a display gone and back, waking) is found and put back; a point's rounding isn't.
    #[test]
    fn a_window_moved_by_macos_is_put_back() {
        let want = (807.0, 0.0, 186.0, 38.0);
        assert!(!moved(want, want));
        assert!(!moved(want, (807.5, 0.4, 186.0, 38.0)), "rounding");
        assert!(moved(want, (807.0, 543.0, 186.0, 38.0)), "halfway down");
        assert!(moved(want, (2000.0, 0.0, 186.0, 38.0)), "on another display");
    }

    /// #1857: a window whose display has moved or gone takes its display again before it's placed; while the
    /// displays sleep (none at all) it's left as it is.
    #[test]
    fn a_display_that_moved_is_taken_again_before_placing() {
        let (built_in, wide) = ((0.0, 0.0, 1800.0, 1125.0), (1800.0, -567.0, 3008.0, 1692.0));
        assert!(!stale(built_in, &[built_in, wide]));
        assert!(stale(built_in, &[(-1800.0, 567.0, 1800.0, 1125.0), (0.0, 0.0, 3008.0, 1692.0)]), "rearranged");
        assert!(stale(wide, &[built_in]), "unplugged");
        assert!(!stale(built_in, &[]), "asleep");
    }

    #[test]
    fn the_notch_island_is_centred_at_the_top() {
        assert_eq!(place(SCREEN, 560.0), (476.0, 0.0));
        let external = (1800.0, -567.0, 3008.0, 1692.0);
        assert_eq!(place(external, 600.0), (1800.0 + (3008.0 - 600.0) / 2.0, -567.0), "another display's own top");
    }
}
