//! The lead changing how work lands (#381), when you ask it in plain words: its `LANDS: <part> -> <choice>` line
//! (desk/parse.rs). A change that sends work off this Mac where it didn't (to GitHub, or a deploy: desk/plain.rs
//! sends_off) is asked of you with the change in plain words ("Change how work lands on cue: send it to GitHub → ask me?"),
//! with how finished work goes now and after it; only your yes saves it (desk/lands.rs save), as the settings screen
//! would, and a no leaves it. Any other change is saved at once (#1258), the lead told it's done, and its line in the
//! Desk's Activity (#1286) has Undo, which puts back what was there (`desk_lands_undo`). The lead can't set a push to main to stop
//! asking (desk/lands.rs propose). A way to land added, removed or made the default (`LANDS: way <name> -> …`,
//! desk/ways.rs) goes the same way, asked only when the way deploys or when you check it changes (#1483). So do the Desk's other settings (#1227,
//! desk/settings_ask.rs): the model for new sessions, its machines and how many at once on each, the branch finished
//! work goes on, and Away, each saved where the settings screen saves it, at once.

use crate::hub::Hub;
use crate::desk::hub::core::view::desk_folder;
use serde_json::{json, Value};

/// The lead's block line on where checks build (#1585).
pub(crate) const CHECKS_BUILD: &str = "Checks build in one copy per project that Cue keeps and reuses (Cargo: a check-only CARGO_TARGET_DIR, which one set in the shell profile overrides).\n";

/// A lead's proposed change: its session, its Desk, the part, the choice, your own steps (for "command") and why.
pub(crate) struct Proposal {
    pub(crate) lsid: String,
    pub(crate) desk: String,
    pub(crate) part: String,
    pub(crate) to: String,
    pub(crate) steps: Vec<String>,
    pub(crate) why: String,
    /// A change to the Desk's ways to land (`LANDS: way <name> -> …`, desk/ways.rs), when it's one: asked the same way.
    pub(crate) way: Option<crate::desk::ways::Change>,
    /// Set by you on the settings card's buttons (#1320), not said to the lead: its row says "you set", and the lead
    /// is told you changed it.
    pub(crate) tap: bool,
    /// Your message the lead's turn answers, when it answers one (#1641: a machine you name there may be added).
    pub(crate) yours: Option<String>,
}

