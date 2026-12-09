//! Named ways to land (docs/flexible-landing.md): a Desk can hold several, each a name, a sentence saying when to use
//! it, its steps before landing and its steps after. The Desk's own setting (desk/lands.rs: its check and its after
//! landing) is its first way, the base way, named "Standard" unless you renamed it (`way_name`); the others are kept
//! next to it in config.json as `project.lands.<project>.ways`, with `way_default` the one items use unless one is
//! picked. Each item lands by exactly one (`DeskItem::way`; "" is the default at the moment it lands). Only the check,
//! the steps after landing and when you check (#1483: once it's finished, or before it lands) differ between ways: where an item works, how it lands, the push and the rest are the
//! Desk's. A way with no steps before lands "not checked", and one with none after is done once it's on main. A Desk
//! with no other way behaves as it always did.

use crate::desk::lands::{self, Lands, Place, STEPS_MAX, STEP_SEP};
use crate::desk::parse::Line;
use serde_json::{json, Value};

/// The most ways a Desk holds besides its own.
pub const WAYS_MAX: usize = 5;
/// The longest a way's name is, in letters.
pub const NAME_MAX: usize = 24;
/// The longest a way's "when to use it" is, in letters.
pub const WHEN_MAX: usize = 300;
/// What the Desk's own way is named until you rename it.
pub const BASE_NAME: &str = "Standard";

/// One way to land besides the Desk's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Way {
    pub name: String,
    /// When to use it, in a sentence ("docs and notes only"); may be empty.
    pub when: String,
    /// Its steps before landing; none: it lands "not checked".
    pub check_steps: Vec<String>,
    /// Its steps after landing; none: it's done once it's on main.
    pub after_steps: Vec<String>,
    /// When you check (#1483): true, before it lands (it waits on its own copy for your Looks right, then lands and
    /// its steps after run); false, once it's finished (it lands and its steps after run, then it's with you).
    pub check_first: bool,
}

impl Way {
    /// As saved and as the window reads it; `check_first` only when it's true (`ways_json` always says it).
    fn to_json(&self) -> Value {
        let mut v = json!({ "name": self.name, "when": self.when, "check_steps": self.check_steps, "after_steps": self.after_steps });
        if self.check_first {
            v["check_first"] = json!(true);
        }
        v
    }
}

/// Config's key for when you check on the Desk's own way (#1483): true, before it lands; left out when false.
pub const BASE_CHECK_FIRST: &str = "way_check_first";

/// When you check, as said in words (`before it lands`, `once it's finished`, `check before`, `after`): true, before
/// it lands. None: neither.
pub fn check_first_said(s: &str) -> Option<bool> {
    let s = s.trim().trim_matches(['.', '"']).trim().to_ascii_lowercase().replace('\u{2019}', "'");
    let s = s.strip_prefix("check").map_or(s.as_str(), str::trim);
    let s = s.strip_prefix("it ").map_or(s, str::trim);
    match s {
        "before it lands" | "before landing" | "before" | "first" => Some(true),
        "once it's finished" | "once finished" | "finished" | "after" | "after it lands" | "once it lands" | "last" => Some(false),
        _ => None,
    }
}

/// The Desk's own way's when you check, as saved in a project's setting `s`.
pub(crate) fn base_check_first(s: &Value) -> bool {
    s.get(BASE_CHECK_FIRST).and_then(Value::as_bool).unwrap_or(false)
}

/// Whether two names are one way's: case and the spaces around them don't count.
fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// `name` as a way's name (trimmed), or why it can't be one.
fn name_ok(name: &str) -> Result<String, String> {
    let name = name.trim();
    let n = name.chars().count();
    if n == 0 || n > NAME_MAX || name.chars().any(|c| c.is_control() || c == '|') {
        return Err(format!("a way's name is 1 to {NAME_MAX} letters"));
    }
    Ok(name.to_string())
}

