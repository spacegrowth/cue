//! Cards that wait on you: permission asks, prompts open in a terminal, finished turns; answering,
//! dismissing and reordering them, and what their notifications say.

use super::*;
use super::history::{first_line, push_history};

/// No "asking in its terminal" card for a session answered in Cue this recently: Claude Code's
/// permission notice (about six seconds after the prompt appears) plus the hook's way here.
const ANSWERED_HERE_MS: u64 = 10_000;

/// What an agent asks you: a card's kind ("permission", "question", "input"), the tool call it's about, Claude's
/// own "always allow" choices, what was said before it, and the agent inside the session asking ("" for itself).
pub struct NewAsk {
    pub kind: String,
    pub tool_name: String,
    pub tool_input: Value,
    pub suggestions: Value,
    pub context: Vec<Ctx>,
    pub agent_id: String,
}

impl Hub {
    /// A blocking request arrived. Returns its id and the receiver the connection waits on.
    pub fn add_ask(&self, origin: Origin, ask: NewAsk) -> (String, oneshot::Receiver<Reply>) {
        self.open_ask(origin, ask, None, false).expect("an ask with no request id always opens a card")
    }

    /// The same, for an ask the agent names with its own `request_id` (a hosted session's): none when a card for
    /// that request is already open (the same lines read again), so it's never asked twice.
    pub(super) fn add_keyed_ask(&self, origin: Origin, request_id: &str, ask: NewAsk) -> Option<(String, oneshot::Receiver<Reply>)> {
        self.open_ask(origin, ask, Some(request_id), false)
    }

    /// A tool call Ask me before stopped (guard.rs): one-way, so answered only with a click.
    pub(super) fn add_guard_ask(&self, origin: Origin, request_id: Option<&str>, ask: NewAsk) -> Option<(String, oneshot::Receiver<Reply>)> {
        let card = self.open_ask(origin, ask, request_id, true)?;
        // Your yes on it answers the agent's own ask about the same call (said_yes.rs, #1219).
        self.write(|st| st.guard_cards.insert(card.0.clone()));
        Some(card)
    }

    fn open_ask(&self, origin: Origin, ask: NewAsk, request_id: Option<&str>, stopped: bool) -> Option<(String, oneshot::Receiver<Reply>)> {
        // The agent's own ask about a call you just said yes to on Ask me before's card: that yes answers it.
        let (origin, mut ask) = match stopped {
            true => (origin, ask),
            false => match self.yes_already_said(origin, ask) {
                Ok(answered) => return Some(answered),
                Err(back) => back,
            },
        };
        let first = read_before_lock(&origin, &mut ask, stopped);
        let sid = origin.session_id.clone();
        let (tx, rx) = oneshot::channel();
        let (id, title, to_lead) = self.write(|st| Self::post_ask(st, origin, ask, first, request_id, tx))?;
        self.changed();
        match to_lead {
            Some((lead, words)) => self.cleanup_to_lead(&id, lead, words),
            None if crate::config::flag("/notify/decisions") => self.notify(&id, &title.0, &title.1, ""),
            None => {}
        }
        // A sound you asked for hasn't come yet: it says it needs you, once (#2182).
        self.ring_before(&sid, super::ring::Before::Prompt);
        Some((id, rx))
    }

