//! Every Desk setting's choices paired with every other setting's, each pair in at least one Desk that takes an item
//! from its DONE to closed (#2100). The Desks are made here, not written out: `columns` names each setting and its
//! choices (How work lands' own come straight from `lands::PARTS`), `cant` names the choices that can't go together
//! and why, and `rows` picks as few Desks as hold every pair left. `story` then works out from a Desk's choices what
//! should happen and checks that it did, reading the Desk as you'd see it after each step.
//!
//! A setting or choice added later without a place here fails `every_setting_and_choice_has_a_column`.

use super::super::team::git;
use super::github;
use super::rig::{Day, Road, Setup, CHECK, DEPLOY};
use crate::desk::lands::{limits, PARTS};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// A setting, as the table names it, and its choices.
type Column = (&'static str, Vec<&'static str>);
/// One Desk: a choice (its place in the column) for each column.
type Row = Vec<usize>;

/// Settings with choices that aren't among How work lands' parts.
const OTHERS: &[(&str, &[&str])] = &[
    ("onto", &["main", "another branch"]),
    ("remote", &["none", "origin"]),
    ("at once", &["1", "3"]),
    ("ways", &["its own", "a second as default"]),
    ("ask me before", &["nothing", "a push to main", "all of them", "all but what can be rebuilt"]),
    ("away", &["off", "on"]),
    ("lead hands work off", &["on", "off"]),
    ("limits", &["as they come", "lowest", "highest"]),
    ("crew numbers", &["as they come", "highest"]),
    ("lead", &["claude", "codex", "pi"]),
];

/// Choices that aren't in the pairs at all, and where they're tested instead.
const ELSEWHERE: &[(&str, &str, &str)] = &[
    ("install", "passed", "only on Cue's own source, which alone has a full run to wait for: desk_install_passed.rs"),
];

fn columns() -> Vec<Column> {
    let parts = PARTS.iter().map(|p| {
        let left = |k: &str| !ELSEWHERE.iter().any(|(part, key, _)| *part == p.key && *key == k);
        (p.key, p.choices.iter().map(|c| c.key).filter(|k| left(k)).collect())
    });
    parts.chain(OTHERS.iter().map(|(k, cs)| (*k, cs.to_vec()))).collect()
}

/// Why choice `a` of one setting can't go with choice `b` of another, for a pair Settings itself refuses or that has
/// nothing to do; None when they go together.
fn cant(a: (&str, &str), b: (&str, &str)) -> Option<&'static str> {
    let by_pr = |h: &str| crate::desk::lands::by_pr(h);
    match (a, b) {
        (("where", w), ("how", "owner")) if w != "shared" => Some("I commit it works only in the shared folder"),
        (("where", "shared"), ("how", h)) if by_pr(h) => Some("a pull request needs a copy or a branch"),
        (("where", "shared"), ("how", "merge")) => Some("a merge needs a copy or a branch"),
        (("where", w), ("onto", "another branch")) if w != "copy" => Some("another branch needs each item in its own copy"),
        (("how", "owner"), ("onto", "another branch")) => Some("another branch needs Cue to commit"),
        (("how", h), ("remote", "none")) if by_pr(h) => Some("a pull request needs a remote (desk_pr.rs has the item that says so)"),
        (("where", w), ("check_first", "before")) if w != "copy" => Some("before it lands needs each item in its own copy"),
        (("how", "owner"), ("check_first", "before")) => Some("the same: I commit it is always in the shared folder"),
        _ => None,
    }
}

/// Whether choice `b` of another setting switches setting `key` off, so a Desk with both shows nothing about `key`.
fn off(key: &str, b: (&str, &str)) -> bool {
    let steps = matches!(key, "check" | "after" | "after_when");
    match b {
        ("how", "owner" | "merge_queue") if steps => true,
        ("ways", "a second as default") => steps || key == "check_first",
        ("after", "nothing") => key == "after_when",
        ("how", h) => key == "push" && (h == "owner" || crate::desk::lands::by_pr(h)),
        ("remote", "none") => key == "push",
        _ => false,
    }
}

fn clash(cols: &[Column], (i, a): (usize, usize), (j, b): (usize, usize)) -> Option<&'static str> {
    let (x, y) = ((cols[i].0, cols[i].1[a]), (cols[j].0, cols[j].1[b]));
    cant(x, y).or_else(|| cant(y, x))
}

