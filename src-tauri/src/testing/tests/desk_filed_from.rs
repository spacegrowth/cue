//! An item the lead files answering your message keeps that message (#1634): your words and your picture on the
//! item, the picture kept past the week's clearing, the Desk block saying so, and its holder's brief carrying your
//! words with the picture sent as a picture, not only as a path. One filed from Cue's words has none.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::World;

fn png() -> crate::model::Upload {
    use base64::Engine;
    crate::model::Upload { name: "shot.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b"a png")) }
}

#[test]
fn an_item_filed_from_your_message_keeps_your_words_and_picture_and_its_brief_sends_them() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let words = "The header jumps when I scroll,\nsee the shot";
    crate::ipc::desk_send_images(w.hub(), &project, words, &[png()]).unwrap();
    let message = sent_to(&w, &l).pop().unwrap();
    w.hosted_says(&l, HostedEvent::Taken { text: message });
    w.settle();
    ends(&w, &l, "Filed it.\nITEM: bug | Header jumps | you'll see: the header stays put | done when: a test scrolls it");
    let d = desk(&w, &project);
    let it = item(&d, "Header jumps").clone();
    let from = &it["filed_from"];
    assert_eq!(from["text"], words, "{it}");
    let pics: Vec<String> = from["images"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().to_string()).collect();
    assert_eq!(pics.len(), 1, "{from}");
    assert!(pics[0].contains("/uploads/kept/msg-") && std::fs::read(&pics[0]).unwrap() == b"a png", "kept: {}", pics[0]);
    // Its holder's brief: your words quoted, the picture sent as a picture (its line taken off, its path after the
    // words as a terminal is sent one).
    let id = it["id"].as_str().unwrap().to_string();
    ends(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: it knows the header"));
    let brief = sent_to(&w, &h).into_iter().rev().find(|t| t.contains(&format!("Desk item #{id}"))).unwrap();
    assert!(brief.contains("Filed from the owner's message:\n> The header jumps when I scroll,\n> see the shot"), "{brief}");
    assert!(!brief.contains("Pictures you attached:") && brief.contains(&pics[0]), "{brief}");
    let thread = w.snapshot().find(&h).unwrap()["thread"].clone();
    let handed = thread.as_array().unwrap().iter().rev().find(|e| e["text"].as_str().unwrap_or("").contains(&format!("Desk item #{id}"))).unwrap().clone();
    assert_eq!(handed["images"].as_array().map(Vec::len), Some(1), "shown in its chat: {handed}");
    // The lead's block says where it came from.
    crate::ipc::desk_send_with(w.hub(), &project, &format!("how is #{id}?")).unwrap();
    let block = sent_to(&w, &l).pop().unwrap();
    assert!(block.contains("filed from the owner's message: \"The header jumps when I scroll, see the shot\" (+1 picture)"), "{block}");
}

#[test]
fn an_item_filed_from_cues_words_has_no_message_of_yours() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: bug | Logo blurs | you'll see: it's sharp | done when: a test");
    let d = desk(&w, &project);
    assert!(item(&d, "Logo blurs")["filed_from"].is_null());
}
