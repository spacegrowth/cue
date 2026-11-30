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
/// wants an answer (a HOLD's heads-up doesn't); `answered`: when `to`'s lead told `from` back (0: not yet).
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
    /// When the user dismissed it on `to`'s Desk (#1123; 0: it shows there, however old).
    #[serde(default)]
    pub seen: u64,
}

impl Band {
    /// Its key where it's saved: one band a sender, receiver and time.
    pub fn key(&self) -> String {
        format!("{}>{}@{}", self.from, self.to, self.at)
    }

    /// Still kept (#1123): from the last day, or not yet dismissed on its Desk.
    pub fn kept(&self, now: u64) -> bool {
        self.seen == 0 || now.saturating_sub(self.at) < BAND_KEEP_MS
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

/// A note on item `id` of Desk `to` from someone not of that Desk (#1123): `by` (session `sid`, of Desk `from`, or
/// of none: "" with its `project`) said `words`. Kept as a band, shown on `to`'s Desk till you dismiss it; the lead
/// still gets the note in its chat as before.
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

/// Who a band is from, as its Desk's Activity says it (#1123): "cue-12 (Loops Desk · cue)", "web-3 (no Desk · web)".
pub(crate) fn sender_words(b: &Band) -> String {
    let desk = if b.from_desk.is_empty() { "no Desk".to_string() } else { format!("{} Desk", b.from_desk) };
    let project = if b.from_project.is_empty() { String::new() } else { format!(" · {}", b.from_project) };
    format!("{} ({desk}{project})", if b.by.is_empty() { "a session" } else { &b.by })
}

/// You dismissed Desk `desk`'s bands from other Desks (#1123): the one keyed `key`, or every one ("" key). Those changed.
pub(crate) fn seen(st: &mut Store, desk: &str, key: &str, now: u64) -> Vec<Band> {
    let mut out = Vec::new();
    for b in st.desk.bands.iter_mut().filter(|b| b.to == desk && b.seen == 0 && (key.is_empty() || b.key() == key)) {
        b.seen = now;
        out.push(b.clone());
    }
    out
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

/// Messages from other Desks Cue handed a lead before #1123, as bands for that lead's Desk (shown there once, till you
/// dismiss them): each a session's TO LEAD words on an item, from a session that isn't of that Desk, and each band
/// from another Desk's lead. `relays`: (the Desk, when, what Cue sent its lead; db `desk_lead_relays`); `names`:
/// (name, session, project) of every session kept (db `session_names`); `all`: every band saved, dismissed or not.
/// None that's already a band, nor the same words to the same Desk twice. The new bands, kept in the store too.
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
        // Another Desk's lead's band, as band_text made it.
        let mut rest = words;
        while let Some(i) = rest.find("[From another Desk: ") {
            let b = &rest[i + "[From another Desk: ".len()..];
            let end = b.find("\n\n(To answer: TELL DESK:").unwrap_or(b.len());
            rest = &b[end..];
            let Some((head, said)) = b[..end].split_once("]\n") else { continue };
            let (desk, after) = head.split_once(" · lead ").unwrap_or((head, ""));
            let (by, item) = after.split_once(" · about #").map_or((after, None), |(l, i)| (l, Some(st.desk.canon(i))));
            let from = st.desk.lead.keys().chain(st.desk.spaces.keys()).find(|d| st.desk.name_of(d) == desk).cloned().unwrap_or_default();
            if from == *to {
                continue;
            }
            let from_project = if from.is_empty() { String::new() } else { project_name(st, &from) };
            found.push(Band { from, to: to.clone(), item, text: said.trim().into(), by: by.into(), at: *at, from_desk: desk.into(), from_project, ..Band::default() });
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
