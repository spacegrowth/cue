//! Every ITEM line the Desk lead writes is filed or answered, never dropped without a word (#1583): the same item said
//! again is answered with the one it is, a line in a form Cue doesn't read is refused, and a terminal lead's earlier
//! messages in its turn are read too.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use crate::testing::World;
use serde_json::json;

/// Lead `l` writes `text` as its turn's end: what Cue told it back since (each message).
fn says(w: &World, l: &str, text: &str) -> String {
    let before = sent_to(w, l).len();
    w.advance(1000);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[before..].join("\n---\n")
}

/// The items of `project`'s Desk with `title`.
fn titled(w: &World, project: &str, title: &str) -> usize {
    desk(w, project)["items"].as_array().unwrap().iter().filter(|i| i["title"] == title).count()
}

/// The same ITEM said again in a later reply lands on the item there already: the lead is told which one, and in
/// what state, rather than nothing. Said twice in one reply, the second is answered the same; a turn read again (it
/// grew) isn't answered for the item it filed itself.
#[test]
fn the_same_item_said_again_is_answered_with_the_one_it_is() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let told = says(&w, &l, "ITEM: bug | Footer jumps | you'll see: it stays put");
    assert!(!told.contains("already"), "a new item is filed, not answered: {told}");
    assert_eq!(titled(&w, &project, "Footer jumps"), 1);
    let id = super::desk::item(&desk(&w, &project), "Footer jumps")["id"].as_str().unwrap().to_string();
    // The same turn read again, grown: nothing more to say about the item it filed.
    let told = says(&w, &l, "ITEM: bug | Footer jumps | you'll see: it stays put\nMore on it later.");
    assert!(!told.contains("already"), "{told}");
    // A later reply says it again: the item it is, and that nothing new was filed.
    let told = says(&w, &l, "Filing the footer.\nITEM: bug | footer jumps");
    assert!(told.contains(&format!("ITEM: footer jumps is #{id} already (")) && told.contains("nothing new filed"), "{told}");
    assert_eq!(titled(&w, &project, "Footer jumps"), 1, "nothing new filed");
    // Twice in one reply: the second line is answered.
    let told = says(&w, &l, "ITEM: task | Header colour\nITEM: task | Header colour");
    let header = super::desk::item(&desk(&w, &project), "Header colour")["id"].as_str().unwrap().to_string();
    assert!(told.contains(&format!("ITEM: Header colour is #{header} already (")), "{told}");
    assert_eq!(titled(&w, &project, "Header colour"), 1);
}

/// The lead's rules and every Desk block say how a title said again is answered.
#[test]
fn the_lead_is_told_how_a_reused_title_is_answered() {
    assert!(crate::desk::lead_skills::whole().contains("ITEM: <title> is #<id> already (<state>); nothing new filed"));
    let block = crate::desk::hub::lead::fits::forms(&Default::default()).into_iter().map(|(_, l)| l).collect::<Vec<_>>().join("\n");
    assert!(block.contains("(one open already, or from the same message: none filed, Cue names it; in a code block or > quote: skipped)"), "{block}");
    assert!(crate::desk::lead_skills::whole().contains("A line written out in full inside one does nothing, and Cue answers \"Skipped this line\""));
}

/// An ITEM line in a form the Desk doesn't read (inline backticks, under a ## heading, a lower-case word) is refused
/// back to the lead, not passed over without a word.
#[test]
fn an_item_line_in_a_form_cue_skips_is_refused() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    for line in ["`ITEM: bug | Ticks lag`", "## ITEM: bug | Ticks lag", "Item: bug | Ticks lag", "### `ITEM: bug | Ticks lag`"] {
        let told = says(&w, &l, &format!("On it.\n{line}"));
        assert!(told.contains(&format!("Couldn't read this line, so it did nothing: {line}")), "{line}: {told}");
        assert_eq!(titled(&w, &project, "Ticks lag"), 0, "{line}");
    }
    // Prose that only starts like a Desk word isn't one.
    for line in ["Note: the build is slow today.", "Done: all three pass.", "Feature: dark mode looks good.", "`NOTE: #<id> | <words>` is how a note goes."] {
        let told = says(&w, &l, &format!("Update.\n{line}"));
        assert!(!told.contains("Couldn't read"), "{line}: {told}");
    }
}

