/** Loops: the New loop form, starting and acting on runs, the Board chip and chat card, a loop a session drafted in its reply. */
// Split from the old loops.js; loaded after loops/view.js (index.html, mini.html).
// ---------- the New loop form ----------
const lpSec = (label, forId, body) => `<div class="lp-sec">${forId ? `<label class="lp-lab" for="${forId}">${label}</label>` : `<span class="lp-lab">${label}</span>`}<div class="lp-fields">${body}</div></div>`;
const lpErr = (f, k) => (f.tried && lpProblems(f)[k] ? `<span class="lp-err">${esc(lpProblems(f)[k])}</span>` : "");
const lpBad = (f, k) => (f.tried && lpProblems(f)[k] ? "bad" : "");

/** Where a drafted line came from ("seen run in this chat at 14:02"), after it. */
const lpFrom = (f, k) => (f.sources?.[k] ? `<span class="lp-src">${esc(f.sources[k])}</span>` : "");

/** A form filled from a chat's draft with setup steps: the form doesn't run them, so it says what to do first. */
const lpSetupNote = (f) => (f.setup?.length ? `<div class="lp-setup-note">Make its folder first: ${f.setup.map((r) => `<span class="lp-mono">${esc(r)}</span>`).join(", then ")}<span class="lp-hint">This form doesn't run its setup; Start loop on the chat's card does.</span></div>` : "");

/** A fresh form's first line: start from a template instead (the same ones the empty page shows). */
function lpTplLine() {
  if (lpTemplates === null) lpTemplateCards();
  if (!lpTemplates?.length) return "";
  return `<div class="lp-line lp-tpl-line"><span class="lp-hint">Or start from a template:</span>${lpTemplates.map((t, i) => `<button class="btn small" data-lp-tpl="${i}">${esc(t.template)}</button>`).join("")}</div>`;
}

function lpForm() {
  const f = lp, bad = f.tried ? Object.keys(lpProblems(f)).length : 0;
  const projects = projectsKnown().map(([p]) => p);
  if (f.project && !projects.includes(f.project)) projects.unshift(f.project);
  const sessions = state.sessions.filter((s) => s.project === f.project);
  const cwd = f.cwd || lpCwd(f.project);
  const seg = (field, opts) => `<div class="lp-seg">${opts.map(([v, label]) => `<button class="${f[field] === v ? "on" : ""}" data-lp-set="${field}:${v}" aria-pressed="${f[field] === v}">${label}</button>`).join("")}</div>`;
  const found = f.found.filter((c) => c.cmd !== f.check.trim());
  const usual = lpUsual(f.project), spend = Number(f.spend.replace(/^\$/, ""));
  const over = !lpOnCodex(f) && usual > 0 && spend > 4 * usual ? `<div class="lp-warn">That's over 4× what a loop usually spends here (about ${lpUsd(usual)}).</div>` : "";
  const what = f.id ? "its runs so far keep what they started with; the next Start uses this" : f.template ? `from the template ${esc(f.template)}` : Object.keys(f.sources || {}).length ? "drafted from the chat · each line says where it came from" : "from scratch";
  const mates = f.mates.map((m, i) => `<div class="lp-mate"><input class="lp-f" data-lp-mate="${i}:name" value="${esc(m.name)}" placeholder="name" aria-label="Crew ${i + 1} name" autocomplete="off" spellcheck="false"/><input class="lp-f" data-lp-mate="${i}:what" value="${esc(m.what)}" placeholder="what it does" aria-label="Teammate ${i + 1} work" autocomplete="off"/><input class="lp-f lp-mono" data-lp-mate="${i}:files" value="${esc(m.files)}" placeholder="the files it owns" aria-label="Teammate ${i + 1} files" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-mate-x="${i}" aria-label="Remove teammate ${i + 1}">×</button></div>`).join("");
  const popRun = lpPopRunOf(f);
  return `<div class="lp${f.pop ? " lp-pop-in" : ""}"${f.pop ? ' role="dialog" aria-modal="true" aria-label="Edit loop"' : ""}><div class="lp-form-wrap"><div class="lp-form">
    <div class="lp-form-top"><span class="lp-form-t">${f.pop || f.id ? "Edit loop" : "New loop"}</span><span class="lp-hint">${f.pop ? esc(lpPopWhat(f)) : what}</span><span class="grow"></span><button class="btn small" data-lp-close="1" aria-label="Close">×</button></div>
    ${f.id || f.template || Object.keys(f.sources || {}).length ? "" : lpTplLine()}
    ${lpSec("Name", "lp-name", `<input id="lp-name" class="lp-f lp-name" data-lp="name" value="${esc(f.name)}" placeholder="${esc(f.goal.trim() ? lpName({ goal: f.goal }) : "A few words: Chart-line corrections")}" autocomplete="off" spellcheck="false"/><input id="lp-summary" class="lp-f" data-lp="summary" value="${esc(f.summary)}" placeholder="What it's for, in one plain line" aria-label="What it's for" autocomplete="off"/>${f.plan.length ? `<div class="lp-hint">Its plan: ${f.plan.map((x, i) => `${i + 1}. ${esc(x)}`).join(" ")}</div>` : ""}`)}
    ${lpSec("The AI's instructions", "lp-goal", `<textarea id="lp-goal" class="lp-f lp-grow ${lpBad(f, "goal")}" data-lp="goal" rows="${lpRows(f.goal)}" placeholder="As long as it needs: what to change, what to leave alone" spellcheck="false">${esc(f.goal)}</textarea>${lpFrom(f, "goal")}${lpErr(f, "goal")}`)}
    ${lpSec("Done when", "lp-done", `<textarea id="lp-done" class="lp-f lp-grow ${lpBad(f, "done")}" data-lp="done" rows="${lpRows(f.done, 1)}" placeholder="In plain words: what you'd look at to say it's done" spellcheck="false">${esc(f.done)}</textarea>${lpErr(f, "done")}`)}
    ${lpSec("Where", "lp-project", `<div class="lp-line"><label class="lp-hint" for="lp-project">Project</label>
      ${cueSelect(`id="lp-project" class="lp-f" data-lp="project" aria-label="Project"`, projects.map((p) => [p, projLabel(p)]), f.project, { cls: "lp-csel", empty: "No projects yet" })}
      <label class="lp-hint" for="lp-session">Session</label>
      ${cueSelect(`id="lp-session" class="lp-f" data-lp="session" aria-label="Session"`, [["", "New session in Cue"], ...sessions.map((s) => [s.session_id, nameOf(s.session_id, s.project)])], f.session || "", { cls: "lp-csel" })}
      </div>${f.session ? "" : lpAgentHtml(f)}<div class="lp-line"><label class="lp-hint" for="lp-cwd">Folder</label><input id="lp-cwd" class="lp-f lp-mono lp-cwd" data-lp="cwd" value="${esc(cwd)}" placeholder="Found when it starts (or choose it)" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-cwd-pick="1">Choose…</button></div>${lpSetupNote(f)}`)}
    ${lpSec("How it checks", "lp-check", `<div class="lp-hint">Optional: a command that proves it (exit 0 means done). Left empty, its lead proposes one when it starts and you choose.${found.length ? " Found in this project:" : ""}${found.map((c) => ` <button class="lp-pick" data-lp-pick="${esc(c.cmd)}">${esc(c.cmd)}</button><span class="lp-src">${esc(c.from)}</span>`).join("")}</div>
      <input id="lp-check" class="lp-f lp-mono ${lpBad(f, "check")}" data-lp="check" placeholder="e.g. npm test" value="${esc(f.check)}" autocomplete="off" spellcheck="false"/>${lpFrom(f, "check")}${lpErr(f, "check")}`)}
    ${lpSec("When something fails", "", `${seg("report", LP_REPORT)}<div class="lp-hint">${f.report === "tell" ? "It tests and changes nothing; what fails goes to the Desk lead of its project, with no reviewer and no commit." : "Its lead fixes it, round after round, until the check passes."}</div>${f.report === "tell" ? lpChecksPageHtml(f) + lpWatchHtml(f) : ""}`)}
    ${lpSec("Reviewer", "", `${seg("reviewer", [["", "The lead's model"], ["opus", "Opus"], ["sonnet", "Sonnet"], ["haiku", "Haiku"], ["off", "None"]])}<div class="lp-hint">A fresh agent reads the whole diff once the check passes; a blocking finding is one more round.</div>`)}
    ${lpSec("Crew", "", `${mates}<div class="lp-line"><button class="btn small" data-lp-mate-add="1">+ Add to crew</button><span class="lp-hint">${f.mates.length ? "Each owns its files; no two share one. The round's check waits for all of them." : "None: the lead does the work itself."}</span>${lpFrom(f, "mates")}</div>${lpErr(f, "mates")}`)}
    ${lpSec("What it may touch", "lp-scope", `<div class="lp-fence"><label class="lp-hint" for="lp-scope">Scope: the files it may change. A change outside it stops the run.</label><input id="lp-scope" class="lp-f lp-mono" data-lp="scope" placeholder="Anywhere in its folder (or paths: src/**, docs/*.md)" value="${esc(f.scope)}" autocomplete="off" spellcheck="false"/>${lpFrom(f, "scope")}</div>
      <div class="lp-fence"><span class="lp-hint">Decisions: what it asks you before it acts</span>${seg("decide", LP_DECIDE)}<div class="lp-hint">${esc(LP_DECIDE_HINT[f.decide] || LP_DECIDE_HINT.oneway)}</div></div>
      <div class="lp-fence"><label class="lp-hint" for="lp-signoff">Sign-off paths: even when it commits by itself, it waits for you if it changed one of these</label><input id="lp-signoff" class="lp-f lp-mono" data-lp="signoff" value="${esc(f.signoff)}" autocomplete="off" spellcheck="false"/></div>
      <div class="lp-fence"><span class="lp-hint">Its folder: it stops if it changes a file outside <span class="lp-mono">${esc(cwd || "its folder")}</span>. Always on.</span></div>`)}
    ${lpSec("When it gives up", "lp-rounds", `<div class="lp-line"><div class="lp-num"><label for="lp-rounds">Rounds</label><input id="lp-rounds" class="lp-f ${lpBad(f, "rounds")}" data-lp="rounds" value="${esc(f.rounds)}" autocomplete="off" inputmode="numeric"/></div>
      <div class="lp-num"><label for="lp-time">Minutes</label><input id="lp-time" class="lp-f ${lpBad(f, "time")}" data-lp="time" value="${esc(f.time)}" autocomplete="off" inputmode="numeric"/></div>
      <div class="lp-num"><label for="lp-spend">Spend ($)</label><input id="lp-spend" class="lp-f ${lpBad(f, "spend")}" data-lp="spend" value="${lpOnCodex(f) ? "" : esc(f.spend)}" autocomplete="off" inputmode="decimal"${lpOnCodex(f) ? ` disabled placeholder="none"` : ""}/></div></div>
      ${lpOnCodex(f) ? `<div class="lp-hint lp-codex-spend">${esc(LP_CODEX_NO_SPEND)}</div>` : ""}
      ${lpErr(f, "rounds")}${lpErr(f, "time")}${lpErr(f, "spend")}${over}
      <div class="lp-hint">It also stops on no progress (the same tests failing twice), a test edited to pass, a file outside its scope or its folder, and files another loop or a team you drive is changing. A question to you pauses its clock.</div>`)}
    ${lpSec("Runs", "", `${seg("every", [["", "When I press Start"], ["once", "Once"], ["daily", "Daily"], ["weekly", "Weekly"], ["head", "On each new commit"]])}
      ${f.every && f.every !== "head" ? `<div class="lp-line">${f.every === "weekly" ? `${cueSelect(`class="lp-f" data-lp="day" aria-label="Day"`, LP_DAYS.map((d, i) => [String(i), d]), f.day, { cls: "lp-csel" })}` : ""}<label class="lp-hint" for="lp-at">at</label><input id="lp-at" class="lp-f" type="time" data-lp="at" value="${esc(f.at)}"/></div>` : ""}
      ${f.every ? `<div class="lp-hint">Each run starts its own session in Cue; a run still open holds the next back. A time missed while Cue was closed runs when it opens.</div>` : ""}${lpErr(f, "every")}`)}
    ${lpSec("Once it passes", "", `${seg("green", [["wait", "Wait for me"], ["commit", "Commit on my branch"]])}<div class="lp-hint">Commit on my branch still waits for you on a sign-off path (under What it may touch).</div>`)}
    <div class="lp-foot">${bad ? `<span class="lp-err">${bad} thing${bad === 1 ? "" : "s"} to fix before it can be saved.</span>` : popRun ? `<span class="lp-hint">Round ${popRun.round} keeps going as it started.</span>` : ""}<span class="grow"></span><button class="btn" data-lp-close="1">Cancel</button><button class="btn primary ${bad ? "held" : ""}" data-lp-save="1" ${bad ? 'aria-disabled="true"' : ""}>${f.pop || f.id ? "Save changes" : "Save loop"}</button></div>
  </div></div></div>`;
}

