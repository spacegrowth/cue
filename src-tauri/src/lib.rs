mod chaos;
mod approval_trace;
mod clock;
mod config;
mod awake;
mod btw;
mod db;
mod desk;
mod hook;
mod hosted;
mod changes;
mod safe_git;
mod commands;
mod hub;
mod install;
mod ipc;
mod locking;
mod logs;
mod model;
mod notify;
mod owner;
mod quit;
// Settings → Chat → How they write (#1741): the words every session and Desk lead is told, and the fold's marker.
mod reply_style;
mod self_watch;
// An optional add-on, compiled in only with the `ext` feature: Rust in `src-tauri/ext/` (not part of
// this repo). Without it there's nothing here.
#[cfg(feature = "ext")]
#[path = "../ext/mod.rs"]
mod ext;
mod extensions;
// Loops (docs/cue-loops.md): a loop's check (loop_check.rs) and the Mac kept awake while one runs (loop_awake.rs);
// the runner is hub/loops/, its tables db/loops.rs, its commands ipc/loops.rs.
mod loop_awake;
mod loop_check;
mod server;
// How long each message send took, step by step: off unless this Mac turns it on (docs/dev/send-timing.md).
mod send_timing;
mod sessions;
mod screen_locked;
mod slept;
mod startup;
mod uploads;
mod voice;
mod terminal;
#[cfg(test)]
mod testing;
mod machines;
mod mini;
mod reach;
mod remote_poll;

// The old crate-root paths of the moved modules, kept for what still names them there: the hub (moved on
// its own) and the optional add-on.
pub(crate) use logs::{about, live, steps, transcript, usage, usage_file};
pub(crate) use terminal::{dialog, focus};
#[cfg(feature = "ext")]
pub(crate) use terminal::shell;
// Moved into folders (refactor step 1a); these old paths stay only for a file other work has open (desk/hub/stall/unstick.rs)
// and for the optional add-on. Each goes once nothing names it there.
pub(crate) use install::self_install;
#[cfg(feature = "ext")]
pub(crate) use voice::talk;

use tauri::Manager;

/// Bring up the full window, optionally on one item (the menu bar, a notification) or, as "s:<session>", on a
/// session's chat.
pub(crate) fn show_main(app: &tauri::AppHandle, id: Option<String>) {
    use tauri::Emitter;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    activate_app();
    if let Some(id) = id {
        let _ = app.emit_to("main", "select", id);
    }
}

/// Bring Cue in front of the app you're in. macOS refuses in-process activation for a click on a
/// menu bar item ("cooperative activation"); opening our own bundle via LaunchServices is honoured
/// (measured in a Tauri menu bar app). A bare dev binary has no bundle: it falls back
/// to the in-process call, which works only once Cue is already active.
fn activate_app() {
    let bundle = std::env::current_exe().ok().and_then(|exe| exe.ancestors().nth(3).map(|p| p.to_path_buf())).filter(|p| p.extension().is_some_and(|e| e == "app"));
    match bundle {
        Some(b) => {
            let _ = std::process::Command::new("open").arg(&b).status();
        }
        None => {}
    }
}

/// The agents' hook (see hook.rs): runs and returns; the caller exits.
pub fn hook_main(args: &[String]) {
    // Timed from here: a run over a second is written to hooks.log, step by step (hook/slow.rs).
    hook::slow::start(args.first().map_or("permission", String::as_str), args.get(1).map_or("claude", String::as_str));
    // Settings into memory once, as the app does at launch (config.rs load reads only memory).
    config::refresh();
    hook::slow::step("reading settings");
    hook::main(args)
}

