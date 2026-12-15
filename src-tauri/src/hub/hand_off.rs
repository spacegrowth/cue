//! A hand-off note asked for ahead of a waiting session's cache running out (cache_tick found it due), held
//! back wherever typing could land on something of yours.

use super::*;

/// How long since a draft was last written to that it still counts as being typed, and holds an ask or a compaction.
const DRAFT_TYPING_MS: u64 = 10 * 60_000;

impl Hub {
    /// Ask a waiting session for its hand-off note before its cache runs out (cache_tick found it due), unless
    /// typing now could land on something of yours: a draft in Cue's box, anything typed in its terminal's
    /// box (or a box Cue can't see: only a tmux pane's screen can be read), or a turn under way. Nor while its
    /// background agents work: the note would be stale in minutes. What held it is counted (insight_events).
    /// `compact`: the Desk compacts it in place instead (#1291), with this why on its Desk; held by the same rules.
    pub(super) fn hand_off_ahead(&self, o: &Origin, tokens: u64, by: u8, compact: Option<&str>) {
        let sid = &o.session_id;
        let held = |why: &str| crate::hub::record_insight(sid, "ahead", "held", why, tokens);
        // A message of yours on its way counts too (kept in Cue for it, queued, or sent and not taken yet): the ask
        // would go in its place, or your message would wait on it (#1362).
        let busy = self.read(|st| {
            let on_its_way = st.sessions.get(sid).is_some_and(|s| s.queued.is_some()) || st.sessions.has_unread(sid);
            st.sessions.state(sid).as_deref() != Some("waiting") || st.sessions.compacting_since(sid) > 0 || st.sessions.held(sid).is_some() || on_its_way
        });
        if busy {
            return held("busy");
        }
        if crate::steps::running_background(&o.transcript_path) > 0 {
            return held("agents");
        }
        // A draft you're typing in Cue's box. One left untouched for a while isn't on its way: it held the Desk lead's
        // compaction for days while the lead grew to 467k (#1362).
        if crate::db::draft_typed_since(&format!("s:{sid}"), now_ms().saturating_sub(DRAFT_TYPING_MS)) {
            return held("draft");
        }
        // A hosted session has no terminal box to land on: Cue's box (the draft) is all there is. One in a terminal:
        // its box read off its screen (tmux, iTerm, Terminal.app), held when it can't be read.
        if !o.hosted {
            match self.keys().box_empty(o) {
                Some(true) => {}
                Some(false) => return held("typed"),
                None => return held("unseen"),
            }
        }
        if let Some(why) = compact {
            return match self.session_command_line(sid, crate::hub::cache_tick::COMPACT_ASK) {
                Err(e) => held(&e),
                Ok(_) => {
                    crate::hub::record_insight(sid, "compact", "typed", if by == crate::hub::AHEAD_DESK { "desk" } else { "full" }, tokens);
                    self.desk_cue_compacted(sid, why);
                }
            };
        }
        let k = crate::desk::hub::lead::run::context_k(tokens);
        match crate::hub::handoff_cue_ahead(self, sid, by) {
            Err(e) => held(&e),
            // Asked by the Desk's rules (only once its compacting failed, #1291): its Desk says so.
            Ok(_) if by == crate::hub::AHEAD_DESK || by == crate::hub::AHEAD_FULL => self.desk_cue_asked(sid, &format!("{k}, compacting failed")),
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Claude Code log whose last reply came `ago_ms` ago with `context` tokens, cached for `ttl_s`.
    fn cached_log(path: &std::path::Path, ago_ms: u64, context: u64, ttl_s: u64) {
        crate::testing::Transcript::at(path).cached_reply(ago_ms, context, ttl_s);
    }

    #[test]
    fn a_hand_off_goes_ahead_only_where_you_turned_it_on_and_holds_where_typing_could_hurt() {
        let dir = std::env::temp_dir().join(format!("cue-ahead-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let hub = Hub::new(None);
        let hour = 3_600_000;
        // A session waiting on you, its log as given: its card is up.
        let waiting = |sid: &str, ago_ms: u64, context: u64, ttl_s: u64| -> Origin {
            let path = dir.join(format!("{sid}.jsonl"));
            cached_log(&path, ago_ms, context, ttl_s);
            let o = Origin { session_id: sid.into(), harness: "claude".into(), cwd: "/x/proj".into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
            hub.event(o.clone(), "stopped", "Done.".into(), vec![], "");
            o
        };
        let events = |sid: &str| crate::db::insight_events_of(sid).into_iter().filter(|(r, ..)| r == "ahead").map(|(_, a, d)| format!("{a}:{d}")).collect::<Vec<_>>();
        // 60 s left of an hour's cache, 150k (under what Claude Code idle-compacts itself: config::idle_compacts): due. Ticked, but Cue can't see its box (no tmux pane): held, once.
        let a = waiting("a1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("a1", true);
        // Not ticked, Settings off (its default): nothing.
        waiting("b1", hour - 60_000, 150_000, 3600);
        // Ticked, but a 5-minute cache: the button only.
        let c = waiting("c1", 4 * 60_000, 150_000, 300);
        crate::db::ahead_watch("c1", true);
        // Ticked, but 20 minutes left: not yet.
        waiting("d1", 40 * 60_000, 150_000, 3600);
        crate::db::ahead_watch("d1", true);
        // Ticked, a note already written ahead: not again.
        waiting("e1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("e1", true);
        crate::db::handoff_sent("e1", crate::hub::CUE_HANDOFF, false, crate::hub::AHEAD_SESSION);
        // Ticked, but it already continued in a fresh session (still open, its cache renewed by the note): never
        // again, a second note would write over where it continued.
        waiting("k1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("k1", true);
        crate::db::handoff_sent("k1", crate::hub::CUE_HANDOFF, false, crate::hub::AHEAD_SESSION);
        crate::db::handoff_continued("k1", "k2");
        // Ticked, but it's asking you something now: held as busy.
        let f = waiting("f1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("f1", true);
        hub.write(|st| st.sessions.mark(&f, "deciding", None));
        // Ticked, and you've a draft in Cue's box for it: held.
        waiting("g1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("g1", true);
        crate::db::set_draft("s:g1", "half a thought", &serde_json::json!([]));
        // Ticked, and put off for later (Need to decide): leaving it is when a note pays, so it's still due.
        waiting("l1", hour - 60_000, 150_000, 3600);
        crate::db::ahead_watch("l1", true);
        hub.set_later("l1", true);
        hub.cache_tick();
        assert_eq!(events("l1"), ["held:unseen"], "put off for later, still due");
        assert_eq!(events("a1"), ["held:unseen"], "Cue can't see its box: nothing typed");
        for sid in ["b1", "c1", "d1", "e1", "k1"] {
            assert!(events(sid).is_empty(), "{sid}: {:?}", events(sid));
        }
        assert_eq!(events("f1"), ["held:busy"]);
        assert_eq!(events("g1"), ["held:draft"]);
        hub.cache_tick();
        assert_eq!(events("a1"), ["held:unseen"], "once per idle stretch, not every tick");
        assert!(crate::db::handoff("a1").is_none() && crate::db::handoff("c1").is_none(), "nothing was asked for");
        assert_eq!(crate::db::handoff("k1").map(|k| k.next), Some("k2".to_string()), "where it continued is kept");
        let _ = (a, c);
        // It began working just as the ask went: Cue would keep it for when that turn ends, with you there.
        // Taken back instead: nothing kept, nothing recorded as asked.
        let w = waiting("w1", hour - 60_000, 300_000, 3600);
        hub.mark_state(&w, "working");
        assert_eq!(crate::hub::handoff_cue_ahead(&hub, "w1", crate::hub::AHEAD_SESSION), Err("busy".to_string()));
        assert!(hub.read(|st| st.sessions.held("w1")).is_none() && crate::db::handoff("w1").is_none());
        // You pressing Write hand-off now while it works: kept for when it's free, as anything you send.
        assert!(crate::hub::handoff_cue_ahead(&hub, "w1", crate::hub::AHEAD_YOU).unwrap().starts_with("kept in Cue"));
        assert_eq!(crate::db::handoff("w1").map(|k| k.ahead), Some(crate::hub::AHEAD_YOU));

        // In a tmux pane showing Claude Code's box: empty, it's asked for its note (ahead, by its tick); with
        // something typed in it, held and nothing typed.
        if crate::focus::tmux_installed() {
            let pane = |sid: &str, box_line: &str| -> (String, String) {
                let name = format!("cue-ahead-{sid}-{}", std::process::id());
                let script = format!("printf '%s\\n' '────────' '{box_line}' '────────'; exec cat");
                let out = std::process::Command::new(crate::focus::tmux_bin()).args(["new-session", "-d", "-s", &name, "-x", "120", "-y", "20", "-P", "-F", "#{pane_id}", "sh", "-c", &script]).output().unwrap();
                let pane = String::from_utf8_lossy(&out.stdout).trim().to_string();
                // Its box is on screen before Cue looks (#1695: a fixed 400ms).
                assert!(until(|| crate::focus::tmux_screen(&pane).unwrap_or_default().contains(box_line.trim_end())), "{box_line} shown");
                (name, pane)
            };
            // Whether `ok` holds within 10s, looked at every 20ms.
            fn until(ok: impl Fn() -> bool) -> bool {
                let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while !ok() && std::time::Instant::now() < end {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                ok()
            }
            let in_pane = |sid: &str, pane: &str| {
                let path = dir.join(format!("{sid}.jsonl"));
                cached_log(&path, hour - 60_000, 150_000, 3600);
                let o = Origin { session_id: sid.into(), harness: "claude".into(), cwd: "/x/proj".into(), transcript_path: path.to_string_lossy().into(), tmux_pane: pane.into(), ..Default::default() };
                hub.event(o, "stopped", "Done.".into(), vec![], "");
                crate::db::ahead_watch(sid, true);
            };
            let (n1, empty) = pane("t1", "❯ ");
            let (n2, typed) = pane("t2", "❯ yes go ahead");
            in_pane("t1", &empty);
            in_pane("t2", &typed);
            hub.cache_tick();
            let screen = |p: &str| crate::focus::tmux_screen(p).unwrap_or_default();
            assert_eq!(events("t2"), ["held:typed"]);
            assert!(!screen(&typed).contains("Hand off:"), "nothing typed over yours");
            assert_eq!(events("t1"), ["shown:session"]);
            assert!(until(|| screen(&empty).contains("Hand off: write a short note") && screen(&empty).contains("HANDOFF-t1.md")), "{}", screen(&empty));
            let h = crate::db::handoff("t1").unwrap();
            assert_eq!((h.skill.as_str(), h.ahead), (crate::hub::CUE_HANDOFF, crate::hub::AHEAD_SESSION));
            hub.cache_tick();
            assert_eq!(events("t1"), ["shown:session"], "asked once");
            for n in [n1, n2] {
                let _ = std::process::Command::new(crate::focus::tmux_bin()).args(["kill-session", "-t", &n]).output();
            }
        }
        std::env::remove_var("CUE_HOME");
        crate::db::reset();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_a_project_whose_desk_has_a_live_lead_cue_asks_by_context_and_what_a_session_holds() {
        use crate::desk::{DeskItem, Holder};
        let dir = std::env::temp_dir().join(format!("cue-ahead-desk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let hub = Hub::new(None);
        let hour = 3_600_000;
        // A session of folder `cwd` waiting on you, 60 s left of an hour's cache, `context` tokens.
        let waiting = |sid: &str, cwd: &str, context: u64| -> Origin {
            let path = dir.join(format!("{sid}.jsonl"));
            cached_log(&path, hour - 60_000, context, 3600);
            let o = Origin { session_id: sid.into(), harness: "claude".into(), cwd: cwd.into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
            hub.event(o.clone(), "stopped", "Done.".into(), vec![], "");
            o
        };
        let project = |sid: &str| hub.read(|st| st.sessions.get(sid).map(|s| s.project.clone())).unwrap();
        // An item of `sid`'s project it holds, in `state`.
        let holds = |sid: &str, state: &str| {
            let it = DeskItem { id: format!("i{sid}"), project: project(sid), kind: "task".into(), title: sid.into(), state: state.into(), holder: Some(Holder { kind: "session".into(), sid: sid.into(), name: sid.into(), ..Default::default() }), ..Default::default() };
            hub.write(|st| st.desk.items.push(it));
        };
        let events = |sid: &str| crate::db::insight_events_of(sid).into_iter().filter(|(r, ..)| r == "ahead").map(|(_, a, d)| format!("{a}:{d}")).collect::<Vec<_>>();
        // "held:unseen" below: the rule asked, and only Cue not seeing its box (no tmux pane) held it.
        let asked = |sid: &str| events(sid) == ["held:unseen"];

        // (#1291) From 200k a session holding work, or the lead, is compacted in place as its cache runs out; under
        // it, nothing. "Asked" here: the compaction was due, and only Cue not seeing its box held it.
        let lead = waiting("dl", "/x/shop", 230_000);
        let p = project("dl");
        hub.desk_put_lead(&p, "dl", "shop-lead");
        // 200k and up: holding an item not done (at work, or with you to check), or the lead: compacted.
        waiting("d250w", "/x/shop", 250_000);
        holds("d250w", "working");
        waiting("d250c", "/x/shop", 250_000);
        holds("d250c", "to_check");
        // …holding nothing, or only what's done: not.
        waiting("d250n", "/x/shop", 250_000);
        waiting("d250d", "/x/shop", 250_000);
        holds("d250d", "done");
        // Under 200k nothing, even at work: it's simply woken (no note, as Cue asked from 50k before).
        waiting("d150w", "/x/shop", 150_000);
        holds("d150w", "working");
        waiting("d80w", "/x/shop", 80_000);
        holds("d80w", "working");
        // Over the worker's mark (400k): compacted whatever its cache.
        waiting("d450w", "/x/shop", 450_000);
        holds("d450w", "working");
        // The lead said to keep this one's context: left be for this idle stretch.
        waiting("dkeep", "/x/shop", 250_000);
        holds("dkeep", "working");
        hub.write(|st| st.desk.run.keep.insert("dkeep".into(), (now_ms(), "k1".into(), false)));
        // Every hold still applies: busy, compacting, a message of yours kept for it, a draft, a note already asked.
        let busy = waiting("dbusy", "/x/shop", 250_000);
        holds("dbusy", "working");
        hub.write(|st| st.sessions.mark(&busy, "deciding", None));
        waiting("dcomp", "/x/shop", 250_000);
        holds("dcomp", "working");
        hub.write(|st| st.sessions.set_compacting("dcomp", now_ms()));
        waiting("dheld", "/x/shop", 250_000);
        holds("dheld", "working");
        hub.write(|st| st.sessions.hold("dheld", "later, please", vec![]));
        waiting("ddraft", "/x/shop", 250_000);
        holds("ddraft", "working");
        crate::db::set_draft("s:ddraft", "half a thought", &serde_json::json!([]));
        // (#1362) A draft left days ago isn't being typed: it doesn't hold (it held the lead's compaction until 467k).
        waiting("dold", "/x/shop", 250_000);
        holds("dold", "working");
        crate::db::set_draft("s:dold", "I can", &serde_json::json!([]));
        crate::db::draft_aged("s:dold", 4 * 24 * hour);
        // A message of yours sent and not taken yet, or queued: it would wait on the compaction.
        waiting("dunread", "/x/shop", 250_000);
        holds("dunread", "working");
        hub.write(|st| st.sessions.get_mut("dunread").unwrap().thread.push(crate::model::Exchange { role: "you".into(), text: "are you there?".into(), pending: true, ..Default::default() }));
        waiting("dqueued", "/x/shop", 250_000);
        holds("dqueued", "working");
        hub.write(|st| st.sessions.set_queued("dqueued", Some(crate::model::Exchange { role: "you".into(), text: "next".into(), ..Default::default() })));
        waiting("dnote", "/x/shop", 250_000);
        holds("dnote", "working");
        crate::db::handoff_sent("dnote", crate::hub::CUE_HANDOFF, false, crate::hub::AHEAD_DESK);
        // No lead in its project: as before (not ticked, Settings off: nothing).
        waiting("dnolead", "/x/other", 150_000);
        holds("dnolead", "working");
        // A lead that has ended (not open, not parked): as if none.
        waiting("dgone", "/x/gone", 150_000);
        holds("dgone", "working");
        hub.desk_put_lead(&project("dgone"), "nobody", "gone-lead");
        hub.cache_tick();

        assert_eq!((events("dunread"), events("dqueued")), (vec!["held:busy".to_string()], vec!["held:busy".to_string()]));
        for sid in ["dl", "d250w", "d250c", "d450w", "dold"] {
            assert!(asked(sid), "{sid}: {:?}", events(sid));
        }
        for sid in ["d250n", "d250d", "d150w", "d80w", "dkeep", "dnote", "dnolead", "dgone"] {
            assert!(events(sid).is_empty(), "{sid}: {:?}", events(sid));
        }
        assert_eq!((events("dbusy"), events("dcomp"), events("dheld"), events("ddraft")), (vec!["held:busy".to_string()], vec!["held:busy".to_string()], vec!["held:busy".to_string()], vec!["held:draft".to_string()]));
        hub.cache_tick();
        assert!(asked("d250w"), "once per idle stretch: {:?}", events("d250w"));
        assert!(hub.read(|st| st.desk.decisions.is_empty()), "nothing was done: no decision");
        assert!(crate::db::handoff("d250w").is_none() && crate::db::handoff("d450w").is_none(), "no note asked");
        let _ = lead;

        // Compacted: its Desk notes it, by Cue, with nothing to undo.
        hub.desk_cue_compacted("d250w", "250k, cache ending");
        let d = hub.read(|st| st.desk.decisions.last().cloned()).unwrap();
        assert_eq!((d.by.as_str(), d.undo.as_str(), d.text.as_str(), d.why.as_str(), d.project.as_str()), ("Cue", "none", "Compacted shop in place", "250k, cache ending", p.as_str()));
        std::env::remove_var("CUE_HOME");
        crate::db::reset();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
