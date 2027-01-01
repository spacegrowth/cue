//! The one set of words for every Desk setting (#1335, desk/lands.rs): each part's name and question, each choice's
//! label and help, kept once here. Settings, the lead and the Desk's header all read them.

/// One choice of a part: its key in config, its label (the words on its button in Settings, in the lead's lines and
/// in what the lead proposes), its help under the row while it's picked (short; "" for none), what it means in full,
/// and whether Cue can do it.
pub struct Choice {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub hint: &'static str,
    pub ready: bool,
}

/// One part of the setting: its key, its name (as the lead and a proposed change say it), its question (as
/// Settings asks it), its choices in the order Settings shows them.
pub struct Part {
    pub key: &'static str,
    pub label: &'static str,
    pub ask: &'static str,
    pub choices: &'static [Choice],
}

const fn c(key: &'static str, label: &'static str, help: &'static str, hint: &'static str) -> Choice {
    Choice { key, label, help, hint, ready: true }
}

/// The parts with choices (items at once is a number: `AT_ONCE`): the one set of words for every setting (#1335).
/// Settings draws its rows from these (`desk_view`'s parts, ui/lands.js), the lead reads and proposes with them
/// (desk/lands_lead.rs), and the Desk's header names its choices by them (`short`). The UI harness's fake keeps a
/// copy that a test holds to this one (tests/ui/fakes/settings.js).
pub const PARTS: &[Part] = &[
    Part {
        key: "where",
        label: "Where an item works",
        ask: "Each item works in",
        choices: &[
            c("shared", "Shared folder", "The project's own folder. The Desk commits only the item's own files.", "Every session works in the project's own folder. The Desk commits only the item's own files."),
            c("copy", "Own copy", "Its own copy of the project, cut from main when it starts.", "Each item gets its own copy of the project, cut from main when it starts. Cue makes it and removes it once the item is on main."),
            c("branch", "A branch", "Its own branch in the project's folder, one item at a time.", "Each item works on its own branch in the project's own folder, one item at a time. Cue makes the branch when the item starts and removes it once the item is on main."),
        ],
    },
    Part {
        key: "how",
        label: "How it gets onto main",
        ask: "How does it get onto main?",
        choices: &[
            c("squash", "One commit", "One commit, named after the item.", "The Desk puts each item on main as one commit, named after the item. One at a time."),
            c("merge", "A merge", "A merge commit, the item's commits under it.", "The Desk puts each item on main as a merge commit, named after the item, with the item's own commits kept under it. One at a time."),
            c("pr", "A pull request", "A pull request per item. It lands once that's merged; Cue never merges it, one already in review included.", "The Desk checks each item, pushes its branch and opens a pull request. It lands once the pull request is merged. Cue never merges it: picked, this covers pull requests already in review too."),
            // A pull request that merges by itself once its checks pass (#1893, desk/hub/landing/pr_auto.rs): GitHub's
            // auto-merge where the repository allows it, else Cue merges it; then it lands here as a pull request does.
            c("pr_auto", "Pull request, merged when checks pass", "A pull request per item. It merges by itself once its checks pass, one already in review included.", "The Desk checks each item, pushes its branch and opens a pull request, which merges by itself as soon as GitHub's checks pass (GitHub's auto-merge, or Cue merging it). Then it lands here as usual. A failed check shows on the item and nothing merges. Picked, this covers pull requests already in review too."),
            // A pull request that joins GitHub's merge queue (#1541, desk/hub/landing/pr_queue.rs): GitHub tests and
            // merges it; done at the merge, nothing run on this Mac after it.
            c("merge_queue", "GitHub's merge queue", "A pull request per item, in GitHub's merge queue. Done once it merges.", "The Desk pushes each item's branch, opens a pull request and puts it in GitHub's merge queue. GitHub tests it and merges it, and the item is done then. Nothing runs on this Mac after it."),
            c("owner", "I commit it", "Nothing is committed. You look and commit.", "The Desk commits nothing. A finished item shows its changed files and waits for you."),
        ],
    },
    Part {
        key: "check",
        label: "Check before it lands",
        ask: "Check it before it lands?",
        choices: &[
            c("none", "No, land it", "Nothing is run. It lands as not checked.", "Nothing is run. An item lands and says \"landed, not checked\"."),
            c("command", "Yes, run my checks", "Your steps run on main plus the item. One fails, nothing lands.", "Your steps run in order in a clean copy of main plus the item, as in your terminal. The first that fails stops the rest, and nothing reaches main. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."),
        ],
    },
    Part {
        key: "after",
        label: "Once it's on main",
        ask: "Once it's on main?",
        choices: &[
            c("nothing", "Nothing", "An item is done once it's on main.", "Landed is the last step: an item is done when it's on main."),
            c("command", "Run my steps", "Your steps, in the main folder, once it's on main.", "Once the item is on main, your steps run in order in the project's main folder, as in your terminal. Start a line with [Name] to name its step. The first that fails stops the rest, and the item waits for you. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."),
        ],
    },
    // When after landing's own steps run (#1264): as each item lands, or gathered, every item waiting to install,
    // till the Desk's wait after the first (Install after, desk/lands_wait.rs, #1550) or you say Install now (or the lead's INSTALL: main), on whichever machine
    // the Desk lands on. Cue's own source keeps its built-in install, which waits for its own
    // (desk/hub/landing/install.rs).
    Part {
        key: "after_when",
        label: "When my steps run",
        ask: "When do they run?",
        choices: &[
            c("each", "As each item lands", "Right after each item is on main.", "Your steps after landing run as soon as an item is on main."),
            c("queue", "Together, in a batch", "Items wait at the end of Landing. Your steps run once for all of them a set time after the first one waits (Install after), or at once when you tap Install now or tell the lead.", "Items on main wait at the end of Landing. Your steps run once for all of them a set time after the first one waits (Install after), or at once when you tap Install now or tell the lead to install."),
        ],
    },
    // When a landed item is installed (#1731, desk/hub/landing/take_back.rs): at once, or only once the full test run
    // passed its commit (desk/hub/landing/install_pick.rs). Only Cue's own source has a full run (`allowed`).
    Part {
        key: "install",
        label: "Install",
        ask: "When is it installed?",
        choices: &[
            c("now", "Right away", "As soon as it lands. A change that breaks the full test run is taken back off main and the app goes back to the last version that passed.", "Each item is installed as soon as it's on main. If the full test run then fails on it, Cue takes that change back off main, opens the item again and puts the app back on the last version that passed. A finishing step that stops is tried once more before the lead hears of it."),
            c("passed", "After the full test run passes", "Items wait until the full test run passes on main, about 20 minutes.", "Items on main wait until the full test run passes on their commit before they're installed. A run that fails on an item holds the install for up to 4 hours and closes main until a run passes."),
        ],
    },
    // When you check (#1483): asked of each way to land (desk/ways.rs `check_first`), the Desk's own too (saved as
    // `way_check_first`, never under this key). Before it lands: the item waits on its own copy for your Looks right.
    Part {
        key: "check_first",
        label: "When you check",
        ask: "When do you check?",
        choices: &[
            c("finished", "Once it's finished", "It lands and its steps after run; then it's with you to check.", ""),
            c("before", "Before it lands", "It waits on its own copy for your Looks right; then it lands and its steps after run.", ""),
        ],
    },
    Part {
        key: "push",
        label: "Send it to GitHub",
        ask: "Send it to GitHub?",
        choices: &[
            c("after", "Right away", "As soon as it lands. Nothing there is ever overwritten.", "Each finished item goes to GitHub as soon as it lands, without asking, so GitHub and your other computers stay current. Nothing there is ever overwritten."),
            // Once its steps after landing pass (#1457): its install or deploy first; a step that fails sends
            // nothing and the item back to its session with why (desk/hub/landing/finish.rs `after_steps_failed`).
            c("passed", "Once my steps pass", "After your steps after landing succeed. One fails, nothing is sent.", "Each finished item goes to GitHub without asking, but only once your steps after landing (an install, a deploy) have passed. If one fails, nothing is sent and the item goes back to its session with why. Nothing there is ever overwritten."),
            c("ask", "Ask me", "You're asked each time.", "You're asked first. Sending keeps GitHub and your other computers current."),
            c("never", "Never", "You push it yourself.", "Nothing is sent. GitHub and your other computers get the work only when you push it yourself."),
        ],
    },
    // What the Desk's sessions are told of testing in every item's brief (#780; desk/mod.rs `tests_rule`). Its help
    // says what Cue stops (desk/test_runs.rs, #942): with No tests any test run, with What they change a run of the
    // whole suite; the other two it only asks for.
    Part {
        key: "tests",
        label: "Tests",
        ask: "Should sessions write tests?",
        choices: &[
            c("none", "No tests", "Cue stops any test a session starts. Nothing is tested.", ""),
            c("changed", "What they change", "Cue stops a run of the whole suite; tests for what changed run.", ""),
            c("changed_full", "Changed, then all", "The tests for what changed as they work, all of them before done.", ""),
            c("all", "All of them", "Every test before they say done.", ""),
        ],
    },
    // When an item queued after another (after:) starts (#808; desk/hub/turn/route.rs `release`): once the one before
    // has landed (on main, its steps after landing done) or once you've said Looks right on it.
    Part {
        key: "waits",
        label: "Items waiting on another start",
        ask: "Items waiting on another start",
        choices: &[
            c("landed", "When it lands", "An item queued after another starts once that one is on main.", ""),
            c("checked", "When you've checked it", "An item queued after another starts once you've said that one looks right.", ""),
        ],
    },
    // The Desk's crew choices (#943): what its lead and every session it starts do with a crew, unless a session picks
    // its own in its Crew settings (hub/team/crew_set.rs). Not about landing: the folder never decides them.
    Part {
        key: "crew_split",
        label: "Crew members",
        ask: "May a session start crew members?",
        choices: &[
            c("off", "Never", "Sessions do the work themselves, one at a time.", "Each session does its work itself and starts no teammates."),
            c("auto", "When the lead decides", "", "A session hands a task with independent parts to teammates, one per part, and does small ones itself."),
            c("on", "Always", "", "Each message to a session is split into its parts, each handed to a teammate of its own."),
        ],
    },
    Part {
        key: "crew_back",
        label: "When crew work comes back",
        ask: "When crew work comes back?",
        choices: &[
            c("auto", "The lead handles it", "The lead sends fixes back or takes it; you're asked only after that.", "A clean review is committed to the teammate's own branch, and findings go back to it by themselves."),
            c("wait", "Ask me", "Each piece waits for your Commit or Send fixes.", "Every review waits for you."),
        ],
    },
    // Settings shows "commit" as Review: Never with Who commits: Cue, right away (`CREW_COMMIT`).
    Part {
        key: "crew_review",
        label: "Review crew work",
        ask: "Review crew work?",
        choices: &[
            c("code", "If it changed files", "", "Only a teammate whose changes Cue sees in a git repository is reviewed."),
            c("always", "Always", "", "Every finished teammate is reviewed."),
            c("never", "Never", "", "No review by itself: you review by hand."),
            c("commit", "Never, Cue commits right away", "", "No review: each finished teammate's work is committed to its own branch."),
        ],
    },
];

