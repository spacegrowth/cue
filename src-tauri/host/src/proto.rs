//! What Cue and the host say to each other: JSON lines over the host's socket (or `connect`'s input and output
//! through SSH). Cue sends requests, each with an id of its own, and gets one response for each; the host also
//! sends events, unasked, for the sessions a client has attached to. The host never reads what's in a session's
//! lines: they're the agent's, and what they mean is Cue's to know.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// This protocol's version: `hello` carries it both ways.
pub const VERSION: u32 = 1;
/// This host's build: a fingerprint of its sources (build.rs). A Cue built with other host code starts a host of
/// its own build for new sessions and lets this one finish what it runs.
pub const BUILD: &str = env!("CUE_HOST_BUILD");

/// A request, with the id its response carries back.
#[derive(Debug, Deserialize, Serialize)]
pub struct Envelope {
    pub id: u64,
    #[serde(flatten)]
    pub req: Request,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// Who's there: the host's version and pid, and every session it has (running or not).
    Hello { version: u32 },
    /// Start a child under `session`: `argv` run in `cwd` with exactly `env`, or with `inherit`, the host's own
    /// environment with `env` over it (on another machine, where Cue doesn't know the environment). `meta` is Cue's,
    /// kept and given back by `hello` (which agent it is, how it was started), so a Cue that comes back knows what
    /// it's reading. An id already running is refused, never restarted: a turn is never cut off by a second start.
    Start {
        session: String,
        argv: Vec<String>,
        env: Vec<(String, String)>,
        cwd: String,
        meta: Value,
        #[serde(default)]
        inherit: bool,
    },
    /// A line to the child's input. `msg`: Cue's own id for it, so a line sent again after a reconnect isn't
    /// written twice (the last few are remembered). `text`: set for a message of yours (Cue's label for it; the line
    /// itself is never read): the line is kept in the session's inbox until Cue says it was read (`Took`) or closes
    /// the session. Answered once the host has it (received); `What::Delivered` follows once all of it is in the
    /// child's input. One for a session not running waits in the inbox for its next start; a child that exits before
    /// reading it gets it again when it's started again, so nothing is lost or written to one process twice.
    Write {
        session: String,
        line: String,
        msg: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// Messages in the session's inbox read: the first delivered one whose `text` is this, with any delivered before
    /// it (a child reads its input in order), or, when none has it, the oldest delivered. None: the whole inbox
    /// dropped (Cue said those messages didn't go). `msg`: Cue's own id for this telling, as a line's: Cue tells it again
    /// when no answer came, and one already heard lets nothing more go.
    Took {
        session: String,
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        msg: Option<String>,
    },
    /// The message `msg` (Cue's id for it) out of the session's inbox (#2040): you took it back, so no later start is
    /// handed it. Only that one, wherever it stands. Answered with `dropped` (whether it was there) and `handed`
    /// (whether a child runs, which has been given it: only its agent can drop it there). A host from before this
    /// refuses it, and Cue keeps the inbox right itself.
    Drop { session: String, msg: String },
    /// Everything the session's log has after `after`, then each new record as it comes, until `detach` or this
    /// connection ends.
    Attach { session: String, after: u64 },
    /// The records after `after` up to `upto`, in the response (what a Cue that started again had already read: it
    /// reads them again to know where it was, then attaches after them).
    Read { session: String, after: u64, upto: u64 },
    Detach { session: String },
    /// Close the child: its input closed, a grace, then ended. Its log stays until `forget`. Answered with `dropped`:
    /// the `text` of each message of yours it was running with that wasn't all in its input yet, oldest first (gone
    /// with it: they never reached it); none for one not running, whose inbox waits for its next start.
    Close { session: String },
    /// Its log dropped (Cue closed or deleted the session for good). Closes it first if it runs.
    Forget { session: String },
    /// The file at `path` from byte `from` on, then what's added to it as it's written, as `Event::Tail` events under
    /// `tail` (Cue's name for this copy), whole lines only, until `untail` or this connection ends. A file that
    /// isn't there yet is waited for; one that shrinks (written over) is sent again from its start. A session's
    /// transcript, copied to Cue over this one connection instead of an SSH session each.
    Tail { tail: String, path: String, from: u64 },
    Untail { tail: String },
    /// The host's key: a secret only Cue holds. Start, write, close and forget are taken only on a connection that
    /// has given it. A host with no key yet takes the first one it's given.
    Key { key: String },
}

impl Request {
    /// The session it's about; None for one about the host itself or a file being copied.
    pub fn session(&self) -> Option<&str> {
        match self {
            Request::Start { session, .. }
            | Request::Write { session, .. }
            | Request::Took { session, .. }
            | Request::Drop { session, .. }
            | Request::Attach { session, .. }
            | Request::Read { session, .. }
            | Request::Detach { session }
            | Request::Close { session }
            | Request::Forget { session } => Some(session),
            Request::Hello { .. } | Request::Tail { .. } | Request::Untail { .. } | Request::Key { .. } => None,
        }
    }
}

/// A session, as `hello` lists it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct SessionInfo {
    pub session: String,
    pub running: bool,
    /// The child's pid while it runs.
    pub pid: Option<i32>,
    /// How it exited, once it has (None also for a child that ended with its host).
    pub code: Option<i32>,
    /// The first record the log still has (older ones were dropped for size) and the last.
    pub first_seq: u64,
    pub last_seq: u64,
    /// Where its latest run began: its first record after it was last started.
    pub run_first: u64,
    pub meta: Value,
}

