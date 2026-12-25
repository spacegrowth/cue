//! Finished items' copies on another machine let go (#1983). On this Mac an item's copy goes as it lands (trees.rs);
//! one on another machine only went when the next was made there (remote_setup.rs `own_copy`), and only with nothing
//! git ignores in it, which any copy that was ever built in has. So they stayed for good and filled the disk.
//!
//! With each look at the disks (disk.rs `desk_disk_tick`), each project's clone on a machine other than this Mac has
//! its own list of copies gone through there, not the items' records: an item that moved to another machine, or whose
//! session made its copy by hand, has no record of it. A copy goes when all of these hold:
//!
//! - it's on a branch made for a copy: an item's (`desk/<id>`) or a teammate's (`worktree-agent-…`);
//! - its item is closed, and no session (live, parked), teammate or other program works in it. A teammate's copy, or
//!   one of an item Cue doesn't know, must also have had nothing change in it for a day;
//! - nothing in it is unsaved: no edit, no new file git doesn't ignore, and no other copy inside it that stays;
//! - its commits landed: they're in the main line there, or are the commit Cue landed, or change nothing the main line
//!   doesn't have, or are the same change as the commit that landed its item.
//!
//! Anything git can't answer counts as a no. It's removed by `git worktree remove`, never forced, so git checks again;
//! its branch stays. What git ignores in it (build output) goes with it, as on this Mac. A copy that stays because of
//! its work loses only its build folders, when you also said yes to clearing those there (#1426). Nothing at all is
//! removed or cleared here without a yes of its own, asked in the Desk's lead's chat.

use crate::desk::hub::landing::copies::size_words;
use crate::desk::hub::landing::disk::{allow, allowed, common, each_line, lists_for, read_said, Said};
use crate::desk::hub::landing::lands_on::{folder_on, run_at};
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::prelude::*;
use std::collections::BTreeSet;

/// How long one look may go on before it stops where it is, the rest left for the next (seconds): under the longest a
/// call to a machine may take (machines/mod.rs `CALL_CAP`).
const STOP_AFTER: u64 = 200;
const LIMIT: std::time::Duration = std::time::Duration::from_secs(290);

/// The start of a yes to removing copies, as kept (disk.rs `allow`) and on its card: `copies:<Desk>:<machine>`.
const KEY: &str = "copies:";

/// A Desk's clones on a machine, and what tells which of their copies are done with.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClonesThere {
    pub machine: String,
    pub desk: String,
    /// The Desk's folder on this Mac ("" none), to suggest its build folders from.
    pub here: String,
    /// The clones' folders there.
    pub folders: BTreeSet<String>,
    /// The refs there that have landed work, besides the main line Cue sends (`refs/cue/landed/…`).
    pub lines: BTreeSet<String>,
    /// Items whose copies stay (open), and closed ones, each with the commit Cue landed ("" none).
    pub open: Vec<String>,
    pub closed: Vec<(String, String)>,
    /// Folders there a session or a teammate works in.
    pub used: BTreeSet<String>,
}

/// What a look said: the copies that may go (or went), and those that stay with why.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Looked {
    pub old: Vec<(u64, String)>,
    pub gone: Vec<(u64, String)>,
    pub kept: Vec<(String, String)>,
    /// It stopped before the last copy (`STOP_AFTER`).
    pub more: bool,
}

fn key(desk: &str, machine: &str) -> String {
    format!("{KEY}{desk}:{machine}")
}

/// The Desk and machine of a card's or a kept yes's `key`, if it's one for copies.
pub(crate) fn key_of(k: &str) -> Option<(String, String)> {
    k.strip_prefix(KEY)?.split_once(':').map(|(d, m)| (d.to_string(), m.to_string()))
}

/// The clone a copy at `folder` belongs to: the folder before `/.claude/worktrees/`, else the folder itself (git is
/// asked there which clone that is).
fn clone_of(folder: &str) -> String {
    folder.split_once(&format!("/{TREES}/")).map_or(folder, |(c, _)| c).trim_end_matches('/').to_string()
}

