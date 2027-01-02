//! A waiting item you started yourself stays started (#2197). Its lead, its memory shortened or gone on in a fresh
//! session, may say again the route it gave the item before (`-> new | after: #9`), which would stop the session you
//! started and queue the item again. Each item keeps the routes its lead gave it, and that you started it; a route
//! given before your start, said again after it, changes nothing, and the lead is told once who started it. A route
//! with another reason (or place, or session) is given on purpose: it's made, and your start no longer stands.

use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::By;
use crate::desk::parse::Line;

/// How many of an item's routes are kept, newest last.
const ROUTES_KEPT: usize = 8;

/// What an item keeps of its lead's routes and your start, flat with its other fields (`DeskItem::your_start`).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct YourStart {
    /// The routes its lead gave it, as `words` has them.
    #[serde(default, rename = "lead_routes", skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<String>,
    /// You started it yourself (Start now, or Give), and no route was made since.
    #[serde(default, rename = "you_started", skip_serializing_if = "std::ops::Not::not")]
    pub started: bool,
    /// Its lead was told so, as it said an older route again.
    #[serde(default, rename = "you_started_told", skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
}

/// You started item `id` yourself.
pub(crate) fn started(st: &mut Store, id: &str) {
    if let Some(it) = st.desk.item_mut(id) {
        (it.your_start.started, it.your_start.told) = (true, false);
    }
}

/// Whether item `id` waits to be started: not begun, nobody at work on it.
pub(crate) fn waiting(st: &Store, id: &str) -> bool {
    st.desk.item(id).is_some_and(|i| matches!(i.state.as_str(), "new" | "queued"))
}

/// A ROUTE line of item `id`'s as it's kept: all it says but the item and its kind.
fn words(st: &Store, line: &Line) -> String {
    let Line::Route { to, after, why, crew, on, in_dir, model, repo, agent, .. } = line else { return String::new() };
    let after = after.as_deref().map(|a| st.desk.canon(a));
    let said = [&Some(to.clone()), &after, crew, on, in_dir, model, repo, agent, &Some(why.clone())];
    said.map(|w| w.as_deref().unwrap_or("").trim().to_lowercase()).join("|")
}

/// Whether the lead's `line` for item `id` says again what it said before you started the item: the same route, or a
/// route of the item its reply files again as new (`as_new`: it wrote `#new`), in a turn that answers no later message of yours.
fn before_your_start(st: &Store, by: &By, id: &str, line: &Line, as_new: bool, said: &str) -> bool {
    // One that couldn't start is its lead's to route again, as it's told.
    let Some(it) = st.desk.item(id).filter(|i| i.your_start.started && i.start_failed.is_empty() && matches!(i.state.as_str(), "new" | "queued" | "working")) else { return false };
    let Line::Route { to, after, .. } = line else { return false };
    // To the session that has it, waiting for nothing: what routing does with that stands (one cut off is sent it again).
    if after.is_none() && it.holder.as_ref().is_some_and(|h| crate::desk::hub::core::desk::resolve(st, &it.project, to).is_some_and(|t| t.to() == h.to())) {
        return false;
    }
    let filed_again = || as_new && crate::desk::hub::turn::same_message::answered(st, by.sid).is_none_or(|(w, at)| crate::desk::hub::turn::same_message::filed_from(it, &w, at));
    it.your_start.routes.iter().any(|r| r == said) || filed_again()
}

/// The lead's ROUTE `line` for item `id`, which you started yourself, when it only says again what it said before: what
/// the lead is told of it, once (then nothing), and the route isn't to be made. None: it's made as any other.
pub(crate) fn said_again(st: &mut Store, by: &By, id: &str, line: &Line, as_new: bool, fx: &mut crate::desk::hub::core::desk::Effects) -> Option<Option<String>> {
    let said = words(st, line);
    if !before_your_start(st, by, id, line, as_new, &said) {
        return None;
    }
    let it = st.desk.item_mut(id)?;
    if std::mem::replace(&mut it.your_start.told, true) {
        return Some(None);
    }
    fx.items.push(id.to_string());
    let stands = if it.state == "working" && it.holder.is_some() { "at work" } else { "started" };
    Some(Some(format!("Refused: #{id} is {stands} already: the owner started it themselves, so it carries on and that route wasn't made. Nothing to do. To move it all the same, route it by its number with a new why (ROUTE: #{id} -> … | why: …).")))
}

/// The lead's ROUTE `line` for item `id` was read (`made`, or refused): kept; one made ends your start's say, unless
/// it was said before your start too (to the session at work on it). One refused since your start isn't kept: said
/// again, it's still on purpose.
pub(crate) fn routed(st: &mut Store, id: &str, line: &Line, made: bool) {
    let said = words(st, line);
    let Some(it) = st.desk.item_mut(id) else { return };
    let y = &mut it.your_start;
    if y.started && (!made || y.routes.contains(&said)) {
        return;
    }
    (y.started, y.told) = (false, false);
    y.routes.retain(|r| *r != said);
    y.routes.push(said);
    let over = y.routes.len().saturating_sub(ROUTES_KEPT);
    y.routes.drain(..over);
}