/// `hello`'s answer.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Hello {
    pub version: u32,
    /// Its build (`BUILD`); empty from a host from before builds were told.
    #[serde(default)]
    pub build: String,
    pub pid: i32,
    pub sessions: Vec<SessionInfo>,
    /// Whether it has a key yet (`Request::Key`); false from a host from before keys.
    #[serde(default)]
    pub keyed: bool,
}

/// One record of a session's log, as it's kept and as an attached client gets it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Record {
    pub seq: u64,
    #[serde(flatten)]
    pub what: What,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A line the child wrote to its output.
    Out(String),
    /// A line it wrote to its error output.
    Err(String),
    /// A line written to its input (by any client): kept so a Cue reading the log back knows what was answered.
    In(String),
    /// It exited: its code, None for a signal.
    Exited(Option<i32>),
    /// A message of yours (`Request::Write` with a `text`), by Cue's id for it, is now wholly in the child's input.
    Delivered(String),
    /// Something the host noticed about the session, for whoever reads its log: a line to its input still not all in
    /// after half a second (it isn't reading its input), when it finally went, messages handed to it again.
    Note(String),
}

/// What the host sends: a response to a request, or an event for an attached session.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum FromHost {
    Response { id: u64, ok: bool, #[serde(default, skip_serializing_if = "Value::is_null")] result: Value, #[serde(default, skip_serializing_if = "Option::is_none")] error: Option<String> },
    Event { session: String, #[serde(flatten)] event: Event },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum Event {
    Record { #[serde(flatten)] record: Record },
    /// The log no longer has what comes after `after`: it starts at `from` (dropped for size).
    Gap { from: u64 },
    /// More of a tailed file (`Request::Tail`): whole lines, starting at byte `at` of it. `at` 0 after the file was
    /// written over: what Cue has is to be replaced.
    Tail { at: u64, data: String },
}

impl FromHost {
    pub fn ok(id: u64, result: Value) -> Self {
        FromHost::Response { id, ok: true, result, error: None }
    }

    pub fn err(id: u64, error: impl Into<String>) -> Self {
        FromHost::Response { id, ok: false, result: Value::Null, error: Some(error.into()) }
    }

    pub fn line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_request_reads_as_its_op_with_its_id() {
        let e: Envelope = serde_json::from_value(json!({ "id": 7, "op": "write", "session": "s", "line": "{}", "msg": "m1" })).unwrap();
        assert_eq!((e.id, e.req), (7, Request::Write { session: "s".into(), line: "{}".into(), msg: Some("m1".into()), text: None }));
    }

    #[test]
    fn a_record_event_and_a_response_read_back_as_themselves() {
        let ev = FromHost::Event { session: "s".into(), event: Event::Record { record: Record { seq: 3, what: What::Out("hi".into()) } } };
        assert_eq!(serde_json::from_str::<FromHost>(&ev.line()).unwrap(), ev);
        assert_eq!(serde_json::to_value(&ev).unwrap(), json!({ "session": "s", "ev": "record", "seq": 3, "out": "hi" }));
        let gone = FromHost::Event { session: "s".into(), event: Event::Record { record: Record { seq: 4, what: What::Exited(None) } } };
        assert_eq!(serde_json::from_str::<FromHost>(&gone.line()).unwrap(), gone);
        let r = FromHost::err(2, "no such session");
        assert_eq!(serde_json::from_str::<FromHost>(&r.line()).unwrap(), r);
    }
}
