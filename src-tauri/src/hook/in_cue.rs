//! Ask me before's check for a session on another machine, asked from inside Cue as the hook here would ask it.

use super::{guard_reply, wait_for_answer, Answer, RETRY_MS};
use serde_json::Value;

/// A checked call's message (`{"type": "guard", …}`) sent to Cue and its answer waited for: the PreToolUse output the
/// agent gets, or None to say nothing (leave the call to its own flow). For a machine's session
/// (machines/hooks/events.rs), whose hook on the machine prints it. Asked from inside Cue, so Cue is there: its socket
/// slow to answer (a busy Mac) is tried again, never read as no Cue, which would let the call through unchecked.
pub(crate) fn guard_answer(msg: &Value, harness: &str) -> Option<Value> {
    let mut tries = 0;
    loop {
        match wait_for_answer(msg) {
            Answer::Never if tries < 30 => {
                tries += 1;
                crate::clock::sleep_ms(RETRY_MS);
            }
            Answer::Never => return guard_reply(Answer::Lost, harness),
            a => return guard_reply(a, harness),
        }
    }
}
