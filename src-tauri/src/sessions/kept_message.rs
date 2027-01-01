//! Messages you sent while it was busy: kept in Cue for when its turn ends, or queued in its box.

use super::delivery::record;
use super::Sessions;
use crate::model::{now_ms, Exchange};

impl Sessions {
    /// Keep a message for when its turn ends; one already kept gets this one added after it.
    pub fn hold(&mut self, session_id: &str, text: &str, images: Vec<String>) {
        self.hold_unmarked(session_id, text, images);
        self.mark_held_own(session_id);
        self.held_part(session_id, text);
        self.mark_held_by_you(session_id, text);
    }

    fn hold_unmarked(&mut self, session_id: &str, text: &str, images: Vec<String>) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        match &mut s.held {
            Some(h) => {
                h.text = [h.text.as_str(), text].iter().filter(|t| !t.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n\n");
                h.images.extend(images);
            }
            None => s.held = Some(Exchange { role: "you".into(), text: text.to_string(), at_ms: now_ms(), images, from: String::new(), from_sid: String::new(), unsent: false, pending: false, no_wake: false, joined: false, delivery: vec![], voice: false, decision: false, status_ask: None, written_ms: 0, cue: false, kind: String::new(), cue_parts: vec![], ..Default::default() }),
        }
    }

    /// Put back a kept message that couldn't be sent: before anything kept since, as it was first.
    pub fn hold_back(&mut self, session_id: &str, text: &str, images: Vec<String>) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        match &mut s.held {
            Some(h) => {
                h.text = [text, h.text.as_str()].iter().filter(|t| !t.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n\n");
                h.images = images.into_iter().chain(std::mem::take(&mut h.images)).collect();
                self.held_part(session_id, text);
                self.mark_held_own(session_id);
                self.mark_held_by_you(session_id, text);
            }
            None => self.hold(session_id, text, images),
        }
    }

    /// The kept message couldn't be sent (its terminal gone, it's asking something first): marked so, with why,
    /// so its bubble says it instead of promising it goes when the turn ends. Sent later, the mark goes with it.
    pub fn held_failed(&mut self, session_id: &str, why: &str) {
        if let Some(h) = self.0.get_mut(session_id).and_then(|s| s.held.as_mut()) {
            h.unsent = true;
            record(h, format!("couldn't send: {why}"));
        }
    }

    /// The kept message (written at `written`) went at `since`: its copy in the thread says when you wrote it.
    pub fn sent_written(&mut self, session_id: &str, since: u64, written: u64) {
        let Some(e) = self.0.get_mut(session_id).and_then(|s| s.thread.iter_mut().rev().find(|e| e.role == "you" && e.at_ms >= since)) else { return };
        if e.written_ms == 0 && written < e.at_ms {
            e.written_ms = written;
        }
    }

    /// The kept message `h` went at `since` and its copy is in the thread: the copy says when you wrote it and
    /// takes the kept one's place. Called in the write that notes the copy, so no redraw sees the bubble gone
    /// or moved (#422).
    pub fn kept_went(&mut self, session_id: &str, since: u64, h: &Exchange) {
        self.sent_written(session_id, since, h.at_ms);
        // Which words in it are yours goes with it (#2040), however long it was kept.
        if let Some(e) = self.0.get_mut(session_id).and_then(|s| s.thread.iter_mut().rev().find(|e| e.role == "you" && e.at_ms >= since)) {
            let more: Vec<_> = h.wrapped.iter().filter(|w| e.text.contains(&w.sent) && !e.wrapped.contains(w)).cloned().collect();
            e.wrapped.extend(more);
        }
        self.sent_held(session_id, h);
        if let Some(s) = self.0.get_mut(session_id) {
            s.kept_on_way = Some(h.text.clone());
        }
    }

    /// The kept message that went, while Cue hasn't seen the agent take it yet (its turn over, it went to the agent).
    pub fn kept_on_way(&self, session_id: &str) -> bool {
        self.0.get(session_id).and_then(|s| s.kept_on_way.as_deref()).is_some_and(|t| self.is_pending(session_id, t))
    }

