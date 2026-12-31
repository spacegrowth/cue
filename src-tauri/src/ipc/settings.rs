//! Settings, links, images and drafts: the window's commands that aren't about one session (updates: updates.rs).

use super::{blocking, with_hub};
use crate::config;
use crate::db;
use crate::notify;
use crate::uploads;
use crate::terminal::focus;
use crate::hub::Hub;
use std::sync::Arc;
use tauri::{Manager, State};
#[cfg(feature = "ext")]
use crate::ext;

/// Settings → Connect: give an agent Cue's hooks (Claude Code, Codex) or extension (Pi), as
/// install.sh does, for an app downloaded on its own.
#[tauri::command]
pub(crate) async fn connect_agent(app: tauri::AppHandle, hub: State<'_, Arc<Hub>>, harness: String) -> Result<String, String> {
    // Only Pi's extension is a file of the app's: Claude Code and Codex connect even where the app's folder can't be
    // told (a build whose target folder is a link: Tauri then answers "unknown path").
    let pi_ext = match app.path().resource_dir() {
        Ok(dir) => dir.join("pi/cue.ts"),
        Err(e) if harness == "pi" => return Err(e.to_string()),
        Err(_) => std::path::PathBuf::new(),
    };
    with_hub(&hub, move |h| {
        let done = config::connect(&harness, &pi_ext);
        h.redraw(); // Settings shows it connected
        done
    })
    .await?
}

/// Settings → Privacy: the words Cue keeps out of pushes by itself (desk/hub/landing/found_words.rs): `mine` (your
/// accounts' names, every push) and `projects` (your private projects' names, a public project's pushes).
#[tauri::command]
pub(crate) async fn push_words_found() -> Result<serde_json::Value, String> {
    blocking(|| {
        let f = crate::desk::found_words::found();
        serde_json::json!({ "mine": f.mine, "projects": f.private_names() })
    })
    .await
}

/// Settings rows that talking from anywhere (talk.rs) and an add-on add ([{ group, tab?, rows: [{ title, sub, art?,
/// pick? }] }], `pick`: { id, value, options: [[value, label]] }).
/// Fetched each time Settings opens, so macOS is asked again then what Settings shows (Open at login).
#[tauri::command]
pub(crate) async fn ext_settings() -> Result<serde_json::Value, String> {
    crate::config::mac::refresh_soon();
    blocking(ext_settings_rows).await
}

fn ext_settings_rows() -> serde_json::Value {
    #[cfg(feature = "ext")]
    let mut rows = ext::settings();
    #[cfg(not(feature = "ext"))]
    let mut rows = serde_json::json!([]);
    // Talking from anywhere on the Mac (talk.rs) comes first, in the same shape.
    if let (Some(all), Some(voice)) = (rows.as_array_mut(), crate::voice::talk::settings()) {
        all.insert(0, voice);
    }
    rows
}

/// One of those Settings picks changed (a row's `pick`: its `id`, the option picked).
#[tauri::command]
pub(crate) async fn ext_set(id: String, value: String) -> Result<(), String> {
    blocking(move || ext_set_now(&id, &value)).await?
}

fn ext_set_now(id: &str, value: &str) -> Result<(), String> {
    if crate::voice::talk::set(id, value).is_ok() {
        return Ok(());
    }
    #[cfg(feature = "ext")]
    return ext::set(id, value);
    #[cfg(not(feature = "ext"))]
    Err(format!("nothing to set {id} to {value}"))
}

/// A link in a message: open it in your browser (web links); a document (PDF, Markdown, text, an
/// image…) or a plain folder opens in its usual app; anything else is only shown in Finder (`open -R`):
/// agent text can name an app or a script, and a click mustn't run it. A web page on disk (file:// or a
/// path to an .html, a mock or a report) opens in your browser, as you asked (#1303). (Paths: file:// links, and bare
/// absolute paths on ⌘-click in the window.)
#[tauri::command]
pub(crate) async fn open_link(url: String) -> Result<(), String> {
    // Off the window's thread: a path on a volume that's gone can take a while to say so.
    blocking(move || {
        let target = link_target(&url)?;
        let mut open = std::process::Command::new("/usr/bin/open");
        if !is_web(&target) {
            match how_to_open(std::path::Path::new(&target)) {
                Opener::App => {}
                Opener::Text => { open.arg("-t"); }
                Opener::Finder => { open.arg("-R"); }
            }
        }
        open.arg(&target).spawn().map(|_| ()).map_err(|e| e.to_string())
    }).await?
}

