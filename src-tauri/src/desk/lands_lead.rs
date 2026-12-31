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
        // Plain pull request (#2013): the choice where Cue merges a green one is named too, as the block shows no other.
        Some(c) if l.how == "pr" => format!("{} ({} A person merges it, never Cue; for Cue to merge each once its checks pass: {})", label("how", l.how), c.help, crate::desk::hub::landing::pr_stand::PR_AUTO_NAMED),
        Some(c) if by_pr(l.how) => format!("{} ({})", label("how", l.how), c.help),
        _ => label("how", l.how),
    };
    // Install (#1731) only when it isn't Right away, the default its landing rules describe: the block stays short.
    let install = if l.install == "now" { String::new() } else { format!(" · install: {}", label("install", l.install)) };
    format!(
        "How work lands now (yours: LANDS: to change): where: {} · how: {how} · check: {}{} · after: {}{} · after when: {} · push: {} · tests: {}{install} · waiting items start: {} · crew split: {} · crew at once: {} · crew work back: {} · crew review: {} · crew rounds: {} · at once: {}\n{ways}",
        label("where", l.at), label("check", l.check), steps(l.check, &l.check_steps), label("after", l.after), steps(l.after, &l.after_steps), label("after_when", l.after_when), label("push", l.push), label("tests", l.tests), label("waits", l.waits),
        label("crew_split", l.crew.split), l.crew.at_once, label("crew_back", l.crew.back), label("crew_review", l.crew.review), l.crew.rounds, l.at_once
    )
}

/// The words a part goes by when the lead proposes a change to it, and in its question to you: its name in the one
/// table of words (`PARTS`), as Settings names it.
fn part_words(part: &str) -> String {
    PARTS.iter().find(|p| p.key == part).map_or("items at once".into(), |p| said(p.label))
}

/// The limit a lead's part names (#1747), as `limit <name>` or the name alone: its label in Settings ("a queued item
/// waits"), its key ("queue wait min") or its key without the unit ("queue wait"). `part`: lower case, `_` and `-` as
/// spaces.
fn limit_named(part: &str) -> Option<&'static limits::Limit> {
    let name = part.strip_prefix("limits ").or_else(|| part.strip_prefix("limit ")).unwrap_or(part).trim();
    limits::ALL.into_iter().find(|l| {
        let key = l.key.replace('_', " ");
        let short = key.rsplit_once(' ').map_or(key.as_str(), |(k, _)| k).to_string();
        l.label.eq_ignore_ascii_case(name) || key == name || short == name
    })
}

/// Limit `l` set to `to` in `set` (#1551, #1747: `LANDS: limit <its name> -> <number>`, saved with how work lands):
/// the change in words, or why not.
fn limit_to(l: &limits::Limit, to: &str, set: &mut Value) -> Result<String, String> {
    let digits: String = to.trim_start().chars().take_while(char::is_ascii_digit).collect();
    let n = digits.parse::<u32>().ok().filter(|n| (l.min..=l.max).contains(n)).ok_or(format!("{} is a number, {} to {}", l.label.to_lowercase(), l.min, l.max))?;
    set[l.key] = json!(n);
    Ok(format!("{} → {}", l.label.to_lowercase(), l.said(n)))
}

/// What a change to a limit is about (`limit <its key>`), however the lead named it; None when `part` names none.
pub fn limit_about(part: &str) -> Option<String> {
    limit_named(&part.trim().to_ascii_lowercase().replace(['_', '-'], " ")).map(|l| format!("limit {}", l.key.replace('_', " ")))
}

/// Why a part is never the lead's to change (#1747), when it names one: the private-words check, and Looks right / Send
/// back on a finished item stay the user's. Ask me before and Lead hands work off are changed by their own lines
/// (desk/settings_less.rs, #2097), on the user's own words when they ask less; a part that only names a kind of step
/// is pointed there.
fn yours_only(part: &str) -> Option<String> {
    let p = part.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    let named = |ws: &[&str]| ws.iter().any(|w| p.contains(w));
    if named(&["private"]) {
        return Some("the private-words check is only the user's: Cue runs it before anything leaves this Mac".into());
    }
    if named(&["looks right", "send back", "sent back"]) {
        return Some("Looks right and Send back on a finished item are only the user's".into());
    }
    if named(&["release", "delete"]) {
        return Some("Ask me before is changed with LANDS: ask before <kind> -> yes | no (deleting also: except what can be rebuilt); asking less only when the user's own words ask for it".into());
    }
    None
}

/// `LANDS: install after -> <minutes>` (#2106): Install after on the settings screen (#1550), how long a batch waits
/// after the first item lands. None when `part` isn't it. `part` and `to`: lower case.
fn install_after(part: &str, to: &str, set: &mut Value) -> Option<Result<String, String>> {
    if !matches!(part, "install after" | "install wait" | "install waits") {
        return None;
    }
    let (lo, hi) = wait::INSTALL_WAIT;
    let n = to.trim_end_matches("minutes").trim_end_matches("minute").trim_end_matches("min").trim();
    let n = if matches!(n, "none" | "no wait" | "nothing") { "0" } else { n };
    let Some(n) = n.parse::<u64>().ok() else { return Some(Err(format!("install after is in minutes, {lo} to {hi}"))) };
    let Some(n) = wait::minutes(&json!(n)) else { return Some(Err(format!("install after is {lo} to {hi} minutes"))) };
    set[wait::KEY] = json!(n);
    Some(Ok(if n == 0 { "install after → no wait".into() } else { format!("install after → {n} {}", if n == 1 { "minute" } else { "minutes" }) }))
}

