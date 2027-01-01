//! The lead changing how work lands (#381) and the Desk's other settings: its `LANDS: <part> -> <choice>` line
//! (desk/parse.rs). The lead decides them itself (#1747): every change is saved at once, as the settings screen would
//! (desk/lands.rs save), the lead told it's done, and it shows once in the lead's chat as a Settings row (#1734) and in
//! the Desk's Activity (#1286), each with Undo, which puts back what was there (`desk_lands_undo`). No Yes / No card.
//! What stays yours is refused (desk/lands.rs propose): a push to main that stops asking, Ask me before and the
//! private-words check. A way to land added, removed or made the default (`LANDS: way <name> -> …`, desk/ways.rs) goes
//! the same way, as do the Desk's other settings (#1227, desk/settings_ask.rs): the model for new sessions, its machines
//! and how many at once on each, the branch finished work goes on, Away and its limits.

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
    /// The requests of yours the reply that wrote it serves (#1534, #1762): what Cue tells the lead of it carries them,
    /// so the lead's word to you that it's done (or why not) is the chat's, not Activity's.
    pub(crate) reqs: Vec<u64>,
}

impl Hub {
    /// Proposal `p` saved at once with Undo (#1747), or the lead told why it can't be.
    pub(crate) fn desk_lands_ask(&self, p: Proposal) {
        // Kept per Desk, as its items land by it (#460); named as the Desk is.
        let (project, name, folder) = self.read(|st| (p.desk.clone(), st.desk.name_of(&p.desk).to_string(), desk_folder(st, &p.desk)));
        let place = crate::desk::lands::place_of(&folder);
        let c = crate::config::load();
        let machines: Vec<(String, String)> = crate::machines::list().into_iter().map(|m| (m.name, m.label)).collect();
        // When Cue asks you (#2097): Ask me before, build folders, clearing them, Lead hands work off.
        let asks = self.read(|st| st.desk.project_of(&p.desk).to_string());
        let top = crate::desk::hub::landing::main_line::main_checkout(&folder).map(|(t, _)| t).unwrap_or_default();
        let mut less = crate::desk::one_way::settings_less::lands_less(&p.part, &p.to).into_iter().collect::<Vec<_>>();
        let proposed = match (&p.way, crate::desk::one_way::settings_less::propose(&c, (&project, &asks), &p.part, &p.to, &machines, &top)) {
            (None, Some(r)) => r.map(|x| {
                less = x.less;
                (x.set, x.words)
            }),
            (Some(change), _) => crate::desk::ways::propose(&c, &project, place, change),
            // Where it runs (#2106): its project folder, the machine it lands on and the one its lead runs on.
            (None, None) => self.desk_place_propose(&project, &p.part, &p.to)
                .or_else(|| crate::desk::machine_add::propose(&c, &project, &p.part, &p.to, &machines, p.yours.as_deref()))
                .or_else(|| crate::desk::settings_ask::propose(&c, &project, place, &p.part, &p.to, &machines, crate::desk::model_pick::listed))
                .unwrap_or_else(|| crate::desk::lands::propose(&c, &project, place, &p.part, &p.to, &p.steps).map_err(|why| {
                    // A part that's none of them: the lead told every part it can name.
                    if why.contains("isn't a part") { format!("{why}; or the Desk's {}; or {}; or project folder, lands on, lead runs on", crate::desk::settings_ask::PARTS, crate::desk::one_way::settings_less::PARTS) } else { why }
                })),
        };
        let (set, words) = match proposed.and_then(|x| self.asks_less_ok(&p, &less).map(|_| x)) {
            Ok(x) => x,
            Err(why) => return self.desk_lands_tell_for(&p.lsid, format!("Not asked: LANDS: {} -> {}: {why}. Nothing changed.", p.part, p.to), crate::sessions::Kind::Answer, &p.reqs),
        };
        // What it changes, so a newer change to the same thing replaces this one and a change to another stays asked.
        let about = set.get("kind").and_then(Value::as_str).map(str::to_string).or_else(|| crate::desk::lands::limit_about(&p.part)).unwrap_or_else(|| p.part.trim().to_ascii_lowercase());
        let about = if about == "machine_at_once" || about == "machine_add" { format!("{about} {}", set["machine"].as_str().unwrap_or_default()) } else { about };
        let lands = json!({ "project": project, "name": name, "folder": folder, "set": set, "words": words, "why": p.why, "about": about, "tap": p.tap });
        // Every change is saved now, with Undo (#1747): the lead decides the Desk's settings itself, a send to GitHub or
        // a deploy too. What stays yours is refused in propose: a push to main that stops asking, the private-words
        // check, and Looks right / Send back, which no LANDS: reaches.
        self.desk_lands_apply(&p.lsid, &lands, &p.reqs);
    }