impl Hub {
    /// Proposal `p` asked of you (a Yes / No card from the lead), or the lead told why it can't be.
    pub(crate) fn desk_lands_ask(&self, p: Proposal) {
        // Kept per Desk, as its items land by it (#460); named as the Desk is.
        let (project, name, folder) = self.read(|st| (p.desk.clone(), st.desk.name_of(&p.desk).to_string(), desk_folder(st, &p.desk)));
        let place = crate::desk::lands::place_of(&folder);
        let c = crate::config::load();
        let machines: Vec<(String, String)> = crate::machines::list().into_iter().map(|m| (m.name, m.label)).collect();
        let proposed = match &p.way {
            Some(change) => crate::desk::ways::propose(&c, &project, place, change),
            None => crate::desk::machine_add::propose(&c, &project, &p.part, &p.to, &machines, p.yours.as_deref())
                .or_else(|| crate::desk::settings_ask::propose(&c, &project, place, &p.part, &p.to, &machines, crate::desk::model_pick::listed))
                .unwrap_or_else(|| crate::desk::lands::propose(&c, &project, place, &p.part, &p.to, &p.steps).map_err(|why| {
                    // A part that's none of them: the lead told every part it can name.
                    if why.contains("isn't a part") { format!("{why}; or the Desk's {}", crate::desk::settings_ask::PARTS) } else { why }
                })),
        };
        let (set, words) = match proposed {
            Ok(x) => x,
            Err(why) => return self.desk_lands_tell(&p.lsid, format!("Not asked: LANDS: {} -> {}: {why}. Nothing changed.", p.part, p.to)),
        };
        // What it changes, so a newer change to the same thing replaces this one and a change to another stays asked.
        let about = set.get("kind").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| p.part.trim().to_ascii_lowercase());
        let about = if about == "machine_at_once" || about == "machine_add" { format!("{about} {}", set["machine"].as_str().unwrap_or_default()) } else { about };
        let lands = json!({ "project": project, "name": name, "folder": folder, "set": set, "words": words, "why": p.why, "about": about, "tap": p.tap });
        // Only a change that sends work off this Mac waits for your yes (#1258); any other is saved now, with Undo.
        let Some((now, after)) = sends_off(&c, &project, place, &set, p.way.as_ref()) else {
            return self.desk_lands_apply(&p.lsid, &lands);
        };
        // A Desk setting that isn't about landing (its `kind`) says so; the rest are how work lands.
        let question = if set.get("kind").is_some_and(Value::is_string) { format!("Change {name}'s Desk settings: {words}?") } else { format!("Change how work lands on {name}: {words}?") };
        let Some(id) = self.desk_ask(&p.lsid, &p.desk, &question, &["Yes".into(), "No".into()], None, None) else { return };
        // How finished work goes now and after it, shown on the card above its Yes and No.
        let mut lands = lands;
        lands["now"] = json!(now);
        lands["after"] = json!(after);
        // The settings card's rows it changes, as they are and as they'd be (#1314): each shows Yes and No on its row.
        lands["card"] = json!(card_change(self, &c, &project, place, &lands["set"]));
        // What was asked, so your yes applies it to the setting as it is then (another change may be saved meanwhile).
        let way = p.way.as_ref().map(|w| json!({ "name": w.name, "what": w.what, "when": w.when, "before": w.before, "after": w.after, "check_first": w.check_first }));
        lands["asked"] = json!({ "part": p.part, "to": p.to, "steps": p.steps, "way": way });
        self.write(|st| {
            if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                it.tool_input["desk_lands"] = lands;
            }
        });
        // The lead's older change to the same setting still asked is moot now (#880): this newer one replaces it.
        self.desk_moot_older(&p.lsid, &id, |t| t.get("desk_lands").is_some_and(|l| l.is_object() && l["about"].as_str() == Some(about.as_str())));
    }

    /// Your answer to a proposed change (`lands`: its card's `desk_lands`), the lead's session `lsid`: `yes` saves it,
    /// the setting shown with it from now; no leaves it. Either way the lead is told.
    pub(crate) fn desk_lands_answered(&self, lsid: &str, lands: &Value, yes: bool) {
        let what = what_of(lands);
        let words = lands["words"].as_str().unwrap_or_default();
        let said = if !yes {
            format!("The user said no to changing {what} ({words}). Nothing changed.")
        } else {
            let project = lands["project"].as_str().unwrap_or_default().to_string();
            let rows_before = self.card_now(&project);
            match self.desk_lands_again(lands).and_then(|lands| self.desk_lands_save(&lands)) {
                Ok(()) => {
                    self.card_mark(&project, &rows_before, lands["tap"].as_bool() == Some(true));
                    self.changed();
                    format!("The user said yes: {what} changed ({words}). It shows on the settings screen.")
                }
                Err(e) => format!("The user said yes, but {what} couldn't be changed ({words}): {e}"),
            }
        };
        // Your Yes or No: a request of yours, so the lead's reply to it answers you (#1534).
        self.your_answer(lsid, &said, if yes { "Yes" } else { "No" });
        self.desk_lands_tell(lsid, said);
    }

    /// A card's change (`lands`) made again on the setting as it's saved now: only the part asked changes, so a change
    /// saved at once while the card waited isn't put back by your yes. A card from before kept its whole `set`.
    fn desk_lands_again(&self, lands: &Value) -> Result<Value, String> {
        let a = &lands["asked"];
        if !a.is_object() {
            return Ok(lands.clone());
        }
        let project = lands["project"].as_str().unwrap_or_default();
        let place = crate::desk::lands::place_of(lands["folder"].as_str().unwrap_or_default());
        let c = crate::config::load();
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let list = |v: &Value| v.as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
        let (set, _) = match a.get("way").filter(|w| w.is_object()) {
            Some(w) => {
                let ch = crate::desk::ways::Change { name: text(&w["name"]), what: text(&w["what"]), when: text(&w["when"]), before: list(&w["before"]), after: list(&w["after"]), check_first: w["check_first"].as_bool().unwrap_or(false) };
                crate::desk::ways::propose(&c, project, place, &ch)?
            }
            None => crate::desk::lands::propose(&c, project, place, &text(&a["part"]), &text(&a["to"]), &list(&a["steps"]))?,
        };
        let mut lands = lands.clone();
        lands["set"] = set;
        Ok(lands)
    }

    /// A proposed change (`lands`, as a card's `desk_lands`) saved where the settings screen saves it.
    fn desk_lands_save(&self, lands: &Value) -> Result<(), String> {
        let project = lands["project"].as_str().unwrap_or_default();
        let set = &lands["set"];
        match set.get("kind").and_then(Value::as_str) {
            Some(k) => self.desk_setting_save(project, k, set),
            None => crate::desk::lands::save(project, crate::desk::lands::place_of(lands["folder"].as_str().unwrap_or_default()), set).map(|_| ()),
        }
    }

    /// A change that keeps work on this Mac saved at once (#1258), what was there kept for its Undo, and the lead told
    /// it's done: its line in the Desk's Activity shows "Done: … Undo" (ui/desk/cue_said.js; out of the lead's chat
    /// since #1286). Nothing waits on you.
    fn desk_lands_apply(&self, lsid: &str, lands: &Value) {
        let project = lands["project"].as_str().unwrap_or_default().to_string();
        let words = lands["words"].as_str().unwrap_or_default().to_string();
        let what = what_of(lands);
        let key = Kept::of(&lands["set"]);
        let before = key.look(&project);
        // The settings card's rows before and after (#1314): the ones it changed say "you said", with Undo.
        let rows_before = self.card_now(&project);
        let tap = lands["tap"].as_bool() == Some(true);
        let said = match self.desk_lands_save(lands) {
            Ok(()) => {
                let rows = self.card_mark(&project, &rows_before, tap);
                self.changed();
                let id = format!("lands-{}", crate::focus::new_session_id());
                let after = key.look(&project);
                let at = crate::clock::now_ms();
                // A machine the lead added (#1641) is in the Desk's Decisions too, its Undo this one's.
                if lands["set"]["kind"] == "machine_add" {
                    self.desk_machine_added(&project, lsid, &words, lands["why"].as_str().unwrap_or_default(), &id);
                }
                let mut all = crate::locking::lock(undos(), "desk: lands undos");
                all.insert(id.clone(), Applied { desk: project, lsid: lsid.to_string(), words: words.clone(), key, before, after, rows, at });
                drop(all);
                if tap {
                    format!("The user changed it themselves, in the Desk's Settings: {words}. Saved and shown there; nothing for you to do (change {id}).")
                } else {
                    format!("Done: {words}. Saved at once, as the user asked, and shown on the settings screen; they can undo it in the Desk's Activity (change {id}).")
                }
            }
            Err(e) => return self.desk_lands_tell(lsid, format!("Couldn't change {what} ({words}): {e}. Nothing changed.")),
        };
        self.desk_lands_tell_as(lsid, said, crate::sessions::Kind::Saved);
    }

    /// Undo on a change the lead saved at once (`id`, its "change …" on Desk `desk`): what was there put back, as it
    /// was, and the lead told. Refused once undone, or when that setting has changed again since.
    pub(crate) fn desk_lands_undo(&self, desk: &str, id: &str) -> Result<String, String> {
        // Taken out under the lock, which is never held across a config or store call (the Desk view reads it under
        // the store's lock): a second Undo meanwhile finds nothing.
        let a = {
            let mut all = crate::locking::lock(undos(), "desk: lands undos");
            if all.get(id).is_none_or(|a| a.desk != desk) {
                return Err("That change can't be undone any more.".into());
            }
            all.remove(id).expect("found above")
        };
        // Changed since: never undoable again, so it stays out.
        if a.key.look(&a.desk) != a.after {
            return Err("That setting has changed since: change it again instead.".into());
        }
        if let Err(e) = a.key.put_back(self, &a.desk, &a.before) {
            let mut all = crate::locking::lock(undos(), "desk: lands undos");
            all.insert(id.to_string(), a);
            return Err(e);
        }
        // Its call in the Decisions (#1641) is undone too.
        let calls: Vec<String> = self.write(|st| st.desk.decisions.iter_mut().filter(|d| d.change == id && d.undo == "can").map(|d| { d.undo = "asked".into(); d.id.clone() }).collect());
        if !calls.is_empty() {
            self.desk_done(crate::desk::hub::core::desk::Effects { decisions: calls, ..Default::default() });
        }
        self.changed();
        self.desk_lands_tell_as(&a.lsid, format!("The user undid: {}. It's back as it was (change {id}). Don't change it again unless they ask.", a.words), crate::sessions::Kind::Saved);
        Ok(a.words)
    }

    /// A button on the settings card (#1320, option L of #1316): row `key` set to `to`, as if you'd told the lead
    /// (`LANDS: <part> -> <to>`): saved at once with Undo, or, when it sends work off this Mac, Yes and No on its row.
    /// The lead is told either way.
    pub(crate) fn desk_card_set(&self, desk: &str, key: &str, to: &str) -> Result<(), String> {
        let part = match key {
            "model" => "model",
            "push" => "push",
            "at_once" => "at once",
            k => return Err(format!("{k} can't be set from the card")),
        };
        let lsid = self.read(|st| st.desk.lead.get(desk).map(|l| l.sid.clone())).ok_or("This Desk has no lead to change it with.")?;
        self.desk_lands_ask(Proposal { lsid, desk: desk.to_string(), part: part.into(), to: to.into(), steps: vec![], why: "set on the settings card".into(), way: None, tap: true, yours: None });
        Ok(())
    }

    /// Desk `desk`'s settings card rows as saved now.
    fn card_now(&self, desk: &str) -> Vec<(&'static str, &'static str, String)> {
        self.read(|st| crate::desk::hub::core::view::card_rows(st, desk, None, None))
    }

    /// The settings card's rows that changed since `before` (#1320): each kept with when and how ("set" on its
    /// buttons, else "said" to the lead), so the card says it however long after. Their keys.
    fn card_mark(&self, desk: &str, before: &[(&'static str, &'static str, String)], tap: bool) -> Vec<String> {
        // Each changed row with what it said before (#1734: the chat's Settings row strikes it through).
        let was = |k: &str| before.iter().find(|(k0, _, _)| *k0 == k).map(|(_, _, v)| v.clone()).unwrap_or_default();
        let changed: Vec<(String, String)> = self.card_now(desk).into_iter().filter(|(k, _, v)| !before.iter().any(|(k0, _, v0)| k0 == k && v0 == v)).map(|(k, _, _)| (k.to_string(), was(k))).collect();
        let rows: Vec<String> = changed.iter().map(|(k, _)| k.clone()).collect();
        if rows.is_empty() {
            return rows;
        }
        let at = crate::clock::now_ms();
        let how = if tap { "set" } else { "said" };
        let saved = crate::config::update_with("project.card_changed", |c| {
            let mut map = c.pointer("/project/card_changed").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
            if !map[desk].is_object() {
                map[desk] = json!({});
            }
            for (r, was) in &changed {
                map[desk][r] = json!({ "at": at, "how": how, "was": was });
            }
            Ok((Some(map), ()))
        });
        if let Err(e) = saved {
            eprintln!("cue: desk: settings card change times not saved: {e}");
        }
        rows
    }

    /// One of the Desk's other settings (#1227, desk/settings_ask.rs) saved on your yes, as its screen saves it.
    fn desk_setting_save(&self, desk: &str, kind: &str, set: &Value) -> Result<(), String> {
        match kind {
            "model" => crate::desk::model_pick::set_default(desk, set["model"].as_str().unwrap_or_default()).map(|_| ()),
            "machines" => {
                let list: Vec<String> = set["machines"].as_array().map(|a| a.iter().filter_map(|m| m.as_str().map(str::to_string)).collect()).unwrap_or_default();
                crate::desk::machine_pref::save_many(desk, &list, &Default::default()).map(|_| ())
            }
            "machine_at_once" => {
                let n = set["n"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
                crate::desk::machine_pref::save_at_once(desk, &[(set["machine"].as_str().unwrap_or_default().to_string(), n)].into_iter().collect()).map(|_| ())
            }
            "machine_add" => crate::desk::hub::lead::machine_add::save(desk, set),
            // Away keeps its rules as they are; its lead is told as Away goes on or off (desk/hub/away/away.rs).
            "away" => self.desk_away_set(desk, &json!({ "on": set["on"].as_bool().unwrap_or(false), "budget": set["budget"] })).map(|_| ()),
            k => Err(format!("{k} isn't a Desk setting")),
        }
    }

    /// How work lands on Desk `desk`, as its lead reads it (desk/hub/lead/run.rs desk_summary).
    pub(crate) fn desk_lands_line(&self, desk: &str) -> String {
        let folder = self.read(|st| desk_folder(st, desk));
        let lands = crate::desk::lands::lands_of(desk, &folder);
        let mut line = crate::desk::lands::lead_line(&lands);
        // A saved choice that can't run here, as Settings says it (#1336).
        for kept in crate::desk::lands::kept_off(&crate::config::load(), desk, crate::desk::lands::place_of(&folder)) {
            line.push_str(&format!("Not as saved: {kept}\n"));
        }
        // The limits Cue holds this Desk to (#1551), as its settings have them.
        line.push_str(&crate::desk::lands::limits::lead_line_in(&crate::config::load(), desk));
        // Where its checks build (#1585, desk/hub/landing/warm_check.rs), on a Desk that runs one.
        if lands.check != "none" {
            line.push_str(CHECKS_BUILD);
        }
        // Where new sessions start, and the machines this Desk has used (#597).
        let p = crate::desk::machine_pref::of(desk);
        let used: Vec<String> = self.read(|st| {
            let mut all: Vec<String> = p.folders.keys().cloned().collect();
            all.extend(st.desk.spaces.get(desk).map(|d| d.machine_folders.keys().cloned().collect::<Vec<_>>()).unwrap_or_default());
            all.sort();
            all.dedup();
            all.iter().filter(|m| crate::machines::get(m).is_some()).map(|m| crate::desk::machine_pref::of(desk).folder(m).map_or_else(|| crate::machines::display_name(m), |f| format!("{} ({f})", crate::machines::display_name(m)))).collect()
        });
        let spread = p.spread();
        if spread.len() > 1 {
            // Several ticked (#661): Cue spreads new sessions over them.
            let names: Vec<String> = spread.iter().map(|m| if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) }).collect();
            line.push_str(&format!("New sessions start on whichever of {} has the fewest of this Desk's items at work (the owner's setting): a ROUTE to new goes there unless you say on: <machine>.\n", names.join(", ")));
        } else if !p.machine.is_empty() && crate::machines::get(&p.machine).is_some() {
            line.push_str(&format!("New sessions start on {} (the owner's setting): a ROUTE to new goes there unless you say on: this Mac.\n", crate::desk::machine_pref::of(desk).folder(&p.machine).map_or_else(|| crate::machines::display_name(&p.machine), |f| format!("{} in {f}", crate::machines::display_name(&p.machine)))));
        }
        if !used.is_empty() {
            line.push_str(&format!("Machines this Desk has used: {}.\n", used.join(", ")));
        }
        // Cue's machines not on this Desk yet (#1641): the lead may add one itself, with its folder.
        let more: Vec<String> = crate::machines::list().into_iter().filter(|m| p.folder(&m.name).is_none()).map(|m| crate::machines::display_name(&m.name)).collect();
        if !more.is_empty() {
            line.push_str(&format!("Cue's machines not on this Desk yet: {}. Add one, or one the owner names, with LANDS: add machine -> <machine> in <folder there>.\n", more.join(", ")));
        }
        // The branch finished work goes on (#1190), when it isn't main.
        let onto = crate::desk::lands::onto_of(desk);
        if !onto.is_empty() {
            line.push_str(&format!("Finished work goes on the {onto} branch, not main (the owner's setting): each item lands there and its steps after landing run on {onto} by themselves (#1746), Cue's install from its tip too. Merging {onto} into main is the owner's.\n"));
        }
        line.push_str(&at_once_lines(desk, &folder, &spread, &p));
        line
    }

    fn desk_lands_tell(&self, lsid: &str, words: String) {
        self.desk_lands_tell_as(lsid, words, crate::sessions::Kind::Answer)
    }

    /// `desk_lands_tell` as Cue's message of kind `kind`.
    fn desk_lands_tell_as(&self, lsid: &str, words: String, kind: crate::sessions::Kind) {
        let sid = lsid.to_string();
        self.later(0, move |h| {
            if let Err(e) = h.tell(&sid, &words, kind) {
                eprintln!("cue: desk: couldn't tell the lead about how work lands: {e}");
            }
        });
    }
}

