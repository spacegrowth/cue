//! A dialog's choice made from Cue: its card shows the choices Cue read off the session's screen (dialog.rs), and
//! picking one presses its number there, as you would. Nothing is pressed unless that same question is still on the
//! screen, and what comes after it (the next question, or a screen only the terminal can answer, as the code
//! `/login` asks for) takes its place on the card.

use super::dialog::Dialog;
use crate::hub::Hub;
use crate::model::Origin;
use serde_json::json;

/// How long the terminal has to move on from the question once its number is pressed.
const MOVES_ON_MS: u64 = 2500;
/// How long after that for what it shows next to be drawn.
const NEXT_MS: u64 = 1500;

/// The same question, wherever its cursor is.
fn same(a: &Dialog, b: &Dialog) -> bool {
    a.title == b.title && a.options == b.options
}

/// Pick choice `n` (from 1) of the dialog card `id` shows; what was picked, or why it wasn't.
pub(crate) fn choose(hub: &Hub, id: &str, n: usize) -> Result<String, String> {
    let (o, asked) = claim(hub, id, n)?;
    let now = hub.keys().dialog_on(&o);
    if !now.as_ref().is_some_and(|d| same(d, &asked)) {
        show(hub, id, now);
        return Err("its terminal shows something else now, so nothing was pressed".into());
    }
    let next = match press(hub, &o, &asked, n) {
        Ok(next) => next,
        Err(e) => {
            show(hub, id, Some(asked));
            return Err(e);
        }
    };
    let chose = format!("chose “{}”", asked.options[n - 1]);
    // Still asking, by Claude Code's own list, with its input box not back: a screen only its terminal answers.
    let asks = |sid: &str| crate::logs::live::claude().iter().any(|q| q.session_id == sid && q.status == "waiting");
    if next.is_none() && (hub.keys().box_empty(&o) == Some(true) || !o.machine.is_empty() || !asks(&o.session_id)) {
        hub.finish(id, "answered", &chose);
        return Ok(chose);
    }
    hub.write(|st| st.sessions.note_decision(&o.session_id, &chose, crate::config::context_keep()));
    show(hub, id, next);
    Ok(chose)
}

/// Card `id`'s session and dialog, marked as being answered with choice `n`, so a second click presses nothing more.
fn claim(hub: &Hub, id: &str, n: usize) -> Result<(Origin, Dialog), String> {
    let claimed = hub.write(|st| {
        let it = st.items.iter_mut().find(|i| i.id == id && i.kind == "terminal").ok_or("it isn't asking any more")?;
        let d: Dialog = serde_json::from_value(it.tool_input["dialog"].clone()).map_err(|_| "Cue can't see its choices: answer it in its terminal")?;
        if !(1..=d.options.len()).contains(&n) {
            return Err(format!("it has no choice {n}"));
        }
        if !it.tool_input["choosing"].is_null() {
            return Err("already answering it".into());
        }
        it.tool_input["choosing"] = json!(n);
        Ok((it.origin.clone(), d))
    })?;
    hub.changed();
    Ok(claimed)
}

/// Press `n` for `asked`, and Enter when that only moved the cursor to it; the question on the screen after it, if any.
fn press(hub: &Hub, o: &Origin, asked: &Dialog, n: usize) -> Result<Option<Dialog>, String> {
    let keys = hub.keys();
    let moved_on = || crate::clock::within(MOVES_ON_MS, 100, || !keys.dialog_on(o).is_some_and(|d| same(&d, asked)));
    keys.press_number(o, n)?;
    if !moved_on() {
        if keys.dialog_on(o).is_some_and(|d| same(&d, asked) && d.selected == n - 1) {
            keys.press_enter(o)?;
        }
        if !moved_on() {
            return Err(format!("Cue pressed {n}, but its question is still there: answer it in its terminal"));
        }
    }
    let mut next = None;
    crate::clock::within(NEXT_MS, 100, || {
        next = keys.dialog_on(o);
        next.is_some() || keys.box_empty(o) == Some(true)
    });
    Ok(next)
}

/// Card `id` as its terminal is now: `dialog`'s title and choices, or none Cue can answer (it sends you there).
fn show(hub: &Hub, id: &str, dialog: Option<Dialog>) {
    hub.write(|st| {
        let Some(it) = st.items.iter_mut().find(|i| i.id == id) else { return };
        if let Some(d) = dialog.as_ref().filter(|d| !d.title.is_empty()) {
            it.message = format!("Asking in its terminal: {}", d.title);
        }
        it.tool_input = dialog.map_or(json!({}), |d| json!({ "dialog": d }));
    });
    hub.changed();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Key, World};
    use serde_json::Value;

    /// Claude Code's `/login`, as its terminal shows it (#1952).
    const LOGIN: &str = "\
❯ /login

────────────────────────────────────────────────────────────────────────────────
  Login

  Claude Code can be used with your Claude subscription or billed based on API usage through your Console account.

  Select login method:

  ❯ 1. Claude account with subscription · Individual, Team, or Enterprise
    2. Anthropic Console account · API usage billing
    3. 3rd-party platform · Amazon Bedrock, Microsoft Foundry, or Vertex AI