/// Why way `w` can't be kept: a step pushes, the app's own steps before landing, or (its folder's `place` known) the
/// app's own steps where they can't be, as the Desk's own steps are refused (desk/lands.rs).
fn refused(w: &Way, place: Option<Place>) -> Result<(), String> {
    let named = |why: String| format!("{}: {why}", w.name);
    if w.when.chars().count() > WHEN_MAX {
        return Err(named(format!("when to use it is at most {WHEN_MAX} letters")));
    }
    if w.check_steps.len() > STEPS_MAX || w.after_steps.len() > STEPS_MAX {
        return Err(named(format!("at most {STEPS_MAX} steps")));
    }
    lands::refused_steps(&w.check_steps).map_err(&named)?;
    lands::refused_steps(&w.after_steps).map_err(&named)?;
    if w.check_steps.iter().any(|s| lands::app_step(s)) {
        return Err(named("the app's own build, install and restart go after landing".into()));
    }
    if let Some(place) = place {
        lands::refused_app_steps(&w.after_steps, place).map_err(&named)?;
    }
    Ok(())
}

/// The way in `v` ({ name, when, check_steps, after_steps }), or why it can't be kept.
fn way_in(v: &Value, place: Option<Place>) -> Result<Way, String> {
    let o = v.as_object().ok_or("a way is its name, when to use it and its steps")?;
    let name = name_ok(o.get("name").and_then(Value::as_str).unwrap_or(""))?;
    let steps = |key: &str| match o.get(key) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(s) => lands::steps_in(s).ok_or(format!("{name}: at most {STEPS_MAX} steps")),
    };
    let check_first = o.get("check_first").and_then(Value::as_bool).unwrap_or(false);
    let w = Way { when: o.get("when").and_then(Value::as_str).unwrap_or("").trim().to_string(), check_steps: steps("check_steps")?, after_steps: steps("after_steps")?, name: name.clone(), check_first };
    refused(&w, place)?;
    Ok(w)
}

/// Whether `v` is the Desk's own way as `Lands::to_json` lists it (`"base": true`): never kept among the others.
fn is_base(v: &Value) -> bool {
    v.get("base").and_then(Value::as_bool) == Some(true)
}

/// The ways in list `v` besides the Desk's own (named `base`), or why they can't be kept: one that can't, two of a
/// name, or too many.
fn list_in(v: &Value, base: &str, place: Option<Place>) -> Result<Vec<Way>, String> {
    let all = v.as_array().ok_or("ways is a list")?;
    let mut out: Vec<Way> = Vec::new();
    for w in all.iter().filter(|w| !is_base(w)) {
        let w = way_in(w, place)?;
        if same(&w.name, base) || out.iter().any(|o| same(&o.name, &w.name)) {
            return Err(format!("two ways are named {}", w.name));
        }
        out.push(w);
    }
    if out.len() > WAYS_MAX {
        return Err(format!("at most {WAYS_MAX} ways besides the Desk's own"));
    }
    Ok(out)
}

/// The ways saved in a project's setting `s`, its folder in `place`: the others, the Desk's own way's name, and the
/// name of the default. One that can't be kept is as if not there; a default that names none is the Desk's own.
pub(crate) fn read(s: &Value, place: Place) -> (Vec<Way>, String, String) {
    let base = s.get("way_name").and_then(Value::as_str).and_then(|n| name_ok(n).ok()).unwrap_or_else(|| BASE_NAME.into());
    let mut ways: Vec<Way> = Vec::new();
    for v in s.get("ways").and_then(Value::as_array).into_iter().flatten().filter(|v| !is_base(v)) {
        let Ok(mut w) = way_in(v, None) else { continue };
        if ways.len() >= WAYS_MAX || same(&w.name, &base) || ways.iter().any(|o| same(&o.name, &w.name)) {
            continue;
        }
        // The app's built-in steps where they can't be: as if not there.
        if lands::refused_app_steps(&w.after_steps, place).is_err() {
            w.after_steps.retain(|s| !lands::app_step(s));
        }
        ways.push(w);
    }
    let default = s.get("way_default").and_then(Value::as_str).and_then(|d| ways.iter().find(|w| same(&w.name, d))).map_or(base.clone(), |w| w.name.clone());
    (ways, base, default)
}

