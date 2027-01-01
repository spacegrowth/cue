//! A Desk with another machine, "box" (#2100): its sessions there, its lead there, both, either place, or the folder
//! itself. Box is a stand-in (`FakeSsh`) that runs what Cue sends it on this Mac, in a clone of the project; its free
//! space is what the test says. Each kind goes through the whole day, then a day with box going away and filling up.

use super::super::desk_health::{free_on_box, set_disk};
use super::super::team::git;
use super::day::{evening, lands, whole_day};
use super::real::RealBox;
use super::rig::{At, Day, Setup};
use crate::testing::{until, FakeSsh, World};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const ROOM: u64 = 50 * 1024 * 1024;
const NO_ROOM: u64 = 100 * 1024;

/// Box, standing in for the other machine.
pub(super) struct OnBox {
    pub(super) ssh: Option<FakeSsh>,
    /// The machine itself, when it's a real one (`real.rs`).
    pub(super) real: Option<RealBox>,
    /// How many times you were asked to trust the project's folder there.
    asked_trust: std::cell::Cell<usize>,
}

/// The Desk `s` asks for, started from New Desk: box when it has one, and what the start said.
/// On a real box `dir`, the project's folder, is there from now on when that's where the Desk's is.
pub(super) fn desk_at(w: &World, s: &Setup, dir: &mut PathBuf, origin: Option<&Path>, mut lands: Value, hosts: Option<std::sync::Arc<crate::testing::HostsDir>>) -> (Option<OnBox>, Value) {
    use crate::desk::hub::lead::{desk_start_on_lands, desk_start_with_lead};
    let b = match hosts {
        Some(h) => {
            // Box's disk is a small one: a new session there asks for the least a Desk can.
            lands["new_session_disk_gb"] = json!(1);
            OnBox { ssh: None, real: Some(RealBox::start(w, h)), asked_trust: Default::default() }
        }
        None if s.at == At::Here => OnBox { ssh: None, real: None, asked_trust: Default::default() },
        None => {
            let ssh = FakeSsh::new();
            ssh.host("box", &set_disk());
            free_on_box(&ssh, ROOM);
            crate::machines::add("box", "").unwrap();
            OnBox { ssh: Some(ssh), real: None, asked_trust: Default::default() }
        }
    };
    if let Some(r) = b.real.as_ref().filter(|_| s.at == At::Folder) {
        *dir = r.project(dir);
    }
    let folder = dir.join(s.inside).to_string_lossy().to_string();
    if s.at == At::Here {
        return (None, desk_start_on_lands(w.hub(), "", &folder, true, Some("Shop"), s.lead, None, Some(&lands)).unwrap());
    }
    if s.at == At::Folder {
        let r = desk_start_on_lands(w.hub(), "box", &folder, true, Some("Shop"), s.lead, None, Some(&lands)).unwrap();
        return (Some(b), r);
    }
    let origin = origin.expect("a clone on box comes from the shared copy");
    let there = match &b.real {
        Some(r) => r.clone_of(origin),
        None => {
            let there = w.home().join("there");
            git(w.home(), &["clone", "-q", &origin.to_string_lossy(), &there.to_string_lossy()]);
            for (k, v) in [("user.email", "t@example.com"), ("user.name", "T")] {
                git(&there, &["config", k, v]);
            }
            there
        }
    };
    let clone = there.to_string_lossy().to_string();
    let ticked = match s.at {
        At::Sessions | At::Both => json!(["box"]),
        At::Either => json!(["", "box"]),
        _ => Value::Null,
    };
    if !ticked.is_null() {
        (lands["machines"], lands["machine_folders"]) = (ticked, json!({ "box": clone }));
    }
    let r = match s.at {
        At::Lead | At::Both => desk_start_with_lead(w.hub(), &folder, true, Some("Shop"), s.lead, None, Some(&lands), ("box", &clone)),
        _ => desk_start_on_lands(w.hub(), "", &folder, true, Some("Shop"), s.lead, None, Some(&lands)),
    };
    (Some(b), r.unwrap())
}

impl Day {
    fn boxed(&self) -> &OnBox {
        self.on_box.as_ref().unwrap()
    }

