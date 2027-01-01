#!/bin/bash
# Install Cue: the app, the Claude Code hooks, and the Pi extension.
#
#   ./install.sh            everything (app, Claude Code + Codex hooks, Pi extension)
#   ./install.sh --app      just the app
#   ./install.sh --uninstall
#
# Cue's hosted sessions mid-turn are waited for first when Cue runs them itself (quitting Cue ends them; under cue-host
# they carry on): CUE_INSTALL_WAIT=<seconds>, 0 for none.
#
# Safe to re-run. Your ~/.claude/settings.json is backed up before it's touched, and only
# Cue's own hook entries are added or removed — your other hooks stay as they are.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
CUE_HOME="${CUE_HOME:-$HOME/Library/Application Support/dev.spacegrowth.cue}"
OLD_HOME="$HOME/.cue"   # where Cue lived before; kept only for forwarders
SETTINGS="$HOME/.claude/settings.json"
CODEX_HOOKS="$HOME/.codex/hooks.json"
PI_EXT_DIR="$HOME/.pi/agent/extensions"
APP_SRC="$ROOT/src-tauri/target/release/bundle/macos/Cue.app"

say() {
  printf '  %s\n' "$*"
  if [ -n "$ISTEP" ]; then printf '%s %s\n' "$(date '+%H:%M:%S')" "$*" >> "$ILOG"; fi
}

# What Cue's Desk shows of an app install (src-tauri/src/install/self_install.rs reads it), as scripts/self-install.sh
# says its own: $CUE_HOME/install/status.json at every step ({tag: "install.sh", commit, step, log, at}), the build's
# output in install/log, and its PID in install/lock while it runs, so Cue never starts an install of its own meanwhile.
IDIR="$CUE_HOME/install"
ILOG="$IDIR/log"
ISTEP=""

# A string as a JSON string: control characters dropped, tabs as spaces, lines joined with \n.
json() {
  local s
  s=$(printf '%s' "$1" | tr -d '\000-\010\013-\037' | tr '\t' ' ' | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' | awk 'NR > 1 { printf "%s", "\\n" } { printf "%s", $0 }')
  printf '"%s"' "$s"
}

# status.json at step $1 ("building", "installing", "starting", "installed" or "failed"), with the log's last 40 lines
# when $2 is "log". Written whole, then moved into place.
install_status() {
  ISTEP="$1"
  local log="" commit
  [ "${2:-}" = log ] && log="$(tail -n 40 "$ILOG" 2>/dev/null || true)"
  commit="$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || true)"
  printf '{"tag":"install.sh","commit":%s,"step":%s,"log":%s,"at":%s}\n' "$(json "$commit")" "$(json "$1")" "$(json "$log")" "$(( $(date +%s) * 1000 ))" > "$IDIR/status.json.tmp.$$"
  mv -f "$IDIR/status.json.tmp.$$" "$IDIR/status.json"
  printf '%s step: %s\n' "$(date '+%H:%M:%S')" "$1" >> "$ILOG"
}

# One install at a time, Cue's own or this: the lock holds the PID of the one running. Ended part-way (an error, Ctrl-C),
# it says it failed, so the Desk doesn't show it building for good.
install_begin() {
  mkdir -p "$IDIR"
  local held; held="$(cat "$IDIR/lock" 2>/dev/null || true)"
  if [ -n "$held" ] && [ "$held" != "$$" ] && kill -0 "$held" 2>/dev/null; then
    echo "  Cue is installing a new version already (PID $held): wait for it to finish, then run this again" >&2
    exit 1
  fi
  echo "$$" > "$IDIR/lock.$$"
  mv -f "$IDIR/lock.$$" "$IDIR/lock"
  trap install_end EXIT
  : > "$ILOG"
}
install_end() {
  case "$ISTEP" in building|installing|starting) install_status failed log ;; esac
  if [ "$(cat "$IDIR/lock" 2>/dev/null)" = "$$" ]; then rm -f "$IDIR/lock"; fi
}

