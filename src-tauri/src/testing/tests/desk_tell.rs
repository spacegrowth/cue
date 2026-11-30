//! Leads of Desks on the same repository telling each other (#540, docs/desk-coordination-plan.md option B, step 2):
//! TELL DESK and TELL DESKS reach the other leads as the FROM ANOTHER DESK band (#472), with no lookups by the lead;
//! a HOLD tells them too; each band is kept, with whether it was answered, and noted on both Desks.

use super::desk::{desk, ends, item, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;

/// A new independent Desk named `name` on folder `folder`, with its lead: (Desk, lead).
fn start_in(w: &World, folder: &std::path::Path, name: &str) -> (String, String) {
    let r = crate::ipc::desk_start_named(w.hub(), &folder.to_string_lossy(), true, Some(name)).unwrap();
    (r["id"].as_str().unwrap().into(), r["sid"].as_str().unwrap().into())
}

fn start(w: &World, name: &str) -> (String, String) {
    start_in(w, w.home(), name)
}

/// A Desk on another repository: (Desk, lead).
fn elsewhere(w: &World) -> (String, String) {
    let other = w.home().join("elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    start_in(w, &other, "Elsewhere")
}

/// The bands Cue delivered to lead `sid` (its messages with a band's head).
fn bands_to(w: &World, sid: &str) -> Vec<String> {
    sent_to(w, sid).into_iter().filter(|t| t.contains("[From another Desk: ")).collect()
}

/// Lead `lead` says `line`: the one answer Cue sends it.
fn answer(w: &World, lead: &str, line: &str) -> String {
    let before = sent_to(w, lead).len();
    ends(w, lead, line);
    let sent: Vec<String> = sent_to(w, lead).into_iter().skip(before).filter(|t| !t.contains("[From another Desk: ")).collect();
    assert_eq!(sent.len(), 1, "one answer to {line}: {sent:?}");
    sent[0].clone()
}

/// The decisions on Desk `d`, their words.
fn decisions(w: &World, d: &str) -> Vec<String> {
    desk(w, d)["decisions"].as_array().unwrap().iter().map(|x| x["text"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn tell_lines_read_with_the_item_they_start_with() {
    assert_eq!(
        lines("TELL DESK: loops | #533 is half done in ui/desk/thread.js. Land it first?"),
        [Line::Tell { to: Some("loops".into()), item: Some("533".into()), text: "#533 is half done in ui/desk/thread.js. Land it first?".into() }]
    );
    assert_eq!(lines("- **TELL DESKS: #509 moves hub/desk_*.rs for 2 hours | hold new work there**"), [Line::Tell { to: None, item: Some("509".into()), text: "#509 moves hub/desk_*.rs for 2 hours | hold new work there".into() }]);
    assert!(lines("`TELL DESK: <Desk's name> | <words>`").is_empty() && lines("TELL DESK: loops").is_empty() && lines("TELL DESK: | words").is_empty());
}

#[test]
fn tell_desk_reaches_the_other_lead_as_the_band_and_is_noted_on_both_desks() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    let (_, lead_c) = elsewhere(&w);
    ends(&w, &lead_a, "ITEM: task | Fix the scraper");
    let id = item(&desk(&w, &a), "Fix the scraper")["id"].as_str().unwrap().to_string();
    assert_eq!(answer(&w, &lead_a, &format!("TELL DESK: feature b | #{id} is 20 min from landing. Land it first?")), "Told: Feature B.");
    let got = bands_to(&w, &lead_b);
    assert_eq!(got.len(), 1, "{got:?}");
    let band = got[0].rsplit("\n\n[From another Desk: ").next().unwrap();
    let words = format!("#{id} is 20 min from landing. Land it first?");
    assert!(band.starts_with("Feature A · lead ") && band.contains(&format!(" · about #{id}]\n{words}\n\n(To answer: TELL DESK: Feature A | <your words>.)")), "{band}");
    assert!(got[0].starts_with("<desk "), "after its Desk's summary, as Cue's words to a lead go: {}", got[0]);
    assert!(bands_to(&w, &lead_c).is_empty() && bands_to(&w, &lead_a).is_empty(), "no one else hears it");
    assert!(decisions(&w, &a).contains(&format!("Told Feature B's lead: {words}")), "{:?}", decisions(&w, &a));
    assert!(decisions(&w, &b).contains(&format!("Feature A's lead told this Desk: {words}")), "{:?}", decisions(&w, &b));
    let kept = w.hub().read(|st| st.desk.bands.clone());
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].from.as_str(), kept[0].to.as_str(), kept[0].item.as_deref(), kept[0].text.as_str(), kept[0].ask, kept[0].answered), (a.as_str(), b.as_str(), Some(id.as_str()), words.as_str(), true, 0));
}

#[test]
fn tell_desks_reaches_every_other_lead_on_the_repository() {
    let w = World::new();
    let (_, lead_a) = start(&w, "Feature A");
    let (_, lead_b) = start(&w, "Feature B");
    let (_, lead_d) = start(&w, "Docs");
    let (_, lead_c) = elsewhere(&w);
    assert_eq!(answer(&w, &lead_a, "TELL DESKS: moving hub/desk_*.rs for about 2 hours. Hold new work there."), "Told: Docs, Feature B.");
    for lead in [&lead_b, &lead_d] {
        let got = bands_to(&w, lead);
        assert!(got.len() == 1 && got[0].contains("]\nmoving hub/desk_*.rs for about 2 hours. Hold new work there.\n\n(To answer: TELL DESK: Feature A |"), "{got:?}");
        assert!(!got[0].contains(" · about #"), "no item named");
    }
    assert!(bands_to(&w, &lead_c).is_empty(), "a Desk on another repository isn't told");
}

#[test]
fn tells_cue_cant_send_are_refused_with_what_to_do() {
    let w = World::new();
    let (_, lead_a) = start(&w, "Feature A");
    assert_eq!(answer(&w, &lead_a, "TELL DESKS: heads up"), "Refused: TELL DESKS: no other Desk with a lead is on this repository. You can carry on: nobody else works on this code.");
    assert_eq!(answer(&w, &lead_a, "TELL DESK: Elsewhere | heads up"), "Refused: TELL DESK Elsewhere: no other Desk has a lead. You can carry on: nobody else works here.");
    let (_, lead_c) = elsewhere(&w);
    let (_, lead_b) = start(&w, "Feature B");
    assert_eq!(answer(&w, &lead_a, "TELL DESK: Nowhere | heads up"), "Refused: TELL DESK Nowhere: no such Desk. You can tell one of these: Feature B, Elsewhere.");
    assert_eq!(answer(&w, &lead_a, "TELL DESK: Feature A | heads up"), "Refused: TELL DESK Feature A: it's your own Desk. You can tell another Desk: Feature B, Elsewhere.");
    assert!(bands_to(&w, &lead_b).is_empty() && bands_to(&w, &lead_c).is_empty(), "nothing refused went");
    assert!(w.hub().read(|st| st.desk.bands.is_empty()));
}

#[test]
fn a_hold_tells_every_other_lead_on_the_repository() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    let (_, lead_c) = elsewhere(&w);
    ends(&w, &lead_a, "ITEM: task | Move the Desk files\nHOLD: #new | area: hub/desk_*.rs, ui/desk_*.js | till: it lands | why: the move");
    let id = item(&desk(&w, &a), "Move the Desk files")["id"].as_str().unwrap().to_string();
    let held = sent_to(&w, &lead_a).into_iter().find(|t| t.starts_with("Held:")).unwrap();
    assert!(held.ends_with(" Told Feature B. No item on another Desk has changed a held file yet."), "{held}");
    let got = bands_to(&w, &lead_b);
    assert!(got.len() == 1 && got[0].contains(&format!(" · about #{id}]\nFeature A holds hub/desk_*.rs, ui/desk_*.js for #{id} till it lands (the move)\n\n")), "{got:?}");
    assert!(bands_to(&w, &lead_c).is_empty());
    assert!(decisions(&w, &b).iter().any(|d| d.starts_with("Feature A's lead told this Desk: Feature A holds")), "{:?}", decisions(&w, &b));
    let kept = w.hub().read(|st| st.desk.bands.clone());
    assert!(kept.len() == 1 && !kept[0].ask, "a heads-up, not a question: {kept:?}");
}

