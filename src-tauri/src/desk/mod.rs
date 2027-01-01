//! The Desk: each project's items (a bug, a feature, a task), who holds each one, what it waits on, and the
//! decisions made about them. Each project's Desk is run by a lead: a session you pick (or Cue starts) that keeps
//! the list. It writes lines Cue reads at its turn's end (parse.rs), and Cue tells it where things stand before each
//! message (`summary`). The hub keeps the store and does the sending (desk/hub/core/desk.rs, desk/hub/lead/run.rs); this module is
//! the data and the words.

pub(crate) mod across;
pub mod escalate;
pub mod feed;
pub(crate) mod found_words;
pub(crate) mod word_list;
pub(crate) mod hold_check;
pub(crate) mod lead_skills;
pub mod holds;
pub(crate) mod hub;
pub(crate) mod lands;
pub(crate) mod lands_plan;
#[cfg(test)]
mod lands_plan_tests;
pub(crate) mod ways;
pub(crate) mod look;
pub(crate) mod look_rows;
pub(crate) mod look_sessions;
#[cfg(test)]
mod look_tests;
pub(crate) mod model_pick;
pub(crate) mod machine_add;
pub(crate) mod machine_pref;
pub(crate) mod build_files;
pub(crate) mod settings_ask;
pub(crate) mod session_name;
pub(crate) mod plain;
pub(crate) mod one_way;
pub(crate) mod notify_ask;
pub(crate) mod notify_desk;
pub(crate) mod one_cause;
mod shell_words;
pub(crate) mod test_runs;
pub mod model;
pub mod model_said;
pub mod copies;
pub mod installer;
pub mod tell;
pub(crate) mod move_desk;
pub mod parse;
pub(crate) mod preview;
pub(crate) mod summary;
pub(crate) use preview::preview_words;
pub mod state;
pub(crate) mod unpark_said;

pub use installer::{InstallStatus, Installer};
pub use model::{first_error_lines, Act, BusyFile, CommitWait, Desk, DeskDecision, DeskItem, Finish, Landing, Ran, Holder, ItemTree, CopyOn, InRepo, KeptTree, OnMachine, RemoteWork, Lead, StartFull, Stint, Waiting};

/// `text` without the `<desk …>…</desk>` block a message to a lead starts with (lead/send.rs `desk_message`): the words
/// you sent it. `text` itself when it has none.
pub fn without_block(text: &str) -> &str {
    let t = text.trim_start();
    if !(t.starts_with("<desk ") || t.starts_with("<desk>")) {
        return text;
    }
    match t.find("\n</desk>") {
        Some(end) => t[end + "\n</desk>".len()..].trim_start(),
        None => text,
    }
}

/// `text` holds a `<desk …>…</desk>` block (one message to a lead, or several kept together, #627).
pub fn has_block(text: &str) -> bool {
    blocks(text).next().is_some()
}

/// Where each `<desk …>…</desk>` block in `text` is (from, to, the whitespace after it included): one at its start,
/// or after a blank line (where messages kept together join).
fn blocks(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut from = 0;
    std::iter::from_fn(move || {
        while from < text.len() {
            let at = text[from..].find("<desk").map(|i| from + i)?;
            let starts = text[..at].trim_end_matches([' ', '\t']).is_empty() || text[..at].ends_with("\n\n");
            let opens = text[at + 5..].starts_with([' ', '>']);
            match text[at..].find("\n</desk>").filter(|_| starts && opens) {
                Some(end) => {
                    let close = at + end + "\n</desk>".len();
                    let after = close + (text[close..].len() - text[close..].trim_start().len());
                    from = after;
                    return Some((at, after));
                }
                None => from = at + 5,
            }
        }
        None
    })
}