agent_hooks() {  # $1 = file, $2 = claude|codex, $3 = remove (connecting is the app's: cue connect)
  python3 - "$1" "$CUE_HOME/bin/cue-hook" "$2" "$3" <<'EOF'
import json, os, re, shutil, sys, time
path, hook, harness, mode = sys.argv[1:5]
cfg = json.load(open(path)) if os.path.exists(path) else {}
if os.path.exists(path):
    shutil.copy(path, f"{path}.cue-backup-{time.strftime('%Y%m%d-%H%M%S')}")
hooks = cfg.setdefault("hooks", {})
mine = re.compile(r"cue-(claude-)?hook")
# Drop any earlier Cue entries, keep everything else.
for event, groups in list(hooks.items()):
    kept = []
    for g in groups:
        g["hooks"] = [h for h in g.get("hooks", []) if not mine.search(h.get("command", ""))]
        if g["hooks"]:
            kept.append(g)
    hooks[event] = kept
    if not kept:
        del hooks[event]
if not hooks:
    cfg.pop("hooks", None)
os.makedirs(os.path.dirname(path), exist_ok=True)
with open(path, "w") as f:
    json.dump(cfg, f, indent=2)
    f.write("\n")
EOF
}

# Cue's PIDs. "cue$": the app itself. Hooks run the same binary with arguments ("cue hook …") and must
# survive (an agent may be waiting on one for your answer). -a: pgrep leaves out its own ancestors,
# and run from a session Cue started (a hosted one), Cue is one of them.
cue_pids() { pgrep -a -f "Cue.app/Contents/MacOS/cue$" || true; }
# Wait up to $1 tenths of a second for these PIDs ($2…) to be gone.
gone() {
  local n=$1; shift
  for _ in $(seq 1 "$n"); do kill -0 "$@" 2>/dev/null || return 0; sleep 0.1; done
  return 1
}
# The hosted sessions mid-turn, other than the one running this (if it is one): "<id> <name>" a line. Quitting Cue
# ends every session it hosts, and a turn under way is lost, so an install waits for these. Asked over Cue's socket;
# nothing when Cue isn't running.
hosted_turns() {
  /usr/bin/python3 -I - "$CUE_HOME/cue.sock" "${CLAUDE_CODE_SESSION_ID:-}" <<'PY' 2>/dev/null || true
import json, socket, sys
sock, me = sys.argv[1], sys.argv[2]
s = socket.socket(socket.AF_UNIX); s.settimeout(3); s.connect(sock); s.sendall(b'{"type":"list"}\n')
buf = b""
while b"\n" not in buf:
    chunk = s.recv(65536)
    if not chunk: break
    buf += chunk
for x in json.loads(buf.split(b"\n")[0]).get("sessions", []):
    if x.get("hosted") and x.get("agent_pid") and x.get("state") == "working" and x.get("session_id") != me:
        print(x["session_id"], x.get("name") or x.get("project") or "")
PY
}

# Wait for the hosted sessions' turns to end before quitting Cue: up to CUE_INSTALL_WAIT seconds (10 minutes unless
# told), then it goes ahead. CUE_INSTALL_WAIT=0 doesn't wait. Not when cue-host runs them (its socket is up): they
# carry on while Cue quits and the new Cue picks them up.
wait_for_hosted_turns() {
  local limit="${CUE_INSTALL_WAIT:-600}" waited=0 busy
  # Each build of the host has a folder of its own (host/b-<build>/); any one of them up means cue-host runs them.
  for s in "$CUE_HOME"/host/b-*/host.sock; do [ -S "$s" ] && return 0; done
  while [ "$waited" -lt "$limit" ]; do
    busy=$(hosted_turns)
    [ -z "$busy" ] && return 0
    [ "$waited" -eq 0 ] && say "waiting for Cue's hosted sessions to finish their turns (quitting Cue would end them):" && echo "$busy" | sed 's/^[^ ]* /    /'
    sleep 3; waited=$((waited + 3))
  done
  say "still mid-turn after ${limit}s: installing anyway (that turn ends; its next message starts it again)"
}