/// Each Desk's clones on each machine but this Mac: from the items in the store, and `saved`, every item in Cue's
/// database (the store holds only the last two days' done ones, so older copies were never found, #1983).
pub(crate) fn clones_there(st: &Store, saved: &[crate::desk::DeskItem]) -> Vec<ClonesThere> {
    let held: std::collections::HashSet<&str> = st.desk.items.iter().map(|i| i.id.as_str()).collect();
    let items: Vec<&crate::desk::DeskItem> = st.desk.items.iter().chain(saved.iter().filter(|i| !held.contains(i.id.as_str()))).collect();
    let mut out: Vec<ClonesThere> = Vec::new();
    for it in &items {
        let Some(r) = it.remote.as_ref().filter(|r| !r.machine.is_empty() && st.desk.lead.contains_key(&it.project)) else { continue };
        let i = out.iter().position(|c| c.machine == r.machine && c.desk == it.project).unwrap_or_else(|| {
            let folders = folder_on(st, &it.project, &r.machine).into_iter().collect();
            let here = crate::desk::hub::core::view::desk_folder(st, &it.project);
            out.push(ClonesThere { machine: r.machine.clone(), desk: it.project.clone(), here, folders, ..Default::default() });
            out.len() - 1
        });
        if !r.folder.is_empty() {
            out[i].folders.insert(clone_of(&r.folder));
        }
        if r.base.starts_with("refs/") {
            out[i].lines.insert(r.base.clone());
        } else if !r.base.is_empty() {
            out[i].lines.insert(format!("refs/heads/{}", r.base));
        } else if !r.remote.is_empty() && !r.onto.is_empty() {
            out[i].lines.insert(format!("refs/remotes/{}/{}", r.remote, r.onto));
        }
    }
    if out.is_empty() {
        return out;
    }
    let is_open = |i: &crate::desk::DeskItem| !matches!(i.state.as_str(), "done" | "dropped");
    let open: Vec<String> = items.iter().filter(|i| is_open(i)).map(|i| i.id.clone()).collect();
    let landed = |i: &crate::desk::DeskItem| i.remote.as_ref().filter(|_| i.finish.as_ref().is_some_and(|f| f.landed())).map(|r| r.sha.clone()).unwrap_or_default();
    let closed: Vec<(String, String)> = items.iter().filter(|i| !is_open(i)).map(|i| (i.id.clone(), landed(i))).collect();
    for c in &mut out {
        c.open = open.clone();
        c.closed = closed.clone();
        c.used = used_on(st, &c.machine);
    }
    out
}

/// The folders on `machine` a session (live or parked) or one of its teammates at work is in.
fn used_on(st: &Store, machine: &str) -> BTreeSet<String> {
    let live = || st.sessions.iter().filter(|s| s.origin.machine == machine);
    let mates = live().flat_map(|s| s.team.iter()).filter(|t| t.working()).map(|t| t.worktree.clone());
    let parked = st.parked.iter().filter(|p| p.session.origin.machine == machine).map(|p| p.session.origin.cwd.clone());
    live().map(|s| s.origin.cwd.clone()).chain(mates).chain(parked).filter(|f| !f.is_empty()).collect()
}

