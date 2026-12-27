//! Leads of Desks on the same repository telling each other (#540, docs/desk-coordination-plan.md, option B step 2).
//! `TELL DESK: <Desk> | <words>` goes to that Desk's lead, `TELL DESKS: <words>` to every other Desk lead on the
//! repository, and a HOLD tells them too (desk/holds.rs). Cue finds the Desks itself: the lead needs no lookups. Each
//! goes as Cue's own message to that lead (desk/hub/lead/send.rs `desk_send_cue`: live, kept while it's busy,
//! resumed when parked), headed so its chat draws it as the FROM ANOTHER DESK band (ui/desk/lead.js, #472). Every
//! band sent is kept (`Band`, saved in desk_bands) with whether it was answered, for the question when one goes
//! unanswered (step 5), and noted as a minor decision on both Desks.

use serde::{Deserialize, Serialize};

use crate::desk::holds::repo_key;
use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::turn::route::decide_call;
use crate::desk::parse::Line;
use crate::hub::Store;

/// How long a band is kept: past a day it's neither answered nor asked about.
pub const BAND_KEEP_MS: u64 = 24 * 60 * 60 * 1000;

/// One band sent: Desk `from`'s lead (`by`, its name then; `sid`, its session) told Desk `to`'s lead `text` (its own
/// words), about `item` (an item of `from`'s, when the words start with its #id) at `at` (ms). `ask`: a TELL, which
/// answers open TELLs and can be answered (a HOLD's heads-up isn't); it waits on an answer only when its words ask
/// something (`wants_answer`, #1833);`answered`: when `to`'s lead told `from` back (0: not yet).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Band {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub item: Option<String>,
    pub text: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub sid: String,
    pub at: u64,
    #[serde(default)]
    pub ask: bool,
    #[serde(default)]
    pub answered: u64,
    /// When the user was asked about it (desk/escalate.rs: unanswered, or a lead's DISAGREE with it; 0: never).
    #[serde(default)]
    pub asked: u64,
    /// It answered an open band from `to`: a reply, never asked about as unanswered (desk/escalate.rs).
    #[serde(default)]
    pub reply: bool,
    /// What it is (#1123): "" a lead's TELL DESK, TELL DESKS or HOLD; "note" a session's TO LEAD or a lead's NOTE on
    /// one of `to`'s items (`from` then the sender's Desk, "" when it's on none).
    #[serde(default)]
    pub kind: String,
    /// The sender's Desk's name and project when it was sent (#1123): the band still says them once that Desk is gone.
    #[serde(default)]
    pub from_desk: String,
    #[serde(default)]
    pub from_project: String,
    /// A finding (#1129, kind "finding"): the project or Desk its sender named. `to` is "" while it's held for the
    /// user to give to a Desk; `given`, when they did (0: Cue sent it to the one Desk that matched, or it's held).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aim: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub given: u64,
    /// A session's TO LEAD (#1172, kind "lead"; `sid` and `by` the sender, `to` the Desk it went to): the lead it
    /// reached (its name then, and session), when (`delivered`, 0 while it's on its way), or why it didn't (`why`);
    /// `answered` and `answer`: that lead's NOTE on the item after it. Both chats draw it as a band from these.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lead: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lead_sid: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub delivered: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answer: String,
    /// A session's question to a related item's session (#1824, kind "peer", desk/hub/turn/peer.rs): `item` the
    /// asker's item, `by`/`sid` the asker, `text` its question, `at` when; `to_item` the item asked, `to_name`/`to_sid`
    /// whoever held it then (the answerer); `thread` one per asker's and asked item while it's open, `round` 1 to 3;
    /// `state` "sending" | "machine_away" | "delivered" | "answered" | "choice" | "to_lead" | "done"; `delivered`,
    /// `answered`, `answer` (the REPLY, or the CHOICE's question) and `why` (why it went to the lead) as above;
    /// `user_answer`: your answer to its CHOICE.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to_item: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to_sid: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thread: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub round: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub user_answer: String,
    /// A CHOICE's card you dismissed without answering (#1824): not raised again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dismissed: bool,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Band {
    /// Its key where it's saved: one band a sender, receiver and time.
    pub fn key(&self) -> String {
        // A finding keeps its key once it's given to a Desk (#1129): one a sender and time.
        if self.kind == "finding" {
            return format!("finding:{}@{}", self.from, self.at);
        }
        // A session's TO LEAD (#1172): one a sender, Desk and time.
        if self.kind == "lead" {
            return format!("lead:{}>{}@{}", self.sid, self.to, self.at);
        }
        // A session's question to another (#1824): one a thread and round.
        if self.kind == "peer" {
            return format!("peer:{}#{}", self.thread, self.round);
        }
        format!("{}>{}@{}", self.from, self.to, self.at)
    }

    /// Still kept (#1123): from the last day, or a note on an item, which its item's chat shows however old.
    pub fn kept(&self, now: u64) -> bool {
        // A finding given to a Desk counts from when it was given (#1129).
        // A question between sessions (#1824) too: both items' chats show it.
        self.kind == "note" || self.kind == "peer" || self.held() || now.saturating_sub(self.at.max(self.given)) < BAND_KEEP_MS
    }

    /// A finding no Desk clearly owned, waiting for the user to give it to one (#1129).
    pub fn held(&self) -> bool {
        self.kind == "finding" && self.to.is_empty()
    }

    /// Waits on an answer (#1833): a TELL whose words ask something (`words_ask`), not one that answers another. A
    /// heads-up that asks nothing ("#12 landed", "#4 moved to Loops") is only delivered: never brought to the user.
    pub fn wants_answer(&self) -> bool {
        self.ask && !self.reply && words_ask(&self.text)
    }

    /// Recent enough to ask the user about when it goes unanswered (desk/escalate.rs): one kept only for its Desk's
    /// band is past that.
    pub fn recent(&self, now: u64) -> bool {
        now.saturating_sub(self.at) < BAND_KEEP_MS
    }
}