    /// The ask's card, put up: none when a card for this `request_id` is already open. Returns its id, what its
    /// notification says, and its Desk lead with the words for it when the lead answers it first.
    fn post_ask(st: &mut Store, origin: Origin, ask: NewAsk, first: ReadFirst, request_id: Option<&str>, tx: oneshot::Sender<Reply>) -> Option<(String, (String, String), Option<(String, String)>)> {
        let sid = origin.session_id.clone();
        let open = |i: &Item| i.status == "pending" && i.origin.session_id == sid && i.request_id.as_deref() == request_id;
        if request_id.is_some() && st.items.iter().any(open) {
            return None;
        }
        // A session asking for a decision is no longer "just waiting for you".
        st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid));
        // One of its agents asks while its own turn is over (at its prompt, or waiting on its agents, #787):
        // answered, the agent goes on, and the session is still at its prompt, not at work.
        let at_prompt = match st.sessions.state(&sid).as_deref() {
            Some("agent") => true,
            Some("waiting") => !ask.agent_id.is_empty(),
            _ => false,
        };
        st.sessions.mark(&origin, "deciding", None);
        let thread = st.sessions.thread(&sid);
        let mut it = Self::new_item(st, &ask.kind, origin);
        it.at_prompt = at_prompt;
        it.thread = thread;
        // A hosted lead's teammate goes by the name its lead gave it (team.rs).
        it.agent_name = st.sessions.teammate_name(&sid, &ask.agent_id).unwrap_or(first.agent_name);
        fill_ask(&mut it, ask);
        it.one_way = first.one_way;
        it.request_id = request_id.map(str::to_string);
        it.scan_from = first.scan_from;
        // A Desk session's landing clean-up question goes to its Desk lead first (desk/hub/lead/cleanup.rs, #349).
        let to_lead = crate::desk::hub::lead::cleanup::give_lead(st, &mut it);
        st.sessions.note_ask(&sid, &asked_line(&it), crate::config::context_keep());
        let id = it.id.clone();
        let title = notify_title(&it);
        st.items.push(it);
        st.waiters.insert(id.clone(), tx);
        Some((id, title, to_lead))
    }

    /// Claude Code says a permission prompt is waiting in a session's terminal, one Cue has no card for
    /// (it can't answer it: a sandboxed command asking for network access). A card that sends you to
    /// the terminal, naming the tool call it's about (the newest one still without a result). It goes
    /// once that call gets its result, or the session reports anything else.
    pub(super) fn terminal_ask(&self, origin: Origin, message: String, notify: bool) {
        self.terminal_ask_with(origin, message, notify, None, false)
    }

    /// The same, with the dialog on its screen when Cue can read it (`dialog`, or looked up now): the card
    /// then shows its title and offers its choices as buttons, instead of only sending you to the terminal.
    /// `sure`: the prompt is known to be there (Cue's own answer never reached the agent), so it's a card
    /// even when it names the call you just answered.
    pub(super) fn terminal_ask_with(&self, origin: Origin, message: String, notify: bool, dialog: Option<crate::dialog::Dialog>, sure: bool) {
        // A hosted session has no terminal: what it asks comes through Cue, never as a card sending you to one.
        if origin.hosted {
            return;
        }
        let sid = origin.session_id.clone();
        let path = origin.transcript_path.clone();
        let call = (!path.is_empty()).then(|| transcript::waiting_tool_use(&path)).flatten();
        let dialog = dialog.or_else(|| self.keys().dialog_on(&origin));
        let message = match &dialog {
            Some(d) if !d.title.is_empty() => format!("Asking in its terminal: {}", d.title),
            _ => message,
        };
        let scan_from = if path.is_empty() { 0 } else { transcript::tail_offset(&path) };
        let card = self.write(|st| {
            // Cue already shows what it's asking.
            if st.items.iter().any(|i| i.kind != "waiting" && i.origin.session_id == sid) {
                return None;
            }
            // The call you allowed in Cue moments ago, still running: Claude Code's "needs your permission"
            // notice comes about six seconds after a prompt appears whether or not Cue's hook holds it,
            // so an answer given just before lands first and the notice then names that very call. Not
            // a card. (Another call's prompt, or a dialog on its screen, still is.)
            let now = now_ms();
            let same_call = |i: &Item| match (&call, &i.tool_use_id) {
                (Some((tu, _, _)), Some(id)) => tu == id,
                (Some((_, name, input)), None) => !name.is_empty() && name == &i.tool_name && input == &i.tool_input,
                _ => false,
            };
            if !sure && dialog.is_none() && st.history.iter().any(|i| i.kind != "waiting" && i.origin.session_id == sid && i.resolved_ms.is_some_and(|r| now.saturating_sub(r) < ANSWERED_HERE_MS) && same_call(i)) {
                return None;
            }
            st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid));
            let at_prompt = st.sessions.state(&sid).as_deref() == Some("waiting");
            st.sessions.mark(&origin, "deciding", None);
            let thread = st.sessions.thread(&sid);
            let mut it = Self::new_item(st, "terminal", origin);
            it.thread = thread;
            it.at_prompt = at_prompt;
            it.message = message;
            it.scan_from = scan_from;
            if let Some((tool_use_id, name, input)) = call {
                it.tool_use_id = Some(tool_use_id);
                it.tool_name = name;
                it.tool_input = input;
            } else if let Some(d) = dialog {
                it.tool_input = json!({ "dialog": d });
            }
            let (head, what) = notify_title(&it);
            let body = if it.tool_name.is_empty() { what } else { format!("{}: {what}", it.message) };
            let id = it.id.clone();
            st.items.push(it);
            Some((id, (head, body)))
        });
        let Some((id, title)) = card else { return };
        self.changed();
        if notify && crate::config::flag("/notify/decisions") {
            self.notify(&id, &title.0, &title.1, "");
        }
    }

    pub(super) fn clear_terminal_asks(&self, session_id: &str) {
        let ids: Vec<String> = self.read(|st| st.items.iter().filter(|i| i.kind == "terminal" && i.origin.session_id == session_id).map(|i| i.id.clone()).collect());
        for id in ids {
            self.finish(&id, "answered_elsewhere", "answered in the terminal");
        }
    }

    /// "Later": put a session off, or back (`on` false). Kept with the session, so anything showing
    /// Cue's state sees it.
    pub fn set_later(&self, session_id: &str, on: bool) {
        let changed = self.write(|st| st.sessions.set_later(session_id, on));
        if changed {
            self.changed();
        }
    }

    /// Pin a session to the top of a list (the Desk's Pinned group, #1640, and the add-on's), or unpin it. Kept with
    /// the session, like Later.
    pub fn set_pinned(&self, session_id: &str, on: bool) {
        let changed = self.write(|st| st.sessions.set_pinned(session_id, on));
        if changed {
            self.changed();
        }
    }

    /// Snooze a session until `until_ms` (0: back now), for the add-on's list. Kept with the session, like Later.
    #[cfg_attr(not(feature = "ext"), allow(dead_code))]
    pub fn set_snooze(&self, session_id: &str, until_ms: u64) {
        let changed = self.write(|st| st.sessions.set_snooze(session_id, until_ms));
        if changed {
            self.changed();
        }
    }

    /// "Tell me": be told when this turn is done, or not (`on` false). Only while it's at it (working, or
    /// waiting on its background agents, or with a crew member of its at work, #1867).
    pub fn set_watch(&self, session_id: &str, on: bool) {
        let at_it = |st: &crate::hub::Store| st.sessions.turn_started(session_id).is_some() || st.sessions.crew_at_work(session_id);
        // Off: a sound you asked for in words goes too (#2182).
        let changed = self.write(|st| ((!on || at_it(st)) && st.sessions.set_watch(session_id, on)) | (!on && st.sessions.set_ring(session_id, None)));
        if changed {
            self.changed();
        }
    }

    /// Star a session (you're following it), or unstar it. Kept with the session, like Later; a parked
    /// one keeps it in its saved record, so it stays under Starred while parked and after it's resumed.
    pub fn set_starred(&self, session_id: &str, on: bool) {
        let changed = self.write(|st| {
            if st.sessions.set_starred(session_id, on) {
                return Starred::Live;
            }
            let Some(p) = st.parked.iter_mut().find(|p| p.session.origin.session_id == session_id && (p.session.starred_ms > 0) != on) else { return Starred::Unchanged };
            p.session.starred_ms = if on { now_ms() } else { 0 };
            Starred::Parked
        });
        match changed {
            Starred::Unchanged => return,
            Starred::Live => {}
            Starred::Parked => self.save_parked(session_id),
        }
        self.changed();
    }

    /// Answer from the window (or cue-ctl). False if the item is no longer pending.
    pub fn respond(&self, id: &str, d: Decision) -> bool {
        let traced = self.read(|st| st.items.iter().find(|i| i.id == id && i.origin.hosted)
            .and_then(|i| i.request_id.clone().map(|request| (i.origin.session_id.clone(), request))));
        if let Some((sid, request)) = &traced {
            crate::approval_trace::record(sid, request, id, "received");
        }
        // A Desk lead's ASK (desk.rs): its answer goes to it as a message.
        if self.desk_answered(id, &d) {
            return true;
        }
        // Cue's Trust this folder on a machine? card (machine_trust.rs): nothing waits on it but Cue.
        if self.machine_trust_answered(id, &d) {
            return true;
        }
        // Cue's question whether to trust the folder a Desk's lead moves to (desk/hub/lead/lead_trust.rs).
        if self.desk_lead_trust_answered(id, &d) {
            return true;
        }
        // A mocks item's holder asking which option: the answer is your pick, too (desk.rs), done once it's answered.
        let picked = self.desk_question_picked(id, &d);
        // Your yes to a one-way step of an item's holder is a call on that item (#1563).
        let one_way = self.desk_one_way_yes(id, &d);
        // Your answer to an item's session's question about a step it was held on, or is to take (#2009).
        let asked = self.read(|st| crate::desk::hub::away::yes_to_session::question_of(st, id)).filter(|_| d.behavior != "deny").map(|(s, q)| (s, q, crate::desk::hub::away::yes_to_session::answer_of(&d)));
        let outcome = describe(&d);
        let tx = self.write(|st| {
            super::said_yes::answered(st, id, &d);
            st.waiters.remove(id)
        });
        match tx {
            Some(tx) => {
                let delivered = tx.send(Reply::Decision(d)).is_ok();
                if let Some((sid, request)) = &traced {
                    crate::approval_trace::record(sid, request, id, if delivered { "waiter_received" } else { "waiter_closed" });
                }
                self.finish(id, if delivered { "answered" } else { "gone" }, &if delivered { outcome } else { "agent had already stopped waiting".into() });
                if let Some(fx) = picked {
                    self.desk_done(fx);
                }
                if let Some(yes) = one_way.filter(|_| delivered) {
                    self.desk_one_way_noted(yes);
                }
                if let Some((sid, q, answer)) = asked.filter(|_| delivered) {
                    self.desk_yes_to_session(&sid, &q, &answer);
                }
                delivered
            }
            None => {
                if let Some((sid, request)) = &traced {
                    crate::approval_trace::record(sid, request, id, "no_waiter");
                }
                false
            }
        }
    }

    /// Move an item to history. Any still-open connection is told to stand down.
    pub fn finish(&self, id: &str, status: &str, outcome: &str) {
        let (mut push, mut inbox) = (None, None);
        let answered = self.write(|st| {
            st.guard_cards.remove(id);
            if let Some(tx) = st.waiters.remove(id) {
                let _ = tx.send(Reply::Cancel(outcome.to_string()));
            }
            let pos = st.items.iter().position(|i| i.id == id)?;
            let it = st.items.remove(pos);
            // A Desk push card that closes unanswered (answered ones go through desk_answered).
            if status != "answered" {
                push = it.tool_input.get("desk_push").cloned();
            }
            // An answered permission or question means the agent is back at work, unless another of its asks
            // still waits on you (two tool calls asked at once): then once the last of them closes, answered or
            // gone. A command's dialog answered at its prompt starts no turn (no Stop would ever come): back to
            // its prompt.
            if it.kind != "waiting" {
                let sid = it.origin.session_id.clone();
                let still_asking = st.items.iter().any(|i| i.kind != "waiting" && i.origin.session_id == sid);
                let answered = status != "gone";
                if answered && still_asking {
                    st.answered_meanwhile.insert(sid.clone());
                }
                if !still_asking && (st.answered_meanwhile.remove(&sid) || answered) {
                    // At its prompt still: waiting on its agents if it was (#787), else on you.
                    let back = match it.at_prompt {
                        false => "working",
                        true if st.sessions.waits_on_agents(&sid) => "agent",
                        true => "waiting",
                    };
                    st.sessions.mark(&it.origin, back, None);
                }
                if answered {
                    st.sessions.note_decision(&sid, outcome, crate::config::context_keep());
                }
            }
            // A permission answered (a Desk session's too, #1523): the Inbox keeps it in its Archive (inbox.rs).
            inbox = (status == "answered").then(|| super::inbox::permission_answered(&it, outcome)).flatten();
            Some(filed(st, it, status, outcome))
        });
        let Some(answered) = answered else { return };
        // Saved with the draw this change asks for: whoever answered never waits on the database (saves.rs).
        self.save_answered_with_draw(answered);
        self.changed();
        // Nor on the Inbox's write: after, off this thread.
        if let Some(m) = inbox {
            self.later(0, move |h| h.inbox_add(m));
        }
        self.desk_push_card_closed(push);
    }

    /// A session's cards taken off Waiting while it's parked (its end would otherwise file them as "session
    /// ended"): back as they were with `put_back` if it couldn't be stopped after all, else to History with
    /// `file_taken`.
    pub fn take_cards(&self, session_id: &str) -> Vec<Item> {
        let taken: Vec<Item> = self.write(|st| {
            let (taken, kept) = std::mem::take(&mut st.items).into_iter().partition(|i| i.origin.session_id == session_id);
            st.items = kept;
            taken
        });
        if !taken.is_empty() {
            self.changed();
        }
        taken
    }

    /// Cards taken with `take_cards`, back on Waiting as they were (their ids and ages).
    pub fn put_back(&self, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        self.write(|st| st.items.extend(items));
        self.changed();
    }

    /// Cards taken with `take_cards`, to History as `status` / `outcome`.
    pub fn file_taken(&self, items: Vec<Item>, status: &str, outcome: &str) {
        for it in items {
            let push = it.tool_input.get("desk_push").cloned();
            let answered = self.write(|st| filed(st, it, status, outcome));
            self.save_answered_with_draw(answered);
            self.desk_push_card_closed(push);
        }
        self.changed();
    }

    /// Drop a "waiting" card (or give up on a stuck request) from the window.
    pub fn dismiss(&self, id: &str) {
        let is_waiting = self.read(|st| st.items.iter().any(|i| i.id == id && i.kind == "waiting"));
        if is_waiting {
            self.remove_waiting(id);
        } else {
            self.desk_peer_choice_dismissed(id);
            self.finish(id, "gone", "dismissed in Cue (the agent is still asking in its terminal)");
        }
    }

    /// A waiting card goes to the end of the queue: from now on it sorts by back_ms, so every card
    /// still on its original order comes first. Its age stays when the turn finished.
    pub fn send_to_back(&self, id: &str) -> Result<(), String> {
        self.write(|st| {
            let it = st.items.iter_mut().find(|i| i.id == id).ok_or("that item is gone")?;
            if it.kind != "waiting" || it.status != "pending" {
                return Err("that item isn't waiting".to_string());
            }
            it.back_ms = Some(now_ms());
            Ok(())
        })?;
        self.changed();
        Ok(())
    }

    pub fn set_tool_use_id(&self, id: &str, tool_use_id: String) {
        self.write(|st| {
            if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                it.tool_use_id = Some(tool_use_id);
            }
        });
    }

    pub fn remove_waiting(&self, id: &str) {
        self.write(|st| st.items.retain(|i| i.id != id));
        self.changed();
    }

    /// A rebuilt session sits at its finished turn again: its waiting card comes back (the reboot
    /// lost it), built from the session's saved thread exactly as a fresh "stopped" would.
    pub fn waiting_card(&self, origin: &Origin) {
        let sid = origin.session_id.clone();
        let (thread, message) = self.read(|st| {
            let thread = st.sessions.thread(&sid);
            let message = thread.iter().rev().find(|e| e.role == "agent").map(|e| e.text.clone()).unwrap_or_default();
            (thread, message)
        });
        let context = if !message.trim().is_empty() {
            vec![Ctx { role: "assistant".into(), text: message.clone() }]
        } else if !origin.transcript_path.is_empty() {
            transcript::recent_context(&origin.transcript_path, 2)
        } else {
            vec![]
        };
        self.write(|st| {
            st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid));
            let mut it = Self::new_item(st, "waiting", origin.clone());
            it.thread = thread;
            it.context = context;
            it.message = message;
            st.items.push(it);
        });
        self.changed();
    }

    /// Compact from a notification (it names the card; Compact goes to its session).
    pub fn compact_for_item(&self, id: &str) -> Result<String, String> {
        let sid = self.get(id).map(|i| i.origin.session_id).ok_or("that item is gone")?;
        self.session_command(&sid, "compact")
    }

    /// Cue just started: show what was already waiting (the Dock badge) now,
    /// not at the next change.
    pub fn show_waiting(&self) {
        self.changed();
    }
}

