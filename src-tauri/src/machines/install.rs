//! Installing an agent on a machine for you (the machine's page: Install Pi, Install Codex): with npm there, into
//! npm's global folder when it's yours to write to. Never with sudo: when the folder isn't yours, it says what to run.

use super::{how_to_install, run, Machine};

/// The npm package and the program it gives, for an agent Cue can install with npm (its how_to_install line).
pub fn npm_package(tool: &str) -> Option<(&'static str, &'static str)> {
    let package = how_to_install(tool).strip_prefix("npm install -g ")?;
    let program = match tool {
        "pi" => "pi",
        "codex" => "codex",
        _ => return None,
    };
    Some((package, program))
}

/// What runs on the machine: npm there, its global folder yours to write to, the install, its last lines, and
/// whether the program is on your PATH there now. Lines starting `CUE:` are Cue's to read.
fn script(package: &str, program: &str) -> String {
    format!(
        r#"command -v npm >/dev/null 2>&1 || {{ echo "CUE:NONPM"; exit 0; }}
root=$(npm root -g 2>/dev/null)
[ -n "$root" ] || {{ echo "CUE:NOROOT"; exit 0; }}
w=$root
while [ ! -e "$w" ] && [ "$w" != / ]; do w=$(dirname "$w"); done
[ -w "$w" ] || {{ echo "CUE:NOTYOURS $root"; exit 0; }}
out=$(npm install -g {package} 2>&1); code=$?
printf '%s\n' "$out" | tail -n 12
echo "CUE:EXIT $code"
if command -v {program} >/dev/null 2>&1; then echo "CUE:FOUND"; else echo "CUE:BIN $(npm prefix -g 2>/dev/null)/bin"; fi
"#
    )
}

/// What to run instead when npm's global folder `root` isn't yours: a folder of your own for npm, on your PATH.
fn not_yours(name: &str, root: &str) -> String {
    format!(
        "npm's global folder on {name} ({root}) isn't yours to write to, and Cue doesn't use sudo. Run there: mkdir -p ~/.npm-global && npm config set prefix ~/.npm-global, then add ~/.npm-global/bin to your PATH (in ~/.profile), log in again and press Install again. Or install Node.js with nvm, whose folder is yours."
    )
}

/// Claude Code's own installer (its how_to_install line), run there as you: it puts `claude` in ~/.local/bin, no
/// sudo and no npm. The script's lines as `script`'s, so `said` reads both.
const CLAUDE_URL: &str = "https://claude.ai/install.sh";
fn claude_script() -> String {
    format!(
        r#"command -v curl >/dev/null 2>&1 || {{ echo "CUE:NOCURL"; exit 0; }}
s=$(curl -fsSL {CLAUDE_URL} 2>&1) || {{ printf '%s\n' "$s" | tail -n 3; echo "CUE:NODL"; exit 0; }}
out=$(printf '%s\n' "$s" | bash 2>&1); code=$?
printf '%s\n' "$out" | tail -n 12
echo "CUE:EXIT $code"
if command -v claude >/dev/null 2>&1; then echo "CUE:FOUND"; else echo "CUE:BIN $HOME/.local/bin"; fi
"#
    )
}

/// Install `tool` on `m`: Pi or Codex with npm there, Claude Code with its own installer. What it did, or why it
/// couldn't and what to run instead.
pub fn install(m: &Machine, tool: &str) -> Result<String, String> {
    let name = super::display_name(&m.name);
    if tool == "claude" {
        let out = run(&m.host, &claude_script())?;
        if out.contains("CUE:NOCURL") {
            return Err(format!("curl isn't on {name}: install it there (sudo apt install curl), then press Install again"));
        }
        if out.contains("CUE:NODL") {
            return Err(format!("{name} couldn't download Claude Code's installer from {CLAUDE_URL}: check it reaches the web, then press Install again"));
        }
        return said(&out, &name, "Claude Code");
    }
    let (package, program) = npm_package(tool).ok_or_else(|| format!("Cue can't install {tool} for you: {}", how_to_install(tool)))?;
    let label = if tool == "pi" { "Pi" } else { "Codex" };
    let out = run(&m.host, &script(package, program))?;
    said(&out, &name, label)
}