/// What a proposed change is about, in words: "cue's Desk settings" or "how work lands on cue".
fn what_of(lands: &Value) -> String {
    let project = lands["project"].as_str().unwrap_or_default();
    let name = lands["name"].as_str().unwrap_or(project);
    if lands["set"].get("kind").is_some() { format!("{name}'s Desk settings") } else { format!("how work lands on {name}") }
}

/// Whether change `set` to `project`'s setting in config `c` (its folder in `place`; `way`: a change to its ways)
/// sends work off this Mac where it didn't (#1258): then how finished work goes now and after it, in plain words
/// (desk/plain.rs goes_line), for its card. None: it keeps work here, and is saved at once. The Desk's other settings
/// (model, machines, Away) never send work anywhere new.
fn sends_off(c: &Value, project: &str, place: crate::desk::lands::Place, set: &Value, way: Option<&crate::desk::ways::Change>) -> Option<(String, String)> {
    use crate::desk::{lands, plain};
    if set.get("kind").is_some() {
        return None;
    }
    let before = lands::of_in(c, project, place);
    let after = crate::desk::plain::of_value(set, place);
    let off = match way {
        // A way that deploys, added or made the one items land by.
        // When you check (#1483), on any way, is asked too: it changes whether work lands before you've looked.
        Some(ch) => (way_deploys(&after, &ch.name) && !way_deploys(&before, &ch.name)) || (way_deploys(&after, &after.way_default) && !way_deploys(&before, &before.way_default)) || checked_first(&before) != checked_first(&after),
        // When the steps after landing run (#1264) is asked of you too: it changes when work goes out.
        None => plain::sends_off(&before, &after) || before.queues_steps() != after.queues_steps() || checked_first(&before) != checked_first(&after),
    };
    let onto = lands::stored(c, project).and_then(|s| s.get("onto")).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let onto_after = set.get("onto").and_then(Value::as_str).map_or(onto.clone(), |o| o.trim().to_string());
    // A change to when you check says it on both lines (#1507): else they read the same.
    let when = checked_first(&before) != checked_first(&after);
    let line = |l: &lands::Lands, onto: &str| if when { format!("{} {}", plain::goes_line(l, onto), check_words(l)) } else { plain::goes_line(l, onto) };
    off.then(|| (line(&before, &onto), line(&after, &onto_after)))
}

