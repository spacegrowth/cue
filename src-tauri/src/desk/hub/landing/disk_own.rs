//! Cue's own build folders on a machine, kept under its Desk's limit together (#1861). The Desk's lists (desk/
//! build_files.rs) name the project's folders (`src-tauri/target`), but Cue's Desk builds elsewhere: each item copy
//! into `desk-targets/<copy>` (its `src-tauri/target` only a link there, which a list's clear never follows), checks
//! and the installer into the shared `desk-target`, other Cargo projects' checks into `checks/warm-<n>.target`, and
//! the full test run into its tree's `src-tauri/target`. None was in any list, so none was ever counted or cleared:
//! 133 GB on one Mac, though the Limits said 30 GB.
//!
//! Here they're counted as one: over the limit (or on a disk under its free mark), the one used longest ago is
//! cleared whole first, then the next, until they fit. The one used last is kept while it fits the limit by itself,
//! so the next check or build starts warm. Never one a build holds (cargo's lock), one the full run holds (its lock),
//! nor one where anything changed in the last ten minutes (a build between two of its steps); otherwise, as for any
//! folder, `disk.rs`'s `cue_clear` rules apply. Each one's leftovers are trimmed when they fit.

use crate::desk::hub::landing::tree_files::{COPY_TARGETS, SHARED_TARGET};
use crate::desk::hub::landing::trees::TREES;

/// The shell function counting and clearing Cue's own build folders, after `disk.rs`'s COMMON: `cue_pool_add
/// <folder> <lock or "">` for each, then `cue_pool_run <1 to clear> <cap KB> <low KB>`. When one was last used is
/// its `debug` profile's time while that holds a build (a build writes its programs there); a cleared one's own
/// folder's time (clearing touches only what's inside), so a folder just cleared never passes for the one used last.
const POOL: &str = r#"cue_nl='
'
cue_pool=""
cue_pool_total=0
cue_pool_add() {
  if [ ! -d "$1" ] || [ -L "$1" ]; then return 0; fi
  cue_l="$(cue_clear "$1" look)"
  [ -z "$cue_l" ] || echo "$cue_l"
  case "$cue_l" in CUEDISK:size:*) ;; *) return 0 ;; esac
  cue_n="${cue_l#CUEDISK:size:}"; cue_n="${cue_n%%:*}"
  cue_pool_total=$(( cue_pool_total + ${cue_n:-0} ))
  if [ -n "$2" ] && ! cue_free_lock "$2"; then echo "CUEDISK:kept:a run is using it:$1"; return 0; fi
  if [ -d "$1/debug/deps" ]; then cue_pool="$cue_pool$1/debug$cue_nl"; else cue_pool="$cue_pool$1$cue_nl"; fi
}
cue_pool_run() {
  [ -n "$cue_pool" ] || return 0
  [ "$1" = 1 ] || return 0
  # The list split by lines only and no name expanded; both back as each one is cleared (cargo's profiles are found
  # by name patterns).
  set -f; cue_ifs="$IFS"; IFS="$cue_nl"
  cue_f="$(cue_free)"
  cue_newest="$(ls -dt $cue_pool 2>/dev/null | head -n 1)"
  cue_order="$(ls -dtr $cue_pool 2>/dev/null)"
  for cue_m in $cue_order; do
    set +f; IFS="$cue_ifs"
    cue_p="$cue_m"; case "$cue_m" in */debug) [ -d "$cue_m/deps" ] && cue_p="${cue_m%/debug}" ;; esac
    if [ "$cue_pool_total" -le "$2" ] && [ "${cue_f:-0}" -ge "$3" ]; then cue_clear "$cue_p" left; continue; fi
    cue_k="$(cue_kb "$cue_p")"
    if [ "$cue_m" = "$cue_newest" ] && [ "${cue_k:-0}" -le "$2" ] && [ "${cue_f:-0}" -ge "$3" ]; then cue_clear "$cue_p" left; continue; fi
    if [ -n "$(find "$cue_p" -maxdepth 2 -mmin -10 2>/dev/null | head -n 1)" ]; then echo "CUEDISK:kept:RECENT, so something may be building there:$cue_p"; continue; fi
    cue_o="$(cue_clear "$cue_p" all)"
    [ -z "$cue_o" ] || echo "$cue_o"
    case "$cue_o" in *CUEDISK:cleared:*)
      cue_n="${cue_o##*CUEDISK:cleared:}"; cue_n="${cue_n%%:*}"
      cue_pool_total=$(( cue_pool_total - ${cue_n:-0} )); cue_f=$(( ${cue_f:-0} + ${cue_n:-0} )) ;;
    esac
  done
  IFS="$cue_ifs"; set +f
}
"#;

/// Where the full test run (scripts/full-run.sh) keeps its tree, from the home folder: macOS's cache folder, else
/// the XDG one; and the lock it holds while it runs, beside the tree.
const FULL_RUNS: [&str; 2] = ["Library/Caches/cue-full-run", ".cache/cue-full-run"];

/// Lines adding Cue's own build folders on a machine: for each project folder there (`mains`, shell words), its
/// copies' and checks' build folders; the full run's; and, `checks` (this Mac's `<Cue folder>/checks`, "" elsewhere),
/// other Cargo projects' check-only build folders.
pub(crate) fn add_lines(mains: &[String], checks: &str) -> String {
    let q = crate::safe_git::sh_quote;
    let mut s = String::new();
    for m in mains {
        s.push_str(&format!("cue_pool_add {m}{} \"\"\n", q(&format!("/{TREES}/{SHARED_TARGET}"))));
        s.push_str(&format!("for cue_d in {m}{}/*; do cue_pool_add \"$cue_d\" \"\"; done\n", q(&format!("/{TREES}/{COPY_TARGETS}"))));
    }
    for f in FULL_RUNS {
        s.push_str(&format!("cue_pool_add \"$HOME\"{} \"$HOME\"{}\n", q(&format!("/{f}/tree/src-tauri/target")), q(&format!("/{f}/lock"))));
    }
    if !checks.is_empty() {
        s.push_str(&format!("for cue_d in {}/warm-*.target; do cue_pool_add \"$cue_d\" \"\"; done\n", q(checks)));
    }
    s
}

/// The script's part for Cue's own build folders: counted (`clear` false), or cleared down to `cap_kb` (and to
/// `low_kb` free). Appended to `disk.rs`'s trim script, whose COMMON it uses.
pub(crate) fn pool_script(mains: &[String], checks: &str, clear: bool, cap_kb: u64, low_kb: u64) -> String {
    let recent = crate::desk::hub::landing::disk::recent();
    format!("{}{}cue_pool_run {} {cap_kb} {low_kb}\ntrue\n", POOL.replace("RECENT", recent), add_lines(mains, checks), if clear { 1 } else { 0 })
}

#[cfg(test)]
#[path = "disk_own_tests.rs"]
mod tests;
