//! How work lands: per project, the six parts of the setting in docs/desk-landing-design.md (where an item works, how
//! it lands, the check, after landing, push, items at once). Kept in config.json as `project.lands`: project → the
//! parts you saved, next to Ask me before (desk/one_way.rs). Never in the project's files. A project not there has the
//! defaults (part 7): its own copy per item, three at once, one commit per item, no check, nothing after, ask before
//! a push. The app's own source starts with its window's check as a step (`APP_CHECK`), then the app's build, install
//! and restart as named steps after landing (`APP_STEPS`), and a folder that isn't a git repository can only work in place, its work committed by you.
//!
//! A choice shown before Cue can do it can't be picked, and says so (none now). A check or an
//! after landing of your own is its steps, kept here too (`check_steps`, `after_steps`): run in order, the first that
//! fails stops the rest (`run_steps`); a step is named by "[Name]" at its line's start. Any other project starts with no check
//! and nothing after landing. A pull request and the push choices are built (desk/hub/landing/pr.rs). The Desk reads the rest as it works (desk/hub/landing/trees.rs,
//! desk/hub/landing/finish.rs, desk/hub/landing/commit.rs).

use serde_json::{json, Map, Value};

#[path = "lands_words.rs"]
mod words;
pub use words::{choice_said, said, Choice, Part, CREW_COMMIT, DEPLOY, PARTS};

#[path = "lands_crew.rs"]
mod crew;
pub use crew::{crew_in, crew_of, Crew, CREW_AT_ONCE, CREW_ROUNDS};
use crew::{crew_number, CREW_NUMBERS};

#[path = "lands_wait.rs"]
pub mod wait;
pub use wait::{INSTALL_WAIT, INSTALL_WAIT_DEFAULT};

#[path = "lands_limits.rs"]
pub mod limits;

#[path = "lands_try.rs"]
pub mod try_where;

/// After landing's old choice, before it was steps: read as the app's built-in steps (`app_steps`).
const OLD_INSTALL: &str = "install";

/// The check's old choice, before the app's own check was a step (`APP_CHECK`): kept when saved, read as the defaults.
const OLD_APP_CHECK: &str = "cue";

/// "Working at once", as a build saved it while it was a setting of its own (#798): read once as Items at once.
const OLD_WORKING: &str = "working";

/// Items at once: the most of a project's items at work on this Mac together (#798: in copies of their own, on a
/// branch, or in the shared folder alike), and in copy mode the most copies held. 0 (#1667): no new item starts on this
/// Mac; those at work there finish.
pub const AT_ONCE: (u32, u32) = (0, 9);
/// Items at once when not set.
pub const AT_ONCE_DEFAULT: u32 = 3;

/// The most steps a check or after landing of your own has.
pub const STEPS_MAX: usize = 10;

/// What goes between two steps in the lead's `LANDS: … | steps: <one> ;; <two>` (desk/parse.rs): never a step's own
/// `;` or `|`, so `npm test | tail -5` and `cd web; make` stay one step each.
pub const STEP_SEP: &str = " ;; ";

/// A step's name, when its line starts with one in brackets ("[Build] npm run build"); else the step is named by its
/// command. A shell's `[ -f x ]` (a space after the bracket) is a command, not a name.
pub fn step_name(step: &str) -> &str {
    named(step).map_or(step.trim(), |(n, _)| n)
}

/// What a step runs: its line without its name.
pub fn step_run(step: &str) -> &str {
    named(step).map_or(step.trim(), |(_, r)| r)
}

fn named(step: &str) -> Option<(&str, &str)> {
    let s = step.trim().strip_prefix('[')?;
    if s.starts_with(char::is_whitespace) {
        return None;
    }
    let (name, run) = s.split_once(']')?;
    let (name, run) = (name.trim(), run.trim());
    (!name.is_empty() && !run.is_empty()).then_some((name, run))
}

/// The steps after landing that update the app you're running from its own source, built in: what each runs, its
/// default name, and the updater's word for it while it runs (desk/installer.rs). They run together, in this order,
/// as the last steps: gathered for the next update (every half hour, or Update now), the app built from a clean copy
/// at main (with the add-on when it's there), put in place and started, the one before put back if the new one
/// doesn't start. Only a project whose folder is the running app's own source can have them (`Place::Cue`).
pub const APP_STEPS: [(&str, &str, &str); 3] = [("app:build", "Build", "building"), ("app:install", "Install", "installing"), ("app:restart", "Restart", "starting")];

/// Whether step `s` is one of the app's built-in steps.
pub fn app_step(s: &str) -> bool {
    APP_STEPS.iter().any(|(run, _, _)| step_run(s) == *run)
}

/// The app's built-in steps as a Desk's after landing has them by default.
pub fn app_steps() -> Vec<String> {
    APP_STEPS.iter().map(|(run, name, _)| format!("[{name}] {run}")).collect()
}

/// Why `steps` can't be after landing's steps in `place`: the app's built-in steps outside its own source, or not all
/// three, in order, at the end.
pub(crate) fn refused_app_steps(steps: &[String], place: Place) -> Result<(), String> {
    let at: Vec<usize> = (0..steps.len()).filter(|k| app_step(&steps[*k])).collect();
    if at.is_empty() {
        return Ok(());
    }
    if place != Place::Cue {
        return Err("the app's own build, install and restart are only for the app's own source".into());
    }
    let runs: Vec<&str> = at.iter().map(|k| step_run(&steps[*k])).collect();
    let want: Vec<&str> = APP_STEPS.iter().map(|(r, _, _)| *r).collect();
    if runs != want || at.first() != Some(&(steps.len() - 3)) {
        return Err(format!("{} go together, in that order, as the last steps", want.join(", ")));
    }
    Ok(())
}

/// What a choice that isn't built yet says.
pub const NOT_YET: &str = "not yet";
/// The check before landing the app's own source starts with, as a step of its own like any you'd write: its window
/// loaded from the clean copy of main plus the item (scripts/check-window.mjs), failing on a name missing or declared
/// twice; a commit from before that check has none to run. A Desk there saved before the check was steps (it had a
/// choice of its own) reads as this.
pub const APP_CHECK: &str = "[Window loads] test ! -e scripts/check-window.mjs || node scripts/check-window.mjs .";