/// `TELL DESK: <Desk> | <words>` (`to` Some) or `TELL DESKS: <words>` (`to` None), read by parse.rs's `one`. `item`:
/// the #id the words start with, if they do.
pub(crate) fn parse(word: &str, body: &str) -> Option<Line> {
    let (to, words) = match word {
        "TELL DESK" => {
            let (to, words) = body.split_once('|')?;
            let to = to.trim().trim_matches(['`', '"', '*']).trim();
            (Some(to.to_string()).filter(|t| !t.is_empty())?, words.trim())
        }
        "TELL DESKS" => return Some(body.trim()).filter(|w| !w.is_empty()).map(|w| Line::Tell { to: None, item: item_of(w), text: w.to_string() }),
        _ => return None,
    };
    (!words.is_empty()).then(|| Line::Tell { to: Some(to), item: item_of(words), text: words.to_string() })
}

/// Whether a TELL's words ask something (#1833): a "?" ending a word ("Land it first?", "ok?)"), not one inside it
/// (a link's "?q=1"). How the lead marks a question (lead_skills/other_desks.md).
pub(crate) fn words_ask(words: &str) -> bool {
    let c: Vec<char> = words.chars().collect();
    c.iter().enumerate().any(|(i, &ch)| ch == '?' && c.get(i + 1).is_none_or(|n| n.is_whitespace() || matches!(n, ')' | '"' | '\'' | '*' | '`' | '?' | '!' | '.' | ',' | '’' | '”')))
}

/// The #id words start with ("#533 is half done…"), if they do.
pub(crate) fn item_of(words: &str) -> Option<String> {
    let id: String = words.strip_prefix('#')?.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    (!id.is_empty()).then(|| id.to_ascii_lowercase())
}

/// The other Desks with a lead on the repository Desk `desk` works on (desk/holds.rs `repo_key`), by name.
pub(crate) fn others_on_repo(st: &Store, desk: &str) -> Vec<String> {
    let key = repo_key(st, desk);
    let mut out: Vec<String> = st.desk.lead.keys().filter(|d| *d != desk && repo_key(st, d) == key).cloned().collect();
    out.sort_by_key(|d| st.desk.name_of(d).to_lowercase());
    out
}