// ---------- starting and acting on runs ----------
/** Start: the loop runs in its session, or a new hosted one in its project's folder here; its view opens. */
async function lpStart(id, chosen = "") {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l) return;
  // Already running: its run opens; a second one never starts alongside it.
  const live = lpLiveRun(id);
  if (live) return lpGoto(live.id);
  try {
    const run = await invoke("loop_start", { id, cwd: chosen || (l.session_id ? "" : lpCwd(l.project)) });
    loopRuns = [run, ...(loopRuns || []).filter((r) => r.id !== run.id)];
    lpNoFolder = null;
    toast("Started the loop");
    loopsRead();
    return lpGoto(run.id);
  } catch (e) {
    // No folder found for it on this Mac: its row asks for one (Choose folder…) instead of a toast.
    if (String(e).startsWith(LP_NO_FOLDER)) lpNoFolder = id;
    else if (String(e) === LP_RUNNING && lpLiveRun(id)) { toast("It's already running"); return lpGoto(lpLiveRun(id).id); }
    else toast(`Couldn't start it: ${e}`);
  }
  renderMain();
}

/** The Mac's folder picker; the folder chosen, or "" when cancelled. */
/** The page a page of checks follows (loop_checks.rs TEMPLATE; a test holds them equal): Copy template puts it on your
 *  clipboard. */
const LP_CHECKS_TEMPLATE = "# Checks\n\nWhat must work, one check a line: its short name, then what must work in one plain sentence, whether it's tested\nagainst the real thing or a stand-in, and whether a command can test it or it needs a session.\n\n- send-long: a message over 8,000 characters to an idle session is read within a few seconds | real | session\n- tests-pass: the fast tests pass | stand-in | command\n";

/** A loop that tells the Desk lead (#1402): its checks page, a file in its folder listing what must work; each problem
 *  then comes to the Desk lead under its check's name, or "new". */
function lpChecksPageHtml(f) {
  return `<div class="lp-line"><label class="lp-hint" for="lp-checks">Checks page</label><input id="lp-checks" class="lp-f lp-mono lp-cwd" data-lp="checks" value="${esc(f.checks || "")}" placeholder="None (or a file in its folder: docs/checks.md)" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-checks-pick="1">Choose…</button><button class="btn small" data-lp-checks-copy="1">Copy template</button></div>
    <div class="lp-hint">${f.checks?.trim() ? "Each problem goes to the Desk lead under the name of the check it breaks; one that fits no check comes as new." : "Optional: a page in its folder listing what must work, one check a line (- send-long: what must work). Each problem then comes under its check's name."}</div>`;
}

/** A loop that tells the Desk lead (#1407): a log Cue reads itself each run from where it stopped, and its rules, one
 *  a line; each rule's lines come as one problem with a count and the first and last time. */
