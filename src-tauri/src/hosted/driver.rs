//! A hosted agent's lines, made sense of: its `Protocol` (what they mean), the events they make (to the function the
//! session reports to), the lines Cue writes back, and what it last said on its error output (for saying why it
//! exited). Wherever the agent runs: as Cue's own child (session.rs), or under cue-host (hosts.rs), whose log Cue
//! reads back after a restart (`catch_up`).

use super::protocol::Protocol;
use super::{Answer, Ask, HostedEvent, Spec};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How much of its error output is kept, for saying why it exited.
const LAST_WORDS: usize = 20;

/// Where its events go, each with the conversation's id (known only once it's open, for an agent that picks it).
pub type Sink = Arc<dyn Fn(&str, HostedEvent) + Send + Sync>;

pub struct Driver {
    /// Which agent, for saying so.
    pub name: &'static str,
    /// The id it was started under: the conversation's, unless the agent picks its own (its protocol's).
    started_as: String,
    /// What its lines mean. Never held while anything is written or reported.
    protocol: Mutex<Box<dyn Protocol>>,
    last_words: Mutex<VecDeque<String>>,
    last_seen: super::last_seen::LastSeen,
    /// Requests of Cue's to the agent itself (`control`), by id, each waiting for its answer.
    asked: Mutex<HashMap<String, Sender<Result<Value, String>>>>,
    sink: Sink,
}

/// A request of Cue's on its way: the lines carrying it (for whoever writes to the agent) and its answer to come.
pub struct Asked {
    pub lines: Vec<String>,
    answer: Receiver<Result<Value, String>>,
}

/// How a request that went and wasn't answered says so (`Asked::answer`): in time, or before its process ended.
const NO_ANSWER: &str = "no answer";
const ENDED: &str = "it ended before answering";

/// Whether `why` says a request went and was never answered: what became of it isn't known.
pub fn unanswered(why: &str) -> bool {
    why.starts_with(NO_ANSWER) || why == ENDED
}

impl Asked {
    /// Its answer, for whoever looks for it now and then rather than wait. Closed once the agent has ended.
    pub fn to_come(self) -> Receiver<Result<Value, String>> {
        self.answer
    }

    /// Its answer, waited for up to `limit`.
    pub fn answer(self, limit: Duration) -> Result<Value, String> {
        self.answer.recv_timeout(limit).map_err(|e| match e {
            std::sync::mpsc::RecvTimeoutError::Timeout => format!("{NO_ANSWER} in {} s", limit.as_secs()),
            std::sync::mpsc::RecvTimeoutError::Disconnected => ENDED.to_string(),
        })?
    }
}

/// A line of the agent's, or Cue's to it, as its host's log keeps it.
pub enum Logged {
    Out(String),
    Err(String),
    In(String),
}

impl Driver {
    pub fn new(spec: &Spec, sink: Sink) -> Driver {
        Driver { name: spec.agent.name(), started_as: spec.start.session_id().to_string(), protocol: Mutex::new(spec.agent.protocol(spec)), last_words: Mutex::new(VecDeque::new()), last_seen: Default::default(), asked: Mutex::default(), sink }
    }

    /// `f` with its protocol, let go before anything is written or reported.
    pub fn speak<R>(&self, f: impl FnOnce(&mut dyn Protocol) -> R) -> R {
        f(crate::locking::lock(&self.protocol, "hosted session: protocol").as_mut())
    }

    /// The conversation's id: the one it was started under, or the one the agent picked.
    pub fn session_id(&self) -> String {
        self.speak(|p| p.session_id()).unwrap_or_else(|| self.started_as.clone())
    }

    /// What's written first (a handshake, if the agent has one).
    pub fn opening(&self) -> Vec<String> {
        self.speak(|p| p.opening())
    }

    /// A line Cue wrote to it: its protocol told.
    pub fn wrote(&self, line: &str) {
        self.speak(|p| p.wrote(line));
    }

    /// A request of Cue's to the agent itself (`body`, its protocol's: Claude Code's control request): the lines to
    /// write, and its answer to wait for. Err for an agent that takes none, or turns this one down for now (why).
    pub fn control(&self, body: Value) -> Result<Asked, String> {
        let name = &self.name;
        let (id, lines) = self.speak(|p| match p.refuses(&body) {
            Some(why) => Err(why),
            None => p.control(body).ok_or_else(|| format!("{name} takes no requests of Cue's")),
        })?;
        let (tx, answer) = channel();
        crate::locking::lock(&self.asked, "hosted session: asked").insert(id, tx);
        Ok(Asked { lines, answer })
    }