pub(crate) fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Documents that open in their usual app. A web page (.html, .htm: mocks and reports agents write) opens in your
/// browser; an SVG is still only shown in Finder.
pub(crate) const OPENABLE: &[&str] = &[
    "pdf", "md", "markdown", "txt", "log", "csv", "tsv", "json", "yaml", "yml", "toml", "rtf", "html", "htm",
    "png", "jpg", "jpeg", "gif", "webp", "heic", "tiff", "bmp",
    "mp4", "mov", "m4v", "mp3", "m4a", "wav",
    "docx", "xlsx", "pptx", "pages", "numbers", "key",
];

/// Code and config: opened as text (`open -t`, your text editor), because opening some of them the usual
/// way runs them (a .py in Python Launcher, a .sh or .command in Terminal).
pub(crate) const AS_TEXT: &[&str] = &[
    "rs", "js", "mjs", "cjs", "ts", "tsx", "jsx", "py", "rb", "go", "java", "kt", "kts", "swift", "c", "h", "cc",
    "cpp", "hpp", "m", "mm", "cs", "php", "pl", "lua", "sh", "bash", "zsh", "fish", "command", "sql", "css",
    "scss", "less", "xml", "vue", "svelte", "ini", "conf", "cfg", "env", "lock", "gradle", "tf", "proto",
    "graphql", "dart", "scala", "ex", "exs", "hs", "r", "jl", "diff", "patch", "plist",
];

/// How a path opens.
#[derive(Debug, PartialEq)]
pub(crate) enum Opener {
    /// In its own app: a document on OPENABLE, or a plain folder.
    App,
    /// As text in your editor: code and config (AS_TEXT), or a file with no extension (Makefile, .env, a binary
    /// shows as text and never runs).
    Text,
    /// Shown in Finder only: anything else (an app, an installer, a macro-enabled .docm, a disk image, …).
    Finder,
}

/// The real file decides, not a link's name: a "notes.pdf" link to a script opens as text, not in Preview.
pub(crate) fn how_to_open(p: &std::path::Path) -> Opener {
    let Ok(real) = std::fs::canonicalize(p) else { return Opener::Finder };
    let ext = real.extension().map(|e| e.to_string_lossy().to_lowercase());
    if real.is_dir() {
        // .app and other bundles are folders too: those only show.
        return if ext.is_none() { Opener::App } else { Opener::Finder };
    }
    match ext.as_deref() {
        None => Opener::Text,
        Some(e) if OPENABLE.contains(&e) => Opener::App,
        Some(e) if AS_TEXT.contains(&e) => Opener::Text,
        _ => Opener::Finder,
    }
}

/// What `open` gets: web links as-is; everything else is a path — file:// stripped, ~ expanded,
/// and it must exist (so a dead path says so in Cue instead of Finder beeping).
pub(crate) fn link_target(url: &str) -> Result<String, String> {
    if is_web(url) {
        return Ok(url.to_string());
    }
    let mut p = match url.strip_prefix("file://") {
        Some(rest) => percent_decoded(rest),
        None => url.to_string(),
    };
    if let Some(rest) = p.strip_prefix('~') {
        let home = std::env::var("HOME").map_err(|_| "no home folder".to_string())?;
        p = format!("{home}{rest}");
    }
    if !p.starts_with('/') {
        return Err("not a link".into());
    }
    if !std::path::Path::new(&p).exists() {
        return Err("nothing at that path".into());
    }
    Ok(p)
}

/// A file:// link's path as the disk has it: "%20" a space, and so on.
pub(crate) fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An image a message mentions by path (a screenshot the agent made), as a data: URL. The window
/// can only load files from uploads/ itself, so this hands it image files, and nothing else, by path, and only
/// from where Cue's own pictures are (image_roots): a page can't read a picture anywhere else on this Mac.
#[tauri::command]
pub(crate) async fn image_data(hub: State<'_, Arc<Hub>>, path: String) -> Result<String, String> {
    let hub = hub.inner().clone();
    // Off the window's thread (a 20 MB read and its base64), and judged by what the path really is: a
    // link named .png to something else is not an image, and one in a session's folder to a file outside isn't there.
    blocking(move || {
        use base64::Engine;
        let p = std::path::Path::new(&path);
        if !p.is_absolute() {
            return Err("not a readable image".into());
        }
        let real = std::fs::canonicalize(p).map_err(|e| e.to_string())?;
        if !image_allowed(&real, &image_roots(&hub)) {
            return Err("not a readable image".into());
        }
        let svg = real.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let mime = match uploads::mime_of(&real.to_string_lossy()) {
            // A chart a message came with (an <img> shows it, its scripts never run).
            "" if svg => "image/svg+xml",
            // A file you attached (a CSV…, #2014), read back into the box with the message Cue kept.
            "" if real.starts_with(uploads::dir().canonicalize().unwrap_or_else(|_| uploads::dir())) && !uploads::file_mime(&real.to_string_lossy()).is_empty() => {
                uploads::file_mime(&real.to_string_lossy())
            }
            "" => return Err("not an image".into()),
            m => m,
        };
        if std::fs::metadata(&real).map_err(|e| e.to_string())?.len() > 20 * 1024 * 1024 {
            return Err("not a readable image".into());
        }
        let bytes = std::fs::read(&real).map_err(|e| e.to_string())?;
        Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }).await?
}

