//! A long day played: each step done to a real Desk (`Day`, desk_setups/rig.rs) by made-up people and sessions. A step
//! that can't happen as things stand (answering when nothing was asked) does nothing, so any steps can be left out.

use super::super::rig::{At, Day, Setup, CHECK};
use super::steps::{Step, What};
use super::truth::{Said, Truth, Yours};
use crate::hosted::{Ask, AskKind, Hosted, HostedEvent};
use crate::testing::transcript::Transcript;
use serde_json::{json, Value};

pub(super) const MIN: u64 = 60_000;
/// The file every item may change.
const SHARED: &str = "page.txt";

pub(super) struct Play {
    pub(super) d: Day,
    pub(super) t: Truth,
    /// How many steps were played.
    pub(super) n: usize,
    /// How many of what was sent is in `t.said`.
    scanned: usize,
    /// How many of Cue's stops its sessions have done.
    obeyed: usize,
    /// How many of what was sent is in its session's input.
    delivered: usize,
    /// How many of its words on what was read were looked at.
    taken: usize,
    day_pass: u64,
}

/// Where a day is played: all on this Mac, on a Desk with the project's own check, or its sessions on either machine.
pub(super) const PLACES: [&str; 3] = ["here", "check", "box"];

fn setup(place: &str) -> Setup {
    let s = Setup::alone("a long day");
    match place {
        "check" => Setup { lands: json!({ "where": "copy", "how": "squash", "check": "command", "check_steps": [CHECK] }), ..s },
        "box" => Setup { at: At::Either, remote: true, ..s },
        _ => s,
    }
}

/// `text` without the Desk's own list in it (`<desk …>…</desk>`), which every message to a lead may carry.
fn without_block(text: &str) -> String {
    let Some((before, rest)) = text.split_once("<desk ") else { return text.to_string() };
    let after = rest.split_once("</desk>").map_or("", |(_, a)| a);
    format!("{before}{}", after.trim_start())
}

impl Play {
    pub(super) fn start(place: &str) -> Play {
        let d = Day::start(setup(place));
        let mut p = Play { d, t: Truth::default(), n: 0, scanned: 0, obeyed: 0, delivered: 0, taken: 0, day_pass: crate::clock::now_ms() };
        p.scanned = p.d.w.hosted.sent().len();
        // As under cue-host: what a session hasn't read waits beside it, for its next start too.
        p.d.w.hosted.keep_inbox();
        p
    }

    /// The day's clock, in minutes since it began.
    pub(super) fn minute(&self) -> u64 {
        (crate::clock::now_ms() - self.day_pass) / MIN
    }

    // ---------- what's there

    /// Wish `n`'s item: the newest Cue has of it.
    pub(super) fn id(&self, n: usize) -> Option<String> {
        let items = &self.t.wishes.get(&n)?.items;
        self.d.w.hub().read(|st| items.iter().rev().find(|id| st.desk.item(id).is_some()).cloned())
    }

    /// Wish `n`'s item as the window shows it.
    pub(super) fn shown(&self, n: usize) -> Option<Value> {
        self.id(n).map(|id| self.d.it(&id))
    }

    pub(super) fn state(&self, n: usize) -> String {
        self.shown(n).and_then(|i| i["state"].as_str().map(str::to_string)).unwrap_or_default()
    }

    /// The session holding wish `n`'s item, and whether it runs.
    pub(super) fn holder(&self, n: usize) -> Option<String> {
        self.shown(n)?["holder"]["sid"].as_str().map(str::to_string)
    }

    pub(super) fn runs(&self, sid: &str) -> bool {
        self.d.w.hosted.running(sid)
    }

    /// Whether `sid` can say anything to Cue now.
    pub(super) fn heard(&self, sid: &str) -> bool {
        let there = self.d.w.hub().session_origin(sid).is_some_and(|o| !o.machine.is_empty());
        self.runs(sid) && !self.t.line_down && !(there && self.t.box_away)
    }