/// What the project's folder is, which decides what can be picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Cue's own source.
    Cue,
    /// A git repository.
    Repo,
    /// A folder that isn't a git repository.
    NoRepo,
}

impl Place {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Place::Cue => "cue",
            Place::Repo => "repo",
            Place::NoRepo => "folder",
        }
    }

    /// The place `key` names (`key`'s other way); anything else is a repository.
    pub(crate) fn of_key(key: &str) -> Place {
        match key {
            "cue" => Place::Cue,
            "folder" => Place::NoRepo,
            _ => Place::Repo,
        }
    }
}

/// Why a folder that isn't a git repository lands as it does.
pub const NO_REPO_WHY: &str = "This folder isn't a git repository, so items work in it directly, nothing is checked, and you commit their work yourself.";

/// A project's six parts, as they hold now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lands {
    pub at: &'static str,
    pub how: &'static str,
    pub check: &'static str,
    pub after: &'static str,
    /// When after landing's own steps run (#1264): "each" (as each item lands) or "queue" (gathered for Install now).
    pub after_when: &'static str,
    pub push: &'static str,
    /// What its sessions test (#780): "all", "changed", "changed_full" or "none" (#942: kept, desk/test_runs.rs).
    pub tests: &'static str,
    /// When an item waiting on one of its items starts (#808): "landed" or "checked".
    pub waits: &'static str,
    pub at_once: u32,
    /// Minutes its batch waits after the first item waits under Waiting to install (#1550, lands_wait.rs).
    pub install_wait: u32,
    /// When a landed item is installed (#1731): "now" (right away; a change that breaks the full run is taken back off
    /// main, desk/hub/landing/take_back.rs) or "passed" (once the full run passed it, install_pick.rs).
    pub install: &'static str,
    /// The Desk's crew choices (#943).
    pub crew: Crew,
    /// The check's steps, when it's your own ("command").
    pub check_steps: Vec<String>,
    /// After landing's steps, when it's your own ("command").
    pub after_steps: Vec<String>,
    /// The Desk's other ways to land (desk/ways.rs), besides its own (the check and after landing above); none on a
    /// Desk that never added one.
    pub ways: Vec<crate::desk::ways::Way>,
    /// What its own way is named ("Standard" unless renamed).
    pub way_name: String,
    /// The name of the way items land by unless one is picked: its own, or one of `ways`.
    pub way_default: String,
    /// When you check on its own way (#1483; `way_check_first` in config): true, before it lands. `for_way` puts the
    /// way's own here.
    pub check_first: bool,
}

impl Lands {
    fn get(&self, part: &str) -> &'static str {
        match part {
            "where" => self.at,
            "how" => self.how,
            "check" => self.check,
            "after" => self.after,
            "after_when" => self.after_when,
            "tests" => self.tests,
            "waits" => self.waits,
            "crew_split" => self.crew.split,
            "crew_back" => self.crew.back,
            "crew_review" => self.crew.review,
            "push" => self.push,
            "install" => self.install,
            "check_first" => if self.check_first { "before" } else { "finished" },
            _ => "",
        }
    }

    /// Part `part` set to choice `key` when it's one of the part's choices (desk/hub/landing/answer.rs reads a saved
    /// answer back so); else left as it is.
    pub(crate) fn set_named(&mut self, part: &str, key: &str) {
        if let Some(k) = PARTS.iter().find(|p| p.key == part).and_then(|p| p.choices.iter().find(|c| c.key == key)).map(|c| c.key) {
            self.set(part, k);
        }
    }

    fn set(&mut self, part: &str, key: &'static str) {
        match part {
            "where" => self.at = key,
            "how" => self.how = key,
            "check" => self.check = key,
            "after" => self.after = key,
            "after_when" => self.after_when = key,
            "tests" => self.tests = key,
            "waits" => self.waits = key,
            "crew_split" => self.crew.split = key,
            "crew_back" => self.crew.back = key,
            "crew_review" => self.crew.review = key,
            // Named, never a catch-all (#1273): a part added to PARTS but not here must not land in push.
            "push" => self.push = key,
            "install" => self.install = key,
            "check_first" => self.check_first = key == "before",
            _ => {}
        }
    }

    pub fn to_json(&self) -> Value {
        // The app's own steps by the updater's words; a batch's own steps after them (#1337), its last under
        // "installing" only where the app's Install isn't.
        let mut names: Map<String, Value> = APP_STEPS.iter().filter_map(|(_, _, word)| self.app_step_name(word).map(|n| (word.to_string(), json!(n)))).collect();
        if self.queues_steps() {
            for (k, v) in self.queued_names() {
                names.entry(k).or_insert(v);
            }
        }
        json!({ "where": self.at, "how": self.how, "check": self.check, "after": self.after, "after_when": self.after_when, "push": self.push, "tests": self.tests, "waits": self.waits, "at_once": self.at_once, "install_wait": self.install_wait, "install": self.install,
            "crew_split": self.crew.split, "crew_at_once": self.crew.at_once, "crew_back": self.crew.back, "crew_review": self.crew.review, "crew_rounds": self.crew.rounds,
            "check_steps": self.check_steps, "after_steps": self.after_steps, "after_names": names, "ways": self.ways_json(), "way_default": self.way_default, "check_first": self.get("check_first") })
    }

    /// Whether after landing updates the app you're running (its built-in steps are among the steps).
    pub fn updates_app(&self) -> bool {
        self.after == "command" && self.after_steps.iter().any(|s| app_step(s))
    }

    /// Whether after landing's own steps wait, gathered, for Install now (#1264): picked, with steps to run. On the
    /// app's own source as on any Desk (#1337): they run in the batch, the app's build, install and restart after them.
    pub fn queues_steps(&self) -> bool {
        self.after_when == "queue" && !self.plain_after().is_empty()
    }

    /// The names the window gives a Desk whose steps wait for Install now (#1264), in their order: each step's,
    /// the last under "installing" (the button's "<name> now" and the group's "Waiting for <name>"); a last step
    /// with no name of its own is "Install", so the group reads Waiting to install.
    fn queued_names(&self) -> Map<String, Value> {
        let steps = self.plain_after();
        let mut out = Map::new();
        for (k, s) in steps.iter().enumerate() {
            let last = k + 1 == steps.len();
            let name = if named(s).is_some() { step_name(s).to_string() } else if last { "Install".to_string() } else { step_name(s).to_string() };
            out.insert(if last { "installing".to_string() } else { format!("step{}", k + 1) }, json!(name));
        }
        out
    }

    /// After landing's own commands, run as each item lands (the app's built-in steps left out: they run together
    /// later).
    pub fn plain_after(&self) -> Vec<String> {
        if self.after != "command" {
            return vec![];
        }
        self.after_steps.iter().filter(|s| !app_step(s)).cloned().collect()
    }

    /// The name of the built-in step the updater calls `word` ("building"), as this Desk names it.
    pub fn app_step_name(&self, word: &str) -> Option<String> {
        let run = APP_STEPS.iter().find(|(_, _, w)| *w == word)?.0;
        self.updates_app().then(|| self.after_steps.iter().find(|s| step_run(s) == run).map(|s| step_name(s).to_string())).flatten()
    }
}

