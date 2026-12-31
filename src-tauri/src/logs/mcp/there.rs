//! The servers this Mac has that another machine's Claude Code doesn't list (#2070), and whether one can be set up there
//! as it is: only when nothing of yours goes with it. A server with a key (a header, an environment value, one in its
//! address or arguments), or a path that's only on this Mac, is never copied: it's said, for you to set up there.

use super::*;

/// A server this Mac has and a machine's session doesn't.
#[derive(Debug, PartialEq)]
pub struct Absent {
    pub name: String,
    /// What `claude mcp add` takes to set it up there; or why it's left to you.
    pub add: Result<Vec<String>, String>,
    /// The program it runs, for one that's no web address.
    pub program: Option<String>,
}

const HAS_KEY: &str = "it uses a key, which Cue doesn't copy. Set it up there yourself";

/// This Mac's servers for a project (yours in every folder, and those of `folder`, its folder here) that aren't among
/// `listed` (name, address), by name or by address: the same service may be there as a claude.ai connector. One you
/// turned off for the project here isn't missed. Ones from a `.mcp.json` come with the project's own files.
pub fn absent_there(folder: Option<&str>, listed: &[(String, String)]) -> Vec<Absent> {
    absent_in(&read_json(&claude_json_path()), folder.map(project_key).as_deref(), listed)
}

fn absent_in(cfg: &Value, key: Option<&str>, listed: &[(String, String)]) -> Vec<Absent> {
    let proj = key.and_then(|k| cfg.pointer(&format!("/projects/{}", escape(k))));
    let off = off_in(proj);
    let local = servers_in(proj.and_then(|p| p.get("mcpServers"))).into_iter().map(|(n, d)| (n, d, "local"));
    let mut out: Vec<Absent> = vec![];
    for (name, def, scope) in local.chain(servers_in(cfg.get("mcpServers")).into_iter().map(|(n, d)| (n, d, "user"))) {
        let url = plain_url(def["url"].as_str().unwrap_or_default());
        let there = listed.iter().any(|(n, u)| *n == name || (!url.is_empty() && plain_url(u) == url));
        if there || off.contains(&name) || out.iter().any(|a| a.name == name) {
            continue;
        }
        out.push(Absent { add: add_words(&name, &def, scope), program: def["command"].as_str().map(str::to_string), name });
    }
    out
}

fn plain_url(u: &str) -> &str {
    u.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/')
}

/// The words after `claude mcp add` for `def`, or why it isn't Cue's to set up.
fn add_words(name: &str, def: &Value, scope: &str) -> Result<Vec<String>, String> {
    if name.starts_with('-') || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("its name can't be given to Claude Code there. Set it up there yourself".into());
    }
    let filled = |k: &str| def[k].as_object().is_some_and(|o| !o.is_empty());
    if filled("env") || filled("headers") {
        return Err(HAS_KEY.into());
    }
    let known = ["type", "url", "command", "args", "env", "headers"];
    if def.as_object().is_some_and(|o| o.keys().any(|k| !known.contains(&k.as_str()))) {
        return Err("it has settings Cue doesn't copy. Set it up there yourself".into());
    }
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if let Some(url) = def["url"].as_str().filter(|u| !u.is_empty()) {
        // A key can be in the address itself: after a "?", before an "@", or as a long word of its path.
        if url.contains(['?', '#', '@']) || crate::hub::machine_rules::may_hold_secret(url) {
            return Err(HAS_KEY.into());
        }
        let kind = if def["type"] == "sse" { "sse" } else { "http" };
        return Ok(words(&["--transport", kind, "--scope", scope, name, url]));
    }
    let command = def["command"].as_str().filter(|c| !c.is_empty()).ok_or("Cue can't tell what it runs. Set it up there yourself")?;
    let args: Vec<&str> = def["args"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let line = std::iter::once(command).chain(args.iter().copied()).collect::<Vec<_>>();
    if line.iter().any(|w| crate::hub::machine_rules::may_hold_secret(w)) {
        return Err(HAS_KEY.into());
    }
    if line.iter().any(|w| crate::hub::machine_rules::names_private_path(w) || w.starts_with("./") || w.starts_with("../")) {
        return Err("it runs from a folder on this Mac. Set it up there yourself".into());
    }
    let mut out = words(&["--scope", scope, name, "--"]);
    out.extend(line.iter().map(|w| w.to_string()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Value {
        json!({
            "mcpServers": {
                "tracker": { "type": "http", "url": "https://mcp.tracker.example/mcp" },
                "keyed": { "type": "http", "url": "https://keyed.example/mcp", "headers": { "Authorization": "Bearer x" } },
                "in-address": { "type": "http", "url": "https://hook.example/mcp?key=abc" },
            },
            "projects": { "/me/shop": {
                "mcpServers": {
                    "browser": { "type": "stdio", "command": "npx", "args": ["browser-mcp@latest"], "env": {} },
                    "mine": { "command": "node", "args": ["/me/tools/server.js"] },
                    "quiet": { "command": "npx", "args": ["quiet-mcp"] },
                },
                "disabledMcpServers": ["quiet"],
            } },
        })
    }

    #[test]
    fn what_this_mac_has_and_the_machine_doesnt_with_what_adds_it_and_never_a_key_or_a_path_of_this_mac() {
        let all = absent_in(&cfg(), Some("/me/shop"), &[]);
        let of = |n: &str| all.iter().find(|a| a.name == n).unwrap_or_else(|| panic!("{n} in {all:?}"));
        assert_eq!(of("tracker").add.as_ref().unwrap().join(" "), "--transport http --scope user tracker https://mcp.tracker.example/mcp");
        assert_eq!(of("browser").add.as_ref().unwrap().join(" "), "--scope local browser -- npx browser-mcp@latest");
        assert_eq!(of("browser").program.as_deref(), Some("npx"));
        assert_eq!(of("keyed").add.as_ref().unwrap_err(), HAS_KEY);
        assert_eq!(of("in-address").add.as_ref().unwrap_err(), HAS_KEY);
        assert!(of("mine").add.as_ref().unwrap_err().contains("a folder on this Mac"));
        assert!(!all.iter().any(|a| a.name == "quiet"), "off here: not missed there");
    }

    #[test]
    fn a_server_there_under_its_name_or_as_a_connector_at_the_same_address_isnt_missed() {
        let listed = [("claude.ai Tracker".to_string(), "https://mcp.tracker.example/mcp/".to_string()), ("keyed".to_string(), String::new())];
        let names: Vec<String> = absent_in(&cfg(), None, &listed).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["in-address"], "and nothing of a project this Mac has no folder for");
    }

    #[test]
    fn what_cue_cant_give_claude_code_as_it_is_is_left_to_you() {
        for def in [
            json!({ "command": "npx", "args": ["x", "--api-key=1"] }),
            json!({ "url": "https://x.example/s/a1b2c3d4e5f6a1b2c3d4e5f6a1b2/mcp" }),
            json!({ "url": "https://x.example/mcp", "oauth": { "clientId": "a" } }),
            json!({ "command": "/opt/tools/serve" }),
            json!({ "command": "node", "args": ["./serve.js"] }),
            json!({}),
        ] {
            assert!(add_words("x", &def, "user").is_err(), "{def}");
        }
        assert!(add_words("--scope", &json!({ "url": "https://x.example/mcp" }), "user").is_err());
    }
}