    /// The session at work on wish `n`, mid-turn and heard.
    pub(super) fn busy(&self, n: usize) -> Option<String> {
        self.holder(n).filter(|s| self.heard(s) && self.t.agents.get(s).is_some_and(|a| a.mid_turn) && self.t.wishes[&n].permit.is_none())
    }

    fn log(&self, sid: &str) -> Option<Transcript> {
        if self.t.log_behind.contains(sid) {
            return None;
        }
        let path = self.d.w.hub().session_origin(sid)?.transcript_path;
        (!path.is_empty()).then(|| Transcript::at(path))
    }

    // ---------- what sessions do

    pub(super) fn touch(&mut self, what: &str) {
        self.t.touched.insert(what.to_string(), self.sent_so_far());
    }

    /// How many messages were sent so far: what happens now comes after them.
    fn sent_so_far(&self) -> usize {
        self.t.said.len() + self.d.w.hosted.sent().len().saturating_sub(self.scanned)
    }

    fn touch_item(&mut self, n: usize) {
        for id in self.t.wishes.get(&n).map(|w| w.items.clone()).unwrap_or_default() {
            self.touch(&format!("#{id}"));
        }
        if let Some(h) = self.holder(n) {
            self.touch(&h);
        }
    }

    pub(super) fn begins(&mut self, sid: &str) {
        self.d.w.hosted.mid_turn(sid, true);
        self.t.cut.remove(sid);
        self.t.agents.entry(sid.into()).or_default().mid_turn = true;
    }

    /// Session `sid`'s turn ends saying `text`.
    pub(super) fn ends(&mut self, sid: &str, text: &str) {
        self.goes_on(1000);
        if let Some(l) = self.log(sid) {
            if text.is_empty() { l.prompt("[Request interrupted by user]") } else { l.final_reply(text) }.turn_end();
        }
        // What it was told of its item before this, it was told before it was done.
        if let Some((_, rest)) = text.split_once("DONE: ") {
            self.touch(rest.split_whitespace().next().unwrap_or(""));
        }
        self.d.w.hosted.mid_turn(sid, false);
        let a = self.t.agents.entry(sid.into()).or_default();
        let record = format!("{sid}-{}", a.ended);
        (a.mid_turn, a.ended, a.last_end) = (false, a.ended + 1, Some((record.clone(), text.into())));
        self.turn_over(sid, &record, text);
        self.goes_on(1000);
    }

    /// Its turn's end as its host keeps it: the same record each time it's read.
    fn turn_over(&self, sid: &str, record: &str, text: &str) {
        self.d.w.hosted_says(sid, HostedEvent::Ending { record: record.into() });
        self.d.w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
        self.d.w.settle();
    }

    /// `ms` pass. What's sent to a session meanwhile is in its input at once, as its host says when it can be reached.
    fn goes_on(&mut self, ms: u64) {
        let mut left = ms;
        while left > 0 {
            // Under the ten seconds after which Cue takes a session for one that doesn't read (hub/not_reading.rs).
            let now = left.min(5000);
            self.d.w.advance(now);
            self.delivers();
            left -= now;
        }
    }

    fn delivers(&mut self) {
        let all = self.d.w.hosted.sent();
        self.delivered = self.delivered.min(all.len());
        let mut later = None;
        for (i, (sid, text)) in all.iter().enumerate().skip(self.delivered) {
            if self.heard(sid) {
                self.d.w.hosted_says(sid, HostedEvent::Delivered { text: text.clone() });
            } else {
                later = later.or(Some(i));
            }
        }
        // One that couldn't be reached is tried again, and those after it with it.
        self.delivered = later.unwrap_or(all.len());
        self.d.w.settle();
    }