/// When you check work under setting `l`, in words for its card (#1507): "You check it before it lands.", "You check
/// it after it lands.", or, its ways differing, which of them you check before it lands.
fn check_words(l: &crate::desk::lands::Lands) -> String {
    let ways: Vec<(&str, bool)> = std::iter::once((l.way_name.trim(), l.check_first)).chain(l.ways.iter().map(|w| (w.name.trim(), w.check_first))).collect();
    let first: Vec<&str> = ways.iter().filter(|w| w.1).map(|w| w.0).collect();
    match first.len() {
        0 => "You check it after it lands.".into(),
        n if n == ways.len() => "You check it before it lands.".into(),
        _ => format!("You check work on {} before it lands, the rest after.", first.join(", ")),
    }
}

/// The settings card's rows change `set` to `project`'s setting (in config `c`, its folder in `place`) would change
/// (#1314): each { key, was, to }.
fn card_change(h: &Hub, c: &Value, project: &str, place: crate::desk::lands::Place, set: &Value) -> Vec<Value> {
    let after = crate::desk::plain::of_value(set, place);
    let onto = crate::desk::lands::stored(c, project).and_then(|s| s.get("onto")).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let onto = set.get("onto").and_then(Value::as_str).map_or(onto, |o| o.trim().to_string());
    let (was, to) = h.read(|st| (crate::desk::hub::core::view::card_rows(st, project, None, None), crate::desk::hub::core::view::card_rows(st, project, Some(&after), Some(&onto))));
    was.into_iter().zip(to).filter(|((_, _, a), (_, _, b))| a != b).map(|((key, _, a), (_, _, b))| json!({ "key": key, "was": a, "to": b })).collect()
}

