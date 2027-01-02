//! What the made-up people and sessions of a long day know happened: what was asked for, said and answered, which
//! helpers live, what each session was sent and has read. The rules (rules.rs) hold what Cue shows to it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

const NOUNS: [&str; 48] = [
    "Header", "Footer", "Menu", "Cart", "Login", "Search", "Basket", "Profile", "Filter", "Banner", "Gallery", "Invoice", "Calendar", "Sidebar", "Tooltip", "Checkout",
    "Receipt", "Slider", "Avatar", "Dropdown", "Newsletter", "Map", "Coupon", "Wishlist", "Ticker", "Carousel", "Keyboard", "Language", "Currency", "Refund", "Delivery", "Password",
    "Logo", "Comment", "Rating", "Archive", "Export", "Printer", "Camera", "Voucher", "Timeline", "Badge", "Ribbon", "Widget", "Glossary", "Passport", "Shelf", "Lantern",
];

/// Something you asked for.
#[derive(Clone, Default, Debug)]
pub(super) struct Wish {
    /// The word only its titles have.
    pub(super) noun: String,
    /// How many of your messages asked for it.
    pub(super) asked: usize,
    /// It waits for this one.
    pub(super) after: Option<usize>,
    /// How many times its session wrote its file; the item it was for, the file, what it says and where.
    pub(super) version: usize,
    pub(super) wrote: Option<(String, String, String, std::path::PathBuf)>,
    /// Its session was told its work clashes: the line's goes in first.
    pub(super) clashed: bool,
    /// Its session's question, open; and its open permission's request.
    pub(super) question: Option<String>,
    /// The question you answered last, and your words.
    pub(super) asked_last: Option<(String, String)>,
    pub(super) permit: Option<(String, String)>,
    /// When its session last said DONE, until something else happens to it.
    pub(super) said_done: Option<u64>,
    /// Every item Cue ever made of it.
    pub(super) items: BTreeSet<String>,
}

impl Wish {
    pub(super) fn title(&self) -> String {
        format!("{} jumps", self.noun)
    }

    /// The lead's other words for it.
    pub(super) fn reworded(&self) -> String {
        format!("Stop the {} from jumping about", self.noun.to_lowercase())
    }
}

#[derive(Clone, Debug)]
pub(super) struct Helper {
    pub(super) id: String,
    pub(super) desc: String,
    pub(super) lives: bool,
    /// The step it was stopped in, if its session stopped it.
    pub(super) stopped: bool,
}

/// One session's own side.
#[derive(Clone, Default, Debug)]
pub(super) struct Agent {
    pub(super) mid_turn: bool,
    pub(super) helpers: Vec<Helper>,
    /// Its last turn's end, for one that comes twice.
    pub(super) last_end: Option<(String, String)>,
    pub(super) ended: usize,
}

impl Agent {
    pub(super) fn living(&self) -> usize {
        self.helpers.iter().filter(|h| h.lives).count()
    }
}

/// A message a session was sent.
#[derive(Clone, Debug)]
pub(super) struct Said {
    pub(super) sid: String,
    /// It was the Desk's lead then.
    pub(super) lead: bool,
    /// Its words without the Desk's block in front.
    pub(super) text: String,
    pub(super) step: usize,
    pub(super) at: u64,
    pub(super) read: bool,
    /// It never got there: Cue quit with the connection down.
    pub(super) dropped: bool,
}

/// A message of yours: its own words, and who it was for.
#[derive(Clone, Debug)]
pub(super) struct Yours {
    pub(super) words: String,
    pub(super) to: String,
    pub(super) to_lead: bool,
    /// Cue said no to it as you sent it.
    pub(super) refused: bool,
    /// Its chat said it didn't go, once.
    pub(super) said_unsent: bool,
}