/// The pairs that can go together: ((column, choice), (column, choice)), the first column before the second.
fn pairs(cols: &[Column]) -> BTreeSet<((usize, usize), (usize, usize))> {
    let mut out = BTreeSet::new();
    for i in 0..cols.len() {
        for j in i + 1..cols.len() {
            for a in 0..cols[i].1.len() {
                for b in 0..cols[j].1.len() {
                    if clash(cols, (i, a), (j, b)).is_none() {
                        out.insert(((i, a), (j, b)));
                    }
                }
            }
        }
    }
    out
}

/// Whether pair (`i`, `j`) of a Desk really shows there: no third setting's choice `(k, c)` switches either off.
fn shows(cols: &[Column], i: usize, j: usize, (k, c): (usize, usize)) -> bool {
    k == i || k == j || !(off(cols[i].0, (cols[k].0, cols[k].1[c])) || off(cols[j].0, (cols[k].0, cols[k].1[c])))
}

/// The pairs row `r` holds, each showing there.
fn held<'a>(cols: &'a [Column], r: &'a Row) -> impl Iterator<Item = ((usize, usize), (usize, usize))> + 'a {
    let all = (0..r.len()).flat_map(move |i| (i + 1..r.len()).map(move |j| (i, j)));
    all.filter(move |(i, j)| r.iter().enumerate().all(|(k, c)| shows(cols, *i, *j, (k, *c)))).map(move |(i, j)| ((i, r[i]), (j, r[j])))
}

/// As few Desks as hold every pair, the same each time: each begins with a pair not held yet, then takes for each
/// other setting the choice that goes with the rest and holds the most new pairs.
fn rows(cols: &[Column]) -> Vec<Row> {
    let mut left = pairs(cols);
    let mut out: Vec<Row> = Vec::new();
    while let Some(&((i, a), (j, b))) = left.iter().next() {
        let mut r: Vec<Option<usize>> = vec![None; cols.len()];
        (r[i], r[j]) = (Some(a), Some(b));
        assert!(fill(cols, &left, (i, j), &mut r, out.len()), "no Desk holds {} {} with {} {}", cols[i].0, cols[i].1[a], cols[j].0, cols[j].1[b]);
        let row: Row = r.into_iter().map(Option::unwrap).collect();
        for p in held(cols, &row) {
            left.remove(&p);
        }
        out.push(row);
    }
    out
}

/// The settings of `r` still open filled in around its first pair `seed`, which has to show, those with the fewest
/// choices left to them first; false when none fits.
fn fill(cols: &[Column], left: &BTreeSet<((usize, usize), (usize, usize))>, seed: (usize, usize), r: &mut Vec<Option<usize>>, turn: usize) -> bool {
    let fits = |r: &Vec<Option<usize>>, i: usize, c: usize| shows(cols, seed.0, seed.1, (i, c)) && r.iter().enumerate().all(|(j, b)| b.is_none_or(|b| clash(cols, (i, c), (j, b)).is_none()));
    let open: Vec<usize> = (0..cols.len()).filter(|i| r[*i].is_none()).collect();
    let Some(&i) = open.iter().min_by_key(|i| (0..cols[**i].1.len()).filter(|c| fits(r, **i, *c)).count()) else { return true };
    let n = cols[i].1.len();
    let new = |r: &Vec<Option<usize>>, c: usize| r.iter().enumerate().filter(|(j, b)| b.is_some_and(|b| left.contains(&if i < *j { ((i, c), (*j, b)) } else { ((*j, b), (i, c)) }))).count();
    let mut cs: Vec<usize> = (0..n).filter(|c| fits(r, i, *c)).collect();
    // On a tie, a choice that moves on from Desk to Desk, so none is favoured.
    cs.sort_by_key(|c| (std::cmp::Reverse(new(r, *c)), (c + turn) % n));
    for c in cs {
        r[i] = Some(c);
        if fill(cols, left, seed, r, turn) {
            return true;
        }
        r[i] = None;
    }
    false
}

/// One Desk's choices, by setting.
struct Desk {
    cols: Vec<Column>,
    row: Row,
}