/// The defaults for a project in `place` (part 7). Tests: every test for a new Desk; Cue's own source only what changed,
/// its check running the whole suite at landing (#780). An item waiting on another starts once that one has landed,
/// on every Desk (#808).
pub fn defaults(place: Place) -> Lands {
    const BASE: &str = crate::desk::ways::BASE_NAME;
    match place {
        Place::Cue => Lands { at: "copy", how: "squash", check: "command", after: "command", after_when: "each", push: "ask", tests: "changed", waits: "landed", at_once: AT_ONCE_DEFAULT, install_wait: INSTALL_WAIT_DEFAULT, install: "now", crew: Crew::default(), check_steps: vec![APP_CHECK.into()], after_steps: app_steps(), ways: vec![], way_name: BASE.into(), way_default: BASE.into(), check_first: false },
        Place::Repo => Lands { at: "copy", how: "squash", check: "none", after: "nothing", after_when: "each", push: "ask", tests: "all", waits: "landed", at_once: AT_ONCE_DEFAULT, install_wait: INSTALL_WAIT_DEFAULT, install: "now", crew: Crew::default(), check_steps: vec![], after_steps: vec![], ways: vec![], way_name: BASE.into(), way_default: BASE.into(), check_first: false },
        Place::NoRepo => Lands { at: "shared", how: "owner", check: "none", after: "nothing", after_when: "each", push: "ask", tests: "all", waits: "landed", at_once: AT_ONCE_DEFAULT, install_wait: INSTALL_WAIT_DEFAULT, install: "now", crew: Crew::default(), check_steps: vec![], after_steps: vec![], ways: vec![], way_name: BASE.into(), way_default: BASE.into(), check_first: false },
    }
}

/// The steps in `v` (a list of commands, or one per line), blank ones left out. None: not a list, or too many.
pub fn steps_in(v: &Value) -> Option<Vec<String>> {
    let all: Vec<String> = match v {
        Value::Array(a) => a.iter().map(|s| s.as_str().map(str::to_string)).collect::<Option<_>>()?,
        Value::String(s) => s.lines().map(str::to_string).collect(),
        _ => return None,
    };
    let out: Vec<String> = all.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    (out.len() <= STEPS_MAX).then_some(out)
}

/// How long one of your steps may run before it's stopped, unless its Desk changed it (One step may run, #1580).
pub const STEP_CAP: std::time::Duration = std::time::Duration::from_secs(limits::STEP_CAP.default as u64 * 60);

/// How long all of a check's or an after landing's steps may run together, so one item can't hold the landing line
/// for hours, unless its Desk changed it (All its steps may run, #1580).
pub const TOTAL_CAP: std::time::Duration = std::time::Duration::from_secs(limits::STEPS_CAP.default as u64 * 60);

