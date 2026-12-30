use super::*;

const M: u64 = 60_000;

/// Twenty finished bugs of Desk "p", 10, 12, … 48 minutes picked up to landed, tests 8 before the end.
fn rows(desk: &str, kind: &str, n: u64) -> Vec<(String, String, String, Vec<u64>)> {
    (0..n).map(|i| {
        let (at, all) = (1_000 * M, 10 + 2 * i);
        (desk.to_string(), kind.to_string(), "Header".to_string(), vec![at, at + 2 * M, at + (all - 8) * M, at + (all - 1) * M, at + all * M, 0])
    }).collect()
}
fn took(n: u64) -> Took {
    took_by_desk(&rows("p", "bug", n)).remove("p").unwrap_or_default()
}
fn at_work(id: &str, k: usize, gone: f64) -> Job {
    Job { id: id.into(), kind: "bug".into(), on: Some((k, gone)), ..Default::default() }
}
/// The whole Desk's.
fn when(jobs: &[Job], t: &Took, cap: &dyn Fn(&str) -> usize, tail: f64) -> When {
    super::when(jobs, &|_| true, t, cap, tail)
}
fn waiting(id: &str, after: Option<&str>) -> Job {
    Job { id: id.into(), kind: "bug".into(), after: after.map(String::from), ..Default::default() }
}
fn range(w: When) -> (f64, f64) {
    match w { When::Range { lo, hi, .. } => (lo, hi), w => panic!("{w:?}") }
}

#[test]
fn one_item_is_as_long_as_those_that_had_gone_as_long() {
    let t = took(20);
    let (lo, hi) = range(when(&[at_work("1", 0, 0.0)], &t, &|_| 3, 0.0));
    assert!((10.0..20.0).contains(&lo) && (35.0..=48.0).contains(&hi), "{lo}–{hi}");
    // 30 minutes in: only the longer ones are left to go by.
    let (lo, hi) = range(when(&[at_work("1", 0, 30.0)], &t, &|_| 3, 0.0));
    assert!(lo >= 2.0 && hi <= 18.0, "{lo}–{hi}");
    // At its tests: what's left from there, 8 minutes for every one of them.
    assert_eq!(range(when(&[at_work("1", 2, 3.0)], &t, &|_| 3, 0.0)), (5.0, 5.0));
    // The install after it is added once.
    assert_eq!(range(when(&[at_work("1", 2, 3.0), at_work("2", 2, 3.0)], &t, &|_| 3, 9.0)), (14.0, 14.0));
}

#[test]
fn waiting_items_take_a_place_as_it_comes_free_and_wait_for_the_one_before() {
    let t = took(20);
    let four = |after: bool| -> Vec<Job> { (1..5).map(|i| waiting(&i.to_string(), (after && i > 1).then(|| (i - 1).to_string()).as_deref())).collect() };
    let (_, together) = range(when(&four(false), &t, &|_| 4, 0.0));
    let (_, one_by_one) = range(when(&four(false), &t, &|_| 1, 0.0));
    let (_, chained) = range(when(&four(true), &t, &|_| 4, 0.0));
    assert!(together <= 48.0, "all at once: {together}");
    assert!(one_by_one > 100.0, "one place: {one_by_one}");
    assert!(chained > 100.0, "each after the last: {chained}");
    // Two machines, a place each: about half as long as one.
    let mut two = four(false);
    two.iter_mut().skip(2).for_each(|j| j.machine = "box".into());
    assert!(range(when(&two, &t, &|_| 1, 0.0)).1 < one_by_one - 20.0);
    // A circle still ends.
    range(when(&[waiting("1", Some("2")), waiting("2", Some("1"))], &t, &|_| 1, 0.0));
}