function lpWatchHtml(f) {
  return `<div class="lp-line"><label class="lp-hint" for="lp-watch-log">Log to watch</label><input id="lp-watch-log" class="lp-f lp-mono lp-cwd" data-lp="watchLog" value="${esc(f.watchLog || "")}" placeholder="None (or a log: ~/Library/Logs/Cue/sends.log)" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-watch-pick="1">Choose…</button></div>
    <textarea id="lp-watch-rules" class="lp-f lp-mono lp-grow" data-lp="watchRules" rows="${Number(lpRows(f.watchRules || "", 2))}" aria-label="Log rules" placeholder="One rule a line: a name, a pattern, and a limit when a number in the line counts&#10;slow-send: total=(\\d+)ms > 10000&#10;never-taken: taken=never" spellcheck="false">${esc(f.watchRules || "")}</textarea>
    <div class="lp-hint">Optional: each run Cue reads only what the log added since the last one. Each rule's lines come to the Desk lead as one problem, with how many, the first and last time and one sample.</div>`;
}

/** Choose… for the log to watch: a file, kept as its path from the loop's folder when it's inside it. */
async function lpPickWatchLog(f) {
  let path = "";
  try { path = (await invoke("pick_file", { prompt: "Choose the log to watch" })) || ""; } catch (e) { return toast(`Couldn't open the file picker: ${e}`); }
  if (!path || lp !== f) return;
  const cwd = (f.cwd || lpCwd(f.project) || "").replace(/\/+$/, "");
  f.watchLog = cwd && path.startsWith(`${cwd}/`) ? path.slice(cwd.length + 1) : path;
  renderMain();
}

/** Choose… for the checks page: a file, kept as its path from the loop's folder when it's inside it. */
async function lpPickChecks(f) {
  let path = "";
  try { path = (await invoke("pick_file", { prompt: "Choose the loop's checks page" })) || ""; } catch (e) { return toast(`Couldn't open the file picker: ${e}`); }
  if (!path || lp !== f) return;
  const cwd = (f.cwd || lpCwd(f.project) || "").replace(/\/+$/, "");
  f.checks = cwd && path.startsWith(`${cwd}/`) ? path.slice(cwd.length + 1) : path;
  renderMain();
}

async function lpPickFolder(prompt) {
  try { return (await invoke("pick_folder", { prompt })) || ""; } catch (e) { toast(`Couldn't open the folder picker: ${e}`); return ""; }
}

/** Choose folder… on a loop whose folder Cue couldn't find: the folder picked is kept on the loop, and it starts there. */
async function lpChooseFolder(id) {
  const l = (loopsList || []).find((x) => x.id === id);
  const dir = await lpPickFolder(`Choose the folder for ${l?.project || "this loop"}`);
  if (dir) return lpStart(id, dir);
}

async function lpAct(id, act, chatAfter) {
  const text = act === "fixes" ? lpFix?.text || "" : act === "answer" ? (lpAnswer?.id === id ? lpAnswer.text : "") : act === "more" ? lpRaise : act === "commit" && lpBranch?.id === id ? lpBranch.name
    : act === "usecheck" ? (lpCheckEdit?.id === id ? lpCheckEdit.text : (loopRuns || []).find((r) => r.id === id)?.proposed || "") : "";
  if (act === "usecheck" && !text.trim()) return toast("Write the command first, or let the reviewer judge");
  if (act === "answer" && !text.trim()) return toast("Write your answer first");
  try {
    toast(await invoke("loop_act", { id, act, text }));
    if (act === "fixes") lpFix = null;
    if (act === "discard") lpDiscArm = null;
    if (act === "commit") lpBranch = null;
    if (act === "more") lpRaise = "";
    if (act === "usecheck" || act === "judge") lpCheckEdit = null;
    if (act === "answer" || act === "check") lpAnswer = null;
    // Take over: you drive its lead, in its chat.
    if (act === "takeover") return setActive(null, chatAfter || (loopRuns || []).find((r) => r.id === id)?.session_id);
  } catch (e) { toast(`Couldn't ${act === "fixes" ? "send the fixes" : act}: ${e}`); }
  renderMain();
}

/** Pause or resume a loop's schedule (it keeps its times). */
async function lpPauseSchedule(id) {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l?.schedule) return;
  try {
    await invoke("loop_save", { l: { ...l, schedule: { ...l.schedule, paused: !l.schedule.paused } } });
    toast(l.schedule.paused ? "Its schedule runs again" : "Schedule paused");
  } catch (e) { toast(`Couldn't change it: ${e}`); }
  loopsRead();
}

/** Now's Changed (#959): each file the run changed, in plain type, a click opening its diff over the page. */
function lpvChangedFiles(r) {
  const files = r.changes.files, more = files.length - 8;
  return `<div class="lpv-files">${files.slice(0, 8).map((f, n) => `<button class="lpv-file" data-lp-file="${esc(r.id)}" data-lp-n="${n}">${esc(f.path)}</button>`).join("")}${more > 0 ? `<div class="lpv-meta">and ${more} more</div>` : ""}</div>`;
}
/** Run id → { key, files (null while read), all }: what the run itself changed (lpRunOwn), read again as its round,
 *  state or step moves on. */
const lpOwn = new Map();
/** Runs whose Files tab shows every file, after "and N more files ›". */
const lpvFilesAll = new Set();
/** What run `r` itself changed since it began (#983): its folder's diff since then (loop_run_diff), without the files
 *  another session working in the same folder edited, as that session's log says, unless the run's own session edited
 *  them too. A loop does much of its work through its crew and shell commands, which its own log doesn't name, so
 *  what's left of the folder's diff is the loop's; in a folder of its own, all of it. Where git can't be read here (a
 *  run on another machine), the files Cue counted, without their lines. `all`: the folder's whole diff. */
async function lpOwnRead(r) {
  const root = (r.base?.root || r.cwd || "").replace(/\/$/, ""), sessions = [...(state.sessions || []), ...(state.live || [])];
  const inFolder = (q) => q.transcript_path && !q.machine && (q.cwd || "").replace(/\/$/, "") !== "" && (q.cwd === root || (q.cwd || "").startsWith(`${root}/`));
  const own = sessions.find((q) => q.session_id === r.session_id);
  const others = [...new Map(sessions.filter((q) => q.session_id !== r.session_id && inFolder(q)).map((q) => [q.session_id, q])).values()].slice(0, 12);
  const edits = (q) => invoke("diff_git", { op: "edited", folder: q.cwd || root, machine: null, against: null, path: null, transcript: q.transcript_path })
    .then((x) => (x.files || []).map((f) => f.path || ""), () => []);
  const [text, mine, theirs] = await Promise.all([invoke("loop_run_diff", { id: r.id }), own?.transcript_path ? edits(own) : [], Promise.all(others.map(edits))]);
  const all = text ? diffParse(text).files : (r.changes?.files || []).map((c) => ({ lines: [], isNew: false, ...c }));
  const hit = (paths, f) => paths.some((p) => p === `${root}/${f.path}` || p.endsWith(`/${f.path}`));
  const other = theirs.flat();
  return { files: all.filter((f) => hit(mine, f) || !hit(other, f)), all };
}
/** Run `r`'s own changes (lpOwnRead), read once per round, state and step, the page drawn again once read. */
function lpRunOwn(r) {
  const key = JSON.stringify([r.round, r.status, r.step || "", r.changes?.files?.length || 0]), had = lpOwn.get(r.id);
  if (had?.key === key) return had;
  const rec = { key, files: had?.files || null, all: had?.all || [] };
  lpOwn.set(r.id, rec);
  lpOwnRead(r).then((got) => Object.assign(rec, got), () => { rec.files = rec.files || []; })
    .then(() => { if (lpOwn.get(r.id) === rec && view === "loops") renderMain(); });
  return rec;
}
/** The loop's Files tab (#983): what the run itself changed since it began, biggest first as the Desk lists files,
 *  a click on one opening it over the page (lpShowFile), "and N more files ›" showing the rest here. */
