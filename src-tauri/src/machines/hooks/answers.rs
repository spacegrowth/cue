//! Cue's answers to the questions a machine's hook waits on (a permission, a step Ask me before checks): each sent
//! until the hook there has it (#2079). An answer is an ssh trip of its own, and one that failed was once dropped
//! without a word: the shared connection full (10 trips at once), ssh opened a new one, the busy machine took 16 s to
//! greet it, ssh gave up at 8, and the hook waited for good on a step Cue had let through.
//!
//! A question is known by its id and code until long after it's answered, so one the hook puts back (the line dropped
//! while the watcher was handing it over, scripts.rs) is never asked twice: still waiting on you, it goes on waiting;
//! answered, the same answer goes again.

use super::events::{answer_file, log_line, not_delivered};
use crate::machines::{self, Machine};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Where a question is.
enum At {
    /// Being judged, or waiting on you.
    Deciding,
    /// Its answer on the way since then.
    Sending(Instant),
    /// There, as far as Cue can tell: the answer, and when it got there.
    Sent(String, Instant),
}

struct Asked {
    sid: String,
    at: At,
}

/// Every question a machine asked lately, by its machine, id and code.
fn asked() -> &'static Mutex<HashMap<String, Asked>> {
    static A: OnceLock<Mutex<HashMap<String, Asked>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

/// A sent answer is kept this long, for a hook that asks again.
const KEPT: Duration = Duration::from_secs(3600);
/// An answer not there after this long is said on its session.
const LATE: Duration = Duration::from_secs(5);
/// The hook there gives up after this long without hearing from Cue (scripts.rs `quiet`).
const HOOK_WAITS: Duration = Duration::from_secs(600);
/// The agents end a hook themselves after a day (config.rs).
const AGENT_WAITS: Duration = Duration::from_secs(86_400);

/// One question from a machine's hook.
#[derive(Clone)]
pub(super) struct Question {
    pub m: Machine,
    pub id: String,
    pub nonce: String,
    pub sid: String,
    /// The message Cue's socket got for it.
    pub msg: Value,
}

impl Question {
    fn key(&self) -> String {
        format!("{} {} {}", self.m.name, self.id, self.nonce)
    }

    fn guard(&self) -> bool {
        self.msg["type"] == "guard"
    }

    fn log(&self, what: &str) {
        log_line(&self.m.name, &format!("answer {} {}: {what}", self.id, self.sid));
    }

    fn set(&self, at: At) {
        crate::locking::lock(asked(), "machine questions").insert(self.key(), Asked { sid: self.sid.clone(), at });
    }

    /// Take the question: a new one is answered with what `decide` says (a thread of its own, it may wait on you for
    /// hours) and the answer sent. One Cue has already isn't decided again.
    pub(super) fn take(self, decide: impl FnOnce() -> String + Send + 'static) {
        let again = {
            let mut all = crate::locking::lock(asked(), "machine questions");
            all.retain(|_, a| !matches!(&a.at, At::Sent(_, when) if when.elapsed() > KEPT));
            match all.get(&self.key()).map(|a| &a.at) {
                None => {
                    all.insert(self.key(), Asked { sid: self.sid.clone(), at: At::Deciding });
                    None
                }
                Some(At::Sent(answer, _)) => Some(Some(answer.clone())),
                Some(_) => Some(None),
            }
        };
        match again {
            None => drop(std::thread::spawn(move || {
                let answer = decide();
                self.send(answer, false);
            })),
            Some(Some(answer)) => {
                self.log("asked again: the same answer goes again");
                drop(std::thread::spawn(move || self.send(answer, true)));
            }
            Some(None) => self.log("asked again: its answer is still to come"),
        }
    }

    /// Send `answer` until it's there: soon again at first, then once a minute, for as long as the agent there could
    /// still wait. `again`: it was sent before, so the hook may have it.
    fn send(&self, answer: String, again: bool) {
        let began = Instant::now();
        self.set(At::Sending(began));
        let mut m = self.m.clone();
        let mut tries = 0u32;
        loop {
            tries += 1;
            let failed = match self.trip(&m, &answer, again || tries > 1) {
                Ok(got) => {
                    self.set(At::Sent(answer.clone(), Instant::now()));
                    let how = match got {
                        Got::There => "sent",
                        Got::Lost => "sent, never taken",
                        Got::Gone => "not waited on any more",
                    };
                    self.log(&format!("{} {how} in {} ms, try {tries}", said(&answer), began.elapsed().as_millis()));
                    self.landed(&answer, got, began.elapsed());
                    return;
                }
                Err(e) => e,
            };
            self.log(&format!("{} NOT sent, try {tries}: {}", said(&answer), if failed.is_empty() { "ssh failed" } else { &failed }));
            let pause = if began.elapsed() < HOOK_WAITS { Duration::from_secs(1 << (tries - 1).min(2)) } else { Duration::from_secs(60) };
            crate::reach::pause(pause);
            // The machine as it's added now; removed, there's nobody to tell.
            let now = machines::get(&self.m.name).filter(|_| began.elapsed() < AGENT_WAITS);
            let Some(now) = now else {
                crate::locking::lock(asked(), "machine questions").remove(&self.key());
                return self.log("given up: the machine was removed, or a day went by");
            };
            m = now;
        }
    }