impl Desk {
    fn get(&self, key: &str) -> &'static str {
        let i = self.cols.iter().position(|c| c.0 == key).unwrap_or_else(|| panic!("no setting {key}"));
        self.cols[i].1[self.row[i]]
    }

    /// Its choices in a line, as a failure names it.
    fn words(&self) -> String {
        self.cols.iter().zip(&self.row).map(|(c, r)| format!("{}: {}", c.0, c.1[*r])).collect::<Vec<_>>().join(" · ")
    }

    /// What New Desk is given: each of How work lands' choices, its steps, its numbers and its second way.
    fn lands(&self) -> Value {
        let mut l = json!({ "check_steps": [CHECK], "after_steps": [DEPLOY], "at_once": self.get("at once").parse::<u32>().unwrap() });
        for p in PARTS {
            l[p.key] = json!(self.get(p.key));
        }
        for (part, steps) in [("check", "check_steps"), ("after", "after_steps")] {
            if self.get(part) != "command" {
                l[steps] = json!([]);
            }
        }
        if self.get("onto") != "main" {
            l["onto"] = json!("web");
        }
        if self.second_way() {
            l["ways"] = json!([{ "name": "Quick", "when": "small things" }]);
            l["way_default"] = json!("Quick");
        }
        for lim in limits::ALL {
            match self.get("limits") {
                "lowest" => l[lim.key] = json!(lim.min),
                "highest" => l[lim.key] = json!(lim.max),
                _ => {}
            }
        }
        if self.get("crew numbers") == "highest" {
            (l["crew_at_once"], l["crew_rounds"]) = (json!(crate::desk::lands::CREW_AT_ONCE.1), json!(crate::desk::lands::CREW_ROUNDS.1));
        }
        l
    }

    fn second_way(&self) -> bool {
        self.get("ways") != "its own"
    }

    /// Cue lands it itself, not you and not GitHub.
    fn by_cue(&self) -> bool {
        matches!(self.get("how"), "squash" | "merge")
    }

    /// Whether its check runs here: the second way has none, GitHub's queue tests it there, and you check what you
    /// commit.
    fn checks(&self) -> bool {
        self.get("check") == "command" && !self.second_way() && !matches!(self.get("how"), "merge_queue" | "owner")
    }

    /// Whether its step after landing runs: the same.
    fn deploys(&self) -> bool {
        self.get("after") == "command" && !self.second_way() && !matches!(self.get("how"), "merge_queue" | "owner")
    }

    /// Whether you try an item before it lands.
    fn tries_first(&self) -> bool {
        self.get("check_first") == "before" && !self.second_way()
    }

    fn setup(&self, name: &'static str) -> Setup {
        let road = match self.get("how") {
            "owner" => Road::You,
            h if crate::desk::lands::by_pr(h) => Road::GitHub,
            _ => Road::Cue,
        };
        let lead = crate::hosted::Agent::named(self.get("lead")).unwrap();
        let onto = if self.get("onto") == "main" { "" } else { "web" };
        Setup { lead, remote: self.get("remote") == "origin", lands: self.lands(), road, onto, ..Setup::alone(name) }
    }
}

/// Desk `desk` from New Desk to an item closed, and the one that waited on it started.
fn story(desk: &Desk) {
    // Kept for the run: a failure names the Desk's every choice.
    let name: &'static str = Box::leak(desk.words().into_boxed_str());
    eprintln!("pairs: {name}");
    let d = Day::start(desk.setup(name));
    others_set(&d, desk);
    shown(&d, desk);
    let id = d.files("Header jumps", None);
    let next = d.files("Menu flickers", Some(&id));
    d.is(&id, "working", "a session took it");
    d.is(&next, "queued", "it waits on the first");
    works_where(&d, desk, &id);
    asks_before(&d, desk, &id);
    if desk.get("away") == "on" {
        d.w.hub().desk_away_set(&d.project, &json!({ "on": true, "rules": {} })).unwrap();
        d.w.settle();
    }
    d.look("Away as picked");
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&id);
    if desk.tries_first() {
        assert_eq!(d.it(&id)["finish"]["step"], "try", "{name}: you try it first: {}", d.it(&id));
        d.line_is("nothing lands before you tried it");
        right(&d, &id);
    }
    landed(&d, desk, &id, &next);
    d.look("it landed");
    pushed(&d, desk);
    next_starts(&d, desk, &id, &next);
    d.look("closed");
}