    /// The machines its new sessions may start on ("" for this Mac).
    pub(super) fn starts_on(&self) -> &'static [&'static str] {
        match self.s.at {
            At::Here | At::Lead => &[""],
            At::Sessions | At::Both | At::Folder => &["box"],
            At::Either => &["", "box"],
        }
    }

    /// Free space reads `kb` wherever its new sessions start.
    pub(super) fn room(&self, kb: u64) {
        for m in self.starts_on() {
            match *m {
                "" => self.free_here(kb),
                _ => self.box_has(kb),
            }
        }
    }

    /// Box's free space reads `kb`; a real one's disk is filled, or what filled it taken away.
    fn box_has(&self, kb: u64) {
        match self.far() {
            Some(b) => b.fill(kb < ROOM),
            None => free_on_box(self.boxed().ssh.as_ref().unwrap(), kb),
        }
    }

    /// What `id`'s holder brings its work up to: the Desk's line, as Cue sent it to box when it works there.
    pub(super) fn newest(&self, id: &str) -> String {
        self.it(id)["remote"]["base"].as_str().filter(|b| !b.is_empty()).unwrap_or(self.line()).to_string()
    }

    /// `id`'s holder on box commits its work on the item's branch, as it was told to.
    pub(super) fn commits_there(&self, id: &str) {
        if self.it(id)["remote"].is_null() {
            return;
        }
        let at = self.place(id);
        self.git(&at, &["add", "-A"]);
        self.git(&at, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "--allow-empty", "-m", "more of it"]);
    }

    /// What a DONE from box says after the item's number: its branch and last commit; "" for work here.
    pub(super) fn names_its_commit(&self, id: &str) -> String {
        if self.it(id)["remote"].is_null() {
            return String::new();
        }
        format!(" | branch: desk/{id} | commit: {}", self.git(&self.place(id), &["rev-parse", &format!("desk/{id}")]).trim())
    }

    /// You answer Trust when Claude Code on box is new to the project's folder: asked once, whatever runs there after.
    pub(super) fn trusts_box(&self) {
        let Some(b) = &self.on_box else { return };
        // Claude Code's first session there: Cue reads the trust from box and asks, off the start's own thread.
        let claude_there = self.ran_on_box();
        let asks = |d: &Day| serde_json::to_string(&d.w.snapshot().cards()).unwrap().contains("Trust this folder on box?");
        self.w.advance(1000);
        if b.asked_trust.get() == 0 && claude_there {
            until("box's trust question", || {
                self.w.advance(100);
                asks(self)
            });
        }
        for r in self.w.snapshot().cards() {
            let Some(q) = r["tool_input"]["questions"][0]["question"].as_str().filter(|q| q.contains("Trust this folder on box?")) else { continue };
            b.asked_trust.set(b.asked_trust.get() + 1);
            assert_eq!(b.asked_trust.get(), 1, "{}: asked to trust box's folder again", self.s.name);
            let yes = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Trust" })), ..Default::default() };
            self.takes(r["session_id"].as_str().unwrap());
            assert!(self.w.hub().respond(r["id"].as_str().unwrap(), yes));
        }
        self.w.settle();
    }

    /// `id`'s holder on box, sent back, settles its branch with the newest main there, as it's told to: its landed work
    /// is on main as one commit already.
    pub(super) fn catches_up(&self, id: &str) {
        if !self.it(id)["remote"].is_null() {
            self.git(&self.place(id), &["reset", "-q", "--hard", &self.newest(id)]);
        }
    }

    pub(super) fn goes_away(&self) {
        match self.far() {
            Some(b) => self.cut(b, true),
            None => {
                self.boxed().ssh.as_ref().unwrap().unplug("box");
                self.w.hosted.machine_away("box", true);
            }
        }
    }

    pub(super) fn comes_back(&self) {
        match self.far() {
            Some(b) => self.cut(b, false),
            None => {
                self.boxed().ssh.as_ref().unwrap().host("box", &set_disk());
                self.w.hosted.machine_away("box", false);
            }
        }
    }

    /// `n` minutes: box asked what runs there, and Cue's ticks.
    pub(super) fn minutes(&self, n: usize) {
        for _ in 0..n {
            self.w.advance(61_000);
            self.w.hub().machine_read("box", crate::machines::listing::read("box"));
            self.w.tick(true);
            self.w.settle();
        }
        self.ticks(1);
    }

    /// Who runs the Desk now is who you write to: a stand-in just started takes its first message.
    pub(super) fn finds_its_lead(&self) -> String {
        let now = self.desk()["lead"]["sid"].as_str().unwrap_or_else(|| panic!("{}: nobody runs the Desk", self.s.name)).to_string();
        if now != self.lead() {
            self.led_by(&now);
            self.lead_says("I run the Desk now.");
        }
        now
    }

    pub(super) fn runs_on(&self, sid: &str) -> String {
        self.w.hub().session_origin(sid).map(|o| o.machine).unwrap_or_default()
    }
}

