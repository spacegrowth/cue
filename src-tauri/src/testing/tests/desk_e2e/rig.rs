//! The rig the Desk's end-to-end checks run on (#1247): the machine, the World, what a run leaves as it found it.

use super::super::desk_commit::{ends, item};
use super::super::team::{git, lead, main_repo};
use crate::hosted::HostedEvent;
use crate::testing::{DockerMachine, FakeClaude, FakeSsh, HostsDir, World};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The machine's own Claude Code settings: no allow list; `mode`, when given, as its default permission mode.
pub(super) fn user_settings(mode: Option<&str>) -> String {
    match mode {
        Some(m) => json!({ "permissions": { "defaultMode": m } }).to_string(),
        None => json!({}).to_string(),
    }
}

/// A Desk's project: its checkout here (and bare remote), its lead, a session of it here (cue-teams), and its clone
/// on the machine.
pub(super) struct Proj {
    pub(super) dir: PathBuf,
    pub(super) project: String,
    pub(super) lead: String,
    pub(super) teams: String,
    pub(super) there: String,
}

/// What a run changes on the machine, put back as it was when the test ends (also on a panic): its
/// ~/.claude/settings.json and ~/.cue/env.sh (copies kept in the run's folder), Claude Code's trust and transcripts of
/// the run's folders, and the run's folder, `~/cue-e2e-<pid>`, where everything else of the run is.
pub(super) struct Leave {
    pub(super) alias: String,
    pub(super) root: String,
    /// `root` with every link resolved (`pwd -P`), as Claude Code keys the folders it trusts (`Rig::trust`).
    pub(super) real_root: String,
}

impl Leave {
    /// Keep what the run changes, then make the run's changes: `settings` as the user's Claude Code settings, and
    /// env.sh (Cue's copy of your environment there) putting the run's `bin` first on PATH and reading its `env`.
    pub(super) fn arm(m: &DockerMachine, root: &str, settings: &str) {
        let q = crate::machines::shq;
        m.run_with_input(
            &format!(
                r#"r={r}; mkdir -p "$r/bin" "$r/code" ~/.claude ~/.cue
if [ -f ~/.claude/settings.json ]; then cp ~/.claude/settings.json "$r/settings.json.kept"; else : > "$r/settings.json.none"; fi
if [ -f ~/.cue/env.sh ]; then cp ~/.cue/env.sh "$r/env.sh.kept"; else : > "$r/env.sh.none"; fi
cat > ~/.claude/settings.json
printf '\nexport PATH="%s/bin:$PATH"\n[ -r "%s/env" ] && . "%s/env"\ntrue\n' "$r" "$r" "$r" >> ~/.cue/env.sh"#,
                r = q(root)
            ),
            settings,
        );
    }
}

/// Claude Code's own settings file on machine `alias` (~/.claude.json, where it keeps which folders it trusts), changed
/// by `edit`: read, edited, written back whole. Err when it's there but not JSON (left as it is).
pub(super) fn edit_claude_json(alias: &str, edit: impl FnOnce(&mut Value)) -> Result<(), String> {
    const FILE: &str = r#"f="${CLAUDE_CONFIG_DIR:-$HOME}/.claude.json"; g=$(readlink -f "$f" 2>/dev/null) && [ -n "$g" ] && f="$g";"#;
    let text = crate::machines::run(alias, &format!("{FILE} cat \"$f\" 2>/dev/null; true"))?;
    let mut c: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(&text).map_err(|e| format!("~/.claude.json there isn't JSON: {e}"))? };
    let before = c.clone();
    edit(&mut c);
    if c == before {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?;
    crate::machines::run_with_input(alias, &format!("{FILE} umask 077; t=\"$f.e2e.$$\"; cat > \"$t\" && mv -f \"$t\" \"$f\""), &text).map(|_| ())
}

