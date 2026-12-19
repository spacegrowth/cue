//! The lead's side of how work lands (desk/lands.rs): the setting as its <desk> block reads it, and its proposed
//! change (`LANDS: <part> -> <choice>`) made into what would be saved, in plain words.

use super::*;

/// The setting as the Desk's lead reads it in its <desk> block, with how to change it.
pub fn lead_line(l: &Lands) -> String {
    let label = choice_said;
    let steps = |key: &str, steps: &[String]| if key == "command" { format!(" ({})", steps.join(STEP_SEP)) } else { String::new() };
    let ways = crate::desk::ways::lead_line(l);
    // A pull request or GitHub's merge queue (#1540, #1541) says what it means, as its help on the settings screen does.
    let how = match PARTS.iter().find(|p| p.key == "how").and_then(|p| p.choices.iter().find(|c| c.key == l.how)) {
        Some(c) if by_pr(l.how) => format!("{} ({})", label("how", l.how), c.help),
        _ => label("how", l.how),
    };
    // Install (#1731) only when it isn't Right away, the default its landing rules describe: the block stays short.
    let install = if l.install == "now" { String::new() } else { format!(" · install: {}", label("install", l.install)) };
    format!(
        "How work lands now (LANDS: to propose a change): where: {} · how: {how} · check: {}{} · after: {}{} · after when: {} · push: {} · tests: {}{install} · waiting items start: {} · crew split: {} · crew at once: {} · crew work back: {} · crew review: {} · crew rounds: {} · at once: {}\n{ways}",
        label("where", l.at), label("check", l.check), steps(l.check, &l.check_steps), label("after", l.after), steps(l.after, &l.after_steps), label("after_when", l.after_when), label("push", l.push), label("tests", l.tests), label("waits", l.waits),
        label("crew_split", l.crew.split), l.crew.at_once, label("crew_back", l.crew.back), label("crew_review", l.crew.review), l.crew.rounds, l.at_once
    )
}

/// The words a part goes by when the lead proposes a change to it, and in its question to you: its name in the one
/// table of words (`PARTS`), as Settings names it.
fn part_words(part: &str) -> String {
    PARTS.iter().find(|p| p.key == part).map_or("items at once".into(), |p| said(p.label))
}

/// The lead's proposed change to `project`'s setting (`LANDS: <part> -> <choice>`, desk/parse.rs), its folder in
/// `place`: what would be saved (what you saved, with the change) and the change in plain words ("check before it lands → no, land it").
/// Nothing is saved here: only your yes saves it (desk/hub/lead/lands.rs). A push after each landing is never the lead's to
/// pick, nor one once its steps pass (#1457): a push to main keeps asking unless you pick that yourself on the settings screen.
pub fn propose(c: &Value, project: &str, place: Place, part: &str, to: &str, steps: &[String]) -> Result<(Value, String), String> {
    let part = part.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    let to = to.trim().to_ascii_lowercase();
    let mut set = stored(c, project).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let words = if part == "at once" || part == "items at once" {
        let to = if to == "none" || to == "off" { "0".to_string() } else { to };
        let n: u64 = to.parse().map_err(|_| format!("items at once is a number, {} to {}", AT_ONCE.0, AT_ONCE.1))?;
        set["at_once"] = json!(n);
        if n == 0 { "items at once on this Mac → 0 (no new items start there)".to_string() } else { format!("items at once → {n}") }
    } else if let Some((key, label, (lo, hi))) = CREW_NUMBERS.iter().find(|(k, _, _)| k.replace('_', " ") == part) {
        let n = to.parse::<u64>().ok().map(Value::from).and_then(|v| crew_number(key, &v)).ok_or(format!("{} is a number, {lo} to {hi}", label.to_lowercase()))?;
        set[*key] = json!(n);
        format!("{} → {n}", label.to_lowercase())
    } else if part == "check first" || part == "when you check" {
        // When you check is each way's (#1483): here, the Desk's own, as `LANDS: way <its name> -> check <to>` says it.
        let ch = crate::desk::ways::Change { name: of_in(c, project, place).way_name, what: format!("check {to}"), ..Default::default() };
        return crate::desk::ways::propose(c, project, place, &ch);
    } else {
        let p = PARTS.iter().find(|p| p.key.replace('_', " ") == part)
            .ok_or(format!("{part} isn't a part: where, how, check, after, after when, push, tests, install, waits, at once, crew split, crew back, crew review, crew at once or crew rounds"))?;
        let ch = p.choices.iter().find(|c| c.key == to || c.label.eq_ignore_ascii_case(&to)).ok_or(format!("{to} isn't a choice for {part}"))?;
        // Nor once its steps pass (#1457): that pushes without asking too.
        if p.key == "push" && matches!(ch.key, "after" | "passed") {
            return Err("a push after each landing, or once its steps pass, is only picked by the user on the settings screen; a push to main keeps asking".into());
        }
        allowed(p.key, ch.key, place).map_err(|why| format!("{part}: {to} can't be picked ({why})"))?;
        set[p.key] = json!(ch.key);
        let mut w = format!("{} → {}", part_words(p.key), said(ch.label));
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
            // Named as Settings names the choice (#1335): "once it's on main → run my steps: make deploy".
            w = format!("{} → {}: {}", part_words(p.key), said(ch.label), steps.iter().map(|s| s.trim()).collect::<Vec<_>>().join(STEP_SEP));
        }
        // You commit, a pull request and merge decide where an item works, as on the screen.
        match (p.key, ch.key) {
            ("how", "owner") => set["where"] = json!("shared"),
            ("how", "pr" | "merge_queue" | "merge") if set.get("where").and_then(Value::as_str).is_none_or(|w| w == "shared") => set["where"] = json!("copy"),
            ("where", at) if at != "shared" && set.get("how").and_then(Value::as_str) == Some("owner") => set["how"] = json!("squash"),
            ("where", "shared") if matches!(set.get("how").and_then(Value::as_str), Some("pr" | "merge_queue" | "merge")) => set["how"] = json!("squash"),
            _ => {}
        }
        w
    };
    Ok((set, words))
}
