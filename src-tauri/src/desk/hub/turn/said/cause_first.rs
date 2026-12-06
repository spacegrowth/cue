//! An item filed from a loop's problem starts as "find the cause" (#1403): a tester saw a fault, nobody has made it
//! happen on purpose yet, so its first step is the cause, not a fix.

/// What an item's done-when starts with while its cause isn't known.
pub(super) const CAUSE_DONE: &str = "the fault is made to happen on purpose and its cause is shown";

/// `title` as a "find the cause" item's: "Find why <it>", unless it says so already ("Find why …", "Find the cause …").
pub(super) fn title(title: &str) -> String {
    let t = title.trim().trim_end_matches('.').trim();
    let low = t.to_ascii_lowercase();
    if low.starts_with("find why") || low.starts_with("find the cause") || low.starts_with("why ") {
        return t.to_string();
    }
    // "Export fails" → "export fails"; a word in capitals ("UI", "API") or a name with one inside ("macOS") stays.
    let mut words = t.splitn(2, ' ');
    let first = words.next().unwrap_or("");
    let rest = words.next().map(|r| format!(" {r}")).unwrap_or_default();
    let keep = first.chars().skip(1).any(|c| c.is_uppercase());
    let first = if keep { first.to_string() } else { first.chars().enumerate().map(|(i, c)| if i == 0 { c.to_lowercase().next().unwrap_or(c) } else { c }).collect() };
    format!("Find why {first}{rest}")
}

/// `done_when` as a "find the cause" item's: the cause first; what the lead said done is comes after it, as the fix.
pub(super) fn done_when(done_when: &str) -> String {
    let d = done_when.trim();
    if d.is_empty() || d.to_ascii_lowercase().contains("cause") {
        return if d.is_empty() { CAUSE_DONE.to_string() } else { d.to_string() };
    }
    format!("{CAUSE_DONE}; then the fix: {d}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_items_title_and_done_when_start_from_the_cause() {
        assert_eq!(title("Export button does nothing."), "Find why export button does nothing");
        assert_eq!(title("UI freezes on send"), "Find why UI freezes on send");
        assert_eq!(title("macOS sleep stops a send"), "Find why macOS sleep stops a send");
        assert_eq!(title("Find why login 500s"), "Find why login 500s");
        assert_eq!(title("find the cause of the slow board"), "find the cause of the slow board");
        assert_eq!(done_when(""), CAUSE_DONE);
        assert_eq!(done_when("export test passes"), format!("{CAUSE_DONE}; then the fix: export test passes"));
        assert_eq!(done_when("its cause is shown by a test"), "its cause is shown by a test");
    }
}