/// Whether `v` can be a project's saved `ways` (config's own check, desk/lands.rs `checked`; no folder is known there).
pub(crate) fn checked(v: &Value) -> Result<(), String> {
    // Against no name: the Desk's own is checked when the setting is read.
    list_in(v, "", None).map(|_| ())
}

/// Whether `v` can be a saved `way_name`.
pub(crate) fn checked_name(v: &Value) -> Result<(), String> {
    name_ok(v.as_str().ok_or("a way's name is words")?).map(|_| ())
}

/// What `lands::save` keeps of the ways, as config keys: from `value` where it gives them (`ways`, `way_name`,
/// `way_default`, `way_check_first`), else as they're saved now (`was`), so a save from a screen that doesn't show
/// them leaves them. In `value`'s list the Desk's own way (`"base": true`, as `Lands::to_json` lists it) only gives its
/// name and when you check. Err: a way that can't be kept, two of a name, or too many.
pub(crate) fn to_save(value: &Value, was: Option<&Value>, place: Place) -> Result<Vec<(&'static str, Value)>, String> {
    let (old, old_base, old_default) = read(was.unwrap_or(&Value::Null), place);
    let listed = value.get("ways").and_then(Value::as_array).and_then(|a| a.iter().find(|w| is_base(w)));
    let listed_base = listed.and_then(|w| w.get("name")).and_then(Value::as_str);
    // When you check on the Desk's own way: `way_check_first`, its entry in the list, or the part (`Lands::to_json`'s
    // `check_first`, true or "before"); none given, as saved.
    let part = value.get("check_first").and_then(|v| v.as_bool().or_else(|| v.as_str().and_then(check_first_said)));
    let check_first = value.get(BASE_CHECK_FIRST).or_else(|| listed.and_then(|w| w.get("check_first"))).and_then(Value::as_bool).or(part).unwrap_or_else(|| base_check_first(was.unwrap_or(&Value::Null)));
    let base = match value.get("way_name").and_then(Value::as_str).or(listed_base) {
        Some(n) => name_ok(n)?,
        None => old_base,
    };
    let ways = match value.get("ways") {
        Some(v) => list_in(v, &base, Some(place))?,
        None => old,
    };
    if let Some(w) = ways.iter().find(|w| same(&w.name, &base)) {
        return Err(format!("two ways are named {}", w.name));
    }
    let extra = |name: &str| ways.iter().find(|w| same(&w.name, name)).map(|w| w.name.clone());
    let default = match value.get("way_default").and_then(Value::as_str) {
        Some(d) if d.trim().is_empty() || same(d, &base) => None,
        // A name that's none of them (the Desk's own way under the name it had, a way just removed): the Desk's own,
        // as the setting reads it.
        Some(d) => extra(d),
        // Kept while the way it names is.
        None => extra(&old_default),
    };
    let mut out = Vec::new();
    if !ways.is_empty() {
        out.push(("ways", Value::Array(ways.iter().map(Way::to_json).collect())));
    }
    if base != BASE_NAME {
        out.push(("way_name", json!(base)));
    }
    if let Some(d) = default {
        out.push(("way_default", json!(d)));
    }
    if check_first {
        out.push((BASE_CHECK_FIRST, json!(true)));
    }
    Ok(out)
}

impl Lands {
    /// The way besides the Desk's own that `way` names: "" or a name that's none of them (never one, or removed
    /// since) is the default. None: the Desk's own.
    fn extra_way(&self, way: &str) -> Option<&Way> {
        let named = |n: &str| self.ways.iter().find(|w| same(&w.name, n));
        if same(way, &self.way_name) {
            return None;
        }
        named(way).or_else(|| named(&self.way_default))
    }

    /// The name of the way an item set to `way` lands by ("": the default; so is a name that's none of them).
    pub fn way_named(&self, way: &str) -> &str {
        self.extra_way(way).map_or(self.way_name.as_str(), |w| w.name.as_str())
    }

    /// Whether the Desk has more than its own way.
    pub fn many_ways(&self) -> bool {
        !self.ways.is_empty()
    }

