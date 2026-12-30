//! The scripts Cue puts on a machine: the hook, the status line and the watcher, with this Mac's name
//! for the watcher's file.

use serde_json::Value;

/// The hook on the machine. Its name has "cue-hook" in it, so Connect's merge replaces older entries.
pub const SCRIPT: &str = r#"#!/bin/sh
# Cue's hook (installed by Cue on your Mac when you added this machine): hands the agent's hook event to
# Cue over your SSH connection. Never in the agent's way: without Cue watching, it leaves at once.
d="$HOME/.cue"
mkdir -p "$d/in" "$d/out" 2>/dev/null || exit 0
id="$(date +%s)-$$"
# A line per run (kept short), for when an event seems to go missing.
[ "$(wc -c 2>/dev/null <"$d/hook.log" || echo 0)" -lt 65536 ] || mv -f "$d/hook.log" "$d/hook.log.old" 2>/dev/null
echo "$id $1 ${TMUX_PANE:-}" >>"$d/hook.log" 2>/dev/null
# The event (a prompt, a command about to run) is yours alone: the file is readable by you only.
input=$(cat)
# A session cue-host runs for Cue (CUE_HOSTED): Cue hears all of it from the session directly, but for Ask me
# before's check of a tool call, which only this hook makes. Only the very session Cue named (CUE_HOSTED_SESSION):
# another id (an agent started inside it, which inherits the variables, a /clear, a new Codex Cue hasn't named
# yet) goes to Cue with the agent's processes above this hook, and Cue decides (machines/hooks/events.rs). A
# guard always goes, with them too: an agent started inside a hosted session is checked as its own.
# Its id: the top-level "session_id" only (one inside its tool's input, at any depth, is skipped), read by awk.
chain=
if [ -n "${CUE_HOSTED:-}" ]; then
  sid=$(printf '%s' "$input" | awk 'BEGIN { RS = "\001" } {
    n = length($0); d = 0; ins = 0; esc = 0; tok = ""; key = ""; want = 0
    for (i = 1; i <= n; i++) {
      c = substr($0, i, 1)
      if (ins) {
        if (esc) { esc = 0; tok = tok c; continue }
        if (c == "\\") { esc = 1; tok = tok c; continue }
        if (c == "\"") { ins = 0; if (want) { print tok; exit } if (d == 1) key = tok; continue }
        tok = tok c; continue
      }
      if (c == "\"") { ins = 1; tok = ""; continue }
      if (c == "{" || c == "[") { d++; want = 0; key = ""; continue }
      if (c == "}" || c == "]") { d--; want = 0; key = ""; continue }
      if (c == ":") { want = (d == 1 && key == "session_id"); key = ""; continue }
      if (c == ",") { want = 0; key = ""; continue }
    }
  }')
  if [ -n "${CUE_HOSTED_SESSION:-}" ] && [ "$sid" != "$CUE_HOSTED_SESSION" ]; then
    p=$PPID; i=0
    while [ "$i" -lt 6 ] && [ "${p:-0}" -gt 1 ] 2>/dev/null; do
      chain="$chain$(ps -o args= -p "$p" 2>/dev/null | head -n 1 | cut -c1-160 | tr -d '"\\|\t\r')|"
      p=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ')
      i=$((i+1))
    done
  elif [ "$1" != guard ]; then
    exit 0
  fi
