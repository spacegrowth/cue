//! Images and files you attach to a reply: saved under uploads/ in Cue's data folder so they can be handed to the
//! agent — as a file path typed into Claude/Codex (Claude Code attaches pasted image paths), or read back and sent as
//! real image content to Pi. A file that isn't a picture (a CSV, a PDF…, #2014) goes by its path alone, to every agent.

use crate::model::{now_ms, Upload};
use base64::Engine;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Saved {
    pub path: String,
    pub mime: String,
}

const KEEP_DAYS: u64 = 7;

pub(crate) fn dir() -> std::path::PathBuf {
    crate::server::cue_dir().join("uploads")
}

fn ext(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    }
}

/// The kinds of file other than pictures you can attach (#2014): by extension, with the type each is saved as.
const FILES: &[(&str, &str)] = &[
    ("csv", "text/csv"),
    ("tsv", "text/tab-separated-values"),
    ("txt", "text/plain"),
    ("md", "text/markdown"),
    ("json", "application/json"),
    ("yaml", "application/yaml"),
    ("yml", "application/yaml"),
    ("log", "text/plain"),
    ("pdf", "application/pdf"),
    ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
];

/// What you can attach, in words (the window's refusal says the same: ui/chat/patch.js ATTACH_TAKES).
pub const TAKES: &str = "pictures, CSV, TSV, text, Markdown, JSON, YAML, log, PDF and Excel files";

/// Why `name` wasn't attached.
pub fn refused(name: &str) -> String {
    format!("{name} can't be attached: Cue takes {TAKES}")
}

/// A name's extension, lowercased ("" for none).
fn ext_of(name: &str) -> String {
    std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// A file's type when it's one of the files (not pictures) Cue takes, from its name; "" when it isn't.
pub fn file_mime(name: &str) -> &'static str {
    let ext = ext_of(name);
    FILES.iter().find(|(e, _)| *e == ext).map_or("", |(_, m)| *m)
}

/// The type of something you attached, from its path: a picture's or a file's ("" when it's neither).
pub fn upload_mime(path: &str) -> &'static str {
    match mime_of(path) {
        "" => file_mime(path),
        m => m,
    }
}

/// `name` without its extension, as a file name that's safe anywhere it's typed or copied: letters, digits, `.`, `_`
/// and `-` kept, anything else a `-` (runs of them one), at most 60 characters; "file" when nothing's left.
fn safe_stem(name: &str) -> String {
    let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut out = String::new();
    for c in stem.chars() {
        let c = if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '-' };
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    let out: String = out.trim_matches(|c| c == '-' || c == '.').chars().take(60).collect();
    if out.is_empty() { "file".into() } else { out }
}

/// Where an upload is saved, `stem` and `ext`, and its type: a picture as `<stamp>-<n>` with its type's extension, a
/// file Cue takes as `<stamp>-<n>-<its name made safe>` with its own; anything else refused.
fn named(stamp: u64, n: usize, up: &Upload) -> Result<(String, String, String), String> {
    if up.mime.starts_with("image/") {
        return Ok((format!("{stamp}-{n}"), ext(&up.mime).into(), up.mime.clone()));
    }
    match file_mime(&up.name) {
        "" => Err(refused(&up.name)),
        m => Ok((format!("{stamp}-{n}-{}", safe_stem(&up.name)), ext_of(&up.name), m.into())),
    }
}

/// Write each image to disk; returns where they landed. Also clears uploads older than a week.
pub fn save(images: &[Upload]) -> Result<Vec<Saved>, String> {
    if images.is_empty() {
        return Ok(vec![]);
    }
    let d = dir();
    crate::db::private_dir(&d).map_err(|e| e.to_string())?;
    prune(&d);
    save_in(&d, images)
}

/// The same, kept as long as what they belong to (a Desk item can wait for weeks): in uploads/kept, which the week's
/// clearing doesn't reach. SHORTCUT: never cleared; fine for a few pictures an item, clear them with the item once
/// done items are dropped in bulk (db/desk.rs).
pub fn save_kept(images: &[Upload]) -> Result<Vec<Saved>, String> {
    if images.is_empty() {
        return Ok(vec![]);
    }
    let d = dir().join("kept");
    crate::db::private_dir(&d).map_err(|e| e.to_string())?;
    save_in(&d, images)
}

