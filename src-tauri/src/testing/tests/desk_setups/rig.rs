//! The rig a whole Desk's day runs on: a project made up in the World's folder, a Desk started on it as New Desk does,
//! its lead and sessions stand-ins, and after each step a look at what you'd see (`Day::look`).

use super::super::desk::{desk, sent_to};
use super::super::desk_commit::{ends, item, tick};
use super::super::team::git;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// How finished work gets onto the Desk's line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Road {
    /// Cue lands it (one commit or a merge).
    Cue,
    /// You commit it: the Desk commits nothing (also a folder that isn't a repository).
    You,
    /// By a pull request on the stand-in GitHub (`github.rs`).
    GitHub,
}

/// What of a Desk is on another machine.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum At {
    /// All on this Mac.
    Here,
    /// Its new sessions on box, or its lead, or both; the folder and landing here.
    Sessions,
    Lead,
    Both,
    /// New sessions here or on box, whichever has fewer at work.
    Either,
    /// The Desk's folder is on box, with the lead and sessions, and its work lands there.
    Folder,
}

/// One whole Desk, as someone would set it up.
#[derive(Clone)]
pub(super) struct Setup {
    /// What the table calls it (docs/dev/desk-setups.md).
    pub(super) name: &'static str,
    /// The lead's agent, and what new sessions run on when the route names one ("claude/pi": one each in turn).
    pub(super) lead: Agent,
    pub(super) sessions: Option<&'static str>,
    /// The project's files, written before its first commit.
    pub(super) files: fn(&Path),
    /// Whether the folder is a git repository.
    pub(super) git: bool,
    /// Whether it has an `origin` (a bare repository beside it).
    pub(super) remote: bool,
    /// The settings New Desk is given ("{home}" is the World's folder), and the lines the lead writes when you ask
    /// for a change in its chat.
    pub(super) lands: Value,
    pub(super) by_chat: &'static [&'static str],
    pub(super) road: Road,
    /// The branch finished work goes on; "" for main.
    pub(super) onto: &'static str,
    /// Which of the lead, the sessions and the folder are on another machine, "box" (`machines.rs`).
    pub(super) at: At,
    /// The file two of the day's items both change.
    pub(super) shared: &'static str,
    /// What the repository's main line is called, and whether it has a first commit ("start").
    pub(super) main: &'static str,
    pub(super) commits: bool,
    /// The folder in the project the Desk is started on; "" for its top.
    pub(super) inside: &'static str,
    /// Your own changes in the project's folder, not committed, there before the Desk is: (file, what it says).
    pub(super) yours: &'static [(&'static str, &'static str)],
    /// What a build leaves in a session's folder each time it works there (`Day::writes`): git ignores each.
    pub(super) builds: &'static [&'static str],
    /// Box is a real machine, in Docker (`real.rs`).
    pub(super) real: bool,
}

impl Setup {
    /// A person alone: a repository with no remote, nothing set.
    pub(super) fn alone(name: &'static str) -> Setup {
        let files = |d: &Path| std::fs::write(d.join("page.txt"), "top\nmiddle\nend\n").unwrap();
        Setup { name, lead: Agent::Claude, sessions: None, files, git: true, remote: false, lands: json!({}), by_chat: &[], road: Road::Cue, onto: "", at: At::Here, shared: "page.txt", main: "main", commits: true, inside: "", yours: &[], builds: &[], real: false }
    }
}

/// A check of the project's own: it fails while a file says BROKEN, and writes a line to `{home}/checked` each run.
pub(super) const CHECK: &str = "[Tests] echo run >> {home}/checked; ! grep -rq BROKEN --exclude-dir=.git .";
/// A step after landing (a deploy): it fails while `{home}/deploy-down` is there, and writes a line to
/// `{home}/deployed` each time it goes out.
pub(super) const DEPLOY: &str = "[Deploy] test ! -e {home}/deploy-down && echo out >> {home}/deployed";