/// Text size: the whole window zooms (text, cards and buttons together), as a browser's ⌘+ does. The smallest the
/// window goes grows with it (`min_window`), and a window smaller than that grows to it.
pub(crate) fn apply_zoom(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let z = config::zoom();
        let _ = w.set_zoom(z);
        let room = w.current_monitor().ok().flatten().map(|m| {
            let (s, a) = (m.scale_factor(), m.work_area());
            (a.size.width as f64 / s, a.size.height as f64 / s)
        });
        let (mw, mh) = min_window(z, room);
        let _ = w.set_min_size(Some(tauri::LogicalSize::new(mw, mh)));
        if let (Ok(size), Ok(s)) = (w.inner_size(), w.scale_factor()) {
            let (cw, ch) = (size.width as f64 / s, size.height as f64 / s);
            if cw < mw || ch < mh {
                let _ = w.set_size(tauri::LogicalSize::new(cw.max(mw), ch.max(mh)));
            }
        }
    }
}

/// The smallest the window goes (tauri.conf.json minWidth / minHeight), as a page: what every screen's layout is made
/// to fit.
const MIN_PAGE: (f64, f64) = (900.0, 600.0);

/// The smallest window at zoom `z`, in points: the zoom lays the page out in a window that much smaller, so the window
/// is that much bigger, and the page never smaller than MIN_PAGE (#610) — but never past `room`, the screen's (without
/// the menu bar and the Dock), when it's known.
pub(crate) fn min_window(z: f64, room: Option<(f64, f64)>) -> (f64, f64) {
    let (w, h) = (MIN_PAGE.0 * z.max(1.0), MIN_PAGE.1 * z.max(1.0));
    match room {
        Some((rw, rh)) => (w.min(rw.max(MIN_PAGE.0)), h.min(rh.max(MIN_PAGE.1))),
        None => (w, h),
    }
}

/// `cue connect <claude|codex|pi>…` from a terminal: the same as Settings → Connect. Prints what it
/// did; exit code 1 if any failed. Pi's extension comes from the app bundle, else this checkout.
pub fn connect_main(agents: &[String]) -> i32 {
    let exe = std::env::current_exe().unwrap_or_default();
    let bundled = exe.parent().map(|d| d.join("../Resources/pi/cue.ts")).filter(|p| p.exists());
    // A development build run from this checkout uses the checkout's copy; a release build only its bundle
    // (so the build machine's paths never end up in a released app).
    #[cfg(debug_assertions)]
    let pi_ext = bundled.unwrap_or_else(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../pi/cue.ts")));
    #[cfg(not(debug_assertions))]
    let pi_ext = bundled.unwrap_or_else(|| exe.with_file_name("pi/cue.ts"));
    if agents.is_empty() {
        eprintln!("usage: cue connect <claude|codex|pi>…");
        return 1;
    }
    let mut code = 0;
    for a in agents {
        match config::connect(a, &pi_ext) {
            Ok(m) => println!("{m}"),
            Err(e) => {
                eprintln!("{a}: {e}");
                code = 1;
            }
        }
    }
    code
}

/// Whether these locale settings (LC_ALL, LC_CTYPE, LANG, in the order that wins) say UTF-8.
fn utf8_locale(get: impl Fn(&str) -> Option<String>) -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| get(k).filter(|v| !v.is_empty())).is_some_and(|v| {
        let v = v.to_ascii_uppercase();
        v.contains("UTF-8") || v.contains("UTF8")
    })
}

/// A setting Cue drops from its own environment at start, so tmux and the sessions it opens don't inherit
/// it: the marks of the Claude Code session Cue may have been opened from (`CLAUDE_CODE_*`, `CLAUDECODE`),
/// and, when that shell pointed Claude Code at another provider (`ANTHROPIC_BASE_URL` set), all of that
/// setup (`ANTHROPIC_*`: its key must not go to Anthropic either). Your own `ANTHROPIC_API_KEY` alone stays.
fn inherited_agent_var(k: &str, other_provider: bool) -> bool {
    (other_provider && k.starts_with("ANTHROPIC_")) || k.starts_with("CLAUDE_CODE_") || k == "CLAUDECODE" || k == "CLAUDE_PID"
        || terminal::shells::NOT_HERE.contains(&k)
}

