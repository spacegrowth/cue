//! What Cue shows after a step (`Seen`), read as the window and the database have it; and the steps that can happen now.

use super::play::Play;
use super::rules::{self, Fault, Seen, SeenItem};
use super::steps::{Step, What};

impl Play {
    /// Every rule broken now.
    pub(super) fn broken(&mut self) -> Vec<Fault> {
        let seen = self.seen();
        rules::broken(&seen, &mut self.t)
    }

    pub(super) fn seen(&self) -> Seen {
        let snap = self.d.w.snapshot();
        let desk = self.d.desk();
        let kept: Vec<(String, String, String)> = self.d.w.hub().read(|st| st.desk.items.iter().map(|i| (i.id.clone(), i.title.clone(), i.state.clone())).collect());
        let waits = |id: &str| desk["waits"].as_array().is_some_and(|w| w.iter().any(|r| r["item"] == id));
        let items = kept.into_iter().map(|(id, title, kept)| {
            let wish = self.t.wish_of(&title);
            SeenItem { shown: self.d.it(&id), saved: crate::db::desk_get_item(&id).map(|i| i.state).unwrap_or_default(), waits: waits(&id), lost: wish.and_then(|n| self.lost(n, &id)), wish, kept, id }
        });
        let sessions = snap.0["sessions"].as_array().cloned().unwrap_or_default();
        let running = sessions.iter().filter_map(|s| s["session_id"].as_str()).filter(|s| self.d.w.hosted.runs_there(s)).map(str::to_string).collect();
        Seen { items: items.collect(), sessions, cards: snap.cards().into_iter().cloned().collect(), lead: self.d.lead(), running }
    }

    /// The file wish `n`'s session wrote whose words its item hasn't, and what became of them, if `id` is the item it wrote them for.
    fn lost(&self, n: usize, id: &str) -> Option<String> {
        let (of, file, text, was) = self.t.wishes[&n].wrote.clone()?;
        if of != id || (self.t.box_away && !self.d.it(id)["remote"].is_null()) {
            return None;
        }
        // In its copy, or where Cue keeps that once the item is taken off its session.
        let it = self.d.it(id);
        let mut at = [&it["tree"]["path"], &it["kept_copy"]["path"]].into_iter().filter_map(|p| Some(std::path::PathBuf::from(p.as_str()?).join(&file)));
        if at.any(|p| std::fs::read_to_string(p).is_ok_and(|t| t == text)) {
            return None;
        }
        // On any branch, now or before something else changed it.
        let word = text.lines().next().unwrap_or_default();
        let found = self.d.try_git(&self.d.dir, &["log", "--all", "--format=%h", "-1", "-S", word, "--", &file]).is_ok_and(|o| !o.trim().is_empty());
        let there = || self.d.read(&self.d.place(id).join(&file)).is_some_and(|t| t == text);
        // Not gone, but its item has gone on somewhere else, without it.
        let left = || std::fs::read_to_string(&was).is_ok_and(|t| t == text);
        (!found && !there()).then(|| if left() { format!("{file} is left on box, and it goes on without it") } else { format!("{file} is nowhere") })
    }

    /// Where everything stands, in a line.
    pub(super) fn stands(&self) -> String {
        let items = self.t.wishes.keys().map(|n| format!("{n}:{}", self.state(*n)));
        let snap = self.d.w.snapshot();
        let mut sessions: Vec<String> = snap.0["sessions"].as_array().into_iter().flatten().map(|s| format!("{}={}", s["name"].as_str().unwrap_or(""), s["state"].as_str().unwrap_or(""))).collect();
        // By name: two last at work at the same moment stand in either order.
        sessions.sort();
        // What the lead's chat asks you: its own question, or one of Cue's there.
        let asks: Vec<String> = snap.cards_of(&self.d.lead()).iter().filter_map(|c| c["tool_input"]["questions"][0]["question"].as_str()).map(|q| format!(" | asks: {}", q.chars().take(60).collect::<String>())).collect();
        format!("{} | {} | {} sent{}", items.collect::<Vec<_>>().join(" "), sessions.join(", "), self.t.said.len(), asks.concat())
    }

    /// Whether `s` can happen as things stand.
    pub(super) fn may(&self, s: Step) -> bool {
        use What::*;
        let lead = self.d.lead();
        let lead_free = self.heard(&lead) && self.t.agents.get(&lead).is_none_or(|a| !a.mid_turn);
        if s.kind().item && self.id(s.on).is_none() {
            return false;
        }
        match s.what {
            File | Add => !self.t.wishes.contains_key(&s.on) && s.on > 0,
            Two => s.on > 0 && !self.t.wishes.contains_key(&s.on) && !self.t.wishes.contains_key(&(s.on + 1)),
            LeadAsk => self.t.lead_question.is_none(),
            LeadAnswer => self.t.lead_question.is_some(),
            LeadCompacts | LeadHandsOff => lead_free && self.t.lead_question.is_none(),
            LineDown => !self.t.line_down,
            LineUp => self.t.line_down,
            BoxAway => self.d.on_box.is_some() && !self.t.box_away,
            BoxBack => self.t.box_away,
            Stop => !self.t.stopped,
            Go => self.t.stopped,
            Restart | Away | Wait => true,
            _ => self.may_on(s),
        }
    }

    /// `may`, for what's done to wish `s.on`'s item or its session.
    fn may_on(&self, s: Step) -> bool {
        use What::*;
        let n = s.on;
        let state = self.state(n);
        let w = &self.t.wishes[&n];
        let holder = self.holder(n);
        let agent = holder.as_ref().and_then(|h| self.t.agents.get(h));
        let lead = self.d.lead();
        let lead_free = self.heard(&lead) && self.t.lead_question.is_none() && self.t.agents.get(&lead).is_none_or(|a| !a.mid_turn);
        let heard = holder.as_ref().is_some_and(|h| self.heard(h));
        let here = || holder.as_ref().and_then(|h| self.d.w.hub().session_origin(h)).is_some_and(|o| o.machine.is_empty());
        let at_prompt = heard && agent.is_some_and(|a| !a.mid_turn);
        match s.what {
            Again => matches!(state.as_str(), "done" | "to_check"),
            Write | Done | Bad => self.busy(n).is_some() && matches!(state.as_str(), "working" | "needs_you"),
            Ask | Permit | Quiet => self.busy(n).is_some() && state == "working",
            Answer => w.question.is_some() && holder.is_some(),
            Allow => w.permit.is_some(),
            Talk => holder.is_some(),
            Back => state == "to_check",
            Right => state == "to_check",
            Undo => state == "done",
            Drop => !matches!(state.as_str(), "done" | "") && !w.items.is_empty(),
            Pause => state == "working",
            Resume => state == "paused" && !self.t.stopped,
            Die => heard && here(),
            Start => matches!(state.as_str(), "needs_resume" | "queued"),
            Reroute => lead_free && state == "working" && w.question.is_none() && w.permit.is_none(),
            Helper => self.busy(n).is_some() && here(),
            HelperWrites | HelperEnds | HelperStops => heard && here() && w.permit.is_none() && agent.is_some_and(|a| a.living() > 0),
            LogStops => holder.is_some() && !here(),
            Compacts => at_prompt,
            HandsOff => heard && w.permit.is_none() && agent.is_some_and(|a| a.living() == 0),
            Reread => at_prompt && agent.is_some_and(|a| a.last_end.is_some()),
            _ => true,
        }
    }
}