/// `text` with every `<desk …>…</desk>` block taken out and `block` (a summary made now) put first, once.
pub fn with_fresh_block(text: &str, block: &str) -> String {
    let mut rest = String::new();
    let mut last = 0;
    for (from, to) in blocks(text).collect::<Vec<_>>() {
        rest.push_str(&text[last..from]);
        last = to;
    }
    rest.push_str(&text[last..]);
    // Nothing changed since the lead's last block (#820): no block.
    if block.is_empty() {
        return rest.trim().to_string();
    }
    format!("{block}\n\n{}", rest.trim())
}

/// How Cue ends a session's words for its lead (TO LEAD, #474; desk/hub/turn/heard.rs to_lead_said), on an item or on none.
pub(crate) fn relay_words(name: &str, on: Option<(&str, &str)>, words: &str) -> String {
    match on {
        Some((id, title)) => format!("From {name} on #{id} ({title}):\n{words}\nAnswer it with NOTE: #{id} | <your words>."),
        None => format!("From {name}:\n{words}\n{RELAY_NO_ITEM}"),
    }
}
const RELAY_NO_ITEM: &str = "It holds no item here, so a NOTE can't reach it.";

/// Paragraph `p` is a session's words for its lead as `relay_words` made them.
pub(crate) fn is_relay(p: &str) -> bool {
    let lines: Vec<&str> = p.lines().collect();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else { return false };
    lines.len() >= 3
        && first.starts_with("From ")
        && first.ends_with(':')
        && (*last == RELAY_NO_ITEM || (last.starts_with("Answer it with NOTE: #") && last.ends_with(" | <your words>.")))
}

/// A message kept for a Desk lead (`text`, its Desk block first if any) taken apart (#831): (its block and your words,
/// the sessions' words for the lead that were kept with them). None when it holds no session's words, or nothing else.
pub fn relays_apart(text: &str) -> Option<(String, String)> {
    let words = without_block(text);
    let block = text[..text.len() - words.len()].trim_end();
    let (relays, mine): (Vec<&str>, Vec<&str>) = words.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).partition(|p| is_relay(p));
    if relays.is_empty() || mine.is_empty() {
        return None;
    }
    let mine = mine.join("\n\n");
    Some((if block.is_empty() { mine } else { format!("{block}\n\n{mine}") }, relays.join("\n\n")))
}

/// `text` (its Desk block first if any) is only sessions' words for the lead, none of yours.
pub fn only_relays(text: &str) -> bool {
    let mut ps = without_block(text).split("\n\n").map(str::trim).filter(|p| !p.is_empty()).peekable();
    ps.peek().is_some() && ps.all(is_relay)
}

/// Routing policy in every Desk summary, including for already-running leads.
pub(crate) const ROUTING_GUIDANCE: &str = concat!(
    "For independent work, prefer a suitable idle Desk session over a busy one. ",
    "When routing several items together, count a session you just assigned as busy. ",
    "Each idle route shows its size, whether its cache ran out, and the last items it did with their files: an item near those files goes to that session while its cache is warm, not -> new; give your reason for a new session by those same numbers. ",
    "If items would change the same files, sequence them with after: #<id>, even when another session is idle. ",
    "Chain several overlapping items, each after the one before; a session holds one item at a time, so items routed to a busy session queue for it.",
);

/// How a project's Desk lead works, its core (#1031): appended to the system prompt or sent inside the Desk block.
/// The lines for rarer situations are Cue's Desk skills (lead_skills.rs), which it opens when one comes up.
pub const LEAD_SKILL: &str = include_str!("lead_skills/core.md");

/// The number after the highest of `ids` that are plain numbers, and after `high` (the highest given before).
pub fn next_number<'a>(ids: impl Iterator<Item = &'a str>, high: u64) -> u64 {
    ids.filter_map(|id| id.parse::<u64>().ok()).fold(high, u64::max) + 1
}

