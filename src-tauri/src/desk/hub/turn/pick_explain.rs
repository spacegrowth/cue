//! A pick you couldn't tell apart (#2149): bare options, "A, B or C?", with nothing on what's being decided, what
//! each means, or where to see them. A holder's turn that asks for one with neither words on each option nor a link is
//! held back from your Inbox (`PickHold`) and its holder asked once for them; its next turn's end sends it
//! on, whatever it says. The lead's INBOX: and ASK: lines are read the same way (desk/hub/lead/inbox_rule.rs, said.rs).

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::desk::hub::core::desk::{kinded, Effects};
use crate::desk::hub::turn::pick::{option_run, pick_letters};
use crate::desk::parse::{self, Line};

/// An item's pick held back (`DeskItem::pick_hold`), kept flat with its other fields.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PickHold {
    /// Its holder asked you to pick from bare options, with no words on each and no link: Cue holds the pick back from
    /// your Inbox (the window hides its row) and asks it once for them; its next turn's end sends it on.
    #[serde(default, rename = "pick_held", skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Cue asked its holder for the words on its options once already, so it never asks again. Saved.
    #[serde(default, rename = "pick_asked", skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
}

/// Session `sid`'s turn said `text`: each item it holds that this turn asks you to pick from bare options, and wasn't
/// asked about before, is held and its holder asked for the words; one held since its last turn is sent on now.
pub(crate) fn pick_explained(st: &mut Store, sid: &str, text: &str, fx: &mut Effects) {
    let question = crate::desk::hub::stall::stall::question_for_you(text);
    let mine: Vec<String> = st.desk.items.iter().filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.id.clone()).collect();
    let next_said: Vec<String> = parse::lines(text).into_iter().filter_map(|l| if let Line::IfPicked { id, .. } = l { Some(st.desk.canon(&id)) } else { None }).collect();
    for id in mine {
        let Some(it) = st.desk.item_mut(&id) else { continue };
        // Picked, done or dropped while held: nothing left to hold.
        if !pick_open(it) {
            if it.pick_hold.held {
                it.pick_hold.held = false;
                fx.items.push(id);
            }
            continue;
        }
        if it.pick_hold.held {
            it.pick_hold.held = false;
            fx.items.push(id);
            continue;
        }
        let keys = options_asked(it, text, next_said.contains(&id), question.as_deref());
        if it.pick_hold.asked || keys.len() < 2 || explained(it, text, &keys) || linked(it, text) {
            continue;
        }
        (it.pick_hold.held, it.pick_hold.asked) = (true, true);
        let Some(to) = it.holder.as_ref().map(|h| h.to().to_string()) else { continue };
        fx.sends.push(kinded((to, ask_words(&id, &it.title, &keys)), crate::sessions::Kind::Note));
        fx.items.push(id);
    }
}

/// Whether item `it` can still be picked: not picked, done or dropped.
fn pick_open(it: &DeskItem) -> bool {
    it.picked.is_empty() && !matches!(it.state.as_str(), "done" | "dropped")
}

/// Whether item `it`'s pick is held back from you now (the needs-you sound stays quiet for it, hub/needs_sound.rs).
pub(crate) fn held_now(it: &DeskItem) -> bool {
    it.pick_hold.held && pick_open(it)
}

/// What Cue writes a holder whose pick it held.
pub(crate) fn ask_words(id: &str, title: &str, keys: &[String]) -> String {
    let first = keys.first().map_or("A", String::as_str);
    format!(
        "Desk item #{id} ({title}): you asked the owner to pick between {}, with nothing on what each means and no link, so Cue held it back: \
         the owner can't pick from bare options. Say in one plain sentence what's being decided, then what each option means, one line each \
         (\"{first}: …\"), and give its DESIGNS: #{id} <link> line or a link to the page that shows them; then ask again.",
        or_list(keys)
    )
}

/// "A, B or C".
fn or_list(keys: &[String]) -> String {
    match keys.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => keys.join(""),
    }
}