/// The other Desk on Desk `desk`'s repository that `t` names (its id or name), or why there's none, in words that
/// follow "Refused: <line>: ".
pub(crate) fn desk_named(st: &Store, desk: &str, t: &str) -> Result<String, String> {
    let others = others_on_repo(st, desk);
    let names = others.iter().map(|d| st.desk.name_of(d).to_string()).collect::<Vec<_>>().join(", ");
    if others.is_empty() {
        return Err("no other Desk with a lead is on this repository. You can carry on: nobody else works on this code.".into());
    }
    let named = |d: &str| d == t || st.desk.name_of(d).eq_ignore_ascii_case(t);
    if named(desk) {
        return Err(format!("it's your own Desk. You can tell another Desk on this repository: {names}."));
    }
    others.iter().find(|d| named(d)).cloned().ok_or_else(|| format!("no such Desk on this repository. You can tell one of these: {names}."))
}

/// The other Desk with a lead that `t` names for a TELL DESK (#1123: on any repository, those on Desk `desk`'s own
/// first), or why there's none, in words that follow "Refused: <line>: ".
fn desk_named_any(st: &Store, desk: &str, t: &str) -> Result<String, String> {
    let same = others_on_repo(st, desk);
    let mut rest: Vec<String> = st.desk.lead.keys().filter(|d| *d != desk && !same.contains(d)).cloned().collect();
    rest.sort_by_key(|d| st.desk.name_of(d).to_lowercase());
    let others: Vec<String> = same.into_iter().chain(rest).collect();
    let names = others.iter().map(|d| st.desk.name_of(d).to_string()).collect::<Vec<_>>().join(", ");
    if others.is_empty() {
        return Err("no other Desk has a lead. You can carry on: nobody else works here.".into());
    }
    let named = |d: &str| d == t || st.desk.name_of(d).eq_ignore_ascii_case(t);
    if named(desk) {
        return Err(format!("it's your own Desk. You can tell another Desk: {names}."));
    }
    others.iter().find(|d| named(d)).cloned().ok_or_else(|| format!("no such Desk. You can tell one of these: {names}."))
}

/// The lead of Desk `desk` (`by`, session `sid`) said `TELL DESK: <to> | <text>` or `TELL DESKS: <text>`: the band
/// sent, and what the lead is told of it ("Told: loops." or "Refused: …").
#[allow(clippy::too_many_arguments)]
pub(crate) fn tell_said(st: &mut Store, desk: &str, by: &str, sid: &str, to: Option<String>, item: Option<String>, text: &str, now: u64, fx: &mut Effects) -> String {
    let others = others_on_repo(st, desk);
    let line = to.as_deref().map_or("TELL DESKS".to_string(), |t| format!("TELL DESK {t}"));
    // TELL DESKS: every other Desk on this repository; TELL DESK: one Desk, on any repository (#1123).
    if to.is_none() && others.is_empty() {
        return format!("Refused: {line}: no other Desk with a lead is on this repository. You can carry on: nobody else works on this code.");
    }
    let to = match to {
        None => others,
        Some(t) => match desk_named_any(st, desk, &t) {
            Ok(d) => vec![d],
            Err(no) => return format!("Refused: {line}: {no}"),
        },
    };
    let item = item.map(|i| st.desk.canon(&i));
    let told = send(st, desk, by, sid, &to, item, text, true, now, fx);
    // Asked while answering you: each lead's answer back comes to your chat (#2027).
    let reqs = st.sessions.reply_reqs(sid);
    for d in &to {
        let who = format!("{}'s lead", st.desk.name_of(d));
        crate::desk::hub::turn::for_you::ask(st, crate::desk::hub::turn::for_you::desk_key(desk, d), sid, &who, reqs.clone(), now);
    }
    format!("Told: {}.", told.join(", "))
}