/// What starring changed (`Hub::set_starred`): a live session, a parked one (to be saved), or nothing.
enum Starred {
    Unchanged,
    Live,
    Parked,
}

/// What a session waits for in its terminal, in Claude Code's words ("approve Bash", "dialog open").
pub(super) fn waiting_words(waiting_for: &str) -> String {
    if waiting_for.is_empty() { "It's asking you something in its terminal".into() } else { format!("Waiting in its terminal: {waiting_for}") }
}

/// What an ask needs read before the store's lock is taken: the asking agent's name, where its transcript
/// ends now, and whether its call is one-way.
struct ReadFirst {
    agent_name: String,
    scan_from: u64,
    one_way: bool,
}

/// Reads them, filling in what was said before the ask when the hook sent none.
fn read_before_lock(origin: &Origin, ask: &mut NewAsk, stopped: bool) -> ReadFirst {
    let path = &origin.transcript_path;
    // One of its agents asks: what it goes by, from the session's steps feed.
    let agent_name = if ask.agent_id.is_empty() || path.is_empty() { String::new() } else { crate::steps::agent_name(path, &ask.agent_id) };
    if ask.context.is_empty() && !path.is_empty() {
        ask.context = transcript::recent_context(path, 4);
    }
    let scan_from = if path.is_empty() { 0 } else { transcript::tail_offset(path) };
    // A command its project counts one-way (a push to main, say): answered only with a click on the crew page.
    // Read from its words alone (its command, or a patch deleting a file), the branch unknown here.
    let one_way = stopped || ask.kind == "permission" && {
        let kinds = crate::desk::one_way::kinds(&super::crew_log::project_shown_for(origin));
        crate::desk::one_way::call_hits(&ask.tool_input, &|_| None).iter().any(|k| kinds.contains(k))
    };
    ReadFirst { agent_name, scan_from, one_way }
}

