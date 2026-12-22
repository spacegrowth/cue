//! Whatever is playing (a video in the browser, Spotify, Music) paused while Listen reads a reply out, and played
//! again when it's done: as cue-voice pauses it while you talk (voice/Sources/cue-voice/Hush.swift), through the
//! Mac's Now Playing (the MediaRemote framework, as the media keys and Control Centre do), which needs no
//! permission. Only when Now Playing says it's playing, so it never starts something you'd paused. macOS no longer
//! tells an app like Cue what's playing, so that's asked through osascript, which it still tells.
//!
//! Holds and releases are done in order on a thread of their own, so a Stop right after Play can't play before the
//! pause has happened, and the window never waits on Now Playing. Each is written in music.log (`note`).

use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

/// MediaRemote's commands.
const PLAY: i32 = 0;
const PAUSE: i32 = 1;

/// Listen started (true) or is done (false): handed to the thread that tells Now Playing.
static WORKER: OnceLock<Mutex<Sender<bool>>> = OnceLock::new();

/// Listen started: whatever is playing pauses.
pub fn hold() {
    send(true);
}

/// Listen is done: what it paused plays again.
pub fn release() {
    send(false);
}

fn send(listening: bool) {
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = channel::<bool>();
        std::thread::spawn(move || {
            // Paused by Cue, and not played again yet.
            let mut paused = false;
            for started in rx {
                let (now, what) = step(started, paused, now_playing, command);
                paused = now;
                note(started, what);
            }
        });
        Mutex::new(tx)
    });
    let _ = crate::locking::lock(worker, "music: Listen's holds").send(listening);
}

/// One hold (`started`) or release, given whether Cue has `paused` something: Now Playing asked through `ask` and told
/// through `tell`. Gives whether Cue has paused something after, and what happened. A hold asks again even when Cue
/// paused it already: played again meanwhile (you pressed play while hands-free was on), it's paused again (#1890:
/// before, every reading after that left it playing).
fn step(started: bool, paused: bool, ask: impl FnOnce() -> Option<bool>, tell: impl Fn(i32) -> bool) -> (bool, &'static str) {
    if !started {
        if !paused {
            return (false, "nothing to play again");
        }
        tell(PLAY);
        return (false, "playing again");
    }
    match ask() {
        None => (paused, "couldn't ask Now Playing"),
        Some(false) => (paused, if paused { "still paused" } else { "nothing playing" }),
        Some(true) if !tell(PAUSE) => (paused, "Now Playing didn't take pause"),
        Some(true) => (true, if paused { "paused again (it was played meanwhile)" } else { "paused what was playing" }),
    }
}

/// Each hold and release, one line in ~/Library/Logs/Cue/music.log (Cue's own folder when CUE_HOME points elsewhere),
/// so a video that kept playing can be followed.
fn note(started: bool, what: &str) {
    let line = format!("{} {} {what}", crate::send_timing::stamp(crate::clock::now_ms()), if started { "hold" } else { "release" });
    #[cfg(test)]
    let _ = line;
    #[cfg(not(test))]
    {
        use std::io::Write;
        let p = match std::env::var_os("CUE_HOME") {
            Some(_) => crate::server::cue_dir().join("music.log"),
            None => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Logs/Cue/music.log"),
        };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Above 1 MB it starts again (the one before kept as music.log.1).
        if std::fs::metadata(&p).map(|m| m.len() > 1024 * 1024).unwrap_or(false) {
            let _ = std::fs::rename(&p, p.with_extension("log.1"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Whether Now Playing is playing, asked through osascript (JavaScript for Automation); None when it couldn't be asked.
fn now_playing() -> Option<bool> {
    let js = "ObjC.import('Foundation'); $.NSBundle.bundleWithPath('/System/Library/PrivateFrameworks/MediaRemote.framework/').load; $.NSClassFromString('MRNowPlayingRequest').localIsPlaying ? 'yes' : 'no'";
    let out = crate::focus::capped(std::process::Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", js]), std::time::Duration::from_secs(5)).ok()?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

type SendCommand = unsafe extern "C" fn(i32, *const std::ffi::c_void) -> bool;

/// Command `c` to Now Playing: whether it was taken.
fn command(c: i32) -> bool {
    static SEND: OnceLock<Option<SendCommand>> = OnceLock::new();
    let send = SEND.get_or_init(|| {
        // SAFETY: dlopen/dlsym with NUL-terminated names; the symbol is MediaRemote's
        // `Boolean MRMediaRemoteSendCommand(MRCommand, CFDictionaryRef)`, cast to that signature.
        unsafe {
            let lib = libc::dlopen(c"/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote".as_ptr(), libc::RTLD_NOW);
            if lib.is_null() {
                return None;
            }
            let f = libc::dlsym(lib, c"MRMediaRemoteSendCommand".as_ptr());
            (!f.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, SendCommand>(f))
        }
    });
    // SAFETY: MediaRemote's function, with no options.
    send.is_some_and(|f| unsafe { f(c, std::ptr::null()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Holds and releases in order, Now Playing answering `playing` to each ask: the commands told, and what each did.
    fn run(steps: &[(bool, Option<bool>)]) -> (Vec<i32>, Vec<&'static str>) {
        let told = RefCell::new(Vec::new());
        let mut paused = false;
        let mut said = Vec::new();
        for &(started, playing) in steps {
            let (now, what) = step(started, paused, || playing, |c| {
                told.borrow_mut().push(c);
                true
            });
            paused = now;
            said.push(what);
        }
        (told.into_inner(), said)
    }

    #[test]
    fn a_video_played_again_while_paused_is_paused_again_at_the_next_reading() {
        // Hands-free on with it playing; you play it again while it listens; the next reading pauses it again.
        let (told, said) = run(&[(true, Some(true)), (true, Some(true)), (false, None)]);
        assert_eq!(told, vec![PAUSE, PAUSE, PLAY]);
        assert_eq!(said, vec!["paused what was playing", "paused again (it was played meanwhile)", "playing again"]);
    }

    #[test]
    fn nothing_playing_is_never_paused_or_played() {
        let (told, said) = run(&[(true, Some(false)), (true, None), (false, None)]);
        assert!(told.is_empty());
        assert_eq!(said, vec!["nothing playing", "couldn't ask Now Playing", "nothing to play again"]);
    }

    #[test]
    fn still_paused_stays_paused_and_plays_once_at_the_end() {
        let (told, _) = run(&[(true, Some(true)), (true, Some(false)), (false, None), (false, None)]);
        assert_eq!(told, vec![PAUSE, PLAY]);
    }

    #[test]
    fn a_pause_not_taken_plays_nothing_after() {
        let mut paused = false;
        let (now, what) = step(true, paused, || Some(true), |_| false);
        paused = now;
        assert_eq!(what, "Now Playing didn't take pause");
        assert!(!step(false, paused, || None, |_| panic!("told to play")).0);
    }
}
