//! An item whose branch is already on its Desk's landing line before its session said DONE (#1882): a pull request of
//! it merged by hand, a merge or cherry-pick by anyone, a squash of it. Cue only noticed a merge it was waiting for, so
//! such an item sat in Working with its work landed. Now, about once a minute, each item at work in a copy of its own,
//! with its session idle and its copy clean, whose commits are all on main or one of its Desk's lines (here or as the
//! remote has it) moves on to Ready to check by itself: a step on its Thread, a row in the Desk's Activity, its
//! session told to stop. Its copy goes when everything in it is landed, else it's kept with its branch.

use crate::desk::hub::core::desk::{at_work, decide, Effects};
use crate::desk::hub::landing::tree_files::{remove, rev, snapshot};
use crate::desk::hub::landing::unlanded::{item_lines, landed_on, rev_left};
use crate::desk::hub::prelude::*;
use crate::desk::ItemTree;
use std::sync::atomic::{AtomicU64, Ordering};

/// How often the tick looks (ms), and how often it reads a line from its remote (ms).
const LOOK_MS: u64 = 60_000;
const FETCH_MS: u64 = 5 * 60_000;
static LOOKED: AtomicU64 = AtomicU64::new(0);
static FETCHED: AtomicU64 = AtomicU64::new(0);

/// An item to look at: at work, its own copy here, its session idle on it.
struct Open {
    id: String,
    tree: ItemTree,
    lines: Vec<String>,
}

/// The items of every Desk at work in a copy of their own on this Mac, nobody at work on them now.
fn open_items(st: &Store) -> Vec<Open> {
    st.desk
        .items
        .iter()
        .filter(|i| i.state == "working" && i.paused.is_none() && i.remote.is_none() && !st.desk.run.finish_claims.contains(&i.id))
        .filter(|i| i.holder.as_ref().is_some_and(|h| !at_work(st, h)))
        .filter_map(|i| i.tree.clone().filter(|t| !t.branch.is_empty()).map(|tree| Open { id: i.id.clone(), lines: item_lines(i), tree }))
        .collect()
}

/// Copy `t`'s work, landed: (the line it's on, its commit in full) when the copy holds commits of its own, nothing
/// uncommitted, and all of them are on main or one of `lines` (in its history, merged, or squashed). Else None.
fn landed(t: &ItemTree, lines: &[String]) -> Option<(String, String, bool)> {
    let head = rev(&t.path, "HEAD")?;
    if rev(&t.repo, &format!("{}^{{commit}}", t.base)).as_deref() == Some(head.as_str()) {
        return None;
    }
    let work = snapshot(&t.path);
    if work.is_none() || work != rev(&t.path, "HEAD^{tree}") || rev_left(&t.repo, &head, lines) != 0 {
        return None;
    }
    // In a line's history: its copy holds nothing that isn't landed. Squashed: kept, to be safe.
    match landed_on(&t.repo, &head, lines) {
        Some((line, _)) => Some((line, head, true)),
        None => Some((lines.first().cloned().unwrap_or_else(|| "main".into()), head, false)),
    }
}

/// Item `o.id` to finishing, claimed so the landing line leaves it alone, its work landed on `line` as `full`; its copy
/// let go (`spent`: removed, else kept with its branch). A step on it, its holder told to stop. None: it moved meanwhile.
fn moved(st: &mut Store, o: &Open, line: &str, full: &str, spent: bool, now: u64) -> Option<Effects> {
    let it = st.desk.item_mut(&o.id).filter(|i| i.state == "working" && i.tree.as_ref().is_some_and(|t| t.path == o.tree.path))?;
    let short: String = full.chars().take(7).collect();
    let holder = it.holder.clone().unwrap_or_default();
    let project = it.project.clone();
    crate::desk::hub::turn::heard::begin_finishing(it, "Cue".into(), now);
    if let Some(f) = it.finish.as_mut() {
        (f.repo, f.commit) = (o.tree.repo.clone(), full.to_string());
    }
    if it.commit.is_empty() {
        (it.commit, it.commit_in) = (short.clone(), vec![(o.tree.repo.clone(), short.clone())]);
    }
    let mut fx = Effects { items: vec![o.id.clone()], ..Default::default() };
    if let Some(t) = it.tree.take().filter(|_| !spent) {
        let mut kept = it.clone();
        kept.tree = Some(t);
        fx.trees_gone.push(kept);
    }
    st.desk.run.finish_claims.insert(o.id.clone());
    let id = &o.id;
    let words = format!("Desk item #{id}: its work is already on {line} ({short}), merged before you said DONE, so it's moved to Ready to check. Stop work on it.");
    fx.sends.push(crate::desk::hub::core::desk::kinded((holder.to().to_string(), words), crate::sessions::Kind::Route));
    let text = format!("Moved #{id} to Ready to check: its work is already on {line} ({short})");
    decide(st, &project, Some(id.clone()), "Cue", "", &text, "its branch was merged before its session said DONE", now, &mut fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
    }
    Some(fx)
}

impl Hub {
    /// Each second's tick (server::tick): about once a minute, the items whose work is landed already moved on, off
    /// the tick's thread.
    pub(crate) fn desk_merged_tick(&self) {
        let now = now_ms();
        if now < LOOKED.load(Ordering::Relaxed) + LOOK_MS {
            return;
        }
        LOOKED.store(now, Ordering::Relaxed);
        let fetch = now >= FETCHED.load(Ordering::Relaxed) + FETCH_MS;
        if fetch {
            FETCHED.store(now, Ordering::Relaxed);
        }
        self.later(0, move |h| h.desk_merged_check(fetch));
    }

    /// Every item at work whose work is on its landing line already, moved on to Ready to check (`fetch`: each line
    /// read from its remote first, once per repository).
    pub(crate) fn desk_merged_check(&self, fetch: bool) {
        let open = self.read(open_items);
        let mut read: Vec<(String, String)> = Vec::new();
        for o in open {
            for line in o.lines.iter().filter(|_| fetch) {
                if !read.iter().any(|(r, l)| *r == o.tree.repo && l == line) {
                    self.fetch_line(&o.tree.repo, line);
                    read.push((o.tree.repo.clone(), line.clone()));
                }
            }
            let Some((line, full, spent)) = landed(&o.tree, &o.lines) else { continue };
            self.desk_merged_move(&o, &line, &full, spent);
        }
    }

    /// Item `o` moved on with its work on `line` as `full`: to Ready to check as a landing ends, a row in Activity.
    fn desk_merged_move(&self, o: &Open, line: &str, full: &str, spent: bool) {
        let now = now_ms();
        let Some(fx) = self.write(|st| moved(st, o, line, full, spent, now)) else { return };
        if spent {
            remove(&o.tree);
        }
        self.desk_done(fx);
        self.finish_to_check(&o.id);
        self.write(|st| st.desk.run.finish_claims.remove(&o.id));
        let _ = self.desk_trees_free(&o.tree.repo);
    }
}
