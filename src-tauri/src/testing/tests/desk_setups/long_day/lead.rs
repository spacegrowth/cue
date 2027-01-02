//! The long day's lead: what you ask it, and what it answers. It files and hands out what it's asked for, and once its
//! memory is shortened it may file the last thing again, as a real one did (#2127).

use super::play::Play;
use super::steps::{Step, What};
use serde_json::json;

/// You ask for something: new, two at once, or again; or you add it on the Desk yourself.
pub(super) fn asks(p: &mut Play, s: Step) {
    match s.what {
        What::File => {
            let open = |p: &Play, n: usize| !matches!(p.state(n).as_str(), "" | "done");
            let after = (s.with % 2 == 1).then(|| p.t.wishes.keys().rev().copied().find(|n| *n != s.on && open(p, *n))).flatten();
            p.t.wish(s.on, after);
            p.tells_lead(&format!("The {} jumps about, please fix it (wish {})", noun(p, s.on), s.on));
        }
        What::Two => {
            // Its second has the number after its own.
            p.t.wish(s.on, None);
            p.t.wish(s.on + 1, None);
            p.tells_lead(&format!("The {} jumps (wish {}) and so does the {} (wish {})", noun(p, s.on), s.on, noun(p, s.on + 1), s.on + 1));
        }
        What::Add => {
            p.t.wish(s.on, None);
            let title = p.t.wishes[&s.on].title();
            let project = p.d.project.clone();
            p.d.w.hub().desk_add(&project, "bug", &title, "it's right", None).unwrap();
        }
        _ => {
            p.t.wishes.get_mut(&s.on).unwrap().asked += 1;
            p.tells_lead(&format!("The {} jumps again, please look once more (wish {})", noun(p, s.on), s.on));
        }
    }
}

fn noun(p: &Play, n: usize) -> String {
    p.t.wishes[&n].noun.to_lowercase()
}

/// The lines that file wish `n` and hand it out, in its own words or others. `why`: what sets it apart, once asked.
fn filed(p: &mut Play, n: usize, reworded: bool, why: &str) -> String {
    p.touch(super::rules::LINES);
    let w = &p.t.wishes[&n];
    let title = if reworded { w.reworded() } else { w.title() };
    let after = w.after.and_then(|a| p.id(a)).map(|a| format!(" | after: #{a}")).unwrap_or_default();
    format!("ITEM: bug | {title} | done when: it's right{why}\nROUTE: #new -> new{after} | why: next")
}

/// The numbers after each `mark` in `text`.
fn numbers(text: &str, mark: &str) -> Vec<String> {
    text.split(mark).skip(1).map(|r| r.chars().take_while(char::is_ascii_digit).collect::<String>()).filter(|n| !n.is_empty()).collect()
}

/// What the lead answers `texts`.
pub(super) fn answers(p: &mut Play, texts: &[String]) -> String {
    let mut out: Vec<String> = Vec::new();
    // What you write there is taken as your answer to what it asked before, once it's there (desk/hub/core/chat_answers.rs).
    // Written to it, not quoted in a notice of what you wrote to another.
    let to_it = |t: &String| !t.contains("Your ASK:") && p.t.yours.iter().any(|y| y.to_lead && t.contains(&y.words));
    if texts.iter().any(to_it) {
        p.t.answered.extend(p.t.lead_question.take());
    }
    for text in texts {
        // Your own words only: a notice may carry what you asked too.
        if text.starts_with("The ") && text.contains("(yours ") {
            for n in numbers(text, "(wish ").iter().filter_map(|n| n.parse::<usize>().ok()) {
                out.push(filed(p, n, false, ""));
                p.t.last_filed = Some(n);
            }
        }
        // Held back as maybe the same work as another from the same message: said again with how it differs, if it does.
        for (title, rest) in text.lines().filter_map(|l| l.strip_prefix("ITEM: ")?.split_once(" wasn't filed: the same message already gave #")) {
            let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Some(n) = p.t.wish_of(title).filter(|n| p.t.wishes[n].items.is_empty()) {
                out.push(filed(p, n, false, &format!(" | why: not #{id}, it's another page")));
            }
        }
        for id in numbers(text, "New item #") {
            p.touch(super::rules::LINES);
            out.push(format!("ROUTE: #{id} -> new | why: next"));
        }
        if text.starts_with("What next") {
            let q = format!("Which page is next, round {}?", p.t.next());
            out.push(format!("ASK: {q} | choices: Cart page / Front page"));
            p.t.lead_question = Some(q);
        }
        // You're Away: it's to settle that itself. One it asks as you've just written to it is shown to you still.
        if text.contains("Cue didn't show them this ASK") {
            p.t.lead_question = None;
        }
        if text.contains("Hand off: write a short note") {
            return "The note is in HANDOFF.md.".into();
        }
    }
    if let (Some(n), true) = (p.t.last_filed, std::mem::take(&mut p.t.refiles)) {
        let forgets = p.t.forgets_words;
        out.push(format!("You asked for this last.\n{}", filed(p, n, forgets, "")));
    }
    if out.is_empty() { "Noted.".into() } else { out.join("\n") }
}

pub(super) fn acts(p: &mut Play, s: Step) {
    let lead = p.d.lead();
    match s.what {
        What::LeadAsk => p.tells_lead("What next"),
        What::LeadAnswer => {
            let Some(q) = p.t.lead_question.take() else { return };
            let card = p.d.w.snapshot().cards_of(&lead).iter().find(|c| c["tool_input"]["questions"][0]["question"] == q.as_str()).map(|c| c["id"].as_str().unwrap().to_string());
            if std::env::var_os("CUE_DAY_PLAY").is_some() && card.is_none() {
                println!("    step {}: no card asks \"{q}\"", p.n);
            }
            p.touch(&lead);
            if let Some(card) = card {
                let d = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q.clone(): "Cart page" })), ..Default::default() };
                p.d.w.hub().respond(&card, d);
            }
            p.t.answered.push(q);
        }
        What::LeadCompacts => {
            (p.t.refiles, p.t.forgets_words) = (s.with % 3 != 0, s.with % 3 == 2);
            p.compacts(&lead);
        }
        What::Reroute => {
            let Some(id) = p.id(s.on) else { return };
            let other = |p: &Play, n: usize| n != s.on && matches!(p.state(n).as_str(), "working" | "to_check");
            let after = (s.with % 2 == 1).then(|| p.t.wishes.keys().rev().copied().find(|n| other(p, *n))).flatten().and_then(|n| p.id(n));
            let after = after.map(|a| format!(" | after: #{a}")).unwrap_or_default();
            let why = p.t.next();
            p.touch(super::rules::LINES);
            p.t.you_started.remove(&id);
            p.t.wishes.get_mut(&s.on).unwrap().said_done = None;
            p.begins(&lead);
            // Its turn goes on: what it filed earlier in it is read again with this.
            p.ends(&lead, &format!("ROUTE: #{id} -> new{after} | why: it's better so, for reason {why}"));
        }
        _ => {
            if let Some(new) = p.hands_off(&lead) {
                p.d.led_by(&new);
            }
        }
    }
}