    /// One trip with the answer (`answer_trip`): Ok(Got) when it's there for the hook, Ok(Lost) when nobody took it,
    /// Ok(Gone) when the hook doesn't wait any more.
    fn trip(&self, m: &Machine, answer: &str, later: bool) -> Result<Got, String> {
        let script = answer_trip(&self.id, later, !answer.is_empty());
        machines::run_answer(&m.host, &script, &answer_file(&self.nonce, answer)).map(|o| match o.trim() {
            "gone" => Got::Gone,
            "lost" => Got::Lost,
            _ => Got::There,
        })
    }

    /// The hook takes an answer within a fifth of a second. Still there after a few and nobody waiting: the hook had
    /// left (Cue was out of reach too long), so the agent never got it and is asking in its terminal: Cue says so,
    /// instead of showing it at work on an answer it never had. A checked call the hook stopped waiting on was
    /// stopped there (it never runs unasked): nothing to say.
    fn landed(&self, answer: &str, got: Got, took: Duration) {
        if answer.is_empty() {
            return;
        }
        let lost = match got {
            Got::Lost => true,
            Got::There => false,
            Got::Gone => took >= HOOK_WAITS,
        };
        if lost && !self.guard() {
            not_delivered(self.msg.clone());
        }
    }
}

/// What one trip with an answer found there.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Got {
    /// Taken by the hook, or left for one that still waits.
    There,
    /// Left a few seconds and nobody took it: taken back.
    Lost,
    /// Not written: the hook had stopped waiting (a later trip only).
    Gone,
}

/// The one trip that leaves answer `id` for the hook (the file on its input) and, when `wait` (an answer that says
/// something), waits there for the hook to take it: still there after 4 s (8 looks) with no hook waiting on it (its
/// mark, out/<id>.json.took, scripts.rs), it's taken back and the trip says "lost" (#1441). On the machine, not a trip
/// a look: each trip starts processes at both ends, and on a busy machine the eight an answer took outlasted the wait
/// itself. Taken back by a rename, so an answer the hook takes at the last moment is never also called lost; a trip
/// that fails (the line dropped) says nothing, so there's no false alarm. `later`: asked only on a later trip, whether
/// the hook still waits ("gone" when not): the one before may have got there with ssh failing after it, and the file
/// would lie there with nobody to take it.
pub(super) fn answer_trip(id: &str, later: bool, wait: bool) -> String {
    let f = format!(r#""$HOME/.cue/out/{id}.json"#);
    let gone = if later { format!(r#"[ -e {f}.took" ] || {{ cat >/dev/null; echo gone; exit 0; }}; "#) } else { String::new() };
    let write = format!(r#"{gone}umask 077; cat >{f}.new" && mv {f}.new" {f}" || exit 1"#);
    if !wait {
        return write;
    }
    format!(
        r#"{write}; n=0; while [ -e {f}" ] && [ ! -e {f}.took" ] && [ $n -lt 8 ]; do sleep 0.5 2>/dev/null || sleep 1; n=$((n+1)); done; if [ ! -e {f}.took" ] && mv {f}" {f}.lost" 2>/dev/null; then rm -f {f}.lost"; echo lost; fi"#
    )
}

/// Whether session `sid` waits on an answer Cue has given and can't get to its machine, for a few seconds now.
pub(crate) fn late(sid: &str) -> bool {
    crate::locking::lock(asked(), "machine questions").values().any(|a| a.sid == sid && matches!(a.at, At::Sending(since) if since.elapsed() >= LATE))
}

/// An answer in a word, for the log: never the command, or your words.
fn said(answer: &str) -> &'static str {
    let v: Value = serde_json::from_str(answer).unwrap_or_default();
    let o = &v["hookSpecificOutput"];
    match o["permissionDecision"].as_str().or_else(|| o["decision"]["behavior"].as_str()) {
        Some("allow") => "allow",
        Some("deny") => "deny",
        Some(_) => "other",
        None => "nothing to say",
    }
}
