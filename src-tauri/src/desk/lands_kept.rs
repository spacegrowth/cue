//! A saved choice that can't run where the Desk is (#1336, step 7 of docs/reviews/desk-settings-review.md): reading
//! the setting (`of_in`) quietly puts the default in its place, for a folder of the wrong kind or a pair that can't go
//! together. Here each one is said in one line, what you saved, what runs instead and why, for Settings
//! (`desk_view`'s `kept`) and the lead's <desk> block.

use super::*;

/// One line per saved choice of `project` in config `c` that doesn't run in `place`: "You saved where an item works:
/// own copy. Shared folder runs instead: this folder isn't a git repository." None when all of it runs as saved.
pub fn kept_off(c: &Value, project: &str, place: Place) -> Vec<String> {
    let Some(s) = stored(c, project) else { return vec![] };
    let l = of_in(c, project, place);
    let mut out = vec![];
    // The app's own build, install and restart, saved where they can't run: left out of the steps after landing, and
    // said once (not again as after landing's choice, when they were its only steps).
    let after: Vec<String> = s.get("after_steps").and_then(steps_in).unwrap_or_default();
    let app_left_out = s.get("after").and_then(Value::as_str) == Some("command") && after.iter().any(|st| app_step(st)) && refused_app_steps(&after, place).is_err();
    for p in PARTS {
        // Only a choice of the part's own: an old one (`OLD_INSTALL`, `OLD_APP_CHECK`) is read as its new one.
        let Some(saved) = s.get(p.key).and_then(Value::as_str).and_then(|k| p.choices.iter().find(|ch| ch.key == k)) else { continue };
        let now = l.get(p.key);
        if now == saved.key || now.is_empty() || (p.key == "after" && app_left_out) {
            continue;
        }
        let why = why_not(p.key, saved.key, &l, place);
        out.push(format!("You saved {}: {}. {} runs instead: {why}.", said(p.label), said(saved.label), choice_label(p, now)));
    }
    if let (true, Err(why)) = (app_left_out, refused_app_steps(&after, place)) {
        let why = if place == Place::Cue { why } else { "this folder isn't Cue's own source".into() };
        let instead = if l.after == "command" { "Only your other steps run" } else { "Nothing runs after landing" };
        out.push(format!("You saved Cue's build, install and restart after landing. {instead}: {why}."));
    }
    // Before it lands where an item can't wait for you (#2109).
    out.extend(super::try_where::kept(s, &l));
    out
}

/// Choice `key` of part `p` as it starts a sentence: its label.
fn choice_label(p: &Part, key: &str) -> String {
    p.choices.iter().find(|ch| ch.key == key).map_or(key.to_string(), |ch| ch.label.to_string())
}

/// Choice `key` of part `part`'s label.
fn choice_label_of(part: &str, key: &str) -> String {
    PARTS.iter().find(|p| p.key == part).map_or(key.to_string(), |p| choice_label(p, key))
}

/// Why part `part`'s saved choice `saved` gives way to what `l` has, in `place`: the folder, the pair it's in, or no
/// steps saved with it.
fn why_not(part: &str, saved: &str, l: &Lands, place: Place) -> String {
    if let Err(why) = allowed(part, saved, place) {
        return match why {
            "needs a git repository" => "this folder isn't a git repository".into(),
            NOT_YET => "Cue can't do that yet".into(),
            why => why.into(),
        };
    }
    match (part, saved) {
        ("where", _) if l.how == "owner" => format!("\"{}\" works only in the shared folder", choice_label_of("how", "owner")),
        ("how", "merge") => format!("\"{}\" needs each item in its own copy or on a branch", choice_label_of("how", "merge")),
        ("how", "pr" | "pr_auto" | "merge_queue") => format!("\"{}\" needs each item in its own copy or on a branch", choice_label_of("how", saved)),
        ("check", _) if l.how == "merge_queue" => format!("with \"{}\" GitHub tests it before it merges, not this Mac", choice_label_of("how", "merge_queue")),
        ("after", _) if l.how == "merge_queue" => format!("with \"{}\" GitHub merges it, and nothing runs on this Mac after it", choice_label_of("how", "merge_queue")),
        ("check" | "after", "command") => "no steps are saved with it".into(),
        _ => "it can't run with the rest of this Desk's settings".into(),
    }
}
