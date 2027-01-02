//! A waiting item you start yourself stays started (#2197): its lead, its memory shortened, says the route it gave
//! before again, and the session at work on it carries on. A route given on purpose afterwards still moves it.

use super::rig::{Day, Setup};

/// The Desk with "Footer" waiting after "Header" for a new session, then started by you: (the Desk, both items, the
/// session at work on the footer).
fn started(name: &'static str) -> (Day, String, String, String) {
    let d = Day::start(Setup::alone(name));
    let header = d.files("Header jumps", None);
    let footer = d.files("Footer is cut off", Some(&header));
    d.is(&footer, "queued", "it waits for the first");
    d.act(&footer, "start_now", "");
    d.is(&footer, "working", "you started it");
    let h = d.holder(&footer);
    // Past the minutes in which a session just started for an item keeps it whatever is said (#656).
    d.takes(&h);
    d.minutes(12);
    (d, header, footer, h)
}

/// The route the lead gave as it filed the footer, its reason `why`.
fn route(to: &str, header: &str, why: &str) -> String {
    format!("ROUTE: {to} -> new | after: #{header} | why: {why}")
}

/// The reason `Day::files` gives.
const FIRST: &str = "next";

/// The footer is at work still, with `h`, which was told nothing since its `from`th message.
fn carries_on(d: &Day, footer: &str, h: &str, from: usize, what: &str) {
    d.is(footer, "working", what);
    assert_eq!(d.holder(footer), h, "{what}: the same session");
    assert!(d.it(footer)["after"].is_null(), "{what}: it waits for nothing: {}", d.it(footer));
    assert_eq!(d.sent(h).len(), from, "{what}: its session isn't told to stop: {:?}", d.sent(h));
}

/// How often the lead was told since its `from`th message that you started the footer.
fn told(d: &Day, footer: &str, from: usize) -> usize {
    let sent = d.sent(&d.lead());
    sent[from..].iter().map(|t| t.matches(&format!("#{footer} is at work already: the owner started it themselves")).count()).sum()
}

#[test]
fn the_leads_older_route_said_again_never_stops_what_you_started() {
    let (mut d, header, footer, h) = started("Started by you");
    let (at, lead) = (d.sent(&h).len(), d.sent(&d.lead()).len());
    let again = route(&format!("#{footer}"), &header, FIRST);
    d.w.hub().write(|st| st.sessions.set_compacted(&d.lead(), crate::clock::now_ms() + 1));
    d.lead_says(&format!("Filing what was asked.\nITEM: bug | Footer is cut off | done when: it's right\n{}", route("#new", &header, FIRST)));
    carries_on(&d, &footer, &h, at, "filed and routed again");
    assert_eq!(told(&d, &footer, lead), 1, "told who started it: {:?}", d.sent(&d.lead()));
    d.lead_says(&format!("As planned.\n{again}"));
    carries_on(&d, &footer, &h, at, "said by its number");
    d.restart();
    let after = d.sent(&h).len();
    d.lead_says(&format!("Once more.\n{again}"));
    carries_on(&d, &footer, &h, after, "said again after Cue restarted");
    assert_eq!(told(&d, &footer, lead), 1, "told once: {:?}", d.sent(&d.lead()));
}

/// Filed again as new, in a turn that answers nothing you wrote: it doesn't know of your start, whatever its reason.
#[test]
fn filed_again_as_new_with_its_reason_in_other_words_it_carries_on_too() {
    let (d, header, footer, h) = started("Started by you, reworded");
    let (at, lead) = (d.sent(&h).len(), d.sent(&d.lead()).len());
    d.lead_says(&format!("Filing.\nITEM: bug | Footer is cut off | done when: it's right\n{}", route("#new", &header, "both change the page")));
    carries_on(&d, &footer, &h, at, "filed again");
    assert_eq!(told(&d, &footer, lead), 1);
}

#[test]
fn a_route_given_on_purpose_afterwards_still_moves_it() {
    let (d, header, footer, h) = started("Started by you, moved on purpose");
    let lead = d.sent(&d.lead()).len();
    d.lead_says(&route(&format!("#{footer}"), &header, "the header's fix moves the footer too"));
    d.is(&footer, "queued", "back in line on purpose");
    assert_eq!(d.it(&footer)["after"], header.as_str());
    assert!(d.w.hosted.interrupted().contains(&h), "its session is stopped");
    assert_eq!(told(&d, &footer, lead), 0);
}

/// The turn that filed the item goes on, so its ITEM line is read again with the new route: on purpose all the same.
#[test]
fn a_route_by_its_number_in_the_turn_that_filed_it_still_moves_it() {
    let (d, header, footer, _) = started("Started by you, moved in the same turn");
    let filed = format!("ITEM: bug | Footer is cut off | done when: it's right\n{}", route("#new", &header, FIRST));
    d.lead_says(&format!("{filed}\n\n\n{}", route(&format!("#{footer}"), &header, "the header's fix moves the footer too")));
    d.is(&footer, "queued", "back in line on purpose");
}

/// A waiting item you give to a session yourself is the same start by hand.
#[test]
fn an_item_you_gave_to_a_session_stays_with_it() {
    let d = Day::start(Setup::alone("Given by you"));
    let header = d.files("Header jumps", None);
    let menu = d.files("Menu flickers", None);
    let footer = d.files("Footer is cut off", Some(&header));
    let h = d.holder(&menu);
    d.w.hub().desk_give(&footer, &h).unwrap();
    d.w.settle();
    let (at, lead) = (d.sent(&h).len(), d.sent(&d.lead()).len());
    d.lead_says(&route(&format!("#{footer}"), &header, FIRST));
    carries_on(&d, &footer, &h, at, "the older route again");
    assert_eq!(told(&d, &footer, lead), 1);
}

/// A route from before your start, to the session that has the item now, leaves your start standing too.
#[test]
fn an_older_route_to_the_session_at_work_keeps_your_start() {
    let d = Day::start(Setup::alone("Started by you, routed to its own session"));
    let header = d.files("Header jumps", None);
    let menu = d.files("Menu flickers", None);
    let footer = d.files("Footer is cut off", Some(&header));
    let h = d.holder(&menu);
    let to_it = format!("ROUTE: #{footer} -> sid:{h} | why: it knows the page");
    d.lead_says(&to_it);
    d.w.hub().desk_give(&footer, &h).unwrap();
    d.w.settle();
    d.lead_says(&format!("Again.\n{to_it}"));
    let at = d.sent(&h).len();
    d.lead_says(&route(&format!("#{footer}"), &header, FIRST));
    carries_on(&d, &footer, &h, at, "the route from before that");
}