fi
branch=
nonce=
took=
case "$1" in permission|guard)
  # A question waits for an answer in out/, where anything of yours can write. So each one gets a code of its
  # own, kept here and handed to Cue with the question: only an answer carrying it is taken. None to be had:
  # it's left to the agent's own flow, as when Cue isn't watching.
  nonce=$(od -An -N16 -tx1 /dev/urandom 2>/dev/null | tr -dc '0-9a-f')
  [ ${#nonce} -eq 32 ] || exit 0
  # There for as long as this hook waits: Cue's watcher writes in it which Mac took the question, by which watcher.
  took="$d/out/$id.json.took"
  { true >"$took"; } 2>/dev/null ;;
esac
if [ "$1" = guard ]; then
  # Ask me before: a tool call about to run. Every one goes to Cue, which reads it whole and judges it, as it
  # does the Mac's (a word check here is beaten by an alias or a script). With it, the branch of its folder.
  one=$(printf '%s' "$input" | tr '\n' ' ' | sed 's/\\[nt]/ /g')
  cwd=$(printf '%s' "$one" | sed -n 's/.*"cwd" *: *"\([^"]*\)".*/\1/p')
  [ -z "$cwd" ] || branch=$(git -C "$cwd" symbolic-ref --short -q HEAD 2>/dev/null | tr -d '"\\')
fi
full="{\"systemMessage\":\"This machine's disk is full: Cue can't hear this session or check its steps until there's space.\",\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"additionalContext\":\"This machine's disk is full (Cue's hook couldn't save a file in ~/.cue), so Cue can't hear this session or check its steps (Ask me before). Tell the user the disk is full.\"}}"
put() {
  ( umask 077; {
    printf '{"event":"%s","harness":"%s","pane":"%s","tmux":"%s","hosted":"%s","hosted_session":"%s","chain":"%s","branch":"%s","nonce":"%s","input":' "$1" "$2" "${TMUX_PANE:-}" "${TMUX:+1}" "${CUE_HOSTED:+1}" "${CUE_HOSTED_SESSION:-}" "$chain" "$branch" "$nonce"
    printf '%s' "$input"
    printf '}\n'
  } >"$d/in/$id.tmp" ) 2>/dev/null && mv "$d/in/$id.tmp" "${3:-$d/in/$id.json}"
}
# Not written (the disk is full): Cue never gets it, so nothing waits on Cue. The agent goes on its own flow, as when
# Cue isn't watching, and a Claude session is told why (#1716): before, a checked step read the question as taken by
# Cue and, the watcher's stamp stale on that full disk too, refused every command with "Cue went away".
if ! put "$1" "$2"; then
  rm -f "$d/in/$id.tmp" ${took:+"$took"} 2>/dev/null
  [ "$1" = guard ] && [ "$2" = claude ] && printf '%s' "$full"
  exit 0
fi
case "$1" in permission|guard) ;; *) exit 0 ;; esac
# A permission question, or a step Ask me before checks: wait for the answer while Cue is watching (it
# stamps the time every second). Not watching now: leave at once. Once it has the question, a dropped line
# (the Mac asleep, Wi-Fi) isn't the end of it: Cue reconnects and the answer still comes, so it waits up
# to 10 minutes of silence. A permission's terminal asks meanwhile either way, so answering there still
# works. A checked step goes as on the Mac: Cue never reached, it's left to the agent's own flow; Cue gone
# after it took the step, it's stopped (never let through unasked) and the agent is told why.
# Cue waits on a question it took in its own memory, so a Cue that restarts has lost it, and the new one never saw
# it: the wait would go on for as long as Cue watches. So the hook notes which run of Cue took it (each writes
# run-<Mac>), and when another run takes over, it puts the question back, the same, for the new one to ask again.
# Better, by the watcher that took it ($took): a line that dropped just as the question was handed over lost it too,
# with the same Cue running (#2079). Another watcher of that Mac there now: the question is put back, for that Mac
# alone (another Mac may have no Desk for this session, and would let the step through). Cue knows one it has already.
lost="{\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"Cue went away while this waited on the user (Ask me before), so it didn't run. Ask the user again.\"}}"
quiet=20
by=
back=
while :; do
  # Cue's answer: its first line is this question's code, the rest what the agent gets. One without the code
  # isn't Cue's: thrown away, and the wait goes on.
  if [ -e "$d/out/$id.json" ]; then
    if [ "$(sed -n 1p "$d/out/$id.json" 2>/dev/null)" = "$nonce" ]; then sed 1d "$d/out/$id.json"; rm -f "$d/out/$id.json" "$took" ${back:+"$d/in/$id.json-$back"}; exit 0; fi
    rm -f "$d/out/$id.json"
  fi
  # The stamp read as the watcher rewrites it comes back empty (once in a thousand reads: enough to hit
  # within minutes at five a second): a moment's thing, not Cue gone, so it counts as now. No stamp at
  # all: Cue never watched.
  seen=$(cat "$d/watching" 2>/dev/null) || seen=0
  [ -n "$seen" ] || seen=$(date +%s)
  # Taken by Cue? Looked at after the stamp, never before: Cue takes it first and goes quiet after, so a
  # quiet stamp read here always sees it taken (looked at first, both could change in between, and a
  # taken question was dropped as never taken).
  who=
  { read -r who pid <"$took"; } 2>/dev/null
  if [ -e "$d/in/$id.json" ] || { [ -n "$back" ] && [ -e "$d/in/$id.json-$back" ]; }; then
    :
  elif [ -n "$who" ]; then
    quiet=600
    by=
    now=
    { read -r now <"$d/watcher-$who"; } 2>/dev/null
    if [ -n "$now" ] && [ "$now" != "$pid" ]; then
      back=$who
      { true >"$took"; } 2>/dev/null
      put "$1" "$2" "$d/in/$id.json-$who" || echo "$who $pid" >"$took"
    fi
  elif run=$(cat "$d"/run-* 2>/dev/null) && [ -n "$run" ]; then
    # Taken. Noted by which run of Cue; taken by one that has since restarted: put back, for the new one.
    quiet=600
    if [ -z "$by" ]; then by=$run; elif [ "$run" != "$by" ]; then by=; put "$1" "$2"; fi
  else
    quiet=600
  fi
  if [ $(( $(date +%s) - seen )) -ge $quiet ]; then
    [ "$1" = guard ] && [ $quiet = 600 ] && printf '%s' "$lost"
    # A permission question Cue never took, from a machine it watched before (#2051): it asks in its terminal now, and
    # that's left for Cue to read once it watches again, so the session shows as asking you, not at work.
    if [ "$1" = permission ] && [ $quiet = 20 ] && [ "$seen" != 0 ] && [ -e "$d/in/$id.json" ]; then put asked "$2"; else rm -f "$d/in/$id.json"; fi
    rm -f "$took" ${back:+"$d/in/$id.json-$back"}
    exit 0
  fi
  sleep 0.2 2>/dev/null || sleep 1
