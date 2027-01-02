//! Build files kept from filling the disk (#1426). What's cleared is each Desk's own setting (desk/build_files.rs:
//! suggested from its project, changed in its settings, Disk space), done on each machine by one shell script run there
//! (`run_at`: this Mac's /bin/sh, or a machine's over Cue's link), the same script tested on scratch folders here:
//!
//! - As an item lands, its Desk's `clear` folders for that copy go at once (`desk_disk_landed`). Never in a copy with
//!   work not committed.
//! - Its Desk's `trim` folders (shared caches) are trimmed only when nothing is landing, checking, building or
//!   installing, nor running all the tests (`busy`), every `TRIM_EVERY` (`desk_disk_tick`): one over `CAP_KB`, or any on
//!   a disk with under `LOW_KB` free, is cleared; under it, only what cargo builds leave that none reads again.
//! - Cue's own build folders (its copies', its checks', the full run's) are counted together against the same limit
//!   and cleared oldest first, busy or not, each one in use left (disk_own.rs, #1861).
//! - On another machine, landed items' copies whose build folders weren't cleared as they landed are cleared then too,
//!   over the same limit or under the same free mark (disk_landed.rs, #1979), and the copies themselves go once done with
//!   (copies_there.rs, #1983).
//!
//! Whatever the list says, a folder is never cleared when it's a link (what it points at isn't the copy's), a checkout,
//! git keeps or sees files in it, a build holds it (cargo's lock), or, with no lock to tell, anything in it changed
//! in the last ten minutes (tried again later). A folder's contents go, the folder stays.
//!
//! Nothing is cleared on a machine until you say yes there, once (`allowed`): till then Cue only looks (free space,
//! what it would clear and its size) and a Desk's lead asks you in its chat, in one line, once a launch per machine.
//! Each machine's free space is on the Desk's settings, Disk space (`view`). One still low after its look is said to its
//! Desk's lead once a day (disk_low.rs, #1996).

use crate::desk::build_files::BuildFiles;
use crate::desk::hub::landing::lands_on::{folder_on, lands_on, run_at};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::prelude::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// How often the shared caches are looked at, and trimmed when they may be.
pub(crate) const TRIM_EVERY: u64 = 30 * 60 * 1000;
/// A shared cache over this is cleared whole (KB): 30 GB unless its Desk says otherwise (Limits, #1551).
pub(crate) const CAP_KB: u64 = crate::desk::lands::limits::COPIES_CAP.default as u64 * 1024 * 1024;
/// Under this free on its disk (KB), a shared cache is cleared whatever its size: 20 GB unless its Desk says otherwise.
pub(crate) const LOW_KB: u64 = crate::desk::lands::limits::COPIES_LOW.default as u64 * 1024 * 1024;
/// How long one machine's script may take (clearing tens of GB takes a while).
const LIMIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// What Cue last saw of a machine's disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Seen {
    /// Free space on its disk (KB), when it said.
    pub free_kb: Option<u64>,
    /// When (ms).
    pub at: u64,
    /// The shared caches' size there (KB), as last looked.
    pub caches_kb: u64,
    /// When build files were last cleared there (ms), and how much (KB).
    pub cleared_at: u64,
    pub cleared_kb: u64,
    /// You were asked about it this launch.
    pub asked: bool,
    /// The Desks' finished copies there you were asked about this launch (copies_there.rs, #1983).
    #[serde(skip)]
    pub asked_copies: Vec<String>,
    /// You said yes to clearing build files there (`allowed`, as last read: the file isn't read with the store held).
    pub ok: bool,
    /// Landed copies' clears left for later (something there changed just now): tried again on the next tick.
    #[serde(skip)]
    pub later: Vec<String>,
    /// When its looks first found it low (0: it has room), and when a lead was last told (ms; disk_low.rs, #1996).
    #[serde(skip)]
    pub low_since: u64,
    #[serde(skip)]
    pub low_said: u64,
}

/// What one run of the script said.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Said {
    pub free_kb: Option<u64>,
    /// (KB freed, folder) of each one cleared.
    pub cleared: Vec<(u64, String)>,
    /// (folder, why) of each one left as it was.
    pub kept: Vec<(String, String)>,
    /// (KB, folder) of each one looked at.
    pub sizes: Vec<(u64, String)>,
}

impl Said {
    pub(crate) fn freed(&self) -> u64 {
        self.cleared.iter().map(|(k, _)| k).sum()
    }
    pub(crate) fn size(&self) -> u64 {
        self.sizes.iter().map(|(k, _)| k).sum()
    }
    /// Something was left only because it changed just now: worth trying again.
    pub(crate) fn again(&self) -> bool {
        self.kept.iter().any(|(_, w)| w.starts_with(RECENT))
    }
}

/// Why a folder with no lock to tell is left: something may be building there.
const RECENT: &str = "it changed in the last ten minutes";