/// Who commits crew work: a row of Settings that is Review crew work's choices again (#943 option F): "review" is
/// Review's If it changed files or Always, "commit" its "commit", "never" its Never. Its words are here so the window
/// keeps none of its own (`desk_view` sends them as `crew_commit`).
pub const CREW_COMMIT: Part = Part {
    key: "crew_commit",
    label: "Who commits crew work",
    ask: "Who commits crew work?",
    choices: &[
        c("review", "Cue, after a clean review", "Onto the crew member's branch, once its review is clean.", ""),
        c("commit", "Cue, right away", "Onto its branch as it finishes, with no review.", ""),
        c("never", "I do", "Nothing is committed by itself.", ""),
    ],
};

/// Deploy it: a choice of Once it's on main that is Run my steps with one step named [Deploy] (ui/lands.js
/// ldfOneDeploy). Settings shows it between Nothing and Run my steps; the lead proposes it as steps.
pub const DEPLOY: Choice = c("deploy", "Deploy it", "", "");

/// A choice's label as it reads inside a line ("how it gets onto main → one commit"): its first letter small, but
/// never an "I" that's a word ("I commit it").
pub fn said(label: &str) -> String {
    if label == "I" || label.starts_with("I ") {
        return label.to_string();
    }
    let mut cs = label.chars();
    cs.next().map(|f| f.to_lowercase().chain(cs).collect()).unwrap_or_default()
}

/// Choice `key` of part `part` as it reads inside a line (`said`); the key itself when it's none.
pub fn choice_said(part: &str, key: &str) -> String {
    PARTS.iter().find(|p| p.key == part).and_then(|p| p.choices.iter().find(|c| c.key == key)).map_or(key.to_string(), |c| said(c.label))
}
