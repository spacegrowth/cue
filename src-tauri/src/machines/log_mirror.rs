//! A session's log on a machine (Claude Code's transcript, Codex's rollout log), copied to this Mac as it's
//! written: over the machine's cue-host connection when Cue has one (a session is hosted there), else one `tail -F`
//! over the machine's shared SSH connection, its output straight into a file in Cue's data folder. The session then
//! points at the copy, so everything Cue reads from a log on this Mac (the chat's steps, context, who sent a prompt,
//! an answer given in the terminal) works the same for it. New
//! lines arrive within tens of milliseconds. The hooks still say when things happen and ask permission.
//!
//! Each copy keeps the machine's path beside it (`<copy>.from`), so when Cue launches it picks the copies of
//! the sessions it knows up again, and drops copies nothing has written to in a week.
use crate::machines::{self, Machine};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Child;

/// What keeps a copy going: the machine's cue-host connection, when Cue has one (a session is hosted there:
/// hosted/tails.rs), else a `tail -F` over an SSH session of its own.
enum Copier {
    Host(String),
    Ssh(Child),
}

impl Copier {
    fn running(&mut self) -> bool {
        match self {
            Copier::Host(id) => crate::hosted::tail_running(id),
            Copier::Ssh(ch) => matches!(ch.try_wait(), Ok(None)),
        }
    }

