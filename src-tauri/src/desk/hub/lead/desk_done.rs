//! "Tell me when these are done" (#2084): one Tell me for a set of items you name ("when these three are done, let me
//! know"), or for a whole Desk, which is the same with every item in it. notify.rs is one item's, ⌘D one turn's. Set by
//! your words to the lead (desk/notify_ask.rs, notify_desk.rs), or by the lead's `INBOX: when #12, #14 and #15 land`
//! (or `when the Desk is done`) in answer to them; said back in the lead's chat with Undo, and off again by Undo, your
//! words, or the lead's `INBOX: stop when …`. Several can be on at once. Kept in config.json (`desk.tell_done`), so
//! they hold across a restart.
//!
//! An item is finished once it's with you to check (landed, its install over) or closed; one parked, paused or dropped
//! leaves the set and is named. Read as things stand at the time, so one sent back, or unparked, counts as not finished
//! again. When the last is, it goes once, with the tada sound (Cue in front too), one notification and one Inbox line,
//! and it's off. A named set says "needs you" as soon as one of its items waits on you, once a question; a whole Desk
//! only once all that's left does, once each time it comes to a stop. Both stay set then.
//! Looked at on the Desk's tick (landing/finish.rs `desk_finish_tick`); each must hold for a moment first, so an item
//! on its way from one state to the next, or sessions coming back after a restart, never read as the end.

use crate::db::InboxMsg;
use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::lead::desk_stand::{on_a_card, pieces, question, stand, Stand};
use crate::desk::hub::lead::desk_when::refs;
use crate::desk::hub::lead::notify::{named, NOTIFY_ACT};
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::decide;
use crate::desk::notify_ask::off_ids;
use crate::desk::notify_desk::{asked, stop_when, when_desk, Ask};
use crate::desk::DeskItem;
use crate::hub::inbox::{when_items, Said};
use serde::{Deserialize, Serialize};

/// How long nothing may be left to run before it says they're done (ms).
const DONE_FOR: u64 = 15_000;
/// How long an item of a named set may wait on you before it says so: long enough to see it isn't answered at once.
const ASKS_FOR: u64 = 10_000;
/// How long everything left of a Desk may wait on you before it says so: you may be answering it.
const STOPPED_FOR: u64 = 60_000;
/// The same while an item only reads as needing a resume: its session may still be coming back.
const RESUME_FOR: u64 = 5 * 60_000;
/// What a whole Desk's stop is told as, beside its questions: your Pause of it has none.
const STOPPED: &str = "stopped";
/// The most questions a set remembers having told.
const TOLD_MAX: usize = 60;
/// Named in full up to so many items, by number alone past it, and only counted past the second.
const IN_FULL: usize = 4;
const BY_NUMBER: usize = 12;

/// One Tell me that's on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Watch {
    /// "whole:<when>" or "set:<when>": what the line that set it changes, and its Inbox message's own part.
    pub id: String,
    pub desk: String,
    /// The whole Desk's: its `items` are those it has waited on so far, more as they come. Else the ones you named.
    pub whole: bool,
    pub items: Vec<String>,
    /// When it was set (ms).
    pub at: u64,
    /// The questions told (desk_stand.rs `question`); a whole Desk's since it last ran.
    pub told: Vec<String>,
    /// Its message in the Inbox now says something waits on you.
    pub asking: bool,
}

/// How an item stands in a set.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum At {
    Runs,
    /// Waits on you; `from`: the item that asks, `key`: its question.
    You { resume: bool, from: String, key: String },
    Check,
    Done,
    /// Out of the set: "Parked", "Paused" or "Dropped".
    Out(&'static str),
}

/// One item of a set: its number, title and how it stands.
struct Member {
    id: String,
    title: String,
    at: At,
}