pub(super) fn on_box(name: &'static str, at: At) -> Setup {
    Setup { at, remote: at != At::Folder, ..Setup::alone(name) }
}

/// Two items at work where the Desk starts them, each with something written: both, and whether each is on box.
pub(super) fn two_at_work(d: &Day) -> (String, String, [bool; 2]) {
    let header = d.files("Header jumps", None);
    let footer = d.files("Footer is cut off", None);
    let on_box = |d: &Day, id: &str| d.runs_on(&d.holder(id)) == "box";
    let there = [&header, &footer].map(|id| on_box(d, id));
    let want = match d.s.at {
        At::Lead => [false, false],
        At::Either => [true, false],
        _ => [true, true],
    };
    let got = if d.s.at == At::Either && !there[0] { [there[1], there[0]] } else { there };
    assert_eq!(got, want, "{}: where its items run", d.s.name);
    d.writes(&header, "header.txt", "fixed\n");
    d.writes(&footer, "footer.txt", "half\n");
    d.look("two at work");
    (header, footer, there)
}

/// Box goes away with an item at work and one at DONE, Cue restarts meanwhile, and box comes back; then its disk
/// fills and gets room.
pub(super) fn day_box_goes_away(s: Setup) {
    let mut d = Day::start(s);
    let first_lead = d.lead();
    let lead_there = d.runs_on(&first_lead) == "box";
    let (header, footer, there) = two_at_work(&d);

    d.goes_away();
    d.minutes(3);
    d.finds_its_lead();
    assert_eq!(d.runs_on(&d.lead()), if d.s.at == At::Folder { "box" } else { "" }, "{}: the lead while box is away", d.s.name);
    for (id, away) in [(&header, there[0]), (&footer, there[1])] {
        let quiet = d.it(id)["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0;
        assert_eq!(quiet, away, "{}: #{id} says whether box answers: {}", d.s.name, d.it(id));
    }
    d.look("box went away");
    d.done(&header);
    if there[0] && d.far().is_some() {
        // Said on box, where Cue can't hear it: still at work, and its row says box doesn't answer.
        d.is(&header, "working", "its DONE is on box until box is back");
    } else if there[0] {
        let it = d.it(&header);
        assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some("Machine not answering")), "{}: {it}", d.s.name);
    } else {
        lands(&d, &header, "Header jumps");
    }
    d.look("done while box is away");
    let menu = filed_while_away(&d);
    d.restart();
    d.minutes(2);
    d.finds_its_lead();
    d.is(&footer, "working", "still at work as far as Cue knows");
    d.look("Cue restarted while box is away");

    d.comes_back();
    d.minutes(4);
    assert_eq!(d.finds_its_lead(), first_lead, "{}: its own lead again", d.s.name);
    d.look_back(&header, there[0]);
    d.is(&footer, "working", "still at work once box is back");
    d.is(&menu, "working", "the one filed meanwhile");
    d.look("box is back");
    for (id, file, title) in [(&footer, "footer.txt", "Footer is cut off"), (&menu, "menu.txt", "Menu flickers")] {
        d.writes(id, file, "right\n");
        d.done(id);
        lands(&d, id, title);
        d.look(title);
    }
    let cart = box_fills(&d, lead_there, &first_lead);
    evening(&d, &[&header, &footer, &menu, &cart]);
}

impl Day {
    /// Item `id`, said DONE while box was away, landed by itself when it was there.
    fn look_back(&self, id: &str, was_there: bool) {
        if was_there {
            lands(self, id, "Header jumps");
        }
        self.is(id, "to_check", "landed by itself");
    }
}

/// A new item while box is away: it starts here when it may, else it waits and says box doesn't answer.
fn filed_while_away(d: &Day) -> String {
    let id = d.files("Menu flickers", None);
    let it = d.it(&id);
    if d.starts_on().contains(&"") {
        assert_eq!(d.runs_on(&d.holder(&id)), "", "{}: started here: {it}", d.s.name);
    } else {
        assert!(it["holder"].is_null() && it.to_string().contains("didn't answer"), "{}: it waits for box and says so: {it}", d.s.name);
    }
    d.look("filed while box is away");
    id
}

