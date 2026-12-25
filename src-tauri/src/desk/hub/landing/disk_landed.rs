//! Build folders left in landed items' copies on another machine (#1979). A copy there is cleared as its item lands
//! (disk.rs `desk_disk_landed_there`), but only that once: when Cue couldn't reach the machine then, something there
//! had just changed, or you hadn't said yes yet, its build output stayed for good, and one Mac's item copies filled
//! its disk while this Mac's were kept in check.
//!
//! So each look at a machine other than this Mac (`desk_disk_place`) sizes the build folders (its Desk's `clear`
//! list, and its teammates' copies') in each copy there whose item's work is on its main line, and clears them when
//! together they're over the Desk's limit or that disk is under its free mark, with your yes there (`allowed`). A
//! copy is touched only while it's still that item's work: on the item's own branch, nothing in it not committed, and
//! no item not landed working in the same folder. Never the project's folder itself; within a copy, disk.rs's
//! `cue_clear` rules apply to each folder.

use crate::desk::hub::landing::disk::{each_line, teammates_lines};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// The most copies looked at on one machine, newest landed first.
const MOST: usize = 200;

/// A landed item's copy on a machine, as the store has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LandedCopy {
    pub id: String,
    pub desk: String,
    /// The copy's folder there, and the item's branch in it.
    pub folder: String,
    pub branch: String,
    /// Its project's folder on this Mac ("" none), to suggest its lists from.
    pub here: String,
}

/// A landed copy with the folders cleared in it: its Desk's `clear` list, and its teammates' copies' (#1503).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CopyLists {
    pub folder: String,
    pub branch: String,
    pub clear: Vec<String>,
    pub agents: Vec<String>,
}

/// The folder on this Mac of the project item `it`'s copy is of: the repository it was routed to (#1987), else its
/// Desk's. "" for none here.
pub(crate) fn here_of(st: &Store, it: &DeskItem) -> String {
    it.in_repo.as_ref().map(|r| r.repo.clone()).filter(|r| !r.is_empty()).unwrap_or_else(|| crate::desk::hub::core::view::desk_folder(st, &it.project))
}

/// Whether item `it`'s work is on its main line (its landing's commit step passed).
fn landed(it: &DeskItem) -> bool {
    it.finish.as_ref().is_some_and(|f| f.landed())
}

/// The copies on `machine` (never this Mac: its own copies go as they land) of items whose work landed, newest
/// first, one per folder; none in a folder an item not landed works in too.
pub(crate) fn landed_copies(st: &Store, machine: &str) -> Vec<LandedCopy> {
    if machine.is_empty() {
        return Vec::new();
    }
    let there = |it: &DeskItem| it.remote.as_ref().filter(|r| r.machine == machine && !r.folder.is_empty()).cloned();
    let busy: Vec<String> = st.desk.items.iter().filter(|it| !landed(it)).filter_map(|it| there(it).map(|r| r.folder)).collect();
    let mut found: Vec<(u64, &DeskItem, crate::desk::RemoteWork)> = st.desk.items.iter().filter(|it| landed(it)).filter_map(|it| there(it).map(|r| (it.done_at.unwrap_or(it.updated), it, r))).collect();
    found.sort_by_key(|(at, _, _)| std::cmp::Reverse(*at));
    let mut out: Vec<LandedCopy> = Vec::new();
    for (_, it, r) in found {
        if r.branch.is_empty() || busy.contains(&r.folder) || out.iter().any(|c| c.folder == r.folder) {
            continue;
        }
        let here = here_of(st, it);
        out.push(LandedCopy { id: it.id.clone(), desk: it.project.clone(), folder: r.folder, branch: r.branch, here });
        if out.len() == MOST {
            break;
        }
    }
    out
}