thread_local! {
    /// The caps of the Desk whose steps run on this thread now (`caps_for`); None: STEP_CAP and TOTAL_CAP.
    static DESK_CAPS: std::cell::Cell<Option<(std::time::Duration, std::time::Duration)>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// Tests: a shorter cap for the steps run on this thread.
    pub static TEST_STEP_CAP: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
    /// Tests: a shorter cap for all the steps of one run on this thread.
    pub static TEST_TOTAL_CAP: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

/// Desk `desk`'s caps for the steps run on this thread until it's dropped (#1580): its One step may run and All its
/// steps may run.
pub(crate) struct CapsFor(Option<(std::time::Duration, std::time::Duration)>);

/// Desk `desk`'s caps (its limits) on the steps this thread runs while the answer is kept.
pub(crate) fn caps_for(desk: &str) -> CapsFor {
    let c = crate::config::load();
    let min = |l: &limits::Limit| std::time::Duration::from_secs(l.in_config(&c, desk) as u64 * 60);
    CapsFor(DESK_CAPS.with(|d| d.replace(Some((min(&limits::STEP_CAP), min(&limits::STEPS_CAP))))))
}

impl Drop for CapsFor {
    fn drop(&mut self) {
        let was = self.0.take();
        DESK_CAPS.with(|d| d.set(was));
    }
}

pub(crate) fn step_cap() -> std::time::Duration {
    #[cfg(test)]
    if let Some(cap) = TEST_STEP_CAP.with(|c| c.get()) {
        return cap;
    }
    DESK_CAPS.with(|d| d.get()).map_or(STEP_CAP, |(one, _)| one)
}

fn total_cap() -> std::time::Duration {
    #[cfg(test)]
    if let Some(cap) = TEST_TOTAL_CAP.with(|c| c.get()) {
        return cap;
    }
    DESK_CAPS.with(|d| d.get()).map_or(TOTAL_CAP, |(_, all)| all)
}

/// "15 minutes", "2s": how long a cap is, in words.
pub(crate) fn cap_words(cap: std::time::Duration) -> String {
    match cap.as_secs() {
        s if s >= 60 && s % 60 == 0 => format!("{} minute{}", s / 60, if s == 60 { "" } else { "s" }),
        s if s > 0 && cap.subsec_millis() == 0 => format!("{s}s"),
        _ => format!("{}ms", cap.as_millis()),
    }
}

/// The step of yours that stopped the rest: `why` it did ("failed", "took over 15 minutes and was stopped") and the
/// end of what it said; `cmd` what it ran, and `at` its place in the steps run (those before it passed, #1127).
#[derive(Debug, Default)]
pub struct StepFailed {
    pub step: String,
    pub why: String,
    pub said: String,
    pub cmd: String,
    pub at: usize,
}

/// Why `steps` can't be saved as your own steps: one pushes. A push always asks you first (desk/lands.rs `push`), so it never
/// goes in through steps.
pub fn refused_steps(steps: &[String]) -> Result<(), String> {
    if steps.iter().any(|s| pushes(s)) {
        return Err("Steps can't push; a push always asks you first".into());
    }
    Ok(())
}

/// Whether command line `step` runs a git push (`git push`, `git -C web push origin main`, after a `;` or `&&`).
fn pushes(step: &str) -> bool {
    let lower = step.to_ascii_lowercase();
    lower.split(|c: char| matches!(c, ';' | '&' | '|' | '\n' | '(' | ')' | '`')).any(|cmd| {
        let words: Vec<&str> = cmd.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'')).collect();
        words.iter().position(|w| *w == "git" || w.ends_with("/git")).is_some_and(|g| words[g + 1..].contains(&"push"))
    })
}

/// The shell your steps run with: your login shell, as in your terminal. Started from the Finder, Cue's own PATH is
/// short (no npm, no node); the login shell's is yours.
pub(crate) fn login_shell() -> String {
    std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/zsh".into())
}

/// `steps` run in order in `dir`, each with your login shell (`$SHELL -lc`) in a process group of its own and at most
/// STEP_CAP, all of them together at most TOTAL_CAP (past either the group is killed), stopping at the first that
/// fails. A step done only when all it started that still hold its output are, so one left running in the background
/// counts toward the time. Takes as long as the steps do: never with a lock held.
pub fn run_steps(dir: &str, steps: &[String]) -> Result<(), StepFailed> {
    run_steps_seen(dir, steps, &|_| {})
}

/// `run_steps`, with `seen` told each step as it begins (the item's row says which runs, now_line.rs).
pub fn run_steps_seen(dir: &str, steps: &[String], seen: &dyn Fn(&str)) -> Result<(), StepFailed> {
    run_steps_env(dir, steps, seen, &[])
}

/// `run_steps_seen`, each step with `env` set too.
pub(crate) fn run_steps_env(dir: &str, steps: &[String], seen: &dyn Fn(&str), env: &[(&str, &str)]) -> Result<(), StepFailed> {
    let (cap, total) = (step_cap(), total_cap());
    let until = std::time::Instant::now() + total;
    for (at, step) in steps.iter().enumerate() {
        seen(step);
        let fail = |why: String, said: String| StepFailed { step: step_name(step).to_string(), why, said, cmd: step_run(step).to_string(), at };
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(fail(format!("didn't start: your steps took over {} in all", cap_words(total)), String::new()));
        }
        let this = cap.min(left);
        let mut cmd = std::process::Command::new(login_shell());
        cmd.arg("-lc").arg(step_run(step)).current_dir(dir).envs(env.iter().copied());
        match crate::terminal::focus::capped_group(&mut cmd, this) {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
                let lines: Vec<&str> = said.lines().collect();
                return Err(fail("failed".into(), lines[lines.len().saturating_sub(40)..].join("\n")));
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
                let why = if this < cap { format!("was stopped: your steps took over {} in all", cap_words(total)) } else { format!("took over {} and was stopped", cap_words(cap)) };
                return Err(fail(why, String::new()));
            }
            Err(e) => return Err(fail("failed".into(), format!("couldn't run it: {e}"))),
        }
    }
    Ok(())
}

/// Whether how-it-lands choice `how` opens a pull request per item: "A pull request", one merged when its checks pass
/// (#1893), or "GitHub's merge queue" (a pull request that joins the queue, #1541).
pub fn by_pr(how: &str) -> bool {
    matches!(how, "pr" | "pr_auto" | "merge_queue")
}

/// Whether choice `key` of part `part` can be picked in `place`: Err says why not, in plain words.
pub fn allowed(part: &str, key: &str, place: Place) -> Result<&'static str, &'static str> {
    let ch = PARTS.iter().find(|p| p.key == part).and_then(|p| p.choices.iter().find(|c| c.key == key)).ok_or("not a choice")?;
    if !ch.ready {
        return Err(NOT_YET);
    }
    match (part, key, place) {
        ("where", "copy" | "branch", Place::NoRepo) | ("how", "squash" | "merge" | "pr" | "pr_auto" | "merge_queue", Place::NoRepo) => Err("needs a git repository"),
        // Only Cue's own source has a full test run to wait for (desk/hub/landing/full_run.rs).
        ("install", "passed", Place::Repo | Place::NoRepo) => Err("only Cue's own project has a full test run"),
        _ => Ok(ch.key),
    }
}

/// Project `project`'s setting in config `c`, for its folder in `place`: what you saved where it can still be
/// picked, the defaults for the rest.
pub fn of_in(c: &Value, project: &str, place: Place) -> Lands {
    let mut l = defaults(place);
    if let Some(s) = stored(c, project) {
        read_saved(&mut l, s, place);
    }
    settle_steps(&mut l, place);
    settle_ways(&mut l, place);
    l
}