/// The card takes the ask's tool call, choices, context and agent.
pub(super) fn fill_ask(it: &mut Item, ask: NewAsk) {
    let NewAsk { kind: _, tool_name, tool_input, suggestions, context, agent_id } = ask;
    it.tool_name = tool_name;
    it.tool_input = tool_input;
    it.suggestions = suggestions;
    it.context = context;
    it.agent_id = agent_id;
}

/// The line the session's own feed gets for the ask.
fn asked_line(it: &Item) -> String {
    match it.kind.as_str() {
        // A form is asked like a question: its words, so the chat shows them with your answer (#1135).
        "question" | "input" => format!("asked: {}", summary(it)),
        _ => format!("{}: {}", it.tool_name, summary(it)),
    }
}


pub(crate) fn notify_title(it: &Item) -> (String, String) {
    // Moved to another project in Cue: that one.
    let project = crate::config::moved().remove(&it.origin.session_id).unwrap_or_else(|| it.project.clone());
    let mut who = format!("{} · {}", it.origin.harness, if project.is_empty() { "?" } else { &project });
    if !it.origin.machine.is_empty() {
        who = format!("{who} on {}", crate::machines::display_name(&it.origin.machine));
    }
    // One of its agents asks: "<lead> › <agent>".
    if !it.agent_name.is_empty() {
        who = format!("{who} › {}", it.agent_name);
    }
    let what = match it.kind.as_str() {
        "question" => "has a question",
        "waiting" => "finished, waiting for you",
        "terminal" => "is asking in its terminal",
        _ => "wants permission",
    };
    (format!("{who} {what}"), first_line(&summary(it), 140))
}