/// Open Cue: settings read and a clean environment, then the app built and run (startup/).
pub fn run() {
    // Room for every session's files: macOS starts an app at 256 open files.
    cue_host::more_open_files();
    // Settings into memory before anything reads one (the window's size and zoom, below).
    config::refresh();
    // Opened from the Finder or the Dock, an app gets no locale, and tmux without UTF-8 rewrites what it
    // prints (a tab in its answers as "_", "❯" as "_" in the terminal it draws). Cue and everything it
    // starts (tmux, agents, shells) get UTF-8, as they would from a terminal. Set before any thread starts.
    if !utf8_locale(|k| std::env::var(k).ok()) {
        std::env::set_var("LC_CTYPE", "UTF-8");
    }
    // Opened from a shell set up for another provider, or from inside a Claude Code session, Cue would hand
    // that setup to tmux, and tmux to every session it opens. Cue starts them clean, as a new terminal would.
    // Nor is the terminal it was opened from Cue's: started inside tmux (`open` passes the shell's TMUX on),
    // tmux would refuse every terminal Cue opens as nested ("sessions should be nested with care").
    let other_provider = std::env::var_os("ANTHROPIC_BASE_URL").is_some_and(|v| !v.is_empty());
    for (k, _) in std::env::vars_os() {
        if k.to_str().is_some_and(|k| inherited_agent_var(k, other_provider)) {
            std::env::remove_var(&k);
        }
    }
    // Started behind the app you're in (an update while you worked in another app): read, and dropped so nothing Cue
    // starts carries it, before any thread starts.
    let behind = startup::started_behind(std::env::var_os(startup::STARTED_BEHIND).as_deref());
    std::env::remove_var(startup::STARTED_BEHIND);
    awake::stay_responsive();
    startup::build(behind).run(startup::window::on_run_event);
}

#[cfg(test)]
mod tests {
    use super::min_window;

    /// Larger text, a bigger smallest window: the page in it is never under 900×600; and never past the screen.
    #[test]
    fn the_smallest_window_grows_with_the_text_size_within_the_screen() {
        assert_eq!(min_window(0.9, None), (900.0, 600.0));
        assert_eq!(min_window(1.0, Some((1512.0, 945.0))), (900.0, 600.0));
        assert_eq!(min_window(1.3, Some((1512.0, 945.0))), (1170.0, 780.0));
        assert_eq!(min_window(1.3, None), (1170.0, 780.0));
        // A 13-inch screen: as tall as its room, no taller.
        assert_eq!(min_window(1.3, Some((1280.0, 775.0))), (1170.0, 775.0));
        // Never under the window's own smallest, whatever the screen says.
        assert_eq!(min_window(1.15, Some((800.0, 500.0))), (900.0, 600.0));
    }