/// `of_in`'s saved setting `s` read into `l`: each choice that can still be picked in `place`, its numbers, its steps
/// and its other ways to land.
pub(super) fn read_saved(l: &mut Lands, s: &Value, place: Place) {
    for p in PARTS {
        if let Some(k) = s.get(p.key).and_then(Value::as_str).and_then(|k| allowed(p.key, k, place).ok()) {
            l.set(p.key, k);
        }
    }
    // A "Working at once" saved by a build that had it as a setting of its own (#798): read as this Mac's number,
    // unless one is saved; the next save keeps only that.
    let old = s.get(OLD_WORKING).and_then(Value::as_str).and_then(|w| w.parse::<u64>().ok());
    if let Some(n) = s.get("at_once").and_then(Value::as_u64).or(old).filter(|n| (AT_ONCE.0 as u64..=AT_ONCE.1 as u64).contains(n)) {
        l.at_once = n as u32;
    }
    if let Some(n) = s.get(wait::KEY).and_then(wait::minutes) {
        l.install_wait = n;
    }
    if let Some(n) = s.get("crew_at_once").and_then(|v| crew_number("crew_at_once", v)) {
        l.crew.at_once = n;
    }
    if let Some(n) = s.get("crew_rounds").and_then(|v| crew_number("crew_rounds", v)) {
        l.crew.rounds = n;
    }
    // The check's steps as saved; none saved, the defaults' (the window's check on the app's own source).
    if let Some(steps) = s.get("check_steps").and_then(steps_in) {
        l.check_steps = steps;
    }
    // After landing's steps as saved; none saved, the defaults' (the app's built-in steps on its own source).
    if let Some(steps) = s.get("after_steps").and_then(steps_in) {
        l.after_steps = steps;
    }
    // Saved before after landing was steps: "install" is the app's built-in steps.
    if s.get("after").and_then(Value::as_str) == Some(OLD_INSTALL) && place == Place::Cue {
        (l.after, l.after_steps) = ("command", app_steps());
    }
    // The app's built-in steps where they can't be: as if not there.
    if refused_app_steps(&l.after_steps, place).is_err() {
        l.after_steps.retain(|s| !app_step(s));
    }
    // Its other ways to land, and which is the default (desk/ways.rs).
    (l.ways, l.way_name, l.way_default) = crate::desk::ways::read(s, place);
    // When you check on its own way (#1483): saved as `way_check_first`, never as the part's key.
    l.check_first = crate::desk::ways::base_check_first(s);
}

/// `of_in`'s steps made to fit their choice: your own steps with none kept are as if not picked, and a choice that
/// isn't your own steps keeps none.
pub(super) fn settle_steps(l: &mut Lands, place: Place) {
    // Your own steps with none saved: as if not picked.
    if l.check == "command" && l.check_steps.is_empty() {
        (l.check, l.check_steps) = (defaults(place).check, defaults(place).check_steps);
    }
    // No check: no steps kept with it.
    if l.check != "command" {
        l.check_steps.clear();
    }
    if l.after == "command" && l.after_steps.is_empty() {
        (l.after, l.after_steps) = (defaults(place).after, defaults(place).after_steps);
    }
    // Nothing after landing: no steps kept with it.
    if l.after != "command" {
        l.after_steps.clear();
    }
}

/// `of_in`'s where and how made to fit each other: a way to land that can't work where its items are is the default.
pub(super) fn settle_ways(l: &mut Lands, place: Place) {
    // You commit: there's no copy for it to land from.
    if l.how == "owner" {
        l.at = "shared";
    }
    // Merge: its commits are on a branch of its own (a copy or a branch); in the shared folder there are none.
    if l.how == "merge" && l.at == "shared" {
        l.how = defaults(place).how;
    }
    // A pull request: its branch is the item's own (a copy's, or one in the project's own folder, #1540), so there's
    // none in the shared folder.
    if by_pr(l.how) && l.at == "shared" {
        l.how = defaults(place).how;
    }
    // GitHub's merge queue (#1541): GitHub tests and merges it, so nothing runs on this Mac after it, and no check runs
    // here before it either, but Cue's own at DONE on its own source (code_first.rs); lands_kept.rs says so. Their steps
    // stay as saved (Settings shows them, and they run again once you pick another way), an item's answer has none.
    if l.how == "merge_queue" {
        l.after = "nothing";
        if place != Place::Cue {
            l.check = "none";
        }
    }
    // Before it lands waits only on an item's own copy (#2109): elsewhere once it's finished, as lands_kept.rs says.
    try_where::settle(l);
}

/// What Desk `project`'s sessions test (#780), its items working in `folder` (`cue`: a copy of Cue's own source, as
/// noted when it was made, so its default is Cue's whether or not the folder was looked at yet): from the store's
/// lock too (config is held in memory).
pub fn tests_of(project: &str, folder: &str, cue: bool) -> &'static str {
    of_in(&crate::config::load(), project, if cue { Place::Cue } else { place_of(folder) }).tests
}

/// What you saved for `project` in config `c` (None: never set).
/// The key, among a project's settings, of the machine its full run goes on (Cue's own project only).
const FULL_RUN_ON: &str = "full_run_on";