/// Box's disk fills: its lead is stood in for, a new item waits (or starts here) and says why; with room again its
/// lead is back and the item goes on and lands.
pub(super) fn box_fills(d: &Day, lead_there: bool, first_lead: &str) -> String {
    d.box_has(NO_ROOM);
    // Cue asks box again within ten minutes, or as an item starts there: taken as asked now.
    d.w.hub().write(|st| crate::desk::hub::landing::health::answered(st, "box", Some(NO_ROOM), crate::clock::now_ms()));
    d.minutes(3);
    d.finds_its_lead();
    assert_eq!(d.lead() != first_lead, lead_there, "{}: a full disk on box stands in for a lead there only", d.s.name);
    let id = d.files("Cart is slow", None);
    if !d.starts_on().contains(&"") {
        let it = d.it(&id);
        assert!(it["holder"].is_null() && it.to_string().contains("GB free"), "{}: it waits for room and says so: {it}", d.s.name);
    }
    d.look("box's disk is full");
    d.box_has(ROOM);
    d.minutes(4);
    assert_eq!(d.finds_its_lead(), first_lead, "{}: its own lead again", d.s.name);
    d.is(&id, "working", "room again: at work");
    d.look("room on box again");
    d.writes(&id, "cart.txt", "fast\n");
    d.done(&id);
    lands(d, &id, "Cart is slow");
    d.look("landed after box had room");
    id
}

#[test]
fn sessions_on_box_a_whole_day() {
    whole_day(on_box("Sessions on box", At::Sessions));
}

#[test]
fn sessions_on_box_which_goes_away() {
    day_box_goes_away(on_box("Sessions on box, away", At::Sessions));
}

#[test]
fn the_lead_on_box_a_whole_day() {
    whole_day(on_box("Lead on box", At::Lead));
}

#[test]
fn the_lead_on_box_which_goes_away() {
    day_box_goes_away(on_box("Lead on box, away", At::Lead));
}

#[test]
fn the_lead_and_sessions_on_box_a_whole_day() {
    whole_day(on_box("Lead and sessions on box", At::Both));
}

#[test]
fn the_lead_and_sessions_on_box_which_goes_away() {
    day_box_goes_away(on_box("Lead and sessions on box, away", At::Both));
}

#[test]
fn a_folder_on_box_a_whole_day() {
    whole_day(on_box("A folder on box", At::Folder));
}

#[test]
fn this_mac_and_box_both_ticked_a_whole_day() {
    whole_day(on_box("This Mac and box", At::Either));
}

#[test]
fn this_mac_and_box_both_ticked_and_box_goes_away() {
    day_box_goes_away(on_box("This Mac and box, away", At::Either));
}

/// A Desk whose folder, lead and sessions are all on box has nowhere else to go: while box is away it all waits, and
/// goes on once box is back.
#[test]
fn a_folder_on_box_which_goes_away() {
    let mut d = Day::start(on_box("A folder on box, away", At::Folder));
    let lead = d.lead();
    let header = d.files("Header jumps", None);
    let footer = d.files("Footer is cut off", None);
    d.writes(&header, "header.txt", "fixed\n");
    d.writes(&footer, "footer.txt", "half\n");
    d.look("two at work");
    d.goes_away();
    d.minutes(3);
    d.look("box went away");
    d.done(&header);
    d.is(&header, "finishing", "it can't land without box");
    d.look("done while box is away");
    let menu = filed_while_away(&d);
    d.restart();
    d.minutes(2);
    d.look("Cue restarted while box is away");
    d.comes_back();
    d.minutes(4);
    assert_eq!(d.finds_its_lead(), lead, "its own lead all along");
    lands(&d, &header, "Header jumps");
    d.look("box is back");
    d.is(&menu, "working", "the one filed meanwhile started by itself");
    for (id, file, title) in [(&footer, "footer.txt", "Footer is cut off"), (&menu, "menu.txt", "Menu flickers")] {
        d.writes(id, file, "right\n");
        d.done(id);
        lands(&d, id, title);
        d.look(title);
    }
    let cart = box_fills(&d, false, &lead);
    evening(&d, &[&header, &footer, &menu, &cart]);
}

/// Cue restarts while box is away, twice, and its session there says DONE or asks meanwhile: nobody is asked anything till
/// box is back, hours later; then the DONE lands by itself and the question is asked once.
#[test]
fn cue_restarted_twice_while_box_is_away_hears_its_sessions_once_its_back() {
    restarted_while_away(Day::start(on_box("Cue restarted while box is away", At::Sessions)));
}

