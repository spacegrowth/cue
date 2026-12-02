//! Pipes from `cue_host::child::pipe` are closed on exec from the moment they exist: a stress check where one thread
//! makes pipes nonstop while children are started the ordinary way (as anything else in Cue starts one), each
//! listing what it has open. None may get a pipe end. Its own program, so no other test makes pipes meanwhile.
//! The same check on pipes made as Rust makes them on macOS (pipe, then the flag) shows what it catches.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// How many descriptors a child started now has open, as `ls /dev/fd` lists them (with its own for the folder).
fn open_in_a_child() -> usize {
    let out = Command::new("/bin/ls").arg("/dev/fd/").stdin(Stdio::null()).stderr(Stdio::null()).output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.trim().parse::<i32>().is_ok()).count()
}

/// Of `children` started while `make` runs nonstop on another thread: how many had more open than a child started
/// with nothing else going on (what this test was itself given to pass on, say), and how many pipes were made.
fn stray_ends(children: usize, make: fn()) -> (usize, u64) {
    let usual = open_in_a_child();
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let maker = std::thread::spawn(move || {
        let mut n = 0u64;
        while !s.load(Ordering::SeqCst) {
            make();
            n += 1;
        }
        n
    });
    let mut stray = 0;
    for _ in 0..children {
        if open_in_a_child() > usual {
            stray += 1;
        }
    }
    stop.store(true, Ordering::SeqCst);
    (stray, maker.join().unwrap())
}

/// One test, so nothing else in this program makes pipes while it runs: first Cue's pipes, then (on macOS) pipes
/// made in two steps, to show the check does catch an end that reaches a child.
#[test]
fn no_child_started_meanwhile_gets_an_end_of_a_pipe_being_made() {
    let (stray, made) = stray_ends(400, || drop(cue_host::child::pipe().unwrap()));
    assert!(made > 0);
    assert_eq!(stray, 0, "{stray} of 400 children got a pipe end ({made} pipes made)");
    #[cfg(target_os = "macos")]
    {
        let (stray, made) = stray_ends(400, || {
            let mut fds = [0; 2];
            // SAFETY: pipe fills two descriptors, flagged and closed here.
            unsafe {
                assert_eq!(libc::pipe(fds.as_mut_ptr()), 0);
                for fd in fds {
                    libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
                }
                for fd in fds {
                    libc::close(fd);
                }
            }
        });
        assert!(stray > 0, "the check caught nothing: none of 400 children got an end of a pipe made in two steps ({made} made)");
        eprintln!("made in two steps: {stray} of 400 children got a pipe end ({made} made)");
    }
}