done
"#;

/// The status line on the machine, as on this Mac (install.sh's cue-statusline): Claude Code's transcript
/// doesn't say how big a session's context window is, its status line does. This passes the size on to
/// Cue through the hook (as a "usage" event when it changes, and again every 10 minutes in case one was
/// lost while Cue couldn't hear the machine; not on every refresh), then runs your
/// own status line command unchanged (saved in ~/.cue/statusline.orig; none there: it shows nothing).
pub const STATUS: &str = r#"#!/bin/sh
# Cue's pass-through status line (installed by Cue on your Mac when you added this machine): tells Cue
# the session's context window when it changes (and every 10 minutes, should one have been lost), then
# runs your own status line command unchanged.
input=$(cat)
d="$HOME/.cue"
one=$(printf '%s' "$input" | tr -d '\n')
sid=$(printf '%s' "$one" | sed -n 's/.*"session_id" *: *"\([A-Za-z0-9-]*\)".*/\1/p')
win=$(printf '%s' "$one" | sed -n 's/.*"context_window_size" *: *\([0-9][0-9]*\).*/\1/p')
if [ -n "$sid" ] && [ -n "$win" ] && { [ "$(cat "$d/win/$sid" 2>/dev/null)" != "$win" ] || [ -z "$(find "$d/win/$sid" -mmin -10 2>/dev/null)" ]; }; then
  mkdir -p "$d/win" 2>/dev/null && printf '%s' "$win" >"$d/win/$sid" 2>/dev/null
  find "$d/win" -type f -mtime +7 -delete 2>/dev/null
  [ -x "$d/cue-hook" ] && printf '%s' "$input" | "$d/cue-hook" usage claude >/dev/null 2>&1
fi
cmd=$(cat "$d/statusline.orig" 2>/dev/null)
[ -n "$cmd" ] && printf '%s' "$input" | sh -c "$cmd"
exit 0
"#;

/// The status line command Cue puts in the machine's Claude Code settings.
pub(super) const STATUS_CMD: &str = "\"$HOME/.cue/cue-statusline\"";

pub(super) fn wrap_status_line(cfg: &Value) -> Option<(Value, String)> {
    crate::config::wrap_status_line(cfg, STATUS_CMD)
}