function lpvFilesTab(r) {
  if (!r.base) return `<div class="dk-quiet">Its folder isn't a git repo with a commit, so Cue can't say what it changed.</div>`;
  const o = lpRunOwn(r);
  if (!o.files) return deskPsec("Changed since it began", `<div class="ib-dim">Reading git…</div>`, "dk-pfiles");
  if (!o.files.length) return `<div class="dk-quiet">It hasn't changed a file since it began.</div>`;
  const files = deskBySize(o.files), id = esc(r.id);
  return deskPsec(`Changed since it began · ${files.length}`, fileListHtml(files, { attrs: (n) => `data-lp-file="${id}" data-lp-path="${esc(files[n].path)}"`,
    more: `data-lp-files-all="${id}"`, max: lpvFilesAll.has(r.id) ? files.length : DESK_PFILES }), "dk-pfiles");
}
/** Run `id`'s changes since it began over the page (diff_overlay.js), `path` (else the first) picked: every Diff of
 *  a loop (its cards, its review, its round page), its Files tab and Now's Changed open here, read once per click.
 *  Its own files (lpOwnRead), biggest first, as its Files tab lists them; a file of Changed that another session made
 *  opens among the folder's whole diff. Never the session's Files tab, which counts from the session's latest turn,
 *  not from the run's start, so it read "No files changed" for a loop that had. */
async function lpShowFile(id, path = "") {
  const r = (loopRuns || []).find((x) => x.id === id);
  if (!r) return;
  if (!r.base) return toast("Its folder isn't a git repo with a commit, so Cue can't say what it changed");
  let got;
  try { got = await lpOwnRead(r); } catch (e) { return toast(`Couldn't read its changes: ${e}`); }
  const own = deskBySize(got.files), files = !path || own.some((f) => f.path === path) ? own : deskBySize(got.all);
  if (!files.length) return toast("It hasn't changed a file since it began");
  diffOverlay(lpRunName(r), "Changed since it began", files, Math.max(0, files.findIndex((f) => f.path === path)));
}

// ---------- on the Board (G17) and in a chat's ⋯ (G18) ----------
/** The run session `sid` leads, while it's running (or paused). */
const lpRunOf = (sid) => (loopRuns || []).find((r) => r.session_id === sid && lpLive(r));

/** On a session's card, under its name: the loop it leads, led by the loop icon (turning while the run is
 *  under way), opening the run in Loops; then its rounds as dots, and what it has spent. */
function lpChip(sid) {
  const r = lpRunOf(sid);
  if (!r) return "";
  const said = [lpRoundWords(r), lpSpent(r) ? lpUsd(lpSpent(r)) : ""].filter(Boolean).join(" · ");
  return `<div class="lp-chip-line"><button class="lp-chip" data-lp-goto="${esc(r.id)}">${lpIcon(13, LP_ACTIVE.includes(r.status))}<span class="lp-chip-t">${esc(lpRunName(r))}</span><span>›</span></button></div>
    <div class="lp-arow">${lpDots(r)}<span>${esc(said)}</span></div>`;
}

/** The loop icon before a run's name on a card, in place of the word "loop": small, inline, named for a screen reader. */
const lpMarkIc = (moving = false) => `<span class="lp-name-ic" role="img" aria-label="loop">${lpIcon(13, moving)}</span>`;

/** The Board's Loops drawer, under Sessions with Desks, Starred and Recently answered (#1113): each loop a line that
 *  opens it in Loops, its run's state beside its name; the latest few only (board.js drawerRecent). Loops never show as cards on the Board: what a run asks waits
 *  on its own page and the Loops tab. Shown in the project being looked at only. */
function lpBoardDrawer() {
  if (loopsList === null) loopsRead();
  if (loopRuns === null) return "";
  const es = lpEntries().filter((e) => inProj(e.project));
  if (!es.length) return "";
  const line = (e) => `<button class="dkw-line lp-bline" data-lp-line="${esc(e.key)}">${lpIcon(12, !!e.r && LP_ACTIVE.includes(e.r.status))}<b class="dkw-nm">${esc(e.name)}</b>`
    + `<span class="dkw-line-n">${esc(lpRowWords(e))}</span><span aria-hidden="true">›</span></button>`;
  if (!drawerOpen("loops")) drawerForget("loops");
  // Latest first by when its run last moved (a loop never run: when it was saved).
  const at = (e) => (e.r ? e.r.updated_ms || e.r.ended_ms || e.r.created_ms : e.loop?.updated_ms) || 0;
  return drawerHtml("loops", "LOOPS", String(es.length), () => {
    const shown = drawerRecent("loops", es, (e) => e.key, at);
    return `<div class="dkw-lines">${shown.map(line).join("")}${drawerMore(es.length - shown.length, "loops", "in Loops")}</div>`;
  });
}
/** A line of the Board's Loops drawer clicked: its run that matters in Loops, or the loop's page when it never ran. */
function lpOpenLine(key) {
  const e = lpEntries().find((x) => x.key === key);
  if (!e) return;
  if (e.r) return lpGoto(e.r.id);
  lp = null; view = "loops"; lpPick(e.key); renderMain();
}

/** The loop's record card in a chat (the Loops canvas, row F): the run this session leads, under way or waiting on
 *  you, drawn at the top of its chat. A run started from a draft in this chat stays in that draft's card instead (one
 *  card, never two). */
function lpChatCard(sid) {
  const r = lpChatRun(sid);
  return r ? lpRecRun(r, sid, "", { top: true }).replace('class="lp-rec run"', 'class="lp-rec run lp-rec-top"') : "";
}
/** The run whose card sits at the top of chat `sid` (lpChatCard), or null. */
function lpChatRun(sid) {
  const r = (loopRuns || []).find((x) => x.session_id === sid && (lpLive(x) || lpNeeds(x)));
  if (!r) return null;
  if (loopsList === null) loopsRead();
  // A draft adopts its run as its card is drawn, after this one: adopt here too, or the run shows twice until a redraw.
  const ownsRun = (d) => { if (!d.run && !d.starting) d.run = lpDraftAdopt(d); return d.run?.id === r.id; };
  return [...lpDraftById.values()].some((d) => d.sid === sid && !d.hidden && ownsRun(d)) ? null : r;
}
/** The Setup tab of chat `sid` (#1698, the canvas's option C): what its top card's run runs with (Instructions to
 *  Once it passes, the instructions whole) and Edit, the page the card no longer holds; "" when it has no top card. */
function lpChatSetup(sid) {
  const r = lpChatRun(sid);
  return r ? `<div class="lp-setup">${lpRecGrid(lpRunVals(r, sid))}${lpRecEditHtml(r, sid)}</div>` : "";
}
/** Edit, while run `r` is live and its loop is known: its changes apply from the next round. */
const lpRecEditHtml = (r, sid) => (lpLive(r) && lpLoopOf(r) ? `<div class="lp-rec-edit"><button class="btn small" data-lp-pop="run|${esc(r.id)}|${esc(sid)}">Edit</button><span class="lp-hint">changes apply from the next round</span></div>` : "");
/** The Edit popup (lp.pop set) after every draw. It lives in its own host at the page's end, not in the chat: the
 *  chat pane isolates its layers (chat.css), so anything drawn in it stays under the board beside it. It covers the
 *  window, so nothing else opens under it; Escape, × or Cancel close it. */
function lpPopSync() {
  const html = lp?.pop ? lpPopup() : "";
  let host = document.getElementById("lp-pop-host");
  if (!host) { if (!html) return; host = document.createElement("div"); host.id = "lp-pop-host"; document.body.appendChild(host); }
  if (host._html === html) return;
  host._html = html;
  const t = document.createElement("div");
  t.innerHTML = html;
  // The same popup redrawn: patched in place (Cue's morph, chat/patch.js), so the cursor and what's typed stay.
  if (host.childNodes.length === 1 && t.childNodes.length === 1 && typeof morph === "function") morph(host.firstChild, t.firstChild);
  else host.replaceChildren(...t.childNodes);
}
/** Every draw syncs the popup after it: renderMain wrapped the first time the popup opens (Cue's app/render.js loads
 *  after this file, so it can't be wrapped as this file loads). */
let lpPopHooked = false;
function lpPopHook() {
  if (lpPopHooked) return;
  lpPopHooked = true;
  const own = renderMain;
  renderMain = (...a) => { const v = own(...a); lpPopSync(); return v; };
}

