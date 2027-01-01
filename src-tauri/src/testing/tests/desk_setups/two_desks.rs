//! Two Desks on one repository (#2100), each with its own lead and settings: their items share this Mac's copies and one
//! main line, and each Desk's questions and items stay its own.

use super::super::desk_commit::ends;
use super::day::{lands, question};
use super::rig::{Day, Setup, CHECK};
use serde_json::json;

/// The Desk that isn't in front: its id and its lead.
struct Other {
    project: String,
    lead: String,
}

/// "Shop" in front and "Checkout" behind, on one repository: two copies at once for each, a check only on Checkout.
fn two() -> (Day, Other) {
    let mut d = Day::start(Setup { lands: json!({ "at_once": 2 }), ..Setup::alone("Two Desks on one repository") });
    let set = super::rig::filled(&json!({ "at_once": 2, "check": "command", "check_steps": [CHECK] }), &d.w);
    let r = crate::desk::hub::lead::desk_start_on_lands(d.w.hub(), "", &d.dir.to_string_lossy(), true, Some("Checkout"), crate::hosted::Agent::Claude, None, Some(&set)).unwrap();
    d.w.settle();
    let mut o = Other { project: r["id"].as_str().unwrap().into(), lead: r["sid"].as_str().unwrap().into() };
    turn(&mut d, &mut o);
    d.lead_says("I run Checkout now.");
    turn(&mut d, &mut o);
    look(&mut d, &mut o, "both started");
    (d, o)
}

/// You turn to the other Desk.
fn turn(d: &mut Day, o: &mut Other) {
    let lead = d.lead();
    d.led_by(&o.lead);
    o.lead = lead;
    std::mem::swap(&mut d.project, &mut o.project);
}

/// Both Desks as you'd see them after step `what`.
fn look(d: &mut Day, o: &mut Other, what: &str) {
    d.look(what);
    turn(d, o);
    d.look(what);
    turn(d, o);
}