    /// What was sent since the last look, noted.
    fn scan(&mut self) {
        // What Cue took out of a session's inbox, to send it again itself, is never read there.
        let took = self.d.w.hosted.took_back();
        let took_all = took.len();
        let took: Vec<String> = took.into_iter().skip(std::mem::replace(&mut self.taken, took_all)).filter(|(_, text)| text.is_none()).map(|(sid, _)| sid).collect();
        for s in self.t.said.iter_mut().filter(|s| !s.read && took.contains(&s.sid)) {
            (s.read, s.dropped) = (true, true);
        }
        let all = self.d.w.hosted.sent();
        // A message taken back before it went is out of what was sent.
        self.scanned = self.scanned.min(all.len());
        for (sid, text) in all.into_iter().skip(self.scanned) {
            self.scanned += 1;
            let text = without_block(&text);
            if std::env::var_os("CUE_DAY_PLAY").is_some() {
                println!("    step {}, {} min, to {}: {}", self.n, self.minute(), &sid[..sid.len().min(8)], text.replace('\n', " / "));
            }
            let lead = sid == self.d.lead();
            self.t.said.push(Said { sid, lead, text, step: self.n, at: crate::clock::now_ms(), read: false, dropped: false });
        }
        // Sent, taken out and sent again since the last look: only the last is there to read.
        for i in 0..self.t.said.len() {
            let s = &self.t.said[i];
            if !s.read && took.contains(&s.sid) && self.t.said[i + 1..].iter().any(|l| l.sid == s.sid && l.text == s.text) {
                (self.t.said[i].read, self.t.said[i].dropped) = (true, true);
            }
        }
        self.note_items();
    }

    /// Each item there is, under what it was asked for as.
    fn note_items(&mut self) {
        let all: Vec<(String, String)> = self.d.w.hub().read(|st| st.desk.items.iter().map(|i| (i.id.clone(), i.title.clone())).collect());
        for (id, title) in all {
            let Some(n) = self.t.wish_of(&title) else { continue };
            let first = *self.t.numbers.entry(id.clone()).or_insert(n);
            if first != n {
                // The rest of the day it's the new one's.
                self.t.wishes.get_mut(&first).unwrap().items.remove(&id);
                self.t.reused.push((id.clone(), first, n));
                self.t.numbers.insert(id.clone(), n);
            }
            self.t.wishes.get_mut(&n).unwrap().items.insert(id);
        }
    }

    /// Every session with something to read reads it and does what it says, until nobody has anything left.
    pub(super) fn all_read(&mut self) {
        for _ in 0..12 {
            // You trust the folder on the other machine as soon as you're asked, whoever had its session started.
            self.d.trusts_box();
            self.obeys();
            self.delivers();
            self.scan();
            let Some(sid) = self.t.said.iter().find(|s| !s.read && self.heard(&s.sid)).map(|s| s.sid.clone()) else { return };
            // Read long after it was sent (it couldn't be reached), it begins only now.
            let now = crate::clock::now_ms();
            if self.t.said.iter().any(|s| !s.read && s.sid == sid && now - s.at > 2 * 60_000) {
                self.touch(&sid);
                let its: Vec<usize> = self.t.wishes.keys().copied().filter(|n| self.holder(*n).as_ref() == Some(&sid)).collect();
                for n in its {
                    self.touch_item(n);
                }
            }
            let texts: Vec<String> = self.t.said.iter_mut().filter(|s| !s.read && s.sid == sid).map(|s| {
                s.read = true;
                s.text.clone()
            }).collect();
            self.reads(&sid, &texts);
        }
    }

    /// Each session Cue stopped mid-turn ends that turn there, saying nothing.
    fn obeys(&mut self) {
        let all = self.d.w.hosted.interrupted();
        for sid in all.into_iter().skip(std::mem::replace(&mut self.obeyed, self.d.w.hosted.interrupted().len())) {
            if self.t.agents.get(&sid).is_some_and(|a| a.mid_turn) {
                self.gone(&sid);
                self.ends(&sid, "");
            }
        }
    }

