//! Tests run with a home folder of their own, never yours. Much of Cue finds its files from $HOME (its data
//! folder when CUE_HOME isn't set, ~/.claude and ~/.codex settings, logs), and environment variables are shared
//! by every test thread, so one test unsetting CUE_HOME while another cleans up once deleted the socket of the
//! Cue you were using. The test binary moves $HOME before `main`, before any test thread runs (`SANDBOX`), and
//! keeps the real one only to recognise it (`real_home`).

use std::path::PathBuf;
use std::sync::OnceLock;

static REAL_HOME: OnceLock<PathBuf> = OnceLock::new();

/// Your home folder as it was when the tests started: for refusing it, never for using it.
pub fn real_home() -> &'static PathBuf {
    REAL_HOME.get_or_init(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
}

/// Run by the loader before `main`: $HOME becomes a folder of this test process's own.
extern "C" fn sandbox_home() {
    let _ = real_home();
    let home = std::env::temp_dir().join(format!("cue-test-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&home);
    // The window check (scripts/check-window.mjs) runs Playwright's Chromium, which it finds under $HOME: read only.
    // A Mac keeps them in ~/Library/Caches, Linux in ~/.cache.
    if std::env::var_os("PLAYWRIGHT_BROWSERS_PATH").is_none() {
        let found = ["Library/Caches/ms-playwright", ".cache/ms-playwright"].iter().map(|p| real_home().join(p)).find(|c| c.is_dir());
        if let Some(cache) = found {
            std::env::set_var("PLAYWRIGHT_BROWSERS_PATH", cache);
        }
    }
    // A name and email for the commits tests make: without one, git on a Mac makes one up from the host name, and
    // git on Linux refuses to commit.
    let gitconfig = home.join(".gitconfig");
    if !gitconfig.exists() {
        let _ = std::fs::write(gitconfig, "[user]\n\tname = Cue Test\n\temail = test@example.com\n");
    }
    // No login banner in the shells tests start (Ubuntu's "To run a command as administrator…" lands in their output).
    let _ = std::fs::write(home.join(".hushlogin"), "");
    std::env::set_var("HOME", &home);
    super::disk::stand_in();
    // Codex's and Pi's folders move with these (hub/log_paths.rs): exported in your shell, tests would read and delete
    // in your real ones. Without them both are under the test home (~/.codex, ~/.pi/agent).
    for moved in ["CODEX_HOME", "PI_CODING_AGENT_DIR"] {
        std::env::remove_var(moved);
    }
}

#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(target_os = "linux", link_section = ".init_array")]
static SANDBOX: extern "C" fn() = sandbox_home;

#[cfg(test)]
mod tests {
    #[test]
    fn tests_run_with_a_home_of_their_own_from_the_start() {
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap());
        assert_ne!(&home, super::real_home(), "$HOME is still yours");
        assert!(home.ends_with(format!("cue-test-home-{}", std::process::id())));
        assert!(!crate::server::cue_dir().starts_with(super::real_home()), "Cue's folder resolves under your home");
        assert!(std::env::var_os("CODEX_HOME").is_none() && std::env::var_os("PI_CODING_AGENT_DIR").is_none(), "your Codex or Pi folder is still set");
        assert!(crate::hub::codex_sessions_dir().starts_with(&home), "Codex's sessions resolve outside the test home");
        assert!(crate::hub::pi_sessions_dir().starts_with(&home), "Pi's sessions resolve outside the test home");
    }
}