/// Each Desk lists its own items only.
fn lists(d: &Day, project: &str, ids: &[&str]) {
    let mut got: Vec<String> = super::super::desk::desk(&d.w, project)["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect();
    got.sort();
    let mut want: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(got, want, "{}: a Desk's own items", d.s.name);
}

fn fixes(d: &Day, id: &str, title: &str, file: &str, text: &str) {
    d.writes(id, file, text);
    d.done(id);
    lands(d, id, title);
}

#[test]
fn two_desks_on_one_repository_a_whole_day() {
    let (mut d, mut o) = two();
    // Shop's first item and Checkout's, at once, in copies of their own.
    let header = d.files("Header jumps", None);
    turn(&mut d, &mut o);
    let cart = d.files("Cart is slow", None);
    turn(&mut d, &mut o);
    assert_ne!(d.place(&header), d.place(&cart), "each in a copy of its own");
    // Both copies in use, one on each Desk: Shop's next waits for one, though Shop holds only one itself.
    let footer = d.files("Footer is cut off", None);
    d.is(&footer, "queued", "the two copies are shared by both Desks");
    look(&mut d, &mut o, "three filed");
    lists(&d, &d.project, &[&header, &footer]);
    lists(&d, &o.project, &[&cart]);

    questions(&mut d, &mut o, &header, &cart);

    // Shop's lands first and frees a copy: the one waiting starts by itself.
    fixes(&d, &header, "Header jumps", "page.txt", "top, fixed\nmiddle\nend\n");
    d.ticks(2);
    d.is(&footer, "working", "a copy came free");
    look(&mut d, &mut o, "Shop's first landed");
    clash_across(&mut d, &mut o, &cart);

    d.restart();
    look(&mut d, &mut o, "Cue restarted");
    lists(&d, &d.project, &[&header, &footer]);
    lists(&d, &o.project, &[&cart]);

    let coupon = waits_across(&mut d, &mut o, &footer);
    let menu = one_closed(&mut d, &mut o, &coupon);
    for id in [&header, &footer, &cart, &coupon, &menu] {
        if d.state(id) != "done" {
            d.w.hub().desk_looks_right(id).unwrap();
            d.w.settle();
        }
        d.is(id, "done", "at the end of the day");
    }
    look(&mut d, &mut o, "the end of the day");
}

/// A question on each Desk's item, and one from Checkout's lead: each reaches you once, and neither the question nor
/// your answer goes to the other Desk.
fn questions(d: &mut Day, o: &mut Other, header: &str, cart: &str) {
    question(d, header);
    let in_shop = d.sent(&d.lead()).len();
    turn(d, o);
    let ask = "Should the cart keep sold-out items?";
    d.holder_says(cart, &format!("Found it.\n\n{ask}"));
    d.is(cart, "needs_you", "Checkout's question waits on you");
    look(d, o, "Checkout's item asked");
    d.act(cart, "note", "Drop them");
    d.takes(&d.holder(cart));
    d.is(cart, "working", "answered");
    d.you_tell_lead("What next?", "ASK: Which card first? | choices: Visa / Amex");
    look(d, o, "Checkout's lead asked");
    let snap = d.w.snapshot();
    let asked = |sid: &str| snap.cards_of(sid).into_iter().filter(|c| c["tool_name"] == "AskUserQuestion").count();
    let cards = snap.cards_of(&d.lead());
    assert_eq!((cards.len(), asked(&o.lead)), (1, 0), "asked on Checkout only");
    let (id, q) = (cards[0]["id"].as_str().unwrap().to_string(), cards[0]["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string());
    assert!(d.w.hub().respond(&id, crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Amex" })), ..Default::default() }));
    d.w.settle();
    d.w.advance(1000);
    d.lead_says("Amex it is.");
    let checkout: String = d.sent(&d.lead()).concat();
    assert_eq!(checkout.matches("Amex").count(), 1, "your answer reached Checkout's lead once: {checkout}");
    assert!(!checkout.contains("Should the header stay"), "Shop's question went to Checkout's lead");
    turn(d, o);
    let after: Vec<String> = d.sent(&d.lead()).split_off(in_shop);
    assert!(!after.concat().contains("sold-out") && !after.concat().contains("Amex"), "Checkout's went to Shop's lead: {after:?}");
    look(d, o, "both answered");
}

/// Checkout's item changed the file Shop's already landed: it clashes, its session is told, and it lands with both.
/// Checkout's check runs on it; Shop's items never ran one.
fn clash_across(d: &mut Day, o: &mut Other, cart: &str) {
    turn(d, o);
    assert_eq!(d.ran("checked"), 0, "Shop's landing ran no check");
    d.writes(cart, "page.txt", "top, faster\nmiddle\nend\n");
    d.done(cart);
    assert_ne!(d.state(cart), "to_check", "a clash across Desks isn't landed: {}", d.it(cart));
    look(d, o, "Checkout's clashed with Shop's");
    super::super::team::git(&d.place(cart), &["reset", "-q", "--hard", "main"]);
    fixes(d, cart, "Cart is slow", "page.txt", "top, fixed and faster\nmiddle\nend\n");
    assert!(d.ran("checked") > 0, "Checkout's landing ran its check");
    turn(d, o);
    look(d, o, "Checkout's landed after Shop's");
}

/// Checkout's next item waits on Shop's: both Desks' Waits lists say so, and it starts once Shop's has landed.
fn waits_across(d: &mut Day, o: &mut Other, footer: &str) -> String {
    turn(d, o);
    let coupon = d.files("Coupon field is gone", Some(footer));
    d.is(&coupon, "queued", "it waits on the other Desk's item");
    let waits = d.desk()["waits"].to_string();
    assert!(waits.contains("Shop"), "its Waits list names the other Desk: {waits}");
    turn(d, o);
    assert!(d.desk()["waits"].as_array().unwrap().iter().any(|r| r["item"] == coupon.as_str()), "Shop sees it's waited on: {}", d.desk()["waits"]);
    look(d, o, "Checkout's waits on Shop's");
    fixes(d, footer, "Footer is cut off", "footer.txt", "whole\n");
    d.w.hub().desk_looks_right(footer).unwrap();
    d.ticks(2);
    d.is(&coupon, "working", "it started once Shop's was done");
    look(d, o, "Shop's landed, Checkout's started");
    coupon
}

/// Checkout is closed with an item at work: its work is kept, and Shop goes on. Opened again, the item is finished.
fn one_closed(d: &mut Day, o: &mut Other, coupon: &str) -> String {
    let menu = d.files("Menu flickers", None);
    d.writes(coupon, "coupon.txt", "half\n");
    look(d, o, "one at work on each");
    d.w.hub().desk_close(&o.project).unwrap();
    d.w.settle();
    ends(&d.w, &d.holder(coupon), "Stopped at a safe point.");
    d.ticks(6);
    d.look("Checkout closed");
    fixes(d, &menu, "Menu flickers", "menu.txt", "steady\n");
    d.look("Shop went on with Checkout closed");

    let r = crate::desk::hub::lead::desk_reopen_closed(d.w.hub(), &o.project, true, crate::hosted::Agent::Claude).unwrap();
    d.w.settle();
    o.lead = r["sid"].as_str().unwrap_or(&o.lead).to_string();
    turn(d, o);
    d.lead_says("I run Checkout again.");
    d.ticks(2);
    d.look("Checkout open again");
    // Its session closed with the Desk: the item says so, and its lead gives it to a new one, which has its work.
    d.is(coupon, "needs_resume", "its session closed with the Desk");
    d.lead_says(&format!("ROUTE: #{coupon} -> new | why: its session closed"));
    d.ticks(1);
    d.is(coupon, "working", "its item goes on");
    fixes(d, coupon, "Coupon field is gone", "coupon.txt", "back\n");
    d.look("Checkout's item landed");
    turn(d, o);
    menu
}
