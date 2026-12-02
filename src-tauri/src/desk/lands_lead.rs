//! The lead's side of how work lands (desk/lands.rs): the setting as its <desk> block reads it, and its proposed
//! change (`LANDS: <part> -> <choice>`) made into what would be saved, in plain words.

use super::*;

/// The setting as the Desk's lead reads it in its <desk> block, with how to change it.
pub fn lead_line(l: &Lands) -> String {
    let label = |part: &str, key: &str| PARTS.iter().find(|p| p.key == part).and_then(|p| p.choices.iter().find(|c| c.key == key)).map_or(key.to_string(), |c| c.label.to_lowercase());
    let steps = |key: &str, steps: &[String]| if key == "command" { format!(" ({})", steps.join(STEP_SEP)) } else { String::new() };
    let ways = crate::desk::ways::lead_line(l);
    format!(
        "How work lands now (LANDS: to propose a change): where: {} · how: {} · check: {}{} · after: {}{} · after when: {} · push: {} · tests: {} · waiting items start: {} · crew split: {} · crew at once: {} · crew work back: {} · crew review: {} · crew rounds: {} · at once: {}\n{ways}",
        label("where", l.at), label("how", l.how), label("check", l.check), steps(l.check, &l.check_steps), label("after", l.after), steps(l.after, &l.after_steps), label("after_when", l.after_when), label("push", l.push), label("tests", l.tests), label("waits", l.waits),
        label("crew_split", l.crew.split), l.crew.at_once, label("crew_back", l.crew.back), label("crew_review", l.crew.review), l.crew.rounds, l.at_once
    )
}

/// The words a part goes by when the lead proposes a change to it, and in its question to you.
fn part_words(part: &str) -> &'static str {
    match part {
        "where" => "where an item works",
        "how" => "how it lands",
        "check" => "check",
        "after" => "after landing",
        "after_when" => "when after landing's steps run",
        "push" => "send finished work to GitHub",
        "tests" => "tests",
        "waits" => "items waiting on another start",
        "crew_split" => "split work into a crew",
        "crew_back" => "when a teammate's work comes back",
        "crew_review" => "review a teammate's work",
        _ => "items at once",
    }
}

/// The lead's proposed change to `project`'s setting (`LANDS: <part> -> <choice>`, desk/parse.rs), its folder in
/// `place`: what would be saved (what you saved, with the change) and the change in plain words ("check → none").
/// Nothing is saved here: only your yes saves it (desk/hub/lead/lands.rs). A push after each landing is never the lead's to
/// pick: a push to main keeps asking unless you pick that yourself on the settings screen.
pub fn propose(c: &Value, project: &str, place: Place, part: &str, to: &str, steps: &[String]) -> Result<(Value, String), String> {
    let part = part.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    let to = to.trim().to_ascii_lowercase();
    let mut set = stored(c, project).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let words = if part == "at once" || part == "items at once" {
        let n: u64 = to.parse().map_err(|_| format!("items at once is a number, {} to {}", AT_ONCE.0, AT_ONCE.1))?;
        set["at_once"] = json!(n);
        format!("items at once → {n}")
    } else if let Some((key, label, (lo, hi))) = CREW_NUMBERS.iter().find(|(k, _, _)| k.replace('_', " ") == part) {
        let n = to.parse::<u64>().ok().map(Value::from).and_then(|v| crew_number(key, &v)).ok_or(format!("{} is a number, {lo} to {hi}", label.to_lowercase()))?;
        set[*key] = json!(n);
        format!("{} → {n}", label.to_lowercase())
    } else {
        let p = PARTS.iter().find(|p| p.key.replace('_', " ") == part)
            .ok_or(format!("{part} isn't a part: where, how, check, after, after when, push, tests, waits, at once, crew split, crew back, crew review, crew at once or crew rounds"))?;
        let ch = p.choices.iter().find(|c| c.key == to || c.label.eq_ignore_ascii_case(&to)).ok_or(format!("{to} isn't a choice for {part}"))?;
        if p.key == "push" && ch.key == "after" {
            return Err("a push after each landing is only picked by the user on the settings screen; a push to main keeps asking".into());
        }
        allowed(p.key, ch.key, place).map_err(|why| format!("{part}: {to} can't be picked ({why})"))?;
        set[p.key] = json!(ch.key);
        let mut w = format!("{} → {}", part_words(p.key), ch.label.to_lowercase());
        if ch.key == "command" {
            if steps.is_empty() {
                return Err(format!("{part}: give its steps (steps: <one>{STEP_SEP}<two>)"));
            }
            if steps.len() > STEPS_MAX {
                return Err(format!("{part}: at most {STEPS_MAX} steps"));
            }
            refused_steps(steps)?;
            if p.key == "after" {
                refused_app_steps(steps, place)?;
            } else if steps.iter().any(|s| app_step(s)) {
                return Err("the app's own build, install and restart go after landing".into());
            }
            set[format!("{}_steps", p.key)] = json!(steps);
            // Each step whole, as the window draws it in its own code block (#1217, ui/window.js askQHtml).
            w = format!("{} → your own steps: {}", part_words(p.key), steps.iter().map(|s| s.trim()).collect::<Vec<_>>().join(STEP_SEP));
        }
        // You commit, a pull request and merge decide where an item works, as on the screen.
        match (p.key, ch.key) {
            ("how", "owner") => set["where"] = json!("shared"),
            ("how", "pr") => set["where"] = json!("copy"),
            ("how", "merge") if set.get("where").and_then(Value::as_str).is_none_or(|w| w == "shared") => set["where"] = json!("copy"),
            ("where", at) if at != "shared" && set.get("how").and_then(Value::as_str) == Some("owner") => set["how"] = json!("squash"),
            ("where", "shared") if matches!(set.get("how").and_then(Value::as_str), Some("pr" | "merge")) => set["how"] = json!("squash"),
            _ => {}
        }
        w
    };
    Ok((set, words))
}