/// The script's own words, after disk.rs's COMMON. `cue_landed <copy> <id>`: its commits landed. `cue_look <copy>
/// <branch> <clone>`: one copy looked at, and removed with `$cue_go` 1.
const WORDS: &str = r#"cue_t0="$(date +%s)"
GIT_OPTIONAL_LOCKS=0; export GIT_OPTIONAL_LOCKS
cue_cwds="$(lsof -a -d cwd -Fn 2>/dev/null | sed -n 's/^n//p'; for p in /proc/[0-9]*/cwd; do readlink "$p" 2>/dev/null; done)"
cue_inside() { while IFS= read -r p; do case "$p" in "$1"|"$1"/*) return 0 ;; esac; done; return 1; }
cue_patch() { git -C "$cue_repo" diff "$1" "$2" 2>/dev/null | git patch-id --stable 2>/dev/null | cut -d' ' -f1; }
cue_landed() {
  cue_h="$(git -C "$1" rev-parse -q --verify HEAD 2>/dev/null)" || return 1
  cue_sha="$(printf '%s\n' "$cue_closed" | sed -n "s/^$2 //p" | head -n 1)"
  [ -n "$cue_sha" ] && [ "$cue_h" = "$cue_sha" ] && return 0
  [ -n "$cue_refs" ] || return 1
  if cue_left="$(git -C "$cue_repo" rev-list --max-count=1 "$cue_h" --not $cue_refs 2>/dev/null)" && [ -z "$cue_left" ]; then return 0; fi
  for cue_r in $cue_refs; do
    cue_b="$(git -C "$cue_repo" merge-base "$cue_h" "$cue_r" 2>/dev/null)" || continue
    cue_tree="$(git -C "$cue_repo" rev-parse -q --verify "$cue_r^{tree}" 2>/dev/null)" || continue
    if cue_m="$(git -C "$cue_repo" merge-tree --write-tree --merge-base="$cue_b" "$cue_r" "$cue_h" 2>/dev/null)" && [ "$cue_m" = "$cue_tree" ]; then return 0; fi
    [ -n "$2" ] || continue
    cue_p="$(cue_patch "$cue_b" "$cue_h")"
    [ -n "$cue_p" ] || continue
    for cue_k in $(git -C "$cue_repo" rev-list --max-count=10 --fixed-strings --grep="(#$2)" "$cue_b..$cue_r" 2>/dev/null); do
      [ "$(cue_patch "$cue_k^" "$cue_k")" = "$cue_p" ] && return 0
    done
  done
  return 1
}
cue_stays() {
  echo "CUECOPY:kept:$1:$cue_c"
  if [ "$cue_builds" = 1 ] && [ "$cue_quiet" = 1 ] && { [ -z "$cue_id" ] || [ "$2" = clean ]; }; then cue_build_folders; fi
}
cue_look() {
  cue_c="$1"
  if [ ! -d "$cue_c" ] || [ -L "$cue_c" ]; then return 0; fi
  if [ "$(git -C "$cue_c" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" != "$cue_git" ] || [ "$(git -C "$cue_c" rev-parse --absolute-git-dir 2>/dev/null)" = "$cue_git" ]; then return 0; fi
  case "$2" in desk/*) cue_id="${2#desk/}" ;; worktree-agent-*) cue_id="" ;; *) return 0 ;; esac
  case "$cue_id" in *[!A-Za-z0-9_-]*) return 0 ;; esac
  cue_at="${cue_c##*/}"; cue_at="${cue_at#desk-}"
  case "$cue_open" in *" $cue_id "*|*" $cue_at "*) return 0 ;; esac
  if printf '%s\n' "$cue_used" "$cue_cwds" | cue_inside "$cue_c"; then return 0; fi
  cue_quiet=1
  # Its files, and git's record of its commits (never the index: only asking git about a copy can write that).
  cue_own="$(git -C "$cue_c" rev-parse --absolute-git-dir 2>/dev/null)"
  [ -z "$(find "$cue_c" "$cue_own/HEAD" "$cue_own/logs" -maxdepth 3 -mmin -1440 2>/dev/null | head -n 1)" ] || cue_quiet=0
  if [ "$cue_quiet" = 0 ] && ! printf '%s\n' "$cue_closed" | grep -q "^$cue_id "; then return 0; fi
  if ! cue_s="$(git -C "$cue_c" status --porcelain --untracked-files=all 2>/dev/null)"; then echo "CUECOPY:kept:git can't read it:$cue_c"; return 0; fi
  if [ -n "$cue_s" ]; then cue_stays "it has work not committed" dirty; return 0; fi
  if printf '%s\n' "$cue_list" | while IFS= read -r p; do case "$p" in "$cue_c"/*) [ -d "$p" ] && echo in ;; esac; done | grep -q in; then cue_stays "another copy is inside it" clean; return 0; fi
  if ! cue_landed "$cue_c" "$cue_id"; then cue_stays "it has work not on the main line" clean; return 0; fi
  if [ "$cue_go" = 1 ]; then
    cue_n="$(cue_kb "$cue_c")"
    if git -C "$cue_repo" worktree remove "$cue_c" >/dev/null 2>&1 </dev/null; then echo "CUECOPY:gone:${cue_n:-0}:$cue_c"; else echo "CUECOPY:kept:git wouldn't remove it:$cue_c"; fi
  elif [ "$cue_size" = 1 ]; then echo "CUECOPY:old:$(cue_kb "$cue_c"):$cue_c"; fi
}
cue_clone() {
  cue_git="$(git -C "$1" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" || return 0
  case "$cue_done" in *"|$cue_git|"*) return 0 ;; esac
  cue_done="$cue_done|$cue_git|"
  cue_repo="$cue_git"
  cue_refs="$(git -C "$cue_repo" for-each-ref --format='%(refname)' refs/cue/landed $cue_lines 2>/dev/null | tr '\n' ' ')"
  cue_all="$(git -C "$cue_repo" worktree list --porcelain 2>/dev/null)"
  cue_list="$(printf '%s\n' "$cue_all" | sed -n 's/^worktree //p')"
  # The deepest first: one inside another goes before it.
  printf '%s\n' "$cue_all" | awk '/^worktree /{w=substr($0,10); b=""; l=0} /^branch refs\/heads\//{b=substr($0,19)} /^locked/{l=1} /^$/{if (w!="" && b!="" && !l) print length(w) "\t" b "\t" w; w=""} END{if (w!="" && b!="" && !l) print length(w) "\t" b "\t" w}' | sort -rn | while IFS="$(printf '\t')" read -r _ cue_br cue_w; do
    if [ $(( $(date +%s) - cue_t0 )) -gt STOP_AFTER ]; then echo "CUECOPY:more"; break; fi
    cue_look "$cue_w" "$cue_br" </dev/null
  done
}
"#;

/// The script looking at `c`'s copies: removed with `go`, only sized with `size`; `builds`: the folders cleared in
/// those that stay (none without your yes to that).
pub(crate) fn script(c: &ClonesThere, go: bool, size: bool, builds: &[String]) -> String {
    let q = crate::safe_git::sh_quote;
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let on = |b: bool| if b { 1 } else { 0 };
    let open: Vec<&str> = c.open.iter().map(String::as_str).filter(|i| plain(i)).collect();
    let closed: Vec<String> = c.closed.iter().filter(|(i, s)| plain(i) && (s.is_empty() || plain(s))).map(|(i, s)| format!("{i} {s}")).collect();
    let used: Vec<&str> = c.used.iter().map(String::as_str).collect();
    let mut s = format!("{}{}{}", crate::safe_git::SH_GIT, common(), WORDS.replace("STOP_AFTER", &STOP_AFTER.to_string()));
    s.push_str(&format!("cue_build_folders() {{\n{}true\n}}\n", each_line(builds, "cue_c", "cue_clear_all")));
    s.push_str("cue_clear_all() { cue_clear \"$1\" all; }\n");
    s.push_str(&format!("cue_go={}\ncue_size={}\ncue_builds={}\ncue_done=\"\"\n", on(go), on(size), on(!builds.is_empty())));
    s.push_str(&format!("cue_open={}\ncue_closed={}\ncue_used={}\n", q(&format!(" {} ", open.join(" "))), q(&closed.join("\n")), q(&used.join("\n"))));
    s.push_str(&format!("cue_lines={}\n", q(&c.lines.iter().filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))).cloned().collect::<Vec<_>>().join(" "))));
    for f in &c.folders {
        s.push_str(&format!("cue_clone {}\n", crate::machines::remote_dir(f)));
    }
    s.push_str("true\n");
    s
}

/// What the script said of the copies (its CUEDISK lines are disk.rs `read_said`'s).
pub(crate) fn read(out: &str) -> Looked {
    let mut l = Looked::default();
    for line in out.lines().filter_map(|x| x.trim().strip_prefix("CUECOPY:")) {
        let mut p = line.splitn(3, ':');
        let (what, a, path) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or("").to_string());
        match what {
            "old" => l.old.push((a.parse().unwrap_or(0), path)),
            "gone" => l.gone.push((a.parse().unwrap_or(0), path)),
            "kept" => l.kept.push((path, a.to_string())),
            "more" => l.more = true,
            _ => {}
        }
    }
    l
}

/// The question put to you: how many copies on `machine`, how big, and what stays.
pub(crate) fn ask_words(machine: &str, l: &Looked) -> String {
    let n = l.old.len();
    let kb = l.old.iter().map(|(k, _)| k).sum();
    let (copies, their) = if n == 1 { ("item's working copy", "Its") } else { ("items' working copies", "Their") };
    format!(
        "Remove {n}{} finished {copies} on {} ({})? {their} work has landed and nothing is using {}. From then on each goes once its item is done; one with work not committed or not landed always stays (only its build files are cleared).",
        if l.more { " or more" } else { "" },
        crate::desk::hub::landing::health::shown(machine),
        size_words(kb),
        if n == 1 { "it" } else { "them" },
    )
}

impl Hub {
    /// Each Desk's clones on other machines looked at. Off the hub's threads.
    pub(crate) fn desk_copies_there_look(&self) {
        for c in self.desk_clones_there() {
            self.desk_copies_there(&c);
        }
    }

    fn desk_clones_there(&self) -> Vec<ClonesThere> {
        let saved = crate::db::desk_all_items("");
        self.read(|st| clones_there(st, &saved))
    }

    /// Clones `c` looked at: with your yes their done-with copies go; without it they're sized and you're asked, once a
    /// launch.
    pub(crate) fn desk_copies_there(&self, c: &ClonesThere) {
        let k = key(&c.desk, &c.machine);
        let go = allowed(&k);
        let ask = !go && !self.read(|st| st.desk.run.disk.get(&c.machine).is_some_and(|s| s.asked_copies.contains(&k)));
        if !go && !ask {
            return;
        }
        let builds = if go && allowed(&c.machine) { lists_for(&c.desk, &c.here).1 } else { Vec::new() };
        let out = match run_at(&c.machine, &script(c, go, ask, &builds), LIMIT) {
            Ok(o) => o,
            Err(e) => {
                eprintln!("cue: desk: finished items' copies on {} not looked at: {}", crate::desk::hub::landing::health::shown(&c.machine), e.trim());
                return;
            }
        };
        let l = read(&out);
        for (path, why) in &l.kept {
            eprintln!("cue: desk: copy {path} on {} stays: {why}", crate::desk::hub::landing::health::shown(&c.machine));
        }
        // What went shows with what was cleared there.
        let mut said: Said = read_said(&out);
        said.cleared.extend(l.gone.iter().cloned());
        if said.freed() > 0 {
            self.desk_disk_saw(&c.machine, &said, now_ms());
        }
        if ask && !l.old.is_empty() {
            self.desk_copies_there_ask(c, k, &l);
        }
    }

    fn desk_copies_there_ask(&self, c: &ClonesThere, k: String, l: &Looked) {
        let Some(lead) = self.read(|st| st.desk.lead_sid(&c.desk).map(str::to_string)) else { return };
        self.write(|st| st.desk.run.disk.entry(c.machine.clone()).or_default().asked_copies.push(k.clone()));
        let id = self.desk_ask(&lead, &c.desk, &ask_words(&c.machine, l), &["Yes".to_string(), "Not now".to_string()], None, None);
        if let Some(id) = id {
            self.write(|st| {
                if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                    it.tool_input["desk_disk"] = json!(k);
                }
            });
        }
    }

    /// Your yes to removing Desk `desk`'s finished copies on `machine`: kept, and they go now.
    pub(crate) fn desk_copies_there_yes(&self, desk: String, machine: String) {
        allow(&key(&desk, &machine));
        self.later(0, move |h| {
            for c in h.desk_clones_there().into_iter().filter(|c| c.desk == desk && c.machine == machine) {
                h.desk_copies_there(&c);
            }
        });
    }
}

#[cfg(test)]
#[path = "copies_there_tests.rs"]
mod tests;