    /// The window's scripts (ui/index.html, in order) share one global scope: a top-level name declared
    /// in two of them is a SyntaxError that stops the second script before it runs, and the window
    /// shows its background and nothing else (that reached the installed app once). Each name once.
    #[test]
    fn the_windows_scripts_declare_each_top_level_name_once() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
        let index = std::fs::read_to_string(ui.join("index.html")).unwrap();
        let scripts: Vec<&str> = index.split("<script src=\"").skip(1).filter_map(|r| r.split('"').next()).filter(|s| !s.starts_with("vendor/")).collect();
        assert!(scripts.len() >= 2, "{scripts:?}");
        let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut twice = vec![];
        for script in &scripts {
            // Built with the optional add-on, the window gets its script in addon.js's place.
            let path = if cfg!(feature = "ext") && *script == "addon.js" { ui.join("../src-tauri/ext/ui/addon.js") } else { ui.join(script) };
            let text = std::fs::read_to_string(path).unwrap();
            for (i, line) in text.lines().enumerate() {
                let mut words = line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'));
                let (Some(kw), Some(name)) = (words.next(), words.next()) else { continue };
                if !matches!(kw, "const" | "let" | "var" | "function" | "class") || name.is_empty() || line.starts_with(' ') || line.starts_with('\t') {
                    continue;
                }
                let at = format!("{script}:{}", i + 1);
                match seen.insert(name.to_string(), at.clone()) {
                    Some(first) if !first.starts_with(&format!("{script}:")) => twice.push(format!("{name}: {first} and {at}")),
                    _ => {}
                }
            }
        }
        assert!(twice.is_empty(), "declared in two of the window's scripts:\n{}", twice.join("\n"));
    }

    /// The window as committed (HEAD, not the folder, where another session's uncommitted edit can supply what the
    /// commit lacks) passes scripts/check-window.mjs: every name its scripts use is declared by one of them, none
    /// twice, and it loads. A desk.js committed without deskPhraseIn, which compose.js calls, kept main's window
    /// from loading twice on 18 November 2026.
    #[test]
    fn the_committed_window_uses_only_names_its_scripts_declare_and_loads() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
        let repo = repo.to_string_lossy();
        let out = std::process::Command::new(crate::safe_git::git_bin()).args(["-C", &repo, "rev-parse", "HEAD"]).output().unwrap();
        let head = String::from_utf8_lossy(&out.stdout).trim().to_string();
        // Its copy in a folder of its own, as the other check tests: Cue's folder follows CUE_HOME, which other tests
        // point at folders of their own and delete as they end, taking the copy with them mid-check.
        let live = std::env::temp_dir().join(format!("cue-window-check-{}", std::process::id()));
        let checked = crate::install::live_ui::check_in(&live, &repo, &head);
        let _ = std::fs::remove_dir_all(&live);
        if let Err(said) = checked {
            panic!("the window at HEAD doesn't pass its check:\n{said}");
        }
    }

    use super::*;

    #[test]
    fn another_providers_setup_and_a_parent_claude_session_are_dropped() {
        for k in ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY", "ANTHROPIC_MODEL", "CLAUDE_CODE_SUBAGENT_MODEL", "CLAUDE_CODE_SESSION_ID", "CLAUDECODE"] {
            assert!(inherited_agent_var(k, true), "{k}");
        }
        for k in ["PATH", "HOME", "LC_CTYPE", "CUE_DRIVEN_BY", "CLAUDE_CONFIG_DIR", "ANTHROPIC"] {
            assert!(!inherited_agent_var(k, true), "{k} stays");
        }
        // No other provider: your own key and settings stay; a parent session's marks still go.
        assert!(!inherited_agent_var("ANTHROPIC_API_KEY", false) && !inherited_agent_var("ANTHROPIC_MODEL", false));
        assert!(inherited_agent_var("CLAUDECODE", false) && inherited_agent_var("CLAUDE_CODE_SESSION_ID", false));
        // The terminal it was opened from: tmux's above all (every terminal Cue opened would quit as nested).
        for k in ["TMUX", "TMUX_PANE", "TERM_PROGRAM", "ITERM_SESSION_ID", "CLAUDE_PID"] {
            assert!(inherited_agent_var(k, false), "{k}");
        }
        assert!(!inherited_agent_var("TMUX_TMPDIR", false) && !inherited_agent_var("TERM", false), "where tmux keeps its servers, and the terminal type, stay");
    }

    #[test]
    fn a_utf8_locale_is_recognised_whichever_setting_says_so() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert!(!utf8_locale(env(&[])), "none at all (opened from the Finder)");
        assert!(utf8_locale(env(&[("LANG", "en_US.UTF-8")])));
        assert!(utf8_locale(env(&[("LC_CTYPE", "C.UTF-8"), ("LANG", "C")])), "LC_CTYPE wins over LANG");
        assert!(!utf8_locale(env(&[("LC_ALL", "C"), ("LANG", "en_US.UTF-8")])), "LC_ALL wins over both");
        assert!(utf8_locale(env(&[("LC_ALL", ""), ("LANG", "de_DE.utf8")])), "an empty one doesn't count");
    }
}