/// `LANDS: who commits -> <choice>` (#2106): Who commits crew work on the settings screen, its choices (`CREW_COMMIT`)
/// by key or words, saved as Review crew work is (`crew_review`): after a clean review keeps a review already picked.
fn who_commits(part: &str, to: &str, set: &mut Value) -> Option<Result<String, String>> {
    if !matches!(part, "who commits" | "who commits crew work" | "crew commit" | "crew commits") {
        return None;
    }
    let names = || CREW_COMMIT.choices.iter().map(|c| c.label).collect::<Vec<_>>().join("; ");
    let Some(ch) = CREW_COMMIT.choices.iter().find(|c| c.key == to || c.label.eq_ignore_ascii_case(to)) else {
        return Some(Err(format!("{to} isn't a choice for who commits crew work: {}", names())));
    };
    let review = match ch.key {
        "review" => match set.get("crew_review").and_then(Value::as_str) {
            Some(r @ ("code" | "always")) => r.to_string(),
            _ => "code".to_string(),
        },
        k => k.to_string(),
    };
    set["crew_review"] = json!(review);
    // Its words as Settings shows them: "Cue, right away" names Cue.
    Some(Ok(format!("who commits crew work → {}", ch.label)))
}

/// What a change of who merges a pull request says of those already open (#2110, desk/hub/answer.rs `pr_how_now`):
/// it covers them too. "" for any other change.
fn open_too(part: &str, to: &str) -> &'static str {
    match (part, to) {
        ("how", "pr_auto") => " (pull requests already in review too: Cue merges each once its checks pass, unless a review, a failed check or a clash holds it)",
        ("how", "pr") => " (pull requests already in review too: Cue stops merging them, and turns off GitHub's auto-merge it turned on for them)",
        _ => "",
    }
}

/// The lead's proposed change to `project`'s setting (`LANDS: <part> -> <choice>`, desk/parse.rs), its folder in
/// `place`: what would be saved (what you saved, with the change) and the change in plain words ("check before it lands → no, land it").
/// Nothing is saved here: desk/hub/lead/lands.rs saves it, at once (#1747). What stays yours is refused: the
/// private-words check and Looks right (`yours_only`). A push after each landing or once its steps pass (#1457) is
/// made only on your own words, checked where it's saved (#2097).
pub fn propose(c: &Value, project: &str, place: Place, part: &str, to: &str, steps: &[String]) -> Result<(Value, String), String> {
    let part = part.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    let to = to.trim().to_ascii_lowercase();
    if let Some(no) = yours_only(&part) { return Err(no); }
    let mut set = stored(c, project).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let words = if let Some(l) = limit_named(&part) { limit_to(l, &to, &mut set)? } else if part == "at once" || part == "items at once" {
        let to = if to == "none" || to == "off" { "0".to_string() } else { to };
        let n: u64 = to.parse().map_err(|_| format!("items at once is a number, {} to {}", AT_ONCE.0, AT_ONCE.1))?;
        set["at_once"] = json!(n);
        if n == 0 { "items at once on this Mac → 0 (no new items start there)".to_string() } else { format!("items at once → {n}") }
    } else if let Some(w) = install_after(&part, &to, &mut set).or_else(|| who_commits(&part, &to, &mut set)) {
        w?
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
            .ok_or(format!("{part} isn't a part: where, how, check, after, after when, push, tests, install, waits, at once, crew split, crew back, crew review, crew at once, crew rounds, install after, who commits or limit <name>"))?;
        let ch = p.choices.iter().find(|c| c.key == to || c.label.eq_ignore_ascii_case(&to)).ok_or(format!("{to} isn't a choice for {part}"))?;
        // A push after each landing, or once its steps pass (#1457), pushes without asking: made only on the user's own
        // words (desk/hub/lead/lands.rs asks_less_ok, #2097).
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
        w.push_str(open_too(p.key, ch.key));
        // You commit, a pull request and merge decide where an item works, as on the screen.
        match (p.key, ch.key) {
            ("how", "owner") => set["where"] = json!("shared"),
            ("how", "pr" | "pr_auto" | "merge_queue" | "merge") if set.get("where").and_then(Value::as_str).is_none_or(|w| w == "shared") => set["where"] = json!("copy"),
            ("where", at) if at != "shared" && set.get("how").and_then(Value::as_str) == Some("owner") => set["how"] = json!("squash"),
            ("where", "shared") if matches!(set.get("how").and_then(Value::as_str), Some("pr" | "pr_auto" | "merge_queue" | "merge")) => set["how"] = json!("squash"),
            _ => {}
        }
        w
    };
    Ok((set, words))
}