/// Desk `from`'s lead (`by`, session `sid`) tells the leads of Desks `to` its `words` (about its item `item`): each
/// sent the band, kept, and noted on both Desks. `ask`: a TELL, which is answered, and which answers the open TELLs
/// those Desks sent `from`. The names of the Desks told.
#[allow(clippy::too_many_arguments)]
pub(crate) fn send(st: &mut Store, from: &str, by: &str, sid: &str, to: &[String], item: Option<String>, words: &str, ask: bool, now: u64, fx: &mut Effects) -> Vec<String> {
    let words = words.trim();
    let from_name = st.desk.name_of(from).to_string();
    st.desk.bands.retain(|b| b.kept(now));
    let mut replied: Vec<String> = Vec::new();
    if ask {
        for b in st.desk.bands.iter_mut().filter(|b| b.ask && b.answered == 0 && b.to == from && to.contains(&b.from)) {
            b.answered = now;
            replied.push(b.from.clone());
            fx.bands.push(b.clone());
        }
    }
    let text = band_text(&from_name, by, item.as_deref(), words);
    let own_item = item.clone().filter(|i| st.desk.item(i).is_some_and(|it| it.project == from));
    let mut told = Vec::new();
    for d in to {
        let at = free_at(st, from, d, now);
        let from_project = project_name(st, from);
        let b = Band { from: from.into(), to: d.clone(), item: item.clone(), text: words.into(), by: by.into(), sid: sid.into(), at, ask, answered: 0, asked: 0, reply: replied.contains(d), from_desk: from_name.clone(), from_project, ..Band::default() };
        st.desk.bands.push(b.clone());
        fx.bands.push(b);
        // An answer to what Desk `d`'s lead asked this one for you (#2027): it carries your question back.
        if ask {
            crate::desk::hub::turn::for_you::answered(st, &crate::desk::hub::turn::for_you::desk_key(d, from), &text);
        }
        fx.tells.push((d.clone(), text.clone(), sid.to_string(), crate::sessions::Kind::Peer));
        let to_name = st.desk.name_of(d).to_string();
        decide_call(st, from, own_item.clone(), by, sid, (&format!("Told {to_name}'s lead: {words}"), "", true), true, now, fx);
        decide_call(st, d, None, by, sid, (&format!("{from_name}'s lead told this Desk: {words}"), "", true), true, now, fx);
        told.push(to_name);
    }
    told
}

/// The band as the receiving lead gets it (after its Desk's summary). Its chat reads the head back to draw the FROM
/// ANOTHER DESK band (ui/desk/lead.js `DESK_TOLD`): keep the two in step.
pub(crate) fn band_text(from_name: &str, by: &str, item: Option<&str>, words: &str) -> String {
    let about = item.map(|i| format!(" · about #{i}")).unwrap_or_default();
    format!("[From another Desk: {from_name} · lead {by}{about}]\n{}\n\n(To answer: TELL DESK: {from_name} | <your words>.)", words.trim())
}

/// Desk `desk`'s project as a band names it (#1123): its folder's name.
fn project_name(st: &Store, desk: &str) -> String {
    let p = st.desk.project_of(desk);
    std::path::Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p).to_string()
}

/// A free time for a band from `from` to `to` at about `at`: one band a sender, receiver and time.
fn free_at(st: &Store, from: &str, to: &str, mut at: u64) -> u64 {
    while st.desk.bands.iter().any(|b| b.from == from && b.to == to && b.at == at) {
        at += 1;
    }
    at
}

/// `FINDING: <project or Desk> | <what's wrong> | steps: … | evidence: …` (#1129), read by parse.rs's `one`: the
/// parts after what's wrong each on a line of their own.
pub(crate) fn parse_finding(body: &str) -> Option<Line> {
    let mut parts = body.split('|').map(str::trim);
    let aim = parts.next()?.trim_matches(['`', '"', '*']).trim().to_string();
    let text = parts.filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n");
    (!aim.is_empty() && !text.is_empty() && !aim.starts_with('<')).then_some(Line::Finding { aim, text })
}

/// The Desks with a lead, other than `desk`, that own what a finding names (`aim`): those by that name, else those on
/// a project by that folder name or path. Several or none: no clear owner.
fn owners(st: &Store, desk: &str, aim: &str) -> Vec<String> {
    let aim = aim.trim_end_matches('/');
    let led = || st.desk.lead.keys().filter(|d| *d != desk);
    let mut by_name: Vec<String> = led().filter(|d| st.desk.name_of(d).eq_ignore_ascii_case(aim)).cloned().collect();
    if by_name.is_empty() {
        by_name = led().filter(|d| project_name(st, d).eq_ignore_ascii_case(aim) || st.desk.project_of(d).trim_end_matches('/') == aim).cloned().collect();
    }
    by_name.sort_by_key(|d| st.desk.name_of(d).to_lowercase());
    by_name
}

/// The finding for Desk `d` as its lead gets it: the band's head (ui/desk/lead.js `DESK_TOLD`), the words, and that
/// it's that lead's to decide.
fn finding_text(from_name: &str, by: &str, aim: &str, words: &str) -> String {
    format!("[From another Desk: {from_name} · lead {by} · finding for {aim}]\n{}\n\n(To answer: TELL DESK: {from_name} | <your words>. A finding: yours to decide whether to file it, with ITEM:, or to let it go.)", words.trim())
}