/// The options this turn asks you to pick between on `it`: its IF PICKED: lines said this turn for two or more named
/// options, or for "any" with a pick line naming two or more; else a question to you naming a run of them.
fn options_asked(it: &DeskItem, text: &str, said_next: bool, question: Option<&str>) -> Vec<String> {
    if said_next {
        let mut named: Vec<String> = Vec::new();
        for o in it.next.iter().filter(|n| n.option != "any").map(|n| n.option.to_ascii_uppercase()) {
            if !named.contains(&o) {
                named.push(o);
            }
        }
        if named.len() >= 2 {
            return named;
        }
        let picks = pick_letters(text);
        if it.next.iter().any(|n| n.option == "any") && picks.len() >= 2 {
            return picks;
        }
    }
    let which = |q: &str| q.trim_start().get(..5).is_some_and(|w| w.eq_ignore_ascii_case("which"));
    let keys = |q: &str| Some(pick_letters(q)).filter(|k| k.len() >= 2).or_else(|| which(q).then(|| option_run(q)));
    question.and_then(keys).filter(|k| k.len() >= 2).unwrap_or_default()
}

/// Every option has words: a line of the turn giving its meaning ("A: compact rows"), or an IF PICKED: title for it.
fn explained(it: &DeskItem, text: &str, keys: &[String]) -> bool {
    let said: Vec<String> = text.lines().filter_map(meaning_key).collect();
    let titled = |k: &String| it.next.iter().any(|n| n.option.eq_ignore_ascii_case(k) && !n.title.trim().is_empty());
    keys.iter().all(|k| said.iter().any(|s| s.eq_ignore_ascii_case(k)) || titled(k))
}

/// An http(s) designs link on the item, or one in the turn.
fn linked(it: &DeskItem, text: &str) -> bool {
    has_link(&it.designs) || has_link(text)
}

pub(crate) fn has_link(text: &str) -> bool {
    text.contains("http://") || text.contains("https://")
}

/// An option key: "B", "M2", "9", "10".
fn is_key(t: &str) -> bool {
    let number = (1..=2).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit());
    number || (1..=3).contains(&t.len()) && t.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && t.chars().skip(1).all(|c| c.is_ascii_digit())
}

/// The option a line gives the meaning of, as the window reads option words: "A: compact rows", "**B** — a strip",
/// "- C) a list", "4. calm list", "Option B is the strip". None for "B or C?" or "A new tab".
pub(crate) fn meaning_key(line: &str) -> Option<String> {
    let l = line.replace("**", "").replace('`', "");
    let l = l.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*' | '•' | '>' | '#'));
    let l = if l.len() > 7 && l.is_char_boundary(7) && l[..7].eq_ignore_ascii_case("option ") { l[7..].trim_start() } else { l };
    let key: String = l.chars().take_while(char::is_ascii_alphanumeric).collect();
    (is_key(&key) && means(&l[key.len()..], true)).then_some(key)
}

/// What follows a key says what it is: a mark (":", ")", a dash; "." too when `dot`) or "is", then words.
fn means(after: &str, dot: bool) -> bool {
    let a = after.trim_start();
    let rest = if let Some(r) = a.strip_prefix("is ").or_else(|| a.strip_prefix("= ")) {
        r
    } else if let Some(r) = a.strip_prefix([':', ')', '-', '\u{2014}', '\u{2013}']) {
        r
    } else if let Some(r) = a.strip_prefix('.').filter(|_| dot) {
        r
    } else {
        return false;
    };
    rest.trim_start().starts_with(char::is_alphabetic)
}

/// Whether `text` says what option `key` means ("B: a strip", "C — a list", "B) …", "B is …"), the key starting a line,
/// a sentence or an item of a list ("A: compact, B: a strip"): "Step 1: install it" says nothing of option 1.
fn says_meaning(text: &str, key: &str) -> bool {
    text.match_indices(key).any(|(at, _)| {
        let marks = ['*', '_', '`', '-', '•', ' ', '\t'];
        let lead = text[..at].trim_end_matches(marks);
        // "Option B is …": the word goes with its key.
        let lead = lead.strip_suffix("Option").or_else(|| lead.strip_suffix("option")).map_or(lead, |l| l.trim_end_matches(marks));
        let before = lead.chars().next_back().is_none_or(|c| matches!(c, '\n' | ',' | ';' | '.' | '?' | '!' | '(' | ':'));
        let before = before && text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        // Its bold or code marks go with it: "**B** — serif".
        let after = text[at + key.len()..].trim_start_matches(['*', '_', '`']);
        before && !text[at + key.len()..].starts_with(char::is_alphanumeric) && means(after, false)
    })
}

