//! What an item's chat opens with (#2088): the lead's plain description of it (ABOUT), its holder's plan (PLAN, the
//! earlier ones kept), the words Cue opened each of its sessions with (its briefs), and each time it was sent back or
//! moved to another session. Saved with the item, and in the window's snapshot at the item's top level.

use crate::desk::DeskItem;
use serde::{Deserialize, Serialize};

/// How many briefs and moves an item keeps.
pub const BRIEFS_KEPT: usize = 6;
pub const MOVES_KEPT: usize = 20;

/// An item's summary, kept flat with its other fields (`DeskItem::summary`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    /// The lead's short plain description of it: what is wrong or wanted and what will change, in two or three
    /// sentences (`ABOUT: #<id> | …`, or `| about: …` on its ITEM line). Its session's brief carries it (`About:`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// Its holder's plan for it, two to four plain sentences (`PLAN: #<id> | …`): when (ms) and from which session,
    /// by name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plan: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plan_at: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plan_by: String,
    /// Its earlier plans, oldest first: a new PLAN keeps the one it replaces here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plans_was: Vec<PlanWas>,
    /// The words Cue opened each of its sessions with: each brief (`crate::desk::handed_words`: a first start, a
    /// send-back to a fresh session, a move) as the session got it, newest last, the last `BRIEFS_KEPT`. Recorded as
    /// it's sent (desk/hub/core/briefs.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub briefs: Vec<Brief>,
    /// Each time it was sent back or moved to another session, oldest first, the last `MOVES_KEPT`. A move to a new
    /// session names it once its brief goes (`briefed`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<Move>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// An item's plan its holder replaced: its words, when it was said (ms) and by which session.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanWas {
    pub text: String,
    pub at: u64,
    pub by: String,
}

/// One brief Cue sent a session for an item: when (ms), to which session by name, its full words.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Brief {
    pub at: u64,
    pub to: String,
    pub text: String,
}

/// An item sent back or moved: when (ms), `kind` "sent_back" (at work again on your word or the lead's, after it was
/// done, to check or finishing) or "moved" (to another session or Desk), the session it went from and the one it went
/// to by name ("" while a new session for it hasn't started), and why.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Move {
    pub at: u64,
    pub kind: String,
    pub from: String,
    pub to: String,
    pub why: String,
}

impl DeskItem {
    /// Its holder's plan, said at `at` (ms) by `by`: the one it replaces kept in `plans_was`. False when it's the plan
    /// it has.
    pub(crate) fn plan_is(&mut self, text: &str, by: &str, at: u64) -> bool {
        let s = &mut self.summary;
        let text = text.trim();
        if text.is_empty() || s.plan == text {
            return false;
        }
        if !s.plan.is_empty() {
            let was = PlanWas { text: std::mem::take(&mut s.plan), at: s.plan_at, by: std::mem::take(&mut s.plan_by) };
            s.plans_was.push(was);
        }
        (s.plan, s.plan_at, s.plan_by) = (text.to_string(), at, by.to_string());
        true
    }

    /// A brief Cue sent session `to` (by name) for it at `at` (ms), kept: the last `BRIEFS_KEPT`. A move to a new
    /// session not named yet takes `to` as where it went.
    pub(crate) fn briefed(&mut self, to: &str, text: &str, at: u64) {
        let s = &mut self.summary;
        if let Some(m) = s.moves.last_mut().filter(|m| m.to.is_empty() && m.at <= at) {
            m.to = to.to_string();
        }
        s.briefs.push(Brief { at, to: to.to_string(), text: text.to_string() });
        let over = s.briefs.len().saturating_sub(BRIEFS_KEPT);
        s.briefs.drain(..over);
    }

    /// It was sent back (`kind` "sent_back") or moved ("moved") from session `from` to `to` (by name; "" a new
    /// session not started yet) at `at` (ms), for `why`: the last `MOVES_KEPT` kept.
    pub(crate) fn moved(&mut self, kind: &str, from: &str, to: &str, why: &str, at: u64) {
        let s = &mut self.summary;
        s.moves.push(Move { at, kind: kind.to_string(), from: from.to_string(), to: to.to_string(), why: why.trim().to_string() });
        let over = s.moves.len().saturating_sub(MOVES_KEPT);
        s.moves.drain(..over);
    }

    /// Sent back off holder `h` to `to` ("" a fresh session) for `why`: kept as a move, and it reopens where `h` held it
    /// (remote_place.rs `reopens_where_held`).
    pub(crate) fn sent_back_from(&mut self, h: &crate::desk::Holder, to: &str, why: &str, at: u64) {
        self.moved_on("sent_back", to, why, at);
        self.reopens_where_held(h);
    }

    /// It goes off its holder now (`remember_holder`), sent back or moved (`moved`) to `to`, for `why`. To another
    /// session (or a new one), its plan was its old holder's: kept in `plans_was`, so the next session writes its own.
    pub(crate) fn moved_on(&mut self, kind: &str, to: &str, why: &str, at: u64) {
        let from = self.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default();
        self.remember_holder();
        if to != from && !self.summary.plan.is_empty() {
            let s = &mut self.summary;
            let was = PlanWas { text: std::mem::take(&mut s.plan), at: std::mem::take(&mut s.plan_at), by: std::mem::take(&mut s.plan_by) };
            s.plans_was.push(was);
        }
        self.moved(kind, &from, to, why, at);
    }
}

/// The line `it`'s brief gives its ABOUT, right after its title ("" without one), labelled so its page finds it.
pub(crate) fn about_line(it: &DeskItem) -> String {
    let about = it.summary.about.trim();
    if about.is_empty() { String::new() } else { format!("\nAbout: {about}") }
}

/// What a session is asked for its plan on item `id`: shown at the top of the item's chat.
pub(crate) fn plan_words(id: &str) -> String {
    format!(
        "Soon after you start, write PLAN: #{id} | <two to four plain sentences: what you'll change and how you'll check it, no code, \
         file or function names> on a line of its own. If the plan changes, write a new PLAN line (the earlier one is kept)."
    )
}

/// What the lead is asked for an item it files: its ABOUT line, shown at the top of the item's chat.
pub(crate) const ABOUT_ASK: &str = "Give each item you file an ABOUT line: ABOUT: #<id> | <two or three plain sentences: what is wrong or wanted and what will change, in the owner's plain words, no code, file or function names> (or | about: … on its ITEM line).";

/// `part` of an ITEM line without its "about:" label, with its colon, so a title "About …" stays the title.
pub(crate) fn about_of(part: &str) -> Option<&str> {
    crate::desk::parse::labelled(part, "about").filter(|_| part[5..].trim_start().starts_with(':'))
}

/// "#12 | <words>" (or "#12 <words>"): item 12 and the words said of it (ABOUT, PLAN), as one line though they hold a
/// `|`. None without an id or words.
pub(crate) fn id_words(body: &str) -> Option<(String, String)> {
    let body = body.trim();
    if !body.starts_with('#') {
        return None;
    }
    let (head, rest) = match body.split_once('|') {
        Some((h, r)) if !h.trim().contains(' ') => (h.trim(), r),
        _ => body.split_once(char::is_whitespace)?,
    };
    let text = crate::desk::parse::unwrapped(rest.trim()).trim();
    (!text.is_empty()).then(|| Some((crate::desk::parse::id_of(head)?, text.to_string()))).flatten()
}
