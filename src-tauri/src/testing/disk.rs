//! The free disk space tests see (#2202). What Cue does with a machine's free space (no new session on a full one, build
//! files cleared on a low one) was decided in tests by the disk of the Mac they ran on, so they failed on a nearly full
//! one. In a test build, each script that reads it starts with `STAND_IN`: `df` says there's room, unless the test has a
//! `df` of its own first on the PATH (desk_health.rs `set_disk`, desk_disk_one.rs `Here`, desk_setups' `free_here`).
//! The app you install has none of this: it reads the real disk.

/// Free space where a test says nothing of it, in KB: 1 TB, over any limit a Desk can set.
const ROOM_KB: u64 = 1024 * 1024 * 1024;

/// Set for this test process and what it starts here, the stand-ins for other machines too; a machine in Docker, a
/// real one, never has them, and its own disk is read.
const FREE: &str = "CUE_TEST_FREE_KB";
/// Where the tests' own programs are: a `df` from there is a test's, and is read.
const OURS: &str = "CUE_TEST_TMP";

/// What a script that reads free space starts with, in tests.
pub(crate) const STAND_IN: &str = r#"if [ -n "${CUE_TEST_FREE_KB:-}" ]; then case "$(command -v df)" in
  "$CUE_TEST_TMP"/*) ;;
  *) df() { printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk1 1999999999 1 %s 1%% /\n' "$CUE_TEST_FREE_KB"; } ;;
esac; fi
"#;

/// Before any test runs (sandbox.rs).
pub(super) fn stand_in() {
    std::env::set_var(FREE, ROOM_KB.to_string());
    std::env::set_var(OURS, std::env::temp_dir().components().as_path());
}

#[cfg(test)]
mod tests {
    use crate::desk::hub::landing::{disk, fit};

    fn said(script: &str, path: &str, real: bool) -> String {
        let mut sh = std::process::Command::new("/bin/sh");
        // A login shell that isn't there: the PATH stays the one given here.
        sh.args(["-c", script]).env("PATH", path).env("SHELL", "/no-such-shell");
        if real {
            sh.env_remove(super::FREE);
        }
        String::from_utf8_lossy(&sh.output().unwrap().stdout).to_string()
    }

    /// The free space both of Cue's readings say, with `df` the one in folder `dir`.
    fn both(dir: &std::path::Path, real: bool) -> [Option<u64>; 2] {
        let path = format!("{}:/usr/bin:/bin", dir.display());
        // The ask puts Homebrew's folders before the PATH it's given; no `df` is there.
        let asked = fit::read_said(&said(&fit::ask_script(None, &[]), &path, real), &[], 1).free_kb;
        let looked = disk::read_said(&said(&format!("{}echo \"CUEDISK:free:$(cue_free /)\"\n", disk::common()), &path, real)).free_kb;
        [asked, looked]
    }

    #[test]
    fn a_nearly_full_mac_reads_as_one_with_room_unless_the_test_says_how_full_it_is() {
        use std::os::unix::fs::PermissionsExt;
        // A `df` outside the tests' folder, as the Mac's own is, saying 5 GB; and a test's own, saying 1000 KB.
        let mac = std::path::PathBuf::from(format!("/tmp/cue-df-{}", std::process::id()));
        let ours = std::env::temp_dir().join(format!("cue-df-own-{}", std::process::id()));
        for (dir, kb) in [(&mac, 5 * 1024 * 1024), (&ours, 1000)] {
            std::fs::create_dir_all(dir).unwrap();
            let df = dir.join("df");
            std::fs::write(&df, format!("#!/bin/sh\necho 'Filesystem 1024-blocks Used Available Capacity Mounted on'\necho '/dev/disk1 480000000 1 {kb} 99% /'\n")).unwrap();
            std::fs::set_permissions(&df, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(both(&ours, false), [Some(1000); 2], "a test's own disk is what's read");
        if !std::env::temp_dir().starts_with("/tmp") {
            assert_eq!(both(&mac, false), [Some(super::ROOM_KB); 2], "the Mac's own disk isn't");
        }
        // Without the stand-in's words, as on a machine in Docker: that machine's own disk.
        assert_eq!(both(&mac, true), [Some(5 * 1024 * 1024); 2], "its real disk, read as it is");
        let _ = std::fs::remove_dir_all(&mac);
        let _ = std::fs::remove_dir_all(&ours);
    }
}
