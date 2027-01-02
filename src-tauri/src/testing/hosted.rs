//! The hosted sessions' stand-in (the hub's `Hosted` port): it starts nothing, records what Cue asked of each
//! session (started or resumed with what, sent, answered, stopped, closed) and fails a start when a test says
//! so. What a session reports, a test hands the hub itself (`World::hosted_says`).

use crate::hosted::{Agent, Answer, Dropped, Hosted, Report, Spec, Start, Started};
use std::collections::HashSet;
use std::sync::Mutex;

/// One start: the agent, the conversation (new or resumed), its permissions and arguments.
#[derive(Clone, Debug)]
pub struct HostedLaunch {
    pub agent: Agent,
    pub start: Start,
    pub cwd: String,
    pub permissions: String,
    pub args: Vec<String>,
    /// The machine it runs on (empty: this Mac).
    pub machine: String,
    /// The model Cue gave it apart from `args` (a Codex's; a Pi woken on the model it ran on).
    pub model: Option<String>,
}

#[derive(Default)]
pub struct FakeHosted {
    launched: Mutex<Vec<HostedLaunch>>,
    /// Each pickup at Cue's start: (session, the permission mode it was picked up with).
    reattached_with: Mutex<Vec<(String, String)>>,
    /// Each brand-new Codex start, refused or not: (the id Cue picked, whether its marker was there as it started).
    codex_markers: Mutex<Vec<(String, bool)>>,
    running: Mutex<HashSet<String>>,
    sent: Mutex<Vec<(String, String)>>,
    models: Mutex<Vec<(String, String)>>,
    /// Pictures sent with a message: (session, their types).
    images: Mutex<Vec<(String, Vec<String>)>>,
    /// Sessions told a Compact asked of them is overdue (`compact_overdue`), in order.
    overdue: Mutex<Vec<String>>,
    answers: Mutex<Vec<(String, String, Answer)>>,
    interrupted: Mutex<Vec<String>>,
    closed: Mutex<Vec<String>>,
    /// What its host still held for a session, not all in yet: `close_dropping` returns it once (#1373).
    host_held: Mutex<std::collections::HashMap<String, Vec<String>>>,
    ended: Mutex<Vec<i32>>,
    refusal: Mutex<Option<String>>,
    /// The next start (only that one) fails with this.
    refusal_once: Mutex<Option<String>>,
    /// Agents not installed on a machine (`not_on`): (agent, machine, what its shell says), each start of it there fails.
    not_on: Mutex<Vec<(Agent, String, String)>>,
    /// Sessions run by cue-host (they go on when Cue quits); the rest are Cue's own children.
    in_host: Mutex<HashSet<String>>,
    /// Requests of Cue's to an agent itself: (session, request), in order.
    controls: Mutex<Vec<(String, serde_json::Value)>>,
    /// What the agent answers a request with, by its subtype (none set: answered `{}`).
    control_answers: Mutex<std::collections::HashMap<String, Result<serde_json::Value, String>>>,
    /// The claude.ai connectors a new Claude Code would have, and whether each waits for a sign-in (`connectors_are`).
    connectors: Mutex<Option<Vec<(String, bool)>>>,
    /// How long picking up a session cue-host kept takes (ms), as it does with a round trip to the host.
    reattach_ms: Mutex<u64>,
    /// The sessions being picked up now.
    reattaching: Mutex<std::collections::HashSet<String>>,
    /// The sessions picked up, in the order their pickups started.
    reattached: Mutex<Vec<String>>,
    /// Sends that reached a session while its pickup was under way.
    sent_mid_pickup: Mutex<Vec<(String, String)>>,
    /// The next send (only that one) is held up until this is set.
    hang: Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>,
    /// Sends held up right now.
    hung: std::sync::atomic::AtomicUsize,
    /// The next send (only that one) whose text has the first in it fails with the second.
    send_refusal: Mutex<Option<(String, String)>>,
    /// Whether what's sent waits in an inbox beside the session until read, as cue-host's does (`keep_inbox`): off,
    /// as for Cue's own children.
    inbox: std::sync::atomic::AtomicBool,
    /// What Cue said was read (`Hosted::took`): (session, the words, or None for all of it).
    took: Mutex<Vec<(String, Option<String>)>>,
    /// Sessions whose agent says it's mid-turn (`mid_turn`), whatever Cue shows.
    turns: Mutex<HashSet<String>>,
    /// The connection to the sessions' host is down (`connection_down`): what's sent is held for it (#1346).
    held: std::sync::atomic::AtomicBool,
    /// Asked whether it reads its input (`ask_reading`), not answered yet: (session, where its answer goes).
    asked_reading: Mutex<Vec<(String, std::sync::mpsc::Sender<Result<serde_json::Value, String>>)>>,
    /// How often each was asked, and why it can't be.
    times_asked: Mutex<Vec<String>>,
    cant_ask: Mutex<Option<String>>,
    /// Messages sent under an id (#2023): (session, text, id).
    marked: Mutex<Vec<(String, String, String)>>,
    /// How far each session's process is (`is_up`); none set: it doesn't say.
    up: Mutex<std::collections::HashMap<String, crate::hosted::Up>>,
    /// Every start from here on is still starting till it `is_up`, as a real Claude Code is (`slow_starts`).
    slow_starts: std::sync::atomic::AtomicBool,
    /// What a session's process was last seen doing (`doing_was`).
    doing: Mutex<String>,
    /// With `keep_inbox`: what waits in each session's inbox, as cue-host keeps it (host/src/server.rs): (session, id,
    /// words). Read (`took`), it goes; what's left is handed to the session's next start (`handed_at_start`).
    waiting: Mutex<Vec<(String, String, String)>>,
    /// The sessions' host is from before it could drop a message by its id (`old_host`).
    old_host: std::sync::atomic::AtomicBool,
    /// What a start handed its new process from the inbox: (session, words).
    handed_at_start: Mutex<Vec<(String, String)>>,
    /// Machines that don't answer (`machine_away`), and how often each was tried meanwhile.
    away: Mutex<std::collections::HashMap<String, usize>>,
    /// Sessions not picked up since Cue restarted, as their machine was away: this Cue doesn't know they run.
    lost: Mutex<HashSet<String>>,
    /// What each session said while no Cue heard it (`says_unheard`), reported as it's picked up.
    unheard: Mutex<std::collections::HashMap<String, Vec<crate::hosted::HostedEvent>>>,
    /// The World's hub, what's said unheard goes to (`bind`).
    hub: Mutex<Option<std::sync::Weak<crate::hub::Hub>>>,
}

