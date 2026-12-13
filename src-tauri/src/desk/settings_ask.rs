//! The lead proposing a change to the Desk's other settings (#1227), as it does for how work lands (desk/lands.rs
//! propose): the model new sessions start on, the machines they start on and how many items at once on each, the
//! branch finished work goes on, and Away. Written as `LANDS: <part> -> <choice>` too, so the lead has one form and the
//! lead chat hides it already (#1203). Nothing is saved here: desk/hub/lead/lands.rs saves the change at once, as the
//! settings screen would, with Undo (#1258); none of these sends work off this Mac, so none waits for your yes.

use crate::desk::lands::Place;
use serde_json::{json, Value};

/// The parts this reads, as the lead is told when it names one that isn't any part.
pub(crate) const PARTS: &str = "model, machines, add machine, at once on <machine>, branch, away";

/// A part's words with `_`, `-` and repeated spaces made single spaces, lower case.
fn plain(part: &str) -> String {
    part.trim().to_ascii_lowercase().replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `part` as written, past its first `n` words (as plain splits them, at spaces, `_` and `-`): a machine's name, its
/// dashes and dots as they are.
fn past_words(part: &str, n: usize) -> &str {
    let sep = |ch: char| ch.is_whitespace() || ch == '_' || ch == '-';
    let mut s = part.trim_start_matches(sep);
    for _ in 0..n {
        s = s[s.find(sep).unwrap_or(s.len())..].trim_start_matches(sep);
    }
    s.trim()
}

/// Whether `w` means this Mac, as the lead says it ("this Mac", "here", "mac").
fn this_mac(w: &str) -> bool {
    matches!(plain(w).trim_start_matches("only ").trim_end_matches(" only"), "" | "this mac" | "mac" | "here" | "this machine" | "local")
}

/// A machine the lead names, matched by Cue's name for it or its label, any case: its name, or why not.
fn machine_named(word: &str, machines: &[(String, String)]) -> Result<String, String> {
    let w = word.trim().trim_matches(['"', '`', '*', '.']).trim();
    machines.iter().find(|(n, l)| n.eq_ignore_ascii_case(w) || (!l.is_empty() && l.eq_ignore_ascii_case(w))).map(|(n, _)| n.clone()).ok_or_else(|| {
        let names: Vec<&str> = machines.iter().map(|(n, l)| if l.is_empty() { n.as_str() } else { l.as_str() }).collect();
        if names.is_empty() { format!("Cue has no machine called {w}: it has only this Mac") } else { format!("Cue has no machine called {w}. Its machines: this Mac, {}", names.join(", ")) }
    })
}

/// A machine's name as you see it ("" is this Mac).
fn shown(name: &str, machines: &[(String, String)]) -> String {
    if name.is_empty() {
        return "this Mac".into();
    }
    machines.iter().find(|(n, _)| n == name).map(|(n, l)| if l.is_empty() { n.clone() } else { l.clone() }).unwrap_or_else(|| name.to_string())
}

/// The lead's proposed change to Desk `desk`'s settings in config `c` (its folder in `place`), when `part` is one of
/// this file's (None: another part, for desk/lands.rs propose): what's saved on your yes (`set`, its `kind` saying
/// where; a branch is saved with how work lands, so it has none) and the change in plain words. `machines`: Cue's
/// machines (name, label); `models`: Claude Code's list (desk/model_pick.rs listed), read only for a model.
pub(crate) fn propose(
    c: &Value,
    desk: &str,
    place: Place,
    part: &str,
    to: &str,
    machines: &[(String, String)],
    models: impl FnOnce() -> Option<Vec<(String, String)>>,
) -> Option<Result<(Value, String), String>> {
    let (raw, part) = (part, plain(part));
    let to = to.trim();
    let r = match part.as_str() {
        "model" | "models" | "model for new sessions" | "new sessions model" => model(to, models()),
        "machines" | "machine" | "where new sessions start" | "new sessions start on" => machines_to(c, desk, to, machines),
        "branch" | "onto" | "finished work goes on" | "lands on branch" => branch(c, desk, place, to),
        "away" => away(to),
        p => {
            // The machine as the lead wrote it, past the part's words: plain words would make build-box "build box" (#1419).
            let words = if p.starts_with("at once on ") { 3 } else if p.starts_with("items at once on ") { 4 } else { return None };
            at_once_on(c, desk, place, past_words(raw, words), to, machines)
        }
    };
    Some(r)
}

/// `LANDS: model -> opus`: the model new sessions start on ("default" for Claude Code's own pick).
fn model(to: &str, list: Option<Vec<(String, String)>>) -> Result<(Value, String), String> {
    let m = crate::desk::model_pick::named(to, list.as_deref())?;
    let m = if m == crate::desk::model_pick::DEFAULT { String::new() } else { m };
    let label = list.as_deref().and_then(|l| l.iter().find(|(v, _)| *v == m).map(|(_, l)| l.clone())).filter(|l| !l.is_empty()).unwrap_or_else(|| m.clone());
    let words = if m.is_empty() { "model for new sessions → Claude Code's own pick".to_string() } else { format!("model for new sessions → {label}") };
    Ok((json!({ "kind": "model", "model": m }), words))
}

/// `LANDS: machines -> this Mac, box`: where new sessions start, in that order. A machine the Desk hasn't a folder on
/// yet is refused: it's added first with its folder (`LANDS: add machine`, desk/machine_add.rs).
fn machines_to(c: &Value, desk: &str, to: &str, machines: &[(String, String)]) -> Result<(Value, String), String> {
    let pref = crate::desk::machine_pref::of_in(c, desk);
    let mut list: Vec<String> = vec![];
    for w in to.split([',', '+', '&']).flat_map(|w| w.split(" and ")).map(str::trim).filter(|w| !w.is_empty()) {
        let name = if this_mac(w) { String::new() } else { machine_named(w, machines)? };
        if !name.is_empty() && pref.folder(&name).is_none() {
            return Err(format!("this Desk has no folder on {} yet: add it first: LANDS: add machine -> {} in <folder there>", shown(&name, machines), shown(&name, machines)));
        }
        if !list.contains(&name) {
            list.push(name);
        }
    }
    if list.is_empty() {
        return Err("name at least one place: this Mac or a machine".into());
    }
    let names: Vec<String> = list.iter().map(|m| shown(m, machines)).collect();
    let words = match names.as_slice() {
        [one] => format!("new sessions start on → {one} only"),
        _ => format!("new sessions start on → {} (each new one where fewest are at work)", names.join(", ")),
    };
    Ok((json!({ "kind": "machines", "machines": list }), words))
}

/// `LANDS: at once on box -> 4`: the most of the Desk's items at work on that machine together. This Mac's is Items
/// at once, how work lands' own.
fn at_once_on(c: &Value, desk: &str, place: Place, on: &str, to: &str, machines: &[(String, String)]) -> Result<(Value, String), String> {
    if this_mac(on) {
        return crate::desk::lands::propose(c, desk, place, "at once", to, &[]);
    }
    let m = machine_named(on, machines)?;
    let (lo, hi) = crate::desk::machine_pref::AT_ONCE;
    let to = if matches!(to.trim().to_ascii_lowercase().as_str(), "none" | "off") { "0" } else { to };
    let n = to.parse::<u32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("items at once on {} is a number, {lo} to {hi}", shown(&m, machines)))?;
    // 0 (#1667): it takes no new work; what's at work there finishes.
    let words = if n == 0 { format!("items at once on {} → 0 (no new items start there)", shown(&m, machines)) } else { format!("items at once on {} → {n}", shown(&m, machines)) };
    Ok((json!({ "kind": "machine_at_once", "machine": m, "n": n }), words))
}