/// Every Tell me that's on.
fn saved() -> Vec<Watch> {
    crate::config::load().pointer("/desk/tell_done").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

/// The saved list changed by `f`, and what `f` returns.
pub(super) fn save<R>(f: impl FnOnce(&mut Vec<Watch>) -> R) -> Result<R, String> {
    crate::config::update_with("desk.tell_done", |c| {
        let was: Vec<Watch> = c.pointer("/desk/tell_done").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let mut now = was.clone();
        let r = f(&mut now);
        Ok(((now != was).then(|| json!(now)), r))
    })
}

pub(super) fn of(desk: &str) -> Vec<Watch> {
    saved().into_iter().filter(|w| w.desk == desk).collect()
}

/// `state.desk.projects[i].tell_done`: what's watched on Desk `desk`, each { id, whole, items, at }, and for the sign by
/// the Items header (#2089): `done` of `of` finished (one no longer in memory finished long ago; one out of the set isn't
/// counted), `asks` while one waits on you.
pub(crate) fn view(st: &Store, desk: &str) -> Value {
    of(desk).iter().map(|w| {
        let ats: Vec<At> = w.items.iter().map(|id| st.desk.item(id).map_or(At::Done, |it| at(st, it))).filter(|a| !matches!(a, At::Out(_))).collect();
        let done = ats.iter().filter(|a| matches!(a, At::Check | At::Done)).count();
        let asks = ats.iter().any(|a| matches!(a, At::You { .. }));
        json!({ "id": w.id, "whole": w.whole, "items": w.items, "at": w.at, "done": done, "of": ats.len(), "asks": asks })
    }).collect()
}

/// Whether item `id` is in a set you named on `desk`: its own news goes with the set's.
pub(crate) fn in_a_set(desk: &str, id: &str) -> bool {
    of(desk).iter().any(|w| !w.whole && w.items.iter().any(|i| i == id))
}

/// The items of each set named on `desk`.
pub(crate) fn sets(desk: &str) -> Vec<Vec<String>> {
    of(desk).into_iter().filter(|w| !w.whole).map(|w| w.items).collect()
}

/// Its lead's block says what's watched; "" for nothing.
pub(crate) fn block_line(desk: &str) -> String {
    let on: Vec<String> = of(desk).iter().map(|w| if w.whole { "the whole Desk is done".into() } else { format!("{} {} done", named(&w.items), if w.items.len() == 1 { "is" } else { "are" }) }).collect();
    if on.is_empty() {
        return String::new();
    }
    format!("Tell me, on: when {}. Cue plays the sound and tells the user itself; don't send them that news.", on.join("; when "))
}

/// How item `it` stands in a set. A feature that's only its pieces stands as they do.
pub(super) fn at(st: &Store, it: &DeskItem) -> At {
    match it.state.as_str() {
        "done" => return At::Done,
        "dropped" => return At::Out("Dropped"),
        "to_check" => return At::Check,
        // Paused before it started is held too, and shown paused.
        "held" => return At::Out(if it.held.is_none() && it.paused.is_some() { "Paused" } else { "Parked" }),
        _ => {}
    }
    let parts: Vec<At> = pieces(st, it).into_iter().map(|p| at(st, p)).collect();
    if !parts.is_empty() {
        let first = |f: fn(&At) -> bool| parts.iter().find(|a| f(a)).cloned();
        return first(|a| matches!(a, At::Runs)).or_else(|| first(|a| matches!(a, At::You { .. }))).or_else(|| first(|a| matches!(a, At::Check))).unwrap_or(At::Done);
    }
    match stand(st, it) {
        Stand::Runs => At::Runs,
        Stand::You { resume } => {
            let (from, key) = question(st, it);
            At::You { resume, from, key }
        }
        Stand::Over => At::Out("Paused"),
    }
}

/// "#12 Header jumps, #14 Footer", by number alone when there are many of them.
fn listed(ms: &[&Member], many: bool) -> String {
    if many {
        let ids: Vec<String> = ms.iter().take(BY_NUMBER).map(|m| m.id.clone()).collect();
        let more = ms.len().saturating_sub(BY_NUMBER);
        return if more == 0 { refs(&ids) } else { format!("{} and {more} more", refs(&ids)) };
    }
    ms.iter().map(|m| format!("#{} {}", m.id, crate::hub::inbox::cut(&m.title, 48).trim_end_matches('.')).trim_end().to_string()).collect::<Vec<_>>().join(", ")
}

/// "#12, #14 and #15", or "7 items" for more than fit a title.
fn short(ids: &[String]) -> String {
    if ids.len() > IN_FULL { format!("{} items", ids.len()) } else { named(ids) }
}

/// What a set says once nothing of it runs: its title and words. `whole`: the Desk's name when it's the whole Desk's.
fn done_words(whole: Option<&str>, ms: &[Member]) -> (String, String) {
    let is = |a: &At| ms.iter().filter(|m| m.at == *a).collect::<Vec<_>>();
    let (check, done) = (is(&At::Check), is(&At::Done));
    let over: Vec<String> = ms.iter().filter(|m| matches!(m.at, At::Check | At::Done)).map(|m| m.id.clone()).collect();
    let title = match whole {
        Some(name) => format!("{name}: the Desk is done"),
        None if over.is_empty() => format!("Nothing left to wait for: {}", short(&ms.iter().map(|m| m.id.clone()).collect::<Vec<_>>())),
        None => format!("{} {} done", short(&over), if over.len() == 1 { "is" } else { "are" }),
    };
    let many = ms.len() > IN_FULL;
    let mut parts = vec![];
    if !check.is_empty() {
        parts.push(format!("Ready for your check: {}.", listed(&check, many)));
    }
    if !done.is_empty() {
        parts.push(format!("Done: {}.{}", listed(&done, many), if check.is_empty() { " Nothing waits for your check." } else { "" }));
    }
    for out in ["Parked", "Paused", "Dropped"] {
        let those = is(&At::Out(out));
        if !those.is_empty() {
            parts.push(format!("{out}: {}.", listed(&those, many)));
        }
    }
    (title, parts.join(" "))
}

/// What a named set `w` says as `asks` of its members come to wait on you.
fn needs_words(w: &Watch, asks: &[&Member], ms: &[Member]) -> (String, String) {
    let mut from: Vec<String> = asks.iter().filter_map(|m| match &m.at { At::You { from, .. } => Some(from.clone()), _ => None }).collect();
    from.dedup();
    let title = format!("{} {} you", short(&from), if from.len() == 1 { "needs" } else { "need" });
    // One that only waits for another item, which asks.
    let held: Vec<&Member> = asks.iter().filter(|m| !from.contains(&m.id)).copied().collect();
    let what = if held.len() == asks.len() { format!("{} can't start before that.", listed(&held, false)) } else { format!("{}.", listed(asks, asks.len() > IN_FULL)) };
    let over = ms.iter().filter(|m| matches!(m.at, At::Check | At::Done)).count();
    (title, format!("{what} Still waiting for {}: {over} of {} done.", short(&w.items), w.items.len()))
}

/// What a whole Desk says once all that's left waits on you.
fn stopped_words(name: &str, ms: &[Member]) -> (String, String) {
    let yours: Vec<&Member> = ms.iter().filter(|m| matches!(m.at, At::You { .. })).collect();
    let over = ms.iter().filter(|m| matches!(m.at, At::Check | At::Done)).count();
    let wait = if yours.len() == 1 { "waits" } else { "wait" };
    (format!("{name} stopped: needs you"), format!("{} {wait} on you, and nothing else can run. {over} finished so far.", refs(&yours.iter().map(|m| m.id.clone()).collect::<Vec<_>>())))
}

/// What the line in the lead's chat says as `ms` come to be watched: which items, and how they stand.
fn set_words(whole: bool, ms: &[Member]) -> String {
    let n = |f: &dyn Fn(&At) -> bool| ms.iter().filter(|m| f(&m.at)).map(|m| m.id.clone()).collect::<Vec<_>>();
    let (runs, yours, over) = (n(&|a| *a == At::Runs), n(&|a| matches!(a, At::You { .. })), n(&|a| !matches!(a, At::Runs | At::You { .. })));
    if whole {
        let left = [(runs.len(), "still to finish"), (yours.len(), "waiting on you")].iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {w}")).collect::<Vec<_>>().join(", ");
        return format!("You'll hear a sound when the Desk is done: {left}");
    }
    let mut out = format!("You'll hear a sound when {} are done", named(&ms.iter().map(|m| m.id.clone()).collect::<Vec<_>>()));
    if !over.is_empty() {
        out.push_str(&format!("; {} already {}", named(&over), if over.len() == 1 { "is" } else { "are" }));
    }
    if !yours.is_empty() {
        out.push_str(&format!("; {} {} on you now", named(&yours), if yours.len() == 1 { "waits" } else { "wait" }));
    }
    out
}

impl Hub {
    /// Your words `text` to `desk`'s lead `lsid`, read for a Tell me on the whole Desk, or for one to be off. Whether
    /// they were one.
    pub(crate) fn desk_done_yours(&self, desk: &str, lsid: &str, text: &str) -> bool {
        let r = match (asked(text), off_ids(text)) {
            (Some(Ask::On), _) => self.desk_watch(desk, None, lsid, text.trim()),
            (Some(Ask::Off), _) => self.desk_unwatch(desk, None, text.trim()),
            (None, Some(ids)) => self.desk_unwatch(desk, Some(&ids), text.trim()),
            (None, None) => return false,
        };
        if let Err(e) = r {
            eprintln!("cue: desk: couldn't keep Tell me for {desk}: {e}");
        }
        true
    }

    /// Of a lead's `INBOX:` lines, `INBOX: stop when …` turns what it names off and goes no further; the rest.
    pub(crate) fn desk_done_stops(&self, desk: &str, lines: Vec<Said>) -> Vec<Said> {
        lines.into_iter().filter(|s| {
            let Some(ids) = stop_when(&s.title) else { return true };
            if let Err(e) = self.desk_unwatch(desk, ids.as_deref(), "") {
                eprintln!("cue: desk: couldn't keep Tell me for {desk}: {e}");
            }
            false
        }).collect()
    }

    /// Of a lead's `INBOX:` lines that passed the Inbox's rule, `INBOX: when #12, #14 and #15 land` and `INBOX: when the
    /// Desk is done` set a Tell me and go no further; the rest. It's told of one Cue couldn't set.
    pub(crate) fn desk_done_lines(&self, desk: &str, lsid: &str, lines: Vec<Said>) -> Vec<Said> {
        let mut rest = vec![];
        for s in lines {
            let ids = when_items(&s.title);
            if ids.len() < 2 && !when_desk(&s.title) {
                rest.push(s);
                continue;
            }
            // Your words it answers, when they named nothing Cue could tell (notify.rs `yours_said`).
            let said = self.write(|st| st.desk.run.notify_wait.remove(lsid)).map(|(_, t)| t).unwrap_or_default();
            if let Err(e) = self.desk_watch(desk, (ids.len() > 1).then_some(ids), lsid, &said) {
                let why = format!("Refused: INBOX: {}: {e}", s.title);
                self.write(|st| st.desk.run.inbox_refused.entry(lsid.to_string()).or_default().push((s.title, s.body, why)));
            }
        }
        rest
    }

    /// Tell me when items `ids` of `desk` are done, or the whole of it (None), on. One line in lead `lsid`'s chat says
    /// which items it took, with Undo, `said` your words for it; with nothing to wait for, it says that instead and
    /// nothing is set. Err: it names something that isn't on this Desk.
    pub(crate) fn desk_watch(&self, desk: &str, ids: Option<Vec<String>>, lsid: &str, said: &str) -> Result<(), String> {
        let now = now_ms();
        let whole = ids.is_none();
        let ids: Vec<String> = match ids {
            None => vec![],
            Some(ids) => self.read(|st| {
                let mut out: Vec<String> = vec![];
                for id in ids.iter().map(|i| st.desk.canon(i)) {
                    st.desk.item(&id).filter(|it| it.project == desk).ok_or(format!("there's no #{id} on this Desk"))?;
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
                Ok::<_, String>(out)
            })?,
        };
        let same = |w: &Watch| w.whole == whole && (whole || (w.items.len() == ids.len() && w.items.iter().all(|i| ids.contains(i))));
        if of(desk).iter().any(same) {
            return Ok(());
        }
        let ms = self.desk_members(desk, whole, &ids, now);
        let open: Vec<&Member> = ms.iter().filter(|m| matches!(m.at, At::Runs | At::You { .. })).collect();
        if open.is_empty() {
            let none = if whole { "Nothing is left to run on this Desk now, so there's nothing to wait for".to_string() } else { format!("{} have nothing left to run already, so there's nothing to wait for", named(&ids)) };
            self.desk_done_say(desk, lsid, &none, said, "", ids.first().cloned(), now);
            return Ok(());
        }
        // What waits on you already, you know: its line says so, and only what comes after is told.
        let told: Vec<String> = match (whole, open.iter().any(|m| m.at == At::Runs)) {
            (true, true) => vec![],
            (_, _) => asking(&ms).into_iter().map(|(_, k, _)| k).chain(whole.then(|| STOPPED.to_string())).collect(),
        };
        let id = save(|ws| {
            let mut w = Watch { desk: desk.into(), whole, items: ms.iter().filter(|m| !whole || open.iter().any(|o| o.id == m.id)).map(|m| m.id.clone()).collect(), at: now, told, ..Default::default() };
            let kind = if whole { "whole" } else { "set" };
            while ws.iter().any(|o| o.at == w.at) {
                w.at += 1;
            }
            w.id = format!("{kind}:{}", w.at);
            ws.push(w.clone());
            w.id
        })?;
        self.desk_done_say(desk, lsid, &set_words(whole, &ms), said, &id, ids.first().cloned(), now);
        Ok(())
    }

    /// Sets a change left to put on (`Effects::watches`).
    pub(crate) fn desk_watches(&self, sets: Vec<(String, String, Vec<String>, String)>) {
        for (desk, lead, ids, said) in sets {
            if let Err(e) = self.desk_watch(&desk, Some(ids), &lead, &said) {
                eprintln!("cue: desk: couldn't keep Tell me for {desk}: {e}");
            }
        }
    }

    /// Items `ids` taken out of the sets named on `desk` (a set with none left goes), or its whole-Desk Tell me off (None). From words of yours (`said`), one line in the lead's chat says so.
    pub(crate) fn desk_unwatch(&self, desk: &str, ids: Option<&[String]>, said: &str) -> Result<(), String> {
        let ids: Option<Vec<String>> = ids.map(|ids| self.read(|st| ids.iter().map(|i| st.desk.canon(i)).collect()));
        let (gone, any) = save(|ws| {
            let (mut gone, mut any) = (vec![], false);
            ws.retain_mut(|w| {
                if w.desk != desk || w.whole != ids.is_none() {
                    return true;
                }
                if let Some(ids) = &ids {
                    let had = w.items.len();
                    w.items.retain(|i| !ids.contains(i));
                    any |= w.items.len() < had;
                    if w.items.len() == had || !w.items.is_empty() {
                        return true;
                    }
                }
                any = true;
                gone.push(w.id.clone());
                false
            });
            (gone, any)
        })?;
        for id in &gone {
            self.desk_done_unline(id, "none");
        }
        if !said.is_empty() && any {
            let text = match &ids {
                Some(ids) => format!("You won't hear a sound for {}", named(ids)),
                None => "You won't hear a sound when the Desk is done".into(),
            };
            self.desk_done_say(desk, "", &text, said, "", None, now_ms());
        }
        self.changed();
        Ok(())
    }

    /// One line in `desk`'s lead's chat (a decision, act "notify"), with Undo when it set watch `watch` ("": none). Only
    /// in answer to someone there: `lsid` the lead, or your words `said`.
    #[allow(clippy::too_many_arguments)]
    fn desk_done_say(&self, desk: &str, lsid: &str, text: &str, said: &str, watch: &str, item: Option<String>, now: u64) {
        if lsid.is_empty() && said.is_empty() {
            return self.changed();
        }
        let why = if said.is_empty() { String::new() } else { format!("you asked: \"{said}\"") };
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            decide(st, desk, item, "Cue", "", text, &why, now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                (d.act, d.change) = (NOTIFY_ACT.into(), watch.into());
                if watch.is_empty() {
                    d.undo = "none".into();
                }
            }
            fx
        });
        self.desk_done(fx);
    }

    /// The line that set watch `watch` can't be undone any more: `undo` is what it says now.
    pub(super) fn desk_done_unline(&self, watch: &str, undo: &str) {
        let decisions = self.write(|st| {
            let open = st.desk.decisions.iter_mut().filter(|d| d.act == NOTIFY_ACT && d.change == watch && d.undo == "can");
            open.map(|d| { d.undo = undo.into(); d.id.clone() }).collect::<Vec<_>>()
        });
        self.desk_done(Effects { decisions, ..Default::default() });
    }

    /// Undo on decision `id` when it's the line that set a Tell me here: off. None for any other.
    pub(crate) fn desk_undo_done(&self, id: &str) -> Option<Result<String, String>> {
        let is_one = |c: &str| c.starts_with("whole:") || c.starts_with("set:");
        let (watch, can) = self.read(|st| st.desk.decisions.iter().find(|d| d.id == id && d.act == NOTIFY_ACT && is_one(&d.change)).map(|d| (d.change.clone(), d.undo == "can")))?;
        if !can {
            return Some(Err("already undone or sent".into()));
        }
        let off = save(|ws| ws.retain(|w| w.id != watch));
        self.desk_done_unline(&watch, "undone");
        Some(off.map(|_| "You won't hear when that's done".to_string()))
    }

    /// The items of a set as they stand: `ids`; for a whole Desk, `ids` (those it has waited on), every item open now,
    /// and any added since `at` that came and went between two looks.
    fn desk_members(&self, desk: &str, whole: bool, ids: &[String], at_ms: u64) -> Vec<Member> {
        let member = |st: &Store, it: &DeskItem| Member { id: it.id.clone(), title: it.title.clone(), at: at(st, it) };
        let (mut ms, missing) = self.read(|st| {
            let mut ms: Vec<Member> = ids.iter().filter_map(|id| st.desk.item(id)).map(|it| member(st, it)).collect();
            if whole {
                for it in st.desk.items.iter().filter(|i| i.project == desk && !ids.contains(&i.id)) {
                    let m = member(st, it);
                    if matches!(m.at, At::Runs | At::You { .. }) || it.created * 1000 >= at_ms {
                        ms.push(m);
                    }
                }
            }
            let missing: Vec<String> = ids.iter().filter(|id| st.desk.item(id).is_none()).cloned().collect();
            (ms, missing)
        });
        // Done a while ago and no longer in memory; one that isn't kept at all was dropped.
        ms.extend(missing.into_iter().map(|id| match crate::db::desk_get_item(&id).filter(|i| i.project == desk && i.state != "dropped") {
            Some(i) => Member { id, title: i.title, at: if i.state == "to_check" { At::Check } else { At::Done } },
            None => Member { id, title: String::new(), at: At::Out("Dropped") },
        }));
        ms
    }

    /// Cue's tick: each Tell me that's on, told what it has to say.
    pub(crate) fn desk_done_tick(&self) {
        let now = now_ms();
        for w in saved() {
            // A Desk gone or closed has nobody to wait for.
            let gone = crate::desk::hub::core::close::is_closed(&w.desk) || !self.read(|st| st.desk.lead.contains_key(&w.desk) || st.desk.items.iter().any(|i| i.project == w.desk));
            let r = if gone { save(|ws| ws.retain(|o| o.id != w.id)) } else { self.desk_done_look(w, now) };
            if let Err(e) = r {
                eprintln!("cue: desk: couldn't save a Tell me: {e}");
            }
        }
    }

    /// Tell me `w` at `now`: the items a whole Desk waits on kept as they come, and what it has to say said.
    fn desk_done_look(&self, mut w: Watch, now: u64) -> Result<(), String> {
        let was = w.clone();
        let ms = self.desk_members(&w.desk, w.whole, &w.items, w.at);
        let runs = ms.iter().any(|m| m.at == At::Runs);
        let asks = asking(&ms);
        let left = runs || ms.iter().any(|m| matches!(m.at, At::You { .. }));
        if w.whole {
            w.items = ms.iter().map(|m| m.id.clone()).collect();
            if runs {
                // At it again: a later stop is said too.
                w.told.clear();
            }
        }
        // Its last message said something waits on you, and nothing does now.
        if w.asking && left && (asks.is_empty() || (w.whole && runs)) {
            w.asking = false;
            self.inbox_mark(&msg_id(&w), true, true);
            self.ports.notes.take_back(vec![msg_id(&w)]);
        }
        // Its lead is at a turn: it may be filing what you just asked for.
        let filing = w.whole && self.read(|st| st.desk.lead_sid(&w.desk).and_then(|l| st.sessions.get(l)).is_some_and(|s| s.state == "working"));
        let fresh: Vec<(String, String, u64)> = asks.iter().filter(|(_, k, _)| !w.told.contains(k)).map(|(id, k, resume)| (id.clone(), k.clone(), if *resume { RESUME_FOR } else { ASKS_FOR })).collect();
        let mut waits: Vec<(String, u64)> = vec![];
        if !left && !filing {
            waits.push(("done".into(), DONE_FOR));
        } else if !w.whole {
            waits.extend(fresh.iter().map(|(_, k, hold)| (k.clone(), *hold)));
        } else if !runs && !filing && w.told.is_empty() {
            waits.push((STOPPED.into(), if asks.iter().all(|a| a.2) && !asks.is_empty() { RESUME_FOR } else { STOPPED_FOR }));
        }
        let due = self.desk_done_held(&w.id, &waits, now);
        if due.iter().any(|d| d == "done") {
            // Saved first: a restart right after never says it twice.
            save(|ws| ws.retain(|o| o.id != w.id))?;
            self.desk_done_unline(&w.id, "none");
            let name = w.whole.then(|| self.desk_name(&w.desk));
            self.desk_done_tell(&w, done_words(name.as_deref(), &ms), None, now);
            return Ok(());
        }
        if due.is_empty() {
            return if w == was { Ok(()) } else { keep(w) };
        }
        self.desk_done_asks(w, &ms, due, now)
    }

    /// Tell me `w` said to need you at `now`: a whole Desk come to a stop, or the questions `due` of a named set. Each is
    /// kept as told, so it's said once.
    fn desk_done_asks(&self, mut w: Watch, ms: &[Member], due: Vec<String>, now: u64) -> Result<(), String> {
        let asks = asking(ms);
        let (words, keys) = if w.whole {
            (stopped_words(&self.desk_name(&w.desk), ms), asks.iter().map(|a| a.1.clone()).chain([STOPPED.to_string()]).collect::<Vec<_>>())
        } else {
            // With those it said before that still wait: this message takes that one's place.
            let those: Vec<&Member> = ms.iter().filter(|m| asks.iter().any(|(id, k, _)| *id == m.id && (due.contains(k) || w.told.contains(k)))).collect();
            (needs_words(&w, &those, ms), due)
        };
        // Told by another set of yours already, or its card has a sound of its own: never a second one for it.
        let own_sound = cards_sound();
        let others: Vec<String> = of(&w.desk).into_iter().filter(|o| o.id != w.id).flat_map(|o| o.told).collect();
        let heard = |k: &String| others.contains(k) || (own_sound && on_a_card(k));
        let quiet = !asks.is_empty() && keys.iter().filter(|k| *k != STOPPED).all(heard);
        let again = !w.whole && keys.iter().all(|k| others.contains(k));
        w.told.extend(keys);
        let over = w.told.len().saturating_sub(TOLD_MAX);
        w.told.drain(..over);
        w.asking = !again;
        keep(w.clone())?;
        if !again {
            self.desk_done_tell(&w, words, Some(if quiet { "none".into() } else { crate::notify::sounds::choice() }), now);
        }
        Ok(())
    }

    /// Of what watch `id` has to say (`waits`: what, and how long it must hold), what has held that long by `now`. What it
    /// no longer has to say is forgotten.
    fn desk_done_held(&self, id: &str, waits: &[(String, u64)], now: u64) -> Vec<String> {
        if waits.is_empty() && self.read(|st| !st.desk.run.done_since.contains_key(id)) {
            return vec![];
        }
        self.write(|st| {
            if waits.is_empty() {
                st.desk.run.done_since.remove(id);
                return vec![];
            }
            let since = st.desk.run.done_since.entry(id.to_string()).or_default();
            since.retain(|k, _| waits.iter().any(|(w, _)| w == k));
            waits.iter().filter(|(w, hold)| now.saturating_sub(*since.entry(w.clone()).or_insert(now)) >= *hold).map(|(w, _)| w.clone()).collect()
        })
    }

    /// Say it: one notification (shown with Cue in front too) with `sound` (None: a Tell me's tada), and its one Inbox
    /// line, which takes the place of the one it said before.
    fn desk_done_tell(&self, w: &Watch, (title, body): (String, String), sound: Option<String>, now: u64) {
        let lead = self.read(|st| st.desk.lead_sid(&w.desk).map(str::to_string)).unwrap_or_default();
        let id = msg_id(w);
        self.inbox_add(InboxMsg { id: id.clone(), kind: "msg".into(), session_id: lead.clone(), title: title.clone(), body: body.clone(), at_ms: now, told: true, ..Default::default() });
        // Posted as about no session, so the lead's chat open in front of you doesn't keep it back; a click opens that chat.
        self.ports.notes.show(crate::notify::Note { id: id.clone(), session_id: String::new(), title, body, category: String::new(), watched: true, sound });
        crate::notify::note_about(&id, &lead);
        self.changed();
    }
}