/// The process ids the stand-in hands out: none a real process has (they're past the system's largest).
const FIRST_PID: i32 = 9_000_000;

/// Where a Pi session `sid` keeps its conversation in a World (its folder), named as Pi names it (`<time>_<id>`).
pub fn pi_log(sid: &str) -> std::path::PathBuf {
    crate::server::cue_dir().join("pi/sessions/--work--").join(format!("2026-12-14T10-00-00-000Z_{sid}.jsonl"))
}

/// Where a new Codex session `sid` keeps its rollout in a World (Codex names it as its thread starts).
pub fn codex_log(sid: &str) -> std::path::PathBuf {
    crate::server::cue_dir().join("codex/sessions").join(format!("rollout-{sid}.jsonl"))
}

impl FakeHosted {
    /// `machine` stops answering (`true`), or is back.
    pub fn machine_away(&self, machine: &str, away: bool) {
        let mut all = crate::locking::lock(&self.away, "fake hosted away");
        if away {
            all.insert(machine.into(), 0);
        } else {
            all.remove(machine);
        }
    }

    /// How often Cue tried `machine` since it went away.
    pub fn tried_away(&self, machine: &str) -> usize {
        crate::locking::lock(&self.away, "fake hosted away").get(machine).copied().unwrap_or(0)
    }

    /// Session `id`, on a machine that's away, goes on without Cue: it says `all`, heard once it's picked up. `ends`:
    /// its process ends there too.
    pub fn says_unheard(&self, id: &str, all: Vec<crate::hosted::HostedEvent>, ends: bool) {
        crate::locking::lock(&self.unheard, "fake hosted unheard").entry(id.into()).or_default().extend(all);
        if ends {
            self.exits(id);
        }
    }

    /// Whether session `id` is one this Cue hasn't picked up: what it says goes to `says_unheard`.
    pub fn lost(&self, id: &str) -> bool {
        crate::locking::lock(&self.lost, "fake hosted lost").contains(id)
    }