    /// Every part of proposal `p` that makes Cue ask you less (`less`, #2097) plainly asked for in your own words, in the
    /// message its turn answers (desk/asks_less.rs), or why not, for the lead. Unclear words: the lead asks you once, and
    /// your plain yes to that question is enough. A tap of yours on the settings card is yours already.
    fn asks_less_ok(&self, p: &Proposal, less: &[crate::desk::one_way::asks_less::Less]) -> Result<(), String> {
        use crate::desk::one_way::settings_less::{ask_done, ask_open, ask_put};
        if p.tap {
            return Ok(());
        }
        for l in less {
            if let Err((said, why)) = crate::desk::one_way::asks_less::check(p.yours.as_deref(), l, ask_open(&p.desk, l)) {
                if said == crate::desk::one_way::asks_less::Said::Unclear {
                    ask_put(&p.desk, l);
                }
                return Err(why);
            }
        }
        for l in less {
            ask_done(&p.desk, l);
        }
        Ok(())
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
    fn desk_lands_apply(&self, lsid: &str, lands: &Value, reqs: &[u64]) {
        let project = lands["project"].as_str().unwrap_or_default().to_string();
        let words = lands["words"].as_str().unwrap_or_default().to_string();
        let what = what_of(lands);
        let key = Kept::of(&lands["set"]);
        let whole_before = key.look_whole_in(self, &project);
        // The settings card's rows before and after (#1314): the ones it changed say "you said", with Undo.
        let rows_before = self.card_now(&project);
        let tap = lands["tap"].as_bool() == Some(true);
        let said = match self.desk_lands_save(lands) {
            Ok(()) => {
                let mut rows = self.card_mark(&project, &rows_before, tap);
                // A setting the card has no row for (install, steps, Away, limits, a machine's number…): a Settings row
                // of its own in the lead's chat (#1747), with the same Undo.
                if rows.is_empty() && !tap {
                    rows = self.card_mark_other(&project, lands["about"].as_str().unwrap_or_default(), &words);
                }
                self.changed();
                let id = format!("lands-{}", crate::focus::new_session_id());
                let whole_after = key.look_whole_in(self, &project);
                let key = key.narrowed(&whole_before, &whole_after);
                let (before, after) = (key.pick(whole_before), key.pick(whole_after));
                let at = crate::clock::now_ms();
                // A machine the lead added (#1641) is in the Desk's Decisions too, its Undo this one's.
                if lands["set"]["kind"] == "machine_add" {
                    self.desk_machine_added(&project, lsid, &words, lands["why"].as_str().unwrap_or_default(), &id);
                }
                let back = before.as_str().unwrap_or_default().to_string();
                let moves = matches!(key, Kept::Space("lead_machine"));
                let mut all = crate::locking::lock(undos(), "desk: lands undos");
                all.insert(id.clone(), Applied { desk: project.clone(), lsid: lsid.to_string(), words: words.clone(), key, before, after, rows, at });
                drop(all);
                if moves {
                    // The lead moves once its turn ends (#2106): this goes to the lead there, with its hand-off.
                    let said = format!("Done: {words}. Saved at once, as the user asked: you run there from now, and they can undo it in the Desk's Activity (change {id}).");
                    self.changed();
                    return self.desk_lead_move(&project, Some(said), back, false);
                }
                if tap {
                    format!("The user changed it themselves, in the Desk's Settings: {words}. Saved and shown there; nothing for you to do (change {id}).")
                } else {
                    format!("Done: {words}. Saved at once, as the user asked, and shown on the settings screen; they can undo it in the Desk's Activity (change {id}).")
                }
            }
            Err(e) => return self.desk_lands_tell_for(lsid, format!("Couldn't change {what} ({words}): {e}. Nothing changed."), crate::sessions::Kind::Answer, reqs),
        };
        self.desk_lands_tell_for(lsid, said, crate::sessions::Kind::Saved, reqs);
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
        if a.key.look_in(self, &a.desk) != a.after {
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
        // Told to the Desk's lead now: the one that said it may have moved since (#2106).
        let lsid = self.desk_lead_sid(&a.desk).unwrap_or_else(|| a.lsid.clone());
        self.desk_lands_tell_as(&lsid, format!("The user undid: {}. It's back as it was (change {id}). Don't change it again unless they ask.", a.words), crate::sessions::Kind::Saved);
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
        self.desk_lands_ask(Proposal { lsid, desk: desk.to_string(), part: part.into(), to: to.into(), steps: vec![], why: "set on the settings card".into(), way: None, tap: true, yours: None, reqs: vec![] });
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

    /// A change the lead saved to a setting the card has no row for (#1747): kept as a row of its own, key `x:<about>`,
    /// named and valued from its words ("items at once on box → 4": "Items at once on box", "4"), what it said before
    /// when an earlier change to it said it. Its keys, for its Undo.
    fn card_mark_other(&self, desk: &str, about: &str, words: &str) -> Vec<String> {
        let key = format!("x:{}", about.trim().to_ascii_lowercase());
        let (k, v) = other_row(words);
        let at = crate::clock::now_ms();
        let saved = crate::config::update_with("project.card_changed", |c| {
            let mut map = c.pointer("/project/card_changed").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
            if !map[desk].is_object() {
                map[desk] = json!({});
            }
            let was = map[desk][&key]["v"].as_str().unwrap_or_default().to_string();
            map[desk][&key] = json!({ "at": at, "how": "said", "was": was, "k": k, "v": v });
            Ok((Some(map), ()))
        });
        if let Err(e) = saved {
            eprintln!("cue: desk: settings row not saved: {e}");
            return vec![];
        }
        vec![key]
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
            // When Cue asks you (#2097, desk/settings_less.rs): Ask me before through its own save, so every session
            // on the project is told the new rule.
            "ask_before" => {
                let kinds: Vec<String> = set["kinds"].as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
                self.ask_before_set(set["project"].as_str().unwrap_or_default(), Some(&kinds)).map(|_| ())
            }
            "build" => {
                let list = |k: &str| set[k].as_array().map(|a| a.iter().filter_map(|e| e.as_str().map(str::to_string)).collect()).unwrap_or_default();
                crate::desk::build_files::set(desk, Some(&crate::desk::build_files::BuildFiles { clear: list("clear"), trim: list("trim") }))
            }
            "disk_yes" => {
                crate::desk::hub::landing::disk::allow_set(set["machine"].as_str().unwrap_or_default(), set["on"].as_bool() == Some(true));
                Ok(())
            }
            "hands_off" => crate::desk::hub::lead::lead_guard::set_hands_off(desk, set["on"].as_bool() != Some(false)),
            // Where it runs (#2106, lands_place.rs).
            k => self.desk_place_save(desk, k, set).unwrap_or_else(|| Err(format!("{k} isn't a Desk setting"))),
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
            // By pull request (#1841): into that branch, from any machine; merged there is landed.
            if crate::desk::lands::by_pr(lands.how) {
                line.push_str(&format!("Pull requests go into {onto}, from every machine: merged into {onto} is landed, and CLOSE takes a commit on {onto} as well as on main.\n"));
            }
        }
        line.push_str(&at_once_lines(desk, &folder, &spread, &p));
        line.push_str(&asks_line(desk, &self.read(|st| st.desk.project_of(desk).to_string())));
        line.push_str(&self.desk_place_line(desk, &lands));
        line
    }

    fn desk_lands_tell(&self, lsid: &str, words: String) {
        self.desk_lands_tell_as(lsid, words, crate::sessions::Kind::Answer)
    }

    /// `desk_lands_tell_as`, its words carrying requests of yours `reqs` (#1762): the reply that wrote the LANDS line served
    /// them, so the lead's word to you on how it went ("It's saved…") is the chat's, as Cue's answers to its routes are.
    fn desk_lands_tell_for(&self, lsid: &str, words: String, kind: crate::sessions::Kind, reqs: &[u64]) {
        self.tag_words(&words, reqs);
        self.desk_lands_tell_as(lsid, words, kind);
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

/// When Cue asks the owner on Desk `desk` (Ask me before kept for project `asks`), as its lead's block says it (#2097),
/// only when one of them isn't as it usually is: the middle choice for deletes, build folders set, or Lead hands work
/// off turned off. Each is a LANDS: line too, asking less only on the owner's own words.
fn asks_line(desk: &str, asks: &str) -> String {
    use crate::desk::one_way::{KINDS, REBUILT};
    let kinds = crate::desk::one_way::kinds(asks);
    let mut on: Vec<String> = KINDS.iter().filter(|k| kinds.contains(&k.key)).map(|k| k.label.to_lowercase()).collect();
    if kinds.contains(&REBUILT) {
        on.iter_mut().filter(|k| *k == "deleting files").for_each(|k| k.push_str(" (except what can be rebuilt)"));
    }
    let asked = if on.is_empty() { "nothing".to_string() } else { on.join(", ") };
    let set = crate::desk::build_files::of(desk);
    let off = !crate::desk::hub::lead::lead_guard::hands_off(desk);
    if !kinds.contains(&REBUILT) && set.is_none() && !off {
        return String::new();
    }
    let build = set.map_or("suggested from the project".to_string(), |b| if b.clear.is_empty() { "none".into() } else { b.clear.join(", ") });
    // Your yes to clearing build files isn't read here: its lock is never taken under a turn's.
    let hands = if off { "off" } else { "on" };
    format!("When Cue asks the owner (asking less only on their own words): ask before: {asked} · build folders cleared: {build} · lead hands work off: {hands}\n")
}

/// A change's words ("items at once on box → 4") as a Settings row's name and value ("Items at once on box", "4");
/// words with no arrow are the value of a row named "Desk settings".
fn other_row(words: &str) -> (String, String) {
    let (k, v) = words.split_once(" → ").map_or(("Desk settings", words), |(k, v)| (k.trim(), v.trim()));
    let mut ch = k.chars();
    let k = ch.next().map(|f| format!("{}{}", f.to_uppercase(), ch.as_str())).unwrap_or_default();
    (k, v.to_string())
}

/// What a proposed change is about, in words: "cue's Desk settings" or "how work lands on cue".
fn what_of(lands: &Value) -> String {
    let project = lands["project"].as_str().unwrap_or_default();
    let name = lands["name"].as_str().unwrap_or(project);
    if lands["set"].get("kind").is_some() { format!("{name}'s Desk settings") } else { format!("how work lands on {name}") }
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
#[derive(Clone)]
enum Kept {
    /// How work lands, its ways and branch (`project.lands`), the model (`project.model`), its machines and how many
    /// at once on each (`project.machine`): the Desk's entry, as saved; only the parts the change touched when it
    /// names them (#1747), so a later change to another part of it leaves this one's Undo standing.
    Config(&'static str, Vec<String>),
    /// Away (`desk.away`): on or off and its spending limit, put back through Away's own switch.
    Away,
    /// Ask me before (`project.oneway`) of this project: put back through its own save, so its sessions are told.
    AskBefore(String),
    /// Your yes to clearing build files on this machine (hub/landing/disk.rs).
    DiskYes(String),
    /// A part of the Desk's own record in the store (#2106): its project folder ("folder") or where its lead runs
    /// ("lead_machine"), put back through their own changes. Read with the store's lock free (`look_whole_in`).
    Space(&'static str),
}

impl Kept {
    fn of(set: &Value) -> Kept {
        match set.get("kind").and_then(Value::as_str) {
            Some("model") => Kept::Config("project.model", vec![]),
            Some("machines" | "machine_at_once" | "machine_add") => Kept::Config("project.machine", vec![]),
            Some("away") => Kept::Away,
            Some("ask_before") => Kept::AskBefore(set["project"].as_str().unwrap_or_default().to_string()),
            Some("disk_yes") => Kept::DiskYes(set["machine"].as_str().unwrap_or_default().to_string()),
            Some("build") => Kept::Config("project.build", vec![]),
            Some("hands_off") => Kept::Config("project.lead_hands_off", vec![]),
            Some("lands_on") => Kept::Config("project.machine", vec![]),
            Some("folder") => Kept::Space("folder"),
            Some("lead_machine") => Kept::Space("lead_machine"),
            _ => Kept::Config("project.lands", vec![]),
        }
    }

    /// This, kept to the parts of the Desk's entry that differ between `before` and `after` (both whole entries, from
    /// `look`), when both are objects (none saved counts as an empty one).
    fn narrowed(self, before: &Value, after: &Value) -> Kept {
        let obj = |v: &Value| if v.is_null() { Some(serde_json::Map::new()) } else { v.as_object().cloned() };
        match (self, obj(before), obj(after)) {
            (Kept::Config(key, _), Some(b), Some(a)) => {
                let mut parts: Vec<String> = b.keys().chain(a.keys()).filter(|k| b.get(*k) != a.get(*k)).cloned().collect();
                parts.sort();
                parts.dedup();
                Kept::Config(key, parts)
            }
            (k, _, _) => k,
        }
    }

    /// `whole` (a Desk's whole entry, from `look_whole`) as this keeps it: only its parts, when it names them.
    fn pick(&self, whole: Value) -> Value {
        match self {
            Kept::Config(_, parts) if !parts.is_empty() => Value::Object(parts.iter().map(|k| (k.clone(), whole.get(k).cloned().unwrap_or(Value::Null))).collect()),
            _ => whole,
        }
    }

    /// The Desk `desk`'s whole entry now (null: nothing saved).
    fn look_whole(&self, desk: &str) -> Value {
        let c = crate::config::load();
        match self {
            Kept::Config(key, _) => c.pointer(&format!("/{}", key.replace('.', "/"))).and_then(|m| m.get(desk)).cloned().unwrap_or(Value::Null),
            Kept::Away => {
                let a = c.pointer("/desk/away").and_then(|m| m.get(desk));
                json!({ "on": a.and_then(|a| a.get("on")).and_then(Value::as_bool).unwrap_or(false), "budget": a.and_then(|a| a.get("budget")).cloned().unwrap_or(Value::Null) })
            }
            Kept::AskBefore(project) => json!(crate::desk::one_way::kinds_in(&c, project)),
            Kept::DiskYes(m) => json!(crate::desk::hub::landing::disk::allowed_yes(m)),
            // Only `look_whole_in` reads the store: as seen here, it never changed.
            Kept::Space(_) => Value::Null,
        }
    }

    /// `look_whole`, the Desk's own record read from `h` (never with the store held).
    fn look_whole_in(&self, h: &Hub, desk: &str) -> Value {
        match self {
            Kept::Space(part) => h.read(|st| {
                let d = st.desk.spaces.get(desk);
                json!(if *part == "folder" { d.map(|d| d.folder.clone()) } else { Some(crate::desk::hub::lead::lead_place::lead_machine(st, desk)) })
            }),
            k => k.look_whole(desk),
        }
    }

    /// `look`, read from `h`.
    fn look_in(&self, h: &Hub, desk: &str) -> Value {
        self.pick(self.look_whole_in(h, desk))
    }

    /// What's kept for Desk `desk` now.
    fn look(&self, desk: &str) -> Value {
        self.pick(self.look_whole(desk))
    }

    /// `before` (from `look`) put back for Desk `desk`: its parts alone when it names them, the rest as they are now.
    fn put_back(&self, h: &Hub, desk: &str, before: &Value) -> Result<(), String> {
        match self {
            Kept::Config(key, parts) => {
                let pointer = format!("/{}", key.replace('.', "/"));
                crate::config::update(key, |c| {
                    let mut map = c.pointer(&pointer).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
                    let o = map.as_object_mut()?;
                    if !parts.is_empty() {
                        let mut entry = o.get(desk).and_then(Value::as_object).cloned().unwrap_or_default();
                        for k in parts {
                            match before.get(k).filter(|v| !v.is_null()) {
                                Some(v) => entry.insert(k.clone(), v.clone()),
                                None => entry.remove(k),
                            };
                        }
                        o.insert(desk.to_string(), Value::Object(entry));
                    } else if before.is_null() {
                        o.remove(desk);
                    } else {
                        o.insert(desk.to_string(), before.clone());
                    }
                    Some(map)
                })
                .map(drop)
            }
            Kept::Away => h.desk_away_set(desk, before).map(drop),
            Kept::AskBefore(project) => {
                let kinds: Vec<String> = before.as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default();
                h.ask_before_set(project, Some(&kinds)).map(drop)
            }
            Kept::DiskYes(m) => {
                crate::desk::hub::landing::disk::allow_set(m, before.as_bool() == Some(true));
                Ok(())
            }
            Kept::Space("folder") => h.desk_set_folder(desk, before.as_str().unwrap_or_default()).map(drop),
            Kept::Space(_) => {
                let (m, was) = (before.as_str().unwrap_or_default(), h.read(|st| crate::desk::hub::lead::lead_place::lead_machine(st, desk)));
                crate::desk::hub::lead::lead_place::prepare(h, desk, m, "")?;
                h.desk_lead_move(desk, None, was, false);
                Ok(())
            }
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
    let mine: Vec<(String, Kept, Value)> = all.iter().filter(|(_, a)| a.desk == desk).map(|(id, a)| (id.clone(), a.key.clone(), a.after.clone())).collect();
    drop(all);
    let (live, gone): (Vec<_>, Vec<_>) = mine.into_iter().partition(|(_, key, after)| matches!(key, Kept::Space(_)) || key.look(desk) == *after);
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