/// What the watcher runs on the machine: print each waiting event as one line, looking ten times a second
/// (an event reaches Cue in about a tenth of a second, as a hook on this Mac does), and once a second stamp
/// the time and say it's alive. The heartbeat matters: if the Cue that started this quits, the next one
/// fails to reach it, so ssh ends instead of living on and taking events nobody reads. A `sleep` that
/// can't do fractions (not GNU's or BusyBox's) falls back to a second. ("cue-watch" marks these processes.)
/// Once a minute it also drops answers in out/ a day old or more: one the hook never collected (its agent
/// was gone by the time you answered) would otherwise stay there for good.
///
/// One watcher per Mac: some SSH servers never end a command whose connection is gone, so an
/// earlier connection's watcher can live on, its output going nowhere, and take events the current one
/// never sees (prompts and Stops lost, some read by both as an empty line). A watcher records itself in
/// ~/.cue/watcher-<this Mac>, and an older one of the same Mac leaves as soon as that names another
/// (another Mac's watcher is left alone). Once a second it ends watchers of the script before this one,
/// which don't know that file: shells only, known by their script read from /proc, never one carrying
/// this script's marker (itself, and whatever started it with this text in its command line). Each
/// event is claimed (renamed) before it's read, so two never take one, and at start a claimed event
/// whose watcher died is put back. On a machine without /proc or pgrep the sweep does nothing.
/// It also says which run of Cue it watches for (~/.cue/run-<this Mac>): a question the hook still waits on, taken
/// by a run of Cue that has since restarted, is put back by the hook for this one to ask again (#1653).
/// A question's mark (out/<id>.json.took, there while its hook waits) gets this Mac's name and this watcher's pid
/// before it's handed over; one put back for this Mac alone is `<id>.json-<this Mac>` (#2079).
/// Its tenth-of-a-second round starts no program but `sleep`, and an event only `mv`, `tr` and `rm` (no `cat`, no
/// `basename`), and the once-a-second chores come after the events: when the machine starts programs slowly (a
/// busy one; a Mac running every test at once), an event still comes through in a few tenths of a second (#1688).
/// A beat whose stamp couldn't be written, or a watcher that couldn't record itself, says "@@full" first: the
/// machine's disk is full, and Cue shows it on the machine until a beat writes again (#1716).
pub(super) const WATCH: &str = r#"# cue-watch
d="$HOME/.cue"; mkdir -p "$d/in" "$d/out"
v2=cue-watch-v2; w="$d/watcher-@MAC@"
{ echo $$ >"$w"; } 2>/dev/null || { echo "@@full"; exit 0; }
{ echo @RUN@ >"$d/run-@MAC@.$$" && mv -f "$d/run-@MAC@.$$" "$d/run-@MAC@"; } 2>/dev/null || rm -f "$d/run-@MAC@.$$"
for g in "$d"/in/*.json.* "$d"/in/*.json-@MAC@.*; do
  [ -e "$g" ] || continue
  kill -0 "${g##*.}" 2>/dev/null || mv "$g" "${g%.*}" 2>/dev/null
done
n=0; p=0
while :; do
  o=; { read -r o <"$w"; } 2>/dev/null; [ "$o" = $$ ] || exit 0
  for f in "$d"/in/*.json "$d"/in/*.json-@MAC@; do
    [ -e "$f" ] || continue
    g="$f.$$"; mv "$f" "$g" 2>/dev/null || continue
    b=${f##*/}; b=${b%-@MAC@}; b=${b%.json}
    [ ! -e "$d/out/$b.json.took" ] || { echo "@MAC@ $$" >"$d/out/$b.json.took"; } 2>/dev/null
    printf '@@%s ' "$b"; tr -d '\n' <"$g"; echo; rm -f "$g"
  done
  # The beat comes after the events waiting there: the first one means all of them were handed over.
  if [ "$n" -eq 0 ]; then
    # Written whole (a rename), never truncated first: a hook reads it between writes. Not written: the disk is
    # full, said before the beat (Cue shows it on the machine, #1716). Written aside under its own pid: a watcher
    # stepping aside for this one stamps too, and with one name for both, one moved the other's away (#1721).
    { date +%s >"$d/watching.$$" && mv -f "$d/watching.$$" "$d/watching"; } 2>/dev/null || { rm -f "$d/watching.$$"; echo "@@full"; }
    for x in $(pgrep -f '# cue-watch' 2>/dev/null); do
      case "$(cat "/proc/$x/comm" 2>/dev/null)" in sh|bash|dash|ash|zsh|ksh|busybox) ;; *) continue ;; esac
      grep -q "$v2" "/proc/$x/cmdline" 2>/dev/null && continue
      grep -q 'n=0; p=0' "/proc/$x/cmdline" 2>/dev/null && kill "$x" 2>/dev/null
    done
    [ "$p" -eq 0 ] && find "$d/out" "$d/in" -name '*.json*' -mmin +1440 -delete 2>/dev/null
    p=$(( (p + 1) % 60 ))
    echo "@@hb" || exit 0
  fi
  n=$(( (n + 1) % 10 ))
  sleep 0.1 2>/dev/null || { sleep 1; n=0; }
done"#;

/// The watcher for this Mac: WATCH with this Mac's name (letters, digits and dashes) in its file's name, and this
/// run of Cue in run-<Mac>.
pub(super) fn watch_script() -> String {
    WATCH.replace("@MAC@", &mac_key()).replace("@RUN@", &this_run())
}

/// This run of Cue: the same for every stream it opens (a dropped line reconnected keeps its questions waiting
/// here), another once Cue restarts (the questions it was asking are gone with it, so the hook puts them back).
pub(super) fn this_run() -> String {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RUN.get_or_init(|| format!("{}-{}", std::process::id(), crate::model::now_ms())).clone()
}

fn mac_key() -> String {
    let key: String = hostname().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(64).collect();
    if key.is_empty() { "mac".into() } else { key }
}

/// This Mac's host name, as the system has it ("" if it can't say).
pub(crate) fn hostname() -> String {
    let mut buf = [0u8; 256];
    let n = if unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) } == 0 { buf.iter().position(|b| *b == 0).unwrap_or(0) } else { 0 };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}
