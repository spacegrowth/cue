//! Codex's models for + New's Model row (#1713): what Codex's own app server lists (`model/list`, every page, the
//! hidden ones left out, as a session's /model lists them: hub/terminal_only.rs) on the machine a Codex starts on, in
//! the environment it starts in there. The one picked goes to the hosted Codex's `thread/start` as its `model`
//! (+ New passes it as `--model`, which hub/starting.rs `model_apart` takes off the command line); none picked, Codex
//! runs on its own default (its config.toml, else its catalog's).

use serde::Serialize;
use serde_json::{json, Value};

/// One of Codex's models: its id as `thread/start` takes it, the name and description Codex gives it, and whether
/// it's Codex's default there.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CodexModel {
    pub value: String,
    pub label: String,
    pub desc: String,
    pub default: bool,
}

/// One `model/list` page as models (hidden ones left out), and the cursor of the next page (None: the last).
pub fn page_models(page: &Value) -> Result<(Vec<CodexModel>, Option<Value>), String> {
    let data = page.get("data").and_then(Value::as_array).ok_or("Codex returned no model list")?;
    let models = data
        .iter()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| {
            let value = m["model"].as_str().filter(|v| !v.is_empty())?;
            Some(CodexModel { value: value.into(), label: m["displayName"].as_str().unwrap_or(value).into(), desc: m["description"].as_str().unwrap_or_default().into(), default: m["isDefault"] == true })
        })
        .collect();
    let next = page.get("nextCursor").filter(|c| !c.is_null()).cloned();
    Ok((models, next))
}

/// Every page of Codex's list, from an app server `c` runs (codex_once.rs).
fn read_with(c: std::process::Command) -> Result<Vec<CodexModel>, String> {
    let mut codex = super::codex_once::Once::start(c, 30)?;
    let (mut all, mut cursor) = (vec![], Value::Null);
    loop {
        let page = codex.request("model/list", json!({ "limit": 100, "cursor": cursor, "includeHidden": false }))?;
        let (models, next) = page_models(&page)?;
        all.extend(models);
        match next {
            None => return Ok(all),
            Some(n) if n == cursor => return Err("Codex repeated its model-list cursor".into()),
            Some(n) => cursor = n,
        }
    }
}

/// What a read gave: Codex's list, or why there's none.
type Read = Result<Vec<CodexModel>, String>;

/// Each machine's last read while Cue runs, a failed one too: + New is served it on every open (a Codex that isn't
/// there isn't started again each time) and asks again only on Reload (`fresh`). And the machines being read now: one
/// read at a time on each, what else asks meanwhile waiting for it (`done`) rather than starting an app server of its
/// own.
#[derive(Default)]
struct Kept {
    lists: std::collections::HashMap<String, Read>,
    reading: std::collections::HashSet<String>,
}

static KEPT: std::sync::LazyLock<(std::sync::Mutex<Kept>, std::sync::Condvar)> = std::sync::LazyLock::new(Default::default);

/// A read of `machine`'s list under way; when dropped (done, or failed by a panic), the next asker is woken.
struct Reading<'a>(&'a str);

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let (kept, done) = &*KEPT;
        crate::locking::lock(kept, "codex models kept").reading.remove(self.0);
        done.notify_all();
    }
}

/// Codex's models on `machine` ("" this Mac): as read before unless `fresh`. Err: Codex isn't there, or didn't say.
pub fn listed(machine: &str, fresh: bool) -> Read {
    listed_with(machine, fresh, || {
        let at = if machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(machine) };
        read_with(super::codex_once::command(machine, "")?).map_err(|e| format!("couldn't read Codex's models on {at}: {e}"))
    })
}