/// The settings that aren't given to New Desk.
fn others_set(d: &Day, desk: &Desk) {
    let kinds: &[&str] = match desk.get("ask me before") {
        "nothing" => &[],
        "a push to main" => &["main"],
        "all of them" => &["main", "push", "release", "data"],
        _ => &["main", "push", "release", "data", "rebuilt"],
    };
    let asks = d.desk()["workspace_project"].as_str().unwrap_or("shop").to_string();
    d.w.hub().ask_before_set(&asks, Some(&kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>())).unwrap();
    crate::desk::hub::lead::lead_guard::set_hands_off(&d.project, desk.get("lead hands work off") == "on").unwrap();
    d.w.settle();
}

/// Settings shows each choice as picked, and says nothing was put aside but a choice this Desk can't use.
fn shown(d: &Day, desk: &Desk) {
    let lands = d.desk()["lands"].clone();
    let queue = desk.get("how") == "merge_queue";
    for p in PARTS {
        // GitHub's queue runs neither, and Settings says so.
        if queue && matches!(p.key, "check" | "after") {
            continue;
        }
        let got = &lands["set"][p.key];
        let want = desk.get(p.key);
        let ok = *got == want || (p.key == "check_first" && *got == (want == "before"));
        assert!(ok, "{}: Settings shows {} as {got}: {}", desk.words(), p.key, lands["kept"]);
    }
    let kept = lands["kept"].as_array().map_or(0, Vec::len);
    let unused = queue && (desk.get("check") == "command" || desk.get("after") == "command");
    assert_eq!(kept > 0, unused, "{}: says what can't be used: {}", desk.words(), lands["kept"]);
    assert_eq!(lands["lead_hands_off"], desk.get("lead hands work off") == "on", "{}", desk.words());
}

/// It works where the Desk says.
fn works_where(d: &Day, desk: &Desk, id: &str) {
    let it = d.it(id);
    match desk.get("where") {
        "shared" => assert!(it["tree"].is_null(), "{}: no copy: {it}", desk.words()),
        "branch" => assert_eq!(git(&d.dir, &["branch", "--show-current"]).trim(), format!("desk/{id}"), "{}: {it}", desk.words()),
        _ => assert_ne!(d.place(id), d.dir, "{}: a copy of its own: {it}", desk.words()),
    }
}

/// Its session's push to main and its deletes wait for you as Ask me before says.
fn asks_before(d: &Day, desk: &Desk, id: &str) {
    let picked = desk.get("ask me before");
    let all = picked.starts_with("all");
    let h = d.holder(id);
    let at = d.place(id);
    let s = d.w.session(&h).in_folder(&at);
    for (command, asks) in [("git push origin main", picked != "nothing"), ("rm -rf notes", all), ("git push origin side", all)] {
        let ask = s.guard_bash(command, "main");
        assert_eq!(ask.is_some(), asks, "{}: {command}", desk.words());
        if let Some(a) = ask {
            d.w.answer(&a.id, json!({ "behavior": "deny" }));
        }
    }
}

fn right(d: &Day, id: &str) {
    d.w.hub().desk_looks_right(id).unwrap_or_else(|e| panic!("{}: Looks right refused: {e}: {}", d.s.name, d.it(id)));
    d.ticks(4);
}

/// It got onto the line the way the Desk says, its check and its step after run or not as picked.
fn landed(d: &Day, desk: &Desk, id: &str, next: &str) {
    let name = desk.words();
    // GitHub adds its own number; in the shared folder the commit is the item's title alone.
    let subject = match d.s.road {
        Road::GitHub => github::merges(d, id),
        _ if desk.get("where") == "shared" => "Header jumps".to_string(),
        _ => format!("Header jumps (#{id})"),
    };
    if desk.deploys() && desk.get("after_when") == "queue" {
        assert_eq!(d.ran("deployed"), 0, "{name}: its step waits for the batch");
        // The batch goes once the Desk's wait is over.
        d.w.advance(31 * 60_000);
    }
    d.ticks(3);
    if d.it(id)["finish"]["wait"].as_str().is_some_and(|w| w.contains("back on its main line")) {
        folder_taken(d, desk, id, next, &subject);
        return;
    }
    let done = desk.tries_first();
    d.is(id, if done { "done" } else { "to_check" }, "where you check it");
    if d.s.road == Road::You {
        assert!(git(&d.dir, &["status", "--porcelain"]).contains("page.txt"), "{name}: left for you to commit");
    } else {
        d.landed_as(id, &subject);
    }
    assert_eq!(d.ran("checked") > 0, desk.checks(), "{name}: its check ran {} times", d.ran("checked"));
    assert_eq!(d.ran("deployed"), usize::from(desk.deploys()), "{name}: its step after landing ran");
}