/// The machine (as Cue names it) every test of `project` runs on after landing; "": this machine
/// (desk/hub/landing/full_run.rs).
pub(crate) fn full_run_on(project: &str) -> String {
    stored(&crate::config::load(), project).and_then(|s| s.get(FULL_RUN_ON)).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// Whether Desk `project` installs its landed items right away (#1731, Install: Right away, the default), not once the
/// full test run passed them. Read as Cue's own source has it: only there is there a full run to wait for.
pub(crate) fn installs_right_away(project: &str) -> bool {
    of_in(&crate::config::load(), project, Place::Cue).install == "now"
}

/// The branch a Desk's finished work goes on instead of main (#1190): "" for main. Kept with how work lands, apart
/// from the six parts.
const ONTO: &str = "onto";

/// `project`'s branch for finished work ("" for main), as saved.
pub fn onto_of(project: &str) -> String {
    stored(&crate::config::load(), project).and_then(|s| s.get(ONTO)).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// The names a repository's main line goes by, in the order looked for. The only place they're written: landing
/// (desk/hub/landing/) asks the repository which it has (`main_line::main_ref`) and never names one itself (#1334).
pub(crate) const MAIN_NAMES: [&str; 2] = ["main", "master"];

/// `name` as a branch finished work can go on (#1190): git takes it (`git check-ref-format --branch`), it isn't the
/// main line, and it isn't one of Cue's own item branches (`desk/…`). The name trimmed ("" for main), or why not.
pub fn onto_ok(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(String::new());
    }
    if MAIN_NAMES.contains(&name) {
        return Err(format!("\"{name}\" is the main line: pick main instead"));
    }
    if name.starts_with("desk/") || name.starts_with("held/") {
        return Err(format!("\"{name}\": names starting with desk/ are Cue's own, pick another"));
    }
    let ok = !name.starts_with('-') && std::process::Command::new("git").args(["check-ref-format", "--branch", name]).stdin(std::process::Stdio::null()).output().is_ok_and(|o| o.status.success());
    if !ok {
        return Err(format!("\"{name}\" isn't a name git takes for a branch"));
    }
    Ok(name.to_string())
}

pub(crate) fn stored<'c>(c: &'c Value, project: &str) -> Option<&'c Value> {
    c.pointer("/project/lands").and_then(|m| m.get(project))
}

/// How work lands for `project`, its items working in `folder` (a session's on this Mac, or a repository): as the
/// Desk shows it, so the engine and the window never disagree. "" when the folder isn't known here (another machine).
/// The first time `folder` is asked about it waits a moment for its lookup: call with no lock held (under the store's
/// lock, `lands_known`).
pub fn lands_of(project: &str, folder: &str) -> Lands {
    crate::logs::repos::first_look(folder);
    lands_known(project, folder)
}

/// How work lands for `project` whose folder was just found on disk to be the running app's own source (`Place::Cue`),
/// whatever the folder's facts, looked at earlier, say. Reads no folder: safe with any lock held.
pub fn app_source_lands(project: &str) -> Lands {
    of_in(&crate::config::load(), project, Place::Cue)
}

/// `lands_of` from what's known of `folder` now, never waiting: for code that holds the store's lock.
pub fn lands_known(project: &str, folder: &str) -> Lands {
    of_in(&crate::config::load(), project, place_of(folder))
}

/// What runs before an item of a project lands.
#[derive(Debug, PartialEq)]
pub enum Check {
    /// Your own steps, in order.
    Steps(Vec<String>),
    /// The repository's own check, where it has one (Cue's); any other lands "not checked".
    Repo,
    /// Nothing: you picked None, and it lands "not checked".
    Off,
}

/// The check a landing of `project` in `repo` runs for an item on `way` (desk/ways.rs; "": the Desk's default way).
pub fn check_of_way(project: &str, repo: &str, way: &str) -> Check {
    crate::logs::repos::first_look(repo);
    check_in_way(&crate::config::load(), project, place_of(repo), way)
}

/// `check_of_way`, read from config `c`. The Desk's own way checks as `check_in` says. Another way runs its steps
/// before landing; with none it lands "not checked", never the repository's own check.
pub(crate) fn check_in_way(c: &Value, project: &str, place: Place, way: &str) -> Check {
    let l = of_in(c, project, place);
    if l.way_named(way) == l.way_name {
        return check_in(c, project, place);
    }
    match l.for_way(way) {
        w if w.check == "command" => Check::Steps(w.check_steps),
        _ => Check::Off,
    }
}

/// `lands_of` as an item on `way` lands by it (desk/ways.rs `Lands::for_way`).
pub fn lands_of_way(project: &str, folder: &str, way: &str) -> Lands {
    lands_of(project, folder).for_way(way)
}

/// `check_of`, read from config `c`. None turns the check off only when you picked it: not picked, the repository's own
/// runs where it has one, and any other lands "not checked" all the same, as the default says.
fn check_in(c: &Value, project: &str, place: Place) -> Check {
    let l = of_in(c, project, place);
    let picked_none = stored(c, project).and_then(|s| s.get("check")).and_then(Value::as_str) == Some("none");
    match l.check {
        "command" => Check::Steps(l.check_steps),
        // GitHub's merge queue (#1541): GitHub tests it, nothing does here (settle_ways).
        "none" if picked_none || l.how == "merge_queue" => Check::Off,
        _ => Check::Repo,
    }
}

/// What `folder` (on this Mac) is. Read from what Cue already knows of the folder (logs/repos.rs, never a wait, so
/// never the disk under the store's lock): a folder not looked at yet counts as a repository until it is. Call
/// `repos::first_look` first to wait for it.
pub fn place_of(folder: &str) -> Place {
    if folder.is_empty() {
        return Place::Repo;
    }
    match crate::logs::repos::facts(folder) {
        Some(f) if f.cue => Place::Cue,
        Some(f) if f.top.is_none() => Place::NoRepo,
        _ => Place::Repo,
    }
}

/// The short words for each choice in a Desk's header ("Lands: own copy, checked, one commit").
fn short(part: &str, key: &str) -> String {
    match (part, key) {
        ("check", "none") => "not checked".into(),
        ("check", _) => "checked".into(),
        _ => choice_said(part, key),
    }
}