/// The script's markers, read.
pub(crate) fn read_said(out: &str) -> Said {
    let mut s = Said::default();
    for l in out.lines().filter_map(|l| l.trim_end().strip_prefix("CUEDISK:")) {
        let (kind, rest) = l.split_once(':').unwrap_or((l, ""));
        match kind {
            "free" => s.free_kb = rest.trim().parse().ok(),
            "cleared" | "size" => {
                let (n, path) = rest.split_once(':').unwrap_or(("0", rest));
                let n = n.trim().parse().unwrap_or(0);
                if kind == "cleared" { s.cleared.push((n, path.to_string())) } else { s.sizes.push((n, path.to_string())) }
            }
            "kept" => {
                let (why, path) = rest.split_once(':').unwrap_or((rest, ""));
                s.kept.push((path.to_string(), why.to_string()));
            }
            _ => {}
        }
    }
    s
}

/// The script's own words. How a lock is taken (lockf where there is one, flock where there isn't, as
/// scripts/full-run.sh does); a cargo build folder's profiles (the folders cargo locks); and `cue_clear <folder>
/// <all|left|look>`, which never clears what the module's notes say it never does.
const COMMON: &str = r#"cue_lock() { if command -v lockf >/dev/null 2>&1; then lockf -s -t 0 "$1"; elif command -v flock >/dev/null 2>&1; then flock -n "$1"; else return 1; fi; }
cue_free_lock() { [ -f "$1" ] || return 0; ( exec 9<"$1" && cue_lock 9 ); }
cue_profiles() { for p in "$1"/* "$1"/*/*; do if [ -d "$p" ] && [ ! -L "$p" ] && { [ -f "$p/.cargo-lock" ] || [ -d "$p/deps" ]; }; then printf '%s\n' "$p"; fi; done; }
cue_building() { cue_profiles "$1" | while IFS= read -r p; do for l in "$p/.cargo-lock" "$p/.cargo-build-lock"; do cue_free_lock "$l" || echo held; done; done | grep -q held; }
cue_kb() { du -sk "$1" 2>/dev/null | awk '{print $1+0}'; }
cue_free() { df -Pk "${1:-$HOME}" 2>/dev/null | awk 'NR==2 {print $4+0}'; }
cue_clear_profile() {
  ( if [ -f "$1/.cargo-lock" ]; then exec 9<"$1/.cargo-lock" && cue_lock 9 || exit 1; fi
    if [ -f "$1/.cargo-build-lock" ]; then exec 8<"$1/.cargo-build-lock" && cue_lock 8 || exit 1; fi
    if [ "$2" = all ]; then find "$1" -mindepth 1 -maxdepth 1 ! -name .cargo-lock ! -name .cargo-build-lock -exec rm -rf {} +
    else find "$1/deps" -maxdepth 1 -name '*.rcgu.o' -exec rm -f {} + 2>/dev/null; fi
    exit 0 )
}
cue_clear() {
  if [ -L "$1" ]; then echo "CUEDISK:kept:it's a link to another folder:$1"; return 0; fi
  [ -d "$1" ] || return 0
  cue_t="$(cd "$1" && pwd -P)" || return 0
  case "$cue_t" in /|"$(cd "$HOME" && pwd -P)") echo "CUEDISK:kept:it's a whole folder, not build files:$1"; return 0 ;; esac
  if [ -e "$cue_t/.git" ]; then echo "CUEDISK:kept:it's a checkout, not build files:$1"; return 0; fi
  if [ -n "$(git -C "$cue_t" ls-files -- . 2>/dev/null | head -n 1)" ] || [ -n "$(git -C "$cue_t" status --porcelain -- . 2>/dev/null | head -n 1)" ]; then echo "CUEDISK:kept:git keeps files in it:$1"; return 0; fi
  if [ "$2" = look ]; then echo "CUEDISK:size:$(cue_kb "$cue_t"):$1"; return 0; fi
  cue_before="$(cue_kb "$cue_t")"
  if [ -n "$(cue_profiles "$cue_t")" ]; then
    if cue_building "$cue_t"; then echo "CUEDISK:kept:a build is going there:$1"; return 0; fi
    cue_profiles "$cue_t" | while IFS= read -r p; do cue_clear_profile "$p" "$2"; done
  else
    [ "$2" = all ] || return 0
    if [ -n "$(find "$cue_t" -maxdepth 2 -mmin -10 2>/dev/null | head -n 1)" ]; then echo "CUEDISK:kept:RECENT, so something may be building there:$1"; return 0; fi
    find "$cue_t" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
  fi
  cue_after="$(cue_kb "$cue_t")"
  echo "CUEDISK:cleared:$(( ${cue_before:-0} - ${cue_after:-0} )):$1"
}
"#;

pub(crate) fn common() -> String {
    let words = COMMON.replace("RECENT", RECENT);
    // In Cue's own tests, the real disk of the Mac they run on is never what's read (#2202).
    #[cfg(test)]
    let words = format!("{}{words}", crate::testing::disk::STAND_IN);
    words
}

/// Why a folder is left when something changed in it just now, for disk_own.rs's part of the script.
pub(crate) fn recent() -> &'static str {
    RECENT
}