/// Files you chose in the Mac's file picker (Open file…, loop_folder.rs pick_file): image_data may read them
/// wherever they are, since you picked them.
static PICKED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Note a file you picked (its real path), the last 50 kept.
pub(crate) fn picked(path: &str) {
    let Ok(real) = std::fs::canonicalize(path) else { return };
    let mut l = crate::locking::lock(&PICKED, "files you picked");
    l.retain(|p| p != &real);
    l.push(real);
    let over = l.len().saturating_sub(50);
    l.drain(..over);
}

/// The folders image_data reads pictures from: uploads/ (what you attach), inbox/ (what Inbox messages came with), the temp folders (screenshots, the
/// agents' scratch folders), every local session's folder and the repository it's in (its worktrees are under it),
/// and the repositories Cue knows. Each as its real path; never your home folder or the disk's top as a whole.
fn image_roots(hub: &Hub) -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = vec![crate::server::cue_dir().join("uploads"), crate::server::cue_dir().join("inbox"), std::env::temp_dir(), "/tmp".into()];
    if let Some(t) = std::env::var_os("CLAUDE_CODE_TMPDIR").filter(|t| !t.is_empty()) {
        dirs.push(t.into());
    }
    let cwds: Vec<String> = hub.read(|st| st.sessions.iter().filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone()).collect());
    for c in cwds.iter().filter(|c| c.starts_with('/')) {
        dirs.push(c.into());
        dirs.extend(crate::logs::repos::checkout_top(c));
        dirs.extend(crate::logs::repos::repo_root(c));
    }
    dirs.extend(crate::logs::repos::known_roots());
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).and_then(|h| h.canonicalize().ok());
    let mut out: Vec<std::path::PathBuf> = dirs.into_iter().filter_map(|d| d.canonicalize().ok()).filter(|d| d.parent().is_some() && Some(d) != home.as_ref()).collect();
    out.extend(crate::locking::lock(&PICKED, "files you picked").iter().cloned());
    out.sort();
    out.dedup();
    out
}

/// `real` (a real path) is one of `roots` or inside one.
fn image_allowed(real: &std::path::Path, roots: &[std::path::PathBuf]) -> bool {
    roots.iter().any(|r| real.starts_with(r))
}