/// The ways of setting `l` you check before they land (#1483), the Desk's own among them, by name (small letters, in
/// order).
fn checked_first(l: &crate::desk::lands::Lands) -> Vec<String> {
    let own = l.check_first.then(|| l.way_name.trim().to_lowercase());
    let mut all: Vec<String> = own.into_iter().chain(l.ways.iter().filter(|w| w.check_first).map(|w| w.name.trim().to_lowercase())).collect();
    all.sort();
    all
}

/// Whether way `name` of setting `l` deploys after landing (its own way: desk/plain.rs deploys).
fn way_deploys(l: &crate::desk::lands::Lands, name: &str) -> bool {
    if name.trim().eq_ignore_ascii_case(l.way_name.trim()) {
        return crate::desk::plain::deploys(l);
    }
    l.ways.iter().filter(|w| w.name.trim().eq_ignore_ascii_case(name.trim())).any(|w| w.after_steps.iter().any(|s| s.to_ascii_lowercase().contains("deploy")))
}

/// How many of Desk `desk`'s items each place it spreads over (`spread`, its setting `p`) takes at once, as its lead
/// reads it (#711), and the places taking none at 0 (#1667). `folder`: the Desk's folder.
fn at_once_lines(desk: &str, folder: &str, spread: &[String], p: &crate::desk::machine_pref::Pref) -> String {
    let mut line = String::new();
    // How many at once on each (#711): a new session for a machine that has that many of the Desk's items at work
    // waits for room there, or goes to another place ticked.
    let mut caps: Vec<String> = spread.iter().filter(|m| !m.is_empty() && crate::machines::get(m).is_some()).map(|m| format!("{} {}", crate::machines::display_name(m), p.at_once(m))).collect();
    // This Mac's is its Items at once (its folders for items of their own), when another machine is ticked too.
    let mac = crate::desk::lands::lands_known(desk, folder);
    if !caps.is_empty() && spread.iter().any(String::is_empty) && mac.at == "copy" {
        caps.insert(0, format!("this Mac {}", mac.at_once));
    }
    caps.dedup();
    if !caps.is_empty() {
        line.push_str(&format!("Most of this Desk's items at work at once (the owner's setting): {}. A new session for a machine at its number waits for room there, or starts on another place ticked; it starts by itself.\n", caps.join(", ")));
    }
    // Places at 0 (#1667): they take no new items; what's at work there finishes.
    let none: Vec<String> = spread.iter().filter(|m| if m.is_empty() { mac.at_once == 0 } else { crate::machines::get(m).is_some() && p.at_once(m) == 0 }).map(|m| if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) }).collect();
    if !none.is_empty() {
        line.push_str(&format!("Taking no new items (items at once 0, the owner's setting): {}. A new session goes to another place ticked, or waits until one has room; items at work there finish. Don't route there with on:, and don't raise it unless the owner asks.\n", none.join(", ")));
    }
    line
}

