//! The Desk settings that decide when Cue asks you (#2097), changed by a lead's `LANDS: <part> -> <choice>` as every
//! other setting is (desk/hub/lead/lands.rs saves it, with Undo):
//!
//! - `ask before <kind> -> yes | no | except what can be rebuilt` (or `ask me before -> <kinds> | nothing`): Ask me
//!   before (desk/one_way.rs), per project;
//! - `build folders [trim] -> add <path> | remove <path> | suggested`: what Cue clears (desk/build_files.rs);
//! - `clear build files on <machine> -> yes | no`: your yes to Cue clearing them there (hub/landing/disk.rs);
//! - `lead hands work off -> on | off` (hub/lead/lead_guard.rs).
//!
//! Each change also says what in it makes Cue ask less (`asks_less::Less`): those go only on your own words (asks_less.rs).
//! A push after landing (`push -> after | passed`, desk/lands.rs) is one too (`lands_less`).

use crate::desk::one_way::asks_less::Less;
use crate::desk::one_way::{KINDS, REBUILT};
use serde_json::{json, Value};

/// A proposed change: what's saved (`kind` says where), in words, and what in it makes Cue ask less.
pub(crate) struct Proposed {
    pub set: Value,
    pub words: String,
    pub less: Vec<Less>,
}

/// The parts this reads, as the lead is told when it names none.
pub(crate) const PARTS: &str = "ask before <kind>, build folders, build folders trim, clear build files on <machine>, lead hands work off";

fn plain(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The change lead line `LANDS: part -> to` proposes for Desk `desk` (Ask me before kept for project `asks`), when it's
/// one of these; None for any other part. `machines`: Cue's (name, label); `top`: the Desk's folder on this Mac.
pub(crate) fn propose(c: &Value, (desk, asks): (&str, &str), part: &str, to: &str, machines: &[(String, String)], top: &str) -> Option<Result<Proposed, String>> {
    let p = plain(part);
    let ask = ["stop and ask before", "ask me before", "ask before", "asks you first", "ask first", "one way"].iter().find_map(|a| p.strip_prefix(a).map(str::trim));
    if let Some(kind) = ask {
        return Some(ask_before(c, asks, kind, to));
    }
    if let Some(which) = p.strip_prefix("build folders").or_else(|| p.strip_prefix("build files to clear")) {
        return Some(build_folders(desk, which.trim(), to, top));
    }
    if let Some(on) = p.strip_prefix("clear build files") {
        return Some(disk_yes(on.trim().trim_start_matches("on ").trim(), to, machines));
    }
    if ["lead hands work off", "lead hands off", "hands work off", "hands off", "lead guard"].contains(&p.as_str()) {
        return Some(hands_off(to));
    }
    None
}

/// What a change to how work lands makes Cue ask less: a push after each landing, or once its steps pass (#1457).
pub(crate) fn lands_less(part: &str, to: &str) -> Option<Less> {
    let t = plain(to);
    (plain(part) == "push" && matches!(t.as_str(), "after" | "right away" | "passed" | "once my steps pass")).then_some(Less::PushAfter)
}

/// A kind of step as the lead names it ("deleting", "pushing to main", "releases").
fn kind_named(w: &str) -> Option<&'static str> {
    let w = plain(w);
    let w = w.trim_start_matches("a ").trim_start_matches("any ");
    let key = if w.contains("main") || w.contains("master") {
        "main"
    } else if w.starts_with("delet") || w.starts_with("data") || w.starts_with("remov") {
        "data"
    } else if w.starts_with("push") {
        "push"
    } else if w.starts_with("releas") || w.starts_with("publish") || w.starts_with("tag") {
        "release"
    } else if w.starts_with("deploy") {
        "deploy"
    } else if w.contains("outside") {
        "outside"
    } else {
        return None;
    };
    Some(key)
}