/// `copies` with each one's lists (`lists_for`, asked once a Desk and project). Asks git and reads settings: never with the store
/// held.
pub(crate) fn resolved(copies: Vec<LandedCopy>) -> Vec<CopyLists> {
    let mut lists: Vec<((String, String), (Vec<String>, Vec<String>))> = Vec::new();
    let mut out = Vec::new();
    for c in copies {
        let of = (c.desk, c.here);
        if !lists.iter().any(|(d, _)| *d == of) {
            let (b, agents) = crate::desk::hub::landing::disk::lists_for(&of.0, &of.1);
            lists.push((of.clone(), (b.clear, agents)));
        }
        let (clear, agents) = lists.iter().find(|(d, _)| *d == of).map(|(_, l)| l.clone()).unwrap_or_default();
        if !clear.is_empty() || !agents.is_empty() {
            out.push(CopyLists { folder: c.folder, branch: c.branch, clear, agents });
        }
    }
    out
}

/// One copy's lines, in a subshell of their own: each folder given to `cue_lc` (sized or cleared, by `$cue_lc_mode`),
/// once it's checked to be still that item's work.
fn copy_lines(c: &CopyLists) -> String {
    let q = crate::safe_git::sh_quote;
    let name = std::path::Path::new(&c.folder).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut s = format!("(\ncue_copy={}\ncue_name={}\n", q(&c.folder), q(&name));
    s.push_str(concat!(
        "[ -d \"$cue_copy\" ] || exit 0\n",
        "cue_g=\"$(git -C \"$cue_copy\" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)\"\n",
        "if [ -z \"$cue_g\" ] || [ \"$(git -C \"$cue_copy\" rev-parse --absolute-git-dir 2>/dev/null)\" = \"$cue_g\" ]; then exit 0; fi\n",
        "cue_repo=\"$(dirname \"$cue_g\")\"\n",
    ));
    s.push_str(&format!("if [ \"$(git -C \"$cue_copy\" symbolic-ref --short -q HEAD)\" != {} ]; then echo \"CUEDISK:kept:it's on other work now:$cue_copy\"; exit 0; fi\n", q(&c.branch)));
    s.push_str("if [ -n \"$(git -C \"$cue_copy\" status --porcelain 2>/dev/null)\" ]; then echo \"CUEDISK:kept:it has work not committed:$cue_copy\"; exit 0; fi\n");
    s.push_str(&each_line(&c.clear, "cue_copy", "cue_lc"));
    s.push_str(&teammates_lines("cue_copy", &c.agents, "cue_lc", false));
    s.push_str(")\n");
    s
}

/// The script's part for landed copies, after disk.rs's COMMON: all sized, then cleared when `clear` (your yes) and
/// together over `cap_kb` or with under `low_kb` free.
pub(crate) fn landed_script(copies: &[CopyLists], clear: bool, cap_kb: u64, low_kb: u64) -> String {
    if copies.is_empty() {
        return String::new();
    }
    let mut s = String::from("cue_lc() { cue_clear \"$1\" \"$cue_lc_mode\"; }\ncue_lc_copies() {\n");
    for c in copies {
        s.push_str(&copy_lines(c));
    }
    s.push_str("true\n}\n");
    s.push_str(&format!(
        r#"cue_lc_mode=look
cue_lc_seen="$(cue_lc_copies)"
[ -z "$cue_lc_seen" ] || echo "$cue_lc_seen"
cue_lc_total="$(printf '%s\n' "$cue_lc_seen" | sed -n 's/^CUEDISK:size:\([0-9][0-9]*\):.*/\1/p' | awk '{{s+=$1}} END {{print s+0}}')"
cue_lc_free="$(cue_free)"
if [ {clear} = 1 ] && {{ [ "${{cue_lc_total:-0}}" -gt {cap_kb} ] || [ "${{cue_lc_free:-0}}" -lt {low_kb} ]; }}; then cue_lc_mode=all; cue_lc_copies; fi
true
"#,
        clear = if clear { 1 } else { 0 }
    ));
    s
}

#[cfg(test)]
#[path = "disk_landed_tests.rs"]
mod tests;