/// The options a message asks you to pick between with nothing on each and nowhere to see them: a run of two or more
/// keys ("B or C", "A, B or C", "1 to 10") on a line that reads as a choice (a "?" or a pick word on it; numbers only
/// beside a pick word), not each said what it means, and no link nor item number (#id). "and" joins no run here:
/// "Unlock Mac A and B" names two things to do, not a choice. Empty when it's fine.
pub(crate) fn bare_run(text: &str) -> Vec<String> {
    if has_link(text) || has_item_number(text) {
        return vec![];
    }
    // Whole words: "optional" and "picked up" ask nothing.
    let words = |l: &str| l.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).collect::<Vec<_>>();
    let picky = |l: &str| words(l).iter().any(|w| matches!(w.as_str(), "pick" | "choose" | "which" | "option" | "options" | "mock" | "mocks"));
    for line in text.split('\n').flat_map(|l| l.split_inclusive(['.', '?', '!'])) {
        let run = option_run(&line.replace(" and ", " ; "));
        let numbers = run.iter().all(|k| k.chars().all(|c| c.is_ascii_digit()));
        // A question between letters asks to choose only with "or" in it: "B or C?", not "Unlock M1, M2?".
        let choice = picky(line) || (!numbers && line.contains('?') && words(line).iter().any(|w| w == "or"));
        if run.len() >= 2 && choice && !run.iter().all(|k| says_meaning(text, k)) {
            return run;
        }
    }
    vec![]
}

fn has_item_number(text: &str) -> bool {
    text.match_indices('#').any(|(at, _)| text[at + 1..].starts_with(|c: char| c.is_ascii_digit()))
}

/// Why the lead's ASK can't go as it is: two or more of its choices are bare keys ("A / B / C") with no line on what
/// each does, the question doesn't say either, and it names no item (`item`, or #id) nor a link. None when it can go.
pub(crate) fn ask_refused(question: &str, choices: &[String], item: bool) -> Option<String> {
    if item || has_link(question) || has_item_number(question) {
        return None;
    }
    let bare: Vec<String> = choices
        .iter()
        .map(|c| parse::ask_choice(c))
        .filter(|(label, what)| what.is_empty() && is_key(strip_option(parse::plain_choice(label))))
        .map(|(label, _)| label)
        .filter(|l| !says_meaning(question, strip_option(parse::plain_choice(l))))
        .collect();
    (bare.len() >= 2).then(|| {
        format!(
            "Refused: ASK: {question}: its choices ({}) are bare, so the user can't tell what they're choosing. Say in the question, in one plain \
             sentence, what's being decided; give each choice its line on what it does after a dash (choices: {} — <what it means> / …); and \
             name the item (ASK: #<id> | …) or give the link to its designs. Then send it again.",
            bare.join(" / "),
            bare[0]
        )
    })
}

/// Lead `lsid`'s ASK line: a card asking you, or, while the owner is away (`back`: Some), kept to send back to it to
/// decide itself (#471). About an item of this Desk's: it shows on that item as waiting on you. One of bare choices
/// (`ask_refused`) does neither: why comes back, for the lead's answers.
type Ask = (String, Vec<String>, Option<String>);
pub(crate) fn ask_said(st: &Store, project: &str, lsid: &str, (question, choices, item): Ask, back: Option<&mut Vec<(String, Option<String>)>>, fx: &mut Effects) -> Option<String> {
    let item = item.map(|i| st.desk.canon(&i)).filter(|i| st.desk.item(i).is_some_and(|x| x.project == project));
    let no = ask_refused(&question, &choices, item.is_some());
    match back {
        _ if no.is_some() => {}
        Some(back) => back.push((question, item)),
        None => fx.asks.push((lsid.to_string(), project.to_string(), question, choices, item)),
    }
    no
}

