//! The stand-in GitHub: `gh` as a script of the World's own, its `origin` the Desk's bare repository. It keeps each pull
//! request by its number (its branch, the branch it goes into, its checks, whether it merges by itself), so any number
//! can be open at once, and answers from what the repository really holds: a clash is a merge tried, a merge is a commit
//! on origin. What a person does on GitHub, and what GitHub does by itself, are verbs of the same script (`test …`).
//! What it is asked and doesn't know, it refuses, and keeps in `unknown`.

use super::super::team::git;
use super::rig::{Day, Setup};
use crate::testing::World;
use std::path::PathBuf;

/// The script. `$F` is its folder and `$B` the bare repository. A pull request `n` is the folder `$F/pr/n`: `head`,
/// `base`, `title`, `state` (OPEN, MERGED, CLOSED), `sha` (its head as it closed), `merge` (its merge), `auto` ("on"
/// when it merges by itself), `checks` ("<head> passed": of an older head, they run again). `$F/line` is the merge
/// queue, a number a row.
const GH: &str = r#"
echo "$@" >> "$F/args"
P="$F/pr"
g() { git -C "$B" -c user.name=GitHub -c user.email=noreply@example.test "$@"; }
no() { echo "$1" >&2; exit 1; }
get() { cat "$P/$1/$2" 2>/dev/null; }
put() { printf '%s' "$3" > "$P/$1/$2"; }
all() { ls "$P" | sort -n; }
opt() { want=$1; shift; while [ $# -gt 0 ]; do if [ "$1" = "$want" ]; then printf '%s' "$2"; return; fi; shift; done; }
has() { want=$1; shift; for a in "$@"; do [ "$a" = "$want" ] && return 0; done; return 1; }
open() { [ "$(get "$1" state)" = OPEN ]; }
tip() { if open "$1"; then g rev-parse "refs/heads/$(get "$1" head)"; else get "$1" sha; fi; }
checks() { set -- "$1" $(get "$1" checks); if [ "$2" = "$(tip "$1")" ]; then echo "$3"; else echo running; fi; }
tree() { g merge-tree --write-tree "refs/heads/$(get "$1" base)" "$(tip "$1")" 2>/dev/null; }
clashes() { ! tree "$1" >/dev/null; }
auto() { if [ "$(get "$1" auto)" = on ]; then echo '{"enabledAt":"now"}'; else echo null; fi; }
place() { grep -nx "$1" "$F/line" | cut -d: -f1; }
leave() { left=$(grep -vx "$1" "$F/line"); if [ -n "$left" ]; then echo "$left" > "$F/line"; else : > "$F/line"; fi; }
squash() {
  t=$(tree "$1") || no "Pull request #$1 is not mergeable: the merge commit cannot be cleanly created."
  b="refs/heads/$(get "$1" base)"
  c=$(g commit-tree "$t" -p "$b" -m "$(get "$1" title) (#$1)") || exit 1
  put "$1" sha "$(tip "$1")"; put "$1" merge "$c"; g update-ref "$b" "$c"; put "$1" state MERGED; leave "$1"
}
# GitHub by itself: one set to merge once its checks pass, passed.
alone() {
  open "$1" && [ "$(get "$1" auto)" = on ] && [ "$(checks "$1")" = passed ] && ! clashes "$1" || return 0
  put "$1" auto ''
  if [ -f "$F/has-queue" ]; then echo "$1" >> "$F/line"; else squash "$1"; fi
}
view() {
  c=$(checks "$1"); can=MERGEABLE; st=BLOCKED
  [ "$c" = passed ] && st=CLEAN
  if open "$1" && clashes "$1"; then can=CONFLICTING; st=DIRTY; fi
  case "$c" in passed) r='"COMPLETED","conclusion":"SUCCESS"';; failed) r='"COMPLETED","conclusion":"FAILURE"';; *) r='"IN_PROGRESS","conclusion":""';; esac
  m=$(get "$1" merge); if [ -n "$m" ]; then m="{\"oid\":\"$m\"}"; else m=null; fi
  echo "{\"state\":\"$(get "$1" state)\",\"mergeCommit\":$m,\"mergeable\":\"$can\",\"mergeStateStatus\":\"$st\",\"headRefOid\":\"$(tip "$1")\",\"autoMergeRequest\":$(auto "$1"),\"reviewDecision\":\"\",\"isDraft\":false,\"statusCheckRollup\":[{\"__typename\":\"CheckRun\",\"name\":\"CI\",\"status\":$r,\"detailsUrl\":\"https://example.test/o/r/actions/runs/$1/job/1\"}]}"
}
list() {
  state=$(opt --state "$@" | tr a-z A-Z); from=$(opt --head "$@"); into=$(opt --base "$@"); sep=; printf '['
  for n in $(all); do
    [ "$(get "$n" state)" = "$state" ] && [ "$(get "$n" head)" = "$from" ] || continue
    [ -z "$into" ] || [ "$(get "$n" base)" = "$into" ] || continue
    printf '%s{"url":"https://example.test/o/r/pull/%s","headRefOid":"%s","baseRefName":"%s"}' "$sep" "$n" "$(tip "$n")" "$(get "$n" base)"; sep=,
  done
  echo ']'
}
create() {
  from=$(opt --head "$@"); into=$(opt --base "$@")
  g rev-parse -q --verify "refs/heads/$from" >/dev/null && g rev-parse -q --verify "refs/heads/$into" >/dev/null || no "pull request create failed: Head sha can't be blank, Base sha can't be blank"
  [ -n "$(g rev-list "refs/heads/$into..refs/heads/$from")" ] || no "pull request create failed: No commits between $into and $from"
  [ "$(list --state open --head "$from" --base "$into")" = '[]' ] || no "a pull request for branch \"$from\" into branch \"$into\" already exists"
  n=$(($(all | wc -l) + 101)); mkdir -p "$P/$n"
  put "$n" head "$from"; put "$n" base "$into"; put "$n" title "$(opt --title "$@")"; put "$n" state OPEN
  echo "https://example.test/o/r/pull/$n"
}
merge() {
  n=${1##*/}; shift
  open "$n" || no "Pull request #$n is not open"
  if has --disable-auto "$@"; then put "$n" auto ''; exit 0; fi
  if has --auto "$@"; then
    [ -f "$F/no-auto" ] && no "GraphQL: Auto merge is not allowed for this repository (enablePullRequestAutoMerge)"
    [ -z "$(place "$n")" ] || exit 0
    put "$n" auto on; alone "$n"; exit 0
  fi
  at=$(opt --match-head-commit "$@")
  [ -z "$at" ] || [ "$at" = "$(tip "$n")" ] || no "Head branch was modified. Review and try the merge again."
  [ "$(checks "$n")" = passed ] || no "Pull request #$n is not mergeable: the base branch policy prohibits the merge."
  squash "$n"
}
queue() {
  for a in "$@"; do case "$a" in url=*) n=${a##*/};; esac; done
  at=$(place "$n")
  if [ -n "$at" ]; then q=true; at="{\"position\":$at}"; else q=false; at=null; fi
  echo "{\"data\":{\"resource\":{\"isInMergeQueue\":$q,\"mergeQueueEntry\":$at,\"autoMergeRequest\":$(auto "$n")}}}"
}
case "$1 $2" in
  'pr list') shift 2; list "$@";;
  'pr create') shift 2; create "$@";;
  'pr view') view "${3##*/}";;
  'pr merge') shift 2; merge "$@";;
  'run view') printf 'CI\trun\tassertion failed on GitHub for run %s\n' "$3";;
  'api graphql') queue "$@";;
  'test checks') put "$3" checks "$(tip "$3") $4"; alone "$3";;
  'test squash') squash "$3";;
  'test close') put "$3" sha "$(tip "$3")"; put "$3" state CLOSED; put "$3" auto ''; leave "$3";;
  'test drop') leave "$3";;
  *) echo "$@" >> "$F/unknown"; no "unknown command: $*";;