/** How it asks before a step it can't take back, in a few words. */
const LP_ASKS = { oneway: "asks before one-way steps", every: "asks every time", none: "never asks" };
/** Its "done when" only says its check passes ("`npm test` passes"): the row says that once, not twice. */
const lpSaysCheck = (done, check) => done.replace(/[`.]/g, "").trim().toLowerCase() === `${check} passes`.toLowerCase();
/** What a loop runs with, as the record card's grid: Instructions, Done when, Where, May touch, Gives up at, Once it
 *  passes (Runs when it repeats; First: a draft's setup steps). `v`: the values, from a run or a draft. */
function lpRecGrid(v) {
  const row = (k, html) => (html ? `<span class="lp-kv-k">${esc(k)}</span><span class="lp-kv-v">${html}</span>` : "");
  const scope = (Array.isArray(v.scope) ? v.scope : String(v.scope || "").split(",")).map((x) => String(x).trim()).filter(Boolean);
  const n = v.rounds;
  // On Codex (#1713): no spend limit, as it reports no cost; what it used is counted in tokens (the live line).
  const spend = v.agent === "codex" ? "no spend limit (Codex doesn't report cost)" : lpUsd(v.spend);
  const limits = `${n === 1 ? "1 round" : `${n} rounds`} · ${v.time} min · ${spend} · ${LP_ASKS[v.decide] || LP_ASKS.oneway}`;
  return `<div class="lp-kv">${[
    row("Instructions", `<span class="lp-rec-goal">${esc(v.goal || "Not said yet: Edit to say it.")}</span>`),
    row("Done when", v.check ? `<span class="lp-mono">${esc(v.check)}</span> passes${v.done && !lpSaysCheck(v.done, v.check) ? ` · ${esc(v.done)}` : ""}` : esc(v.done || "Not said yet: Edit to say it.")),
    row("Where", v.where),
    row("May touch", scope.length ? scope.map((x) => `<span class="lp-mono">${esc(x)}</span>`).join(", ") : "anywhere in its folder"),
    row("Gives up at", esc(limits)),
    row("Once it passes", v.green === "commit" ? "commits on its branch" : "waits for you"),
    row("Runs", v.when ? esc(v.when) : ""),
    row("First", v.first || ""),
  ].join("")}</div>`;
}
/** A run's values for the grid: the run's own copy first, then its loop's. */
function lpRunVals(r, sid) {
  const l = lpLoopOf(r);
  return { goal: r.goal || l?.goal, check: r.check_cmd ?? l?.check_cmd, done: r.done_when || l?.done_when, scope: r.scope || l?.scope, rounds: r.max_rounds || l?.max_rounds || LP_ROUNDS,
    time: r.time_min || l?.time_min || LP_TIME, spend: r.spend_usd || l?.spend_usd || LP_SPEND, decide: l?.decide || r.decide, green: r.on_green || l?.on_green, when: l ? lpWhen(l) : "",
    // What its lead is (#1713): its session's agent, else the loop's.
    agent: sessionOf(r.session_id)?.harness || lpAgentOf(l?.agent),
    where: `${r.session_id === sid ? "this chat" : "its own session"}${r.cwd ? ` · <span class="lp-mono">${esc(r.cwd)}</span>` : ""}` };
}
/** A small bar for the live line. */
const lpRecBar = (part) => `<span class="lp-rec-bar"><i style="width:${Math.round(Math.min(1, Math.max(0, part || 0)) * 100)}%"></i></span>`;
/** The live line: "Round 2 of 5 · last check 10 of 12 · 31/45 min [bar] · $3.20/$10 [bar]". */
function lpRecLive(r) {
  const rd = lpvLastRd(r), check = rd ? lpvCheckShort(rd).replace(/ pass$/, "") : "", mins = Math.round((r.clock_ms || 0) / 60000);
  const parts = [`Round <b>${r.round || 0}</b> of ${r.max_rounds}`];
  if (check) parts.push(`last check <b>${esc(check)}</b>`);
  if (r.time_min) parts.push(`<b>${mins}</b>/${r.time_min} min${lpRecBar(mins / r.time_min)}`);
  if (r.spend_usd) parts.push(`<b>${esc(lpUsd(lpSpent(r) || 0))}</b>/${esc(lpUsd(r.spend_usd))}${lpRecBar((lpSpent(r) || 0) / r.spend_usd)}`);
  // A Codex lead (#1713): no cost to show, its tokens instead ("1.2M tokens").
  else if (lpRunOnCodex(r)) parts.push(`<b>${esc(lpTokens(r.tokens))}</b> tokens`);
  return `<div class="lp-rec-live">${parts.map((x) => `<span>${x}</span>`).join('<span class="lp-rec-dot">·</span>')}</div>`;
}
/** The record card of run `r` in chat `sid` (a draft's card once started: `draftId`): its state, name, when it started,
 *  Open the run ›, Pause / Resume and Stop; the live line; then what it runs with, and Edit (from the next round).
 *  `top`: the card at the top of its chat, which stops at the live line: the rest is its Setup tab (lpChatSetup). */
function lpRecRun(r, sid, draftId = "", { top = false } = {}) {
  const took = r.status === "paused" && /took over/.test(r.why || "");
  const needs = lpNeeds(r), live = lpLive(r);
  // Named for the loop: the chat's own Stop (its turn) sits beside this card and does something else.
  const named = (b, label) => b.replace("<button ", `<button aria-label="${esc(label)}" `);
  const stop = named(lpBtn(r, "stop", "Stop", "small deny"), "Stop the loop");
  const acts = needs ? `<button class="btn small primary" data-lp-goto="${esc(r.id)}">${r.status === "green" ? "Review ›" : "Open the run ›"}</button>`
    : r.status === "paused" ? `${named(lpBtn(r, "resume", "Resume", "small primary"), "Resume the loop")}${stop}`
    : live ? `${r.status === "working" || r.status === "limited" ? named(lpBtn(r, "pause", "Pause", "small"), "Pause the loop") : ""}${stop}` : "";
  const why = took ? "You took over: what you type here goes to the loop's lead. Resume runs the check on what's there and carries on."
    : r.status === "stopped" || r.status === "reported" ? r.why || "Stopped." : r.status === "green" ? "All checks pass: ready to review." : r.status === "paused" ? r.why || "Paused." : r.step || "";
  const pill = took ? lpStatePill(r, "paused · you're driving") : lpStatePill(r);
  const quiet = needs ? "" : `<button class="lp-link lp-rec-open" data-lp-goto="${esc(r.id)}">Open the run ›</button>`;
  const gridHtml = top ? "" : lpRecGrid(lpRunVals(r, sid));
  const restHtml = top ? "" : `<hr class="lp-rec-rule">${gridHtml}${lpRecEditHtml(r, sid)}`;
  return `<div class="lp-rec run" data-key="lp-rec-${esc(r.id)}" data-lp-rec="${esc(r.id)}"${draftId ? ` data-lp-draft-card="${draftId}"` : ""}>
    <div class="lp-rec-h">${pill}<b class="lp-rec-name">${lpMarkIc(LP_ACTIVE.includes(r.status))}${esc(lpRunName(r))}</b><span class="lp-hint">started ${lpClock(r.created_ms)}</span><span class="grow"></span>${quiet}${acts}</div>
    <div class="lp-rec-b">${lpRecLive(r)}${why ? `<div class="lp-rec-why">${esc(why)}</div>` : ""}${restHtml}</div></div>`;
}

/** Where: what a new session for the loop is (#1683, #1713): Claude Code, Pi or Codex. */
function lpAgentHtml(f) {
  const btnHtml = ([v, label]) => `<button class="${f.agent === v ? "on" : ""}" data-lp-set="agent:${esc(v)}" aria-pressed="${f.agent === v ? "true" : "false"}">${esc(label)}</button>`;
  const codexHtml = f.agent === "codex" ? `<div class="lp-hint lp-codex-spend">${esc(LP_CODEX_NO_SPEND)}</div>` : "";
  return `<div class="lp-line"><span class="lp-hint">Runs on</span><div class="lp-seg">${LP_AGENTS.map(btnHtml).join("")}</div></div>${codexHtml}`;
}

/** ⋯ → Make this a loop… (a hosted Claude Code, Pi or Codex chat on this Mac), or Make this team a loop… on a lead with a team. */
function lpMenuItem(sid, s) {
  if (!s || !LP_LEADS.includes(s.harness) || !s.hosted || s.machine || lpRunOf(sid)) return "";
  const team = (s.team || []).length > 0;
  return `<button data-lp-draft="${esc(sid)}">${team ? "Make this crew a loop…" : "Make this a loop…"}<span>${team ? "Its crew become the loop's steps, each with its files; Cue drives the rounds" : "Drafts a loop from this chat: the goal, a check it ran, the files it changed"}</span></button>`;
}

/** A run opened, from anywhere (the chat's loop card, the Board's chip, a Waiting card, the waiting chip, Start): the
 *  Loops view with its loop picked and that run on its page (#300: a loop never takes the whole window). A run of a
 *  loop that's no longer saved is picked as its own row. */
function lpGoto(id) {
  const r = (loopRuns || []).find((x) => x.id === id);
  if (!r) return;
  // The saved loops not read yet (Loops not visited: a notification, #317): picked once they are, by its loop's key, or
  // the pick would go by the run's own key and drop when the list comes.
  if (loopsList === null) { loopsRead(); lpGotoAfterRead = id; view = "loops"; return renderMain(); }
  const e = lpEntries().find((x) => x.runs.some((y) => y.id === id));
  lp = null; view = "loops";
  lpPick(e?.key || r.id);
  if (e && e.r?.id !== id) { lpRunPick = id; lpTab = "rounds"; }
  renderMain();
}

/** The draft from a chat (or a lead's team) opens New loop; nothing starts until you press Start. */
async function lpDraft(sid) {
  try {
    const d = await invoke("loop_draft", { sessionId: sid });
    if (typeof moreFor !== "undefined") moreFor = null;
    lpOpen(d);
  } catch (e) { toast(`Couldn't draft it: ${e}`); }
}

// ---------- a loop a session drafted in its reply ----------
// A hosted session asked for a loop writes one ```cue-loop block (a JSON object) in its reply. The block is taken out
// of the text as drawn and a card is drawn after the reply: every field, the setup steps Cue runs before it starts,
// and Start loop / Edit / Not now (src-tauri/src/hub/loops: loop_draft_steps, loop_start_draft).

/** Each draft seen in a reply, by session and draft: { id, sid, draft, steps (null: not asked yet; "asking"; or the
 *  Mac's answer), starting, checking (Check again), error (what stopped Start), ready (Check again's answer), run (once
 *  started), hidden (Not now), at (when the newest message carrying it was written) }.
 *  SHORTCUT: kept in memory only, so a reload forgets which drafts were started (lpDraftAdopt finds the run again).
 *  Not now is kept across launches (lpDraftAway). */
const lpDrafts = new Map(), lpDraftById = new Map();
let lpDraftN = 0;

/** Drafts put away with Not now (#978), kept across launches: by chat and the draft itself ("sid\nhash of its block"),
 *  when. That card stays away, and the same block in that chat written by then; another card of that chat, a loop of
 *  the same name too, stays (#1686: keyed by the loop's name, Not now on one card hid every same-named card above the
 *  press); the same block written after it (offered anew) shows. Kept under a new key: the old one held names only. */
const LP_AWAY_KEY = "cue.loops.draftsAway.v2";
const lpAway = (() => { try { const o = JSON.parse(localStorage.getItem(LP_AWAY_KEY)); return o && typeof o === "object" ? o : {}; } catch { return {}; } })();
/** A short, stable hash of `s` (FNV-1a, 32 bits) with its length, so 300 kept entries stay small. */
const lpHash = (s) => { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193); return `${(h >>> 0).toString(36)}.${s.length}`; };
const lpAwayKey = (sid, draft) => `${sid}\n${lpHash(JSON.stringify(draft))}`;
/** Whether draft `d`, in a message written at `at` (ms; 0 when not known), was put away. */
const lpDraftAway = (d, at) => { const t = lpAway[lpAwayKey(d.sid, d.draft)]; return !!t && t >= (at || 0); };
/** Puts draft `d`'s loop away in its chat, and keeps that (the newest 300). */
function lpDraftPutAway(d) {
  d.hidden = true;
  lpAway[lpAwayKey(d.sid, d.draft)] = Math.max(now(), d.at || 0);
  const keep = Object.entries(lpAway).sort((a, b) => b[1] - a[1]).slice(0, 300);
  for (const k of Object.keys(lpAway)) delete lpAway[k];
  Object.assign(lpAway, Object.fromEntries(keep));
  try { localStorage.setItem(LP_AWAY_KEY, JSON.stringify(lpAway)); } catch {}
}