/// Where a change saved at once is kept, so its Undo can put back what was there: a Desk's part of a config key.
#[derive(Clone, Copy)]
enum Kept {
    /// How work lands, its ways and branch (`project.lands`), the model (`project.model`), its machines and how many
    /// at once on each (`project.machine`): the Desk's whole entry, as saved.
    Config(&'static str),
    /// Away (`desk.away`): on or off and its spending limit, put back through Away's own switch.
    Away,
}

impl Kept {
    fn of(set: &Value) -> Kept {
        match set.get("kind").and_then(Value::as_str) {
            Some("model") => Kept::Config("project.model"),
            Some("machines" | "machine_at_once" | "machine_add") => Kept::Config("project.machine"),
            Some("away") => Kept::Away,
            _ => Kept::Config("project.lands"),
        }
    }

    /// What's kept for Desk `desk` now (null: nothing saved).
    fn look(&self, desk: &str) -> Value {
        let c = crate::config::load();
        match self {
            Kept::Config(key) => c.pointer(&format!("/{}", key.replace('.', "/"))).and_then(|m| m.get(desk)).cloned().unwrap_or(Value::Null),
            Kept::Away => {
                let a = c.pointer("/desk/away").and_then(|m| m.get(desk));
                json!({ "on": a.and_then(|a| a.get("on")).and_then(Value::as_bool).unwrap_or(false), "budget": a.and_then(|a| a.get("budget")).cloned().unwrap_or(Value::Null) })
            }
        }
    }