/// The same with the lead and the folder there too: it runs the Desk again, and what you wrote is for it alone.
#[test]
fn cue_restarted_while_box_is_away_with_the_folder_and_its_lead_there() {
    let d = Day::start(on_box("Cue restarted while the folder's box is away", At::Folder));
    let lead = d.lead();
    let d = restarted_while_away(d);
    assert_eq!(d.finds_its_lead(), lead, "its own lead all along");
}

fn restarted_while_away(mut d: Day) -> Day {
    let (header, footer) = (d.files("Header jumps", None), d.files("Footer is cut off", None));
    d.writes(&header, "header.txt", "fixed\n");
    d.writes(&footer, "footer.txt", "half\n");
    d.goes_away();
    d.minutes(3);
    d.restart();
    d.minutes(2);
    d.done(&header);
    d.holder_says(&footer, "Which colour should it be?");
    d.restart();
    for _ in 0..3 {
        d.minutes(60);
        for id in [&header, &footer] {
            let it = d.it(id);
            assert!(it["state"] == "working" && it["stopped"] != true, "#{id}: at work as far as Cue knows: {it}");
            assert!(it["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0, "#{id} says box doesn't answer: {it}");
        }
    }
    let sent = [&header, &footer].map(|id| d.sent(&d.holder(id)).len());
    d.comes_back();
    d.minutes(6);
    lands(&d, &header, "Header jumps");
    d.is(&footer, "needs_you", "its question is yours now");
    assert!(d.it(&footer)["latest"].as_str().unwrap().contains("Which colour"), "{}", d.it(&footer));
    assert_eq!(d.sent(&d.holder(&footer)).len(), sent[1], "nothing sent to it again");
    d.look("box is back");
    d
}

/// Box is back, but Cue's host there isn't: its items say so, not that they need you.
#[test]
fn a_restart_while_boxs_host_is_down_says_box_doesnt_answer() {
    let mut d = Day::start(on_box("Box's host is down", At::Sessions));
    let id = d.files("Header jumps", None);
    d.w.hosted.machine_away("box", true);
    d.restart();
    d.minutes(5);
    d.is(&id, "working", "nobody knows that it stopped");
    assert!(d.it(&id)["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0, "{}", d.it(&id));
}

/// You answered its question, and a restart then ended its turn: that question isn't asked again.
#[test]
fn a_question_you_answered_isnt_open_again_after_a_restart() {
    let mut d = Day::start(on_box("Answered, then its session ended", At::Sessions));
    let id = d.files("Header jumps", None);
    d.is(&id, "working", "you answered Trust");
    // Gone with its host, its turn cut.
    d.w.hosted.exits(&d.holder(&id));
    d.w.relaunch();
    d.w.settle();
    let it = d.it(&id);
    assert!(it["state"] != "needs_you" && !it["latest"].as_str().unwrap_or("").contains("Trust this folder"), "{it}");
}

#[test]
fn trusting_box_once_puts_its_item_to_work_and_a_restart_keeps_it_there() {
    let mut d = Day::start(on_box("Trusted, then a restart", At::Sessions));
    let id = d.files("Header jumps", None);
    d.is(&id, "working", "you answered Trust");
    d.restart();
    d.is(&id, "working", "still at work after Cue restarted");
}

/// A lead begun on box moved here and back there by telling it: each time the Desk goes on with a lead there, and work lands.
#[test]
fn the_lead_moved_here_and_back_to_box_by_telling_it() {
    lead_moves_here_and_back(on_box("The lead moves", At::Lead));
}

pub(super) fn lead_moves_here_and_back(s: Setup) {
    let d = Day::start(s);
    for (to, machine, title, file) in [("this Mac", "", "Header jumps", "header.txt"), ("box", "box", "Footer is cut off", "footer.txt")] {
        let before = d.lead();
        d.you_tell_lead(&format!("Run the lead on {to}"), &format!("LANDS: lead runs on -> {to} | why: you asked"));
        assert_eq!(d.desk()["lead_machine"], machine, "{:?}", d.sent(&before).iter().rev().take(3).collect::<Vec<_>>());
        d.minutes(1);
        // Cue's "Done: …" is the lead's to answer before it moves.
        if d.desk()["lead"]["sid"] == before.as_str() {
            d.lead_says("Moving.");
            d.minutes(1);
        }
        d.trusts_box();
        let now = d.finds_its_lead();
        assert_ne!(now, before, "a lead on {to}");
        assert_eq!(d.runs_on(&now), machine, "the lead is on {to}");
        d.look("the lead moved");
        let id = d.files(title, None);
        d.writes(&id, file, "fixed\n");
        d.done(&id);
        lands(&d, &id, title);
        d.look("its work landed");
    }
}

/// Filed in the minutes before Cue knows box is gone: it waits for it, and starts by itself once it's back.
#[test]
fn an_item_filed_just_after_the_only_machine_went_away_starts_once_its_back() {
    let d = Day::start(on_box("Filed as box went away", At::Sessions));
    d.files("Header jumps", None);
    d.goes_away();
    d.minutes(3);
    let id = d.files("Menu flickers", None);
    d.minutes(2);
    d.comes_back();
    d.minutes(5);
    d.is(&id, "working", "box is back: it started by itself");
}

/// No lead ran in the project's folder on box yet: you're asked whether to trust it, nobody says it's done before you
/// answer, and on your yes the lead moves and work lands.
#[test]
fn the_lead_moved_by_telling_it_to_a_machine_never_used_before() {
    lead_first_moves(on_box("The lead's first move", At::Sessions));
}

pub(super) fn lead_first_moves(s: Setup) {
    let d = Day::start(s);
    let before = d.lead();
    d.you_tell_lead("Run the lead on box", "LANDS: lead runs on -> box | why: you asked");
    d.minutes(1);
    assert_eq!((d.desk()["lead_machine"].as_str(), d.desk()["lead"]["sid"].as_str()), (Some(""), Some(before.as_str())), "it waits for your yes");
    assert!(!d.sent(&before).iter().any(|t| t.contains("Done: lead runs on")), "nobody says it's done: {:?}", d.sent(&before).last());
    d.look("you're asked to trust the folder on box");
    let cards: Vec<Value> = d.w.snapshot().cards_of(&before).into_iter().cloned().collect();
    assert_eq!(cards.len(), 1, "one question: {cards:?}");
    let q = cards[0]["tool_input"]["questions"][0]["question"].as_str().unwrap();
    assert!(q.contains("box") && q.contains("trust"), "{q}");
    let yes = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Trust and move" })), ..Default::default() };
    assert!(d.w.hub().respond(cards[0]["id"].as_str().unwrap(), yes));
    d.w.settle();
    d.lead_says("Moving.");
    d.minutes(1);
    assert_eq!(d.desk()["lead_machine"], "box", "{:?}", d.sent(&before).last());
    assert_eq!(d.runs_on(&d.finds_its_lead()), "box", "the lead is on box");
    // That one yes covered Claude Code's own trust of the folder there too (#2106): counted as box's one question, so
    // "Trust this folder on box?" asked now, or by any session there later, fails.
    d.boxed().asked_trust.set(1);
    d.trusts_box();
    let twice = |d: &Day| serde_json::to_string(&d.w.snapshot().cards()).unwrap().contains("Trust this folder on box?");
    assert!(!twice(&d), "asked a second time about the same folder");
    d.look("the lead moved");
    let id = d.files("Header jumps", None);
    d.writes(&id, "header.txt", "fixed\n");
    d.done(&id);
    lands(&d, &id, "Header jumps");
    assert!(!twice(&d), "never asked again, by the lead or its item's session there");
    d.look("its work landed");
}

/// Where work lands moved to box by telling the lead: it lands on box's main and this Mac's stays as it was; moved
/// back, the next lands here.
#[test]
fn work_lands_on_box_by_telling_the_lead_and_back_here() {
    lands_on_box_and_back(on_box("Lands on box", At::Sessions));
}

pub(super) fn lands_on_box_and_back(s: Setup) {
    let d = Day::start(s);
    let there = if d.far().is_some() { PathBuf::from("/disk/there") } else { d.w.home().join("there") };
    d.you_tell_lead("Land it on box", "LANDS: lands on -> box | why: you asked");
    assert_eq!(d.desk()["machines"]["lands_on"], "box", "{:?}", d.sent(&d.lead()).last());
    d.look("lands on box");
    let id = d.files("Header jumps", None);
    d.writes(&id, "header.txt", "fixed\n");
    d.done(&id);
    d.ticks(2);
    d.is(&id, "to_check", "landed on box");
    assert_eq!(d.git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(d.git(&there, &["show", "main:header.txt"]), "fixed\n");
    d.look("this Mac's main is as it was");
    d.you_tell_lead("Land it here again", "LANDS: lands on -> this Mac | why: you asked");
    assert_eq!(d.desk()["machines"]["lands_on"], "", "{:?}", d.sent(&d.lead()).last());
    d.is(&id, "to_check", "nothing that landed moves");
    d.look("lands here again");
}