/** The last ```cue-loop block of `text` that stands on its own (not inside another fenced block, where it's an
 *  example): { draft, start, end } (where the block sits in the text), or null when there's none, it isn't closed,
 *  or it isn't a JSON object. The fences are walked as Markdown has them: a fence opens with three or more ` or ~
 *  (up to 3 spaces in) and closes with a line of at least as many of the same, nothing after them; inside a block
 *  every other line, a ```cue-loop too, is only text. */
function lpDraftBlock(text) {
  let at = 0, open = null, last = null;
  for (const line of text.split("\n")) {
    const end = at + line.length;
    const f = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line);
    if (!open) {
      // A ` fence's info string can't hold a backtick (that line is text, not a fence).
      if (f && !(f[1][0] === "`" && f[2].includes("`"))) open = { mark: f[1], info: f[2].trim().split(/\s+/)[0], start: at, body: end + 1 };
    } else if (f && f[1][0] === open.mark[0] && f[1].length >= open.mark.length && !f[2].trim()) {
      if (open.info === "cue-loop") last = { start: open.start, end, body: text.slice(open.body, at - 1) };
      open = null;
    }
    at = end + 1;
  }
  if (!last) return null;
  try {
    const draft = JSON.parse(last.body);
    if (!draft || typeof draft !== "object" || Array.isArray(draft)) return null;
    return { draft, start: last.start, end: last.end };
  } catch { return null; }
}

/** A reply's text with its cue-loop block taken out (as it's drawn, read aloud or sent on), and the draft in it, if
 *  any. Reads the text only: nothing is kept or asked. */
function lpDraftStrip(text) {
  const t = String(text || ""), b = lpDraftBlock(t);
  if (!b) return { text, draft: null };
  return { text: `${t.slice(0, b.start).replace(/\s+$/, "")}\n\n${t.slice(b.end).replace(/^\s+/, "")}`.trim(), draft: b.draft };
}

/** A reply as drawn: the cue-loop block out of its text, and the draft's card after it (what only reads the text
 *  calls addOn.plain instead: no card, nothing kept). `at`: when the reply was written (ms), for Not now (lpDraftAway). */
function lpReply(sid, text, at = 0) {
  const { text: rest, draft } = lpDraftStrip(text);
  if (!draft) return { text, after: "" };
  const key = `${sid}\n${JSON.stringify(draft)}`;
  let d = lpDrafts.get(key);
  if (!d) {
    d = { id: `d${++lpDraftN}`, sid, draft, steps: null, starting: false, checking: false, error: "", ready: "", prog: null, run: null, hidden: false, seen_ms: now(), at: 0 };
    lpDrafts.set(key, d);
    lpDraftById.set(d.id, d);
  }
  d.at = Math.max(d.at, at || 0);
  return { text: rest, after: lpDraftAway(d, at) ? "" : lpDraftCard(d) };
}

/** The draft's setup steps as the Mac counts them (asked once per draft); the draft's own until it answers. */
function lpDraftSteps(d) {
  const own = (Array.isArray(d.draft.setup) ? d.draft.setup : []).map((s) => ({ run: s?.run || "", in: s?.in || "", why: s?.why || "", one_way: null }));
  if (!own.length) return own;
  if (d.steps === null) {
    d.steps = "asking";
    invoke("loop_draft_steps", { draft: d.draft })
      .then((s) => { d.steps = Array.isArray(s) ? s : own; })
      .catch(() => { d.steps = own; })
      .finally(() => renderMain());
  }
  return Array.isArray(d.steps) ? d.steps : own;
}

/** The draft's decisions setting as the form has it. */
const lpDraftDecide = (v) => ({ "one-way": "oneway", oneway: "oneway", every: "every", none: "none" })[v] || "oneway";
const lpNum = (v, dflt) => (Number(v) > 0 ? Number(v) : dflt);

/** A draft's schedule as a loop keeps it ({ every, at_min, day }), when it asks to repeat;
 *  null: it runs once. */