/// `ask before <kind> -> yes | no | except what can be rebuilt`, or `ask me before -> <kinds> | nothing`.
fn ask_before(c: &Value, asks: &str, kind: &str, to: &str) -> Result<Proposed, String> {
    if asks.is_empty() {
        return Err("this Desk has no project to ask about".into());
    }
    let before = crate::desk::one_way::kinds_in(c, asks);
    let t = plain(to);
    let mut after: Vec<&'static str> = before.clone();
    let words = if kind.is_empty() {
        // The whole list: the kinds named, Pushing to main kept (it's the push row's, #692).
        after = vec!["main"];
        if !matches!(t.as_str(), "nothing" | "none" | "no" | "off" | "never" | "never ask") {
            for w in t.split([',', '+', '&', '/']).flat_map(|w| w.split(" and ")).map(str::trim).filter(|w| !w.is_empty()) {
                after.push(kind_named(w).ok_or(format!("{w} isn't a kind of step: deleting, pushing, pushing to main, releasing"))?);
            }
        }
        let names: Vec<String> = KINDS.iter().filter(|k| after.contains(&k.key)).map(|k| k.label.to_lowercase()).collect();
        format!("stop and ask before → {}", names.join(", "))
    } else {
        let k = kind_named(kind).ok_or(format!("{kind} isn't a kind of step: deleting, pushing, pushing to main, releasing"))?;
        let label = KINDS.iter().find(|x| x.key == k).map_or(k.to_string(), |x| x.label.to_lowercase());
        after.retain(|x| *x != k && *x != REBUILT);
        let said = if t.contains("rebuil") || t.contains("build folder") {
            if k != "data" {
                return Err("except what can be rebuilt is only for deleting files".into());
            }
            after.extend(["data", REBUILT]);
            "except what can be rebuilt"
        } else if matches!(t.as_str(), "yes" | "ask" | "on" | "always" | "ask me" | "true") {
            after.push(k);
            "yes"
        } else if matches!(t.as_str(), "no" | "off" | "never" | "don't ask" | "never ask" | "false" | "nothing") {
            "no"
        } else {
            return Err(format!("{to} isn't a choice for it: yes, no{}", if k == "data" { " or except what can be rebuilt" } else { "" }));
        };
        format!("stop and ask before {label} → {said}")
    };
    let after: Vec<&'static str> = KINDS.iter().map(|k| k.key).filter(|k| after.contains(k)).chain(after.contains(&REBUILT).then_some(REBUILT)).collect();
    let mut less: Vec<Less> = before.iter().filter(|k| **k != REBUILT && !after.contains(k)).map(|k| Less::AskBefore(*k)).collect();
    if after.contains(&REBUILT) && !before.contains(&REBUILT) && before.contains(&"data") {
        less.push(Less::Rebuilt);
    }
    Ok(Proposed { set: json!({ "kind": "ask_before", "project": asks, "kinds": after }), words, less })
}

/// `build folders [trim] -> add <path> | remove <path> | suggested`: Desk `desk`'s lists, from its folder `top`.
fn build_folders(desk: &str, which: &str, to: &str, top: &str) -> Result<Proposed, String> {
    use crate::desk::build_files::{clean_entry, now, suggest, BuildFiles};
    let trim = which.starts_with("trim") || which.contains("cache");
    let (before, _) = now(desk, top);
    let t = to.trim();
    let mut b = before.clone();
    let list = if trim { &mut b.trim } else { &mut b.clear };
    let lower = t.to_ascii_lowercase();
    if let Some(e) = lower.strip_prefix("add ").map(|_| &t[4..]) {
        let e = clean_entry(e)?;
        if !list.contains(&e) {
            list.push(e);
        }
    } else if let Some(e) = lower.strip_prefix("remove ").map(|_| &t[7..]) {
        let e = clean_entry(e)?;
        list.retain(|x| *x != e);
    } else if lower.starts_with("suggested") || lower == "reset" {
        b = if top.is_empty() { BuildFiles::default() } else { suggest(top) };
    } else {
        return Err(format!("{to} isn't a change to the build folders: add <path>, remove <path> or suggested"));
    }
    let added: Vec<String> = b.clear.iter().chain(&b.trim).filter(|e| !before.clear.contains(e) && !before.trim.contains(e)).cloned().collect();
    let shown = |l: &[String]| if l.is_empty() { "none".to_string() } else { l.join(", ") };
    let words = if trim { format!("shared caches trimmed → {}", shown(&b.trim)) } else { format!("build folders cleared in a finished item's copy → {}", shown(&b.clear)) };
    let less = if added.is_empty() { vec![] } else { vec![Less::BuildFolders(added)] };
    Ok(Proposed { set: json!({ "kind": "build", "clear": b.clear, "trim": b.trim }), words, less })
}