    /// The setting as an item on `way` lands by it: that way's check and steps after landing, the rest the Desk's.
    /// A way of its own with no steps before isn't checked, and with none after is done once it's on main.
    pub fn for_way(&self, way: &str) -> Lands {
        let mut l = self.clone();
        if let Some(w) = self.extra_way(way) {
            (l.check, l.check_steps) = if w.check_steps.is_empty() { ("none", vec![]) } else { ("command", w.check_steps.clone()) };
            (l.after, l.after_steps) = if w.after_steps.is_empty() { ("nothing", vec![]) } else { ("command", w.after_steps.clone()) };
            l.check_first = w.check_first;
            // GitHub's merge queue (#1541): as the Desk's own way, nothing after it here, nor a check where the Desk
            // has none (lands.rs settle_ways).
            if self.how == "merge_queue" {
                l.after = "nothing";
                if self.check == "none" {
                    l.check = "none";
                }
            }
        }
        l
    }

    /// Every way for the window, the Desk's own first (`"base": true`, with the Desk's own steps).
    pub(crate) fn ways_json(&self) -> Value {
        let mut all = vec![json!({ "name": self.way_name, "when": "", "check_steps": self.check_steps, "after_steps": self.after_steps, "check_first": self.check_first, "base": true })];
        all.extend(self.ways.iter().map(|w| {
            let mut v = w.to_json();
            (v["check_first"], v["base"]) = (json!(w.check_first), json!(false));
            v
        }));
        Value::Array(all)
    }
}

/// The way of project `project` (config `c`) that `way` names, as it's spelled there. Err, in a sentence: it's none
/// of them. Reads no folder: the names don't depend on it.
pub fn named(c: &Value, project: &str, way: &str) -> Result<String, String> {
    let l = lands::of_in(c, project, Place::Repo);
    if same(way, &l.way_name) {
        return Ok(l.way_name);
    }
    match l.ways.iter().find(|w| same(&w.name, way)) {
        Some(w) => Ok(w.name.clone()),
        None => {
            let all: Vec<&str> = std::iter::once(l.way_name.as_str()).chain(l.ways.iter().map(|w| w.name.as_str())).collect();
            Err(format!("\"{}\" isn't one of this Desk's ways to land ({})", way.trim(), all.join(", ")))
        }
    }
}

/// The name of the way an item of `project` set to `way` lands by, when the Desk has more than its own (None: it has
/// only that one, and nothing is said of it).
pub fn landed_by(c: &Value, project: &str, way: &str) -> Option<String> {
    let l = lands::of_in(c, project, Place::Repo);
    l.many_ways().then(|| l.way_named(way).to_string())
}

/// Steps in a few words: their names in order, or "nothing".
fn steps_words(steps: &[String]) -> String {
    if steps.is_empty() {
        return "nothing".into();
    }
    steps.iter().map(|s| lands::step_name(s)).collect::<Vec<_>>().join(", then ")
}

/// The ways as the Desk's lead reads them in its <desk> block, under how work lands; "" when the Desk has only its own.
/// The Desk's own way is said there too when you check it before it lands, though it's the only one (#1483).
pub fn lead_line(l: &Lands) -> String {
    if !l.many_ways() && !l.check_first {
        return String::new();
    }
    let mark = |name: &str| if same(name, &l.way_default) { " (default)" } else { "" };
    let steps = |steps: &[String]| if steps.is_empty() { "nothing".to_string() } else { steps.join(STEP_SEP) };
    let first = |on: bool| if on { " · you check: before it lands" } else { "" };
    let mut all = vec![format!("{}{}: the check and after landing above{}", l.way_name, mark(&l.way_name), first(l.check_first))];
    for w in &l.ways {
        let when = if w.when.is_empty() { String::new() } else { format!(" when: {} ·", w.when) };
        all.push(format!("{}{}:{when} before: {} · after: {}{}", w.name, mark(&w.name), steps(&w.check_steps), steps(&w.after_steps), first(w.check_first)));
    }
    format!(
        "Ways to land (each item lands by one, the default unless WAY: #<id> -> <name> picks another; LANDS: way <name> -> add | when: … | before: … | after: … | you check: before it lands (left out: once it's finished), or -> remove, or -> default to propose a change; LANDS: way <name> -> check before it lands, or -> check once finished, for any way, the Desk's own too):\n{}\n",
        all.iter().map(|w| format!("- {w}")).collect::<Vec<_>>().join("\n")
    )
}

