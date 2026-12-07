//! What you set for a machine in the Machines window, besides its address: the name Cue shows for it, its folder
//! (where new sessions there start) and whether you trust that folder and every folder in it. Trusted, Claude Code is
//! started there without Cue's "Trust this folder?" (hub/starting.rs) and marked trusted there without its card
//! (hub/machine_trust.rs): only for a folder whose real path is the machine's folder's or inside it.

use super::{edit, remote_dir, run, valid_host, Machine};
use serde::Deserialize;

/// Changes to a machine: a field left out stays as it was.
#[derive(Deserialize, Default, Debug, Clone)]
pub struct Changes {
    pub label: Option<String>,
    pub host: Option<String>,
    pub folder: Option<String>,
    pub trust: Option<bool>,
}

/// `c`'s fields tidied and checked: a bad one says what's wrong, and nothing is saved.
fn checked(c: &Changes) -> Result<Changes, String> {
    let label = c.label.as_deref().map(str::trim);
    if label.is_some_and(|l| l.chars().count() > 40) {
        return Err("Keep its name under 40 characters".into());
    }
    let host = c.host.as_deref().map(str::trim);
    if host.is_some_and(|h| !valid_host(h)) {
        return Err("Use an SSH alias from ~/.ssh/config, or user@host (letters, digits, @ . _ - only)".into());
    }
    let folder = c.folder.as_deref().map(str::trim).map(|f| if f == "/" { f } else { f.trim_end_matches('/') });
    if folder.is_some_and(|f| f.len() > 500 || f.chars().any(char::is_control)) {
        return Err("That isn't a folder".into());
    }
    Ok(Changes { label: label.map(String::from), host: host.map(String::from), folder: folder.map(String::from), trust: c.trust })
}

/// Machine `name` with changes `c`, saved. A new address must be one no other machine has.
pub fn update(name: &str, c: &Changes) -> Result<Machine, String> {
    let c = checked(c)?;
    edit(|all| {
        if let Some(h) = &c.host {
            if all.iter().any(|m| m.name != name && &m.host == h) {
                return Err(format!("{h} is added already"));
            }
        }
        let m = all.iter_mut().find(|m| m.name == name).ok_or("that machine isn't added")?;
        if let Some(l) = c.label.clone() {
            m.label = l;
        }
        if let Some(h) = c.host.clone() {
            m.host = h;
        }
        if let Some(f) = c.folder.clone() {
            m.folder = f;
        }
        if let Some(t) = c.trust {
            m.trust = t;
        }
        Ok(m.clone())
    })
}

/// Add a machine (`super::add`) with its name, folder and trust set at once.
pub fn add_with(host: &str, name: &str, c: &Changes) -> Result<Machine, String> {
    let c = Changes { host: None, ..checked(c)? };
    let m = super::add(host, name)?;
    update(&m.name, &c)
}

/// One line of shell, for a script run on machine `m`: the real path of its folder when you trust it, else nothing
/// (an empty line either way when it isn't a folder there).
pub(crate) fn trusted_root_line(m: &Machine) -> String {
    if !m.trust || m.folder.is_empty() {
        return "echo".into();
    }
    // From home first, so a relative folder means the same here as in trusted_root, whatever the script did before.
    format!("( cd && cd -- {} 2>/dev/null && pwd -P ) || echo", remote_dir(&m.folder))
}

/// The real path of the folder you trust on machine `m`, asked of the machine (an SSH trip): None when you trust
/// none there, or it can't be told.
pub fn trusted_root(m: &Machine) -> Option<String> {
    if !m.trust || m.folder.is_empty() {
        return None;
    }
    run(&m.host, &trusted_root_line(m)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Whether real path `dir` is `root` or a folder inside it (both real paths: `..` and links already resolved).
pub fn within(root: &str, dir: &str) -> bool {
    if root.is_empty() || !root.starts_with('/') {
        return false;
    }
    let root = root.trim_end_matches('/');
    let dir = dir.trim_end_matches('/');
    dir == root || dir.starts_with(&format!("{root}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_inside_the_trusted_one_only_by_whole_path_parts() {
        assert!(within("/home/u/code", "/home/u/code"));
        assert!(within("/home/u/code/", "/home/u/code/api"));
        assert!(!within("/home/u/code", "/home/u/codebase"), "a name that only starts the same is another folder");
        assert!(!within("/home/u/code", "/home/u"));
        assert!(!within("", "/home/u/code"), "nothing trusted");
        assert!(!within("~/code", "/home/u/code"), "only a real path counts");
        assert!(within("/", "/srv/x"));
    }
}