/// `machine`'s list as `read` gives it: what was kept from before (a failure too) unless `fresh` (Reload), which
/// clears it first. A read already under way there is waited for and its outcome served, to a Reload too: the Reload
/// clears the list, waits for the read already running, and gets that read's result rather than starting another.
/// With none under way, this one reads, and what it gives is kept.
fn listed_with(machine: &str, fresh: bool, read: impl FnOnce() -> Read) -> Read {
    let (kept, done) = &*KEPT;
    let mut k = crate::locking::lock(kept, "codex models kept");
    if fresh {
        k.lists.remove(machine);
    }
    while k.reading.contains(machine) {
        k = crate::locking::Guard::wait(k, done);
    }
    if let Some(r) = k.lists.get(machine) {
        return r.clone();
    }
    k.reading.insert(machine.to_string());
    drop(k);
    let _reading = Reading(machine);
    let r = read();
    crate::locking::lock(kept, "codex models kept").lists.insert(machine.to_string(), r.clone());
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_lists_codexs_models_without_hidden_ones_and_says_where_the_next_starts() {
        let page = json!({ "data": [
            { "model": "gpt-6.3-astra", "displayName": "GPT-6.3-Astra", "description": "Most capable", "hidden": false, "isDefault": true },
            { "model": "old-one", "displayName": "Old", "description": "", "hidden": true, "isDefault": false },
            { "model": "gpt-6.3-mini", "description": "Fast", "hidden": false, "isDefault": false },
        ], "nextCursor": "p2" });
        let (l, next) = page_models(&page).unwrap();
        assert_eq!(l, vec![
            CodexModel { value: "gpt-6.3-astra".into(), label: "GPT-6.3-Astra".into(), desc: "Most capable".into(), default: true },
            CodexModel { value: "gpt-6.3-mini".into(), label: "gpt-6.3-mini".into(), desc: "Fast".into(), default: false },
        ]);
        assert_eq!(next, Some(json!("p2")));
        assert_eq!(page_models(&json!({ "data": [], "nextCursor": null })).unwrap().1, None);
        assert!(page_models(&json!({})).is_err());
    }

    /// A read that failed is served as it was on every open, without reading again, until Reload reads again; what
    /// that read gives is then kept in its place.
    #[test]
    fn a_failed_read_stays_failed_until_reload_which_tries_again() {
        let machine = format!("codex-models-test-{}", crate::model::now_ms());
        let reads = std::cell::Cell::new(0);
        let failing = || {
            reads.set(reads.get() + 1);
            Err::<Vec<CodexModel>, String>("couldn't read Codex's models on this Mac: Codex stopped".into())
        };
        let one = CodexModel { value: "gpt-6".into(), label: "GPT-6".into(), desc: String::new(), default: true };
        let working = || {
            reads.set(reads.get() + 1);
            Ok(vec![one.clone()])
        };
        assert!(listed_with(&machine, false, failing).is_err());
        assert_eq!(reads.get(), 1);
        assert_eq!(listed_with(&machine, false, working), Err("couldn't read Codex's models on this Mac: Codex stopped".into()), "the failure kept");
        assert_eq!(reads.get(), 1, "not read again on an open");
        assert_eq!(listed_with(&machine, true, working), Ok(vec![one.clone()]), "Reload reads again");
        assert_eq!(reads.get(), 2);
        assert_eq!(listed_with(&machine, false, failing), Ok(vec![one.clone()]), "the new list kept in the failure's place");
        assert_eq!(reads.get(), 2);
        assert!(listed_with(&machine, true, failing).is_err(), "Reload tries again even over a good list");
        assert_eq!(reads.get(), 3);
        crate::locking::lock(&KEPT.0, "codex models kept").lists.remove(&machine);
    }

    /// Two opens at once: one app server, the second waiting for the first's read and served what it gave.
    #[test]
    fn two_asking_at_once_share_one_read() {
        let machine = format!("codex-models-once-{}", crate::model::now_ms());
        let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (started_tx, started) = std::sync::mpsc::channel();
        let slow = {
            let (reads, machine) = (reads.clone(), machine.clone());
            std::thread::spawn(move || {
                listed_with(&machine, false, || {
                    reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    Ok(vec![CodexModel { value: "gpt-6".into(), label: "GPT-6".into(), desc: String::new(), default: true }])
                })
            })
        };
        started.recv().unwrap();
        let second = listed_with(&machine, false, || {
            reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err("a second app server".into())
        });
        let first = slow.join().unwrap();
        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1, "one read");
        assert_eq!(second, first, "the second served the first's list");
        assert_eq!(second.map(|l| l.len()), Ok(1));
        crate::locking::lock(&KEPT.0, "codex models kept").lists.remove(&machine);

        // A Reload while a read runs: the list cleared, the running read waited for, and its result served.
        let (started_tx, started) = std::sync::mpsc::channel();
        let slow = {
            let (reads, machine) = (reads.clone(), machine.clone());
            std::thread::spawn(move || {
                listed_with(&machine, false, || {
                    reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    Err("Codex stopped before it answered".into())
                })
            })
        };
        started.recv().unwrap();
        let reloaded = listed_with(&machine, true, || {
            reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(vec![])
        });
        assert_eq!(slow.join().unwrap(), Err("Codex stopped before it answered".into()));
        assert_eq!(reloaded, Err("Codex stopped before it answered".into()), "the Reload got the running read's result");
        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 2, "no read of its own");
        crate::locking::lock(&KEPT.0, "codex models kept").lists.remove(&machine);
    }

    /// A stand-in app server with two pages: every page is read, in order.
    #[test]
    fn every_page_codex_lists_is_read() {
        let script = r#"while IFS= read -r l; do
case "$l" in
*'"initialize"'*) echo '{"id":1,"result":{}}' ;;
*'"cursor":null'*) echo '{"id":2,"result":{"data":[{"model":"a","hidden":false,"isDefault":true}],"nextCursor":"c2"}}' ;;
*'"cursor":"c2"'*) echo '{"id":3,"result":{"data":[{"model":"b","hidden":false}],"nextCursor":null}}' ;;
esac
done"#;
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", script]);
        let l = read_with(c).unwrap();
        assert_eq!(l.iter().map(|m| (m.value.as_str(), m.default)).collect::<Vec<_>>(), [("a", true), ("b", false)]);
    }
}