/// A path for the script: quoted for the shell.
fn q(p: &str) -> String {
    crate::safe_git::sh_quote(p)
}

/// Entry `e` of a Desk's list as a shell word: in `$base` (the copy, or the project's folder), or a full path; `{repo}`
/// as `$cue_repo`, `{copy}` as `$cue_name`, `~/` as `$HOME`. With a last `/*`: (the folder, true) for each in it.
pub(crate) fn word(e: &str, base: &str) -> (String, bool) {
    let each = e.ends_with("/*");
    let e = e.trim_end_matches("/*");
    let (head, rest) = if let Some(r) = e.strip_prefix("{repo}") {
        ("\"$cue_repo\"".to_string(), r.to_string())
    } else if let Some(r) = e.strip_prefix("~/") {
        ("\"$HOME\"".to_string(), format!("/{r}"))
    } else if e.starts_with('/') {
        (String::new(), e.to_string())
    } else {
        (format!("\"${base}\""), format!("/{e}"))
    };
    let parts: Vec<String> = rest.split("{copy}").map(|p| if p.is_empty() { String::new() } else { q(p) }).collect();
    (format!("{head}{}", parts.join("\"$cue_name\"")), each)
}

/// The lines doing `f` to each entry (`cue_clear <word> <mode>`, or `cue_one <word>`).
pub(crate) fn each_line(entries: &[String], base: &str, call: &str) -> String {
    let mut s = String::new();
    for e in entries {
        match word(e, base) {
            (w, true) => s.push_str(&format!("for cue_d in {w}/*; do {call} \"$cue_d\"; done\n")),
            (w, false) => s.push_str(&format!("{call} {w}\n")),
        }
    }
    s
}

/// Where Claude Code puts a teammate's copy (a subagent's own worktree) in the folder its session works in.
pub(crate) const TEAMMATES: &str = ".claude/worktrees/agent-";

/// A day in minutes: a teammate's copy where nothing changed for that long is done with.
const TEAMMATE_IDLE_MIN: u64 = 24 * 60;

/// The build folders cleared in a teammate's copy (#1503): those of the Desk's `clear` list that are in the copy itself
/// (not `{repo}`, `{copy}` or a full path), and what the project at `top` (its folder on this Mac, "" none) suggests.
/// Its copy is a checkout of the same project, so it builds into the same folders.
pub(crate) fn teammate_entries(b: &BuildFiles, top: &str) -> Vec<String> {
    let suggested = if top.is_empty() { Vec::new() } else { crate::desk::build_files::suggest(top).clear };
    let mut out: Vec<String> = Vec::new();
    for e in b.clear.iter().chain(suggested.iter()) {
        let own = !(e.starts_with('/') || e.starts_with("~/") || e.contains("{repo}") || e.contains("{copy}"));
        if own && !out.contains(e) {
            out.push(e.clone());
        }
    }
    out
}

/// The lines doing `call` to `entries` in each teammate's copy under the folder in `$base`; `idle`: only in one where
/// nothing changed for a day (one of a session still at work keeps its build folders).
pub(crate) fn teammates_lines(base: &str, entries: &[String], call: &str, idle: bool) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let skip = if idle { format!("  if [ -n \"$(find \"$cue_a\" -maxdepth 3 -mmin -{TEAMMATE_IDLE_MIN} 2>/dev/null | head -n 1)\" ]; then continue; fi\n") } else { String::new() };
    format!("for cue_a in \"${base}\"/{TEAMMATES}*; do\n  if [ ! -d \"$cue_a\" ] || [ -L \"$cue_a\" ]; then continue; fi\n{skip}{}done\n", each_line(entries, "cue_a", call))
}

/// The script clearing (`look` false) or sizing a landed item's copy's build folders: `clear`, its Desk's list, in the
/// copy at `copy` of project folder `repo`. Nothing when the copy has work not committed; `gone`: the copy was removed
/// as it landed, so a copy there now is another's and nothing is touched. `repo` empty (a copy on another machine):
/// the project folder its git names, and nothing when `copy` is that folder itself rather than a copy of it.
/// `agents`: the folders cleared in each teammate's copy in it (`teammate_entries`).
pub(crate) fn clear_script(copy: &str, repo: &str, (clear, agents): (&[String], &[String]), gone: bool, look: bool) -> String {
    let name = std::path::Path::new(copy).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut s = common();
    s.push_str(&format!("cue_copy={}\ncue_name={}\ncue_repo={}\n", q(copy), q(&name), q(repo)));
    if repo.is_empty() {
        s.push_str(concat!(
            "cue_g=\"$(git -C \"$cue_copy\" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)\"\n",
            "if [ -z \"$cue_g\" ] || [ \"$(git -C \"$cue_copy\" rev-parse --absolute-git-dir 2>/dev/null)\" = \"$cue_g\" ]; then exit 0; fi\n",
            "cue_repo=\"$(dirname \"$cue_g\")\"\n"
        ));
    }
    s.push_str("echo \"CUEDISK:free:$(cue_free)\"\n");
    if gone {
        s.push_str("if [ -e \"$cue_copy\" ]; then exit 0; fi\n");
    } else {
        s.push_str("if [ -n \"$(git -C \"$cue_copy\" status --porcelain 2>/dev/null)\" ]; then echo \"CUEDISK:kept:it has work not committed:$cue_copy\"; exit 0; fi\n");
    }
    s.push_str(&each_line(clear, "cue_copy", if look { "cue_clear_look" } else { "cue_clear_all" }));
    // Its teammates' copies in it (#1503): the item is finished, so theirs are too.
    s.push_str(&teammates_lines("cue_copy", agents, if look { "cue_clear_look" } else { "cue_clear_all" }, false));
    format!("cue_clear_all() {{ cue_clear \"$1\" all; }}\ncue_clear_look() {{ cue_clear \"$1\" look; }}\n{s}true\n")
}