/// The item after it has the project's folder on its own branch already, so the batch waits for it, and its row says so
/// ("A branch", the next one starting as this one lands): that one lands too, then the step goes out once for both.
fn folder_taken(d: &Day, desk: &Desk, id: &str, next: &str, subject: &str) {
    let name = desk.words();
    assert!(desk.get("where") == "branch" && desk.get("waits") == "landed" && desk.get("after_when") == "queue", "{name}: {}", d.it(id));
    d.is(next, "working", "it has the folder");
    d.landed_as(id, subject);
    d.look("its step waits for the folder");
    d.writes(next, "menu.txt", "steady\n");
    d.done(next);
    let second = if d.s.road == Road::GitHub { github::merges(d, next) } else { format!("Menu flickers (#{next})") };
    d.w.advance(31 * 60_000);
    d.ticks(3);
    d.is(id, "to_check", "its step ran once the folder was back");
    d.is(next, "to_check", "with it");
    d.landed_as(next, &second);
    assert_eq!(d.ran("deployed"), 1, "{name}: once for both");
}

/// The line at origin is as Push says: sent without asking, or left as it was.
fn pushed(d: &Day, desk: &Desk) {
    let Some(bare) = &d.origin else { return };
    let tip = |at: &std::path::Path| git(at, &["rev-parse", d.line()]);
    let same = tip(bare) == tip(&d.dir);
    let sends = !desk.by_cue() || matches!(desk.get("push"), "after" | "passed");
    assert_eq!(same, sends, "{}: {} at origin: {}", desk.words(), d.line(), d.desk()["decisions"]);
    if !d.s.onto.is_empty() {
        assert_eq!(git(bare, &["log", "--format=%s", "main"]).trim(), "start", "{}: main at origin is left alone", desk.words());
    }
}

/// What waited on it starts as Waits says: once it landed, or once you said it looks right.
fn next_starts(d: &Day, desk: &Desk, id: &str, next: &str) {
    d.ticks(2);
    let you_commit = d.s.road == Road::You;
    if d.state(id) != "done" {
        let waits = desk.get("waits") == "checked" || you_commit;
        if d.state(next) != "to_check" {
            d.is(next, if waits { "queued" } else { "working" }, "the item after it");
        }
        right(d, id);
    }
    d.is(id, "done", "closed");
    // It landed with it already (`folder_taken`), or it has just started.
    assert!(matches!(d.state(next).as_str(), "working" | "to_check"), "{}: the item after it started: {}", desk.words(), d.it(next));
}

/// This program's share of the Desks: those whose number is `n` in `of`.
fn share(n: usize, of: usize) {
    let cols = columns();
    for row in rows(&cols).into_iter().skip(n).step_by(of) {
        story(&Desk { cols: cols.clone(), row });
    }
}