/// What a holder writes next to its DONE for item `id` (#526, three steps since #668): what's shown to whoever checks
/// it, as steps someone who has never used the app can follow. It never says "the owner": the screen shows that phrase
/// as your name or "you" (owner.rs `on_screen`), and a send back's words must read the same on the item as in the session.
pub fn check_words(id: &str) -> String {
    format!(
        "With your DONE, on a line of its own, write what whoever checks it does, from what you actually built, as three \
         steps someone who has never used the app can follow: CHECK: #{id} | Where: <the screen, page or settings pane, by \
         the name it shows> | Do: <what to click or type there, with the button's real name> | Expect: <what they should \
         see happen>. Say what works now, not what the bug was (\"the header stays at the top as you scroll\", not \"fixed the \
         header jumping\"), in plain words: no code names and no words like branch, commit, worktree, hook, landing or copy. \
         When there's nothing anyone can try: CHECK: #{id} | Nothing to try: <why, e.g. a change nobody can see; tests show it works>."
    )
}

/// Desk and git words that mean nothing to whoever checks an item (#668), found as whole words in its check line.
const CHECK_JARGON: &[&str] = &["copy", "landing", "landed", "holder", "spec", "branch", "worktree", "commit", "committed", "hook", "the owner"];

/// What in check line `c` isn't plain (#668): the Desk words it uses, and whether it names code (backticks, a file, a
/// `path::name`, a snake_case or camelCase name). Empty when it's plain.
pub fn check_unplain(c: &crate::desk::model::Check) -> (Vec<&'static str>, bool) {
    let all = format!("{} {} {} {}", c.text, c.at, c.act, c.expect);
    let low = all.to_lowercase();
    let whole = |w: &str| low.match_indices(w).any(|(n, _)| {
        let before = low[..n].chars().next_back().map_or(true, |c| !c.is_alphanumeric());
        let after = low[n + w.len()..].chars().next().map_or(true, |c| !c.is_alphanumeric());
        before && after
    });
    let words = CHECK_JARGON.iter().copied().filter(|w| whole(w)).collect();
    let code = all.contains('`') || all.contains("::") || all.split(|c: char| c.is_whitespace() || "(),;\"'".contains(c)).any(|t| {
        let t = t.trim_end_matches(['.', ':', '!', '?']);
        let file = t.rsplit_once('.').is_some_and(|(a, ext)| !a.is_empty() && ["rs", "js", "mjs", "ts", "css", "html", "json", "swift", "py", "md", "toml"].contains(&ext));
        let snake = t.contains('_') && t.split('_').filter(|p| !p.is_empty()).count() > 1 && t.chars().all(|c| c.is_alphanumeric() || c == '_');
        // camelCase: a capital between small letters, past the second letter ("deskItemSide", not "eBay" or "macOS").
        let ch: Vec<char> = t.chars().collect();
        let camel = ch.first().is_some_and(|c| c.is_lowercase()) && ch.iter().all(|c| c.is_alphanumeric()) && (2..ch.len().saturating_sub(1)).any(|k| ch[k - 1].is_lowercase() && ch[k].is_uppercase() && ch[k + 1].is_lowercase());
        file || snake || camel
    });
    (words, code)
}