/// The script looking at (`trim` false) or trimming one machine's shared caches: for each project folder there (a
/// shell word), its Desk's `trim` list; and for each in `agents`, the build folders of its teammates' copies (#1503)
/// where nothing changed for a day (cleared whole with your yes, sized without).
pub(crate) fn trim_script(mains: &[(String, Vec<String>)], agents: &[(String, Vec<String>)], trim: bool, cap_kb: u64, low_kb: u64) -> String {
    let mut s = common();
    s.push_str(&format!(
        r#"cue_one() {{
  cue_l="$(cue_clear "$1" look)"
  [ -z "$cue_l" ] || echo "$cue_l"
  case "$cue_l" in CUEDISK:size:*) ;; *) return 0 ;; esac
  cue_n="${{cue_l#CUEDISK:size:}}"; cue_n="${{cue_n%%:*}}"
  [ {trim} = 1 ] || return 0
  cue_f="$(cue_free "$1")"
  if [ "${{cue_n:-0}}" -gt {cap_kb} ] || [ "${{cue_f:-0}}" -lt {low_kb} ]; then cue_clear "$1" all; else cue_clear "$1" left; fi
}}
echo "CUEDISK:free:$(cue_free)"
"#,
        trim = if trim { 1 } else { 0 }
    ));
    for (main, entries) in mains {
        s.push_str(&format!("cue_repo={main}\nif [ -d \"$cue_repo\" ]; then\n{}fi\n", each_line(entries, "cue_repo", "cue_one")));
    }
    let call = if trim { "cue_clear_all" } else { "cue_clear_look" };
    s.push_str("cue_clear_all() { cue_clear \"$1\" all; }\ncue_clear_look() { cue_clear \"$1\" look; }\n");
    for (main, entries) in agents {
        s.push_str(&format!("cue_repo={main}\nif [ -d \"$cue_repo\" ]; then\n{}fi\n", teammates_lines("cue_repo", entries, call, true)));
    }
    s.push_str("true\n");
    s
}

/// The file listing the machines where you said yes, one a line (`HERE` for this Mac).
fn ok_file() -> std::path::PathBuf {
    crate::server::cue_dir().join("disk-trim-ok")
}
const HERE: &str = "@this-mac";

/// The file's lines as last read, with the file they're of (Cue's folder can differ: a test's World has its own).
type OkList = std::sync::Mutex<Option<(std::path::PathBuf, BTreeSet<String>)>>;

fn ok_list() -> &'static OkList {
    static ONE: std::sync::OnceLock<OkList> = std::sync::OnceLock::new();
    ONE.get_or_init(Default::default)
}

fn line_of(machine: &str) -> &str {
    if machine.is_empty() { HERE } else { machine }
}

/// The yes list as read from `ok_file`, read again when that's another file.
fn with_ok<T>(f: impl FnOnce(&std::path::Path, &mut BTreeSet<String>) -> T) -> T {
    let file = ok_file();
    let mut l = crate::locking::lock(ok_list(), "disk ok");
    if l.as_ref().is_none_or(|(p, _)| *p != file) {
        let set = std::fs::read_to_string(&file).unwrap_or_default().lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        *l = Some((file.clone(), set));
    }
    let (_, set) = l.as_mut().expect("just set");
    f(&file, set)
}

/// Whether Cue may clear build files on `machine` ("" for this Mac): you said yes there, or a project's Ask me before
/// lets deletes of what can be rebuilt go ahead (#2097: that choice is your yes to Cue's own clearing too).
pub(crate) fn allowed(machine: &str) -> bool {
    allowed_yes(machine) || crate::desk::one_way::rebuilt_anywhere()
}

/// Whether you said yes to clearing build files on `machine` itself.
pub(crate) fn allowed_yes(machine: &str) -> bool {
    with_ok(|_, set| set.contains(line_of(machine)))
}

/// You said yes on `machine`: kept from now on.
pub(crate) fn allow(machine: &str) {
    allow_set(machine, true)
}

