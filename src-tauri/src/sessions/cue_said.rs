//! Cue's own words to a session (#836): known as Cue's when Cue sends them, so the chat never shows them as yours.
//!
//! Whatever sends them (Hub::tell, the Desk's messages, a lead's hello…) says so first (`cue_says`); the message of
//! yours the thread then notes with those words, Cue's copy or the agent's report of it, is marked `cue`. A kept
//! message holding Cue's words with yours knows which parts are Cue's (`cue_parts`), so yours go first, alone.

use super::Sessions;
use crate::model::now_ms;

/// How long Cue's words are known as its own: the agent's report of a message comes long before this.
const KEEP_MS: u64 = 30 * 60_000;
/// At most this many known at once (the oldest go first).
const MOST: usize = 64;

/// What kind of message of Cue's it is (#837), set where it's sent, never read from its words. The window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An item handed to a session ("Desk item #id (kind): …").
    Brief,
    /// Where an item goes, told to its holder: moved, a copy given or taken back, parked, paused, resumed, closed,
    /// dropped, open again, waiting for its branch.
    Route,
    /// The lead's NOTE, an option picked, an item folded into another.
    Note,
    /// Done? stuck? a teammate gone quiet, Carry on after a usage limit, continue; Resume or Stop of a background agent.
    Nudge,
    /// DONE and CHECK follow-ups: it isn't done, a check line to write again.
    FollowUp,
    /// To a lead: its Desk's changes, blocks and feed, the Desk paused or resumed, Away notices.
    Desk,
    /// To a lead: a session's TO LEAD, a cleanup question, an ASK passed on, a wait circle.
    Question,
    /// To a lead: Cue's answers to its own lines (route results, SHOW, refusals, Queued:, lands answered).
    Answer,
    /// To a crew's lead: its teammates' reviews, fixes, stop, commit, hand out, carried over.
    Crew,
    /// A hand-off note asked for, a fresh session's start from that note, a new lead's hello or hand-off.
    HandOff,
    /// Another Desk's lead (TELL DESK).
    Peer,
    /// Anything else of Cue's.
    Notice,
    /// To a lead: a change of its LANDS: saved at once for you (#1258), with Undo: it stays in the lead's chat.
    Saved,
}

impl Kind {
    pub const ALL: [Kind; 13] = [Kind::Brief, Kind::Route, Kind::Note, Kind::Nudge, Kind::FollowUp, Kind::Desk, Kind::Question, Kind::Answer, Kind::Crew, Kind::HandOff, Kind::Peer, Kind::Notice, Kind::Saved];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Brief => "brief",
            Kind::Route => "route",
            Kind::Note => "note",
            Kind::Nudge => "nudge",
            Kind::FollowUp => "followup",
            Kind::Desk => "desk",
            Kind::Question => "question",
            Kind::Answer => "answer",
            Kind::Crew => "crew",
            Kind::HandOff => "handoff",
            Kind::Peer => "peer",
            Kind::Notice => "notice",
            Kind::Saved => "saved",
        }
    }

    /// The kind `name` says (`as_str`); one Cue doesn't know is a Notice.
    pub fn named(name: &str) -> Kind {
        Kind::ALL.into_iter().find(|k| k.as_str() == name).unwrap_or(Kind::Notice)
    }
}

/// Who a message to a session is from, said where it's sent: yours, or Cue's of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    You,
    Cue(Kind),
}

/// What Cue sent lately, each as `plain` makes it, its kind, and when; and the request tags (#1534) words of Cue's
/// about to go carry: (its words as `plain` makes them, the tags, when), each taken once, by the message that
/// carries those words as it's marked Cue's (`take_reqs`). Words still waiting in a kept message (`waiting`) are
/// never forgotten for their age, so a message kept long behind a busy session keeps its kind and its tags.
#[derive(Default)]
pub struct CueSaid(Vec<(String, Kind, u64)>, Vec<(String, Vec<u64>, u64)>);

