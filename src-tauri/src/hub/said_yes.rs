//! Your yes on an Ask me before card (guard.rs) answers the agent's own ask about that same call (#1219).
//!
//! A push to main on a project whose Desk asks first goes by Cue's card. Claude Code then asks again when the
//! project's own settings say to ask before a push (an `ask` rule wins over the hook's yes), so every push came with
//! a second card. Your yes now answers that second ask too: from the same session, about the same command, asked
//! within two minutes of your yes, and once. It goes to History as allowed, without a card. A session with no Desk
//! never had Cue's card, so its project's own rule still asks as before.

use super::*;

/// How long your yes stands for the agent's own ask: it comes right after the call is let through.
const STANDS_MS: u64 = 120_000;

/// What History says the agent's own ask was answered with.
pub(crate) const SAID: &str = "allowed (you said yes on Cue's card)";

/// A yes you gave on Ask me before's card: whose call, which.
pub(crate) struct SaidYes {
    sid: String,
    tool: String,
    command: String,
    at: u64,
}

/// What names a call: its shell command, else its whole input.
fn command_of(input: &Value) -> String {
    input.get("command").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| input.to_string())
}

/// Ask me before's card `id` answered with `d`: a yes is kept for the agent's own ask about the call, and a yes to a
/// release's step stands for the rest of that release (#1296).
pub(super) fn answered(st: &mut Store, id: &str, d: &Decision) {
    if !st.guard_cards.remove(id) || !matches!(d.behavior.as_str(), "allow" | "allow_always") {
        return;
    }
    let Some(it) = st.items.iter().find(|i| i.id == id) else { return };
    let (sid, tool, input) = (it.origin.session_id.clone(), it.tool_name.clone(), it.tool_input.clone());
    note(st, &sid, &tool, &input);
    let kinds = crate::desk::one_way::call_hits(&input, &|_| None);
    if releasing(st, &sid, &kinds) {
        stand(st, &sid);
    }
}

/// How long your yes to a release stands for its steps: the build and notarizing take a while, and a step that
/// failed is run again.
const RELEASE_STANDS_MS: u64 = 60 * 60_000;

/// And while the session still holds its release item (#1297): a release whose tests fail is fixed and run again,
/// and its fixes pushed, over hours (0.1.91 took three, and asked seven times). Never longer than this.
const RELEASE_ITEM_STANDS_MS: u64 = 12 * 60 * 60_000;

/// The steps one release takes: pushing what it ships (to main) and publishing it.
pub(crate) const RELEASE_STEPS: &[&str] = &["main", "push", "release"];

/// Whether a yes to session `sid`'s step of `kinds` is a yes to a release: the step is the publish itself, or a push
/// by a session whose Desk item is a release (its title says release or publish).
pub(crate) fn releasing<S: AsRef<str>>(st: &Store, sid: &str, kinds: &[S]) -> bool {
    let has = |k: &str| kinds.iter().any(|x| x.as_ref() == k);
    if has("release") {
        return true;
    }
    (has("push") || has("main")) && holds_release(st, sid)
}

/// Whether session `sid` holds a Desk item that is a release, not done yet.
fn holds_release(st: &Store, sid: &str) -> bool {
    st.desk.items.iter().any(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid)) && names_release(&i.title))
}

/// Whether `text` speaks of a release: the word release or publish.
pub(crate) fn names_release(text: &str) -> bool {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "release" | "releases" | "releasing" | "publish" | "publishes" | "publishing"))
}

/// Your yes to session `sid`'s release: its release steps go ahead from now, for an hour, or for as long as it holds
/// its release item. Kept with the session (#1297), so restarting or updating Cue mid-release doesn't ask again.
pub(crate) fn stand(st: &mut Store, sid: &str) {
    st.sessions.set_release_yes(sid, now_ms());
}