";

    fn dialog(title: &str, options: &[&str]) -> Dialog {
        Dialog { title: title.into(), options: options.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    /// Session "a" at its prompt with the login question open in its terminal, and its card.
    fn asking(w: &World) -> String {
        w.session("a").prompt("start").stop("Done.");
        w.terminal.pane("a", |p| p.dialog = super::super::dialog::parse(LOGIN));
        w.session("a").terminal_ask("Waiting in its terminal: dialog open");
        let card = w.snapshot().card("a").clone();
        assert_eq!(card["message"], "Asking in its terminal: Login");
        assert_eq!(card["tool_input"]["dialog"]["options"].as_array().unwrap().len(), 3, "read off its screen: {card}");
        card["id"].as_str().unwrap().to_string()
    }

    /// Claude Code's own list saying session "a" waits on you.
    fn listed_waiting() {
        let (session_id, harness) = ("a".to_string(), "claude".to_string());
        crate::logs::live::set_claude(vec![crate::logs::live::Quiet { session_id, harness, name: String::new(), generated: false, cwd: "/work/a".into(), pid: std::process::id() as i32, status: "waiting".into(), waiting_for: "dialog open".into(), since_ms: 1 }]);
    }

    fn numbers(w: &World) -> Vec<Key> {
        w.terminal.keys("a")
    }

    #[test]
    fn each_login_choice_presses_its_own_number_and_closes_the_card() {
        for (n, says) in [(1, "Claude account with subscription"), (2, "Anthropic Console account"), (3, "3rd-party platform")] {
            let w = World::new();
            let id = asking(&w);
            let chose = choose(&w.hub(), &id, n).unwrap();
            assert!(chose.starts_with(&format!("chose “{says}")), "{chose}");
            assert_eq!(numbers(&w), [Key::Number(n)], "its number, and no Enter into what comes next");
            let s = w.snapshot();
            assert!(s.cards_of("a").is_empty());
            assert_eq!(s.history(&id)["outcome"], chose.as_str());
            assert_eq!(s.state("a"), "waiting", "back at its prompt");
        }
    }

    #[test]
    fn a_number_that_only_moves_the_cursor_is_followed_by_enter() {
        let w = World::new();
        let id = asking(&w);
        w.terminal.pane("a", |p| p.picks_at_enter = true);
        choose(&w.hub(), &id, 2).unwrap();
        assert_eq!(numbers(&w), [Key::Number(2), Key::Enter]);
    }

    #[test]
    fn the_next_question_takes_its_place_on_the_card() {
        let w = World::new();
        let id = asking(&w);
        w.terminal.pane("a", |p| p.then = Some(dialog("Trust this device?", &["Yes", "No"])));
        choose(&w.hub(), &id, 1).unwrap();
        let card = w.snapshot().card("a").clone();
        assert_eq!((card["message"].as_str(), card["tool_input"]["dialog"]["options"][1].as_str()), (Some("Asking in its terminal: Trust this device?"), Some("No")));
        assert_eq!(card["tool_input"]["choosing"], Value::Null, "its own choices can be picked");
        choose(&w.hub(), &id, 2).unwrap();
        assert_eq!(numbers(&w), [Key::Number(1), Key::Number(2)]);
    }

    /// The code `/login` asks you to paste: no choices to show, but it still waits on you.
    #[test]
    fn a_screen_only_the_terminal_answers_keeps_the_card_and_sends_you_there() {
        let w = World::new();
        let id = asking(&w);
        listed_waiting();
        choose(&w.hub(), &id, 1).unwrap();
        let card = w.snapshot().card("a").clone();
        assert_eq!((card["id"].as_str(), &card["tool_input"]["dialog"]), (Some(id.as_str()), &Value::Null));
    }

    #[test]
    fn nothing_is_pressed_when_the_terminal_shows_another_question_or_none() {
        let w = World::new();
        let id = asking(&w);
        w.terminal.pane("a", |p| p.dialog = Some(dialog("Delete everything?", &["Yes", "No"])));
        assert!(choose(&w.hub(), &id, 1).unwrap_err().contains("nothing was pressed"));
        assert_eq!(w.snapshot().card("a")["tool_input"]["dialog"]["title"], "Delete everything?", "the card shows what's there now");
        w.terminal.pane("a", |p| p.dialog = None);
        assert!(choose(&w.hub(), &id, 1).is_err());
        assert!(choose(&w.hub(), &id, 1).is_err(), "its card has no choices now");
        assert!(choose(&w.hub(), "gone", 1).is_err());
        assert!(numbers(&w).is_empty());
    }

    #[test]
    fn a_second_click_while_the_first_is_going_in_presses_nothing() {
        let w = World::new();
        let id = asking(&w);
        let (_, asked) = claim(&w.hub(), &id, 1).unwrap();
        assert_eq!(choose(&w.hub(), &id, 2).unwrap_err(), "already answering it");
        assert!(numbers(&w).is_empty());
        show(&w.hub(), &id, Some(asked));
        assert_eq!(choose(&w.hub(), &id, 4).unwrap_err(), "it has no choice 4");
        assert!(choose(&w.hub(), &id, 2).is_ok());
    }
}