/// A Desk at work, and what the test knows it should hold.
pub(super) struct Day {
    /// The other machine, gone before the World is (`machines.rs`).
    pub(super) on_box: Option<super::machines::OnBox>,
    pub(super) w: World,
    pub(super) s: Setup,
    /// The project's folder, and its bare `origin` when it has one.
    pub(super) dir: PathBuf,
    pub(super) origin: Option<PathBuf>,
    pub(super) project: String,
    lead: RefCell<String>,
    /// The commits the Desk's line should hold after "start", oldest first.
    pub(super) landed: RefCell<Vec<String>>,
    /// Each item's work not landed yet: its id, the file and what it says there.
    unlanded: RefCell<BTreeMap<String, (String, String)>>,
    /// What each file says on the line since the last item that changed it landed: no later one may undo it.
    holds: RefCell<BTreeMap<String, String>>,
    /// The messages each session took (their count), so the next turn starts with the ones after.
    took: RefCell<BTreeMap<String, usize>>,
    /// The login shell this Mac's asks run in, put back as the day ends (`free_here`).
    shell: Option<std::ffi::OsString>,
}

impl Drop for Day {
    fn drop(&mut self) {
        match self.shell.take() {
            Some(s) => std::env::set_var("SHELL", s),
            None => std::env::remove_var("SHELL"),
        }
    }
}