/// The lead's proposed change to a Desk's ways (`LANDS: way <name> -> add | remove | default | check before it lands
/// | check once finished`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub name: String,
    /// "add" (a new way, or the one of that name replaced), "remove", "default", or when you check it ("check before
    /// it lands", "check once finished": only that changes, on any way, the Desk's own too).
    pub what: String,
    pub when: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// An added way's when you check (`| you check: before it lands`): true, before it lands.
    pub check_first: bool,
}

/// Change `ch` to `project`'s ways, its folder in `place`: what would be saved (what you saved, with the change) and
/// the change in plain words (`add a way to land "Quick" (before: nothing · after: nothing)`). Nothing is saved here:
/// only your yes saves it (desk/hub/lead/lands.rs).
pub fn propose(c: &Value, project: &str, place: Place, ch: &Change) -> Result<(Value, String), String> {
    let mut set = lands::stored(c, project).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let now = lands::of_in(c, project, place);
    if ch.what.trim().to_ascii_lowercase().starts_with("check") {
        return check_change(set, &now, &ch.name, &ch.what);
    }
    let (mut ways, mut default) = (now.ways.clone(), now.way_default.clone());
    let at = ways.iter().position(|w| same(&w.name, &ch.name));
    let own = same(&ch.name, &now.way_name);
    let words = match ch.what.trim().to_ascii_lowercase().as_str() {
        "add" => {
            if own {
                return Err(format!("{} is the Desk's own way: change it with LANDS: check or LANDS: after", now.way_name));
            }
            let w = Way { name: name_ok(&ch.name)?, when: ch.when.trim().to_string(), check_steps: ch.before.clone(), after_steps: ch.after.clone(), check_first: ch.check_first };
            refused(&w, Some(place))?;
            let first = if w.check_first { " · you check: before it lands" } else { "" };
            let words = format!("{} \"{}\" (before: {} · after: {}{first})", if at.is_some() { "change the way to land" } else { "add a way to land" }, w.name, steps_words(&w.check_steps), steps_words(&w.after_steps));
            match at {
                Some(k) => ways[k] = w,
                None if ways.len() >= WAYS_MAX => return Err(format!("at most {WAYS_MAX} ways besides the Desk's own")),
                None => ways.push(w),
            }
            words
        }
        "remove" => {
            if own {
                return Err(format!("{} is the Desk's own way and stays", now.way_name));
            }
            let k = at.ok_or(format!("\"{}\" isn't one of this Desk's ways to land", ch.name.trim()))?;
            let gone = ways.remove(k);
            if same(&gone.name, &default) {
                default = now.way_name.clone();
            }
            format!("remove the way to land \"{}\"", gone.name)
        }
        "default" => {
            default = match at {
                Some(k) => ways[k].name.clone(),
                None if own => now.way_name.clone(),
                None => return Err(format!("\"{}\" isn't one of this Desk's ways to land", ch.name.trim())),
            };
            format!("make \"{default}\" the way items land unless another is picked")
        }
        other => return Err(format!("{other} isn't something to do with a way: add, remove or default, or check before it lands or check once finished")),
    };
    set["ways"] = Value::Array(ways.iter().map(Way::to_json).collect());
    set["way_default"] = json!(if same(&default, &now.way_name) { "" } else { default.as_str() });
    Ok((set, words))
}

/// `LANDS: way <name> -> check before it lands` (or `-> check once finished`), `what`: only when you check way `name`
/// changes, on the Desk's own (`way_check_first`, said even when false, so the save doesn't keep what was) or another.
/// `set` is what you saved; `now` the setting as it holds.
fn check_change(mut set: Value, now: &Lands, name: &str, what: &str) -> Result<(Value, String), String> {
    let on = check_first_said(what).ok_or(format!("\"{}\" isn't when you check: check before it lands, or check once finished", what.trim()))?;
    let words = |n: &str| if on { format!("make \"{n}\" wait for your Looks right before it lands") } else { format!("make \"{n}\" land once it's finished, then wait for your check") };
    if same(name, &now.way_name) {
        set[BASE_CHECK_FIRST] = json!(on);
        return Ok((set, words(&now.way_name)));
    }
    let mut ways = now.ways.clone();
    let w = ways.iter_mut().find(|w| same(&w.name, name)).ok_or(format!("\"{}\" isn't one of this Desk's ways to land", name.trim()))?;
    w.check_first = on;
    let words = words(&w.name);
    set["ways"] = Value::Array(ways.iter().map(Way::to_json).collect());
    Ok((set, words))
}