# Ask Cue to quit and wait until it has (opening a new copy mid-shutdown fails with error -600).
quit_cue() {
  local pids; pids=$(cue_pids)
  [ -n "$pids" ] || return 0
  cue_in_front || LAUNCH_BACKGROUND=1
  osascript -e 'quit app "Cue"' 2>/dev/null || true
  # Quitting can take a while: Cue closes the Claudes it hosts (up to ~7 s), and one stopped before that
  # leaves them running on their own (Cue ends any it finds on its next start). Past 30 s, these exact
  # PIDs are stopped, and the script waits until they're gone: a dying Cue still counts as running.
  gone 300 $pids && return 0
  kill $pids 2>/dev/null || true
  gone 50 $pids && return 0
  kill -9 $pids 2>/dev/null || true
  gone 20 $pids || true
}

# Whether Cue is the app in front now (the Dock's idea of it, no permission asked).
cue_in_front() {
  local front; front="$(lsappinfo front 2>/dev/null)" || return 1
  [ -n "$front" ] && lsappinfo info -only bundleid "$front" 2>/dev/null | grep -q '"dev\.spacegrowth\.cue"'
}
# 1 once a running Cue was quit while another app was in front (you typing there, or its UI tests holding the screen):
# the new Cue then starts behind it, never taking the front window or the keyboard (scripts/self-install.sh does the same).
LAUNCH_BACKGROUND=0

# Start the installed Cue and make sure it is running. Right after a quit-and-replace, Launch
# Services can refuse the first open (error -609, "connection invalid") and the app silently stays
# down, so the open is retried until the process is seen.
launch_cue() {
  # Only a Cue that wasn't running before counts as started.
  local before; before=" $(cue_pids | tr '\n' ' ') "
  local bg=()
  [ "$LAUNCH_BACKGROUND" = 1 ] && bg=(-g --env CUE_LAUNCH_BACKGROUND=1)
  for _ in 1 2 3 4 5 6; do
    # A clean environment, as the Dock or Finder starts it: `open` passes on this shell's own, and one
    # inside tmux (an agent's terminal, an action's) would leave Cue thinking it's in tmux too, so every
    # terminal it opens would quit at once ("sessions should be nested with care").
    env -i HOME="$HOME" USER="$USER" LOGNAME="${LOGNAME:-$USER}" SHELL="${SHELL:-/bin/zsh}" TMPDIR="${TMPDIR:-/tmp}" LANG="${LANG:-en_US.UTF-8}" PATH="/usr/bin:/bin:/usr/sbin:/sbin" \
      open ${bg[@]+"${bg[@]}"} "$HOME/Applications/Cue.app" 2>/dev/null || true
    for _ in $(seq 1 20); do
      for p in $(cue_pids); do
        case "$before" in *" $p "*) ;; *) say "Cue is running"; return 0 ;; esac
      done
      sleep 0.25
    done
  done
  echo "  Cue did not start — open ~/Applications/Cue.app yourself (or run: open ~/Applications/Cue.app)" >&2
  return 1
}

# Whether the built app is older than any of Cue's sources (a pull, an edit, the add-on's own): then it's rebuilt, so
# re-running this after new code never installs an older Cue. What a build writes itself (target/, the helpers it
# compiles, generated schemas) doesn't count.
app_stale() {
  local built="$APP_SRC/Contents/MacOS/cue"
  [ -x "$built" ] || return 0
  local ext=(); [ -d "$ROOT/src-tauri/ext/" ] && ext=("$ROOT/src-tauri/ext/")
  [ -n "$(find "$ROOT/ui" "$ROOT/pi" "$ROOT/src-tauri" "${ext[@]}" \( -path "$ROOT/src-tauri/target*" -o -path "$ROOT/src-tauri/binaries" -o -path "$ROOT/src-tauri/gen" -o -path "$ROOT/src-tauri/ext" -o -name node_modules -o -name .build \) -prune -o -type f -newer "$built" -print -quit 2>/dev/null)" ]
}