    fn reads(&mut self, sid: &str, texts: &[String]) {
        let was_busy = self.t.agents.get(sid).is_some_and(|a| a.mid_turn);
        // As it was sent, its block and all: that's what its agent repeats back.
        let whole: Vec<String> = self.d.w.hosted.sent().into_iter().filter(|(s, t)| s == sid && texts.iter().any(|x| t.ends_with(x.as_str()))).map(|(_, t)| t).collect();
        for text in whole.iter().skip(whole.len().saturating_sub(texts.len())) {
            if let Some(l) = self.log(sid) {
                l.prompt(text);
            }
            self.d.w.hosted_says(sid, HostedEvent::Delivered { text: text.clone() });
            self.d.w.hosted_says(sid, HostedEvent::Taken { text: text.clone() });
        }
        self.begins(sid);
        self.d.w.settle();
        let leads = sid == self.d.lead();
        let reply = if leads { Some(super::lead::answers(self, texts)) } else { self.holder_answers(texts, was_busy) };
        if let Some(r) = reply {
            self.ends(sid, &r);
        }
    }

    /// What a session says to `texts` as its turn's end; None: it's at work.
    fn holder_answers(&mut self, texts: &[String], was_busy: bool) -> Option<String> {
        let all = texts.join("\n");
        if all.contains("clash") {
            let hit: Vec<usize> = self.t.wishes.iter().filter(|(_, w)| w.items.iter().any(|i| all.contains(&format!("#{i}")))).map(|(n, _)| *n).collect();
            for n in hit {
                self.t.wishes.get_mut(&n).unwrap().clashed = true;
            }
        }
        if all.contains("Hand off: write a short note") {
            return Some("The note is in HANDOFF.md.".into());
        }
        if all.contains(crate::hub::desk_pause_words()) {
            return Some("Stopped here; the rest is next.".into());
        }
        if texts.iter().all(|t| t.starts_with("(Cue)")) && !was_busy {
            return Some("Noted.".into());
        }
        None
    }

    // ---------- the steps

    /// `step` played, then what follows by itself: a moment passes, and every session reads what it got.
    pub(super) fn step(&mut self, step: Step) {
        self.n += 1;
        if self.may(step) {
            if step.what != What::Wait {
                self.t.acted.push(crate::clock::now_ms());
            }
            // First: what Cue says of it from here on is about this.
            if step.kind().item && step.what != What::Reread {
                self.touch_item(step.on);
            }
            self.acts(step);
        }
        self.all_read();
        self.passes(1);
    }

    /// `n` minutes: Cue's ticks, and every session reading what it gets.
    pub(super) fn passes(&mut self, n: usize) {
        for _ in 0..n {
            // In short stretches: a session reads what it's sent within seconds, or Cue takes it for one that can't.
            for _ in 0..4 {
                self.goes_on(10_000);
                self.all_read();
            }
            if self.d.on_box.is_some() {
                self.d.w.hub().machine_read("box", crate::machines::listing::read("box"));
            }
            self.d.w.tick(true);
            self.all_read();
            self.goes_on(20_000);
            self.all_read();
        }
    }

    /// You send `words` (made this message's own) by `send`.
    fn yours(&mut self, to: &str, words: &str, send: impl FnOnce(&Play, &str) -> Result<(), String>) {
        let words = format!("{words} (yours {})", self.t.next());
        let refused = send(self, &words).is_err();
        let to_lead = to == self.d.lead();
        self.t.yours.push(Yours { words, to: to.into(), to_lead, refused, said_unsent: false });
        self.d.w.settle();
    }

    pub(super) fn tells_lead(&mut self, words: &str) {
        let (lead, project) = (self.d.lead(), self.d.project.clone());
        self.yours(&lead, words, |p, t| crate::ipc::desk_send_with(p.d.w.hub(), &project, t).map(|_| ()));
    }

    fn act(&self, n: usize, act: &str, text: &str) -> Result<(), String> {
        let id = self.id(n).ok_or("no item")?;
        let r = self.d.w.hub().desk_item_act(&id, act, text).map(|_| ());
        self.d.w.settle();
        r
    }

