//! A Desk's settings said plainly (#1258, option A6 of #1252): its lines (how an item is checked, where finished work
//! goes, what it asks you about first; the second is the Desk's header line), the five rows Settings shows, each a
//! subject and a full-sentence answer (#1263), the lead's hello on a new Desk, and which changes send work off this Mac (to GitHub, or a deploy) and so wait for your yes. Every other
//! change the lead makes for you applies at once, with Undo.

use crate::desk::lands::{step_name, step_run, Lands};

/// A command short enough to say as it is in a sentence ("npm test"); a longer one is named by the scripts it runs.
const SAY_AS_IS: usize = 24;

/// A step as a sentence names it (#1274): its own name; else a short command as it is; else the scripts it runs,
/// "node scripts/check-window.mjs … tests/html_escape.test.js" as "check window and html escape"; else "your command".
/// Never a long command: that shows under the sentence, folded (ui/lands.js).
pub fn step_plain(step: &str) -> String {
    let run = step_run(step);
    if step_name(step) != run {
        return step_name(step).to_string();
    }
    if run.chars().count() <= SAY_AS_IS {
        return run.to_string();
    }
    let scripts = step_scripts(run);
    if scripts.is_empty() { step_program(run) } else { and_list(&scripts, "and") }
}

/// A long command with no script named: the program it starts, and its first plain word ("cargo test --workspace …"
/// as "cargo test", "./node_modules/.bin/esbuild ui/app.js" as "esbuild"). Settings set first (`A=1 make`) are skipped.
fn step_program(run: &str) -> String {
    let mut words = run.split_whitespace().skip_while(|w| w.contains('='));
    let prog = words.next().map(|w| w.rsplit('/').next().unwrap_or(w)).unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric());
    if prog.is_empty() {
        return "command".into();
    }
    match words.next() {
        Some(w) if w.chars().all(|c| c.is_ascii_lowercase() || c == ':' || c == '-') && w.starts_with(|c: char| c.is_ascii_lowercase()) => format!("{prog} {w}"),
        _ => prog.to_string(),
    }
}

