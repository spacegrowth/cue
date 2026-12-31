//! Which claude.ai connectors still wait for a sign-in on a machine, or on this Mac (#2070). A running Claude Code can't
//! say: turned off and on again (or reconnected), one that was never signed in to reads "connected", its tools listed,
//! and only a call to one of them is refused (checked on 2.1.319 to 2.1.358; `claude mcp list` says the same). What a
//! session has as it starts is right, so a Claude Code is started for a moment, given no message (no tokens, no
//! conversation kept, no hooks), and asked for its list.

use serde_json::Value;
use std::time::Duration;

/// Asked until the connectors are listed: a machine's Claude Code lists them up to 6 s after it starts.
const SCRIPT: &str = r#"[ -r "$HOME/.cue/env.sh" ] && [ -n "$CUE_THERE" ] && . "$HOME/.cue/env.sh"
out=$(mktemp) || exit 1
say() { printf '{"type":"control_request","request_id":"%s","request":{"subtype":"%s"}}\n' "$1" "$2"; }
cd "$HOME" && { say 0 initialize; i=0; while [ $i -lt 12 ]; do i=$((i+1)); sleep 1; say $i mcp_status; sleep 0.3; grep -q '"claudeai"' "$out" && break; done; } | claude -p --input-format stream-json --output-format stream-json --verbose --no-session-persistence --settings '{"disableAllHooks":true}' >"$out" 2>/dev/null
cat "$out"; rm -f "$out""#;

const LIMIT: Duration = Duration::from_secs(25);

/// The connectors by name, and whether each waits for a sign-in, as a Claude Code started now on `machine` ("": this
/// Mac) has them. Blocking, 2 to 15 s.
pub(super) fn now(machine: &str) -> Result<Vec<(String, bool)>, String> {
    let said = if machine.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let mut c = std::process::Command::new(shell);
        c.args(["-lic", &format!("exec /bin/sh -c {}", crate::machines::shq(SCRIPT))]);
        crate::machines::output_within(c, LIMIT)?
    } else {
        let m = crate::machines::get(machine).ok_or_else(|| format!("{machine} isn't one of your machines any more"))?;
        crate::machines::run(&m.host, &format!("CUE_THERE=1\n{SCRIPT}"))?
    };
    read(&said).ok_or_else(|| "Claude Code didn't list its claude.ai connectors".to_string())
}

/// The connectors in the last list in `said` (Claude Code's lines) that has any.
fn read(said: &str) -> Option<Vec<(String, bool)>> {
    said.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|v| {
        let rows = v.pointer("/response/response/mcpServers")?.as_array()?;
        let all: Vec<(String, bool)> = rows.iter().filter(|r| r["scope"] == "claudeai").filter_map(|r| Some((r["name"].as_str()?.to_string(), r["status"] == "needs-auth"))).collect();
        (!all.is_empty()).then_some(all)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeSsh, World, RUNS_IT};

    /// A machine whose Claude Code lists no connector until it's asked for the third time, as a real one does while it
    /// renews its sign-in: asked again until it does, and the one waiting for a sign-in told apart.
    #[test]
    fn a_machine_is_asked_until_its_connectors_are_listed() {
        let _w = World::new();
        let ssh = FakeSsh::new();
        ssh.host("connector-box", RUNS_IT);
        let m = crate::machines::add("connector-box", "").unwrap();
        crate::machines::run(&m.host, "true").unwrap();
        let home = ssh.home("connector-box");
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let list = |rows: &str| format!(r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"1","response":{{"mcpServers":[{rows}]}}}}}}"#);
        let full = list(r#"{"name":"claude.ai Mail","status":"needs-auth","scope":"claudeai"},{"name":"claude.ai Docs","status":"pending","scope":"claudeai"},{"name":"web","status":"needs-auth","scope":"user"}"#);
        std::fs::write(bin.join("claude"), format!("#!/bin/sh\nn=0\nwhile read -r l; do case \"$l\" in *mcp_status*) n=$((n+1)); if [ $n -lt 3 ]; then echo '{}'; else echo '{full}'; fi ;; esac; done\n", list(""))).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(bin.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let env = home.join(".cue/env.sh");
        let had = std::fs::read_to_string(&env).unwrap_or_default();
        std::fs::write(&env, format!("{had}PATH=\"{}:/usr/bin:/bin\"; export PATH\n", bin.display())).unwrap();
        assert_eq!(now(&m.name).unwrap(), [("claude.ai Mail".to_string(), true), ("claude.ai Docs".to_string(), false)]);
    }

    #[test]
    fn a_list_without_connectors_says_nothing_about_them() {
        assert_eq!(read(r#"{"type":"control_response","response":{"response":{"mcpServers":[{"name":"web","status":"connected","scope":"user"}]}}}"#), None);
        assert_eq!(read("not json"), None);
    }

    /// A real machine (CUE_TEST_REAL_MACHINE=<ssh host>, Claude Code signed in): its connectors are listed, in time.
    #[test]
    #[ignore = "needs a real machine: CUE_TEST_REAL_MACHINE=<ssh host>"]
    fn a_real_machines_connectors_are_listed() {
        let host = std::env::var("CUE_TEST_REAL_MACHINE").expect("set CUE_TEST_REAL_MACHINE");
        let _w = World::new();
        let ssh = FakeSsh::new();
        ssh.through("#!/bin/sh\nexec /usr/bin/ssh \"$@\"\n");
        let m = crate::machines::add(&host, "").unwrap();
        let t = std::time::Instant::now();
        let all = now(&m.name).unwrap();
        eprintln!("-- {} connectors, {} waiting for a sign-in, in {} ms", all.len(), all.iter().filter(|(_, w)| *w).count(), t.elapsed().as_millis());
        assert!(!all.is_empty());
    }
}