/// Your yes on `machine` kept (`on`), or taken back (#2097: from chat, or Undo of that).
pub(crate) fn allow_set(machine: &str, on: bool) {
    with_ok(|file, set| {
        let changed = if on { set.insert(line_of(machine).to_string()) } else { set.remove(line_of(machine)) };
        if changed {
            let text: String = set.iter().map(|m| format!("{m}\n")).collect();
            if let Err(e) = std::fs::write(file, text) {
                eprintln!("cue: desk: couldn't keep your yes to clearing build files: {e}");
            }
        }
    })
}

/// A machine whose shared caches are looked at: the project folders there of each Desk that lands there (shell
/// words), and a Desk whose lead can ask you about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Place {
    pub machine: String,
    pub desk: String,
    /// (project folder, its Desk's `trim` list), once `resolved`.
    pub mains: Vec<(String, Vec<String>)>,
    /// (project folder, the build folders cleared in its teammates' copies), once `resolved` (#1503).
    pub agents: Vec<(String, Vec<String>)>,
    /// The project folders there whose Cue build folders (its copies', its checks') are counted as one (disk_own.rs).
    pub own: Vec<String>,
    /// (Desk, its folder on this Mac) not looked at yet; (Desk, its project folder there as a shell word, its folder on
    /// this Mac: "" none).
    pub here: Vec<(String, String)>,
    pub there: Vec<(String, String, String)>,
    /// Landed items' copies there (another machine only), and once `resolved`, the folders cleared in each (#1979).
    pub landed: Vec<crate::desk::hub::landing::disk_landed::LandedCopy>,
    pub copies: Vec<crate::desk::hub::landing::disk_landed::CopyLists>,
}

/// The places, as the store has them: read with it held, then `resolved` with it let go.
pub(crate) fn places(st: &Store) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    let mut desks: Vec<&String> = st.desk.lead.keys().collect();
    desks.sort();
    let at = |out: &mut Vec<Place>, machine: String, desk: &str| -> usize {
        out.iter().position(|p| p.machine == machine).unwrap_or_else(|| {
            out.push(Place { machine, desk: desk.to_string(), ..Default::default() });
            out.len() - 1
        })
    };
    for d in desks {
        let m = lands_on(st, d);
        let i = at(&mut out, m.clone(), d);
        if m.is_empty() {
            let f = crate::desk::hub::core::view::desk_folder(st, d);
            if !f.is_empty() {
                out[i].here.push((d.clone(), f));
            }
        } else if let Some(f) = folder_on(st, d, &m) {
            out[i].there.push((d.clone(), crate::machines::remote_dir(&f), crate::desk::hub::core::view::desk_folder(st, d)));
        }
        at(&mut out, crate::desk::hub::answer::desk_full_run_on(d), d);
        for x in crate::desk::hub::answer::desk_machines(d).spread() {
            at(&mut out, x, d);
        }
    }
    // A machine items were worked on, though no Desk uses it now: its landed copies are there all the same (#1979).
    for it in &st.desk.items {
        if let Some(r) = it.remote.as_ref().filter(|r| !r.machine.is_empty() && st.desk.lead.contains_key(&it.project)) {
            at(&mut out, r.machine.clone(), &it.project);
        }
    }
    for p in &mut out {
        p.landed = crate::desk::hub::landing::disk_landed::landed_copies(st, &p.machine);
    }
    out
}

/// Desk `desk`'s lists, with its folder on this Mac `folder` ("" none) to suggest them from when you didn't set them,
/// and the build folders cleared in its teammates' copies. The same project on another machine builds into the same
/// folders: suggested from here, or it got none there and nothing was ever cleared (#1503). Asks git: never with the
/// store held.
pub(crate) fn lists_for(desk: &str, folder: &str) -> (BuildFiles, Vec<String>) {
    let top = if folder.is_empty() { String::new() } else { main_checkout(folder).map(|(t, _)| t).unwrap_or_default() };
    let (b, _) = crate::desk::build_files::now(desk, &top);
    let agents = teammate_entries(&b, &top);
    (b, agents)
}

/// Place `p` with each Desk's project folder, `trim` list (yours, else suggested from its folder on this Mac) and its
/// teammates' build folders. Asks git and reads settings: never with the store held.
pub(crate) fn resolved(mut p: Place) -> Place {
    for (desk, f) in std::mem::take(&mut p.here) {
        let Some((top, _)) = main_checkout(&f) else { continue };
        let (b, agents) = lists_for(&desk, &top);
        add_main(&mut p, q(&top), b, agents);
    }
    for (desk, w, here) in std::mem::take(&mut p.there) {
        let (b, agents) = lists_for(&desk, &here);
        add_main(&mut p, w, b, agents);
    }
    p.copies = crate::desk::hub::landing::disk_landed::resolved(std::mem::take(&mut p.landed));
    p
}

fn add_main(p: &mut Place, main: String, b: BuildFiles, agents: Vec<String>) {
    if !p.own.contains(&main) {
        p.own.push(main.clone());
    }
    add_to(&mut p.agents, main.clone(), agents);
    add_to(&mut p.mains, main, b.trim);
}