/// The script's output read: Ok(what it did), or Err(why not, and what to run there).
fn said(out: &str, name: &str, label: &str) -> Result<String, String> {
    let cue = |k: &str| out.lines().find_map(|l| l.trim().strip_prefix(k).map(|r| r.trim().to_string()));
    if cue("CUE:NONPM").is_some() {
        return Err(format!("npm isn't on {name}: install Node.js there first (nvm is easiest), then press Check now"));
    }
    if cue("CUE:NOROOT").is_some() {
        return Err(format!("npm on {name} didn't say where its global folder is"));
    }
    if let Some(root) = cue("CUE:NOTYOURS") {
        return Err(not_yours(name, &root));
    }
    let npm: Vec<&str> = out.lines().filter(|l| !l.trim().starts_with("CUE:") && !l.trim().is_empty()).collect();
    match cue("CUE:EXIT").as_deref() {
        Some("0") => {}
        Some(_) if npm.iter().any(|l| l.contains("EACCES") || l.contains("permission denied")) => return Err(not_yours(name, "its prefix")),
        Some(code) => {
            let last = npm.iter().rev().take(3).rev().copied().collect::<Vec<_>>().join(" ");
            let who = if label == "Claude Code" { "Its installer" } else { "npm" };
            return Err(format!("{who} couldn't install {label} on {name} (exit {code}): {last}"));
        }
        None => return Err(format!("Installing {label} on {name} didn't finish (the connection may have dropped): press Check now to see")),
    }
    if cue("CUE:FOUND").is_some() {
        return Ok(format!("Installed {label} on {name}"));
    }
    let bin = cue("CUE:BIN").unwrap_or_default();
    Err(format!("{label} is installed on {name}, but {bin} isn't on your PATH there: add it (in ~/.profile), then press Check now"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeSsh;

    /// A machine with npm (a stand-in) whose global folder is npm/ under its home: `npm install -g` puts the program
    /// in npm/bin, which is on PATH, unless the folder isn't writable. Run as RUNS_IT does, but its "login shell" reads
    /// no profile (this Mac's would put its own npm first on PATH) and any npm there is pointed at the machine's own
    /// folder (npm_config_prefix): an install in a test never reaches this Mac's global npm folder.
    fn npm_there(ssh: &FakeSsh, host: &str, writable: bool) {
        let lock = if writable { "" } else { "chmod 555 \"$HOME/npm/lib/node_modules\"; " };
        ssh.host(
            host,
            &format!(
                r#"mkdir -p "$FAKE_HOME/npm/lib/node_modules" "$FAKE_HOME/npm/bin" "$FAKE_HOME/tools"
cat >"$FAKE_HOME/tools/npm" <<'NPM'
#!/bin/sh
p="$HOME/npm"
case "$1 $2" in
  "root -g") echo "$p/lib/node_modules" ;;
  "prefix -g") echo "$p" ;;
  "install -g") echo "$3" >>"$HOME/npm-calls"; touch "$p/lib/node_modules/x" 2>/dev/null || {{ echo "npm error code EACCES" >&2; exit 243; }}; b="$p/bin/$(basename "$3" -coding-agent)"; printf '#!/bin/sh\necho 1.0\n' >"$b"; chmod 755 "$b"; echo "added 1 package" ;;
esac
NPM
printf '#!/bin/sh\nshift\nexec /bin/sh -c "$1"\n' >"$FAKE_HOME/tools/login-shell"
chmod 755 "$FAKE_HOME/tools/npm" "$FAKE_HOME/tools/login-shell"
chmod 755 "$FAKE_HOME/npm/lib/node_modules"
HOME="$FAKE_HOME" sh -c '{lock}true'
HOME="$FAKE_HOME" SHELL="$FAKE_HOME/tools/login-shell" PATH="$FAKE_HOME/tools:$FAKE_HOME/npm/bin:/usr/bin:/bin" npm_config_prefix="$FAKE_HOME/npm" exec /bin/sh -c "$1""#
            ),
        );
    }

    #[test]
    fn pi_is_installed_with_npm_there_and_found_on_the_path_after() {
        let ssh = FakeSsh::new();
        npm_there(&ssh, "cue-test-npm-ok", true);
        let m = Machine { host: "cue-test-npm-ok".into(), name: "cue-test-npm-ok".into(), ..Default::default() };
        assert_eq!(install(&m, "pi").unwrap(), "Installed Pi on cue-test-npm-ok");
        let calls = std::fs::read_to_string(ssh.home("cue-test-npm-ok").join("npm-calls")).unwrap();
        assert_eq!(calls.trim(), "@earendil-works/pi-coding-agent", "the package how_to_install names");
    }

    #[test]
    fn codex_is_installed_with_npm_there_and_found_on_the_path_after() {
        let ssh = FakeSsh::new();
        npm_there(&ssh, "cue-test-npm-codex", true);
        let m = Machine { host: "cue-test-npm-codex".into(), name: "cue-test-npm-codex".into(), ..Default::default() };
        assert_eq!(install(&m, "codex").unwrap(), "Installed Codex on cue-test-npm-codex");
        let calls = std::fs::read_to_string(ssh.home("cue-test-npm-codex").join("npm-calls")).unwrap();
        assert_eq!(calls.trim(), "@openai/codex");
    }

    /// A machine with curl (a stand-in) that hands back Claude Code's installer: a script putting `claude` in
    /// ~/.local/bin, which is on PATH there when `on_path`. Nothing reaches the web.
    fn curl_there(ssh: &FakeSsh, host: &str, on_path: bool) {
        let path = if on_path { "$FAKE_HOME/.local/bin:" } else { "" };
        ssh.host(
            host,
            &format!(
                r##"mkdir -p "$FAKE_HOME/tools"
cat >"$FAKE_HOME/tools/curl" <<'CURL'
#!/bin/sh
echo "$@" >>"$HOME/curl-calls"
echo 'mkdir -p "$HOME/.local/bin"; printf "#!/bin/sh\necho 2.0\n" >"$HOME/.local/bin/claude"; chmod 755 "$HOME/.local/bin/claude"; echo "Claude Code installed"'
CURL
printf '#!/bin/sh\nshift\nexec /bin/sh -c "$1"\n' >"$FAKE_HOME/tools/login-shell"
chmod 755 "$FAKE_HOME/tools/curl" "$FAKE_HOME/tools/login-shell"
HOME="$FAKE_HOME" SHELL="$FAKE_HOME/tools/login-shell" PATH="{path}$FAKE_HOME/tools:/usr/bin:/bin" exec /bin/sh -c "$1""##
            ),
        );
    }

    #[test]
    fn claude_code_is_installed_with_its_own_installer_there_and_a_folder_off_the_path_is_said() {
        let ssh = FakeSsh::new();
        curl_there(&ssh, "cue-test-claude-ok", true);
        let m = Machine { host: "cue-test-claude-ok".into(), name: "cue-test-claude-ok".into(), ..Default::default() };
        assert_eq!(install(&m, "claude").unwrap(), "Installed Claude Code on cue-test-claude-ok");
        let calls = std::fs::read_to_string(ssh.home("cue-test-claude-ok").join("curl-calls")).unwrap();
        assert_eq!(calls.trim(), format!("-fsSL {CLAUDE_URL}"), "the installer how_to_install names");
        assert!(how_to_install("claude").contains(CLAUDE_URL));
        assert_eq!(ssh.calls_with("cue-test-claude-ok", "sudo"), 0);

        curl_there(&ssh, "cue-test-claude-off-path", false);
        let m = Machine { host: "cue-test-claude-off-path".into(), name: "cue-test-claude-off-path".into(), ..Default::default() };
        let e = install(&m, "claude").unwrap_err();
        assert!(e.starts_with("Claude Code is installed on cue-test-claude-off-path, but") && e.contains("/.local/bin isn't on your PATH there"), "{e}");
        assert!(said("CUE:EXIT 1\nboom\n", "box", "Claude Code").unwrap_err().starts_with("Its installer couldn't install Claude Code on box"));
    }

    #[test]
    fn a_global_folder_that_isnt_yours_says_what_to_run_and_never_tries_sudo() {
        let ssh = FakeSsh::new();
        npm_there(&ssh, "cue-test-npm-locked", false);
        let m = Machine { host: "cue-test-npm-locked".into(), name: "cue-test-npm-locked".into(), ..Default::default() };
        let e = install(&m, "pi").unwrap_err();
        assert!(e.contains("isn't yours to write to") && e.contains("npm config set prefix ~/.npm-global"), "{e}");
        assert!(!ssh.home("cue-test-npm-locked").join("npm-calls").exists(), "npm install never ran");
        assert_eq!(ssh.calls_with("cue-test-npm-locked", "sudo"), 0);
        let _ = std::process::Command::new("chmod").args(["-R", "u+w"]).arg(ssh.home("cue-test-npm-locked")).status();
    }

    #[test]
    fn no_npm_there_says_to_install_node_first_and_an_agent_npm_doesnt_carry_isnt_tried() {
        // Read from what the script says (a machine played here would find this Mac's own npm).
        assert!(said("CUE:NONPM\n", "box", "Pi").unwrap_err().starts_with("npm isn't on box"));
        let ssh = FakeSsh::new();
        let m = Machine { host: "cue-test-no-npm".into(), name: "cue-test-no-npm".into(), ..Default::default() };
        assert!(install(&m, "tmux").unwrap_err().starts_with("Cue can't install tmux for you"));
        assert_eq!(ssh.calls_with("cue-test-no-npm", ""), 0, "nothing run there for it");
        assert_eq!(npm_package("codex"), Some(("@openai/codex", "codex")));
    }

    #[test]
    fn what_npm_said_is_read_plainly() {
        let e = said("npm error code EACCES\nCUE:EXIT 243\nCUE:BIN /usr/local/bin\n", "box", "Pi").unwrap_err();
        assert!(e.contains("isn't yours to write to"), "{e}");
        let e = said("npm error 404 Not Found\nCUE:EXIT 1\nCUE:BIN /x/bin\n", "box", "Pi").unwrap_err();
        assert!(e.starts_with("npm couldn't install Pi on box (exit 1): npm error 404 Not Found"), "{e}");
        let e = said("added 1 package\nCUE:EXIT 0\nCUE:BIN /home/me/.npm-global/bin\n", "box", "Pi").unwrap_err();
        assert!(e.contains("/home/me/.npm-global/bin isn't on your PATH there"), "{e}");
        assert!(said("added 1\n", "box", "Pi").unwrap_err().contains("didn't finish"));
    }
}