/// An ITEM line written out in full inside a code block or a `>` quote files nothing, and the lead is told it was
/// skipped and how to write it (#1597). A form shown with its blanks there (an example) files nothing and isn't
/// answered; nor is a holder's line the lead quotes (DONE).
#[test]
fn an_item_line_in_a_code_block_or_quote_is_answered_not_filed() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    for (reply, line) in [
        ("Filing it:\n```\nITEM: bug | Ticks lag | you'll see: they keep up\n```", "ITEM: bug | Ticks lag | you'll see: they keep up"),
        ("Filing it:\n~~~text\nITEM: bug | Ticks lag\n~~~", "ITEM: bug | Ticks lag"),
        ("Filing it:\n> ITEM: bug | Ticks lag", "> ITEM: bug | Ticks lag"),
        ("Filing it:\n> > **ITEM:** task | Ticks lag", "> > **ITEM:** task | Ticks lag"),
    ] {
        let told = says(&w, &l, reply);
        assert!(told.contains(&format!("Skipped this line, so it did nothing: {line}\nIt's inside a code block or a > quote")), "{reply}: {told}");
        assert_eq!(titled(&w, &project, "Ticks lag"), 0, "{reply}");
    }
    // Examples on purpose: the form with its blanks, and a holder's line quoted.
    for reply in ["The form:\n```\nITEM: bug | <title> | you'll see: <…>\nROUTE: #<id> -> <session>\n```", "It said:\n> Fixed it.\n> DONE: #12"] {
        let told = says(&w, &l, reply);
        assert!(!told.contains("Skipped this line") && !told.contains("Couldn't read"), "{reply}: {told}");
    }
    // Out of the block, the same line files it.
    says(&w, &l, "Filing it:\nITEM: bug | Ticks lag");
    assert_eq!(titled(&w, &project, "Ticks lag"), 1);
}

/// `blocked_lines`: the lead's Desk lines in a code block or quote that read in full, as written there.
#[test]
fn blocked_lines_reads_fences_and_quotes() {
    let text = "```\nITEM: bug | A\nROUTE: #3 -> web\nITEM: bug | <title>\nDONE: #4\n```\nITEM: bug | Plain\n> ITEM: task | B\n> Item text\n>ROUTE: #5 -> new";
    assert_eq!(crate::desk::parse::blocked_lines(text), ["ITEM: bug | A", "ROUTE: #3 -> web", "> ITEM: task | B", ">ROUTE: #5 -> new"]);
}

/// What the reader skips, as `unread_lines` gives it back: backticks and #s around a Desk line, its word in any case.
#[test]
fn unread_lines_strips_marks_and_matches_any_case() {
    let unread = crate::desk::parse::unread_lines("`ITEM: bug | A`\n## ITEM: bug | B\nItem: bug | C\nnote: #12 | hi\nNote: the build is slow\nITEM: bug | Fine\n`NOTE: #<id> | <words>`\nroute: #3 -> web\n`ROUTE: #3 -> web`");
    assert_eq!(unread, ["`ITEM: bug | A`", "## ITEM: bug | B", "Item: bug | C", "note: #12 | hi", "`ROUTE: #3 -> web`"]);
}

/// A terminal lead's ITEM line in an earlier message of its turn (it went on working after it) is filed: its whole
/// turn is read, as a hosted lead's is.
#[test]
fn a_terminal_leads_item_in_an_earlier_message_is_filed() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("hello");
    a.stop("Hi.");
    let project = w.snapshot().session("a")["project"].as_str().unwrap().to_string();
    crate::ipc::desk_set_lead_with(w.hub(), &project, Some("a"), false).unwrap();
    w.settle();
    a.prompt("file the footer bug, then look at the logs");
    let part = |text: &str| json!({ "text": text, "hooked": false });
    a.stop_turn("Logs look clean.", json!([part("ITEM: bug | Footer jumps | you'll see: it stays put"), part("Now the logs."), part("Logs look clean.")]));
    w.settle();
    assert_eq!(titled(&w, &project, "Footer jumps"), 1, "{}", desk(&w, &project));
}