    /// One line of its output: its events reported, and the lines to write back at once.
    pub fn read(&self, line: &str) -> Vec<String> {
        self.read_as(line, "")
    }

    /// `read`, the line kept by its host as record `record` ("" for none): a turn's end in it is said under that name
    /// first (`HostedEvent::Ending`), so the same end read again after a restart is known for it (#2073).
    pub fn read_as(&self, line: &str, record: &str) -> Vec<String> {
        self.last_seen.line(line);
        if line.contains("\"serverRequest/resolved\"") {
            if let Ok(value) = serde_json::from_str::<Value>(line) {
                if value["method"] == "serverRequest/resolved" {
                    if let (Some(sid), Some(request)) = (value["params"]["threadId"].as_str(), value["params"].get("requestId")) {
                        crate::approval_trace::record(sid, &request.to_string(), "", "codex_resolved");
                    }
                }
            }
        }
        let rpc = || {
            let v: Value = serde_json::from_str(line).ok()?;
            if v.get("method").is_some() { return None; }
            // Pi's answer to one of its own requests: `response`, by Cue's id, with its data or why it refused.
            if v["type"] == "response" {
                let id = v.get("id")?.as_str()?.to_string();
                let said = if v["success"] == false { Err(v["error"].as_str().unwrap_or("Pi refused the request").to_string()) } else { Ok(v.get("data").cloned().unwrap_or(Value::Null)) };
                return Some((id, said));
            }
            let id = v.get("id")?.as_u64()?.to_string();
            let said = match v.get("error") {
                Some(error) => Err(error["message"].as_str().unwrap_or("Codex refused the request").to_string()),
                None => Ok(v.get("result")?.clone()),
            };
            Some((id, said))
        };
        // Apply protocol state before waking the caller that may send the next turn.
        let (events, replies) = self.speak(|p| p.read(line));
        if let Some((id, said)) = super::wire::parse_reply(line).or_else(rpc) {
            let waiting = crate::locking::lock(&self.asked, "hosted session: asked").remove(&id);
            if let Some(tx) = waiting {
                let _ = tx.send(self.speak(|p| p.control_answer(&id, said)));
            }
        }
        let id = self.session_id();
        for e in events {
            if !record.is_empty() && matches!(e, HostedEvent::TurnEnded { .. }) {
                (self.sink)(&id, HostedEvent::Ending { record: record.to_string() });
            }
            (self.sink)(&id, e);
        }
        replies
    }

    /// One line of its error output, kept for saying why it exited.
    pub fn error_line(&self, line: String) {
        let mut kept = crate::locking::lock(&self.last_words, "hosted session: last words");
        if kept.len() == LAST_WORDS {
            kept.pop_front();
        }
        kept.push_back(line);
    }

    pub fn last_words(&self) -> String {
        crate::locking::lock(&self.last_words, "hosted session: last words").iter().cloned().collect::<Vec<_>>().join("\n")
    }

    /// Its process is gone: nothing waits for an answer any more, and it's said how it went.
    pub fn exited(&self, code: Option<i32>) {
        // Nothing will answer them now: whoever waits hears so at once.
        crate::locking::lock(&self.asked, "hosted session: asked").clear();
        let (during_turn, never) = self.speak(|p| {
            let never = p.gone();
            (p.in_turn(), never)
        });
        // Messages of yours it held (Codex, while it compacted): said delivered, but never sent. Unsent in the chat.
        for text in never {
            self.not_taken(&text, "its session ended before this went to it");
        }
        (self.sink)(&self.session_id(), HostedEvent::Exited { code, during_turn, last_words: self.last_words() });
    }