    fn end(self) {
        match self {
            Copier::Host(id) => crate::hosted::tail_stop(&id),
            Copier::Ssh(mut ch) => {
                // Its input closed first: the machine's end of it sees that and ends its `tail` (see `follow_script`).
                drop(ch.stdin.take());
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
}
use std::sync::{Mutex, OnceLock};

/// What each copy runs on the machine, after this mark ("cue-copy" tells these ssh processes apart).
const MARK: &str = "# cue-copy";

fn copies() -> &'static Mutex<HashMap<String, Copier>> {
    static C: OnceLock<Mutex<HashMap<String, Copier>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Where the copy of `remote` (a path on machine `m`) lives on this Mac. Its file name is kept, since a
/// Codex log is known by it.
fn local_path(m: &Machine, remote: &str) -> Option<PathBuf> {
    let name = remote.rsplit('/').next().filter(|n| !n.is_empty() && *n != "." && *n != "..")?;
    Some(crate::server::cue_dir().join("machines").join(dir_name(&m.name)).join(name))
}

/// The copy of `remote` on this Mac, when there is one ("" when not): what Cue reads for a session there, never the
/// machine's own path.
pub fn copy_of(m: &Machine, remote: &str) -> String {
    local_path(m, remote).filter(|p| p.exists()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

/// The folder a machine's copies go in: its name, with anything odd in it as `_`.
pub(crate) fn dir_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect()
}

/// The copy of `remote` on this Mac, started if it isn't running (or stopped since). Empty if there's
/// nothing to copy: then the session keeps the machine's path, as before.
pub fn local_copy(m: &Machine, remote: &str) -> String {
    if !remote.starts_with('/') {
        return String::new();
    }
    let Some(path) = local_path(m, remote) else { return String::new() };
    let key = path.to_string_lossy().to_string();
    let mut c = crate::locking::lock(copies(), "copies");
    let running = c.get_mut(&key).is_some_and(Copier::running);
    // On from what the copy already has (all of it the first time): starting over would empty it first, and with
    // the machine offline (Cue launched away from it) every chat from there would be blank until it next spoke.
    if !running && start_after(m, remote, &path).map(|ch| c.insert(key.clone(), ch)).is_err() {
        return String::new();
    }
    key
}

/// Whether Cue was keeping log copy `copy` going and that has stopped by itself (its ssh ended, say).
pub fn copy_stopped(copy: &str) -> bool {
    crate::locking::lock(copies(), "copies").get_mut(copy).is_some_and(|c| !c.running())
}

/// Log `copy` as one Cue was copying whose ssh has ended.
#[cfg(test)]
pub fn a_stopped_copy(copy: &str) {
    let mut ch = std::process::Command::new("true").spawn().unwrap();
    let _ = ch.wait();
    crate::locking::lock(copies(), "copies").insert(copy.to_string(), Copier::Ssh(ch));
}

/// A background agent's log (Claude Code writes it to `<session log, minus .jsonl>/subagents/agent-<id>.jsonl`,
/// beside its meta file): for a session whose log is a copy (`copy`), copied the same way to the same place
/// beside the copy, where the chat reads it. Its meta file (the agent's type) comes over once. Nothing to do
/// for a log on this Mac, or one already being copied; one stopped earlier goes on from where it was. Starts the
/// copy and returns; never waits on the machine.
pub fn copy_helper(copy: &str, agent_id: &str) {
    let Some((m, remote, local)) = helper_paths(copy, agent_id) else { return };
    let key = local.to_string_lossy().to_string();
    let mut c = crate::locking::lock(copies(), "copies");
    if c.get_mut(&key).is_some_and(Copier::running) {
        return;
    }
    if let Ok(ch) = start_after(&m, &remote, &local) {
        c.insert(key, ch);
    }
    drop(c);
    let Some(meta_remote) = remote.strip_suffix(".jsonl").map(|r| format!("{r}.meta.json")) else { return };
    let meta_local = local.with_extension("meta.json");
    std::thread::spawn(move || {
        let Ok(out) = std::fs::File::create(&meta_local) else { return };
        let _ = machines::stream_command(&m.host, &format!("{MARK}\nexec cat {}", machines::shq(&meta_remote))).stdout(out).status();
    });
}

/// Stop copying a background agent's log (it reported back: its log is complete).
pub fn stop_helper(copy: &str, agent_id: &str) {
    let Some((_, _, local)) = helper_paths(copy, agent_id) else { return };
    end(&local);
}

/// A background shell command's output file (Claude Code writes it where the launch text says, on the
/// machine): for a session whose log is a copy (`copy`), copied the same way to `<copy minus .jsonl>/tasks/<id>.output`,
/// where the chat tails it. The local path when a copy was started (or already runs); None for a log on this
/// Mac, or an odd id or path. Starts the copy and returns; never waits on the machine.
pub fn copy_task(copy: &str, task_id: &str, remote_out: &str) -> Option<PathBuf> {
    let (m, local) = task_paths(copy, task_id)?;
    if !remote_out.starts_with('/') {
        return None;
    }
    let key = local.to_string_lossy().to_string();
    let mut c = crate::locking::lock(copies(), "copies");
    if c.get_mut(&key).is_some_and(Copier::running) {
        return Some(local);
    }
    let ch = start(&m, remote_out, &local).ok()?;
    c.insert(key, ch);
    Some(local)
}

/// Stop copying a background command's output (its session heard it ended: the file is complete).
pub fn stop_task(copy: &str, task_id: &str) {
    let Some((_, local)) = task_paths(copy, task_id) else { return };
    end(&local);
}

/// For a background command of the session whose copy is `copy`: its machine and where its output is
/// copied to. None when `copy` isn't a copy or the id is odd (see `helper_paths`).
fn task_paths(copy: &str, task_id: &str) -> Option<(Machine, PathBuf)> {
    if !valid_id(task_id) {
        return None;
    }
    let copy = Path::new(copy);
    std::fs::metadata(from_file(copy)).ok()?;
    let dir = copy.parent()?.file_name()?.to_str()?;
    let m = machines::list().into_iter().find(|m| dir_name(&m.name) == dir)?;
    let local = PathBuf::from(copy.to_str()?.strip_suffix(".jsonl")?).join("tasks").join(format!("{task_id}.output"));
    Some((m, local))
}

/// A background task's id as Claude Code gives it (an agent's or a command's): letters, digits, - and _.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Every copy of a machine's session log on this Mac, with the machine it's from (by name). Only the
/// copies: nothing on the machine is looked at.
pub fn copied_logs() -> Vec<(String, PathBuf)> {
    let names: HashMap<String, String> = machines::list().into_iter().map(|m| (dir_name(&m.name), m.name)).collect();
    let mut out = Vec::new();
    let Ok(dirs) = std::fs::read_dir(crate::server::cue_dir().join("machines")) else { return out };
    for d in dirs.flatten() {
        let dir = d.file_name().to_string_lossy().to_string();
        let machine = names.get(&dir).cloned().unwrap_or(dir);
        let Ok(files) = std::fs::read_dir(d.path()) else { continue };
        // Sessions' own logs only: a background agent's sits a folder down, under its session's.
        out.extend(files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "jsonl")).map(|p| (machine.clone(), p)));
    }
    out
}

/// Whether `path` is Cue's copy of a log from another machine (a note of the machine's path sits beside it).
pub fn is_copy(path: &str) -> bool {
    std::fs::metadata(from_file(Path::new(path))).is_ok()
}

/// For a background agent of the session whose copy is `copy`: its machine, its log there, and where it's
/// copied to. None when `copy` isn't a copy (no note of the machine's path beside it) or the id is odd.
fn helper_paths(copy: &str, agent_id: &str) -> Option<(Machine, String, PathBuf)> {
    if !valid_id(agent_id) {
        return None;
    }
    let copy = Path::new(copy);
    let remote = std::fs::read_to_string(from_file(copy)).ok()?;
    let dir = copy.parent()?.file_name()?.to_str()?;
    let m = machines::list().into_iter().find(|m| dir_name(&m.name) == dir)?;
    let (remote, local) = helper_of(remote.trim(), copy, agent_id)?;
    Some((m, remote, local))
}

/// The agent's log on the machine and its place beside the copy: `<log minus .jsonl>/subagents/agent-<id>.jsonl`.
fn helper_of(remote: &str, copy: &Path, agent_id: &str) -> Option<(String, PathBuf)> {
    let file = format!("agent-{agent_id}.jsonl");
    let remote = format!("{}/subagents/{file}", remote.strip_suffix(".jsonl")?);
    let local = PathBuf::from(copy.to_str()?.strip_suffix(".jsonl")?).join("subagents").join(file);
    Some((remote, local))
}

/// End the copy writing to `local`, if one is.
fn end(local: &Path) {
    let gone = {
        let mut c = crate::locking::lock(copies(), "copies");
        c.remove(&*local.to_string_lossy())
    };
    if let Some(copier) = gone {
        copier.end();
    }
}

/// Whether the machine's own file behind copy `copy` has anything in it, asked there (a copy can lag behind it, or
/// not be there yet). None when that can't be asked (no note of where it's from, the machine not reached).
pub fn written_there(m: &Machine, copy: &str) -> Option<bool> {
    let remote = std::fs::read_to_string(from_file(Path::new(copy))).ok()?;
    machines::run(&m.host, &format!("[ -s {} ] && echo yes; true", machines::shq(remote.trim()))).ok().map(|o| o.contains("yes"))
}

/// Where a copy notes the machine's path it copies.
fn from_file(copy: &Path) -> PathBuf {
    PathBuf::from(format!("{}.from", copy.display()))
}

/// The whole log, then each line as it's written, into `path` (started over each time).
fn start(m: &Machine, remote: &str, path: &PathBuf) -> Result<Copier, String> {
    std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    std::fs::write(from_file(path), remote).map_err(|e| e.to_string())?;
    if let Some(id) = crate::hosted::tail_start(&m.name, remote, path, false) {
        return Ok(Copier::Host(id));
    }
    let out = std::fs::File::create(path).map_err(|e| e.to_string())?;
    spawn_follow(m, remote, 1, out)
}

/// What a copy over SSH runs on the machine: `remote` from byte `from` (counted from 1) as it's written, for as long
/// as Cue's end of the connection is there. A plain `tail -F` lived on after it: ssh without a terminal sends the
/// machine nothing when it's ended or its connection drops, and a `tail` on a file nobody writes to again never
/// finds out (thousands were left to launchd that way, a few days' worth). So the `tail` runs beside a `cat` of the
/// input Cue holds open, which ends when that input closes (the copy ended, Cue quit or crashed, or the connection
/// went), and the `tail` is ended with it; a hangup or kill of the script ends it too (the `cat` waited on, not run in
/// front: a shell holds a signal's trap until what runs in front ends). The `cat` reads that input through a copy of
/// it (fd 3): dash, the `sh` of Ubuntu and Debian, gives whatever runs in the background /dev/null as its input
/// before `<&0` is applied, so a `cat <&0 &` there read nothing and ended at once, and the copy with it (#1431).
fn follow_script(remote: &str, from: u64) -> String {
    format!(
        "{MARK}\nexec 3<&0\ntail -c +{from} -F {} </dev/null 3<&- & t=$!\ncat <&3 >/dev/null & c=$!\nexec 3<&-\ntrap 'kill $t $c 2>/dev/null' EXIT\ntrap 'exit 0' HUP INT TERM PIPE\nwait $c\n",
        machines::shq(remote)
    )
}

/// A copy over an SSH session of its own: `remote` from byte `from` into `out`, its input held open by Cue for as
/// long as the copy should run (see `follow_script`).
fn spawn_follow(m: &Machine, remote: &str, from: u64, out: std::fs::File) -> Result<Copier, String> {
    machines::stream_command(&m.host, &follow_script(remote, from)).stdin(std::process::Stdio::piped()).stdout(out).spawn().map(Copier::Ssh).map_err(|e| e.to_string())
}

/// Like `start`, but keeps what an earlier copy of `remote` got and copies on from there: a background agent its
/// session sends a message to writes on to the same log, and the chat is partway through the copy.
fn start_after(m: &Machine, remote: &str, path: &PathBuf) -> Result<Copier, String> {
    let have = std::fs::metadata(path).map(|md| md.len()).unwrap_or(0);
    if have == 0 {
        return start(m, remote, path);
    }
    std::fs::write(from_file(path), remote).map_err(|e| e.to_string())?;
    if let Some(id) = crate::hosted::tail_start(&m.name, remote, path, true) {
        return Ok(Copier::Host(id));
    }
    let out = std::fs::OpenOptions::new().append(true).open(path).map_err(|e| e.to_string())?;
    spawn_follow(m, remote, have + 1, out)
}

/// Machine `m`'s host can be reached now (Cue connected to it): its copies running over SSH sessions of their own
/// move onto that connection, each going on from where its file ends.
pub fn onto_host(m: &Machine) {
    let dir = crate::server::cue_dir().join("machines").join(dir_name(&m.name));
    let mine: Vec<String> = crate::locking::lock(copies(), "copies").iter().filter(|(k, c)| matches!(c, Copier::Ssh(_)) && Path::new(k).starts_with(&dir)).map(|(k, _)| k.clone()).collect();
    for key in mine {
        let local = PathBuf::from(&key);
        let Ok(remote) = std::fs::read_to_string(from_file(&local)) else { continue };
        let Some(id) = crate::hosted::tail_start(&m.name, remote.trim(), &local, true) else { return };
        let was = crate::locking::lock(copies(), "copies").insert(key, Copier::Host(id));
        if let Some(old) = was {
            old.end();
        }
    }
}

/// Stop copying `remote` (its session ended). The copy stays until Cue forgets the session.
pub fn stop(m: &Machine, remote: &str) {
    let Some(path) = local_path(m, remote) else { return };
    end(&path);
    // Its background agents' and commands' copies too (under its folder).
    let Some(folder) = path.to_str().and_then(|p| p.strip_suffix(".jsonl")).map(|p| format!("{p}/")) else { return };
    let theirs: Vec<String> = {
        let c = crate::locking::lock(copies(), "copies");
        c.keys().filter(|k| k.starts_with(&folder)).cloned().collect()
    };
    for k in theirs {
        end(Path::new(&k));
    }
}

/// Stop the copy `copy` is (Cue's copy here of a log on machine `m`, as a session's origin names it): its session's
/// agent closed or gone (hub/hosted_again.rs `stop_log_copy`). Nothing for a log on this Mac (no note of a machine's
/// path beside it). The copy stays, read as it is; `copy_again` goes on from where it ends.
pub fn stop_copy(m: &Machine, copy: &str) {
    let Ok(remote) = std::fs::read_to_string(from_file(Path::new(copy))) else { return };
    stop(m, remote.trim());
}

/// The copy `copy` is going again, on from where it ends, if it was stopped (its session started again on the same
/// conversation without naming its log: a hosted Claude Code's resume). Nothing for a log on this Mac.
pub fn copy_again(m: &Machine, copy: &str) {
    let Ok(remote) = std::fs::read_to_string(from_file(Path::new(copy))) else { return };
    local_copy(m, remote.trim());
}

/// At launch: copies an earlier Cue left running write files this one doesn't track. End them.
pub fn stop_strays() {
    machines::end_streams(MARK);
}

/// At launch, for the sessions Cue knows ((machine, copy) pairs): copy their logs again, so their chats
/// are current before they next do anything. Then drop copies nobody knows that haven't changed in a week.
pub fn resume(known: &[(String, String)]) {
    let mut keep = HashSet::new();
    for (name, copy) in known {
        let Some(m) = machines::get(name) else { continue };
        let Ok(remote) = std::fs::read_to_string(from_file(Path::new(copy))) else { continue };
        if !local_copy(&m, remote.trim()).is_empty() {
            keep.insert(PathBuf::from(copy));
        }
    }
    clean(&crate::server::cue_dir().join("machines"), &keep, std::time::Duration::from_secs(7 * 24 * 3600));
}

/// Remove the copies under `dir` (and their notes) that aren't in `keep` and are older than `age`.
fn clean(dir: &Path, keep: &HashSet<PathBuf>, age: std::time::Duration) {
    let old = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e > age);
    for machine in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(machine.path()).into_iter().flatten().flatten() {
            let p = f.path();
            // A session's folder (its background agents' copies): goes with its session's copy.
            if p.is_dir() {
                if !keep.contains(&p.with_extension("jsonl")) && old(&p) {
                    let _ = std::fs::remove_dir_all(&p);
                }
                continue;
            }
            if p.extension().is_some_and(|e| e == "from") || keep.contains(&p) || !old(&p) {
                continue;
            }
            let _ = std::fs::remove_file(from_file(&p));
            let _ = std::fs::remove_file(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_keeps_the_log_name_under_the_machine_and_refuses_odd_paths() {
        let m = Machine { name: "my box".into(), host: "u@h".into(), ..Default::default() };
        let p = local_path(&m, "/home/u/.codex/sessions/2026/rollout-1-abc.jsonl").unwrap();
        assert!(p.ends_with("machines/my_box/rollout-1-abc.jsonl"), "{p:?}");
        assert!(local_path(&m, "/home/u/").is_none());
        assert!(local_path(&m, "/home/u/..").is_none());
        assert_eq!(local_copy(&m, "relative.jsonl"), "");
    }

    #[test]
    fn a_background_agents_log_is_copied_beside_its_sessions_copy_as_on_the_machine() {
        let copy = Path::new("/cue/machines/box/abc-123.jsonl");
        let (remote, local) = helper_of("/home/u/.claude/projects/-x/abc-123.jsonl", copy, "a0f65").unwrap();
        assert_eq!(remote, "/home/u/.claude/projects/-x/abc-123/subagents/agent-a0f65.jsonl");
        assert_eq!(local, PathBuf::from("/cue/machines/box/abc-123/subagents/agent-a0f65.jsonl"));
        // Where the chat reads it: the same place it reads a session's agent on this Mac.
        assert_eq!(Some(local), crate::logs::steps::helper_path_for_test(copy.to_str().unwrap(), "a0f65"));
        assert!(helper_paths("/nowhere/abc.jsonl", "a0f65").is_none(), "a log on this Mac (no note of a machine's path): nothing to copy");
        assert!(helper_paths("/nowhere/abc.jsonl", "../x").is_none());
        // A background command's output: beside the agents, under the session's folder; same rules.
        assert!(task_paths("/nowhere/abc.jsonl", "b1").is_none(), "a log on this Mac: nothing to copy");
        assert!(task_paths("/nowhere/abc.jsonl", "../x").is_none());
        assert!(copy_task("/nowhere/abc.jsonl", "b1", "/tmp/x.output").is_none());
    }

    /// The pids of `tail`s following `file`, on this Mac.
    fn tails_of(file: &Path) -> Vec<i32> {
        let out = std::process::Command::new("/bin/ps").args(["-axo", "pid=,ppid=,command="]).output().unwrap();
        let f = file.to_string_lossy();
        String::from_utf8_lossy(&out.stdout).lines().filter_map(machines::ps_line).filter(|(_, _, c)| c.starts_with("tail ") && c.contains(&*f)).map(|(p, _, _)| p).collect()
    }

    fn until_no_tail(file: &Path, what: &str) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !tails_of(file).is_empty() {
            assert!(std::time::Instant::now() < end, "{what}: a tail still follows {file:?}");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    fn until_text(file: &Path, want: &str) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::fs::read_to_string(file).unwrap_or_default() != want {
            assert!(std::time::Instant::now() < end, "never got {want:?} in {file:?}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cue-follow-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// #1363: what a copy runs on the machine, run as sshd runs it there (no terminal, nothing signalled when the
    /// connection goes, only its input closed): the `tail` ends with it instead of being left to launchd.
    #[test]
    fn a_copy_on_the_machine_ends_its_tail_when_the_connection_goes() {
        a_copy_follows_while_connected_and_ends_with_the_connection("/bin/sh");
    }

    /// #1431: the same under dash, the `sh` of Ubuntu and Debian, which gives a background command /dev/null as its
    /// input: the copy keeps going for as long as the connection is there, and ends when it goes.
    #[test]
    fn a_copy_on_an_ubuntu_machine_keeps_going_while_connected() {
        if !Path::new("/bin/dash").exists() {
            eprintln!("no /bin/dash here: skipped");
            return;
        }
        a_copy_follows_while_connected_and_ends_with_the_connection("/bin/dash");
    }

    fn a_copy_follows_while_connected_and_ends_with_the_connection(shell: &str) {
        use std::process::{Command, Stdio};
        let dir = scratch(&format!("drop-{}", shell.rsplit('/').next().unwrap()));
        let (remote, out) = (dir.join("there.output"), dir.join("here.output"));
        std::fs::write(&remote, "one\n").unwrap();
        let mut sh = Command::new(shell).args(["-c", &follow_script(remote.to_str().unwrap(), 1)]).stdin(Stdio::piped()).stdout(std::fs::File::create(&out).unwrap()).spawn().unwrap();
        until_text(&out, "one\n");
        assert_eq!(tails_of(&remote).len(), 1, "it follows the file while connected");
        // Still connected a while later, and copying what's written since.
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(sh.try_wait().unwrap().is_none(), "{shell}: the copy ended while still connected");
        std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&remote).unwrap(), b"two\n").unwrap();
        until_text(&out, "one\ntwo\n");
        // The connection drops (or Cue ends the copy): sshd closes the script's input, and that's all.
        drop(sh.stdin.take());
        until_no_tail(&remote, "connection gone");
        let _ = sh.wait();

        // Hung up or ended instead (a server that does signal): the same.
        let remote2 = dir.join("there2.output");
        std::fs::write(&remote2, "x\n").unwrap();
        let mut sh = Command::new(shell).args(["-c", &follow_script(remote2.to_str().unwrap(), 1)]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while tails_of(&remote2).is_empty() {
            assert!(std::time::Instant::now() < end, "never started");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        unsafe { libc::kill(sh.id() as i32, libc::SIGHUP) };
        until_no_tail(&remote2, "hung up");
        let _ = sh.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #1363, through Cue's own copy: started, copying as the file is written, then ended (its session or task done):
    /// no `tail` is left on the machine, though ssh (as the real one does) passes the machine no signal when it's
    /// killed. The stand-in ssh runs the script apart from itself, its input the one ssh was given, as sshd would.
    #[test]
    fn an_ended_copy_leaves_no_tail_on_the_machine() {
        let ssh = crate::testing::FakeSsh::new();
        // Its input through a copy (fd 3), as follow_script does: dash, Ubuntu's sh, gives a background command
        // /dev/null as its input before `<&0` is applied (#1431).
        ssh.through("#!/bin/sh\nwhile [ $# -gt 0 ] && [ \"$1\" != -T ]; do shift; done\nexec 3<&0\nHOME=\"$(dirname \"$0\")\" SHELL=/bin/sh /bin/sh -c \"$3\" <&3 3<&- &\nexec 3<&-\nwait\n");
        let dir = scratch("end");
        let (remote, local) = (dir.join("task.output"), dir.join("copy").join("task.output"));
        std::fs::write(&remote, "one\n").unwrap();
        let m = Machine { name: "box".into(), host: "box".into(), ..Default::default() };
        let copier = start(&m, remote.to_str().unwrap(), &local).unwrap();
        until_text(&local, "one\n");
        std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&remote).unwrap(), b"two\n").unwrap();
        until_text(&local, "one\ntwo\n");
        assert_eq!(tails_of(&remote).len(), 1);
        copier.end();
        until_no_tail(&remote, "copy ended");

        // Gone on from where it was (a background agent messaged again), then its ssh gone for good with Cue holding
        // on to nothing: the same.
        let copier = start_after(&m, remote.to_str().unwrap(), &local).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while tails_of(&remote).is_empty() {
            assert!(std::time::Instant::now() < end, "never went on");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        drop(copier);
        until_no_tail(&remote, "copy dropped");
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "one\ntwo\n", "nothing doubled going on");
        drop(ssh);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_copies_nobody_knows_go_and_the_rest_stay() {
        let dir = std::env::temp_dir().join(format!("cue-logs-{}", std::process::id()));
        let box_ = dir.join("box");
        std::fs::create_dir_all(&box_).unwrap();
        let (old, known, fresh) = (box_.join("old.jsonl"), box_.join("known.jsonl"), box_.join("fresh.jsonl"));
        for p in [&old, &known, &fresh] {
            std::fs::write(p, "{}\n").unwrap();
            std::fs::write(from_file(p), "/home/u/x.jsonl").unwrap();
        }
        // A session's background agents' copies: a folder beside its copy, going with it.
        let (old_dir, known_dir) = (box_.join("old"), box_.join("known"));
        for d in [&old_dir, &known_dir] {
            std::fs::create_dir_all(d.join("subagents")).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(&fresh, "{}\n{}\n").unwrap();
        clean(&dir, &HashSet::from([known.clone()]), std::time::Duration::from_secs(1));
        assert!(!old.exists() && !from_file(&old).exists(), "an old copy nobody knows goes, with its note");
        assert!(known.exists(), "a copy a known session reads stays");
        assert!(fresh.exists() && from_file(&fresh).exists(), "a copy written to lately stays");
        assert!(!old_dir.exists(), "an old copy's agents go with it");
        assert!(known_dir.exists(), "a known session's agents stay");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
