//! What Cue's windows may do beyond their pages: where they may go (only Cue's own pages; `navigation`), and which of
//! Cue's commands the mini windows may call (`mini_kept_to_theirs`).

use tauri::ipc::Invoke;
use tauri::{Manager, Url, Wry};

/// Cue's windows stay on Cue's own pages: a page (or an extension's frame) that tries to go anywhere else (a link
/// followed in place, a script setting `location`, a form sent) is stopped. A web link you click opens in your
/// browser through open_link (ipc/settings.rs) and never comes here. A stopped one isn't handed to the browser
/// either: this can't tell Cue's page from an extension's frame, and an extension's page could otherwise send
/// what it read off this Mac in a link's address.
pub(super) fn navigation() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("cue-pages")
        .on_navigation(|webview, url| {
            let dev = if tauri::is_dev() { webview.app_handle().config().build.dev_url.clone() } else { None };
            let ok = cue_page(url, dev.as_ref());
            if !ok {
                eprintln!("cue: {} tried to go to {url}: stopped (Cue's windows show only Cue's own pages)", webview.label());
            }
            ok
        })
        .build()
}

/// Is `url` one of Cue's own pages: the window's files (tauri://localhost, or http(s)://tauri.localhost where
/// Tauri serves them that way), a picture from uploads/ (asset:), an extension's frame (cueext://localhost), an empty
/// frame (about:blank, about:srcdoc), or the dev server's pages in a dev build (`dev`)?
pub(crate) fn cue_page(url: &Url, dev: Option<&Url>) -> bool {
    let host = url.host_str().unwrap_or("");
    match url.scheme() {
        "tauri" | "asset" | "cueext" => host == "localhost",
        "http" | "https" => host == "tauri.localhost" || host == "asset.localhost" || dev.is_some_and(|d| d.origin() == url.origin()),
        "about" => matches!(url.path(), "blank" | "srcdoc"),
        _ => false,
    }
}

/// The commands a mini window is refused. The mini window draws a session's chat, a Desk's rows and their buttons
/// with the main window's own code (ui/mini.js, ui/app/clicks.js CHAT_CLICKS), so it calls much of what a chat calls,
/// and those stay open to it on purpose: answering and sending (reply, respond, send_to_session, send_at…), dictation
/// and Listen, a code block's Run (run_line: your click, as in Cue's window), fork and restart from the chat's menu,
/// a card's Park and Remove (set_later, forget_session), the crew's tray, a Desk row's buttons (desk_item_act…), links
/// (open_link) and the chat's reading (session_steps, transcript_page…). A command not on this list is open to it by
/// design, including one added later: put it here when it isn't a chat's or a Desk row's.
/// What's here it never needs: Cue's setup and what you trust (extensions, whose switching on is approving them and what
/// they run; machines; MCP servers; updates and installs; quitting), sessions made, taken over or deleted
/// (new_session, adopt_session, move_to_cue, resume_session, delete_session: the + New sheet and Parked's menu,
/// in Cue's window only), terminals and shells (a chat's terminal is shown in Cue's window, not here), loops and
/// Desks made or changed, and Finder's pickers. A page in a mini window that calls one of these gets "not here".
pub(crate) const MINI_REFUSED: &[&str] = &[
    "ext_list", "ext_log", "ext_enable", "ext_activity", "ext_reveal", "ext_git", "ext_program", "ext_settings", "ext_set",
    "machine_add", "machine_remove", "machine_rename", "machine_set", "machine_check", "machine_login", "machine_setup", "machine_install",
    "mcp_set", "mcp_set_folder", "mcp_set_up",
    "update_check", "update_install", "desk_install_now", "quit_check", "quit_now", "host_restart", "connect_agent",
    "new_session", "adopt_session", "move_to_cue", "resume_session", "delete_session",
    "term_write", "term_resume", "term_resize", "term_close", "shell_open", "shell_list", "shell_name", "shell_clear",
    "loop_save", "loop_save_live", "loop_rules", "loop_delete", "loop_close", "loop_pin", "loop_start", "loop_start_draft", "loop_ready_draft",
    "desk_start", "desk_delete", "desk_close", "desk_set_lead", "desk_lands_set", "desk_lands_undo", "desk_card_set", "ask_before_set", "desk_away_set", "desk_model_set",
    "pick_folder", "pick_file",
    "voice_enroll", "voice_forget",
];

/// The settings a mini window may change (set_setting's `key`): the voice Listen reads in (chat/listen.js) and an
/// insight's Snooze, Turn off and skill picks on a chat's card (insights.js). Every other setting is Settings', in Cue's
/// window: where a Desk lands and pushes (project.lands, project.oneway, project.never…), Open at login, beta updates.
pub(crate) const MINI_SETTINGS: &[&str] = &["voice.pick", "insights.on", "insights.snooze", "insights.skills"];