/// `entries` added to `main`'s in `to`.
fn add_to(to: &mut Vec<(String, Vec<String>)>, main: String, entries: Vec<String>) {
    match to.iter_mut().find(|(m, _)| *m == main) {
        Some((_, es)) => es.extend(entries.into_iter().filter(|e| !es.contains(e)).collect::<Vec<_>>()),
        None if !entries.is_empty() => to.push((main, entries)),
        None => {}
    }
}

/// Whether anything that builds into the shared caches is going now: a landing (its claim, one on another machine),
/// an item checked, built or installed.
pub(crate) fn busy(st: &Store) -> bool {
    !st.desk.run.finish_claims.is_empty()
        || !st.desk.run.landing_there.is_empty()
        || st.desk.items.iter().any(|i| i.finish.as_ref().is_some_and(|f| matches!(f.step.as_str(), "checking" | "landing" | "building" | "installing" | "starting")))
}

/// What Desk `desk`'s settings show of its machines' disks: each place it uses, its free space and whether build
/// files are cleared there (your yes).
pub(crate) fn view(st: &Store, desk: &str) -> Value {
    let mut ms: Vec<String> = vec![String::new()];
    let mut more = crate::desk::hub::answer::desk_machines(desk).spread();
    more.push(lands_on(st, desk));
    more.push(crate::desk::hub::answer::desk_full_run_on(desk));
    for m in more {
        if !ms.contains(&m) {
            ms.push(m);
        }
    }
    let rows: Vec<Value> = ms
        .iter()
        .map(|m| {
            let seen = st.desk.run.disk.get(m).cloned().unwrap_or_default();
            // What Cue's ask for new sessions learned (#1398), when it's newer.
            let fit = st.desk.run.machine_fit.iter().filter(|(k, f)| k.split_once('\n').is_some_and(|(_, x)| x == m) && f.free_kb.is_some()).max_by_key(|(_, f)| f.at).map(|(_, f)| (f.free_kb, f.at));
            let (free, at) = match fit {
                Some((kb, at)) if at > seen.at => (kb, at),
                _ => (seen.free_kb, seen.at),
            };
            json!({ "name": m, "label": crate::desk::hub::landing::health::shown(m), "free_kb": free, "at": at, "ok": seen.ok, "caches_kb": seen.caches_kb, "cleared_at": seen.cleared_at, "cleared_kb": seen.cleared_kb })
        })
        .collect();
    json!(rows)
}

fn size(kb: u64) -> String {
    crate::desk::hub::landing::copies::size_words(kb)
}

impl Hub {
    /// Item `id` landed from copy `t`: its Desk's `clear` folders for that copy cleared now, off the hub's threads,
    /// whether the copy is still there (its session goes on) or went. Never the project's own folder. Only with your
    /// yes for this Mac; till then you're asked, with what it would clear and its size.
    pub(crate) fn desk_disk_landed(&self, id: &str, t: &crate::desk::ItemTree) {
        self.desk_disk_landed_there(id);
        if t.in_place || crate::desk::hub::landing::main_line::same_dir(&t.path, &t.repo) {
            return;
        }
        let gone = !std::path::Path::new(&t.path).exists();
        let Some(desk) = self.read(|st| st.desk.item(id).map(|i| i.project.clone())) else { return };
        let (id, path, repo) = (id.to_string(), t.path.clone(), t.repo.clone());
        self.later(0, move |h| {
            let (b, agents) = lists_for(&desk, &repo);
            h.desk_disk_clear_copy(String::new(), (&id, &desk), &path, &repo, (&b.clear, &agents), gone);
        });
    }

    /// Item `id` landed, its work done in a folder of its own on another machine (or one here Cue didn't make): that
    /// folder's `clear` folders cleared there too, as a copy here is (#1487). Never the project's folder itself.
    pub(crate) fn desk_disk_landed_there(&self, id: &str) {
        let Some((desk, r, here)) = self.read(|st| st.desk.item(id).and_then(|i| Some((i.project.clone(), i.remote.clone()?, crate::desk::hub::landing::disk_landed::here_of(st, i))))) else { return };
        if r.folder.is_empty() {
            return;
        }
        let id = id.to_string();
        self.later(0, move |h| {
            // Its lists as for a copy here: the same project builds into the same folders there (#1503).
            let (b, agents) = lists_for(&desk, &here);
            // A full path there (its session's folder): one starting `~` isn't found, and nothing is touched.
            h.desk_disk_clear_copy(r.machine.clone(), (&id, &desk), &r.folder, "", (&b.clear, &agents), false);
        });
    }