#[test]
fn a_set_ends_with_its_own_last_and_waits_for_the_places_the_others_take() {
    let t = took(20);
    let of = |jobs: &[Job], ids: &[&str], cap: usize| super::when(jobs, &|i| ids.contains(&i), &t, &|_| cap, 0.0);
    let jobs = [at_work("1", 2, 3.0), at_work("2", 0, 0.0), waiting("3", None), waiting("4", None)];
    // At its tests, whatever the others still have to do.
    assert_eq!(range(of(&jobs, &["1"], 4)), (5.0, 5.0));
    let (two, all) = (range(of(&jobs, &["1", "2"], 4)), range(when(&jobs, &t, &|_| 1, 0.0)));
    assert!(two.1 <= 48.0 && all.1 > two.1, "{two:?} {all:?}");
    // One place: the last waits for those before it, which aren't in the set.
    assert!(range(of(&jobs, &["4"], 1)).0 > range(of(&jobs, &["4"], 4)).0 + 20.0);
    // One outside it that outran them all isn't the set's news.
    let jobs = [at_work("1", 0, 300.0), at_work("2", 0, 0.0)];
    assert!(matches!(of(&jobs, &["2"], 3), When::Range { outrun, .. } if outrun.is_empty()));
    assert_eq!(of(&jobs, &["9"], 3), When::Nothing);
}

#[test]
fn a_kind_with_enough_of_its_own_goes_by_them_and_another_by_every_kind() {
    let mut r = rows("p", "bug", 20);
    r.extend(rows("p", "feature", 12).into_iter().map(|(d, k, t, s)| (d, k, t, s.iter().enumerate().map(|(i, v)| if i >= 3 && *v > 0 { v + 300 * M } else { *v }).collect())));
    r.extend(rows("other", "bug", 20).into_iter().map(|(d, k, t, _)| (d, k, t, vec![M, 0, 0, 2 * M, 2 * M, 0])));
    let all = took_by_desk(&r);
    let one = |kind: &str| range(when(&[Job { kind: kind.into(), ..at_work("1", 0, 0.0) }], &all["p"], &|_| 3, 0.0));
    assert!(one("bug").1 <= 48.0 && one("feature").0 >= 300.0, "{:?} {:?}", one("bug"), one("feature"));
    assert!(one("task").1 >= 300.0, "none of its own: every kind's");
}

#[test]
fn too_little_to_go_on_says_so() {
    assert_eq!(when(&[at_work("1", 0, 0.0)], &took(9), &|_| 3, 0.0), When::CantTell { had: 9 });
    assert_eq!(when(&[], &took(20), &|_| 3, 0.0), When::Nothing);
    // Longer at work than any lately: not counted, and named; alone, it can't tell.
    assert_eq!(when(&[at_work("1", 0, 300.0)], &took(20), &|_| 3, 0.0), When::Outrun(vec!["1".into()]));
    match when(&[at_work("1", 0, 300.0), at_work("2", 0, 0.0)], &took(20), &|_| 3, 0.0) {
        When::Range { outrun, hi, .. } => assert!(outrun == ["1"] && hi <= 48.0),
        w => panic!("{w:?}"),
    }
    // Only landings left: known without any history.
    assert_eq!(range(when(&[Job { landing: Some(12.0), ..Default::default() }], &Took::default(), &|_| 3, 9.0)), (12.0, 12.0));
    // One that sat for a day before it landed says nothing of the next.
    let mut sat = rows("p", "bug", 10);
    sat[0].3[4] += 24 * 60 * M;
    assert_eq!(took_by_desk(&sat)["p"].len(), 9);
}

#[test]
fn the_same_desk_gives_the_same_range_in_plain_words() {
    let (t, jobs) = (took(20), [at_work("1", 0, 0.0), waiting("2", None)]);
    let w = when(&jobs, &t, &|_| 3, 9.0);
    assert_eq!(w, when(&jobs, &t, &|_| 3, 9.0));
    let s = words(&When::Range { lo: 22.0, hi: 131.0, outrun: vec!["9".into()] }, &jobs, 20, 0);
    assert!(s.starts_with("about 20 min to 2h 15m from now ("), "{s}");
    assert!(s.contains("1 at work, 0 landing, 1 waiting to start") && s.contains("never a promise") && s.ends_with("than any lately: #9."), "{s}");
    assert!(words(&When::CantTell { had: 3 }, &jobs, 3, 0).starts_with("can't tell ("));
    assert!(!words(&When::Range { lo: 300.0, hi: 2000.0, outrun: vec![] }, &jobs, 20, 0).contains("34h ("), "no clock times past a day");
}