/// `WAY: #<id> -> <name>` (desk/parse.rs): the lead picking item `id`'s way. "#new": the reply's last ITEM. A name in
/// quotes is fine; `default` (or nothing after the arrow) puts it back on the Desk's default.
pub fn parse_pick(body: &str) -> Option<Line> {
    let head = body.split_once('|').map_or(body, |(h, _)| h);
    let (id, way) = ["->", "→", "=>"].iter().find_map(|sep| head.split_once(sep))?;
    let id = id.trim();
    if !id.starts_with('#') || id.contains(' ') {
        return None;
    }
    Some(Line::Way { id: crate::desk::parse::id_of(id)?, way: unquoted(way).to_string() })
}

fn unquoted(s: &str) -> &str {
    s.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`' | '“' | '”')).trim()
}

/// `LANDS: way <Name> -> add | when: <sentence> | before: <a> ;; <b> | after: <c> ;; <d> | why: …`, and
/// `LANDS: way <Name> -> remove`, `-> default`, `-> check before it lands` or `-> check once finished` (desk/parse.rs).
/// Read by its ` | when:`, ` | before:`, ` | after:`, ` | you check:` and ` | why:` markers, so a step may hold `|` or
/// `;`; steps are split only on ` ;; `. Before or after left out, or said as "nothing", is no steps; you check left out
/// (or not "before it lands") is once it's finished. None: not a way's line (its other form is read by desk/parse.rs
/// `lands`).
pub fn parse_lands(body: &str) -> Option<Line> {
    let lower = body.to_ascii_lowercase();
    let rest = lower.strip_prefix("way ")?;
    let skipped = body.len() - rest.len();
    let mut marks: Vec<(usize, &str)> = ["when", "before", "after", "you check", "why"].into_iter().filter_map(|l| lower.find(&format!("| {l}:")).or_else(|| lower.find(&format!("|{l}:"))).map(|at| (at, l))).collect();
    marks.sort();
    let head_end = marks.first().map_or(body.len(), |m| m.0);
    if head_end < skipped {
        return None;
    }
    let part = |label: &str| {
        let k = marks.iter().position(|m| m.1 == label)?;
        let end = marks.get(k + 1).map_or(body.len(), |m| m.0);
        let seg = body[marks[k].0..end].trim_start_matches('|').trim();
        Some(crate::desk::parse::labelled(seg, label).unwrap_or(seg).trim().to_string())
    };
    let steps = |label: &str| -> Vec<String> {
        let all: Vec<String> = part(label).map(|s| s.split(STEP_SEP.trim()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default();
        if all.len() == 1 && matches!(all[0].to_ascii_lowercase().as_str(), "nothing" | "none") { vec![] } else { all }
    };
    // A why without its label (`| the user asked`) still counts, as in the other form.
    let (head, bare_why) = match body[skipped..head_end].split_once('|') {
        Some((h, w)) => (h, w.trim().to_string()),
        None => (&body[skipped..head_end], String::new()),
    };
    let (name, what) = ["->", "→", "=>"].iter().find_map(|sep| head.split_once(sep))?;
    let (name, what) = (unquoted(name).to_string(), what.trim().to_ascii_lowercase());
    if name.is_empty() || what.is_empty() {
        return None;
    }
    let check_first = part("you check").and_then(|s| check_first_said(&s)).unwrap_or(false);
    Some(Line::LandsWay { change: Change { name, what, when: part("when").unwrap_or_default(), before: steps("before"), after: steps("after"), check_first }, why: part("why").unwrap_or(bare_why) })
}

#[cfg(test)]
#[path = "ways_tests.rs"]
mod tests;