    /// Item `id`'s (of Desk `desk`) copy at `path` on `machine` ("" this Mac), its `clear` folders and its teammates'
    /// (`agents`) cleared with your yes there; without it, sized and you're asked. Off the hub's threads.
    fn desk_disk_clear_copy(&self, machine: String, (id, desk): (&str, &str), path: &str, repo: &str, (clear, agents): (&[String], &[String]), gone: bool) {
        if clear.is_empty() && agents.is_empty() {
            if !machine.is_empty() {
                self.desk_disk_cant(&machine, desk, "this Desk has no build folders to clear (set them in its settings, Disk space)");
            }
            return;
        }
        let ok = allowed(&machine);
        self.write(|st| st.desk.run.disk.entry(machine.clone()).or_default().ok = ok);
        let out = match run_at(&machine, &clear_script(path, repo, (clear, agents), gone, !ok), LIMIT) {
            Ok(o) => o,
            Err(e) => return self.desk_disk_cant(&machine, desk, &format!("Cue couldn't reach it ({})", e.trim())),
        };
        let s = read_said(&out);
        if !ok {
            if s.size() > 0 {
                let what = format!("{} in each finished item's copy ({} in #{id}'s now) as it lands", clear.join(", "), size(s.size()));
                self.desk_disk_ask_for(&machine, Some(desk), &what);
            }
            return;
        }
        for (p, why) in &s.kept {
            eprintln!("cue: desk: #{id}'s build files at {p} left as they are: {why}");
        }
        // Tried again by the tick, here only: its retries run on this Mac.
        if s.again() && machine.is_empty() {
            let script = clear_script(path, repo, (clear, agents), gone, false);
            self.write(|st| st.desk.run.disk.entry(String::new()).or_default().later.push(script));
        }
        self.desk_disk_saw(&machine, &s, now_ms());
    }