/// A finding `b` (held or new) goes to Desk `d`'s lead: kept, sent, noted on both Desks.
fn deliver(st: &mut Store, b: &mut Band, d: &str, now: u64, fx: &mut Effects) {
    b.to = d.to_string();
    let to_name = st.desk.name_of(d).to_string();
    fx.tells.push((d.to_string(), finding_text(&b.from_desk, &b.by, &b.aim, &b.text), b.sid.clone(), crate::sessions::Kind::Peer));
    let first = b.text.lines().next().unwrap_or("").to_string();
    let (from, by, sid) = (b.from.clone(), b.by.clone(), b.sid.clone());
    decide_call(st, &from, None, &by, &sid, (&format!("Finding for {}: sent to {to_name}'s lead: {first}", b.aim), "", true), true, now, fx);
    decide_call(st, d, None, &by, &sid, (&format!("Finding from {}'s lead: {first}", b.from_desk), "", true), true, now, fx);
}

/// The lead of Desk `desk` (`by`, session `sid`) said `FINDING: <aim> | <text>` (#1129): sent to the one other Desk
/// that owns `aim`, or held for the user to give to one. What the lead is told ("Delivered: …", "Held: …", "Refused: …").
#[allow(clippy::too_many_arguments)]
pub(crate) fn finding_said(st: &mut Store, desk: &str, by: &str, sid: &str, aim: &str, text: &str, now: u64, fx: &mut Effects) -> String {
    let own = st.desk.name_of(desk).eq_ignore_ascii_case(aim) || project_name(st, desk).eq_ignore_ascii_case(aim);
    let to = owners(st, desk, aim);
    if to.is_empty() && own {
        return format!("Refused: FINDING {aim}: that's this Desk's own project. File it here with ITEM:.");
    }
    st.desk.bands.retain(|b| b.kept(now));
    let mut at = now;
    while st.desk.bands.iter().any(|b| b.kind == "finding" && b.from == desk && b.at == at) {
        at += 1;
    }
    let from_desk = st.desk.name_of(desk).to_string();
    let mut b = Band { from: desk.into(), text: text.trim().into(), by: by.into(), sid: sid.into(), at, kind: "finding".into(), from_project: project_name(st, desk), from_desk, aim: aim.into(), ..Band::default() };
    let told = match to.as_slice() {
        [d] => {
            deliver(st, &mut b, d, now, fx);
            let d_name = st.desk.name_of(d).to_string();
            format!("Delivered: your finding for {aim} went to {d_name}'s lead ({d_name} Desk · {}), which decides whether to file it.", project_name(st, d))
        }
        _ => {
            let why = if to.is_empty() { format!("no Desk with a lead is on {aim}") } else { format!("{} Desks could own it: {}", to.len(), to.iter().map(|d| st.desk.name_of(d)).collect::<Vec<_>>().join(", ")) };
            let first = b.text.lines().next().unwrap_or("").to_string();
            decide_call(st, desk, None, by, sid, (&format!("Finding for {aim} held for you to give to a Desk ({why}): {first}"), "", true), true, now, fx);
            format!("Held: {why}, so your finding waits in your chat for the owner to give it to a Desk. Nothing more to do.")
        }
    };
    st.desk.bands.push(b.clone());
    fx.bands.push(b);
    told
}

/// The user gave Desk `from`'s held finding (sent at `at`) to Desk `to` (#1129): sent to its lead. Its band, or why not.
pub(crate) fn give_finding(st: &mut Store, from: &str, at: u64, to: &str, now: u64, fx: &mut Effects) -> Result<Band, String> {
    if !st.desk.lead.contains_key(to) {
        return Err("that Desk has no lead to give it to".into());
    }
    if to == from {
        return Err("that's the Desk that found it".into());
    }
    let i = st.desk.bands.iter().position(|b| b.kind == "finding" && b.from == from && b.at == at).ok_or("no such finding")?;
    if !st.desk.bands[i].held() {
        return Err("that finding has gone to a Desk already".into());
    }
    let mut b = st.desk.bands[i].clone();
    b.given = now;
    deliver(st, &mut b, to, now, fx);
    st.desk.bands[i] = b.clone();
    fx.bands.push(b.clone());
    Ok(b)
}

