//! A Linux machine for tests, for real: a Docker container from the tests/machines image (scripts/test-machines.sh
//! builds it), reached with real ssh through `docker exec … nc` (no port opened), added to Cue as a machine. Or, with
//! `CUE_DESK_E2E_MACHINE=<ssh alias>`, a machine you already reach over ssh, used as it is (never a container).
//!
//! `OnMachines` is the hub's hosted port for a World that runs sessions there for real: a session on a machine goes to
//! Cue's real `Hosts` (cue-host put there by Cue, the agent run under it), one on this Mac to the World's `FakeHosted`.

use super::{FakeClaude, FakeHosted, FakeSsh};
use crate::hosted::{Answer, Hosted, Reattached, Report, Spec, Started};
use crate::machines;
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The platforms the image was built for ("linux/arm64 linux/amd64"), from CUE_TEST_MACHINES.
pub fn platforms() -> Vec<String> {
    let set = std::env::var("CUE_TEST_MACHINES").expect("run these with the script that builds the machine image and cue-host for Linux (CUE_TEST_MACHINES)");
    set.split_whitespace().map(str::to_string).collect()
}

pub fn docker(args: &[&str]) -> String {
    let out = Command::new("docker").args(args).output().expect("docker");
    assert!(out.status.success(), "docker {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A key of the test's own for the container's user (never yours), in `dir` (the FakeSsh's folder: it goes with it).
fn key(dir: &std::path::Path) -> (PathBuf, String) {
    let path = dir.join("id");
    let ok = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(&path).status().unwrap();
    assert!(ok.success());
    let public = std::fs::read_to_string(path.with_extension("pub")).unwrap().trim().to_string();
    (path, public)
}

/// The label on every container the tests start (`cue.desk-e2e=<pid>`), so leftovers can be found and removed.
pub const LABEL: &str = "cue.desk-e2e";

/// No container of this run's still up (one at a time: each is a machine's worth of processes), and none left by a
/// run that's gone (its process ended without removing it).
fn one_container_at_a_time() {
    let rows = docker(&["ps", "-a", "--filter", &format!("label={LABEL}"), "--format", &format!("{{{{.ID}}}} {{{{.Label \"{LABEL}\"}}}}")]);
    for row in rows.lines() {
        let mut w = row.split_whitespace();
        let (Some(id), Some(pid)) = (w.next(), w.next()) else { continue };
        assert_ne!(pid, std::process::id().to_string(), "a container of this run ({id}) is still up: one machine at a time");
        let alive = Command::new("kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if !alive {
            let _ = Command::new("docker").args(["rm", "-f", id]).output();
        }
    }
}

/// A container started with `docker <args>` whose sshd answers (its "SSH-" greeting) within 30 seconds: its id. Else
/// why not, the container removed.
fn start_container(args: &[&str]) -> Result<String, String> {
    let out = Command::new("docker").args(args).output().map_err(|e| format!("docker: {e}"))?;
    if !out.status.success() {
        return Err(format!("docker run: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let end = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let greeting = Command::new("docker").args(["exec", &id, "sh", "-c", "nc -w 2 127.0.0.1 22 </dev/null"]).output();
        if greeting.is_ok_and(|g| String::from_utf8_lossy(&g.stdout).starts_with("SSH-")) {
            return Ok(id);
        }
        if std::time::Instant::now() >= end {
            let _ = Command::new("docker").args(["rm", "-f", &id]).output();
            return Err(format!("sshd in container {id} never answered in 30 seconds"));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// `start` tried, and once more when it fails (a container that sometimes starts slowly or not at all): what it
/// started. Failing twice panics with both reasons.
fn started_once_more<T>(mut start: impl FnMut() -> Result<T, String>) -> T {
    match start() {
        Ok(v) => v,
        Err(first) => {
            eprintln!("desk e2e: the test machine didn't start ({first}); trying once more");
            start().unwrap_or_else(|again| panic!("the test machine didn't start, twice: {first}; then: {again}"))
        }
    }
}

/// A Linux machine added to Cue (in the caller's World) and reached through real ssh.
pub struct DockerMachine {
    /// The container ("" for a machine of your own).
    pub id: String,
    pub alias: String,
    /// The ssh config the test reaches it with (empty for a machine of your own: your config).
    pub config: PathBuf,
    /// Its name in Cue.
    pub name: String,
    /// The folder of the test's own shared ssh connections to it (`<dir>/%C`): Cue's ssh there is made to use it
    /// instead of ~/.ssh/cue-%C, where the real app keeps its own, so ending or killing these never touches the app's.
    /// Every ssh process of the test's has it on its command line.
    pub control: String,
    /// On a machine of your own: the scratch home folder everything the test runs there uses (empty: a container).
    pub home: String,
}

impl DockerMachine {
    /// A fresh container of `platform`; every ssh Cue runs goes through `ssh` (made after the World).
    pub fn start(platform: &str, ssh: &FakeSsh) -> DockerMachine {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (key, public) = key(ssh.dir());
        let control = control_dir(n);
        let tag = format!("cue-test-machine:{}", platform.trim_start_matches("linux/"));
        let label = format!("{LABEL}={}", std::process::id());
        one_container_at_a_time();
        let id = started_once_more(|| start_container(&["run", "-d", "--rm", "--label", &label, "--platform", platform, "-e", &format!("AUTHORIZED_KEY={public}"), &tag]));
        let alias = format!("cue-docker-{}-{n}", std::process::id());
        let config = ssh.dir().join("config");
        // Reached through `docker exec` (nc to the container's own sshd), not a published port: no network between
        // this Mac and the container is needed, and none is opened.
        let docker_bin = String::from_utf8_lossy(&Command::new("/bin/sh").args(["-c", "command -v docker"]).output().unwrap().stdout).trim().to_string();
        std::fs::write(&config, format!("Host {alias}\n  User dev\n  ProxyCommand {docker_bin} exec -i {id} nc 127.0.0.1 22\n  IdentityFile {}\n  IdentitiesOnly yes\n  StrictHostKeyChecking no\n  UserKnownHostsFile /dev/null\n  LogLevel ERROR\n", key.display())).unwrap();
        ssh.through(&shim(Some(&config), &control));
        Self::added(id, alias, config, control)
    }

    /// `alias`, a machine reached with your own ssh config. Everything the test does there runs with a scratch home
    /// folder of its own (`scratch_home`), so your home there (Claude Code's settings, ~/.cue, the cue-host and
    /// sessions you run there) is never read or changed; that folder, and what ran from it, goes at the end.
    pub fn existing(alias: &str, ssh: &FakeSsh) -> DockerMachine {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);
        let control = control_dir(N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        let home = scratch_home(alias);
        // A new scratch home each test, on the same machine name: what Cue kept about it in this process (its
        // environment file and cue-host are there) went with the last one's, so it's asked again, as when the real
        // app reaches a machine again.
        crate::machines::forget(alias);
        crate::hosted::forget_machine_hosts();
        ssh.through(&shim_with_home(None, &control, alias, &home));
        let mut m = Self::added(String::new(), alias.to_string(), PathBuf::new(), control);
        m.home = home;
        m
    }

    /// The machine the run asks for: `CUE_DESK_E2E_MACHINE`'s, else a container of the first platform built.
    pub fn for_run(ssh: &FakeSsh) -> DockerMachine {
        match std::env::var("CUE_DESK_E2E_MACHINE").ok().filter(|a| !a.is_empty()) {
            Some(alias) => Self::existing(&alias, ssh),
            None => Self::start(&platforms()[0], ssh),
        }
    }

    fn added(id: String, alias: String, config: PathBuf, control: String) -> DockerMachine {
        let m = machines::add(&alias, "").unwrap();
        let b = DockerMachine { id, alias, config, name: m.name, control, home: String::new() };
        let end = std::time::Instant::now() + Duration::from_secs(30);
        while machines::run(&b.alias, "true").is_err() {
            assert!(std::time::Instant::now() < end, "sshd on {} never answered", b.alias);
            std::thread::sleep(Duration::from_millis(300));
        }
        b
    }

    /// Whether it's a container of the test's (things only root can do there are allowed).
    pub fn is_container(&self) -> bool {
        !self.id.is_empty()
    }

    pub fn run(&self, script: &str) -> String {
        machines::run(&self.alias, script).unwrap_or_else(|e| panic!("{script}: {e}"))
    }

    pub fn run_with_input(&self, script: &str, input: &str) -> String {
        machines::run_with_input(&self.alias, script, input).unwrap_or_else(|e| panic!("{script}: {e}"))
    }

    /// `fake` as `claude` on the machine's PATH (~/bin); what it hears kept in a folder there (`per_run`: one per run
    /// of it, `<dir>/<pid>`): the folder.
    pub fn place_agent(&self, fake: &FakeClaude, per_run: bool) -> String {
        self.place_agent_in("$HOME", fake, per_run)
    }

    /// `place_agent` under `root` there (a path a shell there expands): `<root>/bin/claude`, its folder in `<root>`.
    pub fn place_agent_in(&self, root: &str, fake: &FakeClaude, per_run: bool) -> String {
        let dir = format!("{root}/fake-{}", fake.dir().file_name().unwrap().to_string_lossy());
        let dir = self.run(&format!("echo \"{dir}\"")).trim().to_string();
        let script = fake.script();
        let set = if per_run { format!("DIR={}/$$; mkdir -p \"$DIR\"", machines::shq(&dir)) } else { format!("DIR={}", machines::shq(&dir)) };
        let script = script.lines().map(|l| if l.starts_with("DIR=") { set.clone() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
        // Written beside it and renamed into place: a stand-in still running reads its own script as it goes, and one
        // rewritten in place under it would run the new one's lines from where it was.
        self.run_with_input(&format!("mkdir -p \"{root}/bin\" {d} && cat >\"{root}/bin/claude.new\" && chmod 755 \"{root}/bin/claude.new\" && mv -f \"{root}/bin/claude.new\" \"{root}/bin/claude\"", d = machines::shq(&dir)), &script);
        dir
    }

    /// The shared SSH connection to it ended, every session over it with it (as a network drop would).
    pub fn drop_connection(&self) {
        let mut c = Command::new("/usr/bin/ssh");
        if !self.config.as_os_str().is_empty() {
            c.arg("-F").arg(&self.config);
        }
        let _ = c.arg("-o").arg(format!("ControlPath={}/%C", self.control)).args(["-O", "exit", &self.alias]).output();
    }

    /// Something run in the container as root (what the machine does on its own).
    pub fn exec(&self, cmd: &str) -> String {
        assert!(self.is_container(), "only in a container of the test's: {cmd}");
        docker(&["exec", &self.id, "sh", "-c", cmd])
    }
}

impl Drop for DockerMachine {
    fn drop(&mut self) {
        self.drop_connection();
        if self.is_container() {
            let _ = Command::new("docker").args(["rm", "-f", &self.id]).output();
        }
        if !self.home.is_empty() {
            // The cue-host Cue started from the scratch home (its own host.pid there), and what runs under it, stopped
            // by exact pid; never anything found by name. Then the folder.
            let h = machines::shq(&self.home);
            let script = format!("for f in {h}/.cue/host/*/host.pid; do [ -f \"$f\" ] || continue; p=$(cat \"$f\"); case \"$p\" in ''|*[!0-9]*) continue ;; esac; for c in $(ps -o pid= --ppid \"$p\"); do kill \"$c\" 2>/dev/null; done; kill \"$p\" 2>/dev/null; done; sleep 1; rm -rf {h}");
            let _ = Command::new("/usr/bin/ssh").args(["-o", "BatchMode=yes", "-o", "ControlPath=none", &self.alias, &script]).output();
        }
        let _ = std::fs::remove_dir_all(&self.control);
    }
}

/// A short folder of the test's own for its shared ssh connections (a socket's path has to be short: macOS caps it
/// near 104 characters, and `%C` is 40 of them).
fn control_dir(n: u32) -> String {
    let dir = format!("/tmp/ce-{}-{n}", std::process::id());
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

/// The ssh every ssh Cue runs goes through: the system's, with `config` (the test's own, for a container) and its
/// shared connection in `control`, never ~/.ssh/cue-%C (the real app's): the ControlPath Cue gives is replaced, and
/// one goes first in any case (ssh takes an option's first value).
fn shim(config: Option<&std::path::Path>, control: &str) -> String {
    let path = machines::shq(&format!("ControlPath={control}/%C"));
    let config = config.map(|c| format!("-F {} ", machines::shq(&c.to_string_lossy()))).unwrap_or_default();
    format!("#!/bin/sh\nfor a do shift; case \"$a\" in ControlPath=*) a={path} ;; esac; set -- \"$@\" \"$a\"; done\nexec /usr/bin/ssh {config}-o {path} \"$@\"\n")
}

/// A scratch home folder on `alias` (your own machine) for this run: private, with a login profile that keeps the
/// machine's own PATH (so `claude`, git and node are found) with the folder's own bin first. Made over a plain ssh
/// connection of its own, never the real app's shared one.
fn scratch_home(alias: &str) -> String {
    let home = format!("/tmp/cue-e2e-h-{}", std::process::id());
    let h = machines::shq(&home);
    let script = format!(
        "rm -rf {h} && mkdir -m 700 {h} && p=$(bash -lc 'printf %s \"$PATH\"') && printf 'export PATH=\"$HOME/bin:%s\"\\n' \"$p\" > {h}/.profile && cp {h}/.profile {h}/.bashrc && echo ok"
    );
    let out = Command::new("/usr/bin/ssh").args(["-o", "BatchMode=yes", "-o", "ControlPath=none", alias, &script]).output().expect("ssh");
    assert!(String::from_utf8_lossy(&out.stdout).contains("ok"), "couldn't make the scratch home {home} on {alias}: {}", String::from_utf8_lossy(&out.stderr));
    home
}

/// `shim`, and every command it runs on `alias` runs with HOME set to `home` (in its folder): the words after the
/// machine's name are the command, and ssh joins them, so one word put before them sets it.
fn shim_with_home(config: Option<&std::path::Path>, control: &str, alias: &str, home: &str) -> String {
    let path = machines::shq(&format!("ControlPath={control}/%C"));
    let config = config.map(|c| format!("-F {} ", machines::shq(&c.to_string_lossy()))).unwrap_or_default();
    let pre = machines::shq(&format!("HOME={}; export HOME; cd \"$HOME\" &&", machines::shq(home)));
    format!(
        "#!/bin/sh\nseen=\nfor a do shift; case \"$a\" in ControlPath=*) a={path} ;; esac\n  if [ -z \"$seen\" ] && [ \"$a\" = {alias} ]; then seen=1; set -- \"$@\" \"$a\"; continue; fi\n  if [ \"$seen\" = 1 ]; then seen=2; set -- \"$@\" {pre}; fi\n  set -- \"$@\" \"$a\"; done\nexec /usr/bin/ssh {config}-o {path} \"$@\"\n",
        alias = machines::shq(alias)
    )
}

/// Cue's real hosts with what they read kept in a short folder of the test's own (a socket's path has to be short),
/// and no host of their own on this Mac.
pub struct HostsDir(pub PathBuf);

impl HostsDir {
    pub fn new() -> HostsDir {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = PathBuf::from(format!("/tmp/cm-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        HostsDir(root)
    }

    pub fn hosts(&self) -> crate::hosted::Hosts {
        crate::hosted::Hosts::new(self.0.clone(), self.0.join("b-none"), vec![], self.0.join("seen"))
    }
}

impl Default for HostsDir {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for HostsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One start on a machine: the session, the machine, its folder there, the permissions Cue gave it.
#[derive(Clone, Debug)]
pub struct MachineLaunch {
    pub session_id: String,
    pub machine: String,
    pub cwd: String,
}

/// The hosted port: sessions on a machine through `there` (Cue's real Hosts), the rest through `here`.
pub struct OnMachines {
    here: Arc<FakeHosted>,
    there: Arc<dyn Hosted>,
    on: Mutex<HashSet<String>>,
    launched: Mutex<Vec<MachineLaunch>>,
    /// The World's hub, what a session there says goes to (`bind`).
    hub: Mutex<Option<std::sync::Weak<crate::hub::Hub>>>,
}

impl OnMachines {
    pub fn new(here: Arc<FakeHosted>, there: Arc<dyn Hosted>) -> OnMachines {
        OnMachines { here, there, on: Mutex::default(), launched: Mutex::default(), hub: Mutex::default() }
    }

    /// What sessions there say goes to `hub` from now on. The hub's own report reaches the hub through the app (a
    /// World has none), so without this every line a session there says (its replies, asks, turn's end) is dropped.
    pub fn bind(&self, hub: &Arc<crate::hub::Hub>) {
        *crate::locking::lock(&self.hub, "machines' hub") = Some(Arc::downgrade(hub));
    }

    /// A report for a session there: into the bound hub, as the app's hub takes them (`Hub::on_hosted`).
    fn report(&self, spec: &Spec) -> Report {
        let hub = crate::locking::lock(&self.hub, "machines' hub").clone();
        let origin = crate::model::Origin { session_id: spec.start.session_id().to_string(), harness: "claude".into(), hosted: true, machine: spec.machine.clone(), cwd: spec.cwd.to_string_lossy().into_owned(), ..Default::default() };
        Box::new(move |id, e| {
            if let Some(h) = hub.as_ref().and_then(std::sync::Weak::upgrade) {
                h.on_hosted(&crate::model::Origin { session_id: id.to_string(), ..origin.clone() }, 0.0, e);
            }
        })
    }

    /// Every start on a machine, in order.
    pub fn launched(&self) -> Vec<MachineLaunch> {
        crate::locking::lock(&self.launched, "machine launches").clone()
    }

    fn port(&self, sid: &str) -> &dyn Hosted {
        if crate::locking::lock(&self.on, "sessions on machines").contains(sid) {
            &*self.there
        } else {
            &*self.here
        }
    }
}

impl Hosted for OnMachines {
    fn start(&self, spec: &Spec, report: Report) -> Result<Started, String> {
        if spec.machine.is_empty() {
            return self.here.start(spec, report);
        }
        let report = self.report(spec);
        let sid = spec.start.session_id().to_string();
        crate::locking::lock(&self.on, "sessions on machines").insert(sid.clone());
        let launch = MachineLaunch { session_id: sid, machine: spec.machine.clone(), cwd: spec.cwd.to_string_lossy().into_owned() };
        crate::locking::lock(&self.launched, "machine launches").push(launch);
        self.there.start(spec, report)
    }
    fn send(&self, session_id: &str, text: &str) -> Result<(), String> {
        self.port(session_id).send(session_id, text)
    }
    fn send_with_model(&self, session_id: &str, text: &str, model: &str) -> Result<(), String> {
        self.port(session_id).send_with_model(session_id, text, model)
    }
    fn send_marked(&self, session_id: &str, text: &str, id: &str) -> Result<bool, String> {
        self.port(session_id).send_marked(session_id, text, id)
    }
    fn compact_overdue(&self, session_id: &str) -> Result<(), String> {
        self.port(session_id).compact_overdue(session_id)
    }
    fn send_with_images(&self, session_id: &str, text: &str, images: &[crate::hosted::Image], model: Option<&str>) -> Result<(), String> {
        self.port(session_id).send_with_images(session_id, text, images, model)
    }
    fn answer(&self, session_id: &str, request_id: &str, answer: &Answer) -> Result<(), String> {
        self.port(session_id).answer(session_id, request_id, answer)
    }
    fn interrupt(&self, session_id: &str) -> Result<(), String> {
        self.port(session_id).interrupt(session_id)
    }
    fn control(&self, session_id: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
        self.port(session_id).control(session_id, body)
    }
    fn ask_reading(&self, session_id: &str) -> Result<crate::hosted::Answers, String> {
        self.port(session_id).ask_reading(session_id)
    }
    fn connected(&self, session_id: &str) -> bool {
        self.port(session_id).connected(session_id)
    }
    fn close(&self, session_id: &str) {
        self.port(session_id).close(session_id)
    }
    fn running(&self, session_id: &str) -> bool {
        self.port(session_id).running(session_id)
    }
    fn close_all(&self) {
        self.here.close_all();
        self.there.close_all();
    }
    fn end_left(&self, pids: &[i32]) {
        self.here.end_left(pids)
    }
    fn in_cue(&self) -> Vec<String> {
        let mut v = self.here.in_cue();
        v.extend(self.there.in_cue());
        v
    }
    fn reattach(&self, spec: &Spec, report: Report) -> Option<Reattached> {
        if spec.machine.is_empty() {
            self.here.reattach(spec, report)
        } else {
            crate::locking::lock(&self.on, "sessions on machines").insert(spec.start.session_id().to_string());
            let _ = report;
            self.there.reattach(spec, self.report(spec))
        }
    }
    fn settled(&self) {
        self.here.settled();
        self.there.settled();
    }
    fn host_status(&self) -> serde_json::Value {
        self.there.host_status()
    }
}

#[cfg(test)]
mod tests {
    use super::started_once_more;

    #[test]
    fn a_machine_that_fails_to_start_once_is_started_once_more() {
        let mut tries = 0;
        let got = started_once_more(|| {
            tries += 1;
            if tries == 1 { Err("sshd never answered".to_string()) } else { Ok(tries) }
        });
        assert_eq!(got, 2);
    }

    #[test]
    #[should_panic(expected = "didn't start, twice: first; then: second")]
    fn a_machine_that_fails_to_start_twice_fails_with_both_reasons() {
        let mut why = vec!["second", "first"];
        let _: u32 = started_once_more(|| Err(why.pop().unwrap().to_string()));
    }
}