    /// What Cue had already read before it restarted, read again with nothing reported, so the protocol is as it
    /// was (its conversation, its turn, what it waits on). The asks it still waits on: their cards went with the Cue
    /// that had them (`ask_again`).
    pub fn catch_up(&self, read: impl IntoIterator<Item = Logged>) -> Vec<Ask> {
        let mut asked: Vec<Ask> = vec![];
        for l in read {
            match l {
                Logged::Out(line) => {
                    let (events, _) = self.speak(|p| p.read(&line));
                    asked.extend(events.into_iter().filter_map(|e| if let HostedEvent::Ask(a) = e { Some(a) } else { None }));
                }
                Logged::In(line) => self.wrote(&line),
                Logged::Err(line) => self.error_line(line),
            }
        }
        // A Compact the log shows asked for and not started: the Cue that would have stopped waiting for it is gone,
        // so nothing would. Not waited on (a fresh protocol holds no messages, so nothing goes).
        let _ = self.speak(|p| p.compact_overdue());
        asked.into_iter().filter(|a| self.speak(|p| p.waits_on(&a.request_id))).collect()
    }

    /// Asks reported again (a card each).
    pub fn ask_again(&self, asks: Vec<Ask>) {
        let id = self.session_id();
        for a in asks {
            (self.sink)(&id, HostedEvent::Ask(a));
        }
    }

    /// A message of yours it will never get, and why (the lines carrying it couldn't be handed over).
    pub fn not_taken(&self, text: &str, why: &str) {
        (self.sink)(&self.session_id(), HostedEvent::NotTaken { text: text.to_string(), why: why.to_string() });
    }

    /// A message of yours held for a connection that was down is with the host now (#1346).
    pub fn received(&self, text: &str) {
        (self.sink)(&self.session_id(), HostedEvent::Received { text: text.to_string() });
    }

    /// A message of yours is wholly in the agent's input now: it reads it when it next reads its input.
    pub fn delivered(&self, text: &str) {
        (self.sink)(&self.session_id(), HostedEvent::Delivered { text: text.to_string() });
    }

    /// Its host says a line to the agent's input isn't going in: the agent isn't reading its input (#1361).
    pub fn not_reading(&self) {
        (self.sink)(&self.session_id(), HostedEvent::NotReading);
    }

    pub fn message(&self, text: &str) -> Vec<String> {
        self.speak(|p| p.message(text))
    }

    /// Your message under id `id` (#2023), and whether it carries it (an agent that can't take one back gets it plain).
    pub fn message_marked(&self, text: &str, id: &str) -> (Vec<String>, bool) {
        self.speak(|p| match p.message_marked(text, id) {
            Some(lines) => (lines, true),
            None => (p.message(text), false),
        })
    }

    pub fn compact_overdue(&self) -> Vec<(String, String)> {
        self.speak(|p| p.compact_overdue())
    }

    /// What an overdue Compact had held (`compact_overdue`), each line handed to `put` with its message's words (the
    /// session writes it; a remote one's host takes it). One `put` refuses is said not taken: it was said delivered
    /// when it was held, so the chat would show it sent. Err: the last refusal.
    pub fn send_overdue(&self, mut put: impl FnMut(&str, &str) -> Result<(), String>) -> Result<(), String> {
        let mut failed = Ok(());
        for (line, text) in self.compact_overdue() {
            if let Err(why) = put(&line, &text) {
                self.not_taken(&text, &why);
                failed = Err(why);
            }
        }
        failed
    }

    pub fn message_with_images(&self, text: &str, images: &[super::Image], model: Option<&str>) -> Vec<String> {
        self.speak(|p| p.message_with_images(text, images, model))
    }

    pub fn message_with_model(&self, text: &str, model: &str) -> Vec<String> {
        self.speak(|p| p.message_with_model(text, model))
    }

    pub fn answer(&self, request_id: &str, a: &Answer) -> Result<Vec<String>, String> {
        self.speak(|p| p.answer(request_id, a))
    }

    pub fn interrupt(&self) -> Vec<String> {
        self.speak(|p| p.interrupt())
    }

    pub fn ready(&self) -> bool {
        self.speak(|p| p.ready())
    }

    /// What its process was last seen doing, for the log on this Mac (last_seen.rs).
    pub fn doing_was(&self) -> String {
        self.last_seen.said(self.up(), &self.last_words())
    }

    pub fn up(&self) -> super::Up {
        self.speak(|p| p.up())
    }

    pub fn in_turn(&self) -> bool {
        self.speak(|p| p.in_turn())
    }

    pub fn transcript(&self) -> Option<String> {
        self.speak(|p| p.transcript())
    }
}