    /// From the finishing tick: every `TRIM_EVERY`, each place's free space and shared caches looked at, and trimmed
    /// where you said yes and nothing is building, landing or running all the tests; landed copies' clears left for
    /// later tried again. Off the tick's thread.
    pub(crate) fn desk_disk_tick(&self) {
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = now_ms();
        let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
        if last != 0 && now.saturating_sub(last) < TRIM_EVERY {
            return;
        }
        if last == 0 {
            // The first a minute after Cue starts: the start's own work first.
            LAST.store(now.saturating_sub(TRIM_EVERY) + 60_000, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        LAST.store(now, std::sync::atomic::Ordering::Relaxed);
        let (ps, later) = self.write(|st| (places(st), st.desk.run.disk.get_mut("").map(|s| std::mem::take(&mut s.later)).unwrap_or_default()));
        self.later(0, move |h| {
            for script in later {
                if let Ok(out) = run_at("", &script, LIMIT) {
                    h.desk_disk_saw("", &read_said(&out), now_ms());
                }
            }
            // Finished items' copies on other machines first (#1983): one that goes needs no clearing.
            h.desk_copies_there_look();
            for p in ps {
                h.desk_disk_place(&resolved(p));
            }
        });
    }

    /// Whether a full run is going on any of Cue's Desks' repositories here.
    fn desk_disk_full_run_going(&self) -> bool {
        let Some(r) = crate::desk::hub::landing::full_run::full_runner() else { return false };
        let repos: Vec<String> = self.read(|st| st.desk.lead.keys().map(|d| crate::desk::hub::core::view::desk_folder(st, d)).filter(|f| !f.is_empty()).collect());
        repos.iter().filter_map(|f| main_checkout(f).map(|(r, _)| r)).any(|repo| r.going(&repo))
    }

    /// Place `p` (resolved) looked at, and trimmed when it may be.
    pub(crate) fn desk_disk_place(&self, p: &Place) {
        let ok = allowed(&p.machine);
        let trim = ok && !self.read(busy) && !self.desk_disk_full_run_going();
        let (cap, low) = (crate::desk::lands::limits::COPIES_CAP.kb(&p.desk), crate::desk::lands::limits::COPIES_LOW.kb(&p.desk));
        // Cue's own build folders (#1861): cleared with your yes even while the Desk is busy, as each one in use is
        // left (a build's lock, the full run's, or a change in the last ten minutes); a busy Desk never got trimmed.
        let checks = if p.machine.is_empty() { crate::server::cue_dir().join("checks").to_string_lossy().to_string() } else { String::new() };
        let landed = crate::desk::hub::landing::disk_landed::landed_script(&p.copies, ok, cap, low);
        // Free space again at the end: what was cleared can count for less than its size there (files shared by copies).
        let script = format!("{}{}{landed}echo \"CUEDISK:free:$(cue_free)\"\n", trim_script(&p.mains, &p.agents, trim, cap, low), crate::desk::hub::landing::disk_own::pool_script(&p.own, &checks, ok, cap, low));
        let out = match run_at(&p.machine, &script, LIMIT) {
            Ok(o) => o,
            Err(e) => return self.desk_disk_cant(&p.machine, &p.desk, &format!("Cue couldn't reach it ({})", e.trim())),
        };
        let s = read_said(&out);
        for (path, why) in &s.kept {
            eprintln!("cue: desk: build files at {path} left as they are: {why}");
        }
        self.desk_disk_saw(&p.machine, &s, now_ms());
        if ok {
            self.desk_disk_still_low(p, &s, low, trim);
        }
        if !ok && s.size() > 0 {
            let mut names: Vec<String> = p.mains.iter().flat_map(|(_, es)| es.iter().cloned()).collect();
            names.push("Cue's own build folders down to its limit".into());
            let what = format!("{} ({} now) whenever nothing is building, and each finished item's copy's build folders as it lands", names.join(", "), size(s.size()));
            self.desk_disk_ask_for(&p.machine, Some(&p.desk), &what);
        }
    }

    /// Cue can't clear build files on `machine` (`why`): Desk `desk`'s change feed says so, which its lead hears, once a
    /// day per machine and reason, instead of it stopping without a word (#1503: a machine filled up unseen).
    pub(crate) fn desk_disk_cant(&self, machine: &str, desk: &str, why: &str) {
        eprintln!("cue: desk: can't clear build files on {}: {why}", crate::desk::hub::landing::health::shown(machine));
        let words = cant_words(machine, why);
        let day = now_ms() / (24 * 60 * 60 * 1000);
        let reason: String = why.chars().take_while(|c| *c != '(').collect();
        self.desk_feed_line(desk, crate::desk::feed::ChangeKind::Machine, &words, &format!("{CANT_KEY}{machine}:{}:{day}", reason.trim()));
    }

    /// What the script said on `machine`, kept for the Desk's settings.
    pub(crate) fn desk_disk_saw(&self, machine: &str, s: &Said, now: u64) {
        let ok = allowed(machine);
        self.write(|st| {
            let e = st.desk.run.disk.entry(machine.to_string()).or_default();
            e.ok = ok;
            if s.free_kb.is_some() {
                (e.free_kb, e.at) = (s.free_kb, now);
            }
            if !s.sizes.is_empty() {
                e.caches_kb = s.size().saturating_sub(s.freed());
            }
            if s.freed() > 0 {
                (e.cleared_at, e.cleared_kb) = (now, s.freed());
            }
        });
        self.changed();
    }

    /// You're asked, once a launch for `machine`, in a Desk's lead's chat (`desk`, else the first with a lead), to
    /// let Cue clear `what` there.
    pub(crate) fn desk_disk_ask_for(&self, machine: &str, desk: Option<&str>, what: &str) {
        let Some((desk, lead, seen)) = self.write(|st| {
            let desk = desk.map(str::to_string).filter(|d| st.desk.lead_sid(d).is_some()).or_else(|| {
                let mut ds: Vec<&String> = st.desk.lead.keys().collect();
                ds.sort();
                ds.into_iter().find(|d| st.desk.lead_sid(d).is_some()).cloned()
            })?;
            let lead = st.desk.lead_sid(&desk)?.to_string();
            let e = st.desk.run.disk.entry(machine.to_string()).or_default();
            if e.asked {
                return None;
            }
            e.asked = true;
            Some((desk, lead, e.clone()))
        }) else { return };
        let q = ask_words(machine, &seen, what);
        let id = self.desk_ask(&lead, &desk, &q, &["Yes".to_string(), "Not now".to_string()], None, None);
        if let Some(id) = id {
            self.write(|st| {
                if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                    it.tool_input["desk_disk"] = json!(machine);
                }
            });
        }
    }

    /// Your answer to clearing build files on `machine`: yes kept, and its caches looked at (and trimmed) now.
    pub(crate) fn desk_disk_answered(&self, machine: String, yes: bool) {
        if !yes {
            return;
        }
        // The other question on such a card: finished items' copies there (copies_there.rs, #1983).
        if let Some((desk, m)) = crate::desk::hub::landing::copies_there::key_of(&machine) {
            return self.desk_copies_there_yes(desk, m);
        }
        allow(&machine);
        let p = self.read(|st| places(st).into_iter().find(|p| p.machine == machine)).unwrap_or(Place { machine, ..Default::default() });
        self.later(0, move |h| h.desk_disk_place(&resolved(p)));
    }

    /// Desk `desk`'s build files for its settings (desk/build_files.rs), read off the hub's store.
    pub(crate) fn desk_build_files(&self, desk: &str) -> Value {
        let folder = self.read(|st| crate::desk::hub::core::view::desk_folder(st, desk));
        let top = main_checkout(&folder).map(|(r, _)| r).unwrap_or_default();
        crate::desk::build_files::view(desk, &top)
    }
}

/// The start of the key of a Desk's row saying Cue can't clear build files on a machine (desk/hub/lead/feed.rs keeps it).
pub(crate) const CANT_KEY: &str = "disk-cant:";

/// What a Desk is told when Cue can't clear build files on `machine`.
pub(crate) fn cant_words(machine: &str, why: &str) -> String {
    format!("Cue can't clear build files on {}: {why}. Its disk may fill up.", crate::desk::hub::landing::health::shown(machine))
}

/// The question put to you about `machine`, in one line: what it removes (`what`, with its size) and the space there.
pub(crate) fn ask_words(machine: &str, seen: &Seen, what: &str) -> String {
    let free = seen.free_kb.map(|k| format!(" ({} free now)", size(k))).unwrap_or_default();
    format!(
        "Clear build files on {}{free}? It removes {what}; never in a copy with work not committed, never while it's building, and it's all rebuilt when needed.",
        crate::desk::hub::landing::health::shown(machine)
    )
}

#[cfg(test)]
#[path = "disk_tests.rs"]
mod tests;