/// The agents "+ New session" can offer (installed on this Mac).
#[tauri::command]
pub(crate) async fn agents_installed() -> Vec<String> {
    blocking(focus::agents_installed).await.unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn set_setting(hub: State<'_, Arc<Hub>>, key: String, value: serde_json::Value) -> Result<(), String> {
    with_hub(&hub, move |h| h.set_setting(&key, value)).await?
}

/// Text onto your clipboard, from outside a click (a terminal's copy: tmux hands it over as it happens, when
/// the window's own clipboard can refuse it).
#[tauri::command]
pub(crate) async fn copy_text(text: String) -> Result<(), String> {
    blocking(move || {
        use std::io::Write;
        let mut c = std::process::Command::new("/usr/bin/pbcopy").stdin(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        c.stdin.take().ok_or("no pbcopy")?.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        c.wait().map_err(|e| e.to_string()).map(|_| ())
    })
    .await?
}

/// A picture is on the clipboard: text you select isn't copied over it (#567).
#[tauri::command]
pub(crate) async fn clipboard_has_picture() -> bool {
    blocking(uploads::clipboard_has_image).await.unwrap_or(false)
}

/// Paste fallback: the clipboard's image as a data: URL, if there is one.
#[tauri::command]
pub(crate) async fn clipboard_image() -> Option<String> {
    blocking(uploads::clipboard_image).await.ok().flatten()
}

/// The files copied in Finder that are on the clipboard, read as the window attaches them (#2014): asked when a paste
/// brought neither a file nor words. None over 15 MB is read (the window says it's too big).
#[tauri::command]
pub(crate) async fn clipboard_files() -> Vec<uploads::Copied> {
    blocking(|| uploads::copied(&uploads::clipboard_paths(), 15 * 1024 * 1024)).await.unwrap_or_default()
}

/// Settings → "Send a test notification": the same path a real alert takes, minus the agent.
#[tauri::command]
pub(crate) async fn test_notification(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_notification::NotificationExt;
    blocking(move || {
        if notify::post("cue-test", "Cue test", "If you can read this, macOS notifications work.", "") {
            "sent: check the top right of your screen".into()
        } else {
            let _ = app.notification().builder().title("Cue test").body("Fallback notification (unbundled build).").show();
            "sent (fallback: this build isn't the installed app)".into()
        }
    })
    .await
}

/// Settings → "Hear it", beside "Sound when a session needs you": that sound, once.
#[tauri::command]
pub(crate) async fn hear_needs_sound() -> Result<(), String> {
    blocking(|| notify::sounds::preview(notify::sounds::DOORBELL)).await
}

/// Unsent drafts, per session (saved in cue.db so a restart keeps them).
#[tauri::command]
pub(crate) async fn get_drafts() -> Result<serde_json::Value, String> {
    blocking(db::drafts).await
}

#[tauri::command]
pub(crate) async fn set_draft(key: String, text: String, images: serde_json::Value) -> Result<(), String> {
    blocking(move || db::set_draft(&key, &text, &images)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_open_code_opens_as_text_and_apps_only_show() {
        let dir = std::env::temp_dir().join(format!("cue-open-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Some.app")).unwrap();
        for f in ["notes.md", "Report.PDF", "page.html", "Page.HTM", "pic.svg", "run.sh", "go.command", "main.py", "lib.RS", "Makefile", "x.docm", "disk.dmg"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        std::os::unix::fs::symlink(dir.join("run.sh"), dir.join("fake.pdf")).unwrap();
        let how = |f: &str| how_to_open(&dir.join(f));
        // A web page (a mock, a report) opens in the browser, as does a link named otherwise that is one.
        std::os::unix::fs::symlink(dir.join("page.html"), dir.join("fake.md")).unwrap();
        for f in ["notes.md", "Report.PDF", "page.html", "Page.HTM", "fake.md"] {
            assert_eq!(how(f), Opener::App, "{f}: opens in its app");
        }
        assert_eq!(how_to_open(&dir), Opener::App, "a plain folder opens");
        for f in ["run.sh", "go.command", "main.py", "lib.RS", "Makefile", "fake.pdf"] {
            assert_eq!(how(f), Opener::Text, "{f}: opens as text, never runs");
        }
        for f in ["pic.svg", "x.docm", "disk.dmg", "Some.app", "missing.pdf"] {
            assert_eq!(how(f), Opener::Finder, "{f}: shown in Finder only");
        }
        assert_eq!(link_target(&format!("file://{}/My%20Notes.md", "/tmp")).unwrap_err(), "nothing at that path");
        std::fs::write(dir.join("My Notes.md"), "x").unwrap();
        assert_eq!(link_target(&format!("file://{}/My%20Notes.md", dir.display())).unwrap(), format!("{}/My Notes.md", dir.display()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn images_are_read_only_from_cues_own_folders() {
        let dir = std::env::temp_dir().join(format!("cue-img-roots-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let (session, elsewhere) = (dir.join("project"), dir.join("elsewhere"));
        std::fs::create_dir_all(session.join("shots")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("secret.png"), "x").unwrap();
        std::fs::write(session.join("shots/a.png"), "x").unwrap();
        // A link in the session's folder to a picture outside it: judged by where it really is.
        std::os::unix::fs::symlink(elsewhere.join("secret.png"), session.join("shots/link.png")).unwrap();
        let roots = vec![session.clone()];
        let real = |p: std::path::PathBuf| p.canonicalize().unwrap();
        assert!(image_allowed(&real(session.join("shots/a.png")), &roots), "in the session's folder");
        assert!(!image_allowed(&real(elsewhere.join("secret.png")), &roots), "outside every folder");
        assert!(!image_allowed(&real(session.join("shots/link.png")), &roots), "a link out of the folder");
        assert!(!image_allowed(&real(session.join("shots/a.png")), &[dir.join("proj")]), "a folder's name as a prefix isn't inside it");
        // Picked in the file picker: readable wherever it is.
        picked(&elsewhere.join("secret.png").display().to_string());
        assert!(crate::locking::lock(&PICKED, "files you picked").contains(&real(elsewhere.join("secret.png"))));
        crate::locking::lock(&PICKED, "files you picked").clear();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn link_target_passes_web_links_through_and_checks_paths_exist() {
        assert_eq!(link_target("https://x.dev").unwrap(), "https://x.dev");
        let dir = std::env::temp_dir();
        let there = dir.join("cue-link-target");
        std::fs::create_dir_all(&there).unwrap();
        assert_eq!(link_target(&format!("file://{}", there.display())).unwrap(), there.display().to_string());
        assert_eq!(link_target(&there.display().to_string()).unwrap(), there.display().to_string());
        assert!(link_target("/definitely/not/here").is_err(), "a dead path says so in Cue");
        assert!(link_target("not a link").is_err());
        std::fs::remove_dir_all(&there).unwrap();
    }
}

/// The window's answer to a look Cue asked of it (hub/page_look.rs).
#[tauri::command]
pub(crate) async fn page_look_said(id: u64, look: serde_json::Value) -> Result<(), String> {
    crate::hub::page_look::page_look_said(id, look);
    Ok(())
}