    fn acts(&mut self, s: Step) {
        use What::*;
        let n = s.on;
        match s.what {
            File | Two | Add | Again => super::lead::asks(self, s),
            Write | Done | Bad => self.works(s),
            Ask | Quiet | Talk | Answer | Permit | Allow => self.talks(s),
            LeadAsk | LeadAnswer | LeadCompacts | LeadHandsOff | Reroute => super::lead::acts(self, s),
            Helper | HelperWrites | HelperEnds | HelperStops => super::helpers::acts(self, s),
            Back => {
                if let Some(id) = self.id(n) {
                    self.t.sent_back.insert(format!("#{id}"), crate::clock::now_ms());
                }
                let to = self.holder(n).unwrap_or_default();
                self.yours(&to, "It still jumps on a slow page", |p, t| p.act(n, "send_back", t));
                if self.state(n) == "queued" {
                    self.t.back_queued.extend(self.t.yours.last().map(|y| y.words.clone()));
                }
                self.reopened(n);
            }
            Right => drop(self.id(n).map(|id| self.d.w.hub().desk_looks_right(&id))),
            Undo => drop(self.id(n).map(|id| self.d.w.hub().desk_commit_undo(&id))),
            Drop | Pause | Resume | Start => {
                let waited = s.what == Start && self.state(n) == "queued";
                let _ = self.act(n, match s.what { Drop => "drop", Pause => "pause", Resume => "resume", _ => "start_now" }, "");
                if let Some(id) = self.id(n).filter(|_| waited && self.state(n) == "working") {
                    self.t.you_started.insert(id, self.sent_so_far());
                }
                self.reopened(n);
            }
            Die => self.dies(n),
            LogStops => drop(self.holder(n).map(|h| self.t.log_behind.insert(h))),
            Compacts => drop(self.holder(n).map(|h| self.compacts(&h))),
            HandsOff => drop(self.holder(n).map(|h| self.hands_off(&h))),
            Reread => {
                let h = self.holder(n).unwrap();
                let (record, text) = self.t.agents[&h].last_end.clone().unwrap();
                self.turn_over(&h, &record, &text);
            }
            Restart | LineDown | LineUp | BoxAway | BoxBack | Away | Stop | Go => self.around(s.what),
            Wait => self.passes(s.with),
        }
        self.d.w.settle();
    }

    /// Something of yours put wish `n` back to work or out of it: what its session said before no longer stands.
    fn reopened(&mut self, n: usize) {
        let w = self.t.wishes.get_mut(&n).unwrap();
        w.said_done = None;
        if let Some(q) = w.question.take() {
            w.asked_last = self.t.yours.last().map(|y| (q.clone(), y.words.clone()));
            self.t.answered.push(q);
        }
    }

    /// Its session writes, and with `Done` or `Bad` says it's done.
    fn works(&mut self, s: Step) {
        let (Some(id), Some(h)) = (self.id(s.on), self.busy(s.on)) else { return };
        let w = self.t.wishes.get_mut(&s.on).unwrap();
        let nothing = s.what == What::Bad && s.with % 2 == 1;
        if !nothing {
            w.version += 1;
            let (noun, v) = (w.noun.clone(), w.version);
            let (file, text) = match s.what {
                What::Bad => (format!("{}.txt", noun.to_lowercase()), format!("BROKEN {v}\n")),
                _ if s.with % 4 == 3 => (SHARED.to_string(), format!("top, {noun} {v}\nmiddle\nend\n")),
                _ => (format!("{}.txt", noun.to_lowercase()), format!("{noun} {v}\n")),
            };
            if std::mem::take(&mut w.clashed) {
                let _ = self.d.try_git(&self.d.place(&id), &["reset", "-q", "--hard", &self.d.newest(&id)]);
            }
            let at = self.d.place(&id).join(&file);
            self.t.wishes.get_mut(&s.on).unwrap().wrote = Some((id.clone(), file.clone(), text.clone(), at.clone()));
            self.d.write(&at, &text);
            if !self.t.log_behind.contains(&h) {
                super::super::agents::log_edit(&self.d, &h, &at, &text);
            }
            self.d.commits_there(&id);
        }
        if s.what == What::Write {
            return;
        }
        let there = self.d.names_its_commit(&id);
        self.t.wishes.get_mut(&s.on).unwrap().said_done = Some(crate::clock::now_ms());
        self.ends(&h, &format!("Fixed.\nDONE: #{id}{there}\nCHECK: #{id} | Where: the page | Do: open it | Expect: it's right"));
        self.passes(2);
    }