esac
"#;

fn folder(w: &World) -> PathBuf {
    w.home().join("github")
}

/// GitHub stands ready for a Desk set up as `s`: its repository has a merge queue when the Desk lands through one, and
/// lets a pull request merge by itself unless finished work goes to another branch than main (off is how GitHub makes
/// one), so a Desk that merges when checks pass goes both ways: GitHub merges it, or Cue does.
pub(super) fn opens(w: &World, s: &Setup) {
    let f = folder(w);
    std::fs::create_dir_all(f.join("pr")).unwrap();
    std::fs::write(f.join("line"), "").unwrap();
    let at = |p: PathBuf| p.to_string_lossy().to_string();
    std::fs::write(f.join("steps"), format!("F='{}'\nB='{}'\n{GH}", at(f.clone()), at(w.home().join("origin.git")))).unwrap();
    std::os::unix::fs::symlink(crate::testing::fake_claude::runner(), f.join("gh")).unwrap();
    if s.lands["how"] == "merge_queue" {
        std::fs::write(f.join("has-queue"), "").unwrap();
    } else if !s.onto.is_empty() {
        std::fs::write(f.join("no-auto"), "").unwrap();
    }
    in_use(w);
}

/// Cue asks this `gh`, never the Mac's own (said again after a restart: the World's hub is a new one).
pub(super) fn in_use(w: &World) {
    w.hub().desk_set_gh(&folder(w).join("gh").to_string_lossy());
}

/// What happens on GitHub, `args` to the script.
fn there(d: &Day, args: &[&str]) {
    let out = std::process::Command::new(folder(&d.w).join("gh")).args(args).output().unwrap();
    assert!(out.status.success(), "{}: GitHub refused {args:?}: {}", d.s.name, String::from_utf8_lossy(&out.stderr));
}