/// Finished items replayed (#2084): at the moment each was picked up, the range from only what had finished by then,
/// against when the items open then had all landed. `CUE_DESK_HISTORY`: a JSON list of { project, kind, title, steps,
/// backs, created }, as desk_items keeps them, read only; `CUE_DESK_REPLAY`: "<Desk id> <days> <items at once> [<n>]",
/// with n, for a set of up to n of the items open then (another few each time) in place of the whole Desk.
/// cargo test --lib -- how_often_the_range_was_right --ignored --nocapture
#[test]
#[ignore = "reads a history you name"]
fn how_often_the_range_was_right() {
    let rows: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(std::env::var("CUE_DESK_HISTORY").unwrap()).unwrap()).unwrap();
    let ask = std::env::var("CUE_DESK_REPLAY").unwrap();
    let mut ask = ask.split(' ');
    let (desk, days, cap) = (ask.next().unwrap(), ask.next().unwrap().parse::<u64>().unwrap(), ask.next().unwrap().parse::<usize>().unwrap());
    let set = ask.next().map(|n| n.parse::<usize>().unwrap());
    let list = |v: &Value| serde_json::from_str::<Value>(v.as_str().unwrap_or("null")).unwrap_or(Value::Null);
    let items: Vec<(String, u64, Vec<u64>)> = rows.iter().filter(|r| r["project"] == desk).filter_map(|r| {
        let first = list(&r["backs"])[0]["steps"].clone();
        let s: Vec<u64> = serde_json::from_value(if first.is_array() { first } else { list(&r["steps"]) }).ok()?;
        (s.len() == 6 && s[0] > 0 && s[3] > 0).then(|| (kind_of(r["kind"].as_str().unwrap_or(""), r["title"].as_str().unwrap_or("")), (r["created"].as_u64().unwrap() * 1000).min(s[0]), s))
    }).collect();
    let landed = |s: &[u64]| if s[4] > 0 { s[4] } else { s[3] };
    let end = items.iter().map(|i| i.2[0]).max().unwrap();
    let (mut n, mut right, mut early, mut cant, mut widths) = (0, 0, 0, 0, vec![]);
    for now in items.iter().map(|i| i.2[0] + M).filter(|t| *t + days * 86_400_000 >= end) {
        let past: Vec<_> = items.iter().filter(|i| landed(&i.2) <= now && landed(&i.2) + 16 * 86_400_000 > now).map(|i| (desk.to_string(), i.0.clone(), String::new(), i.2.clone())).collect();
        let t = took_by_desk(&past).remove(desk).unwrap_or_default();
        let mut open: Vec<(Job, u64, u64)> = items.iter().enumerate().filter(|(_, i)| i.1 <= now && landed(&i.2) > now).map(|(id, (kind, made, s))| {
            let on = (s[0] <= now).then(|| { let k = (0..3).rev().find(|&k| s[k] > 0 && s[k] <= now).unwrap(); (k, (now - s[k]) as f64 / MIN) });
            (Job { id: id.to_string(), kind: kind.clone(), on, ..Default::default() }, *made, landed(s))
        }).collect();
        // Waiting a day already: parked, or waiting on you.
        open.retain(|(j, made, _)| j.on.is_some() || now - made < 86_400_000);
        open.sort_by_key(|o| o.1);
        let jobs: Vec<Job> = open.iter().map(|o| o.0.clone()).collect();
        // A set of its size, from a place in the list that moves on each time.
        let of: Vec<String> = (0..set.unwrap_or(jobs.len()).min(jobs.len())).map(|k| jobs[(n + cant + k) % jobs.len()].id.clone()).collect();
        open.retain(|o| of.contains(&o.0.id));
        let When::Range { lo, hi, outrun } = super::when(&jobs, &|i| of.iter().any(|o| o == i), &t, &|_| cap, 0.0) else { cant += 1; continue };
        let was = open.iter().filter(|o| !outrun.contains(&o.0.id)).map(|o| (o.2 - now) as f64 / MIN).fold(0.0, f64::max);
        let (lo, hi) = (rounded(lo, false) as f64, rounded(hi, true) as f64);
        n += 1;
        right += usize::from(lo <= was && was <= hi);
        early += usize::from(was < lo);
        widths.push((lo, hi));
    }
    let mid = |f: &dyn Fn(&(f64, f64)) -> f64| { let mut v: Vec<f64> = widths.iter().map(f).collect(); v.sort_by(f64::total_cmp); v[v.len() / 2] };
    println!("{n} times: right {right}, done sooner {early}, later {}; can't tell {cant}; middle range {} to {} min", n - right - early, mid(&|w| w.0), mid(&|w| w.1));
}