    fn talks(&mut self, s: Step) {
        let n = s.on;
        let h = self.holder(n).unwrap();
        let k = self.t.next();
        match s.what {
            What::Ask => {
                let q = format!("Should it stay on small screens too, case {k}?");
                self.t.wishes.get_mut(&n).unwrap().question = Some(q.clone());
                self.ends(&h, &format!("I found it.\n\n{q}"));
            }
            What::Quiet => self.ends(&h, &format!("I looked at the page, part {k}.")),
            What::Talk => self.yours(&h.clone(), "How far are you", |p, t| match p.d.w.send_to(&h, t)["ok"].as_bool() {
                Some(false) => Err("refused".into()),
                _ => Ok(()),
            }),
            What::Answer => {
                self.yours(&h, "Yes, on small screens too", |p, t| p.act(n, "note", t));
                self.reopened(n);
            }
            What::Permit => {
                let id = format!("r{k}");
                self.t.wishes.get_mut(&n).unwrap().permit = Some((id.clone(), h.clone()));
                self.d.w.hosted_says(&h, HostedEvent::Ask(Ask {
                    request_id: id.clone(), kind: AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": format!("make page-{k}.html") }),
                    suggestions: json!([]), agent_id: String::new(), tool_use_id: format!("t{k}"), server: String::new(), message: String::new(), form: Value::Null,
                }));
            }
            _ => self.allows(n, s.with % 2 == 0),
        }
    }

    fn allows(&mut self, n: usize, yes: bool) {
        let Some((_, sid)) = self.t.wishes.get_mut(&n).unwrap().permit.take() else { return };
        let card = self.d.w.snapshot().cards_of(&sid).iter().find(|c| c["kind"] == "permission").map(|c| (c["id"].as_str().unwrap().to_string(), c["tool_input"]["command"].as_str().unwrap_or("").to_string()));
        let Some((card, command)) = card else { return };
        self.d.w.answer(&card, json!({ "behavior": if yes { "allow" } else { "deny" } }));
        self.t.answered.push(command);
    }

    fn dies(&mut self, n: usize) {
        let h = self.holder(n).unwrap();
        let during = self.t.agents.get(&h).is_some_and(|a| a.mid_turn);
        self.d.w.hosted.exits(&h);
        self.d.w.hosted.mid_turn(&h, false);
        // Its turn ends go on being counted: each keeps a record of its own, over its next start too.
        let ended = self.t.agents.get(&h).map_or(0, |a| a.ended);
        self.t.agents.insert(h.clone(), super::truth::Agent { ended, ..Default::default() });
        self.gone(&h);
        self.d.w.hosted_says(&h, HostedEvent::Exited { code: Some(1), during_turn: during, last_words: String::new() });
    }

    /// Session `sid`'s open permission went with its process.
    pub(super) fn gone(&mut self, sid: &str) {
        for w in self.t.wishes.values_mut().filter(|w| w.permit.as_ref().is_some_and(|(_, s)| s == sid)) {
            w.permit = None;
        }
    }

    pub(super) fn compacts(&mut self, sid: &str) {
        self.touch(sid);
        self.d.w.hosted_says(sid, HostedEvent::Compacting { done: false });
        self.goes_on(20_000);
        if let Some(l) = self.log(sid) {
            l.compact_boundary();
        }
        self.d.w.hosted_says(sid, HostedEvent::Compacting { done: true });
        self.d.w.settle();
    }

