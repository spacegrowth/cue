//! Box for real (#2121): a Linux container reached over real ssh, its sessions started there by Cue's own cue-host, its
//! project on a small disk of its own, for the same days `machines.rs` runs on the stand-in. What differs is here:
//! sessions there take what Cue sends them by themselves and say what the test has them say (`AGENT`); their files and
//! git are on the machine; the network to it can go while they work on. Run by scripts/test-desk-e2e.sh, from
//! desk_e2e/second_machine.rs.

use super::day::{evening, lands, whole_day};
use super::machines::{box_fills, day_box_goes_away, lands_on_box_and_back, lead_first_moves, lead_moves_here_and_back, on_box, two_at_work};
use super::rig::{At, Day, Setup};
use crate::testing::{DockerMachine, FakeClaude, FakeSsh, HostsDir, OnMachines, World};
use serde_json::json;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Box's small disk: the project and every copy of it are on it.
const DISK: &str = "/disk";
/// Its size, and the free space that is too little for a new session on a Desk that asks for 1 GB (the least it can).
/// Kept in memory, so only what's written on it takes any.
const DISK_MB: u32 = 1100;
const TOO_LITTLE_KB: u32 = 1_040_000;

/// Claude Code's stand-in there: notes what Cue writes to it, takes each message at once (as Claude does), answers a
/// request of Cue's, and writes out the files the test leaves in its `say` folder, in order: a turn's end, or `exit`.
const AGENT: &str = r#"#!/bin/bash
@ASKED@
prev=; sid=
for a in "$@"; do case "$prev" in --session-id|--resume) sid=$a ;; esac; prev=$a; done
D=@DISK@/agents/$sid
mkdir -p "$D/say"
printf '%s\n' "$@" > "$D/args"
printf '{"type":"system","subtype":"init","session_id":"%s","model":"claude-haiku-5-5"}\n' "$sid"
shopt -s nullglob
part=
while :; do
  if IFS= read -r -t 0.05 l; then
    l="$part$l"; part=
    printf '%s\n' "$l" >> "$D/input"
    case "$l" in
      *'"type":"control_request"'*)
        id=$(printf '%s' "$l" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
        printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":{}}}\n' "$id"
        case "$l" in *'"subtype":"interrupt"'*) printf '%s\n' '{"type":"result","subtype":"success","result":"Stopped.","total_cost_usd":0.01}' ;; esac ;;
      *'"type":"user"'*) printf '{"isReplay":true,%s\n' "${l#\{}" ;;
    esac
  else
    [ $? -gt 128 ] || exit 0
    part="$part$l"
  fi
  for f in "$D"/say/*.out; do cat "$f"; rm -f "$f"; done
  for f in "$D"/say/*.exit; do rm -f "$f"; exit 1; done
done
"#;

/// Box, for real.
pub(super) struct RealBox {
    m: DockerMachine,
    on: Arc<OnMachines>,
    /// How many things its sessions were told to say.
    said: Cell<usize>,
    pub(super) away: Cell<bool>,
    // Gone after the machine is, in this order.
    _ssh: FakeSsh,
    _hosts: Arc<HostsDir>,
}

impl RealBox {
    /// A World whose sessions on a machine run there for real, and what Cue's hosts keep here.
    pub(super) fn world() -> (World, Arc<HostsDir>) {
        let hosts = Arc::new(HostsDir::new());
        let w = World::with_machines(Arc::new(hosts.hosts()));
        let again = hosts.clone();
        w.machines.as_ref().unwrap().restarts_with(move || Arc::new(again.hosts()));
        (w, hosts)
    }

    /// The container up and added to Cue as "box".
    pub(super) fn start(w: &World, hosts: Arc<HostsDir>) -> RealBox {
        let ssh = FakeSsh::new();
        // Another test's machine was called box too, in this same program.
        crate::machines::forget("box");
        crate::hosted::forget_machine_hosts();
        let platform = crate::testing::docker_machine::platforms()[0].clone();
        let disk = format!("{DISK}:size={DISK_MB}m,mode=1777");
        let m = DockerMachine::start_called("box", &platform, &ssh, &["--tmpfs", &disk]);
        assert_eq!(m.name, "box");
        let b = RealBox { m, on: w.machines.clone().unwrap(), said: Cell::new(0), away: Cell::new(false), _ssh: ssh, _hosts: hosts };
        let agent = AGENT.replace("@ASKED@", FakeClaude::ASKED).replace("@DISK@", DISK);
        b.does("mkdir -p ~/bin && cat > ~/bin/claude && chmod 755 ~/bin/claude", agent.as_bytes());
        b
    }

    fn does(&self, script: &str, input: &[u8]) -> String {
        self.m.on_it(script, input).unwrap_or_else(|e| panic!("on box: {script}: {e}"))
    }

    /// Folder `dir` of this Mac, whole, at `/disk/<name>` there.
    fn carry(&self, dir: &Path, name: &str) -> PathBuf {
        let tar = std::process::Command::new("tar").env("COPYFILE_DISABLE", "1").arg("-C").arg(dir).args(["-cf", "-", "."]).output().unwrap();
        assert!(tar.status.success(), "{}", String::from_utf8_lossy(&tar.stderr));
        let to = PathBuf::from(DISK).join(name);
        let q = crate::machines::shq(&to.to_string_lossy());
        self.does(&format!("mkdir -p {q} && tar -xf - --no-same-owner -C {q}"), &tar.stdout);
        to
    }

    /// The project in `dir`, a folder on box alone.
    pub(super) fn project(&self, dir: &Path) -> PathBuf {
        self.carry(dir, "shop")
    }

    /// Box's own clone of `origin`, its remote the same address (which it can't reach itself).
    pub(super) fn clone_of(&self, origin: &Path) -> PathBuf {
        let (bare, there) = (self.carry(origin, "origin.git"), PathBuf::from(DISK).join("there"));
        let q = |p: &Path| crate::machines::shq(&p.to_string_lossy());
        self.does(
            &format!("git clone -q {b} {t} && git -C {t} remote set-url origin {o} && git -C {t} config user.email t@example.com && git -C {t} config user.name T && rm -rf {b}", b = q(&bare), t = q(&there), o = q(origin)),
            b"",
        );
        there
    }

    /// Its disk with too little room for a new session, or what filled it taken away.
    pub(super) fn fill(&self, full: bool) {
        let script = if full { format!("free=$(df -Pk {DISK} | awk 'NR==2 {{print $4}}'); fallocate -l $((free - {TOO_LITTLE_KB}))K {DISK}/filler") } else { format!("rm -f {DISK}/filler") };
        self.does(&script, b"");
    }

    /// Session `sid` there writes `lines` (Claude Code's own) next, or ends its process.
    fn has_it(&self, sid: &str, kind: &str, lines: &str) {
        let n = self.said.replace(self.said.get() + 1);
        let at = crate::machines::shq(&format!("{DISK}/agents/{sid}/say/{n:05}"));
        self.does(&format!("cat > {at}.part && mv {at}.part {at}.{kind}"), lines.as_bytes());
    }
}

impl RealBox {
    /// Session `sid` there ends its turn saying `text`.
    fn speaks(&self, sid: &str, text: &str) {
        let said = json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": text }] } });
        let result = json!({ "type": "result", "subtype": "success", "result": text, "total_cost_usd": 0.01 });
        self.has_it(sid, "out", &format!("{said}\n{result}\n"));
    }
}

impl Drop for RealBox {
    fn drop(&mut self) {
        crate::hosted::Hosted::close_all(&*self.on);
        super::super::desk_e2e::end_processes(&self.m);
    }
}

/// A Desk with box a real machine.
fn real(name: &'static str, at: At) -> Setup {
    Setup { real: true, ..on_box(name, at) }
}

// ---- the cases (desk_e2e/second_machine.rs runs them)

pub(in super::super) fn sessions_there_a_whole_day() {
    whole_day(real("Sessions on a real box", At::Sessions));
}

pub(in super::super) fn lead_there_a_whole_day() {
    whole_day(real("Lead on a real box", At::Lead));
}

pub(in super::super) fn folder_there_a_whole_day() {
    whole_day(real("A folder on a real box", At::Folder));
}

pub(in super::super) fn lead_and_sessions_there_which_goes_away() {
    day_box_goes_away(real("Lead and sessions on a real box, away", At::Both));
}

pub(in super::super) fn both_ticked_which_goes_away() {
    day_box_goes_away(real("This Mac and a real box, away", At::Either));
}

pub(in super::super) fn work_lands_there_and_back_here() {
    lands_on_box_and_back(real("Lands on a real box", At::Sessions));
}

pub(in super::super) fn the_leads_first_move_there() {
    lead_first_moves(real("The lead's first move to a real box", At::Sessions));
}

pub(in super::super) fn the_lead_moves_here_and_back_there() {
    lead_moves_here_and_back(real("The lead moves, a real box", At::Lead));
}

/// The Desk's folder, lead and sessions are all there. Away, its holder says DONE and you write to the lead: both wait,
/// neither is lost, and once it's back the work lands and the lead answers you once.
pub(in super::super) fn folder_there_which_goes_away() {
    let mut d = Day::start(real("A folder on a real box, away", At::Folder));
    let lead = d.lead();
    let (header, footer, _) = two_at_work(&d);
    d.goes_away();
    d.minutes(3);
    d.look("box went away");
    for id in [&header, &footer] {
        assert!(d.it(id)["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0, "#{id} says box doesn't answer: {}", d.it(id));
    }
    d.done(&header);
    d.is(&header, "working", "its DONE is on box until box is back");
    let asked = crate::ipc::desk_send_with(d.w.hub(), &d.project, "Menu flickers, please");
    assert!(asked.is_ok(), "what you write to the lead is kept for it: {asked:?}");
    d.minutes(2);
    d.look("done, and you wrote to the lead, while box is away");
    d.restart();
    d.minutes(2);
    d.is(&footer, "working", "still at work as far as Cue knows");
    d.look("Cue restarted while box is away");
    d.comes_back();
    d.minutes(4);
    assert_eq!(d.finds_its_lead(), lead, "its own lead all along");
    lands(&d, &header, "Header jumps");
    d.look("box is back");
    d.takes(&lead);
    let got = Day::heard_there(d.far().unwrap(), &lead).0.iter().filter(|t| t.contains("Menu flickers, please")).count();
    assert_eq!(got, 1, "the lead heard you once: {:?}", Day::heard_there(d.far().unwrap(), &lead).0);
    d.lead_says("ITEM: bug | Menu flickers | done when: it's right\nROUTE: #new -> new | why: next");
    let menu = d.id("Menu flickers");
    d.starts_there(&menu);
    d.is(&menu, "working", "filed once the lead could hear you");
    for (id, file, title) in [(&footer, "footer.txt", "Footer is cut off"), (&menu, "menu.txt", "Menu flickers")] {
        d.writes(id, file, "right\n");
        d.done(id);
        lands(&d, id, title);
        d.look(title);
    }
    let cart = box_fills(&d, false, &lead);
    evening(&d, &[&header, &footer, &menu, &cart]);
}

/// Box goes the moment its holder has said DONE, before its work is fetched: it waits and says so, over a restart of
/// Cue too, and lands by itself once box is back.
pub(in super::super) fn gone_right_after_a_done() {
    let mut d = Day::start(real("Gone right after a DONE", At::Sessions));
    let header = d.files("Header jumps", None);
    d.writes(&header, "header.txt", "fixed\n");
    let (h, commit) = (d.holder(&header), d.names_its_commit(&header));
    let b = d.far().unwrap();
    d.takes(&h);
    let before = b.on.told(&h).ended;
    b.speaks(&h, &format!("Fixed.\nDONE: #{header}{commit}\nCHECK: #{header} | Where: the page | Do: open it | Expect: it's right"));
    // Heard, and nothing Cue does next has run yet (`settle` runs it).
    crate::testing::until("the DONE to be heard", || b.on.told(&h).ended > before);
    d.goes_away();
    d.ticks(4);
    let it = d.it(&header);
    assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some("Machine not answering")), "{it}");
    d.look("box went right after the DONE");
    d.restart();
    d.minutes(2);
    d.look("Cue restarted while box is away");
    d.comes_back();
    d.minutes(4);
    lands(&d, &header, "Header jumps");
    d.look("box is back");
    evening(&d, &[&header]);
}

/// Cue restarts while box is away, and a session there says it's done meanwhile: once box is back, its DONE is heard
/// and its work lands by itself.
pub(in super::super) fn cue_restarted_while_it_is_away() {
    let mut d = Day::start(real("Cue restarted while a real box is away", At::Sessions));
    let header = d.files("Header jumps", None);
    d.writes(&header, "header.txt", "fixed\n");
    d.goes_away();
    d.minutes(3);
    d.done(&header);
    d.restart();
    d.minutes(2);
    d.is(&header, "working", "still at work as far as Cue knows: you have nothing to do");
    d.comes_back();
    d.minutes(10);
    d.waits_for("its DONE to be heard", || d.state(&header) == "to_check");
    lands(&d, &header, "Header jumps");
    evening(&d, &[&header]);
}

/// Box loses its own internet while the link to it holds: Cue's look there says so, its session's agent gives up, and it
/// waits on box with nobody told; with the internet back it's sent on once, and its work lands.
pub(in super::super) fn it_loses_its_own_internet() {
    use crate::reach::{Net, Reach, Real};
    let d = Day::start(real("A real box without internet", At::Sessions));
    let header = d.files("Header jumps", None);
    d.writes(&header, "header.txt", "fixed\n");
    let h = d.holder(&header);
    d.takes(&h);
    let b = d.far().unwrap();
    b.m.internet(false);
    let found = Real.look("box", "Claude");
    assert_eq!(found, Reach::Offline);
    d.w.net.is("box", found);
    let said = "API Error: Unable to connect to API (ConnectionRefused)";
    let error = json!({ "type": "assistant", "isApiErrorMessage": true, "error": "server_error", "message": { "model": "<synthetic>", "content": [{ "type": "text", "text": said }] } });
    let result = json!({ "type": "result", "subtype": "success", "is_error": true, "result": said, "total_cost_usd": 0.01 });
    b.has_it(&h, "out", &format!("{error}\n{result}\n"));
    let row = || d.w.snapshot().session(&h).clone();
    d.waits_for("its session to wait for the connection", || row()["no_link"]["held"] == true);
    let goes_by = |n: u32| (0..n).for_each(|_| { d.w.advance(1000); d.w.tick(false); d.w.settle(); });
    goes_by(90);
    assert_eq!(row()["doing"], "box has no internet", "{}", row());
    d.is(&header, "working", "it waits, and you have nothing to do");
    let carried = || Day::heard_there(b, &h).0.iter().filter(|t| t.contains(crate::sessions::no_link::CARRY_ON)).count();
    assert_eq!(carried(), 0);
    b.m.internet(true);
    let found = Real.look("box", "Claude");
    assert_ne!(found, Reach::Offline, "its internet is back");
    d.w.net.is("box", Reach::Up);
    goes_by(90);
    d.waits_for("its session to be sent on", || carried() == 1);
    d.takes(&h);
    d.done(&header);
    lands(&d, &header, "Header jumps");
    assert_eq!(carried(), 1, "once");
    evening(&d, &[&header]);
}

impl Day {
    /// Box, when it's real.
    pub(super) fn far(&self) -> Option<&RealBox> {
        self.on_box.as_ref().and_then(|b| b.real.as_ref())
    }

    /// Real box, when `at` is a folder or file on it.
    pub(super) fn far_at(&self, at: &Path) -> Option<&RealBox> {
        self.far().filter(|_| at.starts_with(DISK))
    }

    /// Real box, when session `sid` runs on it.
    pub(super) fn far_sid(&self, sid: &str) -> Option<&RealBox> {
        self.far().filter(|b| b.on.sessions_there().iter().any(|s| s == sid))
    }

    /// git in folder `at`, wherever that is; Err with what it said.
    pub(super) fn try_git(&self, at: &Path, args: &[&str]) -> Result<String, String> {
        if let Some(b) = self.far_at(at) {
            let words: Vec<String> = args.iter().map(|a| crate::machines::shq(a)).collect();
            return b.m.on_it(&format!("git -C {} {}", crate::machines::shq(&at.to_string_lossy()), words.join(" ")), b"");
        }
        let o = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(at).args(args).output().unwrap();
        if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).into_owned()) }
    }

    #[track_caller]
    pub(super) fn git(&self, at: &Path, args: &[&str]) -> String {
        self.try_git(at, args).unwrap_or_else(|e| panic!("{}: git {args:?} in {}: {e}", self.s.name, at.display()))
    }

    /// What file `at` says, wherever it is; None when it isn't there.
    pub(super) fn read(&self, at: &Path) -> Option<String> {
        match self.far_at(at) {
            Some(b) => b.m.on_it(&format!("cat {}", crate::machines::shq(&at.to_string_lossy())), b"").ok(),
            None => std::fs::read_to_string(at).ok(),
        }
    }

    pub(super) fn write(&self, at: &Path, text: &str) {
        if let Some(b) = self.far_at(at) {
            let q = crate::machines::shq(&at.to_string_lossy());
            b.does(&format!("mkdir -p \"$(dirname {q})\" && cat > {q}"), text.as_bytes());
            return;
        }
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    /// Wait, for real, for `what` to come true: box is a machine of its own, and what it says comes as it comes.
    #[track_caller]
    pub(super) fn waits_for(&self, what: &str, mut ok: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        let mut ticked = Instant::now();
        loop {
            self.w.settle();
            if ok() {
                return;
            }
            assert!(Instant::now() < end, "{}: waited a minute for {what}", self.s.name);
            std::thread::sleep(Duration::from_millis(40));
            // Cue's own tick, each second as it has it.
            if ticked.elapsed() > Duration::from_secs(1) {
                self.w.tick(false);
                ticked = Instant::now();
            }
        }
    }

    /// Everything sent to session `sid` on real box has been taken by it (nothing gets there while box is away).
    #[track_caller]
    pub(super) fn took_all(&self, b: &RealBox, sid: &str) {
        if b.away.get() {
            return;
        }
        let left = || {
            let t = b.on.told(sid);
            t.sent.into_iter().filter(|s| !t.taken.iter().any(|x| x.trim() == s.trim())).collect::<Vec<_>>()
        };
        self.waits_for(&format!("{sid} on box to take what it was sent: {:?}", left()), || left().is_empty());
    }

    /// Session `sid` on real box ends its turn saying `text`. Cut off from here, its words are on box until it's back.
    #[track_caller]
    pub(super) fn says_there(&self, b: &RealBox, sid: &str, text: &str) {
        self.w.advance(1000);
        self.took_all(b, sid);
        self.w.advance(1000);
        let before = b.on.told(sid).ended;
        b.speaks(sid, text);
        if !b.away.get() {
            self.waits_for(&format!("{sid}'s turn on box to end"), || b.on.told(sid).ended > before);
        }
        self.w.advance(1000);
    }

    /// Session `sid`'s process on real box ends in the middle of its turn.
    pub(super) fn dies_there(&self, b: &RealBox, sid: &str) {
        let before = b.on.told(sid).exited;
        b.has_it(sid, "exit", "");
        self.waits_for(&format!("{sid} on box to be gone"), || b.on.told(sid).exited > before);
    }

    /// Item `id` was just routed: on real box its session's start takes a moment.
    pub(super) fn starts_there(&self, id: &str) {
        let Some(b) = self.far() else { return };
        let says = |v: &serde_json::Value| v.as_str().is_some_and(|s| !s.is_empty());
        self.waits_for("the new item to start, or say why not", || {
            let it = self.it(id);
            !it["holder"].is_null() || ["after", "machine_off", "machine_wait", "start_failed"].iter().any(|k| says(&it[*k])) || it["tree_wait"] == true
        });
        if let Some(sid) = self.it(id)["holder"]["sid"].as_str().filter(|s| self.far_sid(s).is_some()) {
            self.took_all(b, sid);
        }
    }

    /// What `sid` on real box took, and what Cue sent it that hasn't got there.
    pub(super) fn heard_there(b: &RealBox, sid: &str) -> (Vec<String>, usize) {
        let t = b.on.told(sid);
        let waiting = t.sent.iter().filter(|s| !t.taken.iter().any(|x| x.trim() == s.trim())).count();
        (t.taken, waiting)
    }

    /// Every message a session on real box took, by session.
    pub(super) fn all_heard_there(&self) -> Vec<(String, String)> {
        let Some(b) = self.far() else { return vec![] };
        b.on.sessions_there().into_iter().flat_map(|s| b.on.told(&s).taken.into_iter().map(move |t| (s.clone(), t))).collect()
    }

    /// What Cue sent `sid` on real box, in order.
    pub(super) fn sent_there(b: &RealBox, sid: &str) -> Vec<String> {
        b.on.told(sid).sent
    }

    /// The network to real box gone, or back: each connection Cue has to its sessions there is, before this returns.
    pub(super) fn cut(&self, b: &RealBox, away: bool) {
        use crate::hosted::Hosted;
        b.away.set(away);
        if away {
            b.m.cut_off();
        } else {
            b.m.back();
        }
        let running = || b.on.sessions_there().into_iter().filter(|s| b.on.running(s)).collect::<Vec<_>>();
        self.waits_for(if away { "Cue to see box go" } else { "Cue to reach its sessions on box" }, || running().iter().all(|s| b.on.connected(s) != away));
    }

    /// Whether Claude Code has run on box.
    pub(super) fn ran_on_box(&self) -> bool {
        match self.far() {
            Some(b) => !b.on.sessions_there().is_empty(),
            None => self.w.hosted.launched().iter().any(|l| l.machine == "box" && l.agent == crate::hosted::Agent::Claude),
        }
    }
}
