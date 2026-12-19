//! A Desk's lead hears only its own project (#1238): nothing of Cue's own Desk (its items, notes, lead, the rule to
//! file items for Cue's controls, the skills' old "cue-desk" name) reaches the lead of another project's Desk.

use super::desk::{desk, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::World;

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// A Desk for a new folder `name` in the test home (`cue_source`: that folder holds this Cue's source): its id and lead.
fn desk_in(w: &World, name: &str, cue_source: bool) -> (String, String) {
    let folder = w.home().join(name);
    std::fs::create_dir_all(folder.join("src-tauri")).unwrap();
    if cue_source {
        std::fs::write(folder.join("src-tauri/tauri.conf.json"), r#"{ "identifier": "dev.spacegrowth.cue" }"#).unwrap();
    }
    let r = crate::ipc::desk_start_named(w.hub(), &folder.to_string_lossy(), true, Some(name)).unwrap();
    (r["id"].as_str().unwrap().into(), r["sid"].as_str().unwrap().into())
}

/// Words of Cue's own Desk that must never reach another project's lead.
const CUE_OWN: &[&str] = &["cue-desk", "(Cue Desk)", "install.sh", "#952", "add an ITEM for that control"];

#[test]
fn the_rules_every_lead_reads_name_nothing_of_cues_own_desk() {
    let all = crate::desk::hub::lead::fits::Moment { new_items: true, to_check: true, asks: true, asking: true, prompt: true, stuck: true, copy_wait: true, landing_line: true, waiting_after: true, paused: true, parked: true, picks: true, other_desks: true, machines: true, after_landing: true };
    let forms: Vec<String> = crate::desk::hub::lead::fits::forms(&all).into_iter().map(|(_, l)| l).collect();
    let mut texts = vec![crate::desk::lead_skills::whole(), crate::desk::ROUTING_GUIDANCE.to_string(), forms.join("\n")];
    texts.extend(crate::desk::lead_skills::SKILLS.iter().map(|s| format!("{}\n{}", s.about, s.body)));
    for t in &texts {
        for w in CUE_OWN {
            assert!(!t.contains(w), "{w:?} in a lead's rules:\n{t}");
        }
    }
    // A lead started before the rename still opens a skill by its old name.
    assert!(crate::desk::lead_skills::body("cue-desk:landing").is_some() && crate::desk::lead_skills::body("desk:landing").is_some());
}

#[test]
fn another_projects_lead_hears_nothing_of_cues_own_desk() {
    let w = World::new();
    let (cue, cue_lead) = desk_in(&w, "cue-own", true);
    let (shop, shop_lead) = desk_in(&w, "shop", false);
    ends(&w, &cue_lead, "ITEM: bug | Notch dot blinks twice | you'll see: the dot blinks once | done when: a test\nITEM: task | Release zebra build | you'll see: zebra | done when: zebra");
    ends(&w, &shop_lead, "ITEM: bug | Basket total rounds wrong | you'll see: the right total | done when: a test");
    let cue_item = desk(&w, &cue)["items"][0]["id"].as_str().unwrap().to_string();
    ends(&w, &cue_lead, &format!("NOTE: #{cue_item} | check the notch on the zebra screen"));
    crate::ipc::desk_send_with(w.hub(), &cue, "What's left on the notch?").unwrap();
    w.settle();
    crate::ipc::desk_send_with(w.hub(), &shop, "What's left?").unwrap();
    w.settle();

    let cue_name = w.snapshot().session(&cue_lead)["claude_name"].as_str().unwrap_or_default().to_string();
    let shop_said = sent_to(&w, &shop_lead).join("\n---\n");
    let shop_summary = w.hub().desk_summary(&shop, &shop_lead, true).0;
    assert!(shop_said.contains("Basket total") && shop_summary.contains("Basket total"), "its own items are there:\n{shop_said}");
    for t in [&shop_said, &shop_summary] {
        for w in ["Notch dot", "zebra", "notch", "cue-own"].iter().chain(CUE_OWN).chain([crate::desk::hub::lead::run::OWN_CONTROLS].iter()) {
            assert!(!t.contains(w), "{w:?} reached the shop Desk's lead:\n{t}");
        }
        assert!(cue_name.is_empty() || !t.contains(&cue_name), "Cue's lead {cue_name} named on the shop Desk:\n{t}");
    }
    // Cue's own Desk is told to file items for the controls it lacks; only it.
    let cue_summary = w.hub().desk_summary(&cue, &cue_lead, true).0;
    assert!(cue_summary.contains(crate::desk::hub::lead::run::OWN_CONTROLS) && cue_summary.contains("Notch dot"), "{cue_summary}");
}