    /// Whether session `id`'s process is there, whether or not this Cue has picked it up.
    pub fn runs_there(&self, id: &str) -> bool {
        crate::locking::lock(&self.running, "fake hosted running").contains(id)
    }

    /// What sessions said unheard goes to `hub`, as a Cue that starts hears it.
    pub fn bind(&self, hub: &std::sync::Arc<crate::hub::Hub>) {
        *crate::locking::lock(&self.hub, "fake hosted hub") = Some(std::sync::Arc::downgrade(hub));
    }

    fn tried(&self, machine: &str) -> Result<(), String> {
        match crate::locking::lock(&self.away, "fake hosted away").get_mut(machine) {
            Some(n) => {
                *n += 1;
                Err(format!("cue-host on {machine} didn't answer"))
            }
            None => Ok(()),
        }
    }

    /// Session `id` is Cue's again: what it said meanwhile, to report.
    fn found(&self, id: &str) -> Box<dyn FnOnce() + Send> {
        crate::locking::lock(&self.lost, "fake hosted lost").remove(id);
        let said = crate::locking::lock(&self.unheard, "fake hosted unheard").remove(id).unwrap_or_default();
        let hub = crate::locking::lock(&self.hub, "fake hosted hub").as_ref().and_then(std::sync::Weak::upgrade);
        let id = id.to_string();
        Box::new(move || {
            let Some(hub) = hub else { return };
            for e in said {
                let Some(o) = hub.hosted_origin(&id) else { return };
                hub.on_hosted(&o, 0.0, e);
            }
        })
    }

