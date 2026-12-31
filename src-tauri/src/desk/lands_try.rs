//! When you check against where an item works (#2109). "Before it lands" (#1483, desk/hub/landing/try_first.rs) waits
//! on the item's own copy, which holds nothing else up (a waiting copy is one more slot). Elsewhere it can't wait
//! safely: on a branch the item would keep the project's folder, and every other item with it; in the shared folder its
//! changes would sit among everyone else's. So that pair is refused when it's saved, by Settings or the lead
//! (`refused`), Settings draws Before it lands with why for those places (`off_where`), and a Desk saved with it before
//! reads as "Once it's finished" (`settle`), said in one line (`kept`).

use super::{defaults, Lands, Place};
use crate::desk::ways::BASE_CHECK_FIRST;
use serde_json::{json, Map, Value};

/// Before it lands, on Settings' button where it can't be picked.
pub const OFF_WHY: &str = "needs each item in its own copy";

/// Why an item working in `at` ("shared", "copy" or "branch") can't wait for your Looks right before it lands; None
/// in its own copy.
pub fn wait_refused(at: &str) -> Option<&'static str> {
    match at {
        "branch" => Some("on a branch the waiting item would keep the project's folder and hold up every other item"),
        "shared" => Some("in the shared folder its changes would wait among everyone else's"),
        _ => None,
    }
}

/// Where items of saved setting `s` work, for a folder in `place`: "I commit it" works only in the shared folder, a
/// folder that isn't a git repository has only that, and none saved is the default.
fn at_of(s: &Map<String, Value>, place: Place) -> &'static str {
    let get = |k: &str| s.get(k).and_then(Value::as_str);
    if get("how") == Some("owner") || place == Place::NoRepo {
        return "shared";
    }
    match get("where") {
        Some("shared") => "shared",
        Some("branch") => "branch",
        Some("copy") => "copy",
        _ => defaults(place).at,
    }
}

/// The ways of saved setting `s` that check before they land: "" for the Desk's own, else their names.
fn waiting_ways(s: &Map<String, Value>) -> Vec<String> {
    let mut on = vec![];
    if s.get(BASE_CHECK_FIRST).and_then(Value::as_bool) == Some(true) {
        on.push(String::new());
    }
    for w in s.get("ways").and_then(Value::as_array).into_iter().flatten() {
        if w.get("check_first").and_then(Value::as_bool) == Some(true) {
            on.push(w.get("name").and_then(Value::as_str).unwrap_or_default().to_string());
        }
    }
    on
}

/// `save`'s setting `out` with Before it lands where it can't wait: refused, saying why. A Desk saved so already
/// (`was`, the same place) isn't stuck: what it had keeps saving, read as once it's finished (`settle`).
pub(super) fn refused(out: &Map<String, Value>, was: Option<&Value>, place: Place) -> Result<(), String> {
    let at = at_of(out, place);
    let Some(why) = wait_refused(at).filter(|_| !waiting_ways(out).is_empty()) else { return Ok(()) };
    let had = was.and_then(Value::as_object).is_some_and(|w| at_of(w, place) == at && !waiting_ways(w).is_empty());
    if had && waiting_ways(out).iter().all(|n| waiting_ways(was.and_then(Value::as_object).unwrap()).contains(n)) {
        return Ok(());
    }
    Err(format!("When you check: Before it lands {OFF_WHY}: {why}. Pick Own copy under Where an item works, or check once it's finished"))
}

/// `of_in`'s setting `l` with Before it lands where it can't wait: once it's finished, on every way.
pub(super) fn settle(l: &mut Lands) {
    if wait_refused(l.at).is_some() {
        l.check_first = false;
        for w in &mut l.ways {
            w.check_first = false;
        }
    }
}

/// Saved setting `s` checking before it lands where its items can't wait (`l` as it runs): its one line for Settings
/// and the lead, naming the ways when they aren't the Desk's own.
pub(super) fn kept(s: &Value, l: &Lands) -> Option<String> {
    let why = wait_refused(l.at)?;
    let on = waiting_ways(s.as_object()?);
    if on.is_empty() {
        return None;
    }
    let named: Vec<&str> = on.iter().map(|n| if n.is_empty() { l.way_name.as_str() } else { n.as_str() }).collect();
    let ways = if l.many_ways() { format!(" (on {})", named.join(", ")) } else { String::new() };
    Some(format!("You saved when you check: before it lands{ways}. Once it's finished runs instead: {why}."))
}

/// Settings' Before it lands: where it can't be picked, each place with why (`off_where`), and its few words there.
pub(super) fn choice_json(v: &mut Value) {
    if v["key"] == "before" {
        let off: Map<String, Value> = ["shared", "branch"].iter().filter_map(|at| Some((at.to_string(), json!(wait_refused(at)?)))).collect();
        (v["off_where"], v["off_why"]) = (Value::Object(off), json!(OFF_WHY));
    }
}
