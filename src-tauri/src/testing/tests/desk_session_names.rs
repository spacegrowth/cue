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
}

/// #1776: a session given a second item while still under the name Cue gave it takes a name from that item, with that
/// item's number on it, in the window, on its items and in the Desk block; one you renamed keeps your name.
#[test]
fn a_sessions_name_follows_its_second_item_unless_you_named_it() {
    for yours in [false, true] {
        let w = World::new();
        let (_, project) = holder(&w);
        let l = new_lead(&w, &project);
        ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: nobody's near it");
        w.settle();
        let (sid, name, no) = held(&w, &project, "Typo in the footer");
        assert_eq!(name, "Typo footer");
        if yours {
            w.hub().rename(&sid, "Footer fixes").unwrap();
        }
        ends(&w, &sid, &format!("DONE: #{no}"));
        w.settle();
        // Given its next item (as a route to it once it's free does).
        let next = w.hub().desk_add(&project, "", "Header colour drifts on scroll", "", None).unwrap();
        w.hub().desk_give(&next.id, &sid).unwrap();
        w.settle();
        w.hub().desk_name_old_sessions();
        let it = item(&desk(&w, &project), "Header colour drifts on scroll").clone();
        let second = it["id"].as_str().unwrap().to_string();
        assert_eq!(it["holder"]["sid"].as_str(), Some(sid.as_str()), "{it}");
        let s = w.snapshot().session(&sid).clone();
        let block = w.hub().desk_summary(&project, &l, false).0;
        if yours {
            assert_eq!((s["name"].as_str(), s["item_no"].as_str()), (Some("Footer fixes"), Some(no.as_str())), "your name is kept: {s}");
            continue;
        }
        assert_eq!((s["name"].as_str(), s["item_no"].as_str()), (Some("Header colour drifts scroll"), Some(second.as_str())), "{s}");
        let it = item(&desk(&w, &project), "Header colour drifts on scroll").clone();
        assert_eq!(it["holder"]["name"], "Header colour drifts scroll", "{it}");
        assert!(block.contains("Header colour drifts scroll"), "{block}");
        // Once is enough: the next tick leaves it be.
        w.hub().desk_name_old_sessions();
        assert_eq!(w.snapshot().session(&sid)["name"], "Header colour drifts scroll");
    }
}

/// A holder renamed, then closed: its item still says its new name (the Desk and its block), and a route back to it
/// by its new name or its old "<project>-<n>" finds it, not "has left".
#[test]
fn a_renamed_holder_that_closes_keeps_its_new_name_on_its_item_and_both_names_route_back() {
    for by in ["new", "old"] {
        let w = World::new();
        let (_, project) = holder(&w);
        let l = new_lead(&w, &project);
        ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: nobody's near it");
        w.settle();
        let (sid, _, no) = held(&w, &project, "Typo in the footer");
        ends(&w, &sid, &format!("DONE: #{no}"));
        w.settle();
        w.hub().rename(&sid, "Footer fixes").unwrap();
        w.hub().forget(&sid);
        w.settle();
        assert!(w.hub().read(|st| st.sessions.get(&sid).is_none()), "closed");
        let it = item(&desk(&w, &project), "Typo in the footer").clone();
        assert_eq!(it["holder"]["name"], "Footer fixes", "{by}: {it}");
        let block = w.hub().desk_summary(&project, &l, false).0;
        assert!(!block.contains("Typo footer"), "{by}: never its name from before: {block}");
        let to = if by == "new" { "Footer fixes".to_string() } else { format!("{project}-{no}") };
        let at = super::desk::sent_to(&w, &l).len();
        ends(&w, &l, &format!("ROUTE: #{no} -> {to} | why: the shadow is gone too"));
        w.settle();
        let told = super::desk::sent_to(&w, &l)[at..].join("\n");
        assert!(!told.contains("Refused"), "{by}: {told}");
        assert_eq!(item(&desk(&w, &project), "Typo in the footer")["state"], "working", "{by}: {told}");
    }
}

/// A holder renamed before this was followed (or by its agent itself): the next tick puts its name and number on its
/// items, so they're right before it closes.
#[test]
fn an_item_still_saying_its_holders_earlier_name_is_brought_up_to_date() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: nobody's near it");
    w.settle();
    let (sid, _, no) = held(&w, &project, "Typo in the footer");
    w.hub().write(|st| st.sessions.get_mut(&sid).unwrap().name = "Footer fixes".into());
    w.hub().write(|st| st.desk.items.iter_mut().filter_map(|i| i.holder.as_mut()).for_each(|h| h.item_no.clear()));
    w.hub().desk_name_old_sessions();
    let saved = w.hub().read(|st| st.desk.item(&no).and_then(|i| i.holder.clone())).unwrap();
    assert_eq!((saved.name.as_str(), saved.item_no.as_str()), ("Footer fixes", no.as_str()));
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