/// May a mini window call `cmd` with `args` (the call's arguments, as the page sent them)?
pub(crate) fn mini_may(cmd: &str, args: Option<&serde_json::Value>) -> bool {
    if MINI_REFUSED.contains(&cmd) {
        return false;
    }
    if cmd == "set_setting" {
        let key = args.and_then(|a| a.get("key")).and_then(|k| k.as_str()).unwrap_or("");
        return MINI_SETTINGS.contains(&key);
    }
    true
}

/// `commands`, with a mini window's call that mini_may turns down answered "not here" before it runs. (Tauri's own way,
/// a permission for each command in the app's manifest, would make every one of Cue's ~200 commands need one in each
/// window's capability: this keeps the one list here.)
pub(super) fn mini_kept_to_theirs<F>(commands: F) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static
where
    F: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    move |invoke: Invoke<Wry>| {
        if crate::mini::is_mini(invoke.message.webview_ref().label()) {
            let args = match invoke.message.payload() {
                tauri::ipc::InvokeBody::Json(v) => Some(v),
                tauri::ipc::InvokeBody::Raw(_) => None,
            };
            let cmd = invoke.message.command();
            if !mini_may(cmd, args) {
                let said = if cmd == "set_setting" { "that setting isn't the mini window's: change it in Cue's Settings".to_string() } else { format!("{cmd} isn't for the mini window: do it in Cue's window") };
                invoke.resolver.reject(said);
                return true;
            }
        }
        commands(invoke)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cues_own_pages_are_gone_to() {
        let at = |s: &str| cue_page(&Url::parse(s).unwrap(), None);
        for ok in ["tauri://localhost/index.html", "tauri://localhost/mini.html#notch", "http://tauri.localhost/", "https://tauri.localhost/x", "cueext://localhost/demo/index.html", "asset://localhost/x.png", "http://asset.localhost/x.png", "about:blank", "about:srcdoc"] {
            assert!(at(ok), "{ok}: Cue's own");
        }
        for no in ["https://example.com/", "http://localhost:1430/", "file:///etc/passwd", "file:///Users/x/page.html", "cueext://evil/x", "tauri://evil/", "data:text/html,hi", "javascript:alert(1)", "http://tauri.localhost.evil.com/"] {
            assert!(!at(no), "{no}: stopped");
        }
        let dev = Url::parse("http://localhost:1430").unwrap();
        assert!(cue_page(&Url::parse("http://localhost:1430/index.html").unwrap(), Some(&dev)), "the dev server's pages, in a dev build");
        assert!(!cue_page(&Url::parse("http://localhost:1431/").unwrap(), Some(&dev)), "not another port's");
    }

    #[test]
    fn the_mini_window_keeps_what_it_calls_and_every_refused_one_is_a_command() {
        let handler = include_str!("mod.rs");
        let listed = handler.split("generate_handler![").nth(1).and_then(|s| s.split(']').next()).unwrap();
        let commands: Vec<&str> = listed.split(',').map(|c| c.trim().rsplit("::").next().unwrap()).collect();
        for c in MINI_REFUSED {
            assert!(commands.contains(c), "{c}: refused to the mini window, but no such command");
        }
        // What the mini window's own script calls, and the chat it draws, stay open to it.
        let mini = include_str!("../../../ui/mini.js");
        for part in mini.split("invoke(\"").skip(1) {
            let c = part.split('"').next().unwrap();
            assert!(!MINI_REFUSED.contains(&c), "{c}: the mini window calls it");
        }
        for c in ["reply", "respond", "send_to_session", "open_link", "state_drawn", "get_state", "dictate_start", "run_line", "forget_session", "desk_item_act"] {
            assert!(mini_may(c, None), "{c}: the mini window's chat needs it");
        }
        for c in ["delete_session", "adopt_session", "new_session", "term_write", "ext_enable"] {
            assert!(!mini_may(c, None), "{c}: not the mini window's");
        }
    }

    #[test]
    fn the_mini_window_changes_only_its_own_settings() {
        let set = |key: &str| mini_may("set_setting", Some(&serde_json::json!({ "key": key, "value": true })));
        for k in ["voice.pick", "insights.on", "insights.snooze", "insights.skills"] {
            assert!(set(k), "{k}: the mini window's chat changes it");
        }
        for k in ["project.oneway", "project.asked", "project.never", "project.lands", "project.machine", "project.model", "login.open", "updates.beta", "extensions.demo", "history.keep", ""] {
            assert!(!set(k), "{k}: Settings' only");
        }
        assert!(!mini_may("set_setting", None), "no key: refused");
        assert!(!mini_may("set_setting", Some(&serde_json::json!({ "key": ["voice.pick"] }))), "a key that isn't text: refused");
        // Every setting the mini window's scripts save by name is one it may.
        for src in [include_str!("../../../ui/chat/listen.js"), include_str!("../../../ui/insights.js")] {
            for part in src.split("set_setting\", { key: \"").skip(1).chain(src.split("setSetting(\"").skip(1)) {
                let k = part.split('"').next().unwrap();
                assert!(set(k), "{k}: saved from the mini window's chat");
            }
        }
    }
}
