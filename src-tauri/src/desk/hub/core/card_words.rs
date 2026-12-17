//! Your own words typed on Cue's Yes / No card in a lead's chat (#651, #880), split from desk.rs: a plain no is its
//! No, a question keeps it open, anything else answers it in your words; the lead is told either way.

use crate::desk::hub::prelude::*;
use serde_json::Value;

impl Hub {
    /// Your words `text` typed on Cue's own Yes / No card `id` in a lead's chat, which aren't one of its choices
    /// (#651): never taken as a yes. A plain no ("no", "nope", "no thanks") is its No (#880). A question ("what does
    /// it mean?") keeps the card open, your words kept on it, for its Yes or No once the lead has answered you (#651).
    /// Anything else answers it in your words (#880): the card closes, nothing changes (as a no would), and the lead
    /// is told it can ask again. Either way the words go to the lead, who answers you in its chat. False when `id`
    /// isn't such a card (then the words go as they would).
    pub(crate) fn desk_card_words(&self, id: &str, text: &str) -> bool {
        let text = text.trim();
        let now = now_ms();
        let Some((lead, question, push)) = self.read(|st| {
            let it = st.items.iter().find(|i| i.id == id && i.desk && i.status == "pending" && ["desk_push", "desk_old", "desk_lands", "desk_disk"].iter().any(|k| i.tool_input.get(*k).is_some_and(|v| !v.is_null())))?;
            Some((it.origin.session_id.clone(), it.tool_input.pointer("/questions/0/question").and_then(Value::as_str).unwrap_or("").to_string(), it.tool_input.get("desk_push").cloned()))
        }) else { return false };
        if text.is_empty() {
            return true;
        }
        if plain_no(text) {
            let d = Decision { behavior: "allow".into(), answers: Some(json!({ question.as_str(): "No" })), ..Default::default() };
            return self.desk_answered(id, &d);
        }
        // A question anywhere in them ("what does it mean? what do i do"), pictures' paths left out.
        let open = crate::desk::your_words(text).0.contains('?');
        if open {
            self.write(|st| {
                if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                    if !it.tool_input["desk_said"].is_array() {
                        it.tool_input["desk_said"] = json!([]);
                    }
                    if let Some(all) = it.tool_input["desk_said"].as_array_mut() {
                        all.push(json!({ "text": text, "at": now }));
                    }
                }
            });
        } else {
            let shown: String = text.lines().next().unwrap_or("").chars().take(200).collect();
            self.finish(id, "answered", &format!("answered in your words: {shown}"));
            // A push card answered in words: no yes, so its held starts go as a no would.
            self.desk_push_card_closed(push);
        }
        self.changed();
        let words = card_words(&question, text, open);
        self.later(0, move |h| {
            // Your own typed words: yours, never Cue's (#837).
            if let Err(e) = h.send_to_session(&lead, &words, &[], false) {
                eprintln!("cue: desk: couldn't send the lead your words on Cue's question: {e}");
            }
        });
        true
    }
}

/// What the lead is told when you write your own words on Cue's Yes / No card `question` (#651).
pub(crate) fn card_words(question: &str, text: &str, open: bool) -> String {
    if open {
        return format!("On Cue's question in your chat (\"{question}\"), the user wrote: \"{text}\"\nThe question is still open and waits for their Yes or No: Cue took neither. Answer them here in plain words (what it means, what each choice does, what you'd pick); don't answer it for them.");
    }
    format!("On Cue's question in your chat (\"{question}\"), the user wrote: \"{text}\"\nCue took that as their answer: the question is closed and nothing changed. Do what their words ask; if it still needs their yes, ask it again.")
}

/// Words typed on a Yes / No card that are a plain no (#880): "no", "nope", "nah", "no thanks", "not now", "don't".
pub(crate) fn plain_no(text: &str) -> bool {
    let t = text.trim().trim_end_matches(['.', '!']).trim().to_lowercase();
    matches!(t.as_str(), "no" | "n" | "nope" | "nah" | "no thanks" | "no thank you" | "not now" | "don't" | "dont" | "don't do it" | "leave it" | "keep it")
}