/// What Cue sends item `id`'s holder about its check line `c` once it's said DONE (#668): none given, a one-line Try
/// with no steps, or words that aren't plain; None when it's fine (three plain steps, or nothing to try and why).
pub fn check_back_words(id: &str, c: Option<&crate::desk::model::Check>) -> Option<String> {
    let fix = match c {
        None => "it has no check line".to_string(),
        Some(c) if c.kind == "try" && c.at.is_empty() => "it's one line, not the three steps".to_string(),
        Some(c) => {
            let (words, code) = check_unplain(c);
            let mut why = Vec::new();
            if !words.is_empty() {
                why.push(format!("it uses {} (Desk words someone checking won't know: say what they see on screen instead)", words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")));
            }
            if code {
                why.push("it names code (say the button, page or setting by the name the app shows)".to_string());
            }
            if why.is_empty() {
                return None;
            }
            why.join(", and ")
        }
    };
    Some(format!(
        "Your DONE for #{id} is in, but its check line needs another go: {fix}. Write it again on a line of its own (it \
         replaces the one before; nothing else to redo): CHECK: #{id} | Where: <the screen or page, by the name it shows> | \
         Do: <what to click or type> | Expect: <what they should see happen>, or CHECK: #{id} | Nothing to try: <why>. Plain \
         words someone who has never used the app can follow, saying what works now rather than what was wrong."
    ))
}

/// How the holder of item `id`, with the user to check, says it isn't done after all (#627).
pub fn not_done_words(id: &str) -> String {
    format!(
        "If there's more to do on it after all (the user wants more, or you found something left), say NOT DONE: #{id} | <what's \
         left> on a line of its own: Cue puts it back in progress (in line for a copy when none is free). Else it stays \
         with the user to check."
    )
}

/// Which tests a session runs while it works (#778; docs/desk-routing-rules.md, "Tests while you work"), in every item's
/// brief: as its Desk's Tests setting says (#780, desk/lands.rs: "all", "changed", "changed_full").
pub fn tests_rule(tests: &str) -> &'static str {
    match tests {
        "none" => "Tests: don't run any tests for this item; Cue stops a test command on this Desk.",
        "changed" => "Tests: run only the tests for the files you changed and for code that uses them, never the full suite.",
        "changed_full" => "Tests: while you work, run only the tests for the files you changed and for code that uses them. \
Run the full suite once, just before your DONE: your work lands from there.",
        _ => "Tests: run the tests for what you change as you work, and the full suite before you say done.",
    }
}

/// How a session runs shell commands, in every item's brief (#1272): each part of a chain is checked against the
/// project's allowed commands (.claude/settings.json) on its own, so a chain with one unlisted part, a NAME=… variable,
/// a heredoc or a redirect into a file stops on an Allow prompt; one plain command or a project script runs without one.
pub const COMMANDS_RULE: &str = "Commands: run one plain command at a time, and the project's own scripts, rather than chains \
(&&, ;), NAME=… variables, heredocs or > into a file; edit files with the Edit tool, not sed -i. Those run without an Allow \
prompt; only deletes, pushes and releases should ask.";

/// Whose word wins in a session's own chat, in every item's brief (#2069): the owner's, typed there, over the lead's,
/// which may have been written without seeing them.
pub const OWNER_WINS: &str = "While the owner is talking to you, the Desk lead writes to you only when it can't wait, and the \
owner's words in your own chat win over the lead's: the lead may not have seen them yet. When a message from the lead differs from what the owner told you, do what the owner said, and tell the lead in one line \
(TO LEAD: …) what they said and that you're following it.";

/// How a holder asks you to pick, and reports a pick you type in its chat (#864), in item `id`'s brief.
fn pick_words(id: &str) -> String {
    format!(
        "\nWhen you ask the owner to pick between options, say what follows each, a line apiece: IF PICKED: #{} | <option, \
         or any> | <bug|feature|task> | <title> | you'll see: <…> | done when: <…> | by: <me, new, or a session's name>. \
         A pick closes #{0}, and Cue files and routes what follows it. \
         Say too, in one plain sentence, what is being decided, then what each option means, one line each (\"A: compact rows\"), \
         and give the DESIGNS: #{0} <link> line or a link to the page that shows them: the owner can't pick from a bare \
         \"A, B or C?\". A pick with neither words on each option nor a link is held back from the owner, and Cue asks you for them. \
         When the owner answers in their own words instead (\"B might be best\", \"go with C\", \"C, but add search\"), that's \
         their pick: say PICKED: #{0} | <option> | add: <anything more they asked for, or leave this part out> on a line of \
         its own, and Cue does what that option's Pick button does. If you can't tell which option they mean (\"B or C?\"), \
         ask them; never guess.",
        id
    )
}

/// Words only item `id`'s brief (`handed_words`) has, so a brief can be found among what goes out (#1429).
pub(crate) fn brief_marker(id: &str) -> String {
    format!("Fixes and next steps for it stay in #{id}:")
}

/// Where `it`'s brief says it works: its copy here, if it has one of its own. Worked on another machine (#1429), its
/// copy here (`remote-<id>`) only holds what was fetched from there to land, never its holder's folder: its folder and
/// branch there are added as the brief goes (remote_item.rs `desk_remote_starts`), once its holder is known to be there.
fn own_copy_words(it: &DeskItem, tests: &str) -> String {
    match it.tree.as_ref().filter(|t| !crate::desk::hub::landing::remote_item::is_remote_copy(t, &it.id)) {
        Some(t) => format!("\n{}", crate::hub::tree_line(t, tests)),
        None => String::new(),
    }
}

/// What the session holding `it` is told when it's handed the item. `rule`: its Desk's Ask me before line
/// (one_way::ask_first; "" when nothing's set), so every session that works on the Desk has it.
pub fn handed_words(it: &DeskItem, why: &str, rule: &str) -> String {
    let mut out = format!("Desk item #{}{}: {}{}", it.id, kind_words(it), it.title, summary::about_line(it));
    if !it.see.trim().is_empty() {
        out.push_str(&format!("\nYou'll see: {}", it.see.trim()));
    }
    if !it.done_when.trim().is_empty() {
        out.push_str(&format!("\nDone when: {}", it.done_when.trim()));
    }
    out.push_str(&asked_words(it));
    // Built from your pick (#917): where it came from, always, so its chat opens with it (ui/desk/lead.js
    // deskFromPickChat), even when the lead filed it with its own why.
    let picked_line = !it.builds.is_empty() && !it.from_pick.is_empty() && !it.why.trim().starts_with("You picked option ");
    if picked_line {
        out.push_str(&format!("\nYou picked option {} on #{}.", it.from_pick, it.builds));
    }
    if !it.builds.is_empty() && !it.why.trim().is_empty() {
        out.push_str(&format!("\n{}", it.why.trim()));
    }
    if !why.trim().is_empty() {
        out.push_str(&format!("\nWhy you: {}", why.trim()));
    }
    out.push_str(&format!(
        "\n{1} do them, or say them in your reply; don't add new items for them. \
         Add one only for something truly separate, with why in one line: \
         ITEM: <bug|feature|task> | <title> | you'll see: <…> | done when: <…> | why: <how it's separate from #{0}>\n{2}",
        it.id,
        brief_marker(&it.id), summary::plan_words(&it.id)
    ));
    out.push_str(
        "\nWrite DECIDED: only for a product choice the owner may want to undo (how it looks or behaves, what's left out, a \
         trade-off); how you worked (copies, branches, tests, files, reviews, canvas pages) goes as DECIDED (minor):. Say each \
         one once, not again in later replies.",
    );
    out.push_str(&format!("\nIf you put its designs on a canvas, or move them, say DESIGNS: #{} <canvas link> on a line of its own.", it.id));
    // Open preview on its page (#1484, desk/preview.rs): the port its app answers on, wherever the session runs.
    out.push_str(&format!("\n{}", preview_words(&it.id)));
    out.push_str(&pick_words(&it.id));
    // Its Desk's Tests setting (#780): config is held in memory, so this never reads a file under the store's lock.
    let tests = it.tree.as_ref().map_or_else(|| crate::desk::lands::tests_of(&it.project, "", false), |t| crate::desk::lands::tests_of(&it.project, &t.repo, t.card_tests));
    out.push_str(&format!("\n{}", tests_rule(tests)));
    out.push_str(&format!("\n{COMMANDS_RULE}"));
    out.push_str(&format!("\nSay DONE: #{} on a line of its own when it's done.", it.id));
    out.push_str(&format!("\n{}", check_words(&it.id)));
    out.push_str("\nTo ask the owner something (a pick, a yes or no, something only they can tell you), end your reply with that question as its last line, ending in \"?\". Waiting on them without a question, say so on that last line in plain words (\"Waiting for your go-ahead to delete the old files.\"): Cue shows the item as waiting on them with it. A last line that asks nothing reads as stopped.");
    // The owner's words in its chat win over the lead's (#2069): the lead may not have seen them yet.
    out.push_str(&format!("\n{OWNER_WINS}"));
    out.push_str(&own_copy_words(it, tests));
    if !rule.is_empty() {
        out.push_str(&format!("\n{}", rule.trim_start_matches("- ")));
    }
    // Your name (owner.rs), so what it writes about you uses it.
    let told = crate::owner::told_line();
    if !told.is_empty() {
        out.push_str(&format!("\n{}", told.trim_end()));
    }
    match &it.holder {
        Some(h) if h.kind == "crew" => format!("For your teammate {}: {out}", h.name),
        _ => out,
    }
}

/// What a lead is told of a new item it hasn't routed yet (added by you, or by a session's ITEM: line): one line.
/// What it's to do with them is said once per message (`new_items_tail`).
pub fn new_item_words(it: &DeskItem) -> String {
    let mut out = format!("New item #{}{}: {}", it.id, kind_words(it), it.title);
    if !it.see.trim().is_empty() {
        out.push_str(&format!(" | you'll see: {}", it.see.trim()));
    }
    if !it.done_when.trim().is_empty() {
        out.push_str(&format!(" | done when: {}", it.done_when.trim()));
    }
    if !it.summary.about.trim().is_empty() {
        // One part of the row (ui/desk/lead_lines.js deskNewCard splits on " | "): a bar in it kept from splitting it.
        out.push_str(&format!(" | about: {}", it.summary.about.trim().replace(" | ", " / ")));
    }
    if !it.images.is_empty() {
        out.push_str(&format!(" | pictures: {}", pictures(it)));
    }
    if it.from != "you" && !it.from.is_empty() {
        out.push_str(&format!(" | from {}", it.from));
    }
    if !it.builds.is_empty() {
        out.push_str(&format!(" | {}", it.why.trim()));
    } else if !it.why.trim().is_empty() {
        out.push_str(&format!(" | why separate: {}", it.why.trim()));
    }
    if !it.split_from.is_empty() {
        out.push_str(&format!(" | split from #{}", it.split_from));
    }
    // Said in the row itself: the lead hears of a new item in the feed, not in the Desk's summary.
    if it.kind.is_empty() {
        out.push_str(" | no kind yet");
    }
    out
}

/// What the lead is to do with new items `items` (those in one message), said once after them: SPLIT/TITLE, SEE,
/// and route them now.
pub fn new_items_tail(items: &[&DeskItem]) -> String {
    let mut out = String::new();
    if items.iter().any(|i| i.from == "you" && i.words.is_empty() && i.split_from.is_empty()) {
        out.push_str("If one of the owner's items holds two separate problems, SPLIT it first (Cue tells you the new numbers); if its title isn't short and plain, TITLE it. ");
    }
    if items.iter().any(|i| i.see.trim().is_empty() || i.done_when.trim().is_empty()) {
        out.push_str("Give one missing its two lines both first: SEE: #<id> | <what the owner sees when it's done> | done when: <the check>. ");
    }
    if items.iter().any(|i| i.summary.about.trim().is_empty()) {
        out.push_str(&format!("{} ", summary::ABOUT_ASK));
    }
    out.push_str(if items.len() == 1 { "Route it now: ROUTE it to a session, or -> new." } else { "Route each now: ROUTE it to a session, or -> new." });
    if items.iter().any(|i| i.kind.is_empty()) {
        out.push_str(" Say what one without a kind is in its ROUTE line: | kind: bug, feature or task.");
    }
    out
}

/// The line ipc `desk_item_act` (and the add-on) puts your pictures in, after your words on an item's page.
pub const YOUR_PICTURES: &str = "\nPictures with it (open each to see it): ";
/// The line those pictures go in on the Desk's message to a session (send-back, note, question): taken off as the
/// Desk sends it (`as_sent`), and the pictures sent as pictures, as a session's own chat sends them (#541).
const SENT_PICTURES: &str = "Pictures you attached: ";

/// Your words from an item's page (`YOUR_PICTURES` and on left out), and the pictures' paths.
pub fn your_words(text: &str) -> (&str, Vec<String>) {
    match text.split_once("\nPictures with it") {
        Some((words, pics)) => (words, backticked(pics)),
        None => (text, vec![]),
    }
}

/// Your words from an item's page as the Desk's message carries them: the words, then the pictures on their own line.
pub fn with_your_pictures(text: &str) -> String {
    let (words, pics) = your_words(text);
    if pics.is_empty() {
        return words.trim().to_string();
    }
    format!("{}\n{SENT_PICTURES}{}", words.trim(), pics.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(" "))
}

/// A Desk message as it's sent: its pictures line taken off, and those pictures, to send as pictures.
pub fn as_sent(message: &str) -> (String, Vec<crate::uploads::Saved>) {
    let mut pics = vec![];
    let words: Vec<&str> = message
        .split('\n')
        .filter(|l| match l.strip_prefix(SENT_PICTURES) {
            Some(rest) => {
                pics.extend(backticked(rest));
                false
            }
            None => true,
        })
        .collect();
    let saved = pics.into_iter().map(|p| crate::uploads::Saved { mime: crate::uploads::upload_mime(&p).into(), path: p }).collect();
    (words.join("\n"), saved)
}

/// The paths written in backticks in `text`.
fn backticked(text: &str) -> Vec<String> {
    text.split('`').skip(1).step_by(2).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// An item's pictures, each path in backticks (the window shows a path written so as the picture).
fn pictures(it: &DeskItem) -> String {
    it.images.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(" ")
}

/// The line over your message an item was filed from, in its brief (#1634; ui/desk/lead.js deskHandHtml reads it).
pub const FILED_FROM: &str = "Filed from the owner's message:";

/// What `it`'s brief says of what you asked (#1634): your message it was filed from, whole, each line quoted; then its
/// pictures and the item's own, each once, on the line `as_sent` takes off to send them as pictures, not only as paths.
fn asked_words(it: &DeskItem) -> String {
    let mut out = String::new();
    if let Some(m) = it.filed_from.as_ref().filter(|m| !m.text.trim().is_empty()) {
        out.push_str(&format!("\n{FILED_FROM}\n{}", m.text.trim().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n")));
    }
    let mut pics = it.images.clone();
    for p in it.filed_from.iter().flat_map(|m| &m.images) {
        if !pics.contains(p) {
            pics.push(p.clone());
        }
    }
    if !pics.is_empty() {
        out.push_str(&format!("\n{SENT_PICTURES}{}", pics.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(" ")));
    }
    out
}

/// " (bug)" for an item's kind, "" for one with none yet.
pub fn kind_words(it: &DeskItem) -> String {
    if it.kind.is_empty() { String::new() } else { format!(" ({})", it.kind) }
}

/// A decision's undo, in the words its decider is sent (as crew_log's `go_back_words` for a lead's own call).
pub fn undo_words(d: &DeskDecision) -> String {
    undo_words_with(d, "")
}

/// `undo_words`, with the user's new `answer` (when given) as the way to take instead.
pub fn undo_words_with(d: &DeskDecision, answer: &str) -> String {
    let what = d.text.trim().trim_end_matches('.');
    let why = if d.why.trim().is_empty() { String::new() } else { format!(" (your reason: {})", d.why.trim().trim_end_matches('.')) };
    let about = d.item_id.as_deref().map(|id| format!(" on #{id}")).unwrap_or_default();
    let answer = answer.trim();
    if !answer.is_empty() {
        return format!("Go back on your call{about}: you decided {what}{why}. The user's answer instead: {answer}. Undo it and do that, then carry on; say what that changes.");
    }
    format!("Go back on your call{about}: you decided {what}{why}. Undo it and take the other way, then carry on; say what that changes.")
}