#[test]
fn a_tell_back_answers_the_open_bands_from_that_desk_and_bands_survive_a_relaunch() {
    let mut w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    let (d, lead_d) = start(&w, "Docs");
    ends(&w, &lead_a, "TELL DESK: Feature B | Land yours first?");
    ends(&w, &lead_a, "TELL DESK: Docs | And yours?");
    let open = |w: &World, from: &str, to: &str| w.hub().read(|st| st.desk.bands.iter().filter(|x| x.from == from && x.to == to && x.ask && x.answered == 0).count());
    assert_eq!((open(&w, &a, &b), open(&w, &a, &d)), (1, 1));
    w.advance(60_000);
    assert_eq!(answer(&w, &lead_b, "TELL DESK: Feature A | Yes, land first."), "Told: Feature A.");
    assert_eq!((open(&w, &a, &b), open(&w, &a, &d), open(&w, &b, &a)), (0, 1, 1), "B's answer closes A's band to B only, and is a band of its own");
    assert!(bands_to(&w, &lead_a).iter().any(|t| t.contains("]\nYes, land first.")));
    let _ = lead_d;
    w.relaunch();
    assert_eq!((open(&w, &a, &b), open(&w, &a, &d), open(&w, &b, &a)), (0, 1, 1), "kept over a relaunch");
}

