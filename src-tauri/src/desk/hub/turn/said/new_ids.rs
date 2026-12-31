//! What "#new" means in a lead's lines (#1397; said.rs reads a turn's lines): the reply's last ITEM, in every line
//! that names an item, decided here once.

use super::*;

/// Lead line `line` with each item it names as `#new` made the reply's last ITEM (`last_new`, #1397): the one place
/// that says what #new means, for every line. Err, what the lead is told: a #new with no ITEM line before it.
pub(super) fn with_new(mut line: Line, last_new: Option<&str>) -> Result<Line, String> {
    let word = line_word(&line);
    for id in named_ids(&mut line) {
        if id.eq_ignore_ascii_case("new") {
            let Some(n) = last_new else {
                return Err(format!("Refused: {word} #new has no ITEM line before it in this reply. You can add the ITEM: line first, or name the item by its number."));
            };
            *id = n.to_string();
        }
    }
    Ok(line)
}

/// An item named on a lead's line: `#new` is the reply's last ITEM (`last_new`), else its number from now.
pub(super) fn new_or_canon(st: &Store, id: &str, last_new: Option<&str>) -> String {
    match last_new.filter(|_| id == "new") {
        Some(n) => n.to_string(),
        None => st.desk.canon(id),
    }
}

/// The items lead line `line` names, as written: those `with_new` resolves. A ROUTE's `-> new` is where it goes, not
/// an item, so it isn't one of them.
fn named_ids(line: &mut Line) -> Vec<&mut String> {
    match line {
        Line::Route { id, after, .. } => std::iter::once(id).chain(after.as_mut()).collect(),
        Line::Ask { item, .. } => item.as_mut().into_iter().collect(),
        Line::Feature { id, pieces, .. } => id.as_mut().into_iter().chain(pieces.iter_mut()).collect(),
        Line::Done { ids } | Line::Show { ids, .. } => ids.iter_mut().collect(),
        Line::Cut { id, on, .. } => vec![id, on],
        Line::Merge { id, into, .. } => vec![id, into],
        Line::See { id, .. } | Line::About { id, .. } | Line::Title { id, .. } | Line::Split { id, .. } | Line::Note { id, .. } | Line::Unstick { id, .. } | Line::Answer { id, .. }
        | Line::Pass { id, .. } | Line::Way { id, .. } | Line::Copy { id, .. } | Line::Hold { id, .. } | Line::Unhold { id } | Line::Move { id, .. } | Line::RunAgain { id } | Line::Stop { id } | Line::PutBack { id, .. } => vec![id],
        _ => Vec::new(),
    }
}

/// The word lead line `line` starts with, as the lead wrote it: what its answer quotes.
fn line_word(line: &Line) -> &'static str {
    match line {
        Line::Route { .. } => "ROUTE",
        Line::Ask { .. } => "ASK",
        Line::Feature { .. } => "FEATURE",
        Line::Done { .. } => "DONE",
        Line::Show { .. } => "SHOW",
        Line::Cut { .. } => "CUT",
        Line::Merge { .. } => "MERGE",
        Line::See { .. } => "SEE",
        Line::About { .. } => "ABOUT",
        Line::Title { .. } => "TITLE",
        Line::Split { .. } => "SPLIT",
        Line::Note { .. } => "NOTE",
        Line::Answer { .. } => "ANSWER",
        Line::Pass { .. } => "PASS",
        Line::Way { .. } => "WAY",
        Line::Copy { .. } => "COPY",
        Line::Hold { .. } => "HOLD",
        Line::Unhold { .. } => "UNHOLD",
        Line::Move { .. } => "MOVE",
        Line::RunAgain { .. } => "RUN AGAIN",
        Line::Stop { .. } => "STOP",
        Line::PutBack { .. } => "PUT BACK",
        Line::Unstick { what, .. } => match what.as_str() {
            "close" => "CLOSE",
            "looks_right" => "LOOKS RIGHT",
            "take_copy" => "TAKE COPY",
            "land_first" => "LAND FIRST",
            "land" => "LAND",
            "copy_first" => "COPY FIRST",
            "pause" => "PAUSE",
            "resume" => "RESUME",
            "hold" => "PARK",
            "unpark" => "UNPARK",
            "drop" => "DROP",
            _ => "START",
        },
        _ => "That line",
    }
}