    /// The kept message `sent` went (its copy is in the thread now, from the same write): off the kept slot, so
    /// its bubble is never missing in between. Anything kept since, added after it, stays kept.
    pub fn sent_held(&mut self, session_id: &str, sent: &Exchange) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        let Some(h) = s.held.as_mut() else { return };
        let Some(rest) = h.text.strip_prefix(sent.text.as_str()).map(|r| r.trim_start().to_string()) else { return };
        if rest.is_empty() && h.images.len() <= sent.images.len() {
            s.held = None;
            return;
        }
        h.text = rest;
        let rest = h.text.clone();
        let kinds = std::mem::take(&mut h.cue_kinds);
        let parts: Vec<(String, String)> = std::mem::take(&mut h.cue_parts).into_iter().zip(kinds.into_iter().map(Some).chain(std::iter::repeat(None))).filter(|(p, _)| rest.contains(p.as_str())).map(|(p, k)| (p, k.unwrap_or_default())).collect();
        (h.cue_parts, h.cue_kinds) = parts.into_iter().unzip();
        h.images.drain(..sent.images.len().min(h.images.len()));
        h.at_ms = now_ms();
        h.unsent = false;
        h.delivery.clear();
    }

    /// The kept message's words, now `text` (a Desk lead's, its Desk's summary made fresh as it goes, #627).
    pub fn held_text_to(&mut self, session_id: &str, text: String) {
        if let Some(h) = self.0.get_mut(session_id).and_then(|s| s.held.as_mut()) {
            h.text = text;
        }
    }

    /// Cue's words `part`, kept for `session_id` and not gone yet, taken back out of what's kept (#2175: a Desk's
    /// stop once it's going again): whether they were there. What else is kept stays, as it was.
    pub fn unhold_part(&mut self, session_id: &str, part: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let Some(h) = s.held.as_mut() else { return false };
        let part = part.trim();
        let Some(i) = h.cue_parts.iter().position(|p| p == part).filter(|_| h.text.contains(part)) else { return false };
        h.cue_parts.remove(i);
        if i < h.cue_kinds.len() {
            h.cue_kinds.remove(i);
        }
        h.text = super::cue_said::without_parts(&h.text, &[part.to_string()]);
        if h.text.trim().is_empty() && h.images.is_empty() {
            s.held = None;
        }
        true
    }

    pub fn held(&self, session_id: &str) -> Option<Exchange> {
        self.0.get(session_id)?.held.clone()
    }

    /// The kept message, taken (to send it, or back into your box).
    pub fn take_held(&mut self, session_id: &str) -> Option<Exchange> {
        self.0.get_mut(session_id)?.held.take()
    }

    /// What you sent it while it was busy, if it hasn't been read yet.
    pub fn queued_text(&self, session_id: &str) -> Option<String> {
        self.0.get(session_id)?.queued.as_ref().map(|q| q.text.clone())
    }

    pub fn queued(&self, session_id: &str) -> Option<Exchange> {
        self.0.get(session_id)?.queued.clone()
    }

    /// Move your message `q` (sent while it was busy, unread when the turn ended) below the reply just
    /// noted: that's where it's read, as the next turn's prompt.
    pub fn below_reply(&mut self, session_id: &str, q: &Exchange) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        let head = |t: &str| t.trim().chars().take(200).collect::<String>();
        let Some(i) = s.thread.iter().rposition(|e| e.role == "you" && e.at_ms.abs_diff(q.at_ms) < 15_000 && head(&e.text) == head(&q.text)) else { return };
        if i + 1 == s.thread.len() {
            return;
        }
        let mut e = s.thread.remove(i);
        if e.written_ms == 0 {
            e.written_ms = e.at_ms; // the chat keeps it where you wrote it
        }
        e.at_ms = s.thread.last().map_or(e.at_ms, |l| l.at_ms + 1).max(e.at_ms);
        s.thread.push(e);
    }

    pub fn set_queued(&mut self, session_id: &str, q: Option<Exchange>) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.queued = q;
        }
    }
}
