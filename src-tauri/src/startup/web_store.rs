//! Where the window keeps what it remembers (localStorage: the view you were on, folded groups, tabs).
//! The installed Cue uses WebKit's usual store for the app. A Cue run with a folder of its own (CUE_HOME, as
//! every test Cue is) gets a store of its own too, named in `<its folder>/web-store`: otherwise every such Cue
//! from the same program shares one, and a fresh one opens where the last left off (the Desk, not the Board).

use std::path::Path;

/// The file in Cue's folder naming its window store, as WebKit prints it (`WebsiteDataStore/<this>`).
pub(crate) const FILE: &str = "web-store";

/// The store for this Cue's windows: none for the installed Cue (WebKit's usual one), else its folder's own.
pub(crate) fn id() -> Option<[u8; 16]> {
    std::env::var_os("CUE_HOME")?;
    Some(for_folder(&crate::server::cue_dir()))
}

/// For a Cue with its own store: its config's windows aren't made by Tauri, which leaves a config's store
/// out; `make_held_windows` makes them, with it. The installed Cue's are made as usual.
pub(crate) fn hold_windows(context: &mut tauri::Context<tauri::Wry>) {
    if id().is_some() {
        context.config_mut().app.windows.iter_mut().for_each(|w| w.create = false);
    }
}

/// The windows `hold_windows` held, made from the config with this Cue's own store, first thing in setup
/// (where Tauri would have made them).
pub(crate) fn make_held_windows(app: &tauri::App) -> tauri::Result<()> {
    let Some(id) = id() else { return Ok(()) };
    for w in app.config().app.windows.iter().filter(|w| !w.create) {
        tauri::WebviewWindowBuilder::from_config(app.handle(), w)?.data_store_identifier(id).build()?;
    }
    Ok(())
}

/// The store named in `dir`, or a new one named there, so a restart of that Cue finds what it had kept.
fn for_folder(dir: &Path) -> [u8; 16] {
    let file = dir.join(FILE);
    if let Some(id) = std::fs::read_to_string(&file).ok().and_then(|s| parse(s.trim())) {
        return id;
    }
    let mut id = [0u8; 16];
    random(&mut id);
    // A version-4 UUID, as WebKit's own are.
    id[6] = (id[6] & 0x0f) | 0x40;
    id[8] = (id[8] & 0x3f) | 0x80;
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&file, format!("{}\n", show(&id)));
    id
}

#[cfg(target_os = "macos")]
fn random(b: &mut [u8]) {
    // SAFETY: fills exactly the buffer given; it never fails.
    unsafe { libc::arc4random_buf(b.as_mut_ptr().cast(), b.len()) };
}

#[cfg(not(target_os = "macos"))]
fn random(b: &mut [u8]) {
    use std::io::Read;
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b));
}

/// `8-4-4-4-12` upper-case hex, as NSUUID writes it.
fn show(id: &[u8; 16]) -> String {
    let h: String = id.iter().map(|b| format!("{b:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn parse(s: &str) -> Option<[u8; 16]> {
    let hex: String = s.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || s.len() != 36 {
        return None;
    }
    let mut id = [0u8; 16];
    for (i, b) in id.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_keeps_its_own_store_across_restarts_and_two_folders_never_share_one() {
        let root = std::env::temp_dir().join(format!("cue-web-store-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        let first = for_folder(&a);
        assert_eq!(for_folder(&a), first, "a restart of the same Cue finds its store");
        assert_ne!(for_folder(&b), first, "another Cue's folder gets another store");
        let written = std::fs::read_to_string(a.join(FILE)).unwrap();
        assert_eq!(parse(written.trim()), Some(first));
        assert_eq!(written.trim(), show(&first));
        assert_eq!(first[6] >> 4, 4, "a version-4 UUID");
        // A file that names no store is replaced, not trusted.
        std::fs::write(a.join(FILE), "not a uuid").unwrap();
        assert_ne!(parse(std::fs::read_to_string(a.join(FILE)).unwrap().trim()), Some(first));
        let fresh = for_folder(&a);
        assert_eq!(parse(std::fs::read_to_string(a.join(FILE)).unwrap().trim()), Some(fresh));
        let _ = std::fs::remove_dir_all(&root);
    }
}