    /// Session `old` writes its note as Cue asks and goes on in a fresh one: its id, unless Cue says no.
    pub(super) fn hands_off(&mut self, old: &str) -> Option<String> {
        let at = self.d.w.hub().session_origin(old)?;
        crate::ipc::handoff_cue_now(self.d.w.hub(), old).ok()?;
        if self.t.stopped {
            self.t.handed_stopped.push(old.into());
        }
        self.d.w.settle();
        // Asked mid-turn, Cue keeps it for the turn's end.
        if self.t.agents.get(old).is_some_and(|a| a.mid_turn) {
            self.ends(old, "As far as I got.");
        }
        self.all_read();
        // Told something else meanwhile, it answers that and stops too.
        if self.t.agents.get(old).is_some_and(|a| a.mid_turn) {
            self.ends(old, "The note says where it stands.");
        }
        crate::db::handoff_noted(old, crate::ipc::CUE_HANDOFF, &format!("{}/HANDOFF.md", at.cwd), crate::model::now_ms() + 1, true);
        let r = crate::ipc::handoff_continue_now(self.d.w.hub(), old).ok()?;
        self.d.w.settle();
        self.gone(old);
        self.t.agents.remove(old);
        let new = r["session_id"].as_str()?.to_string();
        self.touch(&new);
        Some(new)
    }

    /// Cue quits and opens again. What it held for a dropped connection was only in its memory: it goes with it, so no
    /// session ever reads it, and the connection is made anew.
    fn restarts(&mut self) {
        if std::mem::take(&mut self.t.line_down) {
            self.scan();
            for s in self.t.said.iter_mut().filter(|s| !s.read) {
                (s.read, s.dropped) = (true, true);
                self.t.held.push((s.sid.clone(), s.text.clone()));
                // Its host never got it, so nothing of it waits there for the session's next start.
                crate::hosted::Hosted::took(&*self.d.w.hosted, &s.sid, None);
                // An answer that never got there answered nothing: its question is open again.
                for w in self.t.wishes.values_mut().filter(|w| w.question.is_none()) {
                    w.question = w.asked_last.take_if(|(_, words)| s.text.contains(words.as_str())).map(|(q, _)| q);
                }
            }
            let open: Vec<&String> = self.t.wishes.values().filter_map(|w| w.question.as_ref()).collect();
            self.t.answered.retain(|q| !open.contains(&q));
            self.d.w.hosted.connection_down(false);
        }
        let seen = self.seen();
        let gone = seen.sessions.iter().any(|s| s["session_id"] == seen.lead.as_str() && s["state"] == "stopped");
        self.t.cue_asked = seen.cue_asks(self.t.lead_question.as_ref()) || (self.t.cue_asked && gone);
        self.d.relaunches();
        self.t.restarted.push(crate::clock::now_ms());
    }

    /// What happens around the Desk.
    fn around(&mut self, what: What) {
        let project = self.d.project.clone();
        match what {
            What::Restart => self.restarts(),
            What::LineDown | What::LineUp => {
                self.t.line_down = what == What::LineDown;
                self.d.w.hosted.connection_down(self.t.line_down);
                for s in self.t.said.iter().filter(|s| !s.read && what == What::LineUp) {
                    self.d.w.hosted_says(&s.sid, HostedEvent::Received { text: s.text.clone() });
                }
            }
            What::BoxAway => {
                self.t.box_away = true;
                self.touch("box");
                self.d.goes_away();
            }
            What::BoxBack => {
                self.t.box_away = false;
                self.touch("box");
                self.d.comes_back();
            }
            What::Away => {
                self.t.away = !self.t.away;
                if self.t.away {
                    self.t.lead_question = None;
                }
                self.touch(&self.d.lead());
                let _ = self.d.w.hub().desk_away_set(&project, &json!({ "on": self.t.away, "rules": {} }));
            }
            _ => {
                self.t.stopped = what == What::Stop;
                let all: Vec<usize> = self.t.wishes.keys().copied().collect();
                for n in all {
                    self.touch_item(n);
                }
                self.touch(&self.d.lead());
                let _ = self.d.w.hub().desk_pause_set(&project, self.t.stopped, ("You", ""), "");
            }
        }
    }
}
