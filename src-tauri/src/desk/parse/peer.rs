//! A session's lines to the session of a related item (#1824, desk/hub/turn/peer.rs): `ASK ITEM: #<id> | <question>`,
//! `REPLY ITEM: #<id> | <words>` (a last `| done` ends the thread) and `CHOICE: #<id> | <question for the user>`.

use super::{id_of, Line};

/// One of the three lines (`word`: what's before its colon), read from what follows it.
pub(super) fn peer_line(word: &str, body: &str) -> Option<Line> {
    let (head, rest) = body.split_once('|')?;
    let head = head.trim().trim_matches(['`', '*']);
    if !head.starts_with('#') || head.contains(' ') {
        return None;
    }
    let id = id_of(head)?;
    let rest = rest.trim();
    match word {
        "ASK ITEM" => (!rest.is_empty()).then(|| Line::PeerAsk { id, text: rest.to_string() }),
        "CHOICE" => (!rest.is_empty()).then(|| Line::PeerChoice { id, text: rest.to_string() }),
        "REPLY ITEM" => {
            let (text, done) = match rest.rsplit_once('|') {
                Some((t, d)) if d.trim().trim_end_matches('.').eq_ignore_ascii_case("done") => (t.trim(), true),
                _ if rest.trim_end_matches('.').eq_ignore_ascii_case("done") => ("", true),
                _ => (rest, false),
            };
            (done || !text.is_empty()).then(|| Line::PeerReply { id, text: text.to_string(), done })
        }
        _ => None,
    }
}
