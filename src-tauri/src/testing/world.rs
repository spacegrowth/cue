//! The World: one hub on a private CUE_HOME, driven as the socket drives it, with its terminals, the
//! agents it starts (`FakeLauncher`), its follow-up work and its clock in the test's hands. One World at a time per process (CUE_HOME is
//! process-wide): it holds the database's test lock for its life.

use super::{Agent, Deferred, FakeHosted, FakeLauncher, FakeNet, FakeNotes, FakeTerminal, FakeWindow, Snap};
use crate::clock::fake::Fake;
use crate::hub::ports::{Later, Ports};
use crate::hub::Hub;
use crate::model::ClientMsg;
use crate::server::inbound::{self, Outcome};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// How many jobs one `settle` may run before it's taken for work that keeps handing in more of itself.
const SETTLE_MAX: usize = 1000;

/// What a test drives the hub with from any thread: messages as a socket client sends them.
#[derive(Clone)]
pub struct Client {
    pub hub: Arc<Hub>,
    clock: Fake,
}

impl Client {
    /// `msg` (the wire's JSON) applied as a connection applies its first line. A prompt whose sender the
    /// transcript says is settled at once, from the transcript as the test wrote it.
    pub fn drive(&self, msg: Value) -> Outcome {
        self.drive_from(msg, None)
    }

    /// `msg` from process `peer`, as the socket would say it (`None`: it can't tell).
    pub fn drive_from(&self, msg: Value, peer: Option<i32>) -> Outcome {
        let parsed: ClientMsg = serde_json::from_value(msg.clone()).unwrap_or_else(|e| panic!("not a message Cue takes ({e}): {msg}"));
        match inbound::apply(&self.hub, parsed, peer) {
            Outcome::Settle(p) => {
                let said = inbound::sender(&p);
                inbound::settle(&self.hub, p, said);
                Outcome::Quiet
            }
            o => o,
        }
    }

    /// `msg`, whose connection says one line back: that line.
    #[track_caller]
    pub fn ask(&self, msg: Value) -> Value {
        match self.drive(msg.clone()) {
            Outcome::Say(v) => v,
            _ => panic!("expected one line back for {msg}"),
        }
    }

    /// Send `text` to a live session (the "say something" box); `now`: ⌘↵.
    pub fn send_to(&self, sid: &str, text: &str, now: bool) -> Value {
        self.ask(json!({"type": "send_to", "session_id": sid, "text": text, "now": now}))
    }

    /// Run `f` on a thread of its own that reads this World's clock.
    pub fn spawn<R: Send + 'static>(&self, f: impl FnOnce(Client) -> R + Send + 'static) -> std::thread::JoinHandle<R> {
        let c = self.clone();
        std::thread::spawn(move || {
            c.clock.install();
            f(c)
        })
    }
}

pub struct World {
    client: Client,
    pub terminal: Arc<FakeTerminal>,
    pub launcher: Arc<FakeLauncher>,
    pub hosted: Arc<FakeHosted>,
    /// With `with_machines`: the hub's hosted port, sessions on a machine started there for real.
    pub machines: Option<Arc<super::OnMachines>>,
    pub notes: Arc<FakeNotes>,
    pub window: Arc<FakeWindow>,
    pub net: Arc<FakeNet>,
    later: Arc<Deferred>,
    home: PathBuf,
    /// How long an agent takes to answer, by this World's clock (`agents_think`): 0 unless said.
    thinking_ms: std::cell::Cell<u64>,
    // Dropped last, after `Drop` has put things back: the database's turn.
    _db: std::sync::MutexGuard<'static, ()>,
}

impl World {
    /// A World on a clock that runs ahead of the wall's.
    pub fn new() -> Self {
        Self::with_clock(Fake::default())
    }

    /// A World whose clock starts at `start_ms` and moves only when it's moved: everything it builds comes
    /// out the same each time (the UI fixtures).
    pub fn at(start_ms: u64) -> Self {
        Self::with_clock(Fake::frozen(start_ms))
    }

    /// A World whose sessions on a machine run there for real, through `there` (Cue's own `Hosts`); those on this
    /// Mac are the World's `FakeHosted`, as in any World.
    pub fn with_machines(there: Arc<dyn crate::hosted::Hosted>) -> Self {
        Self::build(Fake::default(), Some(there))
    }

    fn with_clock(clock: Fake) -> Self {
        Self::build(clock, None)
    }

