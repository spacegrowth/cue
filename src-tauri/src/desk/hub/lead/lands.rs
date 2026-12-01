//! The lead changing how work lands (#381), when you ask it in plain words: its `LANDS: <part> -> <choice>` line
//! (desk/parse.rs) is asked of you with the change in plain words ("Change how work lands on cue: check → none?"). Only
//! your yes saves it (desk/lands.rs save), as the settings screen would; a no leaves it. The lead never saves it itself,
//! and can't set a push to main to stop asking (desk/lands.rs propose). A way to land added, removed or made the
//! default (`LANDS: way <name> -> …`, desk/ways.rs) is asked the same way. So are the Desk's other settings (#1227,
//! desk/settings_ask.rs): the model for new sessions, its machines and how many at once on each, the branch finished
//! work goes on, and Away, each saved on your yes where the settings screen saves it.

use crate::hub::Hub;
use crate::desk::hub::core::view::desk_folder;
use serde_json::{json, Value};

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
            None => crate::desk::settings_ask::propose(&c, &project, place, &p.part, &p.to, &machines, crate::desk::model_pick::listed)
                .unwrap_or_else(|| crate::desk::lands::propose(&c, &project, place, &p.part, &p.to, &p.steps).map_err(|why| {
                    // A part that's none of them: the lead told every part it can name.
                    if why.contains("isn't a part") { format!("{why}; or the Desk's {}", crate::desk::settings_ask::PARTS) } else { why }
                })),
        };
        let (set, words) = match proposed {
            Ok(x) => x,
            Err(why) => return self.desk_lands_tell(&p.lsid, format!("Not asked: LANDS: {} -> {}: {why}. Nothing changed.", p.part, p.to)),
        };
        // A Desk setting that isn't about landing (its `kind`) says so; the rest are how work lands.
        let question = if set.get("kind").is_some_and(Value::is_string) { format!("Change {name}'s Desk settings: {words}?") } else { format!("Change how work lands on {name}: {words}?") };
        let Some(id) = self.desk_ask(&p.lsid, &p.desk, &question, &["Yes".into(), "No".into()], None, None) else { return };
        // What it changes, so a newer change to the same thing replaces this one and a change to another stays asked.
        let about = set.get("kind").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| p.part.trim().to_ascii_lowercase());
        let about = if about == "machine_at_once" { format!("{about} {}", set["machine"].as_str().unwrap_or_default()) } else { about };
        let lands = json!({ "project": project, "name": name, "folder": folder, "set": set, "words": words, "why": p.why, "about": about });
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
        let project = lands["project"].as_str().unwrap_or_default();
        let name = lands["name"].as_str().unwrap_or(project);
        let words = lands["words"].as_str().unwrap_or_default();
        let set = &lands["set"];
        let kind = set.get("kind").and_then(Value::as_str);
        let what = if kind.is_some() { format!("{name}'s Desk settings") } else { format!("how work lands on {name}") };
        let said = if !yes {
            format!("The user said no to changing {what} ({words}). Nothing changed.")
        } else {
            let saved = match kind {
                Some(k) => self.desk_setting_save(project, k, set),
                None => {
                    let place = crate::desk::lands::place_of(lands["folder"].as_str().unwrap_or_default());
                    crate::desk::lands::save(project, place, set).map(|_| ())
                }
            };
            match saved {
                Ok(()) => {
                    self.changed();
                    format!("The user said yes: {what} changed ({words}). It shows on the settings screen.")
                }
                Err(e) => format!("The user said yes, but {what} couldn't be changed ({words}): {e}"),
            }
        };
        self.desk_lands_tell(lsid, said);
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
            // Away keeps its rules as they are; its lead is told as Away goes on or off (desk/hub/away/away.rs).
            "away" => self.desk_away_set(desk, &json!({ "on": set["on"].as_bool().unwrap_or(false), "budget": set["budget"] })).map(|_| ()),
            k => Err(format!("{k} isn't a Desk setting")),
        }
    }

    /// How work lands on Desk `desk`, as its lead reads it (desk/hub/lead/run.rs desk_summary).
    pub(crate) fn desk_lands_line(&self, desk: &str) -> String {
        let folder = self.read(|st| desk_folder(st, desk));
        let mut line = crate::desk::lands::lead_line(&crate::desk::lands::lands_of(desk, &folder));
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
        // The branch finished work goes on (#1190), when it isn't main.
        let onto = crate::desk::lands::onto_of(desk);
        if !onto.is_empty() {
            line.push_str(&format!("Finished work goes on the {onto} branch, not main (the owner's setting).\n"));
        }
        // How many at once on each (#711): a new session for a machine that has that many of the Desk's items at work
        // waits for room there, or goes to another place ticked.
        let mut caps: Vec<String> = spread.iter().filter(|m| !m.is_empty() && crate::machines::get(m).is_some()).map(|m| format!("{} {}", crate::machines::display_name(m), p.at_once(m))).collect();
        // This Mac's is its Items at once (its folders for items of their own), when another machine is ticked too.
        let mac = crate::desk::lands::lands_known(desk, &folder);
        if !caps.is_empty() && spread.iter().any(String::is_empty) && mac.at == "copy" {
            caps.insert(0, format!("this Mac {}", mac.at_once));
        }
        caps.dedup();
        if !caps.is_empty() {
            line.push_str(&format!("Most of this Desk's items at work at once (the owner's setting): {}. A new session for a machine at its number waits for room there, or starts on another place ticked; it starts by itself.\n", caps.join(", ")));
        }
        line
    }

    fn desk_lands_tell(&self, lsid: &str, words: String) {
        let sid = lsid.to_string();
        self.later(0, move |h| {
            if let Err(e) = h.tell(&sid, &words, crate::sessions::Kind::Answer) {
                eprintln!("cue: desk: couldn't tell the lead about how work lands: {e}");
            }
        });
    }
}
