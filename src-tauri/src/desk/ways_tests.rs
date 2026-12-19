//! Named ways to land (desk/ways.rs): read, saved, resolved for an item, shown, proposed and parsed.

use super::*;
use crate::desk::lands::{of_in, Check};

fn config(set: Value) -> Value {
    json!({ "project": { "lands": { "p": set } } })
}

fn two_ways() -> Value {
    config(json!({ "check": "command", "check_steps": ["npm test"], "after": "command", "after_steps": ["make deploy"],
        "ways": [{ "name": "Quick", "when": "docs and notes only", "check_steps": [], "after_steps": [] }, { "name": "Full", "when": "", "check_steps": ["npm test", "npm run e2e"], "after_steps": ["make deploy"] }] }))
}

#[test]
fn a_desk_with_no_other_way_has_its_own_as_the_default_and_lands_as_before() {
    let c = config(json!({ "check": "command", "check_steps": ["npm test"] }));
    let l = of_in(&c, "p", Place::Repo);
    assert_eq!((l.ways.len(), l.way_name.as_str(), l.way_default.as_str(), l.many_ways()), (0, "Standard", "Standard", false));
    assert_eq!(l.for_way(""), l, "no way picked");
    assert_eq!(l.for_way("Gone"), l, "a name it never had");
    assert_eq!(l.to_json()["ways"], json!([{ "name": "Standard", "when": "", "check_steps": ["npm test"], "after_steps": [], "check_first": false, "base": true }]));
    assert_eq!(l.to_json()["way_default"], json!("Standard"));
    assert_eq!(lead_line(&l), "", "the lead's block says nothing of ways");
    assert_eq!(landed_by(&c, "p", ""), None, "nothing kept on a landed item");
}