/// Pictures already saved (`save`, cleared after a week) kept as long as a Desk item is (#1634: your message's
/// pictures, for the item filed from it): each linked into uploads/kept (a copy where it can't be linked), its path
/// there; one that's already kept, or can't be kept, stays as it was.
pub fn keep(paths: &[String]) -> Vec<String> {
    let d = dir().join("kept");
    if paths.is_empty() || crate::db::private_dir(&d).is_err() {
        return paths.to_vec();
    }
    paths
        .iter()
        .map(|p| {
            let from = std::path::Path::new(p);
            let Some(name) = from.file_name().filter(|_| from.parent() != Some(d.as_path())) else { return p.clone() };
            // Named apart from `save_kept`'s, so it's never another's; there already, it's this one (two items from
            // one message share it).
            let to = d.join(format!("msg-{}", name.to_string_lossy()));
            let kept = to.exists() || std::fs::hard_link(from, &to).is_ok() || std::fs::copy(from, &to).is_ok();
            if kept { to.to_string_lossy().to_string() } else { p.clone() }
        })
        .collect()
}

fn save_in(d: &std::path::Path, images: &[Upload]) -> Result<Vec<Saved>, String> {
    let stamp = now_ms();
    images
        .iter()
        .enumerate()
        .map(|(n, im)| {
            let (stem, ext, mime) = named(stamp, n, im)?;
            let raw = im.data.split_once(',').map(|(_, b)| b).unwrap_or(&im.data); // accept data: URLs
            let bytes = base64::engine::general_purpose::STANDARD.decode(raw.trim()).map_err(|e| format!("{}: {e}", im.name))?;
            let (path, mut file) = new_file(d, &stem, &ext)?;
            std::io::Write::write_all(&mut file, &bytes).map_err(|e| e.to_string())?;
            Ok(Saved { path: path.to_string_lossy().to_string(), mime })
        })
        .collect()
}

/// A file for an upload named `stem`.`ext`, or `stem`-2.`ext` and on when that's taken: two saves in the same
/// millisecond (a reply, and a message from another window) would otherwise write over each other's image.
/// Made 0600, in folders made 0700 (`save`): a picture you attach is yours alone.
fn new_file(d: &std::path::Path, stem: &str, ext: &str) -> Result<(std::path::PathBuf, std::fs::File), String> {
    for k in 1..=100 {
        let path = d.join(if k == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{k}.{ext}") });
        match crate::db::private_file().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(format!("too many images named {stem} at once"))
}

/// An image's type from its file name ("" when it isn't one Cue takes).
pub fn mime_of(path: &str) -> &'static str {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "",
    }
}

fn prune(d: &std::path::Path) {
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(KEEP_DAYS * 86_400);
    if let Ok(entries) = std::fs::read_dir(d) {
        for e in entries.flatten() {
            if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < cutoff) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// The image on the macOS clipboard, as a data: URL — for pastes the web view doesn't hand over.
/// Tries PNG, then TIFF (converted with sips). None when the clipboard holds no image.
/// The clipboard holds a picture (a screenshot, a copied image): what a selection's copy must not replace (#567).
pub fn clipboard_has_image() -> bool {
    std::process::Command::new("osascript").args(["-e", "clipboard info"]).output().is_ok_and(|o| {
        let info = String::from_utf8_lossy(&o.stdout);
        ["PNGf", "TIFF", "JPEG", "GIFf", "picture"].iter().any(|k| info.contains(k))
    })
}

/// The files copied in Finder that are on the macOS clipboard (their paths; none when it holds none): a paste the web
/// view hands over with no file and no words is one of these, not Finder's picture of its icon (#2014).
pub fn clipboard_paths() -> Vec<String> {
    let script = "ObjC.import('AppKit'); const pb = $.NSPasteboard.generalPasteboard; \
        const urls = pb.readObjectsForClassesOptions($([$.NSURL]), $({ NSPasteboardURLReadingFileURLsOnlyKey: true })); \
        const out = []; if (urls) for (let i = 0; i < urls.count; i++) out.push(urls.objectAtIndex(i).path.js); out.join('\\n')";
    std::process::Command::new("osascript").args(["-l", "JavaScript", "-e", script]).output().map_or(vec![], |o| {
        String::from_utf8_lossy(&o.stdout).lines().map(str::trim).filter(|l| l.starts_with('/')).map(String::from).collect()
    })
}

/// A file copied in Finder, as the window attaches it: its name, type ("" when Cue doesn't take its kind), size,
/// and its bytes as a data: URL (none when its kind isn't taken or it's over `max` bytes).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Copied {
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub data: Option<String>,
}

/// Each file at `paths` read as the window attaches it (`Copied`); one that can't be read is left out. A folder too.
pub fn copied(paths: &[String], max: u64) -> Vec<Copied> {
    paths.iter().filter_map(|p| {
        let meta = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
        let name = std::path::Path::new(p).file_name()?.to_string_lossy().to_string();
        let mime = upload_mime(p).to_string();
        let data = if mime.is_empty() || meta.len() > max { None } else {
            Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(p).ok()?)))
        };
        Some(Copied { name, mime, size: meta.len(), data })
    }).collect()
}