/// `clear build files on <machine> -> yes | no`.
fn disk_yes(on: &str, to: &str, machines: &[(String, String)]) -> Result<Proposed, String> {
    let here = matches!(on, "" | "this mac" | "mac" | "here" | "this machine");
    let m = if here {
        String::new()
    } else {
        machines.iter().find(|(n, l)| plain(n) == on || (!l.is_empty() && plain(l) == on)).map(|(n, _)| n.clone()).ok_or(format!("Cue has no machine called {on}"))?
    };
    let yes = match plain(to).as_str() {
        "yes" | "on" | "allow" | "allowed" | "true" => true,
        "no" | "off" | "never" | "false" | "ask" => false,
        _ => return Err(format!("{to} isn't a choice for it: yes or no")),
    };
    let name = if here { "this Mac".to_string() } else { crate::machines::display_name(&m) };
    let less = if yes { vec![Less::DiskYes] } else { vec![] };
    Ok(Proposed { set: json!({ "kind": "disk_yes", "machine": m, "on": yes }), words: format!("clear build files on {name} → {}", if yes { "yes" } else { "no" }), less })
}

/// `lead hands work off -> on | off`.
fn hands_off(to: &str) -> Result<Proposed, String> {
    let on = match plain(to).as_str() {
        "on" | "yes" | "true" => true,
        "off" | "no" | "false" => false,
        _ => return Err(format!("{to} isn't a choice for it: on or off")),
    };
    let less = if on { vec![] } else { vec![Less::HandsOff] };
    Ok(Proposed { set: json!({ "kind": "hands_off", "on": on }), words: format!("lead hands work off → {}", if on { "on" } else { "off" }), less })
}

/// Cue's own one short question about a change that asks less (asked of you by the lead, or its offer after two yeses):
/// your plain yes to it, within this long, is yours to that change.
const ASKED_MS: u64 = 2 * 60 * 60_000;

/// The questions about a change that asks less put to you, by Desk: (the change, when).
fn asked() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<(Less, u64)>>> {
    static A: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<(Less, u64)>>>> = std::sync::OnceLock::new();
    A.get_or_init(Default::default)
}

/// You're asked about `less` on Desk `desk` now.
pub(crate) fn ask_put(desk: &str, less: &Less) {
    let now = crate::clock::now_ms();
    let mut all = crate::locking::lock(asked(), "desk: asks less");
    let list = all.entry(desk.to_string()).or_default();
    list.retain(|(l, at)| l != less && now.saturating_sub(*at) < ASKED_MS);
    list.push((less.clone(), now));
}

/// Whether you were asked about `less` on Desk `desk` lately.
pub(crate) fn ask_open(desk: &str, less: &Less) -> bool {
    let now = crate::clock::now_ms();
    crate::locking::lock(asked(), "desk: asks less").get(desk).is_some_and(|l| l.iter().any(|(x, at)| x == less && now.saturating_sub(*at) < ASKED_MS))
}

/// Your answer used: the question is closed.
pub(crate) fn ask_done(desk: &str, less: &Less) {
    if let Some(l) = crate::locking::lock(asked(), "desk: asks less").get_mut(desk) {
        l.retain(|(x, _)| x != less);
    }
}