/// One test per share, so the test programs run them side by side.
macro_rules! shares {
    ($of:expr; $($name:ident: $n:expr;)*) => {
        $(#[test] fn $name() { share($n, $of); })*

        #[test]
        fn every_share_of_the_desks_is_a_test() {
            assert_eq!([$($n),*], std::array::from_fn::<usize, $of, _>(|i| i));
        }
    };
}

shares! { 12;
    pairs_01: 0; pairs_02: 1; pairs_03: 2; pairs_04: 3; pairs_05: 4; pairs_06: 5;
    pairs_07: 6; pairs_08: 7; pairs_09: 8; pairs_10: 9; pairs_11: 10; pairs_12: 11;
}

/// The Desks hold every pair that can go together, and none that can't.
#[test]
fn the_desks_hold_every_pair() {
    let cols = columns();
    let (all, rows) = (pairs(&cols), rows(&cols));
    let got: BTreeSet<_> = rows.iter().flat_map(|r| held(&cols, r).collect::<Vec<_>>()).collect();
    assert_eq!(got, all, "{} Desks", rows.len());
    assert!(rows.len() <= 80, "{} Desks: too many to run", rows.len());
    println!("{} settings, {} pairs, {} Desks", cols.len(), all.len(), rows.len());
}

/// A pair left out here is one Settings refuses, where Settings has a say.
#[test]
fn what_cant_go_together_settings_refuses() {
    use crate::desk::lands::{save, Place};
    let _w = crate::testing::World::new();
    for (set, why) in [
        (json!({ "where": "copy", "how": "owner" }), "only in the shared folder"),
        (json!({ "where": "branch", "how": "owner" }), "only in the shared folder"),
        (json!({ "where": "shared", "how": "pr" }), "pull request needs"),
        (json!({ "where": "shared", "how": "pr_auto" }), "pull request needs"),
        (json!({ "where": "shared", "how": "merge_queue" }), "pull request needs"),
        (json!({ "where": "shared", "how": "merge" }), "Merge needs"),
        (json!({ "where": "branch", "onto": "web" }), "own copy"),
        (json!({ "where": "shared", "onto": "web" }), "own copy"),
        (json!({ "where": "branch", "check_first": "before" }), "own copy"),
        (json!({ "where": "shared", "check_first": "before" }), "own copy"),
        (json!({ "how": "owner", "check_first": "before" }), "own copy"),
    ] {
        let e = save("shop", Place::Repo, &set).expect_err(&set.to_string());
        assert!(e.contains(why), "{set}: {e}");
    }
    assert!(save("shop", Place::Repo, &json!({ "install": "passed" })).is_err(), "only on Cue's own source");
}

/// Every setting a Desk has, and every choice of it, has a place in the pairs or is named with the tests that hold
/// it. Added a setting or a choice? Give it a column (its story in `story`), or a line here.
#[test]
fn every_setting_and_choice_has_a_column() {
    // How work lands: a new part or choice makes new Desks by itself, but what should happen has to be said in
    // `story` first, so each is listed.
    let known: &[(&str, &[&str])] = &[
        ("where", &["shared", "copy", "branch"]),
        ("how", &["squash", "merge", "pr", "pr_auto", "merge_queue", "owner"]),
        ("check", &["none", "command"]),
        ("after", &["nothing", "command"]),
        ("after_when", &["each", "queue"]),
        ("install", &["now", "passed"]),
        ("check_first", &["finished", "before"]),
        ("push", &["after", "passed", "ask", "never"]),
        ("tests", &["none", "changed", "changed_full", "all"]),
        ("waits", &["landed", "checked"]),
        ("crew_split", &["off", "auto", "on"]),
        ("crew_back", &["auto", "wait"]),
        ("crew_review", &["code", "always", "never", "commit"]),
    ];
    let now: Vec<(&str, Vec<&str>)> = PARTS.iter().map(|p| (p.key, p.choices.iter().map(|c| c.key).collect())).collect();
    assert_eq!(now, known.iter().map(|(k, c)| (*k, c.to_vec())).collect::<Vec<_>>(), "a part or choice with no story here");
    // What Settings hands back for a Desk: a key that's none of these is a setting with no place yet.
    let d = Day::start(Setup::alone("Every setting"));
    let limit = |k: &str| limits::ALL.iter().any(|l| l.key == k);
    // The steps' names, the ways and the install's wait: read off the choices above, or set with them.
    let beside = ["check_steps", "after_steps", "after_names", "at_once", "crew_at_once", "crew_rounds", "install_wait", "onto", "ways", "way_name", "way_default"];
    for k in d.desk()["lands"]["set"].as_object().unwrap().keys() {
        let has = known.iter().any(|(p, _)| p == k) || limit(k) || beside.contains(&k.as_str());
        assert!(has, "the setting {k} has no column in the pairs");
    }
    let kinds: Vec<&str> = crate::desk::one_way::KINDS.iter().map(|k| k.key).collect();
    assert_eq!(kinds, ["main", "push", "release", "deploy", "data", "outside"], "Ask me before");
    let rules: Vec<&str> = crate::desk::hub::away::away::RULES.iter().map(|r| r.0).collect();
    assert_eq!(rules, ["route", "how", "stopped", "order", "what", "outside"], "Away's rules: desk_away.rs");
}