/// Item `id`'s open pull request, by its number.
#[track_caller]
pub(super) fn number(d: &Day, id: &str) -> String {
    let it = d.it(id);
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("review")), "{}: #{id}'s pull request is open: {it}", d.s.name);
    it["finish"]["pr"].as_str().unwrap().rsplit('/').next().unwrap().to_string()
}

/// GitHub's checks on `id`'s pull request end: "passed" or "failed".
pub(super) fn checks(d: &Day, id: &str, how: &str) {
    there(d, &["test", "checks", &number(d, id), how]);
}

/// A person merges `id`'s pull request there (or the merge queue does, its turn come).
pub(super) fn merge(d: &Day, id: &str) {
    there(d, &["test", "squash", &number(d, id)]);
}

/// A person closes `id`'s pull request there without merging it.
pub(super) fn close(d: &Day, id: &str) {
    there(d, &["test", "close", &number(d, id)]);
}

/// The merge queue takes `id`'s pull request out: its tests on top of the others failed.
pub(super) fn drops(d: &Day, id: &str) {
    there(d, &["test", "drop", &number(d, id)]);
}

/// Cue's looks at GitHub over the next minutes, one a minute.
pub(super) fn minutes(d: &Day, n: usize) {
    for _ in 0..n {
        d.w.advance(61_000);
        d.ticks(2);
    }
}

/// `id`'s row says `words` of where its pull request is.
#[track_caller]
pub(super) fn says(d: &Day, id: &str, words: &str) {
    let it = d.it(id);
    let row = format!("{} {}", it["finish"]["queue"].as_str().unwrap_or(""), it["finish"]["wait"].as_str().unwrap_or(""));
    assert!(row.contains(words), "{}: #{id}'s row says \"{words}\": {it}", d.s.name);
}

/// What the commit of `id`'s pull request `n` reads on the line: its title, and the number GitHub adds.
pub(super) fn subject(d: &Day, id: &str, n: &str) -> String {
    format!("{} (#{id}) (#{n})", d.it(id)["title"].as_str().unwrap())
}

/// Item `id`'s pull request goes in there, the way its Desk is set: open with its checks running, passed, then merged
/// by a person, by itself, or by the queue; after each, its row says what it waits on. The commit it makes.
pub(super) fn merges(d: &Day, id: &str) -> String {
    let n = number(d, id);
    let how = d.desk()["lands"]["set"]["how"].as_str().unwrap_or("").to_string();
    minutes(d, 1);
    let running = match how.as_str() {
        "merge_queue" => "testing",
        "pr_auto" => "checks",
        _ => "Waiting for its checks on GitHub",
    };
    says(d, id, running);
    d.look("its checks run on GitHub");
    checks(d, id, "passed");
    if how != "pr_auto" {
        minutes(d, 1);
        if how == "merge_queue" {
            says(d, id, "queued next to merge");
        } else {
            says(d, id, "ready for you to merge");
            assert_eq!(d.it(id)["finish"]["you"], true, "{}: it waits on you: {}", d.s.name, d.it(id));
        }
        d.look("its checks passed on GitHub");
        merge(d, id);
    }
    minutes(d, 1);
    all_known(d);
    subject(d, id, &n)
}

/// Cue asked GitHub nothing this stand-in doesn't know (it would pass for a refusal of GitHub's).
fn all_known(d: &Day) {
    let unknown = std::fs::read_to_string(folder(&d.w).join("unknown")).unwrap_or_default();
    assert!(unknown.is_empty(), "{}: the stand-in GitHub doesn't know: {unknown}", d.s.name);
}

/// How many pull requests were ever opened.
pub(super) fn opened(d: &Day) -> usize {
    std::fs::read_dir(folder(&d.w).join("pr")).unwrap().count()
}

/// Someone else's commit pushed to `line` on origin, from a clone of their own: `file` saying `text`.
pub(super) fn teammate(d: &Day, line: &str, file: &str, text: &str, subject: &str) {
    let theirs = d.w.home().join("teammate");
    if !theirs.exists() {
        git(d.w.home(), &["clone", "-q", &d.origin.as_ref().unwrap().to_string_lossy(), &theirs.to_string_lossy()]);
        git(&theirs, &["config", "user.email", "team@example.com"]);
        git(&theirs, &["config", "user.name", "Teammate"]);
    }
    git(&theirs, &["fetch", "-q", "origin"]);
    git(&theirs, &["checkout", "-q", "-B", line, &format!("origin/{line}")]);
    std::fs::write(theirs.join(file), text).unwrap();
    git(&theirs, &["add", "-A"]);
    git(&theirs, &["commit", "-q", "-m", subject]);
    git(&theirs, &["push", "-q", "origin", line]);
}