/// The scripts a command runs, by name, in order and once each: a word with scripts/, tests/ or bin/ in its path,
/// named by its file up to the first dot, its dashes and underscores as spaces ("check-window.mjs": "check window").
/// ui/lands.js landsStepGuess reads them the same way.
fn step_scripts(run: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in run.split(|c: char| c.is_whitespace() || "\"'=;&|()".contains(c)) {
        let parts: Vec<&str> = word.split('/').collect();
        let Some(at) = parts.iter().position(|p| matches!(*p, "scripts" | "tests" | "bin")) else { continue };
        let Some(file) = parts.last().filter(|_| at + 1 < parts.len()) else { continue };
        let stem = file.split('.').next().unwrap_or("");
        if !stem.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let name = stem.replace(['-', '_'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The check's step names, joined plainly: "build, lint and npm test". "" when it checks nothing.
fn check_names(l: &Lands) -> String {
    if l.check != "command" {
        return String::new();
    }
    let names: Vec<String> = l.check_steps.iter().map(|s| step_plain(s)).filter(|s| !s.is_empty()).collect();
    and_list(&names, "and")
}

/// `items` as "a, b and c" (`or` for "a, b or c").
fn and_list(items: &[String], join: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {join} {last}", rest.join(", ")),
    }
}

/// The setting a saved object `set` gives (as `stored` holds it, or a change proposed to it), its folder in `place`:
/// `of_in` for a setting not saved yet (#1258: a change before and after, `sends_off`).
pub fn of_value(set: &serde_json::Value, place: crate::desk::lands::Place) -> Lands {
    use crate::desk::lands::{defaults, read_saved, settle_steps, settle_ways};
    let mut l = defaults(place);
    read_saved(&mut l, set, place);
    settle_steps(&mut l, place);
    settle_ways(&mut l, place);
    l
}

/// Whether after landing deploys: a step named or running "deploy" (the app's own build and install don't count).
pub fn deploys(l: &Lands) -> bool {
    l.plain_after().iter().any(|s| s.to_ascii_lowercase().contains("deploy"))
}

/// How far finished work goes beyond this Mac: 0 nowhere, 1 to GitHub once you say yes, 2 to GitHub on its own (a
/// push right away or once its steps pass, or a pull request).
pub fn github(l: &Lands) -> u8 {
    if super::lands::by_pr(l.how) || matches!(l.push, "after" | "passed") {
        2
    } else if l.push == "ask" && l.how != "owner" {
        1
    } else {
        0
    }
}

/// Whether going from `before` to `after` sends work off this Mac where it didn't: to GitHub more than before, or a
/// deploy it didn't have. Such a change waits for your yes; any other applies at once.
pub fn sends_off(before: &Lands, after: &Lands) -> bool {
    github(after) > github(before) || (deploys(after) && !deploys(before))
}

/// Whether landing's steps after it run: they're set. On another branch (`onto`) they run on that branch (#1746:
/// desk/hub/landing/line_folder.rs), Cue built from it too, main untouched.
fn steps_run(l: &Lands, _onto: &str) -> bool {
    l.after == "command"
}

/// What follows the item going in, after landing's steps: ", then runs tidy and docs, deploys, and builds and installs
/// Cue", or "" (none set).
fn then_words(l: &Lands, onto: &str) -> String {
    if !steps_run(l, onto) {
        return String::new();
    }
    let mut parts: Vec<String> = vec![];
    let own: Vec<String> = l.plain_after().iter().filter(|s| !s.to_ascii_lowercase().contains("deploy")).map(|s| step_plain(s)).collect();
    if !own.is_empty() {
        parts.push(format!("runs {}", and_list(&own, "and")));
    }
    if deploys(l) {
        parts.push("deploys".into());
    }
    // The app's own build, install and restart (#1258): they wait, gathered, for the next install.
    if l.updates_app() {
        parts.push("builds and installs Cue".into());
    }
    if parts.is_empty() {
        return String::new();
    }
    // Gathered into a batch (#1264, #1326): run once for every item waiting, the Desk's wait after the first, or on Install now.
    let when = if l.queues_steps() { "in a batch, " } else { "" };
    format!(", then {when}{}", and_list(&parts, "and"))
}

/// Line one: how an item is checked before it goes in.
pub fn check_line(l: &Lands) -> String {
    let names = check_names(l);
    if names.is_empty() { "Not checked before it goes in.".into() } else { format!("Checked with {names}.") }
}

/// Line two: where finished work goes (`onto`: the branch it goes on, "" for main).
pub fn goes_line(l: &Lands, onto: &str) -> String {
    let into = if onto.is_empty() { "into the project".to_string() } else { format!("into the project's {onto} branch") };
    let base = match l.how {
        "pr" => "Then to GitHub as a pull request".to_string(),
        "pr_auto" => "Then to GitHub as a pull request that merges once its checks pass".to_string(),
        "merge_queue" => "Then to GitHub's merge queue as a pull request".to_string(),
        "owner" => "Then it waits for you to commit it".to_string(),
        _ => format!("Then {into}"),
    };
    let then = then_words(l, onto);
    // On another branch that branch is pushed as it lands (#1457, push_main.rs desk_push_desk_branch), before its steps.
    let github = match (l.how, l.push) {
        ("pr" | "pr_auto" | "merge_queue", _) => String::new(),
        ("owner", _) => " Nothing goes to GitHub.".into(),
        (_, "after") => ", and to GitHub.".into(),
        (_, "passed") if !onto.is_empty() => ", and to GitHub.".into(),
        (_, "passed") => ", and to GitHub once its steps pass.".into(),
        (_, "ask") => ", and to GitHub once you say yes.".into(),
        _ => ". Nothing goes to GitHub.".into(),
    };
    match github.as_str() {
        "" => format!("{base}{then}."),
        g if g.starts_with(' ') => format!("{base}{then}.{g}"),
        g => format!("{base}{then}{g}"),
    }
}

/// What each Ask me before kind is called in a plain line.
fn ask_word(kind: &str) -> &'static str {
    match kind {
        "main" => "a push to main",
        "push" => "any push",
        "release" => "a release",
        "deploy" => "a deploy",
        "data" => "deleting anything",
        _ => "changing files outside the project",
    }
}

/// Line three: what it asks you about first (`asks`: its Ask me before kinds, desk/one_way.rs). A push to main is
/// said by line two when work goes to GitHub at all, so it's left out here.
pub fn asks_line(asks: &[&str]) -> String {
    let words: Vec<String> = asks.iter().filter(|k| **k != "main").map(|k| ask_word(k).to_string()).collect();
    if words.is_empty() { "Doesn't stop to ask you first.".into() } else { format!("Asks you before {}.", and_list(&words, "or")) }
}

/// The three lines Settings shows.
pub fn lines(l: &Lands, onto: &str, asks: &[&str]) -> [String; 3] {
    [check_line(l), goes_line(l, onto), asks_line(asks)]
}

/// The five rows Settings shows (#1263, option A of #1262): what each is about, and its answer in a full sentence, as
/// (key, subject, answer). `here`: where the project is, ", here on this Mac" or ", on <machine>". The keys name the
/// choices Change opens: check, done, push, ask, at_once.
pub fn answers(l: &Lands, onto: &str, asks: &[&str], here: &str) -> Vec<(&'static str, &'static str, String)> {
    vec![
        ("check", "Before an item counts as done", check_answer(l)),
        ("done", "When an item is done", done_answer(l, onto, here)),
        ("push", "Sent to GitHub", push_answer(l, onto)),
        ("ask", "Asks you first before", ask_answer(asks)),
        ("at_once", "Items at the same time", if l.at_once == 0 { "None: no new items start on this Mac.".into() } else if l.at_once == 1 { "One at a time.".into() } else { format!("Up to {}.", l.at_once) }),
    ]
}

/// The settings card in a new Desk's chat (#1314, option E of #1313): each row's key, name and value in a few words,
/// from the Desk's real settings. `model`: the model's name ("" for Claude Code's default); `machines`: where new
/// sessions start, by name ("this Mac" for here); `here` as `answers` takes it. Its keys are the ones a change is
/// matched by: model, works_on, check, done, push, ask, at_once.
pub fn card(l: &Lands, onto: &str, asks: &[&str], here: &str, model: &str, machines: &[String]) -> Vec<(&'static str, &'static str, String)> {
    let names = check_names(l);
    let check = if names.is_empty() { "Nothing is run".to_string() } else { format!("Your {names}") };
    let place = match here.strip_prefix(", ") {
        Some(h) if h.starts_with("here") => " here".to_string(),
        Some(h) => format!(" {h}"),
        None => String::new(),
    };
    let into = if onto.is_empty() { format!("Added to your project{place}") } else { format!("Added to the {onto} branch{place}") };
    let mut done = match l.how {
        "pr" => "A pull request on GitHub".to_string(),
        "pr_auto" => "A pull request on GitHub, merged when its checks pass".to_string(),
        "merge_queue" => "A pull request in GitHub's merge queue".to_string(),
        "owner" => format!("Waits in your project{place} for you to commit"),
        _ => into,
    };
    if steps_run(l, onto) && deploys(l) {
        done.push_str(", then deployed");
    }
    if steps_run(l, onto) && l.updates_app() {
        done.push_str(", then Cue is installed");
    }
    // On another branch, that branch is what's sent (#1457).
    let of = if onto.is_empty() { String::new() } else { format!(", {onto}") };
    let push = match (l.how, l.push) {
        ("pr" | "pr_auto" | "merge_queue", _) => "Each item, as a pull request".into(),
        ("owner", _) => "Never, you push it yourself".into(),
        (_, "after") => format!("Right away{of}"),
        (_, "passed") if !onto.is_empty() => format!("Right away{of}"),
        (_, "passed") => "Once its steps pass".into(),
        (_, "ask") => format!("Once you say yes{of}"),
        _ if !onto.is_empty() => format!("Never, it stays on {onto}"),
        _ => "Never".into(),
    };
    let words: Vec<String> = asks.iter().filter(|k| **k != "main").map(|k| ask_word(k).to_string()).collect();
    let ask = if words.is_empty() { "Never stops to ask".to_string() } else { format!("Before {}", and_list(&words, "or")) };
    let works = and_list(machines, "and");
    let mut works_on = works.chars();
    let works_on = works_on.next().map(|f| format!("{}{}", f.to_uppercase(), works_on.as_str())).unwrap_or_else(|| "This Mac".into());
    vec![
        ("model", "Model", if model.trim().is_empty() { "Claude Code's default".into() } else { model.trim().to_string() }),
        ("works_on", "Works on", works_on),
        ("check", "Checks before done", check),
        ("done", "When it's done", done),
        ("push", "GitHub", push),
        ("ask", "Asks you first", ask),
        ("at_once", "At the same time", if l.at_once == 0 { "None on this Mac".into() } else if l.at_once == 1 { "One item".into() } else { format!("{} items", l.at_once) }),
    ]
}

/// The check's step names as a list, and "it", "either" or "any" for "If … fails".
fn check_list(l: &Lands) -> (String, &'static str) {
    let n = if l.check == "command" { l.check_steps.iter().filter(|s| !step_name(s).is_empty()).count() } else { 0 };
    (check_names(l), match n { 1 => "it", 2 => "either", _ => "any" })
}

fn check_answer(l: &Lands) -> String {
    match check_list(l) {
        (names, _) if names.is_empty() => "Nothing is run. It counts as done as its session leaves it.".into(),
        (names, which) => format!("Cue runs your {names}. If {which} fails, the item goes back to be fixed."),
    }
}

/// What follows the item going in, as its own sentence: " Then Cue runs tidy, deploys it and builds and installs
/// Cue." or "".
fn then_sentence(l: &Lands, onto: &str) -> String {
    let w = then_words(l, onto);
    // On another branch they run on that branch (#1746), main untouched.
    let on = if onto.is_empty() || w.is_empty() { String::new() } else { format!(" They run on {onto}, never on main.") };
    let said = match w.strip_prefix(", then ") {
        Some(rest) => match rest.strip_prefix("in a batch, ") {
            // The batch choice's own words (desk/lands_words.rs PARTS, "Together, in a batch"), as Settings says them.
            // How long after is the Desk's own wait (#1550, desk/lands_wait.rs).
            Some(rest) => format!(" Together, in a batch: {} the first item lands (or when you tap Install now), Cue {} once for all of them.", crate::desk::lands::wait::after_words(l.install_wait), rest.replacen("deploys", "deploys it", 1)),
            None => format!(" Then Cue {}.", rest.replacen("deploys", "deploys it", 1)),
        },
        None => String::new(),
    };
    format!("{said}{on}")
}

fn done_answer(l: &Lands, onto: &str, here: &str) -> String {
    let into = if onto.is_empty() { "your project".to_string() } else { format!("your project's {onto} branch") };
    match l.how {
        "pr" => "It goes to GitHub as a pull request, and counts as done once that's merged.".into(),
        "pr_auto" => "It goes to GitHub as a pull request that merges by itself once its checks pass, and counts as done once that's merged. A failed check shows on the item and nothing merges.".into(),
        "merge_queue" => "It goes to GitHub as a pull request and joins GitHub's merge queue. It counts as done once it merges; nothing runs on this Mac after it.".into(),
        "owner" => format!("Its changes wait in your project{here}, for you to look over and commit."),
        _ => format!("Its changes are added to {into}{here}.{} You check it under Ready to check.", then_sentence(l, onto)),
    }
}

/// On another branch (`onto`) that branch is what's sent (#1457), never main, as soon as an item is in, before its
/// steps after landing run there.
fn push_answer(l: &Lands, onto: &str) -> String {
    let branch = if onto.is_empty() { String::new() } else { format!(" The {onto} branch is what's sent.") };
    match (l.how, l.push) {
        ("pr" | "pr_auto" | "merge_queue", _) => "Each item, as a pull request.".into(),
        ("owner", _) => "Never. You commit and push it yourself.".into(),
        (_, "after") => format!("Right away, as soon as an item is in.{branch}"),
        (_, "passed") if !onto.is_empty() => format!("Right away, as soon as an item is in: nothing runs after it on {onto}.{branch}"),
        (_, "passed") => "Once its steps after landing pass. If one fails, nothing is sent and the item goes back to its session.".into(),
        (_, "ask") => format!("Only once you say yes, each time.{branch}"),
        _ if !onto.is_empty() => format!("Never. Finished work stays on {onto}."),
        _ => "Never.".into(),
    }
}

fn ask_answer(asks: &[&str]) -> String {
    let words: Vec<String> = asks.iter().filter(|k| **k != "main").map(|k| ask_word(k).to_string()).collect();
    if words.is_empty() {
        return "Nothing. It doesn't stop to ask.".into();
    }
    let s = and_list(&words, "or");
    let mut c = s.chars();
    c.next().map(|f| format!("{}{}.", f.to_uppercase(), c.as_str())).unwrap_or_default()
}

/// The lead's first message on a new Desk (#1263): Cue shows it in the chat the moment the Desk opens, and the lead's
/// first reply is these words. How the Desk runs is the settings card under it (#1314, `card`), so it only says
/// that, and that you can talk to it now.
pub fn first_message(name: &str) -> String {
    format!("Hi, I'm setting up {name}'s Desk. This is how it runs; it changes as you tell me. You can talk to me now.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::lands::{defaults, Place};

    fn repo() -> Lands {
        let mut l = defaults(Place::Repo);
        l.push = "never";
        l.check = "command";
        l.check_steps = vec!["[build] npm run build".into(), "[lint] npm run lint".into()];
        l
    }

    #[test]
    fn three_lines_say_check_where_and_asks() {
        let l = repo();
        assert_eq!(lines(&l, "", &["main", "release", "data"]), ["Checked with build and lint.".to_string(), "Then into the project. Nothing goes to GitHub.".into(), "Asks you before a release or deleting anything.".into()]);
        let mut g = repo();
        g.push = "after";
        assert_eq!(goes_line(&g, ""), "Then into the project, and to GitHub.");
        g.after = "command";
        g.after_steps = vec!["[Deploy] ./deploy.sh".into()];
        assert_eq!(goes_line(&g, ""), "Then into the project, then deploys, and to GitHub.");
        // On another branch its steps run on that branch (#1746); that branch is pushed (#1457).
        assert_eq!(goes_line(&g, "web"), "Then into the project's web branch, then deploys, and to GitHub.");
        g.push = "passed";
        assert_eq!(goes_line(&g, ""), "Then into the project, then deploys, and to GitHub once its steps pass.");
        assert_eq!(goes_line(&g, "web"), "Then into the project's web branch, then deploys, and to GitHub.");
        g.push = "never";
        assert_eq!(goes_line(&g, "web"), "Then into the project's web branch, then deploys. Nothing goes to GitHub.");
        assert_eq!(done_answer(&g, "web", ""), "Its changes are added to your project's web branch. Then Cue deploys it. They run on web, never on main. You check it under Ready to check.");
        let mut n = defaults(Place::Repo);
        n.push = "never";
        assert_eq!(check_line(&n), "Not checked before it goes in.");
        assert_eq!(asks_line(&["main"]), "Doesn't stop to ask you first.");
    }

    #[test]
    fn the_card_says_each_setting_in_a_few_words() {
        let c = card(&repo(), "", &["main", "release", "data"], ", here on this Mac", "", &["this Mac".into()]);
        let said: Vec<(&str, String)> = c.iter().map(|(k, _, v)| (*k, v.clone())).collect();
        assert_eq!(said, vec![
            ("model", "Claude Code's default".to_string()),
            ("works_on", "This Mac".into()),
            ("check", "Your build and lint".into()),
            ("done", "Added to your project here".into()),
            ("push", "Never".into()),
            ("ask", "Before a release or deleting anything".into()),
            ("at_once", format!("{} items", repo().at_once)),
        ]);
        let mut g = repo();
        g.push = "ask";
        g.after = "command";
        g.after_steps = vec!["[Deploy] ./deploy.sh".into()];
        g.at_once = 1;
        let c = card(&g, "", &["main"], ", on box", "Sonnet", &["this Mac".into(), "box".into()]);
        let v: Vec<&str> = c.iter().map(|(_, _, v)| v.as_str()).collect();
        assert_eq!(v, ["Sonnet", "This Mac and box", "Your build and lint", "Added to your project on box, then deployed", "Once you say yes", "Never stops to ask", "One item"]);
        assert_eq!(card(&repo(), "next", &[], "", "", &[])[4].2, "Never, it stays on next");
        // Once its steps pass (#1457); on another branch, that branch is sent (nothing runs after it there).
        g.push = "passed";
        assert_eq!(card(&g, "", &[], "", "", &[])[4].2, "Once its steps pass");
        assert_eq!(card(&g, "next", &[], "", "", &[])[4].2, "Right away, next");
        g.push = "ask";
        assert_eq!(card(&g, "next", &[], "", "", &[])[4].2, "Once you say yes, next");
    }

    #[test]
    fn first_message_points_at_the_card() {
        assert_eq!(first_message("shop-web"), "Hi, I'm setting up shop-web's Desk. This is how it runs; it changes as you tell me. You can talk to me now.");
    }

    #[test]
    fn five_rows_answer_in_full_sentences() {
        let a = answers(&repo(), "", &["main", "release", "data"], ", here on this Mac");
        let said: Vec<(&str, String)> = a.iter().map(|(k, _, t)| (*k, t.clone())).collect();
        assert_eq!(said, vec![
            ("check", "Cue runs your build and lint. If either fails, the item goes back to be fixed.".to_string()),
            ("done", "Its changes are added to your project, here on this Mac. You check it under Ready to check.".into()),
            ("push", "Never.".into()),
            ("ask", "A release or deleting anything.".into()),
            ("at_once", format!("Up to {}.", repo().at_once)),
        ]);
        let mut g = repo();
        g.push = "ask";
        g.after = "command";
        g.after_steps = vec!["[Deploy] ./deploy.sh".into()];
        g.check_steps.truncate(1);
        let a = answers(&g, "", &["main"], ", on box");
        assert_eq!(a[0].2, "Cue runs your build. If it fails, the item goes back to be fixed.");
        assert_eq!(a[1].2, "Its changes are added to your project, on box. Then Cue deploys it. You check it under Ready to check.");
        assert_eq!(a[2].2, "Only once you say yes, each time.");
        assert_eq!(a[3].2, "Nothing. It doesn't stop to ask.");
        assert_eq!(answers(&repo(), "next", &[], "")[2].2, "Never. Finished work stays on next.");
        assert_eq!(answers(&g, "next", &[], "")[2].2, "Only once you say yes, each time. The next branch is what's sent.");
        g.push = "passed";
        assert_eq!(answers(&g, "", &[], "")[2].2, "Once its steps after landing pass. If one fails, nothing is sent and the item goes back to its session.");
    }

    #[test]
    fn a_long_command_is_named_by_its_scripts_never_said_whole() {
        // This repository's own window check, saved with no name (#1274).
        let long = r#"d="$TMPDIR/cue-landcheck"; git worktree remove --force "$d" 2>/dev/null; git worktree add --detach "$d" HEAD && ln -s "$PWD/node_modules" "$d/node_modules" && node scripts/check-window.mjs "$d" && sh -c 'cd "$1" && node tests/html_escape.test.js' _ "$d"; rc=$?; git worktree remove --force "$d"; exit $rc"#;
        let mut l = repo();
        l.check_steps = vec![long.into()];
        assert_eq!(answers(&l, "", &[], "")[0].2, "Cue runs your check window and html escape. If it fails, the item goes back to be fixed.");
        assert_eq!(step_plain("[Window loads] node scripts/check-window.mjs ."), "Window loads");
        assert_eq!(step_plain("npm test"), "npm test");
        assert_eq!(step_plain("cargo test --workspace --all-features -- --nocapture"), "cargo test");
        l.after = "command";
        l.after_steps = vec!["./node_modules/.bin/esbuild ui/app.js --bundle --minify --outfile=dist/app.js".into()];
        assert_eq!(answers(&l, "", &[], "")[1].2, "Its changes are added to your project. Then Cue runs esbuild. You check it under Ready to check.");
    }

    #[test]
    fn cues_own_install_is_said() {
        let l = defaults(Place::Cue);
        let mut l2 = defaults(Place::Cue);
        l2.push = "never";
        assert_eq!(goes_line(&l2, ""), "Then into the project, then builds and installs Cue. Nothing goes to GitHub.");
        assert_eq!(done_answer(&l2, "", ""), "Its changes are added to your project. Then Cue builds and installs Cue. You check it under Ready to check.");
        assert_eq!(card(&l2, "", &[], "", "", &[])[3].2, "Added to your project, then Cue is installed");
        assert!(sends_off(&l2, &l), "asking before GitHub is still more GitHub");
    }

    #[test]
    fn github_or_deploy_waits_others_dont() {
        let before = repo();
        let mut after = repo();
        after.at_once = 2;
        assert!(!sends_off(&before, &after));
        after.push = "ask";
        assert!(sends_off(&before, &after));
        let mut pr = repo();
        pr.how = "pr";
        assert!(sends_off(&before, &pr));
        assert!(!sends_off(&pr, &before), "stopping GitHub applies at once");
        let mut dep = repo();
        dep.after = "command";
        dep.after_steps = vec!["[Deploy] fly deploy".into()];
        assert!(sends_off(&before, &dep));
    }
}