#[test]
fn both_desks_views_carry_the_band_and_whether_it_was_answered() {
    // Both leads' chats draw the band from these (#640): the sender's TELL DESK line and the receiver's message.
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    let (c, _) = elsewhere(&w);
    answer(&w, &lead_a, "TELL DESK: Feature B | Can your work wait 30 min?");
    let of = |d: &str| desk(&w, d)["bands"].as_array().cloned().unwrap_or_default();
    for d in [&a, &b] {
        let got = of(d);
        assert_eq!(got.len(), 1, "{d}: {got:?}");
        assert_eq!((got[0]["from"].as_str(), got[0]["to"].as_str(), got[0]["text"].as_str(), got[0]["answered"].as_u64()), (Some(a.as_str()), Some(b.as_str()), Some("Can your work wait 30 min?"), Some(0)));
    }
    assert!(of(&c).is_empty(), "a Desk that wasn't told has none");
    answer(&w, &lead_b, "TELL DESK: Feature A | Yes, after yours lands.");
    let got = of(&a);
    assert_eq!(got.len(), 2, "{got:?}");
    let asked = got.iter().find(|x| x["from"] == a.as_str()).unwrap();
    assert!(asked["answered"].as_u64().unwrap() > 0, "answered once B's lead told A back: {asked}");
}

// ---------- #1123: every message from another Desk shows on the Desk as a band till you dismiss it ----------

/// The bands Desk `d` shows from other Desks (its view's bands to it, not dismissed).
fn shown(w: &World, d: &str) -> Vec<serde_json::Value> {
    desk(w, d)["bands"].as_array().cloned().unwrap_or_default().into_iter().filter(|b| b["to"] == d && b["seen"].as_u64() == Some(0)).collect()
}

/// A session in Desk `d`'s folder holding an item there: (session, its name).
fn holder_on(w: &World, d: &str, title: &str) -> (String, String) {
    use crate::hosted::HostedEvent;
    let folder = w.hub().read(|st| st.desk.spaces.get(d).map(|s| s.folder.clone())).unwrap();
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", &folder, "hello", "web-work", &opts).unwrap();
    let h = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&h, HostedEvent::Taken { text: "hello".into() });
    let log = w.hub().session_origin(&h).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        crate::testing::Transcript::at(&log).prompt("hello");
    }
    ends(w, &h, "Hi.");
    let it = w.hub().desk_add(d, "bug", title, "", Some(&h)).unwrap();
    w.hub().desk_set_state(&it.id, "working");
    w.settle();
    let name = w.hub().read(|st| st.sessions.get(&h).map(crate::desk::hub::core::desk::shown_name)).unwrap();
    (h, name)
}

#[test]
fn a_tell_desk_on_the_same_repository_or_another_shows_as_a_band_till_dismissed() {
    let mut w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, _) = start(&w, "Feature B");
    let (c, lead_c) = elsewhere(&w);
    assert_eq!(answer(&w, &lead_a, "TELL DESK: Feature B | Land yours first?"), "Told: Feature B.");
    assert_eq!(answer(&w, &lead_a, "TELL DESK: Elsewhere | Your API changes Tuesday."), "Told: Elsewhere.", "a Desk on another repository is told too");
    assert!(bands_to(&w, &lead_c).iter().any(|t| t.contains("]\nYour API changes Tuesday.")), "its lead still gets it in its chat");
    for (d, words) in [(&b, "Land yours first?"), (&c, "Your API changes Tuesday.")] {
        let got = shown(&w, d);
        assert_eq!(got.len(), 1, "{d}: {got:?}");
        assert_eq!((got[0]["text"].as_str(), got[0]["from"].as_str(), got[0]["from_desk"].as_str(), got[0]["kind"].as_str()), (Some(words), Some(a.as_str()), Some("Feature A"), Some("")));
        assert!(!got[0]["from_project"].as_str().unwrap_or("").is_empty() && !got[0]["by"].as_str().unwrap_or("").is_empty(), "names its project and lead: {}", got[0]);
    }
    assert!(decisions(&w, &c).contains(&"Feature A's lead told this Desk: Your API changes Tuesday.".to_string()), "in its Activity: {:?}", decisions(&w, &c));
    assert!(shown(&w, &a).is_empty(), "the sender's Desk shows none");
    // A day on, not dismissed: still there, over a relaunch.
    w.advance(2 * crate::desk::tell::BAND_KEEP_MS);
    w.relaunch();
    assert_eq!((shown(&w, &b).len(), shown(&w, &c).len()), (1, 1));
    assert!(w.hub().desk_band_seen(&b, "").is_ok());
    assert!(shown(&w, &b).is_empty() && shown(&w, &c).len() == 1, "Dismiss on B's Desk dismisses B's only");
    let key = format!("{}>{}@{}", a, c, shown(&w, &c)[0]["at"].as_u64().unwrap());
    assert!(w.hub().desk_band_seen(&c, &key).is_ok());
    assert!(w.hub().desk_band_seen(&c, &key).is_err(), "nothing left to dismiss");
    w.relaunch();
    assert!(shown(&w, &b).is_empty() && shown(&w, &c).is_empty(), "dismissed stays dismissed");
}