#[derive(Default)]
pub(super) struct Truth {
    /// What you asked for, by its number from 1.
    pub(super) wishes: BTreeMap<usize, Wish>,
    pub(super) agents: BTreeMap<String, Agent>,
    /// How many messages had been sent when something last happened to: an item ("#4"), a session, a helper (its description).
    pub(super) touched: HashMap<String, usize>,
    pub(super) said: Vec<Said>,
    pub(super) yours: Vec<Yours>,
    /// Questions you answered: never to be seen again.
    pub(super) answered: Vec<String>,
    pub(super) lead_question: Option<String>,
    /// The wish the lead filed last, which it may file again once its memory is shortened, and how.
    pub(super) last_filed: Option<usize>,
    pub(super) refiles: bool,
    pub(super) forgets_words: bool,
    pub(super) line_down: bool,
    pub(super) box_away: bool,
    /// Sessions on the other machine whose log's copy here stopped growing.
    pub(super) log_behind: BTreeSet<String>,
    pub(super) away: bool,
    pub(super) stopped: bool,
    /// Since when something that may pass has been so, by rule and subject.
    pub(super) since: HashMap<String, u64>,
    /// Cue itself asked you something in the lead's chat as it was last restarted.
    pub(super) cue_asked: bool,
    /// When Cue was restarted, each time.
    pub(super) restarted: Vec<u64>,
    /// Sessions a restart had shown as stopped, and that have begun no turn since.
    pub(super) cut: BTreeSet<String>,
    /// When each helper began, by its session.
    pub(super) helpers_began: Vec<(String, u64)>,
    /// What you sent items back with that had to wait for a copy then.
    pub(super) back_queued: Vec<String>,
    /// When you last sent each item back.
    pub(super) sent_back: BTreeMap<String, u64>,
    /// The items you started while they waited, and no route was given on purpose since: how many messages had been sent then.
    pub(super) you_started: BTreeMap<String, usize>,
    /// The sessions handed off with the Desk stopped.
    pub(super) handed_stopped: Vec<String>,
    /// What was on its way with the connection down as Cue was restarted, by session.
    pub(super) held: Vec<(String, String)>,
    /// When each thing but waiting happened.
    pub(super) acted: Vec<u64>,
    /// What each of `said` says, and about whom (`rules::notices`).
    pub(super) notices: Vec<Vec<(String, Vec<String>)>>,
    /// What each item's number was given to first; and each given again: the number, its first wish, its next.
    pub(super) numbers: HashMap<String, usize>,
    pub(super) reused: Vec<(String, usize, usize)>,
    /// How many of `said` the rules have looked at.
    pub(super) judged: usize,
    count: usize,
}

impl Truth {
    /// A number used for nothing else this day.
    pub(super) fn next(&mut self) -> usize {
        self.count += 1;
        self.count
    }

    /// You ask for something new: its number. `n`: the number its step gave it.
    pub(super) fn wish(&mut self, n: usize, after: Option<usize>) {
        let word = NOUNS[(n - 1) % NOUNS.len()];
        let noun = if n <= NOUNS.len() { word.to_string() } else { format!("{word}{}", (n - 1) / NOUNS.len() + 1) };
        self.wishes.insert(n, Wish { noun, asked: 1, after, ..Default::default() });
    }

    /// The wish an item titled `title` is for.
    pub(super) fn wish_of(&self, title: &str) -> Option<usize> {
        let has = |noun: &str| title.split(|c: char| !c.is_alphanumeric()).any(|w| w.eq_ignore_ascii_case(noun));
        self.wishes.iter().find(|(_, w)| has(&w.noun)).map(|(n, _)| *n)
    }

    /// Whether what `subject` stands for had nothing happen to it since message `n` of `said` was sent.
    pub(super) fn untouched_since(&self, subject: &str, n: usize) -> bool {
        self.touched.get(subject).is_none_or(|t| *t <= n)
    }

    /// How long `is` has held under `key`, in minutes; forgotten once it doesn't.
    pub(super) fn minutes(&mut self, key: &str, is: bool) -> u64 {
        if !is {
            self.since.remove(key);
            return 0;
        }
        let now = crate::clock::now_ms();
        (now - *self.since.entry(key.to_string()).or_insert(now)) / 60_000
    }

    /// Whether what holds under `key` began as Cue was restarted, or within two minutes of it.
    pub(super) fn by_restart(&self, key: &str) -> bool {
        self.since.get(key).is_some_and(|since| self.restarted.iter().any(|r| (*r..r + 2 * 60_000).contains(since)))
    }
}