/// What a Desk on `project` (its folder `folder`) shows of it (desk/hub/core/desk.rs desk_view): the setting now, its words for
/// the header and Settings' rows (Ask me before read under `asks_project`, the folder's project; `here` where it is:
/// ", here on this Mac"), the parts with what can be picked (and why not), and why when the folder decides it.
pub fn desk_view(project: &str, folder: &str, asks_project: &str, here: &str) -> Value {
    let place = place_of(folder);
    let l = of_in(&crate::config::load(), project, place);
    let summary = format!("{}, {}, {}", short("where", l.at), short("check", l.check), short("how", l.how));
    let asks = crate::desk::one_way::kinds(asks_project);
    // Its branch for finished work (#1190) with the rest of the setting: "" for main.
    let mut set = l.to_json();
    set[ONTO] = json!(onto_of(project));
    // Its limits (#1551), each its saved number or the default.
    for (k, v) in limits::values_in(&crate::config::load(), project) {
        set[k] = v;
    }
    let parts: Vec<Value> = PARTS.iter().map(|p| part_json(p, place, l.get(p.key))).collect();
    json!({
        "project": project, "place": place.key(), "set": set, "summary": summary, "parts": parts,
        // Its ways to land where the window reads them (#954, #1504: only in `set`, Settings showed the Desk's own way
        // as "Once it's finished" whatever was saved, so picking that saved nothing).
        "ways": l.ways_json(), "way_default": l.way_default,
        // Settings' rows that show saved choices again, in the same table's words (#1335): Who commits crew work, and
        // Deploy it among Once it's on main's choices.
        "crew_commit": part_json(&CREW_COMMIT, place, ""), "deploy": { "key": DEPLOY.key, "label": DEPLOY.label, "help": DEPLOY.help },
        // The three plain lines Settings shows (#1258, desk/plain.rs).
        "lines": crate::desk::plain::lines(&l, &onto_of(project), &asks),
        // Settings' five rows (#1263): what each is about and its answer, Change opening its choices.
        "qa": crate::desk::plain::answers(&l, &onto_of(project), &asks, here).into_iter().map(|(k, q, a)| json!({ "key": k, "q": q, "a": a })).collect::<Vec<_>>(),
        "at_once": { "min": AT_ONCE.0, "max": AT_ONCE.1 },
        "install_wait": { "min": INSTALL_WAIT.0, "max": INSTALL_WAIT.1 },
        "limits": limits::view(),
        "crew_at_once": { "min": CREW_AT_ONCE.0, "max": CREW_AT_ONCE.1 },
        "crew_rounds": { "min": CREW_ROUNDS.0, "max": CREW_ROUNDS.1 },
        "why": if place == Place::NoRepo { NO_REPO_WHY } else { "" },
        // A saved choice that can't run here (#1336): one line each, what you saved, what runs instead and why.
        "kept": kept_off(&crate::config::load(), project, place),
        // Lead hands work off (#1864, desk/hub/lead/lead_guard.rs): on unless you turned it off.
        "lead_hands_off": crate::desk::hub::lead::lead_guard::hands_off(project),
    })
}

/// Part `p` as Settings draws it (`desk_view`): its words from the one table, each choice with whether it can be
/// picked in `place` and why not, and the choice saved now (`now`).
fn part_json(p: &Part, place: Place, now: &str) -> Value {
    let choices: Vec<Value> = p
        .choices
        .iter()
        .map(|c| {
            // Who commits crew work is Review's choices again: what can be picked is Review's to say.
            let why = if p.key == CREW_COMMIT.key { "" } else { allowed(p.key, c.key, place).err().unwrap_or("") };
            let mut v = json!({ "key": c.key, "label": c.label, "help": c.help, "hint": c.hint, "ok": why.is_empty(), "why": why });
            if p.key == "check_first" {
                try_where::choice_json(&mut v);
            }
            v
        })
        .collect();
    json!({ "key": p.key, "label": p.label, "ask": p.ask, "choices": choices, "now": now })
}

/// Project `project`'s setting saved from `value` (each part's key, and `at_once`), for its folder in `place`. A choice
/// that can't be picked there is refused, saying why. Returns the setting as it holds now.
pub fn save(project: &str, place: Place, value: &Value) -> Result<Lands, String> {
    if project.trim().is_empty() {
        return Err("no project".into());
    }
    let mut out = chosen_to_save(value, place)?;
    steps_to_save(value, place, &mut out)?;
    refused_pairs(&out)?;
    // Its branch for finished work (#1190): checked as a branch name; only with each item in its own copy, landed by Cue
    // or by a pull request onto that branch (#1540).
    let onto = match value.get(ONTO) {
        Some(v) => Some(onto_ok(v.as_str().ok_or("the branch is a name")?)?),
        None => None,
    };
    if onto.as_deref().is_some_and(|o| !o.is_empty()) {
        let part = |k: &str| out.get(k).and_then(Value::as_str).unwrap_or("");
        if !matches!(part("where"), "" | "copy") {
            return Err("Another branch needs each item in its own copy".into());
        }
        if part("how") == "owner" {
            return Err("Another branch needs Cue to commit the work: I commit it doesn't".into());
        }
    }
    // Its limits as given (#1551), each in its range.
    limits::to_save(value, None, &mut out)?;
    // Its other ways to land (desk/ways.rs): as given, else kept as they're saved.
    for (key, kept) in crate::desk::ways::to_save(value, stored(&crate::config::load(), project), place)? {
        out.insert(key.into(), kept);
    }
    // Before it lands only where an item can wait for you (#2109).
    try_where::refused(&out, stored(&crate::config::load(), project), place)?;
    crate::config::update("project.lands", |c| {
        let mut map = c.pointer("/project/lands").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        // Where its full run goes isn't on the screen: kept as it is unless given.
        if let Some(on) = value.get(FULL_RUN_ON).or_else(|| map.get(project).and_then(|s| s.get(FULL_RUN_ON))).and_then(Value::as_str).map(str::trim).filter(|o| !o.is_empty()) {
            out.insert(FULL_RUN_ON.into(), json!(on));
        }
        // Its install wait (#1550): as given, else kept as saved, so a save from the lead or an older window keeps it.
        if !out.contains_key(wait::KEY) {
            if let Some(n) = map.get(project).and_then(|s| s.get(wait::KEY)).and_then(wait::minutes) {
                out.insert(wait::KEY.into(), json!(n));
            }
        }
        // Its limits (#1551): as given (checked above), else kept as saved.
        _ = limits::to_save(&Value::Null, map.get(project), &mut out);
        // Its branch for finished work: as given ("" is main), else kept as saved.
        let onto = onto.clone().or_else(|| map.get(project).and_then(|s| s.get(ONTO)).and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
        if !onto.is_empty() {
            out.insert(ONTO.into(), json!(onto));
        }
        map[project] = Value::Object(out);
        Some(map)
    })?;
    Ok(of_in(&crate::config::load(), project, place))
}

/// `save`'s choices and numbers from `value`: each part's choice that can be picked in `place`, and each number in its
/// range; the first that can't be saved says why.
fn chosen_to_save(value: &Value, place: Place) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    // When you check is saved with the ways (desk/ways.rs `to_save`), as `way_check_first`.
    for p in PARTS.iter().filter(|p| p.key != "check_first") {
        let Some(k) = value.get(p.key).and_then(Value::as_str) else { continue };
        let k = allowed(p.key, k, place).map_err(|why| format!("{}: {k} can't be picked ({why})", p.label))?;
        out.insert(p.key.into(), json!(k));
    }
    if let Some(n) = value.get("at_once") {
        let n = n.as_u64().filter(|n| (AT_ONCE.0 as u64..=AT_ONCE.1 as u64).contains(n)).ok_or(format!("Items at once is {} to {}", AT_ONCE.0, AT_ONCE.1))?;
        out.insert("at_once".into(), json!(n));
    }
    if let Some(v) = value.get(wait::KEY) {
        let n = wait::minutes(v).ok_or(format!("Install after is {} to {} minutes", INSTALL_WAIT.0, INSTALL_WAIT.1))?;
        out.insert(wait::KEY.into(), json!(n));
    }
    for (key, label, (lo, hi)) in CREW_NUMBERS {
        if let Some(v) = value.get(key) {
            let n = crew_number(key, v).ok_or(format!("{label} is {lo} to {hi}"))?;
            out.insert(key.into(), json!(n));
        }
    }
    Ok(out)
}