#[test]
fn a_note_on_this_desks_item_from_another_desks_session_shows_as_a_band() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, _) = elsewhere(&w);
    let (h, name) = holder_on(&w, &b, "Their work");
    ends(&w, &lead_a, "ITEM: bug | Say Cue, not hosted");
    let id = item(&desk(&w, &a), "Say Cue, not hosted")["id"].as_str().unwrap().to_string();
    ends(&w, &h, &format!("TO LEAD: #{id} | Please pass this design note on: colour dots for Desks."));
    w.settle();
    assert!(sent_to(&w, &lead_a).iter().any(|t| t.contains(&format!("From {name} on #{id}")) && t.contains("colour dots for Desks.")), "the lead still gets it: {:?}", sent_to(&w, &lead_a));
    let got = shown(&w, &a);
    assert_eq!(got.len(), 1, "{got:?}");
    let g = &got[0];
    assert_eq!((g["kind"].as_str(), g["from"].as_str(), g["from_desk"].as_str(), g["by"].as_str(), g["sid"].as_str(), g["item"].as_str()), (Some("note"), Some(b.as_str()), Some("Elsewhere"), Some(name.as_str()), Some(h.as_str()), Some(id.as_str())));
    assert_eq!(g["from_project"].as_str(), Some("elsewhere"), "{g}");
    assert!(decisions(&w, &a).iter().any(|d| d.starts_with(&format!("Note from {name} (Elsewhere Desk · elsewhere) on #{id}: Please pass"))), "in its Activity: {:?}", decisions(&w, &a));
    assert!(shown(&w, &b).is_empty(), "nothing on the sender's own Desk");
    // A holder's TO LEAD on its own Desk's item is no band.
    ends(&w, &h, "TO LEAD: the work is half done");
    w.settle();
    assert!(shown(&w, &b).is_empty() && shown(&w, &a).len() == 1);
}

#[test]
fn a_lead_note_on_another_desks_item_shows_there_as_a_band() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, _) = start(&w, "Feature B");
    let (_h, _) = holder_on(&w, &b, "Loop folder");
    let id = item(&desk(&w, &b), "Loop folder")["id"].as_str().unwrap().to_string();
    ends(&w, &lead_a, &format!("NOTE: #{id} | use the loop's own folder"));
    w.settle();
    let got = shown(&w, &b);
    assert!(got.len() == 1 && got[0]["kind"] == "note" && got[0]["from"] == a.as_str() && got[0]["text"] == "use the loop's own folder", "{got:?}");
}

#[test]
fn messages_from_other_desks_from_before_bands_show_once() {
    let mut w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = elsewhere(&w);
    let (h, name) = holder_on(&w, &b, "Their work");
    ends(&w, &lead_a, "ITEM: bug | Say Cue, not hosted");
    let id = item(&desk(&w, &a), "Say Cue, not hosted")["id"].as_str().unwrap().to_string();
    ends(&w, &h, &format!("TO LEAD: #{id} | An old design note."));
    ends(&w, &lead_b, "TELL DESK: Feature A | An old heads-up.");
    w.settle();
    // As before #1123: Cue kept none of them as bands, only what it handed the lead.
    w.relaunch();
    crate::db::desk_bands_forget();
    w.hub().write(|st| st.desk.bands.clear());
    w.relaunch();
    let got = shown(&w, &a);
    let texts: Vec<&str> = got.iter().filter_map(|b| b["text"].as_str()).collect();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(texts.contains(&"An old design note.") && texts.contains(&"An old heads-up."), "{texts:?}");
    let note = got.iter().find(|b| b["kind"] == "note").unwrap();
    assert_eq!((note["by"].as_str(), note["from"].as_str(), note["item"].as_str()), (Some(name.as_str()), Some(b.as_str()), Some(id.as_str())));
    let tell = got.iter().find(|b| b["kind"] == "").unwrap();
    assert_eq!((tell["from"].as_str(), tell["from_desk"].as_str()), (Some(b.as_str()), Some("Elsewhere")));
    w.relaunch();
    assert_eq!(shown(&w, &a).len(), 2, "once: not again on the next launch");
    w.hub().desk_band_seen(&a, "").unwrap();
    w.relaunch();
    assert!(shown(&w, &a).is_empty(), "dismissed, not brought back");
}