fn strip_option(label: &str) -> &str {
    let l = label.trim();
    if l.len() > 7 && l.is_char_boundary(7) && l[..7].eq_ignore_ascii_case("option ") { l[7..].trim() } else { l }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::model::{FollowUp, Holder};

    fn held(designs: &str) -> (Store, DeskItem) {
        let mut st = Store::default();
        let it = DeskItem {
            id: "7".into(),
            title: "Mocks: the list".into(),
            state: "working".into(),
            designs: designs.into(),
            holder: Some(Holder { kind: "session".into(), sid: "s1".into(), name: "List".into(), ..Default::default() }),
            ..Default::default()
        };
        st.desk.items.push(it.clone());
        (st, it)
    }

    fn any_next(st: &mut Store) {
        st.desk.items[0].next = vec![FollowUp { option: "any".into(), kind: "feature".into(), title: String::new(), by: "me".into(), ..Default::default() }];
    }

    const BARE: &str = "The mocks are up.\nPick one: A, B or C.\nIF PICKED: #7 | any | feature | Build the picked list | by: me";

    #[test]
    fn a_bare_pick_is_held_and_its_holder_asked_once() {
        let (mut st, _) = held("");
        any_next(&mut st);
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", BARE, &mut fx);
        let it = &st.desk.items[0];
        assert!(it.pick_hold.held && it.pick_hold.asked);
        assert_eq!(fx.sends.len(), 1);
        let words = &fx.sends[0].1;
        assert!(words.contains("#7") && words.contains("A, B or C") && words.contains("bare options") && words.contains("\"A: …\"") && words.contains("DESIGNS: #7"), "{words}");
        // Its next turn's end sends it on, whatever it says; and it's never asked again.
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", BARE, &mut fx);
        assert!(!st.desk.items[0].pick_hold.held && st.desk.items[0].pick_hold.asked && fx.sends.is_empty());
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", BARE, &mut fx);
        assert!(!st.desk.items[0].pick_hold.held && fx.sends.is_empty());
        // A Send back that clears its options lets it be asked again.
        st.desk.items[0].mark_reopened();
        assert!(!st.desk.items[0].pick_hold.asked);
    }

    /// The window reads `pick_held` on the item itself; nothing is written while nothing is held.
    #[test]
    fn the_window_sees_pick_held_on_the_item() {
        let (_, mut it) = held("");
        assert!(serde_json::to_value(&it).unwrap().get("pick_held").is_none());
        it.pick_hold = PickHold { held: true, asked: true };
        let v = serde_json::to_value(&it).unwrap();
        assert_eq!((v["pick_held"].as_bool(), v["pick_asked"].as_bool()), (Some(true), Some(true)));
        assert_eq!(serde_json::from_value::<DeskItem>(v).unwrap().pick_hold, it.pick_hold);
    }

    #[test]
    fn words_on_each_option_or_a_link_let_it_through() {
        let explained = format!("{BARE}\nA: compact rows\n**B** — a strip across the top\n- C) a calm list");
        let linked = format!("{BARE}\nThey're at https://example.com/mocks");
        for (designs, text) in [("", explained.as_str()), ("", linked.as_str()), ("https://example.com/canvas", BARE)] {
            let (mut st, _) = held(designs);
            any_next(&mut st);
            let mut fx = Effects::default();
            pick_explained(&mut st, "s1", text, &mut fx);
            assert!(!st.desk.items[0].pick_hold.held && fx.sends.is_empty(), "{text}");
        }
        // Words for two of three isn't all.
        let (mut st, _) = held("");
        any_next(&mut st);
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", &format!("{BARE}\nA: compact rows\nB: a strip"), &mut fx);
        assert!(st.desk.items[0].pick_hold.held);
    }

    #[test]
    fn a_question_naming_options_counts_and_a_turn_asking_nothing_doesnt() {
        let (mut st, _) = held("");
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", "All three are ready. Which do you pick: 1, 2 or 3?", &mut fx);
        assert!(st.desk.items[0].pick_hold.held);
        let (mut st, _) = held("");
        pick_explained(&mut st, "s1", "Both work.\nWhich one: A or B?", &mut Effects::default());
        assert!(st.desk.items[0].pick_hold.held);
        let (mut st, _) = held("");
        any_next(&mut st);
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", "Still building the strip.", &mut fx);
        assert!(!st.desk.items[0].pick_hold.held && fx.sends.is_empty());
    }

    #[test]
    fn option_words_as_the_window_reads_them() {
        for (line, key) in [("A: compact rows", "A"), ("**B** — a strip", "B"), ("- C) a list", "C"), ("4. calm list", "4"), ("Option M2 is the dense one", "M2")] {
            assert_eq!(meaning_key(line).as_deref(), Some(key), "{line}");
        }
        for line in ["B or C?", "A new tab", "A", "- C) …", "10 things"] {
            assert_eq!(meaning_key(line), None, "{line}");
        }
    }

    #[test]
    fn bare_runs_in_a_message() {
        assert_eq!(bare_run("Which one?\nB or C? Both are ready."), vec!["B", "C"]);
        assert_eq!(bare_run("Pick a mock: 1 to 4?"), vec!["1", "2", "3", "4"]);
        for fine in ["Which one? #12's footer: B or C?", "Which one? B or C? https://example.com/m", "Which footer? B: serif, C: sans.", "Serif or sans for the footer?", "Takes 1 or 2 days?"] {
            assert!(bare_run(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn a_needs_line_naming_several_things_isnt_a_pick() {
        for fine in ["Unlock Mac A and B", "Sign in on A, B and C", "M1 or M2", "needs: sign in on A and B?", "needs: sign in on Mac A, B optional", "Mac A, B picked up?", "Unlock M1, M2?"] {
            assert!(bare_run(fine).is_empty(), "{fine}");
        }
        assert_eq!(bare_run("M1 or M2?"), vec!["M1", "M2"]);
    }

    /// Words on an option count where they start a line or an item of a list, never inside other words.
    #[test]
    fn unrelated_words_after_a_key_explain_nothing() {
        assert_eq!(bare_run("Step 1: install it. Pick 1 or 2?"), vec!["1", "2"]);
        assert_eq!(bare_run("Which one?\n**B** — serif\nOption C is sans\nB or C?"), Vec::<String>::new());
        assert!(ask_refused("Step 1: install it. Which one?", &["1".into(), "2".into()], false).is_some());
    }

    /// Held, then picked, done or dropped: the hold goes at the holder's next turn, and it's never held meanwhile.
    #[test]
    fn a_hold_ends_once_its_item_is_picked_or_closed() {
        for (state, picked) in [("done", ""), ("dropped", ""), ("working", "B")] {
            let (mut st, _) = held("");
            any_next(&mut st);
            pick_explained(&mut st, "s1", BARE, &mut Effects::default());
            assert!(held_now(&st.desk.items[0]));
            (st.desk.items[0].state, st.desk.items[0].picked) = (state.into(), picked.into());
            assert!(!held_now(&st.desk.items[0]), "quiet no more: {state} {picked}");
            pick_explained(&mut st, "s1", "PICKED: #7 | B", &mut Effects::default());
            assert!(!st.desk.items[0].pick_hold.held, "{state} {picked}");
        }
    }

    #[test]
    fn only_its_holder_sets_or_clears_the_hold() {
        let (mut st, _) = held("");
        any_next(&mut st);
        let mut fx = Effects::default();
        pick_explained(&mut st, "other", BARE, &mut fx);
        assert!(!st.desk.items[0].pick_hold.asked && fx.sends.is_empty());
        st.desk.items[0].pick_hold = PickHold { held: true, asked: true };
        pick_explained(&mut st, "other", "Anything.", &mut fx);
        assert!(st.desk.items[0].pick_hold.held, "another session's turn doesn't send it on");
    }

    #[test]
    fn named_options_with_their_own_titles_are_explained_and_repeats_name_once() {
        let follow = |o: &str, title: &str| FollowUp { option: o.into(), kind: "feature".into(), title: title.into(), by: "me".into(), ..Default::default() };
        let text = "Pick one.\nIF PICKED: #7 | A | feature | Compact rows | by: me\nIF PICKED: #7 | B | feature | A strip on top | by: me";
        let (mut st, _) = held("");
        st.desk.items[0].next = vec![follow("A", "Compact rows"), follow("B", "A strip on top")];
        let mut fx = Effects::default();
        pick_explained(&mut st, "s1", text, &mut fx);
        assert!(!st.desk.items[0].pick_hold.held && fx.sends.is_empty());
        let (mut st, _) = held("");
        st.desk.items[0].next = vec![follow("A", " "), follow("B", ""), follow("a", "")];
        assert_eq!(options_asked(&st.desk.items[0], text, true, None), vec!["A", "B"]);
        pick_explained(&mut st, "s1", text, &mut fx);
        assert!(st.desk.items[0].pick_hold.held && fx.sends[0].1.contains("between A or B,"), "{:?}", fx.sends);
    }

    #[test]
    fn a_done_dropped_or_picked_item_is_never_held() {
        for (state, picked) in [("done", ""), ("dropped", ""), ("working", "B")] {
            let (mut st, _) = held("");
            any_next(&mut st);
            (st.desk.items[0].state, st.desk.items[0].picked) = (state.into(), picked.into());
            let mut fx = Effects::default();
            pick_explained(&mut st, "s1", BARE, &mut fx);
            assert!(!st.desk.items[0].pick_hold.held && fx.sends.is_empty(), "{state} {picked}");
        }
    }

    #[test]
    fn the_check_runs_as_any_session_ends_its_turn() {
        let (mut st, _) = held("");
        let mut fx = Effects::default();
        crate::desk::hub::turn::heard::any_session_said(&mut st, "s1", "Both work.\nWhich one: A or B?", 0, &mut fx);
        assert!(st.desk.items[0].pick_hold.held && fx.sends.iter().any(|s| s.1.contains("bare options")));
    }

    #[test]
    fn other_alphabets_dont_break_it() {
        for line in ["Ä: ein Balken", "B — è la barra", "\u{201c}Which one: A or B?", "ÄÖ or Ü?", "é#1", "B\u{2014}", "#"] {
            let _ = (meaning_key(line), bare_run(line), says_meaning(line, "B"), has_item_number(line));
        }
        assert_eq!(meaning_key("B — è la barra").as_deref(), Some("B"));
        assert_eq!(bare_run("\u{201c}Which one: A or B?"), vec!["A", "B"]);
        assert!(says_meaning("Ä: x, B — è la barra", "B"));
        let (mut st, _) = held("");
        pick_explained(&mut st, "s1", "\u{201c}Which one: A or B?\u{201d}", &mut Effects::default());
    }

    #[test]
    fn an_ask_of_bare_letters_goes_back() {
        let bare = ["A".to_string(), "B".into(), "Option C".into()];
        let no = ask_refused("Which one?", &bare, false).unwrap();
        assert!(no.starts_with("Refused: ASK: Which one?") && no.contains("A / B / Option C") && no.contains("ASK: #<id>"), "{no}");
        assert_eq!(ask_refused("Which one?", &bare, true), None);
        assert_eq!(ask_refused("Which one for #12?", &bare, false), None);
        assert_eq!(ask_refused("Which header? A: compact, B: strip, C: list", &bare, false), None);
        assert_eq!(ask_refused("Which one?", &["A — compact rows".into(), "B — a strip".into()], false), None);
        assert_eq!(ask_refused("Merge?", &["Merge now (Recommended)".into(), "Wait".into()], false), None);
        // While you're Away (`back`): a refused ASK isn't kept to send back, nor asked; its why comes back instead.
        let (st, mut back, mut fx) = (Store::default(), Vec::new(), Effects::default());
        let no = ask_said(&st, "p", "l1", ("Which one?".into(), vec!["A".into(), "B".into()], None), Some(&mut back), &mut fx);
        assert!(no.is_some_and(|n| n.starts_with("Refused: ASK: Which one?")) && back.is_empty() && fx.asks.is_empty());
        let fine = ask_said(&st, "p", "l1", ("Which one?".into(), vec!["A — compact rows".into(), "B — a strip".into()], None), Some(&mut back), &mut fx);
        assert!(fine.is_none() && back.len() == 1 && fx.asks.is_empty());
    }
}