    /// Sessions keep what's sent to them in an inbox until it's read, as under cue-host (#1345).
    pub fn keep_inbox(&self) {
        self.inbox.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Session `id`'s agent says it's mid-turn (`on`) or not, whatever Cue shows.
    pub fn mid_turn(&self, id: &str, on: bool) {
        let mut t = crate::locking::lock(&self.turns, "fake hosted turns");
        if on {
            t.insert(id.into());
        } else {
            t.remove(id);
        }
    }

    /// The connection to the sessions' host drops (`true`) or is back (`false`): while it's down, what's sent to them
    /// is held for it, as `Hosts` holds it (#1346). Back, the test says each held message received
    /// (`HostedEvent::Received`), as the real one does.
    pub fn connection_down(&self, down: bool) {
        self.held.store(down, std::sync::atomic::Ordering::SeqCst);
    }

    /// The sessions' host is an older one, which can't drop a message by its id (#2040).
    pub fn old_host(&self) {
        self.old_host.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// What session `id`'s starts handed their new process from its host's inbox, in order (#2040).
    pub fn handed_at_start(&self, id: &str) -> Vec<String> {
        crate::locking::lock(&self.handed_at_start, "fake hosted handed at start").iter().filter(|(s, _)| s == id).map(|(_, t)| t.clone()).collect()
    }

    /// A message waits in its session's inbox, as its host keeps it, under id `id`.
    fn wait_in_inbox(&self, session_id: &str, id: &str, text: &str) {
        if self.keeps_inbox(session_id) {
            crate::locking::lock(&self.waiting, "fake hosted inbox").push((session_id.into(), id.into(), text.into()));
        }
    }

    /// What Cue said each session read: (session, the words, or None for everything waiting).
    pub fn took_back(&self) -> Vec<(String, Option<String>)> {
        crate::locking::lock(&self.took, "fake hosted took").clone()
    }

    /// The next send (only that one) is held up (a message on its way, not yet handed over) until `release` is set.
    pub fn hang_next_send(&self, release: std::sync::Arc<std::sync::atomic::AtomicBool>) {
        *crate::locking::lock(&self.hang, "fake hosted hang") = Some(release);
    }

    /// The next send (only that one) whose text has `with` in it fails with `why`.
    pub fn refuse_next_send(&self, with: &str, why: &str) {
        *crate::locking::lock(&self.send_refusal, "fake hosted send refusal") = Some((with.to_string(), why.to_string()));
    }

    /// Wait (for real, a few seconds at most) until a send is held up.
    pub fn wait_hung(&self) {
        let t0 = std::time::Instant::now();
        while self.hung.load(std::sync::atomic::Ordering::SeqCst) == 0 {
            assert!(t0.elapsed().as_secs() < 5, "no send is held up");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    pub fn models(&self) -> Vec<(String, String)> {
        crate::locking::lock(&self.models, "fake hosted models").clone()
    }

    /// Sessions told a Compact asked of them is overdue, in order.
    pub fn overdue(&self) -> Vec<String> {
        crate::locking::lock(&self.overdue, "fake hosted overdue").clone()
    }

    /// Pictures sent with messages: (session, their types).
    pub fn images(&self) -> Vec<(String, Vec<String>)> {
        crate::locking::lock(&self.images, "fake hosted images").clone()
    }
    /// Picking up a session cue-host kept takes `ms` from now on.
    pub fn slow_reattach(&self, ms: u64) {
        *crate::locking::lock(&self.reattach_ms, "fake hosted pickup time") = ms;
    }

    /// The sessions picked up at launch, in the order their pickups started.
    pub fn reattached(&self) -> Vec<String> {
        crate::locking::lock(&self.reattached, "fake hosted picked up").clone()
    }

    /// Each brand-new Codex start: (the id Cue picked, whether its marker was written before it started).
    pub fn codex_markers_at_start(&self) -> Vec<(String, bool)> {
        crate::locking::lock(&self.codex_markers, "fake hosted codex markers").clone()
    }

    /// Each pickup: (session, the permission mode Cue picked it up with).
    pub fn reattached_with(&self) -> Vec<(String, String)> {
        crate::locking::lock(&self.reattached_with, "fake hosted pickup modes").clone()
    }

    /// What was sent to a session while it was being picked up.
    pub fn sent_mid_pickup(&self) -> Vec<(String, String)> {
        crate::locking::lock(&self.sent_mid_pickup, "fake hosted sends mid pickup").clone()
    }

    /// Session `id` runs under cue-host: it doesn't end when Cue quits.
    pub fn under_host(&self, id: &str) {
        crate::locking::lock(&self.in_host, "fake hosted under the host").insert(id.into());
    }

    /// Process ids Cue asked to end as left by the Cue before it.
    pub fn ended_left(&self) -> Vec<i32> {
        crate::locking::lock(&self.ended, "fake hosted leftovers").clone()
    }

    pub fn launched(&self) -> Vec<HostedLaunch> {
        crate::locking::lock(&self.launched, "fake hosted launches").clone()
    }

    /// Messages sent: (session, text).
    pub fn sent(&self) -> Vec<(String, String)> {
        crate::locking::lock(&self.sent, "fake hosted sends").clone()
    }

    /// Messages sent under an id (#2023): (session, text, id).
    pub fn marked(&self) -> Vec<(String, String, String)> {
        crate::locking::lock(&self.marked, "fake hosted marked sends").clone()
    }

    /// Answers given: (session, request, answer).
    pub fn answers(&self) -> Vec<(String, String, Answer)> {
        crate::locking::lock(&self.answers, "fake hosted answers").clone()
    }

    pub fn interrupted(&self) -> Vec<String> {
        crate::locking::lock(&self.interrupted, "fake hosted stops").clone()
    }

    /// Its host holds these messages for `id`, not all in its agent's input: its next close returns them.
    pub fn holds(&self, id: &str, texts: &[&str]) {
        crate::locking::lock(&self.host_held, "fake hosted held").insert(id.into(), texts.iter().map(|t| t.to_string()).collect());
    }

    pub fn closed(&self) -> Vec<String> {
        crate::locking::lock(&self.closed, "fake hosted closes").clone()
    }

    /// Its process is gone, with nothing said and its inbox kept, as its host keeps one of a process that ended.
    pub fn close_quietly(&self, session_id: &str) {
        self.exits(session_id);
    }

    /// Its process exited (Claude died, or Cue quit): no longer running.
    pub fn exits(&self, session_id: &str) {
        crate::locking::lock(&self.running, "fake hosted running").remove(session_id);
    }

    /// Starts fail with `why` from now on.
    pub fn refuse(&self, why: &str) {
        *crate::locking::lock(&self.refusal, "fake hosted refusal") = Some(why.to_string());
    }

    /// The next start fails with `why`; those after it go through.
    pub fn refuse_once(&self, why: &str) {
        *crate::locking::lock(&self.refusal_once, "fake hosted refusal once") = Some(why.to_string());
    }

    /// `agent` isn't installed on `machine`: each start of it there fails with `why` ("zsh: command not found: pi").
    pub fn not_on(&self, agent: Agent, machine: &str, why: &str) {
        crate::locking::lock(&self.not_on, "fake hosted not on").push((agent, machine.into(), why.into()));
    }

    /// Starts go through again.
    pub fn accept(&self) {
        *crate::locking::lock(&self.refusal, "fake hosted refusal") = None;
    }

    /// Requests of Cue's to an agent itself: (session, request).
    pub fn controls(&self) -> Vec<(String, serde_json::Value)> {
        crate::locking::lock(&self.controls, "fake hosted controls").clone()
    }

    /// The agent answers a request of `subtype` with `said` from now on.
    pub fn answers_control(&self, subtype: &str, said: Result<serde_json::Value, String>) {
        crate::locking::lock(&self.control_answers, "fake hosted control answers").insert(subtype.into(), said);
    }

    /// A Claude Code started now has these claude.ai connectors: (name, whether it waits for a sign-in).
    pub fn connectors_are(&self, all: &[(&str, bool)]) {
        *crate::locking::lock(&self.connectors, "fake hosted connectors") = Some(all.iter().map(|(n, w)| (n.to_string(), *w)).collect());
    }

    /// Asked whether it reads its input, `id` says nothing until told to answer here.
    pub fn answers_reading(&self, id: &str) {
        crate::locking::lock(&self.asked_reading, "fake hosted asked reading").retain(|(s, tx)| {
            if s == id {
                let _ = tx.send(Ok(serde_json::json!({})));
            }
            s != id
        });
    }

    /// How many times `id` was asked whether it reads its input.
    pub fn asked_reading(&self, id: &str) -> usize {
        crate::locking::lock(&self.times_asked, "fake hosted times asked").iter().filter(|s| *s == id).count()
    }

    /// Each process started from here on is still starting, a start hook of it running, until `is_up` says otherwise.
    pub fn slow_starts(&self) {
        self.slow_starts.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// What every session's process was last seen doing.
    pub fn was_doing(&self, what: &str) {
        *crate::locking::lock(&self.doing, "fake hosted doing") = what.into();
    }

    /// `id`'s process is this far.
    pub fn is_up(&self, id: &str, up: crate::hosted::Up) {
        crate::locking::lock(&self.up, "fake hosted up").insert(id.into(), up);
    }

    /// No session can be asked whether it reads its input (an older Claude Code, say).
    pub fn cant_ask_reading(&self, why: &str) {
        *crate::locking::lock(&self.cant_ask, "fake hosted can't ask") = Some(why.into());
    }

    fn live(&self, session_id: &str) -> Result<(), String> {
        if self.running(session_id) { Ok(()) } else { Err("it isn't running".into()) }
    }

    /// A message handed to its agent, or held up or refused as a test said.
    fn put_in(&self, session_id: &str, text: &str) -> Result<(), String> {
        self.live(session_id)?;
        let refused = {
            let mut g = crate::locking::lock(&self.send_refusal, "fake hosted send refusal");
            if g.as_ref().is_some_and(|(with, _)| text.contains(with.as_str())) { g.take() } else { None }
        };
        if let Some((_, why)) = refused {
            return Err(why);
        }
        let hang = {
            let mut g = crate::locking::lock(&self.hang, "fake hosted hang");
            g.take()
        };
        if let Some(release) = hang {
            self.hung.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let t0 = std::time::Instant::now();
            while !release.load(std::sync::atomic::Ordering::SeqCst) {
                assert!(t0.elapsed().as_secs() < 20, "a held-up send was never released");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            self.hung.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        }
        if crate::locking::lock(&self.reattaching, "fake hosted pickups").contains(session_id) {
            crate::locking::lock(&self.sent_mid_pickup, "fake hosted sends mid pickup").push((session_id.into(), text.into()));
        }
        crate::locking::lock(&self.sent, "fake hosted sends").push((session_id.into(), text.into()));
        Ok(())
    }
}

impl Hosted for FakeHosted {
    fn keeps_inbox(&self, _session_id: &str) -> bool {
        self.inbox.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn holding(&self, _session_id: &str) -> bool {
        self.held.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Held while the connection is down: taken back out of what was sent, as `Hosts` takes it out of what it holds.
    fn cancel_held(&self, session_id: &str, text: &str, _id: &str) -> bool {
        if !self.held.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        let mut sent = crate::locking::lock(&self.sent, "fake hosted sends");
        let at = sent.iter().rposition(|(s, t)| s == session_id && t.trim() == text.trim());
        at.map(|i| sent.remove(i)).is_some()
    }

    fn took(&self, session_id: &str, text: Option<&str>) {
        crate::locking::lock(&self.took, "fake hosted took").push((session_id.into(), text.map(str::to_string)));
        // As the host does: the first with those words and all before it, else the oldest; None: all of it.
        let mut waiting = crate::locking::lock(&self.waiting, "fake hosted inbox");
        let mine: Vec<usize> = waiting.iter().enumerate().filter(|(_, (s, _, _))| s == session_id).map(|(i, _)| i).collect();
        let upto = match text {
            None => mine.len(),
            Some(t) => mine.iter().position(|i| waiting[*i].2.trim() == t.trim()).map_or(1, |n| n + 1),
        };
        for i in mine.into_iter().take(upto).rev() {
            waiting.remove(i);
        }
    }

    /// By its id alone, as the host does; a host from before it could (`old_host`) says no.
    fn drop_message(&self, session_id: &str, id: &str) -> Dropped {
        if self.old_host.load(std::sync::atomic::Ordering::SeqCst) {
            return Dropped::Cant;
        }
        let mut waiting = crate::locking::lock(&self.waiting, "fake hosted inbox");
        let n = waiting.len();
        waiting.retain(|(s, i, _)| s != session_id || i != id);
        if waiting.len() < n { Dropped::Out { handed: self.running(session_id) } } else { Dropped::NotThere }
    }

    fn in_turn(&self, session_id: &str) -> bool {
        crate::locking::lock(&self.turns, "fake hosted turns").contains(session_id)
    }

    /// Codex picks a new conversation's id: the stand-in's is `codex-<n>`, its rollout file named by it.
    fn start(&self, spec: &Spec, _report: Report) -> Result<Started, String> {
        // A brand-new Codex's hook reads its marker from its first call: it must be there before the start.
        if let (Agent::Codex, Start::New(picked)) = (&spec.agent, &spec.start) {
            let there = crate::hosted::codex_new_marker(picked).exists();
            crate::locking::lock(&self.codex_markers, "fake hosted codex markers").push((picked.clone(), there));
        }
        if let Some(why) = crate::locking::lock(&self.refusal, "fake hosted refusal").clone() {
            return Err(why);
        }
        let once = crate::locking::lock(&self.refusal_once, "fake hosted refusal once").take();
        if let Some(why) = once {
            return Err(why);
        }
        self.tried(&spec.machine)?;
        // Its host runs it: picked up, as `Hosts` does, never a second one.
        if crate::locking::lock(&self.lost, "fake hosted lost").contains(spec.start.session_id()) {
            let sid = spec.start.session_id().to_string();
            let go = self.found(&sid);
            if self.running(&sid) {
                go();
                return Ok(Started { pid: FIRST_PID - 1, in_turn: self.in_turn(&sid), session_id: sid, transcript: None });
            }
        }
        let missing = crate::locking::lock(&self.not_on, "fake hosted not on").iter().find(|(a, m, _)| *a == spec.agent && *m == spec.machine).map(|(_, _, w)| w.clone());
        if let Some(why) = missing {
            return Err(why);
        }
        let launch = HostedLaunch { agent: spec.agent, start: spec.start.clone(), cwd: spec.cwd.to_string_lossy().into_owned(), permissions: spec.permissions.clone(), args: spec.args.clone(), machine: spec.machine.clone(), model: spec.model.clone() };
        let n = {
            let mut l = crate::locking::lock(&self.launched, "fake hosted launches");
            l.push(launch);
            l.len() as i32
        };
        let (session_id, transcript) = match (&spec.agent, &spec.start) {
            (Agent::Codex, Start::New(_)) => (format!("codex-{n}"), Some(codex_log(&format!("codex-{n}")).to_string_lossy().into_owned())),
            // Pi names its conversation file when asked at its start (hosted/pi.rs), before it writes it.
            (Agent::Pi, s) => (s.session_id().to_string(), Some(pi_log(s.session_id()).to_string_lossy().into_owned())),
            _ => (spec.start.session_id().to_string(), None),
        };
        crate::locking::lock(&self.running, "fake hosted running").insert(session_id.clone());
        if self.slow_starts.load(std::sync::atomic::Ordering::SeqCst) {
            self.is_up(&session_id, crate::hosted::Up::Starting { hook: true });
        }
        let left: Vec<(String, String)> = crate::locking::lock(&self.waiting, "fake hosted inbox").iter().filter(|(s, _, _)| *s == session_id).map(|(s, _, t)| (s.clone(), t.clone())).collect();
        crate::locking::lock(&self.handed_at_start, "fake hosted handed at start").extend(left);
        Ok(Started { pid: FIRST_PID + n, session_id, transcript, in_turn: false })
    }

    fn send(&self, session_id: &str, text: &str) -> Result<(), String> {
        self.put_in(session_id, text)?;
        self.wait_in_inbox(session_id, "", text);
        Ok(())
    }

    /// As Claude Code: it carries the id (the hub marks only a Claude Code session's messages).
    fn send_marked(&self, session_id: &str, text: &str, id: &str) -> Result<bool, String> {
        self.put_in(session_id, text)?;
        self.wait_in_inbox(session_id, id, text);
        crate::locking::lock(&self.marked, "fake hosted marked sends").push((session_id.into(), text.into(), id.into()));
        Ok(true)
    }
    fn send_with_model(&self, session_id: &str, text: &str, model: &str) -> Result<(), String> {
        self.send(session_id, text)?;
        crate::locking::lock(&self.models, "fake hosted models").push((session_id.into(), model.into()));
        Ok(())
    }

    fn send_with_images(&self, session_id: &str, text: &str, images: &[crate::hosted::Image], model: Option<&str>) -> Result<(), String> {
        self.send(session_id, text)?;
        if let Some(m) = model {
            crate::locking::lock(&self.models, "fake hosted models").push((session_id.into(), m.into()));
        }
        crate::locking::lock(&self.images, "fake hosted images").push((session_id.into(), images.iter().map(|i| i.mime.clone()).collect()));
        Ok(())
    }

    fn compact_overdue(&self, session_id: &str) -> Result<(), String> {
        self.live(session_id)?;
        crate::locking::lock(&self.overdue, "fake hosted overdue").push(session_id.into());
        Ok(())
    }

    fn answer(&self, session_id: &str, request_id: &str, answer: &Answer) -> Result<(), String> {
        self.live(session_id)?;
        crate::locking::lock(&self.answers, "fake hosted answers").push((session_id.into(), request_id.into(), answer.clone()));
        Ok(())
    }

    fn interrupt(&self, session_id: &str) -> Result<(), String> {
        self.live(session_id)?;
        crate::locking::lock(&self.interrupted, "fake hosted stops").push(session_id.into());
        Ok(())
    }

    fn control(&self, session_id: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
        self.live(session_id)?;
        // Claude Code's subtype, Codex's method, Pi's command type.
        let subtype = body["subtype"].as_str().or_else(|| body["method"].as_str()).or_else(|| body["type"].as_str()).unwrap_or_default().to_string();
        crate::locking::lock(&self.controls, "fake hosted controls").push((session_id.into(), body));
        crate::locking::lock(&self.control_answers, "fake hosted control answers").get(&subtype).cloned().unwrap_or_else(|| Ok(serde_json::json!({})))
    }

    fn connectors(&self, _machine: &str) -> Result<Vec<(String, bool)>, String> {
        crate::locking::lock(&self.connectors, "fake hosted connectors").clone().ok_or_else(|| "no connectors".into())
    }

    fn ask_reading(&self, session_id: &str) -> Result<crate::hosted::Answers, String> {
        self.live(session_id)?;
        if let Some(why) = crate::locking::lock(&self.cant_ask, "fake hosted can't ask").clone() {
            return Err(why);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        crate::locking::lock(&self.asked_reading, "fake hosted asked reading").push((session_id.into(), tx));
        crate::locking::lock(&self.times_asked, "fake hosted times asked").push(session_id.into());
        Ok(rx)
    }

    fn up(&self, session_id: &str) -> crate::hosted::Up {
        crate::locking::lock(&self.up, "fake hosted up").get(session_id).copied().unwrap_or_default()
    }

    fn doing_was(&self, _session_id: &str) -> String {
        crate::locking::lock(&self.doing, "fake hosted doing").clone()
    }

    fn connected(&self, _session_id: &str) -> bool {
        !self.held.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn close(&self, session_id: &str) {
        // Closed while it runs, what waited in its inbox goes with it.
        if self.running(session_id) {
            crate::locking::lock(&self.waiting, "fake hosted inbox").retain(|(s, _, _)| s != session_id);
        }
        self.exits(session_id);
        crate::locking::lock(&self.closed, "fake hosted closes").push(session_id.into());
    }

    fn close_dropping(&self, session_id: &str) -> Vec<String> {
        self.close(session_id);
        crate::locking::lock(&self.host_held, "fake hosted held").remove(session_id).unwrap_or_default()
    }

    fn running(&self, session_id: &str) -> bool {
        crate::locking::lock(&self.running, "fake hosted running").contains(session_id) && !crate::locking::lock(&self.lost, "fake hosted lost").contains(session_id)
    }

    fn end_left(&self, pids: &[i32]) {
        crate::locking::lock(&self.ended, "fake hosted leftovers").extend_from_slice(pids);
    }

    /// As Cue's own children: every one running ends with Cue (`in_host` takes them out).
    fn in_cue(&self) -> Vec<String> {
        let host = crate::locking::lock(&self.in_host, "fake hosted under the host").clone();
        crate::locking::lock(&self.running, "fake hosted running").iter().filter(|s| !host.contains(*s)).cloned().collect()
    }

    /// Those cue-host runs (`under_host`) go on.
    fn close_all(&self) {
        let host = crate::locking::lock(&self.in_host, "fake hosted under the host").clone();
        let mut running = crate::locking::lock(&self.running, "fake hosted running");
        let all: Vec<String> = running.iter().filter(|s| !host.contains(*s)).cloned().collect();
        running.retain(|s| host.contains(s));
        drop(running);
        // Those on a machine that's away: the next Cue doesn't know them till it has picked them up.
        let gone = crate::locking::lock(&self.away, "fake hosted away").clone();
        let there: Vec<String> = self.launched().into_iter().filter(|l| gone.contains_key(&l.machine)).map(|l| l.start.session_id().to_string()).filter(|s| host.contains(s)).collect();
        crate::locking::lock(&self.lost, "fake hosted lost").extend(there);
        crate::locking::lock(&self.closed, "fake hosted closes").extend(all);
    }

    /// A session cue-host kept running, picked up again: at its prompt, or mid-turn when its agent says so (`mid_turn`).
    /// One on a machine that's away isn't (`machine_away`), until it answers.
    fn reattach(&self, spec: &Spec, _report: Report) -> Result<Option<crate::hosted::Reattached>, String> {
        let sid = spec.start.session_id().to_string();
        if let Err(e) = self.tried(&spec.machine) {
            crate::locking::lock(&self.lost, "fake hosted lost").insert(sid);
            return Err(e);
        }
        let ms = {
            let g = crate::locking::lock(&self.reattach_ms, "fake hosted pickup time");
            *g
        };
        crate::locking::lock(&self.reattached, "fake hosted picked up").push(sid.clone());
        crate::locking::lock(&self.reattached_with, "fake hosted pickup modes").push((sid.clone(), spec.permissions.clone()));
        crate::locking::lock(&self.reattaching, "fake hosted pickups").insert(sid.clone());
        std::thread::sleep(std::time::Duration::from_millis(ms));
        crate::locking::lock(&self.reattaching, "fake hosted pickups").remove(&sid);
        let go = self.found(&sid);
        let kept = crate::locking::lock(&self.in_host, "fake hosted under the host").contains(&sid) && self.running(&sid);
        let started = kept.then(|| Started { pid: FIRST_PID - 1, in_turn: self.in_turn(&sid), session_id: sid, transcript: None });
        Ok(Some(crate::hosted::Reattached { started, go }))
    }

    fn reach(&self, machine: &str) -> Result<(), String> {
        self.tried(machine)
    }
}