function lpDraftSchedule(x) {
  const every = x.schedule?.every;
  if (!["once", "daily", "weekly", "head"].includes(every)) return null;
  const at = x.schedule.at || "02:00";
  return { every, at_min: lpMins(at), day: Number(x.schedule.day ?? 1), at_ms: every === "once" ? lpOnceAt(at) : 0, paused: false };
}

/** The limits as one sentence: "At most 5 rounds, 90 min, $15. Asks before anything goes live.", after when it runs
 *  for a draft that repeats ("Runs every day 02:00."). */
function lpLimits(x) {
  const n = lpNum(x.rounds, LP_ROUNDS), sch = lpDraftSchedule(x);
  return `${sch ? `Runs ${lpWhen({ schedule: sch })}. ` : ""}At most ${n === 1 ? "1 round" : `${n} rounds`}, ${lpNum(x.time_min, LP_TIME)} min of work${lpAgentOf(x.agent) === "codex" ? "" : `, ${lpUsd(lpNum(x.spend_usd, LP_SPEND))}`}.${lpDraftDecide(x.decisions) === "none" ? "" : " Asks before anything goes live."}`;
}

/** Where a draft works, in plain words: a copy (a new worktree its setup makes), live code untouched; or its folder. */
function lpDraftWhere(x) {
  const proj = x.project ? projLabel(x.project) : "the project";
  const wt = (Array.isArray(x.setup) ? x.setup : []).some((st) => /\bgit\s+worktree\s+add\b/.test(st?.run || ""));
  const base = String(x.folder || "").replace(/\/+$/, "").split("/").pop();
  if (wt) return `<span>In a copy of ${esc(proj)} (a new worktree${base ? `, <b>${esc(base)}</b>` : ""}). Your live code isn't touched until you commit it.</span>`;
  return x.folder ? `<span>In ${esc(proj)}'s folder, <span class="lp-mono">${esc(x.folder)}</span>.</span>` : `In ${esc(proj)}'s folder on this Mac.`;
}

/** A run this draft started, found again once the window forgot it (a reload): its chat's run with the same goal,
 *  under way or waiting on you, or started since the draft was first shown. An old ended run with that goal isn't
 *  this draft's: the draft keeps Start loop. */
const lpDraftAdopt = (d) => (loopRuns || []).find((r) => (r.from === d.sid || r.session_id === d.sid) && r.goal && r.goal === d.draft.goal
  && (lpLive(r) || lpNeeds(r) || (r.created_ms || 0) >= d.seen_ms)) || null;

/** The loop card after a reply (row F): one record card. Before Start: the drafted values, Start loop, Edit (the form
 *  as a popup) and Not now. Once started, the same card follows its run (lpRecRun). */
function lpDraftCard(d) {
  if (!d.run && !d.starting) d.run = lpDraftAdopt(d);
  if (d.run) return lpRecRun((loopRuns || []).find((x) => x.id === d.run.id) || d.run, d.sid, d.id);
  const x = d.draft;
  const steps = lpDraftSteps(d);
  const asking = d.steps === "asking";
  const oneWay = steps.some((s) => s.one_way?.length);
  // Start runs its setup and its check once first; stopped, Start stays off until Check again finds it ready.
  const why = d.error.replace(/^Not ready: /, "");
  const err = d.error ? `<div class="lp-derr"><span class="lp-err">Not ready.</span>${why.includes("\n") ? `<pre class="lp-out">${esc(why)}</pre>` : `<span class="lp-hint">${esc(why)}</span>`}</div>` : "";
  const ready = d.ready ? `<div class="lp-dready"><b>Ready:</b> <span class="lp-hint">${esc(d.ready)}</span></div>` : "";
  // One line of text: the step's why, its one-way reasons when it has any, then show (its command). A step that can be
  // undone isn't labelled: only one-way steps are, and a long why wraps with show at its end, never on a line alone.
  const step = (s, i) => `<div class="lp-dstep"><div class="lp-dstep-why">${s.one_way?.length ? `<span class="lp-kind ow">one-way</span> ` : ""}${esc(s.why || "A setup step")}${s.one_way?.length ? ` <span class="lp-hint">${esc(s.one_way.join("; "))}</span>` : ""} <span class="lp-hint">· ${lpShowLink(`${d.id}:step${i}`)}</span></div>${lpShowBody(`${d.id}:step${i}`, `<div class="lp-code">${esc(s.run)}</div>`)}</div>`;
  const sch = lpDraftSchedule(x);
  const v = { goal: x.goal, check: x.check, done: x.done_when, scope: x.scope, rounds: lpNum(x.rounds, LP_ROUNDS), time: lpNum(x.time_min, LP_TIME), spend: lpNum(x.spend_usd, LP_SPEND),
    decide: lpDraftDecide(x.decisions), green: x.on_green, when: sch ? lpWhen({ schedule: sch }) : "", where: lpDraftWhere(x), first: steps.map(step).join(""), agent: lpDraftAgent(d) };
  return `<div class="lp-rec draft" data-key="lp-rec-${d.id}" data-lp-draft-card="${d.id}">
    <div class="lp-rec-h"><span class="lp-rec-tag">draft</span><b class="lp-rec-name">${lpMarkIc()}${esc(lpName(x))}</b><span class="lp-hint">not started</span></div>
    <div class="lp-rec-b">${x.summary ? `<div class="lp-dsum">${esc(x.summary)}</div>` : ""}${lpRecGrid(v)}
    <div class="lp-acts lp-dacts">${lpDraftGo(d, asking, oneWay)}<button class="btn small" data-lp-dedit="${d.id}">Edit</button><span class="grow"></span><button class="btn small lp-rec-quiet" data-lp-dhide="${d.id}">Not now</button></div>${lpDraftProgHtml(d)}${err}${ready}</div>
  </div>`;
}

/** The card's Start, and Check again in front of it while Start is stopped (an error, no ready answer since). */
function lpDraftGo(d, asking, oneWay) {
  const busy = d.starting || d.checking;
  const stopped = !!d.error && !d.ready;
  const held = busy || asking || stopped;
  const start = `<button class="btn small ${stopped ? "" : "primary"} ${held ? "held" : ""}" data-lp-dstart="${d.id}" ${held ? 'aria-disabled="true"' : ""}>${d.starting ? "Checking…" : oneWay ? "Approve and start" : "Start loop"}</button>`;
  if (!stopped && !d.checking) return start;
  return `<button class="btn small primary ${d.checking ? "held" : ""}" data-lp-dcheck="${d.id}" ${d.checking ? 'aria-disabled="true"' : ""}>${d.checking ? "Checking…" : "Check again"}</button>${start}`;
}

/** "4m 12s": how long it has run, to the second. */
const lpTicking = (ms) => { const s = Math.max(0, Math.floor(ms / 1000)), m = Math.floor(s / 60); return m ? `${m}m ${String(s % 60).padStart(2, "0")}s` : `${s}s`; };

/** While Start or Check again waits (#1685): what it's running (a setup step or its check), the command, how long so
 *  far, and its output under show. "" when nothing is under way or the Mac hasn't said yet. */
function lpDraftProgHtml(d) {
  const p = (d.starting || d.checking) && d.prog;
  if (!p?.cmd) return "";
  const key = `${d.id}:prog`;
  const showHtml = lpShowLink(key, "show output"), outHtml = lpShowBody(key, `<pre class="lp-out"><span>${esc(p.tail || "Nothing written yet.")}</span></pre>`);
  return `<div class="lp-dprog"><div class="lp-dprog-h"><b>${esc(p.what || "Running")}</b>${p.why ? ` <span class="lp-hint">${esc(p.why)}</span>` : ""} <span class="lp-hint">· running ${esc(lpTicking(now() - (p.started_ms || now())))} · ${showHtml}</span></div><div class="lp-code">${esc(p.cmd)}</div>${outHtml}</div>`;
}

/** Asks the Mac what draft `d`'s Start or Check again is running, each second while it waits (the card redrawn each
 *  time, so its time ticks); stops by itself once it's over. */