/// A note on item `id` of Desk `to` from someone not of that Desk (#1123): `by` (session `sid`, of Desk `from`, or
/// of none: "" with its `project`) said `words`. Kept as a band; the lead
/// still gets the note in its chat as before; the band shows in the item's own chat.
#[allow(clippy::too_many_arguments)]
pub(crate) fn note_band(st: &mut Store, from: &str, project: &str, by: &str, sid: &str, to: &str, id: &str, words: &str, now: u64, fx: &mut Effects) -> Band {
    st.desk.bands.retain(|b| b.kept(now));
    let at = free_at(st, from, to, now);
    let from_desk = if from.is_empty() { String::new() } else { st.desk.name_of(from).to_string() };
    let from_project = if from.is_empty() { project.to_string() } else { project_name(st, from) };
    let b = Band { from: from.into(), to: to.into(), item: Some(id.into()), text: words.trim().into(), by: by.into(), sid: sid.into(), at, kind: "note".into(), from_desk, from_project, ..Band::default() };
    st.desk.bands.push(b.clone());
    fx.bands.push(b.clone());
    b
}

/// Session `sid` (`by`, of Desk `from`, or of none: "") wrote TO LEAD `words` for Desk `to`'s lead, on item `item`
/// (#1172): kept as a band (kind "lead") the sender's chat and the lead's draw, on its way till it's delivered
/// (`delivered`). Its key, which `delivered` finds it by.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lead_band(st: &mut Store, from: &str, by: &str, sid: &str, to: &str, item: Option<&str>, words: &str, now: u64, fx: &mut Effects) -> String {
    st.desk.bands.retain(|b| b.kept(now));
    let mut at = now;
    while st.desk.bands.iter().any(|b| b.kind == "lead" && b.sid == sid && b.to == to && b.at == at) {
        at += 1;
    }
    let from_desk = if from.is_empty() { String::new() } else { st.desk.name_of(from).to_string() };
    let from_project = if from.is_empty() { String::new() } else { project_name(st, from) };
    let b = Band { from: from.into(), to: to.into(), item: item.map(str::to_string), text: words.trim().into(), by: by.into(), sid: sid.into(), at, kind: "lead".into(), from_desk, from_project, ..Band::default() };
    let key = b.key();
    st.desk.bands.push(b.clone());
    fx.bands.push(b);
    key
}

/// The TO LEAD band `key` (`lead_band`) reached Desk lead `lead_sid` (Ok), or didn't (Err: why): noted on it, with that
/// lead's name now, never an older lead's (#1172). The band as it is now, to save.
pub(crate) fn delivered(st: &mut Store, key: &str, to: Result<&str, &str>, now: u64) -> Option<Band> {
    let lead = match to {
        Ok(lsid) => st.desk.lead.values().find(|l| l.sid == lsid).map(|l| l.name.clone()).filter(|n| !n.is_empty()).or_else(|| st.sessions.get(lsid).map(crate::desk::hub::core::desk::shown_name)).unwrap_or_default(),
        Err(_) => String::new(),
    };
    let b = st.desk.bands.iter_mut().find(|b| b.key() == key)?;
    match to {
        Ok(lsid) => (b.lead, b.lead_sid, b.delivered, b.why) = (lead, lsid.to_string(), now, String::new()),
        Err(why) => b.why = why.to_string(),
    }
    Some(b.clone())
}

/// Desk `desk`'s lead answered item `id` with a NOTE, `words` (#1172): each TO LEAD its holder (or its crew's lead) sent that lead on
/// it, delivered and not answered yet, now is, with those words.
pub(crate) fn lead_answered(st: &mut Store, desk: &str, holder: &crate::desk::model::Holder, id: &str, words: &str, now: u64, fx: &mut Effects) {
    for b in st.desk.bands.iter_mut().filter(|b| b.kind == "lead" && b.to == desk && holder.is(&b.sid) && b.item.as_deref() == Some(id) && b.answered == 0 && b.delivered != 0) {
        (b.answered, b.answer) = (now, words.trim().to_string());
        fx.bands.push(b.clone());
    }
}