/// `save`'s check and after-landing steps from `value`, put in `out` where their choice is your own steps; steps that
/// can't run there are refused, saying why.
fn steps_to_save(value: &Value, place: Place, out: &mut Map<String, Value>) -> Result<(), String> {
    for (part, key, label) in [("check", "check_steps", "Check before landing"), ("after", "after_steps", "After landing")] {
        let steps = match value.get(key) {
            Some(v) => steps_in(v).ok_or(format!("{label}: at most {STEPS_MAX} steps"))?,
            None => vec![],
        };
        refused_steps(&steps).map_err(|why| format!("{label}: {why}"))?;
        if part == "after" {
            refused_app_steps(&steps, place).map_err(|why| format!("{label}: {why}"))?;
        } else if steps.iter().any(|s| app_step(s)) {
            return Err(format!("{label}: the app's own build, install and restart go after landing"));
        }
        if out.get(part).and_then(Value::as_str) == Some("command") {
            if steps.is_empty() {
                return Err(format!("{label}: give at least one step"));
            }
            out.insert(key.into(), json!(steps));
        }
    }
    Ok(())
}

/// `save`'s where and how in `out` that can't go together: refused, saying why.
fn refused_pairs(out: &Map<String, Value>) -> Result<(), String> {
    if out.get("how").and_then(Value::as_str) == Some("owner") && out.get("where").and_then(Value::as_str).is_some_and(|w| w != "shared") {
        return Err("You commit works only in the shared folder".into());
    }
    if out.get("how").and_then(Value::as_str).is_some_and(by_pr) && out.get("where").and_then(Value::as_str) == Some("shared") {
        return Err("A pull request needs each item in its own copy or on a branch".into());
    }
    if out.get("how").and_then(Value::as_str) == Some("merge") && out.get("where").and_then(Value::as_str) == Some("shared") {
        return Err("Merge needs each item in its own copy or on a branch".into());
    }
    Ok(())
}

#[path = "lands_kept.rs"]
mod kept;
pub use kept::kept_off;

#[path = "lands_lead.rs"]
mod lead;
pub use lead::{lead_line, limit_about, propose};

/// `project.lands` as it's saved: project → its parts (known keys, known choices, a number in range).
pub fn checked(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("how work lands must be project: {parts}")?;
    let mut out = Map::new();
    for (project, set) in map {
        let set = set.as_object().ok_or("a project's setting is its parts")?;
        let mut keep = Map::new();
        for (k, v) in set {
            let ok = match k.as_str() {
                "check_steps" | "after_steps" => {
                    let steps = steps_in(v).ok_or(format!("{k}: at most {STEPS_MAX} steps"))?;
                    refused_steps(&steps)?;
                    true
                }
                "ways" => {
                    crate::desk::ways::checked(v)?;
                    true
                }
                "way_name" => {
                    crate::desk::ways::checked_name(v)?;
                    true
                }
                "way_default" => v.is_string(),
                crate::desk::ways::BASE_CHECK_FIRST => v.is_boolean(),
                "full_run_on" => v.is_string(),
                ONTO => v.as_str().is_some_and(|o| onto_ok(o).is_ok()),
                OLD_WORKING => v.is_string(),
                "at_once" => v.as_u64().is_some_and(|n| (AT_ONCE.0 as u64..=AT_ONCE.1 as u64).contains(&n)),
                wait::KEY => wait::minutes(v).is_some(),
                k if limits::by_key(k).is_some() => limits::by_key(k).and_then(|l| l.read(v)).is_some(),
                "crew_at_once" | "crew_rounds" => crew_number(k, v).is_some(),
                // Saved before after landing was steps: kept, and read as the app's built-in steps.
                "after" if v.as_str() == Some(OLD_INSTALL) => true,
                "check" if v.as_str() == Some(OLD_APP_CHECK) => true,
                part => PARTS.iter().find(|p| p.key == part).is_some_and(|p| p.choices.iter().any(|c| Some(c.key) == v.as_str())),
            };
            if !ok {
                return Err(format!("{k}: {v} isn't a choice"));
            }
            keep.insert(k.clone(), v.clone());
        }
        out.insert(project.clone(), Value::Object(keep));
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
#[path = "lands_tests.rs"]
mod tests;