impl Day {
    /// The project made, a Desk started on it from New Desk, and its lead at its prompt.
    pub(super) fn start(s: Setup) -> Day {
        let (w, hosts) = if s.real { let (w, h) = super::real::RealBox::world(); (w, Some(h)) } else { (World::new(), None) };
        let mut dir = w.home().join("work/shop");
        std::fs::create_dir_all(&dir).unwrap();
        (s.files)(&dir);
        if s.git {
            git(&dir, &["init", "-q", "-b", s.main]);
            git(&dir, &["config", "user.email", "t@example.com"]);
            git(&dir, &["config", "user.name", "T"]);
            if s.commits {
                git(&dir, &["add", "-A"]);
                git(&dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
            }
            if !s.onto.is_empty() {
                git(&dir, &["branch", s.onto]);
            }
        }
        for (file, text) in s.yours {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let origin = s.remote.then(|| {
            let bare = w.home().join("origin.git");
            git(w.home(), &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
            git(&dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
            git(&dir, &["push", "-q", "origin", "--all"]);
            bare
        });
        if s.road == Road::GitHub {
            super::github::opens(&w, &s);
        }
        let lands = filled(&s.lands, &w);
        let (on_box, r) = super::machines::desk_at(&w, &s, &mut dir, origin.as_deref(), lands, hosts);
        w.settle();
        let text = |k: &str| r[k].as_str().unwrap().to_string();
        // Your yes to clearing what builds leave on this Mac.
        if !s.builds.is_empty() {
            crate::desk::hub::landing::disk::allow("");
        }
        let d = Day { on_box, project: text("id"), lead: RefCell::new(text("sid")), w, s, dir, origin, landed: Default::default(), unlanded: Default::default(), holds: Default::default(), took: Default::default(), shell: std::env::var_os("SHELL") };
        // Room enough whatever this Mac really has.
        d.free_here(1024 * 1024 * 1024);
        d.trusts_box();
        d.lead_says("I run the Desk now.");
        d.steps_after_landing();
        d.look("started");
        d
    }

    /// New Desk hands the steps after landing it was given to the lead, which sets them in its first turn (#1258): done
    /// here. Every step the Desk was given is then saved, or the day would quietly run without it.
    fn steps_after_landing(&self) {
        let given = filled(&self.s.lands, &self.w);
        if given["after"] == "command" {
            let steps: Vec<&str> = given["after_steps"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
            assert!(steps.iter().all(|s| self.sent(&self.lead()).iter().any(|t| t.contains(*s))), "{}: the lead was handed the steps New Desk found", self.s.name);
            self.lead_says(&format!("LANDS: after -> command | steps: {} | why: found in the project", steps.join(crate::desk::lands::STEP_SEP)));
        }
        let set = self.desk()["lands"]["set"].clone();
        // GitHub's queue runs neither here, and Settings says so.
        for part in ["check", "after"].iter().filter(|_| given["how"] != "merge_queue") {
            assert!(given[part] != "command" || set[part] == "command", "{}: its {part} steps are saved: {set}: {:?}", self.s.name, self.sent(&self.lead()).last());
        }
    }

    pub(super) fn lead(&self) -> String {
        self.lead.borrow().clone()
    }

    /// Its lead is now session `sid` (a hand-off).
    pub(super) fn led_by(&self, sid: &str) {
        *self.lead.borrow_mut() = sid.into();
    }

    /// What `text` says with "{home}" as the World's folder.
    pub(super) fn home(&self, text: &str) -> String {
        text.replace("{home}", &self.w.home().to_string_lossy())
    }

    /// A few of Cue's ticks: what it does by itself.
    pub(super) fn ticks(&self, n: usize) {
        for _ in 0..n {
            self.w.advance(2000);
            tick(&self.w);
        }
        self.w.settle();
    }

    // ---------- what people and sessions do

    /// Session `sid` takes what was sent to it since its last turn.
    pub(super) fn takes(&self, sid: &str) {
        if let Some(b) = self.far_sid(sid) {
            return self.took_all(b, sid);
        }
        let all = sent_to(&self.w, sid);
        let from = self.took.borrow_mut().insert(sid.into(), all.len()).unwrap_or(0);
        for text in all.into_iter().skip(from) {
            self.w.hosted_says(sid, HostedEvent::Taken { text });
        }
        // Its host says it's mid-turn, as Cue asks it when it opens again.
        self.w.hosted.mid_turn(sid, true);
        self.w.settle();
    }

    /// Session `sid` takes what it was sent and answers `text`: its turn over.
    pub(super) fn says(&self, sid: &str, text: &str) {
        if let Some(b) = self.far_sid(sid) {
            return self.says_there(b, sid, text);
        }
        // On box, which has been away since Cue started: heard once it's back.
        if self.w.hosted.lost(sid) {
            let end = HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false };
            return self.w.hosted.says_unheard(sid, vec![end], false);
        }
        self.w.advance(1000);
        self.takes(sid);
        self.w.advance(1000);
        self.w.hosted.mid_turn(sid, false);
        ends(&self.w, sid, text);
        self.w.advance(1000);
    }

    pub(super) fn lead_says(&self, text: &str) {
        self.says(&self.lead(), text);
    }

    /// You write `text` in the lead's chat, and it answers `reply`.
    pub(super) fn you_tell_lead(&self, text: &str, reply: &str) {
        crate::ipc::desk_send_with(self.w.hub(), &self.project, text).unwrap();
        self.w.settle();
        self.lead_says(reply);
    }

    /// The lead files `title` and hands it to a new session, `after` another item when given: its id.
    pub(super) fn files(&self, title: &str, after: Option<&str>) -> String {
        let nth = self.w.hub().read(|st| st.desk.items.len());
        let agent = self.s.sessions.map(|a| format!(" | agent: {}", a.split('/').cycle().nth(nth).unwrap())).unwrap_or_default();
        let after = after.map(|a| format!(" | after: #{a}")).unwrap_or_default();
        self.you_tell_lead(&format!("{title}, please"), &format!("ITEM: bug | {title} | done when: it's right\nROUTE: #new -> new{agent}{after} | why: next"));
        let id = self.id(title);
        self.starts_there(&id);
        self.trusts_box();
        id
    }

    /// `id`'s holder answers `text`, its turn over.
    pub(super) fn holder_says(&self, id: &str, text: &str) {
        self.says(&self.holder(id), text);
    }

    /// `id`'s holder writes `text` to `file` where it works, as its log says it did. Until it lands, `look` holds Cue
    /// to keeping it.
    pub(super) fn writes(&self, id: &str, file: &str, text: &str) {
        let at = self.place(id).join(file);
        self.write(&at, text);
        for b in self.s.builds {
            self.write(&self.place(id).join(b), "built\n");
        }
        // Its log is on the machine, when that's real: Cue goes by its branch there.
        if self.far_sid(&self.holder(id)).is_none() {
            super::agents::log_edit(self, &self.holder(id), &at, text);
        }
        self.commits_there(id);
        self.unlanded.borrow_mut().insert(id.into(), (file.into(), text.into()));
    }

    /// `id`'s holder says it's done, and Cue goes on by itself.
    pub(super) fn done(&self, id: &str) {
        let there = self.names_its_commit(id);
        self.holder_says(id, &format!("Fixed.\nDONE: #{id}{there}\nCHECK: #{id} | Where: the page | Do: open it | Expect: it's right"));
        self.ticks(4);
    }

    pub(super) fn act(&self, id: &str, act: &str, text: &str) -> Value {
        let r = self.w.hub().desk_item_act(id, act, text).unwrap_or_else(|e| panic!("{}: {act} on #{id} refused: {e}: {}", self.s.name, self.it(id)));
        self.w.settle();
        serde_json::to_value(r).unwrap()
    }

    /// Cue quits and opens again, its sessions kept.
    pub(super) fn restart(&mut self) {
        self.relaunches();
        self.ticks(2);
    }

    /// Cue quits and opens again, and no time passes yet.
    pub(super) fn relaunches(&mut self) {
        // Under cue-host, as every session runs: they go on without Cue, and it picks them up again.
        for s in self.w.snapshot().0["sessions"].as_array().unwrap() {
            self.w.hosted.under_host(s["session_id"].as_str().unwrap());
        }
        self.w.relaunch();
        if self.s.road == Road::GitHub {
            super::github::in_use(&self.w);
        }
        self.w.settle();
    }

    /// This Mac's free space reads `kb` from now on: a `df` of the World's own, on the PATH a login shell of its own
    /// says (as `desk_health::set_disk` does on a machine).
    pub(super) fn free_here(&self, kb: u64) {
        let at = self.w.home().join("disk");
        let (df, shell) = (at.join("bin"), at.join("shell"));
        for d in [&df, &shell] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(df.join("steps"), format!("echo 'Filesystem 1024-blocks Used Available Capacity Mounted on'\necho '/dev/disk1 480000000 1 {kb} 1% /'\n")).unwrap();
        std::fs::write(shell.join("steps"), format!("PATH='{}':\"$PATH\"; export PATH\nshift\nexec /bin/sh -c \"$1\"\n", df.to_string_lossy())).unwrap();
        for (link, name) in [(&df, "df"), (&shell, "login-shell")] {
            let to = link.join(name);
            if !to.exists() {
                std::os::unix::fs::symlink(crate::testing::fake_claude::runner(), to).unwrap();
            }
        }
        std::env::set_var("SHELL", shell.join("login-shell"));
    }

    // ---------- what's there

    pub(super) fn desk(&self) -> Value {
        desk(&self.w, &self.project)
    }

    pub(super) fn id(&self, title: &str) -> String {
        item(&self.w, &self.project, title)["id"].as_str().unwrap().to_string()
    }

    /// Item `id` as the window has it (one done before today too), on whichever Desk it is.
    pub(super) fn it(&self, id: &str) -> Value {
        let (project, title) = self.w.hub().read(|st| st.desk.items.iter().find(|i| i.id == id).map(|i| (i.project.clone(), i.title.clone()))).unwrap_or_else(|| panic!("{}: item #{id} is gone", self.s.name));
        // By its id: another may have the same title (asked for again once the first was done).
        let listed = desk(&self.w, &project)["items"].as_array().and_then(|all| all.iter().find(|i| i["id"] == id).cloned());
        listed.or_else(|| self.w.hub().read(|st| st.desk.item(id).map(|i| serde_json::to_value(crate::desk::hub::core::view::with_pieces(st, i)).unwrap()))).unwrap_or_else(|| item(&self.w, &project, &title))
    }

    pub(super) fn state(&self, id: &str) -> String {
        self.it(id)["state"].as_str().unwrap_or("").to_string()
    }

    #[track_caller]
    pub(super) fn is(&self, id: &str, state: &str, what: &str) {
        assert_eq!(self.state(id), state, "{}: {what}: {}", self.s.name, self.it(id));
    }

    pub(super) fn holder(&self, id: &str) -> String {
        let it = self.it(id);
        it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("{}: nobody holds #{id}: {it}", self.s.name)).to_string()
    }

    /// Where `id`'s holder works: its folder on box, its own copy here, else the project's folder.
    pub(super) fn place(&self, id: &str) -> PathBuf {
        let it = self.it(id);
        it["remote"]["folder"].as_str().or(it["tree"]["path"].as_str()).map_or(self.dir.clone(), PathBuf::from)
    }

    pub(super) fn line(&self) -> &str {
        if self.s.onto.is_empty() { self.s.main } else { self.s.onto }
    }

    /// Everything sent to session `sid`.
    pub(super) fn sent(&self, sid: &str) -> Vec<String> {
        match self.far_sid(sid) {
            Some(b) => Day::sent_there(b, sid),
            None => sent_to(&self.w, sid),
        }
    }

    /// Item `id`'s work is on the line as commit `subject`: from here on `look` expects it there.
    pub(super) fn landed_as(&self, id: &str, subject: &str) {
        let (file, text) = self.unlanded.borrow_mut().remove(id).unwrap_or_else(|| panic!("{}: #{id} wrote nothing", self.s.name));
        self.landed.borrow_mut().push(subject.into());
        if self.s.git {
            assert_eq!(self.git(&self.dir, &["show", &format!("{}:{file}", self.line())]), text, "{}: #{id}'s work is on {}", self.s.name, self.line());
        } else {
            assert_eq!(self.read(&self.dir.join(&file)).unwrap(), text, "{}: #{id}'s work is in the folder", self.s.name);
        }
        self.holds.borrow_mut().insert(file, text);
    }

    /// Whether item `id` is worked on in the project's own folder.
    pub(super) fn in_the_folder(&self, id: &str) -> bool {
        if self.far_at(&self.place(id)).is_some() {
            return self.place(id) == self.dir;
        }
        self.place(id).canonicalize().unwrap_or_else(|e| panic!("{}: the copy #{id} says it's in isn't there: {e}: {}", self.s.name, self.it(id))) == self.dir.canonicalize().unwrap()
    }

    /// How many lines `{home}/<name>` has: the times a step ran.
    pub(super) fn ran(&self, name: &str) -> usize {
        std::fs::read_to_string(self.w.home().join(name)).unwrap_or_default().lines().count()
    }

    // ---------- what you'd see

    /// After step `what`: every item is somewhere with a reason you can read, no question is there twice or twice
    /// sent, no work is lost, and the line holds just what landed.
    #[track_caller]
    pub(super) fn look(&self, what: &str) {
        let what = format!("{}, after \"{what}\"", self.s.name);
        let d = self.desk();
        for it in d["items"].as_array().unwrap() {
            if let Err(why) = self.reason(it) {
                panic!("{what}: #{} sits in {} with no reason you can read ({why}): {it}", it["id"], it["state"]);
            }
        }
        self.asked_once(&what);
        self.nothing_lost(&what);
        self.line_is(&what);
    }

    /// Why open item `it` is where it is, as its row says it; Err when it says nothing.
    fn reason(&self, it: &Value) -> Result<(), String> {
        let has = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
        let ok = |yes: bool, why: &str| if yes { Ok(()) } else { Err(why.to_string()) };
        let id = it["id"].as_str().unwrap_or("");
        match it["state"].as_str().unwrap_or("") {
            "new" => ok(self.sent(&self.lead()).iter().any(|t| t.contains(&format!("#{id}"))), "the lead was never told of it"),
            "queued" => ok(has(&it["after"]) || !it["next_for"].is_null() || has(&it["machine_off"]) || has(&it["machine_wait"]) || it["tree_wait"] == true || self.waits(id), "it waits on nothing it names"),
            "working" => {
                let sid = it["holder"]["sid"].as_str().ok_or("nobody holds it")?;
                let st = self.w.snapshot().0["sessions"].as_array().unwrap().iter().find(|s| s["session_id"] == sid).map(|s| s["state"].as_str().unwrap_or("").to_string());
                let on_its_way = match self.far_sid(sid) {
                    Some(b) => Day::heard_there(b, sid).1 > 0,
                    None => self.took.borrow().get(sid).copied().unwrap_or(0) < self.sent(sid).len(),
                };
                let busy = matches!(st.as_deref(), Some("working" | "deciding" | "agent")) || on_its_way;
                // Its row then says its machine doesn't answer.
                let away = it["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0;
                ok(busy || away || it["stopped"] == true || has(&it["waiting"]), "its session is at its prompt and nothing says it stopped")
            }
            "needs_you" => ok(!it["ask"].is_null() || has(&it["latest"]) || has(&it["finish"]["question"]), "it waits on you with no question"),
            "needs_resume" => ok(has(&it["latest"]) || !it["holder"].is_null(), "no session named to resume"),
            "finishing" => ok(has(&it["finish"]["step"]) || has(&it["finish"]["question"]), "no step named"),
            "to_check" => ok(has(&it["check"]["do"]) || it["checks"].as_array().is_some_and(|c| !c.is_empty()) || has(&it["latest"]), "nothing says what to check"),
            "done" | "held" | "paused" | "dropped" => Ok(()),
            other => Err(format!("a state no list shows: {other}")),
        }
    }

    /// Whether the Desk's Waits list has a row for `id`.
    fn waits(&self, id: &str) -> bool {
        self.desk()["waits"].as_array().is_some_and(|w| w.iter().any(|r| r["item"] == id))
    }

    /// No question is open twice, and no session was sent the same words twice.
    #[track_caller]
    fn asked_once(&self, what: &str) {
        let mut open = BTreeSet::new();
        for r in self.w.snapshot().cards() {
            for q in r["tool_input"]["questions"].as_array().into_iter().flatten() {
                let q = q["question"].as_str().unwrap_or("").to_string();
                assert!(open.insert(q.clone()), "{what}: you're asked twice: {q}");
            }
        }
        let mut seen = BTreeSet::new();
        for (sid, text) in self.w.hosted.sent().into_iter().chain(self.all_heard_there()) {
            // Your own words, and Cue's "Done?" to a session that stopped again, may well be the same twice.
            let cues = text.contains("Desk item #") || text.starts_with("New item #") || text.starts_with('#');
            assert!(!cues || seen.insert((sid.clone(), text.clone())), "{what}: {sid} was sent the same twice: {text}");
        }
    }

    /// Each item's work that isn't on the line is still where it was made, or on the item's branch.
    #[track_caller]
    fn nothing_lost(&self, what: &str) {
        for (id, (file, text)) in self.unlanded.borrow().iter() {
            let here = self.read(&self.place(id).join(file)).is_some_and(|t| t == *text);
            let on_branch = || self.s.git && self.on_a_branch(id, file, text);
            assert!(here || on_branch(), "{what}: #{id}'s work in {file} is gone: {}", self.it(id));
        }
    }

    fn on_a_branch(&self, id: &str, file: &str, text: &str) -> bool {
        self.try_git(&self.dir, &["show", &format!("desk/{id}:{file}")]).is_ok_and(|t| t == text)
    }

    /// The Desk's line holds "start" and each landed commit, in order, nothing else; main is untouched when that's
    /// another branch; and the project's folder has nothing of Cue's left in it.
    #[track_caller]
    pub(super) fn line_is(&self, what: &str) {
        // Nothing on a line that has no commit yet.
        let born = || self.try_git(&self.dir, &["rev-parse", "-q", "--verify", self.line()]).is_ok();
        if !self.s.git || (!self.s.commits && !born()) {
            return;
        }
        let log = self.git(&self.dir, &["log", "--reverse", "--first-parent", "--format=%s", self.line()]);
        let want: Vec<String> = self.s.commits.then(|| "start".to_string()).into_iter().chain(self.landed.borrow().iter().cloned()).collect();
        assert_eq!(log.lines().collect::<Vec<_>>(), want, "{what}: {} holds just what landed", self.line());
        for (file, text) in self.holds.borrow().iter() {
            assert_eq!(self.git(&self.dir, &["show", &format!("{}:{file}", self.line())]), *text, "{what}: what landed in {file} is still on {}", self.line());
        }
        for (file, text) in self.s.yours {
            assert_eq!(std::fs::read_to_string(self.dir.join(file)).unwrap_or_default(), *text, "{what}: your own change to {file} is as you left it");
        }
        let kept = self.git(&self.dir, &["ls-tree", "-r", "--name-only", self.line()]);
        assert!(!kept.lines().any(|f| self.s.builds.contains(&f)), "{what}: what a build made isn't on {}", self.line());
        if !self.s.onto.is_empty() {
            assert_eq!(self.git(&self.dir, &["log", "--format=%s", self.s.main]).trim(), "start", "{what}: main is left alone");
        }
        // What's sent on is on origin too, and only that.
        if let Some(origin) = self.origin.as_ref().filter(|_| self.s.road == Road::GitHub || self.s.lands["push"] == "after") {
            let there = git(origin, &["log", "--reverse", "--first-parent", "--format=%s", self.line()]);
            assert_eq!(there.lines().collect::<Vec<_>>(), want, "{what}: origin's {} holds just what landed", self.line());
        }
        if self.s.road != Road::You {
            let left = self.git(&self.dir, &["status", "--porcelain"]);
            // Work under way in the folder itself (the shared folder, or a branch there) and your own changes are theirs.
            let mut known: Vec<String> = self.s.yours.iter().map(|(f, _)| f.to_string()).collect();
            known.extend(self.unlanded.borrow().iter().filter(|(id, _)| self.in_the_folder(id)).map(|(_, (f, _))| f.clone()));
            assert!(left.lines().all(|l| l.contains(".claude/") || known.iter().any(|f| f.starts_with(&l[3..]))), "{what}: left in the project's folder: {left}");
        }
    }
}

/// `v` with each "{home}" in its strings the World's folder.
pub(super) fn filled(v: &Value, w: &World) -> Value {
    let text = v.to_string().replace("{home}", &w.home().to_string_lossy());
    serde_json::from_str(&text).unwrap()
}