/// `LANDS: branch -> web` (or `-> main`): the branch finished work goes on instead of main. Saved with how work lands
/// (desk/lands.rs save checks it again), so its `set` is that setting with the branch.
fn branch(c: &Value, desk: &str, place: Place, to: &str) -> Result<(Value, String), String> {
    let name = to.trim().trim_matches(['"', '`']).trim();
    let name = if name.eq_ignore_ascii_case("main") || name.eq_ignore_ascii_case("master") { "" } else { name };
    let name = crate::desk::lands::onto_ok(name)?;
    if !name.is_empty() {
        let l = crate::desk::lands::of_in(c, desk, place);
        if l.at != "copy" {
            return Err("another branch needs each item in its own copy: propose LANDS: where -> copy first".into());
        }
        // A pull request (or one in GitHub's merge queue) goes onto that branch (#1540), as save allows.
        if l.how == "owner" {
            return Err("another branch needs Cue to commit the work: you commit doesn't".into());
        }
    }
    let mut set = crate::desk::lands::stored(c, desk).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    set["onto"] = json!(name);
    let words = if name.is_empty() { "finished work goes on → main".to_string() } else { format!("finished work goes on → the {name} branch") };
    Ok((set, words))
}

/// `LANDS: away -> on`, `-> on $20` (a spending limit), `-> off`.
fn away(to: &str) -> Result<(Value, String), String> {
    let t = to.trim().to_ascii_lowercase();
    let on = if t.starts_with("on") { true } else if t.starts_with("off") { false } else { return Err("away is on or off (on $20 for a spending limit)".into()) };
    let budget = t.split(|ch: char| !(ch.is_ascii_digit() || ch == '.')).find_map(|n| n.parse::<f64>().ok()).filter(|b| *b > 0.0);
    let words = match (on, budget) {
        (false, _) => "Away → off".to_string(),
        (true, Some(b)) => format!("Away → on, until ${} is spent", if b.fract() == 0.0 { format!("{b:.0}") } else { format!("{b:.2}") }),
        (true, None) => "Away → on, no spending limit".to_string(),
    };
    Ok((json!({ "kind": "away", "on": on, "budget": if on { json!(budget) } else { Value::Null } }), words))
}

#[cfg(test)]
#[path = "settings_ask_tests.rs"]
mod tests;