#[test]
fn an_item_lands_by_its_way_and_an_unknown_one_is_the_default() {
    let c = two_ways();
    let l = of_in(&c, "p", Place::Repo);
    assert_eq!(l.ways.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Quick", "Full"]);
    let quick = l.for_way("quick");
    assert_eq!((quick.check, quick.after, quick.check_steps.len(), quick.plain_after().len()), ("none", "nothing", 0, 0), "no steps: not checked, done once on main");
    assert_eq!((quick.at, quick.how, quick.push), (l.at, l.how, l.push), "the rest is the Desk's");
    let full = l.for_way("Full");
    assert_eq!((full.check, full.check_steps.clone(), full.plain_after()), ("command", vec!["npm test".to_string(), "npm run e2e".to_string()], vec!["make deploy".to_string()]));
    assert_eq!(l.for_way(""), l.for_way("Standard"), "the Desk's own is the default until another is");
    assert_eq!((l.way_named(""), l.way_named("QUICK"), l.way_named("Removed")), ("Standard", "Quick", "Standard"));
    assert_eq!(landed_by(&c, "p", "quick"), Some("Quick".into()));
    // Another default: an item with none picked, or one whose way was removed, lands by it; the Desk's own still by name.
    let mut d = two_ways();
    d["project"]["lands"]["p"]["way_default"] = json!("quick");
    let l = of_in(&d, "p", Place::Repo);
    assert_eq!((l.way_default.as_str(), l.for_way("").check, l.for_way("Removed").check, l.for_way("Standard").check), ("Quick", "none", "none", "command"));
    assert_eq!(l.to_json()["way_default"], json!("Quick"));
}

#[test]
fn a_way_with_no_steps_before_is_never_the_repositorys_own_check() {
    let c = config(json!({ "ways": [{ "name": "Quick" }, { "name": "Tested", "check_steps": ["npm test"] }] }));
    assert_eq!(lands::check_in_way(&c, "p", Place::Cue, ""), Check::Steps(vec![lands::APP_CHECK.into()]), "the Desk's own, as before");
    assert_eq!(lands::check_in_way(&c, "p", Place::Cue, "Quick"), Check::Off);
    assert_eq!(lands::check_in_way(&c, "p", Place::Repo, "Tested"), Check::Steps(vec!["npm test".into()]));
    assert_eq!(lands::check_in_way(&c, "p", Place::Repo, "Standard"), Check::Repo, "none picked on the Desk: the repository's own, as before");
    // On the app's own source a way with none of its built-in steps doesn't update the app.
    let l = of_in(&c, "p", Place::Cue);
    assert!(l.updates_app() && !l.for_way("Quick").updates_app());
}

#[test]
fn the_window_reads_every_way_the_desks_own_first() {
    let l = of_in(&two_ways(), "p", Place::Repo);
    assert_eq!(
        l.to_json()["ways"],
        json!([
            { "name": "Standard", "when": "", "check_steps": ["npm test"], "after_steps": ["make deploy"], "check_first": false, "base": true },
            { "name": "Quick", "when": "docs and notes only", "check_steps": [], "after_steps": [], "check_first": false, "base": false },
            { "name": "Full", "when": "", "check_steps": ["npm test", "npm run e2e"], "after_steps": ["make deploy"], "check_first": false, "base": false },
        ])
    );
}

#[test]
fn what_is_read_leaves_out_a_way_that_cant_be_kept() {
    let long = "x".repeat(NAME_MAX + 1);
    let c = config(json!({ "way_name": " Careful ", "way_default": "nope", "ways": [
        { "name": "careful" }, { "name": "" }, { "name": long }, { "name": "Push", "after_steps": ["git push origin main"] },
        { "name": " Quick " }, { "name": "QUICK" }, { "name": "App", "after_steps": lands::app_steps() }, "words" ] }));
    let l = of_in(&c, "p", Place::Repo);
    assert_eq!(l.way_name, "Careful");
    assert_eq!(l.ways.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["Quick", "App"], "its own name, no name, too long, a push and a repeat are left out");
    assert!(l.ways[1].after_steps.is_empty(), "the app's own steps outside its source: as if not there");
    assert_eq!(l.way_default, "Careful", "a default that names none is the Desk's own");
    assert_eq!(of_in(&c, "p", Place::Cue).ways[1].after_steps, lands::app_steps());
    let many: Vec<Value> = (0..8).map(|k| json!({ "name": format!("W{k}") })).collect();
    assert_eq!(of_in(&config(json!({ "ways": many })), "p", Place::Repo).ways.len(), WAYS_MAX);
}

#[test]
fn saving_checks_the_ways_and_keeps_them_when_none_are_given() {
    let was = json!({ "way_default": "Quick", "ways": [{ "name": "Quick", "when": "docs" }] });
    let keys = |v: &[(&'static str, Value)]| v.iter().map(|(k, _)| *k).collect::<Vec<_>>();
    // A screen that doesn't show them saves the rest: they stay.
    let kept = to_save(&json!({ "check": "none" }), Some(&was), Place::Repo).unwrap();
    assert_eq!(kept, vec![("ways", json!([{ "name": "Quick", "when": "docs", "check_steps": [], "after_steps": [] }])), ("way_default", json!("Quick"))]);
    assert!(to_save(&json!({}), None, Place::Repo).unwrap().is_empty(), "a Desk with none saves none");
    // What `Lands::to_json` gives goes back in as it is: the Desk's own way in the list only gives its name.
    let c = config(json!({ "way_name": "Careful", "ways": [{ "name": "Quick" }] }));
    let round = to_save(&of_in(&c, "p", Place::Repo).to_json(), None, Place::Repo).unwrap();
    assert_eq!(round, vec![("ways", json!([{ "name": "Quick", "when": "", "check_steps": [], "after_steps": [] }])), ("way_name", json!("Careful"))]);
    // Given: replaced, the default cleared with the way it named.
    let none = to_save(&json!({ "ways": [] }), Some(&was), Place::Repo).unwrap();
    assert!(none.is_empty(), "{none:?}");
    let named = to_save(&json!({ "ways": [{ "name": " Deep ", "when": " big changes ", "check_steps": "npm test\n\nnpm run e2e" }], "way_default": "deep" }), Some(&was), Place::Repo).unwrap();
    assert_eq!(named, vec![("ways", json!([{ "name": "Deep", "when": "big changes", "check_steps": ["npm test", "npm run e2e"], "after_steps": [] }])), ("way_default", json!("Deep"))]);
    assert_eq!(keys(&to_save(&json!({ "way_default": "" }), Some(&was), Place::Repo).unwrap()), ["ways"], "back on the Desk's own");
    // A default that names none of them (the Desk's own way under the name it had before a rename): the Desk's own.
    assert_eq!(keys(&to_save(&json!({ "way_default": "Gone" }), Some(&was), Place::Repo).unwrap()), ["ways"]);
    assert_eq!(keys(&to_save(&json!({ "way_name": "Main", "way_default": "Standard" }), Some(&was), Place::Repo).unwrap()), ["ways", "way_name"]);
    // Refused, each saying why.
    let no = |v: Value| to_save(&v, Some(&was), Place::Repo).unwrap_err();
    assert!(no(json!({ "ways": [{ "name": "A" }, { "name": "a" }] })).contains("two ways are named"));
    assert!(no(json!({ "ways": [{ "name": "standard" }] })).contains("two ways are named"), "the Desk's own name");
    assert!(no(json!({ "way_name": "quick" })).contains("two ways are named"), "its own renamed onto a way kept");
    assert!(no(json!({ "ways": [{ "name": "" }] })).contains("1 to 24"));
    assert!(no(json!({ "ways": [{ "name": "x".repeat(25) }] })).contains("1 to 24"));
    assert!(no(json!({ "ways": [{ "name": "P", "after_steps": ["git push"] }] })).contains("Steps can't push"));
    assert!(no(json!({ "ways": [{ "name": "P", "check_steps": ["app:build"] }] })).contains("go after landing"));
    assert!(no(json!({ "ways": [{ "name": "P", "after_steps": lands::app_steps() }] })).contains("only for the app's own source"));
    assert!(to_save(&json!({ "ways": [{ "name": "P", "after_steps": lands::app_steps() }] }), None, Place::Cue).is_ok());
    assert!(no(json!({ "ways": [{ "name": "P", "check_steps": (0..11).map(|k| format!("s{k}")).collect::<Vec<_>>() }] })).contains("at most 10 steps"));
    assert!(no(json!({ "ways": (0..6).map(|k| json!({ "name": format!("W{k}") })).collect::<Vec<_>>() })).contains("at most 5 ways"));
    assert!(no(json!({ "ways": "Quick" })).contains("ways is a list"));
}

#[test]
fn config_keeps_ways_that_hold_and_refuses_the_rest() {
    let ok = json!({ "p": { "check": "none", "way_name": "Careful", "way_default": "Quick", "ways": [{ "name": "Quick", "when": "docs", "check_steps": [], "after_steps": ["make docs"] }] } });
    assert_eq!(lands::checked(&ok).unwrap(), ok);
    assert!(lands::checked(&json!({ "p": { "ways": [{ "name": "Quick", "after_steps": ["git push"] }] } })).is_err());
    assert!(lands::checked(&json!({ "p": { "ways": [{ "name": "A" }, { "name": "a" }] } })).is_err());
    assert!(lands::checked(&json!({ "p": { "way_name": "" } })).is_err());
    assert!(lands::checked(&json!({ "p": { "way_default": 3 } })).is_err());
}

#[test]
fn the_lead_reads_the_ways_and_names_one_as_it_is_spelled() {
    let mut c = two_ways();
    c["project"]["lands"]["p"]["way_default"] = json!("Full");
    let l = of_in(&c, "p", Place::Repo);
    let line = lands::lead_line(&l);
    assert!(line.starts_with("How work lands now (LANDS: to propose a change): "), "{line}");
    assert!(line.contains(" · at once: 3\nWays to land ("), "{line}");
    assert!(line.contains("\n- Standard: the check and after landing above\n"), "{line}");
    assert!(line.contains("\n- Quick: when: docs and notes only · before: nothing · after: nothing\n"), "{line}");
    assert!(line.ends_with("\n- Full (default): before: npm test ;; npm run e2e · after: make deploy\n"), "{line}");
    assert_eq!(named(&c, "p", " quick "), Ok("Quick".into()));
    assert_eq!(named(&c, "p", "STANDARD"), Ok("Standard".into()));
    assert_eq!(named(&c, "p", "Fast"), Err("\"Fast\" isn't one of this Desk's ways to land (Standard, Quick, Full)".into()));
}

#[test]
fn a_proposed_way_says_itself_plainly_and_saves_nothing() {
    let c = two_ways();
    let ch = |name: &str, what: &str, before: &[&str], after: &[&str]| Change { name: name.into(), what: what.into(), when: "small fixes".into(), before: before.iter().map(|s| s.to_string()).collect(), after: after.iter().map(|s| s.to_string()).collect(), check_first: false };
    let (set, words) = propose(&json!({}), "p", Place::Repo, &ch("Quick", "add", &[], &[])).unwrap();
    assert_eq!(words, "add a way to land \"Quick\" (before: nothing · after: nothing)");
    assert_eq!(set, json!({ "ways": [{ "name": "Quick", "when": "small fixes", "check_steps": [], "after_steps": [] }], "way_default": "" }));
    let (set, words) = propose(&c, "p", Place::Repo, &ch("full", "add", &["[Unit] npm test"], &["make deploy"])).unwrap();
    assert_eq!(words, "change the way to land \"full\" (before: Unit · after: make deploy)", "one of that name is replaced");
    assert_eq!((set["ways"].as_array().unwrap().len(), &set["ways"][1]["check_steps"], &set["check_steps"]), (2, &json!(["[Unit] npm test"]), &json!(["npm test"])), "the rest as saved");
    assert!(to_save(&set, None, Place::Repo).is_ok(), "what's asked can be saved on a yes");
    let (set, words) = propose(&c, "p", Place::Repo, &ch("quick", "default", &[], &[])).unwrap();
    assert_eq!((words.as_str(), &set["way_default"]), ("make \"Quick\" the way items land unless another is picked", &json!("Quick")));
    let mut d = c.clone();
    d["project"]["lands"]["p"]["way_default"] = json!("Quick");
    let (set, words) = propose(&d, "p", Place::Repo, &ch("Quick", "remove", &[], &[])).unwrap();
    assert_eq!((words.as_str(), set["ways"].as_array().unwrap().len(), &set["way_default"]), ("remove the way to land \"Quick\"", 1, &json!("")), "its default goes with it");
    let (set, _) = propose(&d, "p", Place::Repo, &ch("standard", "default", &[], &[])).unwrap();
    assert_eq!(set["way_default"], json!(""));
    let no = |c: &Value, ch: Change| propose(c, "p", Place::Repo, &ch).unwrap_err();
    assert!(no(&c, ch("Standard", "add", &[], &[])).contains("the Desk's own way"));
    assert!(no(&c, ch("Standard", "remove", &[], &[])).contains("stays"));
    assert!(no(&c, ch("Fast", "remove", &[], &[])).contains("isn't one of this Desk's ways"));
    assert!(no(&c, ch("Fast", "default", &[], &[])).contains("isn't one of this Desk's ways"));
    assert!(no(&c, ch("Fast", "rename", &[], &[])).contains("add, remove or default"));
    assert!(no(&c, ch("Fast", "add", &[], &["git push origin main"])).contains("Steps can't push"));
    assert!(no(&c, ch("Fast", "add", &["app:build"], &[])).contains("go after landing"));
    let full = config(json!({ "ways": (0..5).map(|k| json!({ "name": format!("W{k}") })).collect::<Vec<_>>() }));
    assert!(no(&full, ch("Sixth", "add", &[], &[])).contains("at most 5 ways"));
}

#[test]
fn the_leads_lines_for_ways_are_read() {
    use crate::desk::parse::lines;
    assert_eq!(lines("WAY: #12 -> Quick"), [Line::Way { id: "12".into(), way: "Quick".into() }]);
    assert_eq!(lines("- **WAY:** #new → \"Full run\" | why: it touches the build"), [Line::Way { id: "new".into(), way: "Full run".into() }]);
    assert_eq!(lines("WAY: #12 -> default"), [Line::Way { id: "12".into(), way: "default".into() }]);
    assert!(lines("WAY: Quick -> #12").is_empty() && lines("WAY: #12 Quick").is_empty(), "no item first, or no arrow");
    let way = |text: &str| match &lines(text)[..] {
        [Line::LandsWay { change, why }] => (change.clone(), why.clone()),
        other => panic!("not read: {text}: {other:?}"),
    };
    let (ch, why) = way("LANDS: way Quick -> add | when: docs and notes only | before: npm test | tail -5 ;; cd web; make lint | after: make docs | why: the user asked");
    assert_eq!(ch, Change { name: "Quick".into(), what: "add".into(), when: "docs and notes only".into(), before: vec!["npm test | tail -5".into(), "cd web; make lint".into()], after: vec!["make docs".into()], check_first: false });
    assert_eq!(why, "the user asked");
    let (ch, why) = way("LANDS: way \"Quick\" -> Add | why: they want a light one | when: small fixes | before: nothing");
    assert_eq!((ch.name.as_str(), ch.what.as_str(), ch.when.as_str(), ch.before.len(), ch.after.len(), why.as_str()), ("Quick", "add", "small fixes", 0, 0, "they want a light one"));
    let (ch, why) = way("LANDS: way Quick -> remove | the user asked");
    assert_eq!((ch.name.as_str(), ch.what.as_str(), why.as_str()), ("Quick", "remove", "the user asked"), "a why without its label");
    assert_eq!(way("LANDS: way Full run -> default").0, Change { name: "Full run".into(), what: "default".into(), ..Change::default() });
    // The other LANDS: is read as it was.
    assert!(matches!(&lines("LANDS: check -> none | why: x")[..], [Line::Lands { part, .. }] if part == "check"));
    // An item filed on a way.
    assert!(matches!(&lines("ITEM: task | Fix the readme | done when: it reads right | way: Quick")[..], [Line::Item { title, way, .. }] if title == "Fix the readme" && way == "Quick"));
    assert!(matches!(&lines("ITEM: task | Way finding in the list")[..], [Line::Item { title, way, .. }] if title == "Way finding in the list" && way.is_empty()), "a title that starts with the word");
}

// When you check (#1483): once it's finished (as always) or before it lands, on each way, the Desk's own too.

fn try_first() -> Value {
    config(json!({ "check": "command", "check_steps": ["npm test"],
        "ways": [{ "name": "Try first", "check_steps": ["npm run build"], "after_steps": ["make deploy"], "check_first": true }, { "name": "Quick" }] }))
}

#[test]
fn when_you_check_is_read_and_saved_on_each_way() {
    let l = of_in(&try_first(), "p", Place::Repo);
    assert_eq!(l.ways.iter().map(|w| (w.name.as_str(), w.check_first)).collect::<Vec<_>>(), [("Try first", true), ("Quick", false)], "missing: once it's finished");
    assert!(!l.check_first, "the Desk's own: once it's finished unless saved");
    assert!(l.for_way("try first").check_first && !l.for_way("Quick").check_first && !l.for_way("").check_first, "an item lands by its way's");
    let ways = &l.to_json()["ways"];
    assert_eq!([&ways[0]["check_first"], &ways[1]["check_first"], &ways[2]["check_first"]], [&json!(false), &json!(true), &json!(false)], "the window reads it on each");
    // What the window sends back is saved as it was, left out where it's false.
    let saved = to_save(&l.to_json(), None, Place::Repo).unwrap();
    let want = json!([{ "name": "Try first", "when": "", "check_steps": ["npm run build"], "after_steps": ["make deploy"], "check_first": true }, { "name": "Quick", "when": "", "check_steps": [], "after_steps": [] }]);
    assert_eq!(saved, vec![("ways", want)]);
    // Config keeps it, and only as true or false.
    let ok = json!({ "p": { "way_check_first": true, "ways": [{ "name": "Try first", "check_first": true }] } });
    assert_eq!(lands::checked(&ok).unwrap(), ok);
    assert!(lands::checked(&json!({ "p": { "way_check_first": "yes" } })).is_err());
}

#[test]
fn when_you_check_on_the_desks_own_way_is_kept_like_its_name() {
    let mut c = try_first();
    c["project"]["lands"]["p"]["way_check_first"] = json!(true);
    let l = of_in(&c, "p", Place::Repo);
    assert!(l.check_first && l.for_way("").check_first && l.for_way("Standard").check_first && !l.for_way("Quick").check_first);
    // In `set` as the part's choice key, as every other row is; on its entry in the list as true or false.
    assert_eq!((&l.to_json()["check_first"], &l.to_json()["ways"][0]["check_first"]), (&json!("before"), &json!(true)));
    assert_eq!(of_in(&try_first(), "p", Place::Repo).to_json()["check_first"], json!("finished"));
    assert!(to_save(&l.to_json(), None, Place::Repo).unwrap().contains(&("way_check_first", json!(true))), "round trip");
    let mut set = l.to_json();
    set.as_object_mut().unwrap().remove("ways");
    assert!(to_save(&set, None, Place::Repo).unwrap().contains(&("way_check_first", json!(true))), "the part's key alone, as `set` sends it");
    set["check_first"] = json!("finished");
    assert!(!to_save(&set, Some(&json!({ "way_check_first": true })), Place::Repo).unwrap().contains(&("way_check_first", json!(true))));
    // A save from a screen that doesn't send it keeps what's saved; one that does sets it.
    let was = json!({ "way_check_first": true });
    let save = |v: Value, was: Option<&Value>| to_save(&v, was, Place::Repo).unwrap();
    assert_eq!(save(json!({ "check": "none" }), Some(&was)), vec![("way_check_first", json!(true))]);
    assert!(save(json!({ "way_check_first": false }), Some(&was)).is_empty(), "false is left out");
    assert!(save(json!({ "ways": [{ "name": "Standard", "base": true, "check_first": false }] }), Some(&was)).is_empty(), "its entry in the list");
    assert_eq!(save(json!({ "ways": [{ "name": "Standard", "base": true, "check_first": true }] }), None), vec![("way_check_first", json!(true))]);
    assert_eq!(save(json!({ "check_first": "before" }), None), vec![("way_check_first", json!(true))], "the part's own key");
    assert_eq!(save(json!({ "check_first": true }), None), vec![("way_check_first", json!(true))], "or as true or false");
    assert!(save(json!({ "check_first": "finished" }), Some(&was)).is_empty());
    assert!(save(json!({}), None).is_empty());
}

#[test]
fn the_lead_reads_and_proposes_when_you_check() {
    let c = try_first();
    let line = lead_line(&of_in(&c, "p", Place::Repo));
    assert!(line.contains("\n- Try first: before: npm run build · after: make deploy · you check: before it lands\n"), "{line}");
    assert!(line.contains("\n- Quick: before: nothing · after: nothing\n") && line.contains("-> check before it lands"), "{line}");
    // The Desk's own checked before it lands is said, though it's the only way.
    let own = config(json!({ "way_check_first": true }));
    assert!(lead_line(&of_in(&own, "p", Place::Repo)).contains("\n- Standard (default): the check and after landing above · you check: before it lands\n"));
    let ch = |name: &str, what: &str| Change { name: name.into(), what: what.into(), ..Change::default() };
    let (set, words) = propose(&c, "p", Place::Repo, &ch("quick", "check before it lands")).unwrap();
    assert_eq!((words.as_str(), &set["ways"][1]["check_first"]), ("make \"Quick\" wait for your Looks right before it lands", &json!(true)));
    assert_eq!((&set["ways"][0]["check_first"], &set["check_steps"]), (&json!(true), &json!(["npm test"])), "the rest as saved");
    assert!(to_save(&set, None, Place::Repo).is_ok(), "what's asked can be saved on a yes");
    let (set, words) = propose(&c, "p", Place::Repo, &ch("Try first", "check once finished")).unwrap();
    assert_eq!((words.as_str(), set["ways"][0].get("check_first")), ("make \"Try first\" land once it's finished, then wait for your check", None));
    // The Desk's own: said even when false, so a yes doesn't keep what was saved.
    let (set, words) = propose(&c, "p", Place::Repo, &ch("standard", "check before it lands")).unwrap();
    assert_eq!((words.as_str(), &set["way_check_first"]), ("make \"Standard\" wait for your Looks right before it lands", &json!(true)));
    let (set, _) = propose(&own, "p", Place::Repo, &ch("Standard", "check once finished")).unwrap();
    assert!(to_save(&set, Some(&json!({ "way_check_first": true })), Place::Repo).unwrap().is_empty());
    assert_eq!(lands::propose(&own, "p", Place::Repo, "check_first", "finished", &[]).map(|(s, _)| s["way_check_first"].clone()), Ok(json!(false)), "by the part's name");
    // A way added with it.
    let (set, words) = propose(&c, "p", Place::Repo, &Change { check_first: true, ..ch("Careful", "add") }).unwrap();
    assert_eq!((words.as_str(), &set["ways"][2]["check_first"]), ("add a way to land \"Careful\" (before: nothing · after: nothing · you check: before it lands)", &json!(true)));
    assert!(propose(&c, "p", Place::Repo, &ch("Gone", "check before it lands")).unwrap_err().contains("isn't one of this Desk's ways"));
    assert!(propose(&c, "p", Place::Repo, &ch("Quick", "check sometimes")).unwrap_err().contains("isn't when you check"));
}

#[test]
fn the_leads_lines_say_when_you_check() {
    use crate::desk::parse::lines;
    let way = |text: &str| match &lines(text)[..] {
        [Line::LandsWay { change, .. }] => change.clone(),
        other => panic!("not read: {text}: {other:?}"),
    };
    let ch = way("LANDS: way Try first -> add | when: screen changes | before: npm run build | after: make deploy | you check: before it lands | why: the user asked");
    assert_eq!(ch, Change { name: "Try first".into(), what: "add".into(), when: "screen changes".into(), before: vec!["npm run build".into()], after: vec!["make deploy".into()], check_first: true });
    assert!(way("LANDS: way Try first -> add | you check: before").check_first);
    assert!(!way("LANDS: way Try first -> add | you check: once it's finished").check_first);
    assert!(!way("LANDS: way Try first -> add | before: npm test").check_first, "left out: once it's finished");
    let ch = way("LANDS: way Standard -> check before it lands | why: try it first");
    assert_eq!((ch.name.as_str(), ch.what.as_str()), ("Standard", "check before it lands"));
    assert_eq!(way("LANDS: way \"Try first\" -> Check once finished").what, "check once finished");
    assert_eq!([check_first_said("Before it lands."), check_first_said("once it’s finished"), check_first_said("check after"), check_first_said("soon")], [Some(true), Some(false), Some(false), None]);
}

#[test]
fn an_items_landing_answer_carries_when_you_check() {
    use crate::desk::hub::answer::{lands_of, words};
    use crate::desk::Landing;
    let l = of_in(&try_first(), "p", Place::Repo).for_way("Try first");
    let a = Landing { desk: "p".into(), place: "repo".into(), at: "copy".into(), how: "squash".into(), way: "Try first".into(), check: "steps".into(), check_steps: l.check_steps.clone(), after_steps: l.after_steps.clone(), after_when: "each".into(), push: "ask".into(), check_first: l.check_first, ..Landing::default() };
    assert!(lands_of(&a).check_first);
    assert!(words(&a).contains("you check it before it lands"), "{}", words(&a));
    assert_eq!(serde_json::to_value(&a).unwrap()["check_first"], json!(true));
    let off = Landing { check_first: false, ..a.clone() };
    assert!(serde_json::to_value(&off).unwrap().get("check_first").is_none(), "left out when false");
    assert!(!words(&off).contains("you check it"));
    let old: Landing = serde_json::from_value(json!({ "desk": "p", "place": "repo", "where": "copy", "how": "squash", "check": "off", "after_when": "each", "push": "ask" })).unwrap();
    assert!(!old.check_first, "an answer kept before it: once it's finished");
}