pub fn clipboard_image() -> Option<String> {
    let tmp = std::env::temp_dir().join(format!("cue-clip-{}", now_ms()));
    let (png, tiff) = (tmp.with_extension("png"), tmp.with_extension("tiff"));
    let grab = |class: &str, out: &std::path::Path| {
        let script = format!(
            "set f to open for access (POSIX file \"{}\") with write permission\n\
             try\n  write (the clipboard as {class}) to f\n  close access f\non error\n  close access f\n  error \"no image\"\nend try",
            out.display()
        );
        std::process::Command::new("osascript").arg("-e").arg(script).output().map(|o| o.status.success()).unwrap_or(false)
    };
    let ok = grab("«class PNGf»", &png)
        || (grab("«class TIFF»", &tiff)
            && std::process::Command::new("sips").args(["-s", "format", "png"]).arg(&tiff).arg("--out").arg(&png).output().map(|o| o.status.success()).unwrap_or(false));
    let bytes = if ok { std::fs::read(&png).ok() } else { None };
    let _ = std::fs::remove_file(&png);
    let _ = std::fs::remove_file(&tiff);
    bytes.filter(|b| !b.is_empty()).map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

/// The images where a session on `machine` can open them (empty: this Mac, where they already are).
/// Each is copied over the machine's connection to ~/.cue/uploads there, and its path there is what's
/// typed. Copies older than a week are cleared there on the way, as they are here. `progress` hears
/// the bytes copied so far of them all, and the total (a large screenshot over a slow link takes a while).
pub fn on_machine(machine: &str, saved: &[Saved], progress: &dyn Fn(u64, u64)) -> Result<Vec<Saved>, String> {
    if machine.is_empty() || saved.is_empty() {
        return Ok(saved.to_vec());
    }
    let host = crate::machines::get(machine).ok_or(format!("{machine} isn't one of your machines any more"))?.host;
    let files = saved.iter().map(|s| std::fs::read(&s.path).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
    let total: u64 = files.iter().map(|b| b.len() as u64).sum();
    let mut before = 0u64;
    progress(0, total);
    let mut out = vec![];
    for (s, bytes) in saved.iter().zip(&files) {
        let name = std::path::Path::new(&s.path).file_name().and_then(|n| n.to_str()).ok_or("an image with no name")?;
        // Written under a temporary name, then renamed: a copy cut short is never typed as the image.
        let script = format!(
            "d=\"$HOME/.cue/uploads\"; mkdir -p \"$d\" && find \"$d\" -type f -mtime +{KEEP_DAYS} -delete 2>/dev/null; cat >\"$d\"/{n}.part && mv \"$d\"/{n}.part \"$d\"/{n} && echo \"$d\"/{n}",
            n = crate::focus::shq(name)
        );
        let at = crate::machines::run_with_bytes(&host, &script, bytes, &|n| progress(before + n, total))
            .map_err(|e| if e.starts_with("Can't connect") { e } else { format!("couldn't copy the image to {}: {e}", crate::machines::display_name(machine)) })?;
        before += bytes.len() as u64;
        let path = at.trim().to_string();
        if path.is_empty() {
            return Err(format!("couldn't copy the image to {}", crate::machines::display_name(machine)));
        }
        out.push(Saved { path, mime: s.mime.clone() });
    }
    Ok(out)
}

/// The text typed into a terminal: your words, then the image paths (space-separated).
pub fn with_paths(text: &str, saved: &[Saved]) -> String {
    // Spaces escaped the way a file dragged into a terminal is ("Application\ Support"), so the
    // agent reads one path, not two words.
    let paths: Vec<String> = saved.iter().map(|s| escape_path(&s.path)).collect();
    // A leading space before "/" is how you send a message that starts with a slash: without it the
    // agent runs it as a command ("/reomte …" → unknown command). Keep exactly one.
    let words = text.trim();
    let words = if words.starts_with('/') && text.starts_with(char::is_whitespace) { format!(" {words}") } else { words.to_string() };
    [words.as_str(), &paths.join(" ")].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}

/// Whether `path` is one of Cue's own uploads (`with_paths` appends them): a file in its uploads folder here, `here`
/// (`dir()`; uploads/kept too), or in a machine's `$HOME/.cue/uploads` as `on_machine` copies it there (a home:
/// /Users/<you>, /home/<you>, /root). A path with `..` in it is never one.
pub fn is_upload_in(path: &str, here: &std::path::Path) -> bool {
    use std::path::Component;
    let p = std::path::Path::new(path);
    if !p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return false;
    }
    let Some(folder) = p.parent().filter(|_| p.file_name().is_some()) else { return false };
    if folder == here || folder == here.join("kept") {
        return true;
    }
    let names: Vec<&str> = p.components().filter_map(|c| match c {
        Component::Normal(n) => n.to_str(),
        _ => None,
    }).collect();
    matches!(names.as_slice(), ["root", ".cue", "uploads", _] | ["Users" | "home", _, ".cue", "uploads", _])
}

/// A path as typed into a terminal: spaces backslash-escaped.
pub fn escape_path(p: &str) -> String {
    p.replace(' ', "\\ ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_images_and_builds_the_typed_text() {
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cue-up-{}", std::process::id()));
        std::env::set_var("CUE_HOME", &dir);
        let png = base64::engine::general_purpose::STANDARD.encode([0x89u8, b'P', b'N', b'G']);
        let saved = save(&[Upload { name: "a.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{png}") }]).unwrap();
        assert_eq!(std::fs::read(&saved[0].path).unwrap(), vec![0x89, b'P', b'N', b'G']);
        assert_eq!(with_paths("look at this", &saved), format!("look at this {}", saved[0].path));
        assert_eq!(with_paths("", &saved), saved[0].path);
        assert_eq!(with_paths("  /remote is it?  ", &[]), " /remote is it?"); // a message, not a command
        assert_eq!(with_paths("/rename x", &[]), "/rename x"); // a command stays a command
        assert_eq!(with_paths("  hi  ", &[]), "hi");
        assert_eq!(escape_path("/Users/v/Library/Application Support/x.png"), "/Users/v/Library/Application\\ Support/x.png");
        assert!(save(&[Upload { name: "x.exe".into(), mime: "application/octet-stream".into(), data: png.clone() }]).is_err());
        let csv = base64::engine::general_purpose::STANDARD.encode("a,b\n1,2\n");
        let saved = save(&[Upload { name: "Q3 sales (final).csv".into(), mime: "".into(), data: format!("data:text/csv;base64,{csv}") }]).unwrap();
        assert_eq!(std::fs::read_to_string(&saved[0].path).unwrap(), "a,b\n1,2\n");
        assert!(saved[0].path.ends_with("-0-Q3-sales-final.csv"), "{}", saved[0].path);
        assert_eq!(saved[0].mime, "text/csv");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn takes_the_files_it_names_and_makes_their_names_safe() {
        for (name, mime) in [("a.csv", "text/csv"), ("b.TSV", "text/tab-separated-values"), ("c.txt", "text/plain"), ("d.md", "text/markdown"),
            ("e.json", "application/json"), ("f.yaml", "application/yaml"), ("g.yml", "application/yaml"), ("h.log", "text/plain"),
            ("i.pdf", "application/pdf"), ("j.xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")] {
            assert_eq!(file_mime(name), mime, "{name}");
        }
        assert_eq!(file_mime("k.zip"), "");
        assert_eq!(file_mime("no-extension"), "");
        assert_eq!(upload_mime("/x/shot.PNG"), "image/png");
        assert_eq!(upload_mime("/x/data.csv"), "text/csv");
        assert_eq!(safe_stem("Q3 sales (final).csv"), "Q3-sales-final");
        assert_eq!(safe_stem("../../etc/passwd.txt"), "passwd");
        assert_eq!(safe_stem("über; rm -rf.csv"), "ber-rm-rf");
        assert_eq!(safe_stem("$$$.csv"), "file");
        assert_eq!(safe_stem(&format!("{}.csv", "a".repeat(100))).len(), 60);
        assert_eq!(refused("x.zip"), format!("x.zip can't be attached: Cue takes {TAKES}"));
        let up = |name: &str, mime: &str| Upload { name: name.into(), mime: mime.into(), data: String::new() };
        assert_eq!(named(7, 1, &up("pasted image", "image/jpeg")).unwrap(), ("7-1".into(), "jpg".into(), "image/jpeg".into()));
        assert_eq!(named(7, 2, &up("My Notes.MD", "")).unwrap(), ("7-2-My-Notes".into(), "md".into(), "text/markdown".into()));
        assert!(named(7, 3, &up("tool.exe", "application/x-msdownload")).is_err());
    }

    #[test]
    fn a_file_copied_in_finder_is_read_as_the_window_attaches_it() {
        let dir = std::env::temp_dir().join(format!("cue-copied-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (csv, zip, big) = (dir.join("a b.csv"), dir.join("x.zip"), dir.join("big.pdf"));
        std::fs::write(&csv, "a,b\n").unwrap();
        std::fs::write(&zip, "PK").unwrap();
        std::fs::write(&big, vec![0u8; 20]).unwrap();
        let paths: Vec<String> = [&csv, &zip, &big, &dir.join("gone.csv"), &dir].iter().map(|p| p.to_string_lossy().to_string()).collect();
        let got = copied(&paths, 10);
        assert_eq!(got.len(), 3, "the missing file and the folder left out");
        assert_eq!(got[0], Copied { name: "a b.csv".into(), mime: "text/csv".into(), size: 4, data: Some(format!("data:text/csv;base64,{}", base64::engine::general_purpose::STANDARD.encode("a,b\n"))) });
        assert_eq!((got[1].mime.as_str(), got[1].data.is_none()), ("", true), "a kind Cue doesn't take: named, not read");
        assert_eq!((got[2].size, got[2].data.is_none()), (20, true), "over the limit: not read");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// On a real machine, by hand: CUE_HOME=<a Cue folder listing it> CUE_MACHINE=name
    /// cargo test -q images_reach_a_machine -- --ignored --nocapture. The copy there is byte for byte the image.
    #[test]
    #[ignore]
    fn images_reach_a_machine() {
        let Ok(m) = std::env::var("CUE_MACHINE") else { return };
        let bytes: Vec<u8> = (0..=255u8).cycle().take(300_000).collect();
        let local = std::env::temp_dir().join(format!("cue-img {}.png", std::process::id()));
        std::fs::write(&local, &bytes).unwrap();
        let saved = vec![Saved { path: local.to_string_lossy().into(), mime: "image/png".into() }];
        let heard = std::cell::RefCell::new(vec![]);
        let there = on_machine(&m, &saved, &|sent, total| heard.borrow_mut().push((sent, total))).unwrap();
        let heard = heard.into_inner();
        assert_eq!(heard.first(), Some(&(0, 300_000)), "told it's starting, and how much there is");
        assert_eq!(heard.last(), Some(&(300_000, 300_000)), "and that it's all there");
        assert!(heard.len() > 3 && heard.windows(2).all(|w| w[0].0 <= w[1].0), "in steps, never going back: {}", heard.len());
        println!("copied to {}", there[0].path);
        assert!(there[0].path.ends_with(&format!("/.cue/uploads/cue-img {}.png", std::process::id())));
        let host = crate::machines::get(&m).unwrap().host;
        let sum = |out: &str| out.split_whitespace().next().unwrap_or("").to_string();
        let remote = crate::machines::run(&host, &format!("cksum <{}", crate::focus::shq(&there[0].path))).unwrap();
        let mine = std::process::Command::new("cksum").stdin(std::fs::File::open(&local).unwrap()).output().unwrap();
        assert_eq!(sum(&remote), sum(&String::from_utf8_lossy(&mine.stdout)), "the same bytes");
        assert_eq!(on_machine("", &saved, &|_, _| {}).unwrap()[0].path, saved[0].path, "on this Mac: where it already is");
        let _ = crate::machines::run(&host, &format!("rm -f {}", crate::focus::shq(&there[0].path)));
        std::fs::remove_file(&local).ok();
    }
}