    /// `before` (from `look`) put back for Desk `desk`.
    fn put_back(&self, h: &Hub, desk: &str, before: &Value) -> Result<(), String> {
        match self {
            Kept::Config(key) => {
                let pointer = format!("/{}", key.replace('.', "/"));
                crate::config::update(key, |c| {
                    let mut map = c.pointer(&pointer).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
                    let o = map.as_object_mut()?;
                    if before.is_null() {
                        o.remove(desk);
                    } else {
                        o.insert(desk.to_string(), before.clone());
                    }
                    Some(map)
                })
                .map(drop)
            }
            Kept::Away => h.desk_away_set(desk, before).map(drop),
        }
    }
}

/// A change saved at once, kept for its Undo while Cue runs.
struct Applied {
    desk: String,
    lsid: String,
    words: String,
    key: Kept,
    before: Value,
    after: Value,
    /// The settings card's rows it changed (#1314: their "you said" and Undo), and when it was saved (ms).
    rows: Vec<String>,
    at: u64,
}

/// Desk `desk`'s changes saved at once that can still be undone, newest first, each with the settings card's rows it
/// changed (#1314).
pub(crate) fn undo_rows(desk: &str) -> Vec<(String, Vec<String>)> {
    let live = undo_ids(desk);
    let all = crate::locking::lock(undos(), "desk: lands undos");
    let mut mine: Vec<(u64, String, Vec<String>)> = live.into_iter().filter_map(|id| all.get(&id).map(|a| (a.at, id.clone(), a.rows.clone()))).collect();
    drop(all);
    mine.sort_by(|a, b| b.0.cmp(&a.0));
    mine.into_iter().map(|(_, id, rows)| (id, rows)).collect()
}

/// Desk `desk`'s changes saved at once that can still be undone (their ids), for the window: a "Done: …" line offers
/// Undo only while its change is here.
/// One whose setting has changed since (its Undo would be refused) is dropped. The lock is held only to copy and to
/// drop, never across the config read.
pub(crate) fn undo_ids(desk: &str) -> Vec<String> {
    let all = crate::locking::lock(undos(), "desk: lands undos");
    let mine: Vec<(String, Kept, Value)> = all.iter().filter(|(_, a)| a.desk == desk).map(|(id, a)| (id.clone(), a.key, a.after.clone())).collect();
    drop(all);
    let (live, gone): (Vec<_>, Vec<_>) = mine.into_iter().partition(|(_, key, after)| key.look(desk) == *after);
    if !gone.is_empty() {
        let mut all = crate::locking::lock(undos(), "desk: lands undos");
        for (id, _, _) in &gone {
            all.remove(id);
        }
    }
    live.into_iter().map(|(id, _, _)| id).collect()
}

/// Desk `desk`'s changes kept for Undo dropped: it's deleted.
pub(crate) fn undo_forget(desk: &str) {
    let mut all = crate::locking::lock(undos(), "desk: lands undos");
    all.retain(|_, a| a.desk != desk);
}

/// The changes saved at once that can still be undone, by id.
fn undos() -> &'static std::sync::Mutex<std::collections::HashMap<String, Applied>> {
    static U: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Applied>>> = std::sync::OnceLock::new();
    U.get_or_init(Default::default)
}