/// Who a band is from, as its Desk's Activity says it (#1123): "cue-12 (Loops Desk · cue)", "web-3 (no Desk · web)".
pub(crate) fn sender_words(b: &Band) -> String {
    let desk = if b.from_desk.is_empty() { "no Desk".to_string() } else { format!("{} Desk", b.from_desk) };
    let project = if b.from_project.is_empty() { String::new() } else { format!(" · {}", b.from_project) };
    format!("{} ({desk}{project})", if b.by.is_empty() { "a session" } else { &b.by })
}

/// The Desks session `sid` worked for, ever (#1123): led, joined, worked on, or held an item of, done or not.
fn desks_of(st: &Store, sid: &str) -> Vec<String> {
    let mut out: Vec<String> = st.desk.members.iter().filter(|(_, m)| m.iter().any(|s| s == sid)).map(|(d, _)| d.clone())
        .chain(st.desk.lead_of(sid))
        .chain(st.desk.worked.iter().filter(|(_, w)| w.contains(sid)).map(|(d, _)| d.clone()))
        .chain(st.desk.items.iter().filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.project.clone()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Notes on a Desk's items from other Desks' sessions that Cue handed its lead before #1123, as bands, for the items'
/// chats: each a session's TO LEAD words on an item, from a session that isn't of that Desk. (Another Desk's lead's
/// words are a band in the lead's chat already, from the message itself.) `relays`: (the Desk, when, what Cue sent its lead; db `desk_lead_relays`); `names`:
/// (name, session, project) of every session kept (db `session_names`); `all`: every band saved, dismissed or not.
/// None that's already a band, nor the same words to the same Desk twice: once. The new bands, kept in the store too.
pub(crate) fn backfill(st: &mut Store, relays: &[(String, u64, String)], names: &[(String, String, String)], all: &[Band]) -> Vec<Band> {
    let mut have: std::collections::HashSet<(String, String)> = all.iter().chain(st.desk.bands.iter()).map(|b| (b.to.clone(), b.text.trim().to_string())).collect();
    let mut out = Vec::new();
    for (to, at, text) in relays {
        let words = crate::desk::without_block(text);
        let mut found: Vec<Band> = Vec::new();
        // A session's words, as relay_words made them: "From <name> on #<id> (<title>):", the words, how to answer.
        for p in words.split("\n\n").map(str::trim).filter(|p| crate::desk::is_relay(p)) {
            let lines: Vec<&str> = p.lines().collect();
            let Some((name, id)) = lines[0].strip_prefix("From ").and_then(|h| h.split_once(" on #")).map(|(n, rest)| (n, rest.split([' ', ':']).next().unwrap_or(""))) else { continue };
            let Some((_, sid, project)) = names.iter().find(|(n, _, _)| n == name) else { continue };
            let theirs = desks_of(st, sid);
            let other = if theirs.is_empty() { st.desk.project_of(to) != project.as_str() } else { !theirs.contains(to) };
            if !other || id.is_empty() {
                continue;
            }
            let from = theirs.into_iter().find(|d| st.desk.lead.contains_key(d) || st.desk.spaces.contains_key(d)).unwrap_or_default();
            let said = lines[1..lines.len() - 1].join("\n");
            let from_desk = if from.is_empty() { String::new() } else { st.desk.name_of(&from).to_string() };
            let from_project = if from.is_empty() { project.clone() } else { project_name(st, &from) };
            found.push(Band { from, to: to.clone(), item: Some(st.desk.canon(id)), text: said.trim().into(), by: name.into(), sid: sid.clone(), at: *at, kind: "note".into(), from_desk, from_project, ..Band::default() });
        }
        for mut b in found {
            if b.text.is_empty() || !have.insert((b.to.clone(), b.text.clone())) {
                continue;
            }
            b.at = free_at(st, &b.from, &b.to, b.at);
            st.desk.bands.push(b.clone());
            out.push(b);
        }
    }
    out
}

impl crate::hub::Hub {
    /// You gave Desk `from`'s held finding (sent at `at`) to Desk `to` (#1129): its lead gets it now.
    pub(crate) fn desk_give_finding(&self, from: &str, at: u64, to: &str) -> Result<(), String> {
        let now = crate::clock::now_ms();
        let mut fx = Effects::default();
        self.write(|st| give_finding(st, from, at, to, now, &mut fx))?;
        self.desk_done(fx);
        self.changed();
        Ok(())
    }
}