/// A new request tag (#1534), for your answer Cue passes on: the moment it's opened, never one given before.
pub fn new_request() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = now_ms();
    let before = LAST.fetch_max(now, std::sync::atomic::Ordering::SeqCst);
    if before < now {
        return now;
    }
    LAST.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}

/// `text` as Cue's words are compared: a Desk lead's `<desk>` block left out, every run of whitespace one space.
fn plain(text: &str) -> String {
    crate::desk::without_block(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words `t` are known still, at `now`: sent lately, or waiting in a kept message (`waiting`, each `plain`).
fn known(t: &str, at: u64, now: u64, waiting: &[String]) -> bool {
    now.saturating_sub(at) < KEEP_MS || waiting.iter().any(|w| w.contains(t))
}

/// The oldest of `list` beyond MOST dropped, those waiting in a kept message aside.
fn cap<T>(list: &mut Vec<T>, words: impl Fn(&T) -> &str, waiting: &[String]) {
    let mut excess = list.len().saturating_sub(MOST);
    list.retain(|e| {
        if excess == 0 || waiting.iter().any(|w| w.contains(words(e))) {
            return true;
        }
        excess -= 1;
        false
    });
}

impl CueSaid {
    fn add(&mut self, text: &str, kind: Kind, now: u64, waiting: &[String]) {
        let t = plain(text);
        if t.is_empty() {
            return;
        }
        self.0.retain(|(t, _, at)| known(t, *at, now, waiting));
        self.0.push((t, kind, now));
        cap(&mut self.0, |e| e.0.as_str(), waiting);
    }

    /// Words `text` of Cue's about to go carry request tags `reqs` (#1534).
    fn tag(&mut self, text: &str, reqs: &[u64], now: u64, waiting: &[String]) {
        let t = plain(text);
        if t.is_empty() || reqs.is_empty() {
            return;
        }
        self.1.retain(|(t, _, at)| known(t, *at, now, waiting));
        self.1.push((t, reqs.to_vec(), now));
        cap(&mut self.1, |e| e.0.as_str(), waiting);
    }

    /// The request tags of Cue's message `text`, taken: the union of those its words carry, one message or several
    /// kept and gone together. Each tag goes with the one message that carries its words: the same words sent to
    /// several sessions (your answer to several leads) leave the others' for them.
    fn take_reqs(&mut self, text: &str) -> Vec<u64> {
        let all = plain(text);
        let mut reqs: Vec<u64> = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        self.1.retain(|(t, r, _)| {
            if !all.contains(t.as_str()) || taken.contains(t) {
                return true;
            }
            taken.push(t.clone());
            reqs.extend(r);
            false
        });
        reqs.sort_unstable();
        reqs.dedup();
        reqs
    }

    /// You sent `text` yourself: the same words Cue sent before are yours this time, not Cue's.
    fn forget(&mut self, text: &str) {
        let t = plain(text);
        self.0.retain(|(k, _, _)| *k != t);
        self.1.retain(|(k, _, _)| *k != t);
    }

    /// `text` is Cue's words alone: one message it sent, or several it sent kept and gone together.
    pub fn all_cue(&self, text: &str) -> bool {
        self.kind_of(text).is_some()
    }

    /// The kind `text` was sent as when it's Cue's words alone (`all_cue`): several kept and gone together take the
    /// first one's kind; the same words sent twice, the latest's.
    pub fn kind_of(&self, text: &str) -> Option<Kind> {
        let mut rest = plain(text);
        if rest.is_empty() {
            return None;
        }
        if let Some((_, k, _)) = self.0.iter().rev().find(|(t, _, _)| *t == rest) {
            return Some(*k);
        }
        let mut known: Vec<(&str, Kind)> = self.0.iter().rev().map(|(t, k, _)| (t.as_str(), *k)).collect();
        known.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        let mut first: Option<(usize, Kind)> = None;
        for (t, k) in known {
            if let Some(i) = rest.find(t) {
                rest.replace_range(i..i + t.len(), "");
                if first.is_none_or(|(at, _)| i < at) {
                    first = Some((i, k));
                }
            }
        }
        first.filter(|_| rest.trim().is_empty()).map(|(_, k)| k)
    }
}

/// `text` (a kept message) without Cue's `parts` in it: your words alone, blank lines between them as you wrote them.
/// A part's Desk block is left out as it's looked for: a lead's kept message has its block made fresh as it goes
/// (hub/send.rs desk_fresh_held), so the block it was kept with is no longer in it (#868).
pub(super) fn without_parts(text: &str, parts: &[String]) -> String {
    let mut rest = text.to_string();
    for p in parts.iter().map(|p| crate::desk::without_block(p).trim()).filter(|p| !p.is_empty()) {
        if let Some(i) = rest.find(p) {
            rest.replace_range(i..i + p.len(), "");
        }
    }
    rest.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// Kept message `h` without Cue's words about the session's crew; None when there was nothing else.
pub(super) fn without_crew(mut h: crate::model::Exchange) -> Option<crate::model::Exchange> {
    let kinds = std::mem::take(&mut h.cue_kinds).into_iter().chain(std::iter::repeat(String::new()));
    let (crew, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut h.cue_parts).into_iter().zip(kinds).partition(|(_, k)| k == Kind::Crew.as_str());
    (h.cue_parts, h.cue_kinds) = rest.into_iter().unzip();
    if !crew.is_empty() {
        h.text = without_parts(&h.text, &crew.into_iter().map(|(p, _)| p).collect::<Vec<_>>());
    }
    (!h.text.trim().is_empty() || !h.images.is_empty()).then_some(h)
}

impl Sessions {
    /// Cue is about to send `text` to a session as a message of kind `kind`: it's Cue's, not yours, wherever it
    /// shows up next.
    pub fn cue_says(&mut self, text: &str, kind: Kind) {
        let waiting = self.waiting_words();
        self.1.add(text, kind, now_ms(), &waiting);
        self.3.cue_sent(text, kind);
    }

    /// Words `text` of Cue's about to go to a session serve your requests `reqs` (#1534): Cue's answer to a reply that
    /// served them, or your own answer Cue passes on. The message that carries them takes them (`mark_cue`).
    pub fn tag_words(&mut self, text: &str, reqs: &[u64]) {
        let waiting = self.waiting_words();
        self.1.tag(text, reqs, now_ms(), &waiting);
    }

    /// The words of every message still kept for a session or on its way from being kept, as `plain` makes them:
    /// Cue's words in them aren't forgotten while they wait.
    fn waiting_words(&self) -> Vec<String> {
        self.0.values().flat_map(|s| s.held.as_ref().map(|h| h.text.as_str()).into_iter().chain(s.kept_on_way.as_deref())).map(plain).filter(|t| !t.is_empty()).collect()
    }

    /// You are about to send `text`: yours, even when Cue sent the same words a while ago.
    pub fn you_say(&mut self, text: &str) {
        self.1.forget(text);
    }

    /// The kind Cue sent `text` as, when it's Cue's words alone.
    pub fn cue_kind(&self, text: &str) -> Option<Kind> {
        self.1.kind_of(text)
    }

    /// The words in message `e` you typed or said yourself, alone (#2069): "" for one of Cue's (a note, brief, answer,
    /// report or notice), a card's answer, or a kept message holding only Cue's words. A kept message is marked by
    /// its parts (`cue_parts`), never `cue`, so those are taken out; Cue's "About #12 (…): " wrapping too.
    pub fn words_of_yours(&self, e: &crate::model::Exchange) -> String {
        if e.role != "you" || e.cue || e.decision {
            return String::new();
        }
        let mine = without_parts(&e.own_words(), &e.cue_parts);
        if self.1.all_cue(&mine) { String::new() } else { mine }
    }

    /// Session `session_id`'s latest message of yours marked Cue's when it's Cue's words alone.
    pub(super) fn mark_cue(&mut self, session_id: &str) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        let Some(e) = s.thread.iter_mut().rev().find(|e| e.role == "you") else { return };
        if e.cue || e.decision {
            return;
        }
        self.2.mark(e);
        if let Some(k) = self.1.kind_of(&e.text) {
            e.cue = true;
            e.kind = k.as_str().to_string();
            e.reqs = self.1.take_reqs(&e.text);
        }
    }

    /// Kept message `text` just kept for `session_id` (or put back): noted as Cue's part of it when it's Cue's.
    pub(super) fn held_part(&mut self, session_id: &str, text: &str) {
        if text.trim().is_empty() || !self.1.all_cue(text) {
            return;
        }
        let kind = self.1.kind_of(text).unwrap_or(Kind::Notice).as_str().to_string();
        if let Some(h) = self.0.get_mut(session_id).and_then(|s| s.held.as_mut()) {
            h.cue_parts.push(text.trim().to_string());
            h.cue_kinds.push(kind);
        }
    }

    /// Cue's words still waiting after a restart (#1909: its memory of them went with the Cue that sent them): each
    /// kept part, by the kind saved with it, and each queued message of Cue's, known as Cue's again. So when one goes,
    /// its copy in the chat is Cue's (Activity's on the Desk), never a message of yours.
    pub(super) fn relearn_waiting(&mut self) {
        let held = self.0.values().filter_map(|s| s.held.as_ref()).flat_map(|h| h.cue_parts.iter().enumerate().map(|(i, p)| (p.clone(), h.cue_kinds.get(i).cloned().unwrap_or_default())));
        let queued = self.0.values().filter_map(|s| s.queued.as_ref()).filter(|q| q.cue).map(|q| (q.text.clone(), q.kind.clone()));
        let words: Vec<(String, String)> = held.chain(queued).collect();
        for (text, kind) in words {
            self.cue_says(&text, Kind::named(&kind));
        }
    }

    /// The kept message for `session_id` to send now when it holds Cue's words and yours (#836): yours go now, alone;
    /// Cue's stay kept, after them, for its next turn, a message of their own (as a Desk lead's are, #831). None when
    /// it doesn't hold both.
    pub fn held_cue_apart(&mut self, session_id: &str) -> Option<(String, String)> {
        let h = self.0.get(session_id)?.held.as_ref()?;
        if h.cue_parts.is_empty() {
            return None;
        }
        let mine = without_parts(&h.text, &h.cue_parts);
        // Nothing of yours left but a Desk block, Cue's too (#868): all Cue's, one message.
        if crate::desk::without_block(&mine).trim().is_empty() {
            return None;
        }
        let cues: Vec<&str> = h.cue_parts.iter().map(|p| crate::desk::without_block(p).trim()).filter(|p| !p.is_empty()).collect();
        Some((mine, cues.join("\n\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_words_are_known_alone_or_kept_together_never_with_yours() {
        let mut c = CueSaid::default();
        c.add("Your DONE for #832 is in, but its check line needs another go.\nWrite it again.", Kind::FollowUp, 1, &[]);
        c.add("<desk v=\"1\">\nitems\n</desk>\n\nThe Desk is paused: stop at a safe point.", Kind::Desk, 2, &[]);
        assert!(c.all_cue("Your DONE for #832 is in, but its check line needs another go.  Write it again."), "spacing aside");
        assert!(c.all_cue("The Desk is paused: stop at a safe point."), "its Desk block aside");
        assert!(c.all_cue("Your DONE for #832 is in, but its check line needs another go.\nWrite it again.\n\nThe Desk is paused: stop at a safe point."), "two of Cue's, kept together");
        assert!(!c.all_cue("Your DONE for #832 is in, but its check line needs another go.\nWrite it again.\n\nand also fix the header"), "with words of yours");
        assert!(!c.all_cue("fix the header"));
        assert!(!c.all_cue("  "));
    }

    #[test]
    fn cues_words_are_forgotten_after_a_while() {
        let mut c = CueSaid::default();
        c.add("Carry on where you stopped.", Kind::Nudge, 1, &[]);
        c.add("Something else.", Kind::Notice, 1 + KEEP_MS, &[]);
        assert!(!c.all_cue("Carry on where you stopped."));
    }

    /// Cue's `text`, of kind Answer, tagged `reqs` as it goes at `now`, with `waiting` kept.
    fn tagged(c: &mut CueSaid, text: &str, reqs: &[u64], now: u64, waiting: &[String]) {
        c.tag(text, reqs, now, waiting);
        c.add(text, Kind::Answer, now, waiting);
    }

    #[test]
    fn several_of_cues_messages_gone_together_carry_all_their_tags_once() {
        let mut c = CueSaid::default();
        tagged(&mut c, "Refused: SHOW #9: there's no #9 on this Desk.", &[5], 1, &[]);
        tagged(&mut c, "Queued: #4 is next for docs.", &[7, 5], 2, &[]);
        c.add("The Desk is paused.", Kind::Desk, 3, &[]);
        let joined = "Refused: SHOW #9: there's no #9 on this Desk.\n\nQueued: #4 is next for docs.\n\nThe Desk is paused.";
        assert_eq!(c.kind_of(joined), Some(Kind::Answer), "the first one's kind");
        assert_eq!(c.take_reqs(joined), vec![5, 7], "the union");
        assert_eq!(c.take_reqs(joined), Vec::<u64>::new(), "taken by the one message that carried them");
    }

    #[test]
    fn a_tagged_message_kept_past_the_limit_keeps_its_kind_and_tags() {
        let words = "Your ASK: Serif or sans?\nThe answer: Sans";
        let kept = vec![plain(&format!("fix the footer\n\n{words}"))];
        let mut c = CueSaid::default();
        tagged(&mut c, words, &[11], 1, &kept);
        // Something else said long after, while it still waits behind a busy turn: it's known still.
        c.add("Something else.", Kind::Notice, 2 + KEEP_MS, &kept);
        c.tag("Another answer.", &[12], 2 + KEEP_MS, &kept);
        assert_eq!(c.kind_of(words), Some(Kind::Answer));
        assert_eq!(c.take_reqs(words), vec![11]);
        // Not waiting any more: forgotten for its age as before.
        tagged(&mut c, words, &[13], 3, &[]);
        c.add("Something else.", Kind::Notice, 4 + KEEP_MS, &[]);
        c.tag("Another answer.", &[12], 4 + KEEP_MS, &[]);
        assert_eq!(c.kind_of(words), None);
        assert_eq!(c.take_reqs(words), Vec::<u64>::new());
    }

    #[test]
    fn your_words_glued_onto_tagged_words_of_cues_stay_yours() {
        let mut c = CueSaid::default();
        tagged(&mut c, "Queued: #4 is next for docs.", &[7], 1, &[]);
        assert_eq!(c.kind_of("Queued: #4 is next for docs.\n\nand make the footer wider"), None, "yours, not Cue's");
        // The same words typed by you are yours: their tag goes with Cue's words.
        c.forget("Queued: #4 is next for docs.");
        assert_eq!(c.take_reqs("Queued: #4 is next for docs."), Vec::<u64>::new());
    }

    #[test]
    fn your_words_are_what_is_left_without_cues_parts() {
        let parts = vec!["Your teammate docs has gone quiet.".to_string()];
        assert_eq!(without_parts("fix the header\n\nYour teammate docs has gone quiet.\n\nand the footer", &parts), "fix the header\n\nand the footer");
        assert_eq!(without_parts("Your teammate docs has gone quiet.", &parts), "");
    }

    #[test]
    fn cues_words_to_a_session_are_cues_in_its_chat_and_go_after_yours() {
        let dir = std::env::temp_dir().join(format!("cue-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        // Settings -> Chat: kept till its turn ends (#1868: else yours goes in at its next step).
        crate::config::set("send.busy", serde_json::json!("turn")).unwrap();
        let origin = crate::model::Origin { session_id: "s6".into(), harness: "claude".into(), ..Default::default() };
        let hub = crate::hub::Hub::new(None);
        hub.event(origin, "active", "refactor the router".into(), vec![], "");
        let nudge = "Your teammate docs has gone quiet. Ask it where it is.";
        // Kept while it works: yours and Cue's in one kept message, Cue's known as its part.
        hub.send_to_session("s6", "fix the footer", &[], false).unwrap();
        hub.tell("s6", nudge, Kind::Nudge).unwrap();
        let held = |h: &crate::hub::Hub| h.read(|st| st.sessions.held("s6")).unwrap();
        assert_eq!(held(&hub).text, format!("fix the footer\n\n{nudge}"));
        assert_eq!(held(&hub).cue_parts, vec![nudge.to_string()]);
        // Sent when the turn ends: yours go first, alone; Cue's stay kept for the next turn.
        let now = hub.write(|st| crate::desk::hub::lead::held_yours_first(st, "s6")).unwrap();
        assert_eq!(now.text, "fix the footer");
        assert!(now.cue_parts.is_empty());
        // Esc / Cancel takes back what's kept, as before: Cue's words with yours (a Send fixes you change your mind on).
        assert_eq!(hub.unhold("s6").map(|e| e.text), Some(format!("fix the footer\n\n{nudge}")));
        // In the chat: Cue's words as the agent reports them are Cue's; yours are yours, the same words typed by you
        // never Cue's unless Cue sent them.
        let last_you = |h: &crate::hub::Hub| h.read(|st| st.sessions.thread("s6")).into_iter().rev().find(|e| e.role == "you").unwrap();
        hub.write(|st| st.sessions.note("s6", "you", &format!("{nudge}\n"), 50));
        assert!(last_you(&hub).cue, "Cue's");
        assert_eq!(last_you(&hub).kind, "nudge", "of the kind it was sent as");
        hub.write(|st| st.sessions.note("s6", "agent", "Asked docs.", 50));
        hub.write(|st| st.sessions.note("s6", "you", "fix the footer", 50));
        assert!(!last_you(&hub).cue, "yours");
        assert_eq!(last_you(&hub).kind, "", "yours have no kind");
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_kind_cue_sends_is_that_kind_in_the_chat_and_the_same_words_from_you_are_yours() {
        let dir = std::env::temp_dir().join(format!("cue-kinds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = crate::model::Origin { session_id: "s7".into(), harness: "claude".into(), ..Default::default() };
        let hub = crate::hub::Hub::new(None);
        hub.event(origin, "active", "refactor the router".into(), vec![], "");
        let last_you = |h: &crate::hub::Hub| h.read(|st| st.sessions.thread("s7")).into_iter().rev().find(|e| e.role == "you").unwrap();
        // Kept while it works; each comes back in its chat as the agent reports it.
        for k in Kind::ALL {
            let words = format!("A message of kind {}.", k.as_str());
            hub.tell("s7", &words, k).unwrap();
            hub.write(|st| st.sessions.note("s7", "you", &words, 50));
            let e = last_you(&hub);
            assert!(e.cue, "{words} is Cue's");
            assert_eq!(e.kind, k.as_str(), "{words}");
            hub.write(|st| st.sessions.note("s7", "agent", "OK.", 50));
        }
        // The same words, sent by you: yours, with no kind.
        let words = format!("A message of kind {}.", Kind::Nudge.as_str());
        hub.send_to_session("s7", &words, &[], false).unwrap();
        hub.write(|st| st.sessions.note("s7", "you", &words, 50));
        let e = last_you(&hub);
        assert!(!e.cue && e.kind.is_empty(), "yours: {e:?}");
        // A kind the window names that Cue doesn't know is a notice.
        assert_eq!(Kind::named("nudge"), Kind::Nudge);
        assert_eq!(Kind::named("whatever"), Kind::Notice);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