function lpDraftWatch(d) {
  const tick = async () => {
    if (!(d.starting || d.checking)) { d.prog = null; return; }
    try { d.prog = await invoke("loop_draft_progress", { sessionId: d.sid }); } catch { /* the next tick asks again */ }
    if (!(d.starting || d.checking)) { d.prog = null; return; }
    renderMain();
    setTimeout(tick, 1000);
  };
  tick();
}

/** Check again: Cue runs the setup and the check once, starting nothing; ready, Start goes on (without running them
 *  again), else it says what's still wrong. */
async function lpDraftCheck(d) {
  if (d.checking || d.starting || d.run) return;
  const approve = lpDraftSteps(d).some((s) => s.one_way?.length);
  d.checking = true;
  renderMain();
  lpDraftWatch(d);
  try {
    d.ready = String(await invoke("loop_ready_draft", { sessionId: d.sid, draft: d.draft, approve }));
    d.error = "";
  } catch (e) { d.error = String(e).trim() || "it didn't say why"; d.ready = ""; }
  d.checking = false; d.prog = null;
  renderMain();
}

/** Start loop: Cue runs the setup steps and the check once, then saves the loop and starts it; a check that can't run
 *  stops it there. One-way steps go only with your approval. */
async function lpDraftStart(d) {
  if (d.starting || d.checking || d.run || d.steps === "asking" || (d.error && !d.ready)) return;
  const approve = lpDraftSteps(d).some((s) => s.one_way?.length);
  d.starting = true; d.error = "";
  renderMain();
  lpDraftWatch(d);
  try {
    // Tauri takes a command's arguments camelCased: Rust's session_id is sessionId here, as in Cue's own calls.
    const run = await invoke("loop_start_draft", { sessionId: d.sid, draft: d.draft, approve });
    d.run = run;
    if (run?.id) loopRuns = [run, ...(loopRuns || []).filter((r) => r.id !== run.id)];
    loopsRead();
  } catch (e) { d.error = String(e).trim() || "it didn't say why"; d.ready = ""; }
  d.starting = false; d.prog = null;
  // Started (from a Draft row on Loops or a chat's card, the lead's too): the new loop's page opens, picked in the list.
  if (d.run?.id) return lpGoto(d.run.id);
  renderMain();
}

/** A draft as the form takes a loop. */
const lpDraftLoop = (x) => ({ name: x.name || "", summary: x.summary || "", plan: Array.isArray(x.plan) ? x.plan : [], project: x.project || "", goal: x.goal || "", done_when: x.done_when || "", check_cmd: x.check || "", max_rounds: lpNum(x.rounds, LP_ROUNDS), time_min: lpNum(x.time_min, LP_TIME), spend_usd: lpNum(x.spend_usd, LP_SPEND), cwd: x.folder || "", agent: lpAgentOf(x.agent), decide: lpDraftDecide(x.decisions), report: x.report === true, checks: x.checks || "", watch_log: x.watch_log || "", watch_rules: x.watch_rules || "", sources: { goal: "drafted in the chat" }, schedule: lpDraftSchedule(x),
  scope: Array.isArray(x.scope) ? x.scope : String(x.scope || "").split(",").map((v) => v.trim()).filter(Boolean), on_green: x.on_green === "commit" ? "commit" : "wait",
  setup: (Array.isArray(x.setup) ? x.setup : []).map((st) => st?.run).filter(Boolean) });

/** The agent a draft runs on: the one it names, else its chat's own (a block with no agent in a Codex chat is a Codex
 *  loop, no spend limit; in a Pi chat a Pi one), as Start loop saves it (loop_from_chat.rs `chat_agent`, #1713). A draft
 *  saved from the form names its agent, "claude" too, so a Codex chat's draft moved to Claude Code stays there. */
function lpDraftAgent(d) {
  if (d.draft.agent) return lpAgentOf(d.draft.agent);
  const s = sessionOf(d.sid);
  return s?.hosted ? lpAgentOf(s.harness) : "";
}

/** Edit on a draft: the form as a popup over the chat, filled from the draft; Save changes keeps them in the draft
 *  (nothing is saved or started until Start loop). Its setup steps aren't run from the form: it says so under Where. */
function lpDraftEdit(d) {
  lpPopShow(lpFields(lpDraftLoop({ ...d.draft, agent: lpDraftAgent(d) }), state.sessions.find((s) => s.session_id === d.sid)?.project || ""), { sid: d.sid, kind: "draft", draftId: d.id });
}
/** Edit on a running loop's card: its loop in the popup; Save changes (loop_save_live) applies from the next round. */
function lpPopRun(id, sid) {
  const r = (loopRuns || []).find((x) => x.id === id), l = r && lpLoopOf(r);
  if (!l) { loopsRead(); return toast("Couldn't find the loop it runs yet: try again in a moment"); }
  const f = lpFields(l, l.project);
  f.cwdTyped = !!l.cwd;
  lpPopShow(f, { sid, kind: "run", runId: id });
}
/** The popup opens with form `f`. A New loop or Edit form open on the Loops tab is kept and comes back when the
 *  popup closes (lpPopClose), and so does the cursor, on the button that opened it. The popup never picks a check
 *  itself: a loop with none (its reviewer judges it) keeps none unless you pick one of those found. */
function lpPopShow(f, pop) {
  lpPopHook();
  // Its Edit button (WebKit doesn't focus a clicked button, so it's found by what it opens, not by the cursor).
  const back = pop.kind === "run" ? `[data-lp-pop="run|${CSS.escape(pop.runId)}|${CSS.escape(pop.sid)}"]` : `[data-lp-dedit="${CSS.escape(pop.draftId)}"]`;
  f.pop = { ...pop, keep: lp?.pop ? lp.pop.keep : lp, back };
  f.pickedCheck = true;
  lp = f;
  lpDelArm = null;
  lpFind();
  renderMain();
  document.getElementById("lp-goal")?.focus({ preventScroll: true });
}
/** The popup closes: the form it covered back (or none), the cursor back on the button that opened it. */
function lpPopClose(f = lp) {
  if (!f?.pop) return;
  if (lp === f) lp = f.pop.keep || null;
  renderMain();
  const back = f.pop.back && document.querySelector(f.pop.back);
  back?.focus({ preventScroll: true });
}
/** The popup over the chat: the form, dimmed behind. */
const lpPopup = () => `<div class="lp-pop" data-key="lp-pop">${lpForm()}</div>`;
/** The popup's run (kind run), as it is now. */
const lpPopRunOf = (f) => (f.pop?.kind === "run" ? (loopRuns || []).find((x) => x.id === f.pop.runId) || null : null);
/** The popup's line under its title. */
function lpPopWhat(f) {
  if (f.pop.kind === "draft") return "drafted in this chat · used when you start it";
  const r = lpPopRunOf(f);
  return r ? `${r.status === "paused" ? "paused" : "running"} · round ${r.round} of ${r.max_rounds} · changes apply from round ${r.round + 1}` : "changes apply from the next round";
}
/** Save changes on a draft's popup: the form's values back into the draft (its card shows them; Start loop uses them). */
function lpDraftSaveForm(f) {
  const d = lpDraftById.get(f.pop.draftId);
  if (!d) return;
  const x = d.draft;
  d.draft = { ...x, name: f.name.trim(), summary: f.summary.trim(), goal: f.goal.trim(), done_when: f.done.trim(), check: f.check.trim(), rounds: Number(f.rounds), time_min: Number(f.time),
    spend_usd: lpOnCodex(f) ? 0 : Number(f.spend.replace(/^\$/, "")), decisions: { oneway: "one-way", every: "every", none: "none" }[f.decide] || "one-way", folder: f.cwd || x.folder || "", project: f.project, agent: f.agent || "claude", report: f.report === "tell", checks: f.report === "tell" ? (f.checks || "").trim() : "",
    watch_log: f.report === "tell" ? (f.watchLog || "").trim() : "", watch_rules: f.report === "tell" ? (f.watchRules || "").trim() : "",
    scope: lpList(f.scope), on_green: f.green, schedule: ["once", "daily", "weekly", "head"].includes(f.every) ? { every: f.every, at: f.at, day: Number(f.day) } : null };
  // Changed, it's a new draft to Start: Start runs its setup and check again, so what stopped it before is cleared.
  d.error = ""; d.ready = "";
}