    fn build(clock: Fake, there: Option<Arc<dyn crate::hosted::Hosted>>) -> Self {
        let db = crate::db::test_turn();
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let home = std::env::temp_dir().join(format!("cue-world-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("CUE_HOME", &home);
        crate::db::reset();
        crate::live::set_claude(vec![]);
        clock.install();
        let mut fakes = Fakes::default();
        fakes.machines = there.map(|t| Arc::new(super::OnMachines::new(fakes.hosted.clone(), t)));
        let later = Arc::default();
        let hub = Arc::new(Hub::with_ports(None, fakes.ports(&later)));
        if let Some(m) = &fakes.machines {
            m.bind(&hub);
        }
        fakes.hosted.bind(&hub);
        let Fakes { terminal, launcher, hosted, machines, notes, window, net } = fakes;
        let w = Self { client: Client { hub, clock }, terminal, launcher, hosted, machines, notes, window, net, later, home, thinking_ms: Default::default(), _db: db };
        w.agents_take_what_is_typed();
        w
    }

    /// Cue quit and opened again on the same folder (a restart, or the Mac rebooted): what it saved as it
    /// quit (sessions, their finished-turn cards, Parked, the review queue) is all the new hub has. Its
    /// terminals, launcher, window and Notification Center are the same; the old hub's follow-up work dies with it, and an ask
    /// still open on it is cut off, as the restart cuts its connection.
    pub fn relaunch(&mut self) {
        self.settle();
        self.relaunch_cut();
    }

    /// The same, Cue stopping before follow-up work already due ran (it quit, or the install restarted it, at that
    /// moment): that work is lost.
    pub fn relaunch_cut(&mut self) {
        self.relaunch_hub();
        // As at launch: what cue-host kept running is picked up again.
        self.client.hub.reattach_hosted();
        self.agents_take_what_is_typed();
    }

    /// Cue restarted as it starts for real: what cue-host kept running is picked up on a thread of its own
    /// (startup/mod.rs); returns at once with that thread.
    pub fn relaunch_as_cue_starts(&mut self) -> std::thread::JoinHandle<()> {
        self.relaunch_hub();
        self.client.hub.reattach_hosted_then(|_| {})
    }

    /// A new hub on the same fakes, as a restarted Cue has.
    fn relaunch_hub(&mut self) {
        self.client.hub.save_live();
        let later = Arc::new(Deferred::default());
        // Its hosted sessions' Claudes ended with it.
        crate::hosted::Hosted::close_all(&*self.hosted);
        let fakes = Fakes { terminal: self.terminal.clone(), launcher: self.launcher.clone(), hosted: self.hosted.clone(), machines: self.machines.clone(), notes: self.notes.clone(), window: self.window.clone(), net: self.net.clone() };
        self.client.hub = Arc::new(Hub::with_ports(None, fakes.ports(&later)));
        self.hosted.bind(&self.client.hub);
        if let Some(m) = &self.machines {
            m.cue_restarts();
            m.bind(&self.client.hub);
        }
        self.later = later;
    }

    /// What hosted session `sid` reports, handed to the hub as its session would (hub/hosted.rs).
    pub fn hosted_says(&self, sid: &str, e: crate::hosted::HostedEvent) {
        let origin = self.hub().hosted_origin(sid).unwrap_or_else(|| crate::model::Origin { session_id: sid.into(), harness: "claude".into(), hosted: true, ..Default::default() });
        self.hub().on_hosted(&origin, 0.0, e);
    }

    /// Its agent starts a turn with what's on its way to it, as a host has it happen: its host says each message all
    /// in its input first (#1384: only then does a turn starting settle one), then the agent's turn starts.
    pub fn turn_starts(&self, sid: &str) {
        for text in self.hub().read(|st| st.sessions.all_pending(sid)) {
            self.hosted_says(sid, crate::hosted::HostedEvent::Delivered { text });
        }
        self.hosted_says(sid, crate::hosted::HostedEvent::TurnStarted);
    }

    /// Agents take `ms` to answer from here on: each reply, ask or error an Agent reports comes that long after
    /// what came before it, as a person sees them (the UI fixtures: a card "answered 40s after you", not 0s).
    pub fn agents_think(&self, ms: u64) {
        self.thinking_ms.set(ms);
    }

    /// An agent about to answer: the time it takes passes first.
    pub(super) fn agent_thinks(&self) {
        let ms = self.thinking_ms.get();
        if ms > 0 {
            self.advance(ms);
        }
    }

    /// Typed into a session whose agent takes it, its prompt hook fires: an "active" event, as Claude
    /// Code's UserPromptSubmit sends it (no prompt id: the prompt is yours).
    fn agents_take_what_is_typed(&self) {
        let c = Arc::downgrade(&self.client.hub);
        let clock = self.client.clock.clone();
        self.terminal.on_prompt(move |origin, text| {
            let Some(hub) = c.upgrade() else { return };
            let mut msg = serde_json::to_value(origin).unwrap();
            msg["type"] = json!("event");
            msg["event"] = json!("active");
            msg["message"] = json!(text);
            Client { hub, clock: clock.clone() }.drive(msg);
        });
    }

    pub fn hub(&self) -> &Arc<Hub> {
        &self.client.hub
    }

    pub fn client(&self) -> Client {
        self.client.clone()
    }

    /// The clock this World runs on, for threads it doesn't start itself to read.
    pub fn clock(&self) -> Fake {
        self.client.clock.clone()
    }

    /// This World's own folder (its CUE_HOME).
    pub fn home(&self) -> &std::path::Path {
        &self.home
    }

    /// Settings → Chat → A message to a busy session: when its turn ends (#1868). A message to a working session is
    /// kept in Cue until then, as it always was before; these Worlds test that keeping.
    pub fn keeps_till_turn_end(self) -> Self {
        crate::config::set("send.busy", serde_json::json!("turn")).unwrap();
        self
    }

    /// Session `sid`, a Claude Code session until said otherwise.
    pub fn session(&self, sid: &str) -> Agent<'_> {
        Agent::new(self, sid)
    }

    /// `msg` applied as a connection would, then whatever follow-up work is due now.
    pub fn drive(&self, msg: Value) -> Outcome {
        let o = self.client.drive(msg);
        self.settle();
        o
    }

    /// `msg` from process `peer` (`None`: the socket can't tell), then the follow-up work due now.
    pub fn drive_from(&self, msg: Value, peer: Option<i32>) -> Outcome {
        let o = self.client.drive_from(msg, peer);
        self.settle();
        o
    }

    /// `msg` with its one line back, then the follow-up work due now.
    #[track_caller]
    pub fn ask(&self, msg: Value) -> Value {
        let v = self.client.ask(msg);
        self.settle();
        v
    }

    /// What the window shows, as a client's `list` gets it.
    pub fn snapshot(&self) -> Snap {
        Snap(self.ask(json!({"type": "list"})))
    }

    pub fn send_to(&self, sid: &str, text: &str) -> Value {
        let v = self.client.send_to(sid, text, false);
        self.settle();
        v
    }

    /// ⌘↵: stop its turn if it's working, then send.
    pub fn send_now(&self, sid: &str, text: &str) -> Value {
        let v = self.client.send_to(sid, text, true);
        self.settle();
        v
    }

    /// Reply to card `id` (a finished turn).
    pub fn reply(&self, id: &str, text: &str) -> Value {
        self.ask(json!({"type": "reply", "id": id, "text": text}))
    }

    pub fn interrupt(&self, sid: &str) -> Value {
        self.ask(json!({"type": "interrupt", "session_id": sid}))
    }

    /// Answer card `id` as the window does: `decision` is `{"behavior": …}` and the rest of a Decision.
    pub fn answer(&self, id: &str, decision: Value) -> Value {
        self.ask(json!({"type": "respond", "id": id, "decision": decision}))
    }

    /// Run the follow-up work that's due by the World's clock now, and what that hands in due now too.
    pub fn settle(&self) {
        for _ in 0..SETTLE_MAX {
            let Some(job) = self.later.take_due(crate::clock::now_ms()) else { return };
            job(&self.client.hub);
        }
        panic!("follow-up work keeps handing in more of itself, due at once");
    }

    /// Move the World's clock on by `ms`, running each piece of follow-up work as its time comes.
    pub fn advance(&self, ms: u64) {
        let until = crate::clock::now_ms() + ms;
        while let Some(due) = self.later.next_due().filter(|d| *d <= until) {
            self.client.clock.advance(due.saturating_sub(crate::clock::now_ms()));
            self.settle();
        }
        self.client.clock.advance(until.saturating_sub(crate::clock::now_ms()));
        self.settle();
    }

    /// The Mac asleep for `ms`, and awake again: the time of day went on, and nothing here did.
    pub fn sleep_mac(&self, ms: u64) {
        self.client.clock.sleep_mac(ms);
    }

    /// One tick of the watcher (server::tick), as it runs every second; `usage` as on every tenth.
    pub fn tick(&self, usage: bool) {
        crate::server::tick(&self.client.hub, usage);
        self.settle();
    }

    /// How many pieces of follow-up work wait for their time.
    pub fn waiting_work(&self) -> usize {
        self.later.len()
    }
}

/// What a World stands in for the hub's ports; a relaunched hub gets the same ones.
#[derive(Default)]
struct Fakes {
    terminal: Arc<FakeTerminal>,
    launcher: Arc<FakeLauncher>,
    hosted: Arc<FakeHosted>,
    machines: Option<Arc<super::OnMachines>>,
    notes: Arc<FakeNotes>,
    window: Arc<FakeWindow>,
    net: Arc<FakeNet>,
}

impl Fakes {
    /// The hub's ports: these, and its follow-up work held for the World to run.
    fn ports(&self, later: &Arc<Deferred>) -> Ports {
        let hosted: Arc<dyn crate::hosted::Hosted> = match &self.machines {
            Some(m) => m.clone(),
            None => self.hosted.clone(),
        };
        Ports { keys: self.terminal.clone(), launcher: self.launcher.clone(), hosted, notes: self.notes.clone(), window: self.window.clone(), net: self.net.clone(), later: Later::Deferred(later.clone()) }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        Fake::uninstall();
        crate::db::reset();
        crate::live::set_claude(vec![]);
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&self.home);
    }
}