install_app() {
  local what; what="$(git -C "$ROOT" log -1 --format='%h %s' 2>/dev/null || echo 'this folder')"
  install_begin
  if app_stale; then
    install_status building
    say "building Cue.app from $what (a few minutes)…"
    rm -rf "$APP_SRC"
    # An optional add-on in src-tauri/ext/ (not part of this repo) is built in when it's there.
    local ext=""; [ -e "$ROOT/src-tauri/ext/mod.rs" ] && ext="--features ext"
    # Its own bundle settings (helper programs it ships beside Cue), when it has them.
    [ -n "$ext" ] && [ -e "$ROOT/src-tauri/ext/tauri.conf.json" ] && ext="$ext --config src-tauri/ext/tauri.conf.json"
    # Judged by the app it makes, not its exit: without the release signing key the build ends with an error about
    # update signatures after the app is made.
    # cue-host for other machines first: Cue.app carries it.
    # Their output goes to install/log (what the Desk shows of the build), their errors here too.
    { "$ROOT/scripts/build-host.sh" 2>&1 1>>"$ILOG" | tee -a "$ILOG" >&2; } || {
      echo "  couldn't build cue-host for other machines (run scripts/build-host.sh to see why)" >&2
      say "couldn't build cue-host for other machines"; install_status failed log; exit 1
    }
    (cd "$ROOT" && { npm install --silent && npx tauri build --bundles app $ext; } 2>&1 1>>"$ILOG" | tee -a "$ILOG" >&2) || true
    if [ ! -x "$APP_SRC/Contents/MacOS/cue" ]; then
      echo "  the build didn't make Cue.app (run: npx tauri build --bundles app $ext, to see why)" >&2
      say "the build didn't make Cue.app"; install_status failed log; exit 1
    fi
  else
    say "Cue.app is already built from $what: installing it"
  fi
  install_status installing
  wait_for_hosted_turns
  quit_cue
  mkdir -p "$HOME/Applications"
  rm -rf "$HOME/Applications/Cue.app"
  cp -R "$APP_SRC" "$HOME/Applications/Cue.app"
  say "app       → ~/Applications/Cue.app"
  sign_app "$HOME/Applications/Cue.app"
}

# A build of your own is signed with your Developer ID when this Mac has one (as releases are, without
# notarizing): macOS then knows it's the same app across installs, so the microphone, Accessibility and
# the rest are asked for once, not after every install. Without one it's signed ad hoc ("-"). Either way with
# the hardened runtime and only the entitlements releases have, so a local install runs as locked down as a
# release: no code injected into it, no unsigned libraries loaded.
sign_app() {
  local id
  id="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -1)"
  local err
  if err="$(codesign --force --deep --options runtime --entitlements "$ROOT/src-tauri/entitlements.plist" --sign "${id:--}" "$1" 2>&1)"; then
    if [ -n "$id" ]; then say "signed    → with your Developer ID (permissions are kept across installs)"; else say "signed    → ad hoc, hardened (no Developer ID here: macOS may ask for permissions again)"; fi
  else
    say "not signed: codesign failed, so macOS may ask for permissions again: $err"
  fi
}