/// Whether your yes to session `sid`'s release covers its step of `kinds`: each is a release step (a delete never is).
pub(crate) fn stands(st: &mut Store, sid: &str, kinds: &[String]) -> bool {
    if kinds.is_empty() || !kinds.iter().all(|k| RELEASE_STEPS.contains(&k.as_str())) {
        return false;
    }
    let at = st.sessions.release_yes(sid);
    if at != 0 {
        let lasts = if holds_release(st, sid) { RELEASE_ITEM_STANDS_MS } else { RELEASE_STANDS_MS };
        if now_ms().saturating_sub(at) <= lasts {
            return true;
        }
        st.sessions.set_release_yes(sid, 0);
    }
    holds_release_you_said_yes_to(st, sid)
}

/// Whether session `sid` holds a release item you said yes to in the lead's chat (#1305), within the hours a release
/// may take: a yes given as the lead filed the release, before any session held it.
fn holds_release_you_said_yes_to(st: &Store, sid: &str) -> bool {
    let now = now_ms();
    st.desk.items.iter().any(|i| {
        i.state != "done" && i.release_yes_ms > 0 && now.saturating_sub(i.release_yes_ms) <= RELEASE_ITEM_STANDS_MS && i.holder.as_ref().is_some_and(|h| h.is(sid)) && names_release(&i.title)
    })
}

/// The Ask me before cards open now for sessions `sids`: (card, its call's input), for your yes said to the Desk's
/// lead (desk/hub/away/yes_by_lead.rs, #1293).
pub(crate) fn open_cards_of(st: &Store, sids: &[&str]) -> Vec<(String, Value)> {
    st.items.iter().filter(|i| st.guard_cards.contains(&i.id) && sids.contains(&i.origin.session_id.as_str())).map(|i| (i.id.clone(), i.tool_input.clone())).collect()
}

/// The plain permission prompts open now for sessions `sids`, not Ask me before's (`open_cards_of`): for your yes the
/// lead quotes in an ANSWER (desk/hub/away/yes_by_lead.rs, #1582).
pub(crate) fn permission_cards_of(st: &Store, sids: &[&str]) -> Vec<String> {
    let open = |i: &&Item| i.status == "pending" && i.kind == "permission" && !i.desk && !st.guard_cards.contains(&i.id);
    st.items.iter().filter(open).filter(|i| sids.contains(&i.origin.session_id.as_str())).map(|i| i.id.clone()).collect()
}

/// Your yes to session `sid`'s call (`tool`, `input`), kept a little while.
pub(crate) fn note(st: &mut Store, sid: &str, tool: &str, input: &Value) {
    let at = now_ms();
    st.said_yes.retain(|y| at.saturating_sub(y.at) <= STANDS_MS);
    st.said_yes.push(SaidYes { sid: sid.to_string(), tool: tool.to_string(), command: command_of(input), at });
}

/// Whether `ask` from session `sid` is the agent's own ask about a call you just said yes to; that yes is used up.
fn take(st: &mut Store, sid: &str, ask: &NewAsk) -> bool {
    let now = now_ms();
    st.said_yes.retain(|y| now.saturating_sub(y.at) <= STANDS_MS);
    if ask.kind != "permission" {
        return false;
    }
    let command = command_of(&ask.tool_input);
    let Some(pos) = st.said_yes.iter().position(|y| y.sid == sid && y.tool == ask.tool_name && y.command == command) else { return false };
    st.said_yes.remove(pos);
    true
}

impl Hub {
    /// The agent's own ask about a call you said yes to on Cue's card moments ago: answered with that yes and filed
    /// in History, no card. Else the ask back, to be asked as usual.
    pub(super) fn yes_already_said(&self, origin: Origin, ask: NewAsk) -> Result<(String, oneshot::Receiver<Reply>), (Origin, NewAsk)> {
        if !self.write(|st| take(st, &origin.session_id, &ask)) {
            return Err((origin, ask));
        }
        let (id, answered) = self.write(|st| {
            let mut it = Self::new_item(st, &ask.kind, origin);
            asks::fill_ask(&mut it, ask);
            let id = it.id.clone();
            (id, asks::filed(st, it, "answered", SAID))
        });
        self.save_answered_with_draw(answered);
        self.changed();
        Ok((id, crate::desk::hub::away::away_holds::given("allow", None)))
    }
}
