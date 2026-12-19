//! #1722: a Desk session is named for its work ("Typo footer"), not "<project>-<id>": two like titles keep apart by
//! their number, an open session under its old name is renamed once, a name you give is kept, and a route by the old
//! name still reaches it.

use super::desk::{desk, ends, holder, item, new_lead};
use crate::desk::hub::core::desk::resolve;
use crate::testing::World;

/// The session holding the item titled `title` on `project`'s Desk: (its id, the name it goes by, its item number).
fn held(w: &World, project: &str, title: &str) -> (String, String, String) {
    let it = item(&desk(w, project), title).clone();
    let sid = it["holder"]["sid"].as_str().unwrap_or_default().to_string();
    let s = w.snapshot().session(&sid).clone();
    (sid, it["holder"]["name"].as_str().unwrap_or_default().to_string(), s["item_no"].as_str().unwrap_or_default().to_string())
}

#[test]
fn a_new_session_is_named_for_its_items_work_with_its_number_kept() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Pi sessions miss their MCP servers\nROUTE: #new -> new | why: nobody's near it");
    w.settle();
    let id = item(&desk(&w, &project), "Pi sessions miss their MCP servers")["id"].as_str().unwrap().to_string();
    let (sid, name, no) = held(&w, &project, "Pi sessions miss their MCP servers");
    assert_eq!((name.as_str(), no.as_str()), ("Pi sessions miss MCP", id.as_str()));
    assert_eq!(w.snapshot().session(&sid)["name"], "Pi sessions miss MCP", "the window's list shows the same name");
}

#[test]
fn two_like_titles_keep_apart_by_their_item_numbers() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Hook watcher race on start\nROUTE: #new -> new | why: nobody's near it");
    w.settle();
    ends(&w, &l, "ITEM: Hook watcher race on start, again\nROUTE: #new -> new | why: nobody's near it");
    w.settle();
    let (a, first, _) = held(&w, &project, "Hook watcher race on start");
    let (b, second, no) = held(&w, &project, "Hook watcher race on start, again");
    assert_ne!(a, b);
    assert_eq!(first, "Hook watcher race start");
    assert_eq!(second, format!("Hook watcher race start {no}"), "the second goes by its number too");
    // Each reached by its own name, and by its old one.
    w.hub().read(|st| {
        assert_eq!(resolve(st, &project, &first).map(|h| h.sid), Some(a.clone()));
        assert_eq!(resolve(st, &project, &second).map(|h| h.sid), Some(b.clone()));
        assert_eq!(resolve(st, &project, &format!("{project}-{no}")).map(|h| h.sid), Some(b.clone()), "the old <project>-<n> still works");
        assert_eq!(resolve(st, &project, &format!("{first} (#{no})")).map(|h| h.sid), Some(b.clone()), "its name with its number");
    });
}

#[test]
fn a_route_by_the_old_name_or_the_new_reaches_the_session() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: nobody's near it");
    w.settle();
    let (sid, name, no) = held(&w, &project, "Typo in the footer");
    assert_eq!(name, "Typo footer");
    ends(&w, &sid, &format!("DONE: #{no}"));
    w.settle();
    // The lead still says "<project>-<n>": the item goes to that session, and it keeps its name.
    ends(&w, &l, &format!("ITEM: Footer colour\nROUTE: #new -> {project}-{no} | why: it knows the footer"));
    w.settle();
    let it = item(&desk(&w, &project), "Footer colour").clone();
    let told = super::desk::sent_to(&w, &l).join("\n");
    assert!(it.to_string().contains("Typo footer"), "{it}\n{told}");
    w.hub().read(|st| assert_eq!(resolve(st, &project, "typo footer").map(|h| h.sid), Some(sid.clone()), "by its new name, any case"));
    assert_eq!(w.snapshot().session(&sid)["name"], "Typo footer", "taking another item, it keeps its name");
}

#[test]
fn an_open_session_under_its_old_name_is_renamed_once_and_yours_is_kept() {
    let w = World::new();
    let (h, project) = holder(&w);
    let it = w.hub().desk_add(&project, "", "Hook watcher race", "", None).unwrap();
    // A session started before #1722: named "<project>-<id>", nothing else on it.
    w.hub().rename(&h, &format!("{project}-{}", it.id)).unwrap();
    w.hub().desk_name_old_sessions();
    let s = w.snapshot().session(&h).clone();
    assert_eq!((s["name"].as_str(), s["item_no"].as_str()), (Some("Hook watcher race"), Some(it.id.as_str())), "{s}");
    w.hub().read(|st| assert_eq!(resolve(st, &project, &format!("{project}-{}", it.id)).map(|x| x.sid), Some(h.clone()), "its old name still reaches it"));
    // Renamed by you, even to its old name: kept.
    w.hub().rename(&h, &format!("{project}-{}", it.id)).unwrap();
    w.hub().desk_name_old_sessions();
    assert_eq!(w.snapshot().session(&h)["name"].as_str(), Some(format!("{project}-{}", it.id).as_str()));
    // A session called like that for no item on the Desk isn't touched.
    let other = super::desk::second(&w, &format!("{project}-99999"));
    w.hub().desk_name_old_sessions();
    assert_eq!(w.snapshot().session(&other)["name"].as_str(), Some(format!("{project}-99999").as_str()));
}