/// `it`, off Waiting already, to History as `status` / `outcome`, resolved now.
pub(super) fn filed(st: &mut Store, mut it: Item, status: &str, outcome: &str) -> super::history::Answered {
    it.status = status.into();
    it.outcome = outcome.into();
    it.resolved_ms = Some(now_ms());
    push_history(st, it)
}

fn describe(d: &Decision) -> String {
    let base = match d.behavior.as_str() {
        "allow_always" => "allowed (always)".to_string(),
        // A form with nothing to fill in (a yes/no confirmation) is allowed, not "answered" with nothing (#1135).
        "allow" if d.answers.as_ref().is_some_and(|a| a.as_object().is_none_or(|o| !o.is_empty())) => "answered".to_string(),
        "allow" => "allowed".to_string(),
        "deny" => "denied".to_string(),
        other => other.to_string(),
    };
    let mut out = base;
    if let Some(Value::Object(a)) = d.answers.as_ref().filter(|a| a.as_object().is_some_and(|o| !o.is_empty())) {
        let parts: Vec<String> = a.values().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect();
        out = format!("{out}: {}", parts.join("; "));
    }
    if let Some(m) = &d.message {
        if !m.trim().is_empty() {
            out = format!("{out}: “{}”", first_line(m, 200));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bash(command: &str, agent_id: &str) -> NewAsk {
        NewAsk { kind: "permission".into(), tool_name: "Bash".into(), tool_input: json!({ "command": command }), suggestions: json!([]), context: vec![], agent_id: agent_id.into() }
    }

    #[test]
    fn an_ask_read_again_by_its_request_id_finds_its_open_card() {
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hub = Hub::new(None);
        let origin = |sid: &str| Origin { session_id: sid.into(), harness: "pi".into(), ..Default::default() };
        let (id, _rx) = hub.add_keyed_ask(origin("s1"), "r1", bash("rm -rf target", "")).expect("a card");
        assert!(hub.add_keyed_ask(origin("s1"), "r1", bash("rm -rf target", "")).is_none(), "the same request: its card is open");
        assert!(hub.add_keyed_ask(origin("s2"), "r1", bash("rm -rf target", "")).is_some(), "another session's request 1 is its own");
        assert_eq!(hub.pending().iter().filter(|i| i.origin.session_id == "s1").count(), 1);
        hub.finish(&id, "answered", "allowed");
        assert!(hub.add_keyed_ask(origin("s1"), "r1", bash("rm -rf target", "")).is_some(), "answered: asking again is a new ask");
    }

    /// #801: the hook lost Cue mid-wait and asked the same thing again. The chat shows that ask once, and once
    /// answered, the one ask with its answer; the same command asked after that is a new ask.
    #[test]
    fn an_ask_asked_again_before_its_answer_is_noted_once() {
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hub = Hub::new(None);
        let origin = Origin { session_id: "s801".into(), harness: "claude".into(), cwd: "/x/proj".into(), ..Default::default() };
        hub.mark_state(&origin, "working");
        let (first, _a) = hub.add_ask(origin.clone(), bash("rm probe.mjs && git status", ""));
        crate::server::inbound::gone(&hub, &first);
        let (_again, _b) = hub.add_ask(origin.clone(), bash("rm probe.mjs && git status", ""));
        let (third, _c) = hub.add_ask(origin.clone(), bash("rm probe.mjs && git status", ""));
        let lines = |hub: &Hub| hub.read(|st| st.sessions.thread("s801")).into_iter().map(|e| (e.role, e.text)).collect::<Vec<_>>();
        assert_eq!(lines(&hub), vec![("agent".to_string(), "Bash: rm probe.mjs && git status".to_string())], "asked three times, noted once");
        hub.finish(&third, "answered", "allowed");
        let (_d, _e) = hub.add_ask(origin, bash("rm probe.mjs && git status", ""));
        assert_eq!(lines(&hub).iter().filter(|(r, _)| r == "agent").count(), 2, "asked after your answer: a new ask");
    }

    #[test]
    fn a_command_its_project_counts_one_way_is_marked_on_its_card() {
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hub = Hub::new(None);
        let origin = |sid: &str| Origin { session_id: sid.into(), harness: "pi".into(), cwd: "/nowhere/cue-one-way-test".into(), ..Default::default() };
        let (push, _a) = hub.add_ask(origin("s1"), bash("git merge crew/rows && git push origin main", ""));
        let (test, _b) = hub.add_ask(origin("s2"), bash("npm test", "agent-1"));
        let pending = hub.pending();
        let one_way = |id: &str| pending.iter().find(|i| i.id == id).map(|i| i.one_way);
        assert_eq!((one_way(&push), one_way(&test)), (Some(true), Some(false)), "a push to main, by the default setting");
        let sent = serde_json::to_value(pending.iter().find(|i| i.id == test).unwrap()).unwrap();
        assert!(sent.get("one_way").is_none(), "only said when it's so");
    }

    #[test]
    fn a_rebuilt_session_gets_its_waiting_card_back_from_its_saved_thread() {
        let dir = std::env::temp_dir().join(format!("cue-wcard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), cwd: "/x/proj".into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.event(origin.clone(), "stopped", "Here's the fix.".into(), vec![], "");
        assert_eq!(hub.pending().len(), 1, "the finished turn's card is up");
        // The reboot: the pane came back fresh, and the card comes back from the saved thread.
        let fresh = Origin { session_id: "s1".into(), harness: "claude".into(), cwd: "/x/proj".into(), tmux_pane: "%9".into(), ..Default::default() };
        hub.mark_state(&fresh, "waiting");
        hub.waiting_card(&fresh);
        let items = hub.pending();
        assert_eq!(items.len(), 1, "still one card: it follows the session into its new pane");
        assert_eq!((items[0].kind.as_str(), items[0].message.as_str()), ("waiting", "Here's the fix."));
        assert_eq!(items[0].origin.tmux_pane, "%9");
        assert!(!items[0].thread.is_empty(), "the card keeps the saved thread");
    }

    #[test]
    fn sending_a_waiting_card_to_the_back_reorders_it_without_reaging_it() {
        let dir = std::env::temp_dir().join(format!("cue-card-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), cwd: "/x/proj".into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.event(origin, "stopped", "Here's the fix.".into(), vec![], "");
        let it = hub.pending().remove(0);
        assert!(it.back_ms.is_none());
        let created = it.created_ms;
        hub.send_to_back(&it.id).unwrap();
        let it = hub.pending().remove(0);
        assert!(it.back_ms.is_some(), "the card now sorts by its back_ms");
        assert_eq!(it.created_ms, created, "created_ms untouched: the row's age stays honest");
        // A card that's not a waiting turn can't be sent to back, and neither can a missing one.
        hub.finish(&it.id, "answered", "replied");
        assert!(hub.send_to_back(&it.id).is_err(), "an answered card isn't waiting any more");
        assert!(hub.send_to_back("nope").is_err());
    }

    #[test]
    fn a_prompt_cue_cant_answer_is_a_card_until_the_session_moves_on() {
        let dir = std::env::temp_dir().join(format!("cue-term-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let path = dir.join("t.jsonl");
        std::fs::write(&path, r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"tu1","name":"Bash","input":{"command":"curl -sI https://example.com"}}]}}"#.to_string() + "\n").unwrap();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.event(origin.clone(), "terminal_ask", "A sandboxed command needs network access".into(), vec![], "");
        let items = hub.pending();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].kind.as_str(), summary(&items[0]).as_str()), ("terminal", "curl -sI https://example.com"));
        assert_eq!(items[0].tool_use_id.as_deref(), Some("tu1"), "the watcher clears it once that call gets its result");
        // Asked again while it's up: still one card.
        hub.event(origin.clone(), "terminal_ask", "A sandboxed command needs network access".into(), vec![], "");
        assert_eq!(hub.pending().len(), 1);
        // The turn ends: the prompt was answered; it's your turn now.
        hub.event(origin, "stopped", "Done.".into(), vec![], "");
        let kinds: Vec<String> = hub.pending().iter().map(|i| i.kind.clone()).collect();
        assert_eq!(kinds, ["waiting"]);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_ask_from_inside_an_agent_names_that_agent() {
        let dir = std::env::temp_dir().join(format!("cue-agent-ask-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("s1/subagents")).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let path = dir.join("s1.jsonl");
        std::fs::write(&path, [
            r#"{"type":"assistant","timestamp":"2026-10-04T10:00:02.000Z","message":{"content":[{"type":"tool_use","id":"t1","name":"Agent","input":{"description":"Clean the build","subagent_type":"general-purpose","prompt":"go"}}]}}"#,
            r#"{"type":"user","timestamp":"2026-10-04T10:00:03.000Z","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"Async agent launched"}]},"toolUseResult":{"isAsync":true,"status":"async_launched","agentId":"a7","description":"Clean the build"}}"#,
        ].join("\n") + "\n").unwrap();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.add_ask(origin.clone(), bash("rm -rf target", "a7"));
        hub.add_ask(origin, bash("ls", ""));
        let items = hub.pending();
        let mine: Vec<(&str, &str)> = items.iter().map(|i| (i.agent_id.as_str(), i.agent_name.as_str())).collect();
        assert_eq!(mine, [("a7", "Clean the build"), ("", "")], "the agent's ask carries its id and name; the session's own doesn't");
        let v = serde_json::to_value(&items[1]).unwrap();
        assert!(v.get("agent_id").is_none(), "the session's own ask sends no agent fields");
        assert!(notify_title(&items[0]).0.ends_with("› Clean the build wants permission"), "its notification says which agent: {:?}", notify_title(&items[0]));
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_late_permission_notice_for_a_call_just_allowed_here_isnt_a_card() {
        let dir = std::env::temp_dir().join(format!("cue-late-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let path = dir.join("t.jsonl");
        let call = |id: &str, cmd: &str| format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"{cmd}"}}}}]}}}}"#) + "\n";
        std::fs::write(&path, call("tu1", "sleep 20")).unwrap();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
        let hub = Hub::new(None);
        let (id, _rx) = hub.add_ask(origin.clone(), bash("sleep 20", ""));
        hub.finish(&id, "answered", "allowed");
        // Claude Code's "needs your permission" notice, six seconds after the prompt appeared: after
        // your answer, naming the call you allowed (still running). Not a card.
        hub.event(origin.clone(), "terminal_ask", "Claude needs your permission to use Bash".into(), vec![], "");
        assert!(hub.pending().iter().all(|i| i.kind != "terminal"), "it names the call you allowed: no card");
        // Cue's own answer that never reached it: a card, the same call or not.
        hub.event(origin.clone(), "answer_lost", "Your answer from Cue didn't reach it".into(), vec![], "");
        assert_eq!(hub.pending().iter().filter(|i| i.kind == "terminal").count(), 1);
        hub.event(origin.clone(), "active", "go on".into(), vec![], "");
        assert!(hub.pending().iter().all(|i| i.kind != "terminal"));
        // Another call's prompt right after (a sandboxed command's network access): a card.
        std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&path).unwrap(), call("tu2", "curl -sI https://example.com").as_bytes()).unwrap();
        hub.event(origin, "terminal_ask", "A sandboxed command needs network access".into(), vec![], "");
        let items = hub.pending();
        assert_eq!(items.iter().filter(|i| i.kind == "terminal").map(|i| i.tool_use_id.clone()).collect::<Vec<_>>(), [Some("tu2".to_string())]);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn answering_a_commands_dialog_at_its_prompt_leaves_it_at_its_prompt() {
        let dir = std::env::temp_dir().join(format!("cue-dlg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "s1".into(), harness: "claude".into(), cwd: "/x/proj".into(), ..Default::default() };
        let hub = Hub::new(None);
        // At its prompt, /model opens its picker: answered, no turn starts, so no Stop ever comes.
        hub.event(origin.clone(), "stopped", "Done.".into(), vec![], "");
        hub.event(origin.clone(), "terminal_ask", "Waiting in its terminal: dialog open".into(), vec![], "");
        let id = hub.pending().into_iter().find(|i| i.kind == "terminal").unwrap().id;
        hub.finish(&id, "answered", "chose 1");
        assert_eq!(hub.read(|st| st.sessions.state("s1")).as_deref(), Some("waiting"), "not Working: a message you send now goes straight in");
        // Mid-turn, a prompt answered means it's back at work.
        hub.event(origin.clone(), "active", "fix it".into(), vec![], "");
        hub.event(origin, "terminal_ask", "A sandboxed command needs network access".into(), vec![], "");
        let id = hub.pending().into_iter().find(|i| i.kind == "terminal").unwrap().id;
        hub.finish(&id, "answered", "allowed");
        assert_eq!(hub.read(|st| st.sessions.state("s1")).as_deref(), Some("working"));
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tell_me_is_for_a_working_turn_and_ends_with_it() {
        let dir = std::env::temp_dir().join(format!("cue-tell-me-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "w1".into(), harness: "claude".into(), ..Default::default() };
        let hub = Hub::new(None);
        let watch_ms = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "w1").map(|s| s.watch_ms).unwrap());
        hub.event(origin.clone(), "stopped", "Done.".into(), vec![], "");
        hub.set_watch("w1", true);
        assert_eq!(watch_ms(&hub), 0, "nothing to wait for: it isn't working");
        hub.event(origin.clone(), "active", "run the backfill".into(), vec![], "");
        hub.set_watch("w1", true);
        assert!(watch_ms(&hub) > 0);
        hub.set_watch("w1", false);
        assert_eq!(watch_ms(&hub), 0, "Telling you, pressed again: off");
        hub.set_watch("w1", true);
        // Waiting on its background agents (it's driven by them, as their report wakes it): still this turn.
        hub.write(|st| st.sessions.mark(&origin, "agent", None));
        assert!(watch_ms(&hub) > 0, "waiting on its agents: not done yet");
        hub.set_watch("w1", false);
        hub.set_watch("w1", true);
        assert!(watch_ms(&hub) > 0, "and it can be asked for then too");
        hub.event(origin.clone(), "active", "<task-notification>agents reported</task-notification>".into(), vec![], "");
        hub.event(origin.clone(), "stopped", "Backfill done.".into(), vec![], "");
        assert_eq!(watch_ms(&hub), 0, "the turn ended: the ask is spent");
        let told_ms = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "w1").map(|s| s.told_ms).unwrap());
        assert!(told_ms(&hub) > 0, "its chat says you were told");
        assert_eq!(hub.pending().iter().filter(|i| i.kind == "waiting").count(), 1, "its card waits as any other");
        hub.event(origin, "active", "next".into(), vec![], "");
        assert_eq!(watch_ms(&hub), 0, "the next turn isn't watched");
        assert_eq!(told_ms(&hub), 0, "and the line about the last one goes");
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tell_me_waits_for_its_crew_too() {
        let dir = std::env::temp_dir().join(format!("cue-tell-crew-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "w2".into(), harness: "claude".into(), ..Default::default() };
        let hub = Hub::new(None);
        let watch_ms = |h: &Hub| h.read(|st| st.sessions.get("w2").map(|s| s.watch_ms).unwrap());
        let told_ms = |h: &Hub| h.read(|st| st.sessions.get("w2").map(|s| s.told_ms).unwrap());
        let crew = |h: &Hub, state: &str| h.write(|st| st.sessions.get_mut("w2").unwrap().team = vec![crate::sessions::team::Teammate { call: "c1".into(), agent_id: "a1".into(), name: "guard-final".into(), state: state.into(), ..Default::default() }]);
        // Its own turn over (your turn), a crew member of its still at work: ⌘D takes it.
        hub.event(origin.clone(), "stopped", "Started the crew.".into(), vec![], "");
        crew(&hub, "working");
        hub.set_watch("w2", true);
        assert!(watch_ms(&hub) > 0, "its crew at work: there's something to be told about");
        // A turn of its ending while the crew works: not done yet, the ask stays.
        hub.event(origin.clone(), "active", "how is it going?".into(), vec![], "");
        hub.event(origin.clone(), "stopped", "Still on it.".into(), vec![], "");
        assert!(watch_ms(&hub) > 0, "its crew still at work: the ask stays");
        assert_eq!(told_ms(&hub), 0, "and nobody was told yet");
        // The crew done, its report wakes it; that turn's end is the one you're told of.
        crew(&hub, "done");
        hub.event(origin.clone(), "active", "<task-notification>guard-final reported</task-notification>".into(), vec![], "");
        hub.event(origin, "stopped", "All done.".into(), vec![], "");
        assert_eq!(watch_ms(&hub), 0, "the ask is spent");
        assert!(told_ms(&hub) > 0, "you were told once the crew was done");
        // Nothing at work any more: ⌘D has nothing to tell you about.
        hub.set_watch("w2", true);
        assert_eq!(watch_ms(&hub), 0);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn later_is_kept_with_the_session_and_its_finished_turns_still_wait() {
        let dir = std::env::temp_dir().join(format!("cue-later-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let origin = Origin { session_id: "s2".into(), harness: "claude".into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.event(origin.clone(), "stopped", "First.".into(), vec![], "");
        hub.set_later("s2", true);
        let later_ms = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "s2").map(|s| s.later_ms).unwrap());
        let at = later_ms(&hub);
        assert!(at > 0);
        hub.set_later("s2", true);
        assert_eq!(later_ms(&hub), at, "putting it off again keeps when it was first put off");
        // It finishes another turn: still put off, its card still there (the window shows it under Need to decide).
        hub.event(origin, "stopped", "Second.".into(), vec![], "");
        assert!(later_ms(&hub) > 0);
        assert_eq!(hub.pending().iter().filter(|i| i.kind == "waiting").count(), 1);
        hub.set_later("s2", false);
        assert_eq!(later_ms(&hub), 0);
        let starred_ms = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "s2").map(|s| s.starred_ms).unwrap());
        hub.set_starred("s2", true);
        let at = starred_ms(&hub);
        assert!(at > 0);
        hub.set_starred("s2", true);
        assert_eq!(starred_ms(&hub), at, "starring it again keeps when it was first starred");
        hub.set_starred("s2", false);
        assert_eq!(starred_ms(&hub), 0);
        // Pin and snooze: kept with the session the same way.
        let marks = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "s2").map(|s| (s.pinned_ms, s.snooze_ms)).unwrap());
        hub.set_pinned("s2", true);
        let (pinned, _) = marks(&hub);
        assert!(pinned > 0);
        hub.set_pinned("s2", true);
        assert_eq!(marks(&hub).0, pinned, "pinning it again keeps when it was first pinned");
        hub.set_snooze("s2", 1_900_000_000_000);
        assert_eq!(marks(&hub), (pinned, 1_900_000_000_000));
        let at = |h: &Hub| h.read(|st| st.sessions.all().iter().find(|s| s.origin.session_id == "s2").map(|s| s.snoozed_at_ms).unwrap());
        assert!(at(&hub) > 0, "when it was snoozed is kept, so a new ask brings it back");
        // It finishes another turn (a new card): the snooze is over, and stays over once you answer.
        hub.event(Origin { session_id: "s2".into(), harness: "claude".into(), ..Default::default() }, "stopped", "Third. Next?".into(), vec![], "");
        assert_eq!(marks(&hub), (pinned, 0), "a new ask wakes it");
        hub.set_snooze("s2", 1_900_000_000_000);
        hub.set_pinned("s2", false);
        hub.set_snooze("s2", 0);
        assert_eq!(marks(&hub), (0, 0));
        assert_eq!(at(&hub), 0);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
