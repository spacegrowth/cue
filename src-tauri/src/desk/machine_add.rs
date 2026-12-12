//! The lead adding a machine and its folder to a Desk itself (#1641), when you name it or Cue already knows it:
//! `LANDS: add machine -> <machine> in <folder>`. Saved at once with Undo, as the lead's other Desk settings are
//! (desk/settings_ask.rs, desk/hub/lead/lands.rs), and noted in the Desk's Decisions (desk/hub/lead/machine_add.rs).
//! Taken when the machine is one of Cue's machines, or when your message the lead's turn answers names it: then it's
//! added to Cue's machines too, by that name, as + New → Machine adds one. Any other machine is refused, with why.

use serde_json::{json, Value};

/// The part's words, as the lead writes them.
fn is_part(part: &str) -> bool {
    let p = part.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    matches!(p.split_whitespace().collect::<Vec<_>>().join(" ").as_str(), "add machine" | "add a machine" | "machine add" | "add machines")
}

/// `<machine> in <folder>` split: the machine as written, and the folder when given (it starts `/` or `~`).
fn machine_and_folder(to: &str) -> (&str, Option<&str>) {
    let to = to.trim();
    let at = [" in /", " in ~", " in: /", " in: ~"].iter().filter_map(|m| to.find(m).map(|i| (i, m.len() - 1))).min();
    match at {
        Some((i, len)) => (to[..i].trim(), Some(to[i + len..].trim())),
        None => (to.trim_end_matches(" in").trim(), None),
    }
}

/// Whether your words `yours` name machine `name`: as a word of its own, any case ("use ayla-mac, in ~/dev").
pub(crate) fn named_in(yours: &str, name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && yours
            .split(|c: char| !(c.is_ascii_alphanumeric() || "@._-".contains(c)))
            .map(|w| w.trim_matches(['.', '-', '_']))
            .any(|w| w.eq_ignore_ascii_case(name))
}

/// The lead's `LANDS: add machine -> …` for Desk `desk` in config `c`, when `part` is it (None: another part). What's
/// saved (`kind` "machine_add": the machine, its folder, whether Cue's machines get it too) and the change in plain
/// words, or why not. `machines`: Cue's machines (name, label); `yours`: your message the lead's turn answers.
pub(crate) fn propose(c: &Value, desk: &str, part: &str, to: &str, machines: &[(String, String)], yours: Option<&str>) -> Option<Result<(Value, String), String>> {
    is_part(part).then(|| add(c, desk, to, machines, yours))
}

fn add(c: &Value, desk: &str, to: &str, machines: &[(String, String)], yours: Option<&str>) -> Result<(Value, String), String> {
    let (word, folder) = machine_and_folder(to);
    let word = word.trim_matches(['"', '`', '*', ',']).trim();
    if word.is_empty() {
        return Err("name the machine: LANDS: add machine -> <machine> in <folder there>".into());
    }
    let known = machines.iter().find(|(n, l)| n.eq_ignore_ascii_case(word) || (!l.is_empty() && l.eq_ignore_ascii_case(word)));
    let (name, shown, new) = match known {
        Some((n, l)) => (n.clone(), if l.is_empty() { n.clone() } else { l.clone() }, false),
        None if yours.is_some_and(|y| named_in(y, word)) => {
            if !crate::machines::valid_host(word) {
                return Err(format!("{word} can't be an SSH name (letters, digits, @ . _ - only): the user adds it in + New → Machine"));
            }
            (word.to_string(), word.to_string(), true)
        }
        None => {
            let names: Vec<&str> = machines.iter().map(|(n, l)| if l.is_empty() { n.as_str() } else { l.as_str() }).collect();
            let has = if names.is_empty() { "it has only this Mac".to_string() } else { format!("its machines: this Mac, {}", names.join(", ")) };
            return Err(format!("Cue doesn't know a machine called {word} and the user's message doesn't name it ({has}). Add one only when the user names it, or pick one Cue knows"));
        }
    };
    let pref = crate::desk::machine_pref::of_in(c, desk);
    let folder = match folder.map(crate::desk::machine_pref::clean_folder).transpose()? {
        Some(f) => f,
        None => pref.folder(&name).map(str::to_string).ok_or(format!("give the folder of this repository's clone on {shown}: LANDS: add machine -> {word} in <folder>"))?,
    };
    // Added to where new sessions start, after the places already there.
    let mut list = pref.spread();
    if !list.contains(&name) {
        list.push(name.clone());
    }
    let words = if new { format!("added {shown} (new to Cue) to the Desk's machines, in {folder}") } else { format!("added {shown} to the Desk's machines, in {folder}") };
    Ok((json!({ "kind": "machine_add", "machine": name, "folder": folder, "machines": list, "new": new }), words))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_known() -> Vec<(String, String)> {
        vec![("box".into(), String::new()), ("build-host".into(), "Builder".into())]
    }

    #[test]
    fn a_machine_cue_knows_is_added_with_its_folder() {
        let c = json!({});
        let (set, words) = propose(&c, "cue", "add machine", "box in ~/code/cue/", &box_known(), None).unwrap().unwrap();
        assert_eq!(set, json!({ "kind": "machine_add", "machine": "box", "folder": "~/code/cue", "machines": ["", "box"], "new": false }));
        assert_eq!(words, "added box to the Desk's machines, in ~/code/cue");
        // By its label, after the machines already ticked, and with the folder the Desk already has there.
        let c = json!({ "project": { "machine": { "cue": { "machine": "", "machines": ["", "box"], "folders": { "box": "/srv/cue", "build-host": "/srv/b" } } } } });
        let (set, _) = propose(&c, "cue", "Add machine", "builder", &box_known(), None).unwrap().unwrap();
        assert_eq!((set["machine"].as_str(), set["folder"].as_str()), (Some("build-host"), Some("/srv/b")));
        assert_eq!(set["machines"], json!(["", "box", "build-host"]));
        assert!(propose(&c, "cue", "machines", "box", &box_known(), None).is_none(), "another part is another file's");
    }

    #[test]
    fn a_machine_you_named_is_added_and_one_nobody_named_is_refused() {
        let c = json!({});
        let yours = "use demo-mac, in ~/development/cue";
        let (set, words) = propose(&c, "cue", "add machine", "demo-mac in ~/development/cue", &box_known(), Some(yours)).unwrap().unwrap();
        assert_eq!((set["machine"].as_str(), set["new"].as_bool()), (Some("demo-mac"), Some(true)));
        assert!(words.contains("new to Cue"), "{words}");
        let why = propose(&c, "cue", "add machine", "other-mac in ~/cue", &box_known(), Some(yours)).unwrap().unwrap_err();
        assert!(why.contains("doesn't know a machine called other-mac") && why.contains("this Mac, box, Builder"), "{why}");
        let why = propose(&c, "cue", "add machine", "demo-mac in ~/cue", &box_known(), None).unwrap().unwrap_err();
        assert!(why.contains("doesn't name it"), "no message of yours: {why}");
        // A folder: a full path, or one the Desk has; none for a machine it hasn't used is refused.
        assert!(propose(&c, "cue", "add machine", "box", &box_known(), None).unwrap().unwrap_err().contains("give the folder"));
        assert!(named_in("Use Demo-Mac.", "demo-mac") && !named_in("use demo-mac2", "demo-mac") && !named_in("ademo-mac", "demo-mac"));
    }
}