/// Watch `w`'s one Inbox message and notification. Its "when" part keeps it apart from what the lead says of an item
/// (db/inbox_fold.rs), and there when one of its items is closed (lead/inbox.rs `desk_inbox_closed`).
fn msg_id(w: &Watch) -> String {
    format!("desk:{}:when:{}", w.desk, w.id.replace(':', "-"))
}

/// Watch `w` kept as it is now, unless it was turned off meanwhile.
fn keep(w: Watch) -> Result<(), String> {
    save(|ws| {
        if let Some(o) = ws.iter_mut().find(|o| o.id == w.id) {
            *o = w;
        }
    })
}

/// Whether a card that waits on you makes a sound by itself: the one for a session that needs you (off till you turn it
/// on, so `config::flag` can't read it), or its notification's.
fn cards_sound() -> bool {
    use crate::config::flag;
    crate::config::load().pointer("/notify/needs_sound") == Some(&json!(true)) || (flag("/notify/decisions") && flag("/notify/finished"))
}

/// The questions `ms` wait on you with: (the item, its question's key, only a resume), without your own Pause.
fn asking(ms: &[Member]) -> Vec<(String, String, bool)> {
    ms.iter().filter_map(|m| match &m.at { At::You { resume, key, .. } if !key.is_empty() => Some((m.id.clone(), key.clone(), *resume)), _ => None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, title: &str, at: At) -> Member {
        Member { id: id.into(), title: title.into(), at }
    }
    fn you(from: &str) -> At {
        At::You { resume: false, from: from.into(), key: format!("{from}:ask:1") }
    }

    #[test]
    fn it_names_what_finished_what_waits_for_your_check_and_what_left_the_set() {
        let ms = [m("12", "Header jumps.", At::Check), m("14", "Footer", At::Done), m("15", "Sidebar", At::Out("Parked"))];
        assert_eq!(done_words(None, &ms), ("#12 and #14 are done".into(), "Ready for your check: #12 Header jumps. Done: #14 Footer. Parked: #15 Sidebar.".into()));
        assert_eq!(done_words(Some("cue"), &ms[1..2]), ("cue: the Desk is done".into(), "Done: #14 Footer. Nothing waits for your check.".into()));
        assert_eq!(done_words(None, &ms[2..]).0, "Nothing left to wait for: #15");
        let many: Vec<Member> = (1..16).map(|i| m(&i.to_string(), "Long title", At::Check)).collect();
        assert_eq!(done_words(None, &many), ("15 items are done".into(), "Ready for your check: #1, #2, #3, #4, #5, #6, #7, #8, #9, #10, #11, #12 and 3 more.".into()));
    }

    #[test]
    fn it_says_which_item_needs_you_and_what_it_still_waits_for() {
        let w = Watch { items: vec!["12".into(), "14".into(), "15".into()], ..Default::default() };
        let ms = [m("12", "Header jumps", At::Check), m("14", "Footer", you("14")), m("15", "Sidebar", you("9"))];
        assert_eq!(needs_words(&w, &[&ms[1]], &ms), ("#14 needs you".into(), "#14 Footer. Still waiting for #12, #14 and #15: 1 of 3 done.".into()));
        assert_eq!(needs_words(&w, &[&ms[2]], &ms), ("#9 needs you".into(), "#15 Sidebar can't start before that. Still waiting for #12, #14 and #15: 1 of 3 done.".into()));
    }

    #[test]
    fn the_line_in_the_leads_chat_says_which_items_it_took() {
        let ms = [m("12", "", At::Check), m("14", "", At::Runs), m("15", "", you("15"))];
        assert_eq!(set_words(false, &ms), "You'll hear a sound when #12, #14 and #15 are done; #12 already is; #15 waits on you now");
        assert_eq!(set_words(true, &ms[1..]), "You'll hear a sound when the Desk is done: 1 still to finish, 1 waiting on you");
    }
}