install_hooks() {
  mkdir -p "$CUE_HOME/bin"
  # The hook is built into Cue's binary. This shim is what the agents' settings run; Cue rewrites
  # it on every launch (so moving the app can't break it), and writing it here too means hooks
  # work before Cue's first launch.
  printf '#!/bin/sh\nexec "%s" hook "$@"\n' "$HOME/Applications/Cue.app/Contents/MacOS/cue" > "$CUE_HOME/bin/cue-hook"
  cp "$ROOT/hooks/cue-ctl" "$CUE_HOME/bin/"   # optional shell tool for developers (needs python3)
  chmod +x "$CUE_HOME/bin/"*
  # Sessions started before Cue moved to Application Support (or before the cue-hook rename)
  # still call ~/.cue/bin/…: forward those to the real hook.
  mkdir -p "$OLD_HOME/bin"
  printf '#!/bin/sh\nexec "%s/bin/cue-hook" "$@"\n' "$CUE_HOME" > "$OLD_HOME/bin/cue-hook"
  printf '#!/bin/sh\nexec "%s/bin/cue-hook" "$1" claude\n' "$CUE_HOME" > "$OLD_HOME/bin/cue-claude-hook"
  printf '#!/bin/sh\nexec "%s/bin/cue-ctl" "$@"\n' "$CUE_HOME" > "$OLD_HOME/bin/cue-ctl"
  chmod +x "$OLD_HOME/bin/"*
  [ -f "$CUE_HOME/config.json" ] || echo '{ "pi": { "gate": "dangerous" } }' > "$CUE_HOME/config.json"
  # The app connects the agents itself (the same as its Settings → Connect).
  "$HOME/Applications/Cue.app/Contents/MacOS/cue" connect claude >/dev/null
  say "claude    → hooks in ~/.claude/settings.json (backup saved next to it)"
  if command -v codex >/dev/null || [ -d "$HOME/.codex" ]; then
    "$HOME/Applications/Cue.app/Contents/MacOS/cue" connect codex >/dev/null
    say "codex     → hooks in ~/.codex/hooks.json — in Codex, run /hooks once to trust them"
  fi
  if command -v pi >/dev/null; then
    mkdir -p "$PI_EXT_DIR"
    ln -sf "$ROOT/pi/cue.ts" "$PI_EXT_DIR/cue.ts"
    say "pi        → ~/.pi/agent/extensions/cue.ts (gate: see config.json in $CUE_HOME)"
  fi
}

# Cue's status line (Cue puts it in front of yours when Claude Code is connected; config.rs): on
# --uninstall, yours goes back (saved in statusline.orig). Left alone if you've changed it since.
statusline_remove() {
  python3 - "$SETTINGS" "$CUE_HOME/statusline.orig" <<'EOF'
import json, os, shutil, sys, time
path, orig = sys.argv[1:]
try:
    cfg = json.load(open(path))
except Exception:
    sys.exit(0)
line = cfg.get("statusLine") or {}
if "cue-statusline" not in line.get("command", ""):
    sys.exit(0)
prev = open(orig).read() if os.path.exists(orig) else ""
if prev:
    cfg["statusLine"] = {**line, "command": prev}
else:
    cfg.pop("statusLine", None)
shutil.copy(path, f"{path}.cue-backup-{time.strftime('%Y%m%d-%H%M%S')}")
with open(path, "w") as f:
    json.dump(cfg, f, indent=2)
    f.write("\n")
EOF
}

uninstall() {
  statusline_remove; say "status line restored"
  agent_hooks "$SETTINGS" claude remove; say "claude hooks removed (backup saved)"
  if [ -f "$CODEX_HOOKS" ]; then agent_hooks "$CODEX_HOOKS" codex remove; say "codex hooks removed (backup saved)"; fi
  rm -f "$PI_EXT_DIR/cue.ts"; say "pi extension removed"
  quit_cue
  rm -rf "$HOME/Applications/Cue.app" "$CUE_HOME/bin" "$OLD_HOME/bin"; say "app removed (your data is kept in $CUE_HOME)"
}

# Start the installed Cue, saying so in status.json: "installed" once it runs, "failed" when it didn't start.
start_app() {
  install_status starting
  if launch_cue; then install_status installed; else say "Cue did not start"; install_status failed log; return 1; fi
}

case "${1:-}" in
  --uninstall) uninstall ;;
  --app) install_app; start_app ;;
  "") install_app; install_hooks
      start_app; say "done — new and running sessions pick up the hooks on their next event" ;;
  *) sed -n '2,9p' "$0"; exit 2 ;;
esac