impl Drop for Leave {
    fn drop(&mut self) {
        // Claude Code's trust of the run's folders (`Rig::trust`, and any it noted itself) taken out again.
        let roots = [self.root.clone(), self.real_root.clone()];
        let forgot = edit_claude_json(&self.alias, |c| {
            if let Some(projects) = c.get_mut("projects").and_then(Value::as_object_mut) {
                projects.retain(|k, _| !roots.iter().any(|root| k == root || k.starts_with(&format!("{root}/"))));
            }
        });
        if let Err(e) = forgot {
            eprintln!("desk_e2e: couldn't take the run's folders out of ~/.claude.json on {} ({e})", self.alias);
        }
        let script = format!(
            r#"r={r}; [ -d "$r" ] || exit 0
if [ -f "$r/settings.json.kept" ]; then cp "$r/settings.json.kept" ~/.claude/settings.json; elif [ -f "$r/settings.json.none" ]; then rm -f ~/.claude/settings.json; fi
if [ -f "$r/env.sh.kept" ]; then cp "$r/env.sh.kept" ~/.cue/env.sh; elif [ -f "$r/env.sh.none" ]; then rm -f ~/.cue/env.sh; fi
rm -rf ~/.claude/projects/*{name}* "$r""#,
            r = crate::machines::shq(&self.root),
            name = self.root.rsplit('/').next().unwrap_or("cue-e2e-none")
        );
        if let Err(e) = crate::machines::run(&self.alias, &script) {
            eprintln!("desk_e2e: couldn't put {} back as it was ({e}): its ~/cue-e2e-* folder holds the copies", self.alias);
        }
    }
}

/// The rig: the machine, the ssh Cue reaches it with, the World. Dropped in that order, after the machine is put
/// back as found (`Leave`) and every process the run started for it is stopped.
pub(super) struct Rig {
    pub(super) leave: Option<Leave>,
    pub(super) m: DockerMachine,
    pub(super) _ssh: FakeSsh,
    pub(super) w: World,
    pub(super) _hosts: HostsDir,
    /// The run's folder there (`~/cue-e2e-<pid>`): clones, the stand-in agent and what it hears, all in it.
    pub(super) root: String,
}

impl Rig {
    /// A fresh machine whose ~/.claude/settings.json is `settings`, with git and a stand-in agent that takes what it's
    /// sent and does nothing more (a test places its own when it matters). On a machine of your own
    /// (CUE_DESK_E2E_MACHINE) nothing outside ~/cue-e2e-<pid> is changed but what `Leave` puts back.
    pub(super) fn new(settings: &str) -> Rig {
        let hosts = HostsDir::new();
        let w = World::with_machines(Arc::new(hosts.hosts()));
        let ssh = FakeSsh::new();
        let m = DockerMachine::for_run(&ssh);
        let home_there = m.run("echo \"$HOME\"").trim().to_string();
        let root = format!("{home_there}/cue-e2e-{}", std::process::id());
        // Armed before anything is changed there: a panic from here on still puts it back.
        let mut leave = Leave { alias: m.alias.clone(), root: root.clone(), real_root: root.clone() };
        assert!(m.run("command -v git; true").contains("git"), "rig: no git on the machine (an image made from an older tests/machines/setup.sh? its tag is shared by every checkout)");
        Leave::arm(&m, &root, settings);
        leave.real_root = m.run(&format!("cd {} && pwd -P", crate::machines::shq(&root))).trim().to_string();
        let r = Rig { leave: Some(leave), m, _ssh: ssh, w, _hosts: hosts, root };
        r.agent(&FakeClaude::new().say_init().take());
        r
    }

    /// The machine's ~/.claude/settings.json is `settings` from now on.
    pub(super) fn settings(&self, settings: &str) {
        self.m.run_with_input("cat > ~/.claude/settings.json", settings);
    }

    /// `fake` as the machine's `claude` from now on: its folder there (one folder per run under it).
    pub(super) fn agent(&self, fake: &FakeClaude) -> String {
        self.m.place_agent_in(&self.root, fake, true)
    }

    /// Every line Cue wrote to the agents there, raw.
    pub(super) fn heard_there(&self, dir: &str) -> String {
        self.m.run(&format!("cat {dir}/*/input 2>/dev/null; true"))
    }

    /// A file each run of the agent there left (`asked`, `mode`, `args`), all runs'.
    pub(super) fn left_there(&self, dir: &str, file: &str) -> String {
        self.m.run(&format!("cat {dir}/*/{file} 2>/dev/null; true"))
    }

    /// Wait (for real) up to `secs` for `ok`, the hub's follow-up work run as it comes due; whether it came true.
    pub(super) fn wait(&self, secs: u64, mut ok: impl FnMut(&World) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            self.w.settle();
            if ok(&self.w) {
                return true;
            }
            if Instant::now() > end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    /// The project as every Desk test has it (a checkout here with a bare remote, cue-teams a member, a lead) and its
    /// clone on the machine at ~/code/app, its remote the same address.
    pub(super) fn desk(&self) -> Proj {
        let w = &self.w;
        let dir = main_repo(w);
        let teams = lead(w, "hello");
        ends(w, &teams, "Hi.");
        let project = w.snapshot().session(&teams)["project"].as_str().unwrap().to_string();
        w.hub().desk_set_member(&project, &teams, true).unwrap();
        let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
        let lead_sid = r["sid"].as_str().unwrap().to_string();
        w.hosted_says(&lead_sid, HostedEvent::Taken { text: "hello".into() });
        ends(w, &lead_sid, "I run the Desk now.");
        let (bare, _) = super::super::desk_remote::with_remote(&dir);
        let there = self.clone_there(&dir, &bare, "app");
        w.advance(1000);
        Proj { dir, project, lead: lead_sid, teams, there }
    }

    /// `dir`'s history cloned on the machine at ~/code/<name> (sent as a bundle over ssh), its remote `bare`'s address.
    pub(super) fn clone_there(&self, dir: &Path, bare: &Path, name: &str) -> String {
        let bundle = self.w.home().join(format!("{name}.bundle"));
        git(dir, &["bundle", "create", "-q", &bundle.to_string_lossy(), "--all"]);
        let b64 = std::process::Command::new("base64").arg("-i").arg(&bundle).output().unwrap().stdout;
        let there = format!("{}/code/{name}", self.root);
        let q = crate::machines::shq;
        let b = q(&format!("{}/{name}.bundle", self.root));
        self.m.run_with_input(
            &format!("base64 -d > {b} && rm -rf {t} && git clone -q -b main {b} {t} && git -C {t} remote set-url origin {o} && git -C {t} config user.email t@example.com && git -C {t} config user.name T", t = q(&there), o = q(&bare.to_string_lossy())),
            &String::from_utf8(b64).unwrap(),
        );
        self.trust(&there);
        there
    }

    /// You trust `there` on the machine: for hosting (Cue's + New trust, answered once), and Claude Code there trusts it
    /// (Trust on Cue's "Trust this folder on <machine>?" card, hub/machine_trust.rs, answered once). Without the second,
    /// Cue asks that on a card in the first session there, and its Desk item waits on you (needs_you) until answered.
    pub(super) fn trust(&self, there: &str) {
        let real = self.m.run(&format!("cd {} && pwd -P", crate::machines::shq(there))).trim().to_string();
        edit_claude_json(&self.m.alias, |c| {
            if !c["projects"].is_object() {
                c["projects"] = json!({});
            }
            if !c["projects"][&real].is_object() {
                c["projects"][&real] = json!({});
            }
            c["projects"][&real]["hasTrustDialogAccepted"] = json!(true);
        })
        .unwrap_or_else(|e| panic!("rig: couldn't mark {real} trusted for Claude Code there: {e}"));
        let key = format!("{}:{there}", self.m.name);
        crate::config::update_with("hosted.trusted", |c| {
            let mut all: Vec<String> = c.pointer("/hosted/trusted").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            all.push(key);
            Ok((Some(json!(all)), ()))
        })
        .unwrap();
    }

    /// The lead's turn ends saying `text`; a second passes.
    pub(super) fn lead_says(&self, p: &Proj, text: &str) {
        ends(&self.w, &p.lead, text);
        self.w.advance(1000);
    }

    /// A new item routed to a new session on the machine, in its clone there: its id, once a session there holds it.
    pub(super) fn route_there(&self, p: &Proj, title: &str, done_when: &str) -> String {
        self.lead_says(p, &format!("ITEM: bug | {title} | you'll see: it fixed | done when: {done_when}\nROUTE: #new -> new | on: {} | in: {} | why: the machine has room", self.m.name, p.there));
        let id = item(&self.w, &p.project, title)["id"].as_str().unwrap().to_string();
        let started = self.wait(60, |w| {
            let it = item(w, &p.project, title);
            it["holder"]["sid"].as_str().is_some() && self.launched_there().iter().any(|l| Some(l.session_id.as_str()) == it["holder"]["sid"].as_str())
        });
        assert!(started, "rig: #{id} never started on the machine: {}", item(&self.w, &p.project, title));
        id
    }

    pub(super) fn launched_there(&self) -> Vec<crate::testing::docker_machine::MachineLaunch> {
        self.w.machines.as_ref().unwrap().launched()
    }

    /// A second session of the project here, on the Desk.
    pub(super) fn mate(&self, p: &Proj, name: &str) -> String {
        let opts = crate::hub::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
        let r = crate::hub::start_session_with(self.w.hub(), "claude", &p.dir.to_string_lossy(), "hello", name, &opts).unwrap();
        let sid = r["session_id"].as_str().unwrap().to_string();
        self.w.hosted_says(&sid, HostedEvent::Taken { text: "hello".into() });
        ends(&self.w, &sid, "Hi.");
        self.w.hub().desk_set_member(&p.project, &sid, true).unwrap();
        sid
    }

    /// What Cue sent session `sid` here.
    pub(super) fn sent_here(&self, sid: &str) -> Vec<String> {
        self.w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
    }

    /// Run the Desk's queue and clock on for `secs` seconds of the World's time.
    pub(super) fn run_on(&self, secs: u64) {
        for _ in 0..secs {
            self.w.hub().desk_queue_tick();
            self.w.tick(false);
            self.w.advance(1000);
        }
    }
}

impl Drop for Rig {
    /// Its sessions there closed, and any process it started for the machine still about (an ssh, the `docker exec`
    /// behind it, a tail) stopped by its exact pid. Only the rig's own: every ssh of the test's names its own
    /// connection folder (`DockerMachine::control`), every `docker exec` its container; an ssh of yours or the real
    /// app's to the same machine names neither.
    fn drop(&mut self) {
        if let Some(on) = &self.w.machines {
            crate::hosted::Hosted::close_all(&**on);
        }
        drop(self.leave.take());
        end_processes(&self.m);
    }
}

/// Every process of this run's still about that it started for machine `m`, stopped by its exact pid (`Rig`'s Drop).
pub(in super::super) fn end_processes(m: &DockerMachine) {
    let me = std::process::id().to_string();
    let ps = std::process::Command::new("ps").args(["-A", "-o", "pid=,command="]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    for line in ps.lines() {
        let (pid, command) = line.trim().split_once(' ').unwrap_or(("", ""));
        let ours = command.contains(&m.control) || (m.is_container() && command.contains(&m.id));
        if ours && pid != me && !pid.is_empty() && !command.contains(" rm -f ") {
            let _ = std::process::Command::new("kill").arg(pid).output();
        }
    }
}

// ---- #1238 (fixed) ------------------------------------------------------------------------------------------------

/// A Desk for a new folder `name` here (a repository with a bare remote; `cue_source`: it holds this Cue's source).
pub(super) fn named_desk(r: &Rig, name: &str, cue_source: bool) -> Proj {
    let dir = r.w.home().join(name);
    std::fs::create_dir_all(dir.join("src-tauri")).unwrap();
    let conf = if cue_source { r#"{ "identifier": "dev.spacegrowth.cue" }"# } else { r#"{ "identifier": "com.example.shop" }"# };
    std::fs::write(dir.join("src-tauri/tauri.conf.json"), conf).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@example.com"]);
    git(&dir, &["config", "user.name", "T"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start"]);
    let bare = r.w.home().join(format!("{name}.git"));
    git(&dir, &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(&dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(&dir, &["push", "-q", "-u", "origin", "main"]);
    let there = r.clone_there(&dir, &bare, name);
    let d = crate::ipc::desk_start_named(r.w.hub(), &dir.to_string_lossy(), true, Some(name)).unwrap();
    Proj { dir, project: d["id"].as_str().unwrap().into(), lead: d["sid"].as_str().unwrap().into(), teams: String::new(), there }
}


// ---- #1270: Cue's hook on the machine ------------------------------------------------------------------------------

/// Cue's hooks set up on the machine and the machine watched, as Cue does for a machine you add (machines::hooks):
/// `cue-hook guard claude` is Claude Code's PreToolUse hook there (in ~/.claude/settings.json, which `Leave` puts
/// back), it leaves each tool call in ~/.cue/in, and the watcher's stream (over the rig's own ssh) hands it to the
/// World's hub on its socket, whose answer goes back to ~/.cue/out for the hook. Watching ends when this is dropped.
pub(super) struct Hooked {
    stop: Arc<std::sync::atomic::AtomicBool>,
    watcher: Option<std::thread::JoinHandle<()>>,
    _served: crate::testing::Served,
}

impl Rig {
    pub(super) fn hook_up(&self) -> Hooked {
        let served = self.w.serve();
        let m = crate::machines::get(&self.m.name).unwrap_or_else(|| panic!("rig: {} isn't one of Cue's machines", self.m.name));
        crate::machines::hooks::setup(&m, &json!({ "claude": true })).unwrap_or_else(|e| panic!("rig: Cue's hook setup on the machine: {e}"));
        let settings: Value = serde_json::from_str(&self.m.run("cat ~/.claude/settings.json")).expect("rig: the machine's settings after Cue's setup aren't JSON");
        assert!(settings["hooks"]["PreToolUse"].to_string().contains("cue-hook\\\" guard claude"), "rig: Cue's setup put no guard hook in the machine's settings: {settings}");
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (s, mm) = (stop.clone(), m.clone());
        let watcher = std::thread::spawn(move || {
            while !s.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = crate::machines::hooks::stream(&mm, &s);
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        let watched = self.wait(30, |_| !self.m.run("cat ~/.cue/watching 2>/dev/null; true").trim().is_empty());
        assert!(watched, "rig: Cue's watcher never stamped ~/.cue/watching on the machine");
        // Reaching the machine has Cue read its environment again (machines::forget): its next command rewrites
        // ~/.cue/env.sh from the login shell, without the run's `bin` first on PATH (`Leave::arm`). That command run,
        // the run's lines go back on, so the agent there is still the stand-in.
        self.m.run("true");
        self.m.run(&format!(r#"r={}; printf '\nexport PATH="%s/bin:$PATH"\n[ -r "%s/env" ] && . "%s/env"\ntrue\n' "$r" "$r" "$r" >> ~/.cue/env.sh"#, crate::machines::shq(&self.root)));
        assert!(self.m.run("command -v claude; true").trim().starts_with(&self.root), "rig: the stand-in isn't the machine's claude once it's watched");
        Hooked { stop, watcher: Some(watcher), _served: served }
    }
}

impl Drop for Hooked {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        // The stream sees it at its next line (a beat a second); a stream already gone ends with the rig's processes.
        let end = Instant::now() + Duration::from_secs(5);
        while self.watcher.as_ref().is_some_and(|w| !w.is_finished()) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(w) = self.watcher.take().filter(|w| w.is_finished()) {
            let _ = w.join();
        }
    }
}

/// A stand-in step: what Claude Code does before running Bash `command` (its call named `label`): each PreToolUse hook
/// whose matcher takes Bash, from the user's settings, the folder's and the session's --settings, run as Claude Code
/// runs it (`sh -c`, in the session's folder, the call's JSON on its input). Its output kept in `$DIR/out-<label>`;
/// `$DIR/ran-<label>` written once every hook returned (a hook waiting on your answer leaves it unwritten).
pub(super) fn pre_tool_use(label: &str, command: &str) -> String {
    let q = crate::machines::shq;
    r#"sid=$(awk 'p{print;exit} /^--session-id$|^--resume$/{p=1}' "$DIR/args")
fs=$(awk 'p{print;exit} /^--settings$/{p=1}' "$DIR/args"); case "$fs" in "{"*) printf '%s\n' "$fs" > "$DIR/flag-settings" ;; "") : > "$DIR/flag-settings" ;; *) cat "$fs" > "$DIR/flag-settings" 2>/dev/null ;; esac
n=0; while [ ! -s "$HOME/.cue/watching" ] && [ $n -lt 150 ]; do sleep 0.2; n=$((n+1)); done
node -e 'const fs=require("fs"); const out=[]; for (const f of process.argv.slice(1)) { let c; try { c=JSON.parse(fs.readFileSync(f,"utf8")); } catch (e) { continue; } for (const e of ((c.hooks||{}).PreToolUse||[])) { const m=e.matcher||""; if (m && m!=="*" && !new RegExp("^(?:"+m+")$").test("Bash")) continue; for (const h of (e.hooks||[])) if (h.type==="command") out.push(h.command); } } console.log(out.join("\n"));' "$HOME/.claude/settings.json" .claude/settings.json .claude/settings.local.json "$DIR/flag-settings" > "$DIR/hooks-@L@"
inp=$(node -e 'console.log(JSON.stringify({session_id:process.argv[1],transcript_path:"",cwd:process.cwd(),permission_mode:"default",hook_event_name:"PreToolUse",tool_name:"Bash",tool_input:{command:process.argv[2]},tool_use_id:"toolu-"+process.argv[3]}))' "$sid" @C@ @L@)
: > "$DIR/out-@L@"
while IFS= read -r c; do [ -n "$c" ] && printf '%s' "$inp" | sh -c "$c" >> "$DIR/out-@L@" 2>> "$DIR/err-@L@"; done < "$DIR/hooks-@L@"
echo ran > "$DIR/ran-@L@""#
        .replace("@C@", &q(command))
        .replace("@L@", label)
}
