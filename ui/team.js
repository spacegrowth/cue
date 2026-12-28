// ---------- a hosted lead's team: its crew as a tray on its message box (docs/dev/cue-teams.md §4) ----------
// Cue keeps the team from the lead's stream (hub/team/mod.rs: state.sessions[].team); this draws it. On the lead's title
// line, a chip for each crew member that needs you. On the message box, the crew's tray: closed, one line ("● Cue Crew ·
// 6 · hub needs you · 2 ready · 2 working  Handle it ▾ ▴"); open, the same tray grows upward with the members grouped by
// what you'd do: Needs you (a member's ask, its Deny and Allow on its row), Ready (its review back, one button that
// agrees with its line), Working (one line each, a plain Stop), then the finished ones folded into "N done ›". A finished
// one is reviewed by itself (hub/team/review.rs review_on_finish). Cue clears members by itself (a committed or set-aside one
// leaves the team). A member's name opens its menu (what it was asked, its full review, its diff).

/** The leads whose tray is open, and per member what's open under its row ("asked", "review"); the member whose menu
 *  is open (by its name). */
const mateOpenLeads = new Set();
const mateUnder = new Map();     // "sid|agent" → "asked" | "review" (its full review)
let mateMenu = null;             // "sid|agent"
const mateNotes = new Map();     // "sid|agent" → why its last button didn't go through (Commit on main, say)
let mateShow = null;             // "sid|agent": what just opened under its row, scrolled into the tray after the next draw
/** The leads whose finished members are unfolded, one line each. */
const mateDoneOpen = new Set();

/** A lead's crew as shown: not one carried over a handoff that changed nothing Cue can see (this lead never started it
 *  and has nothing of it to commit; Cue's crew tidy drops those too, sessions/team.rs drop_carried_without_work). */
const crewTeam = (sid) => (sessionOf(sid)?.team || []).filter((t) => !t.from || (t.files || []).length || t.worktree || t.stat);
/** A lead's teammates still in its team (not committed or set aside). */
const mateList = (sid) => crewTeam(sid).filter((t) => t.state !== "committed" && t.state !== "aside");
/** What a teammate asks you, if it does: the lead's pending ask from inside it. */
const mateAsk = (sid, t) => !!t.agent_id && (state.items || []).find((i) => i.session_id === sid && i.kind !== "waiting" && i.agent_id === t.agent_id) || null;
const mateKey = (sid, t) => `${sid}|${t.agent_id || t.call}`;
/** What opens its chat (its steps, as any agent's: data-helper): its lead and id, and for one carried over a handoff the
 *  old lead whose transcript has its steps (#1302). */
const mateOpen = (sid, t) => `${sid}|${t.agent_id}${t.from ? `|${t.from}` : ""}`;
/** A Pi or Codex lead's member is a hosted session of its own (`session`, its id): it opens as that session's chat
 *  (openSessionHere), not as an agent's steps. "" for a Claude Code teammate. */
const mateSessionOf = (t) => t?.session || "";

/** Needs you: it asks you something, or the hub says what it needs (`needs`: its lead didn't say it committed it). */
const mateNeeds = (sid, t) => !!mateAsk(sid, t) || !!t.needs;
/** Its lead commits it for Cue (files Cue never saw): Cue's ask waits for the lead to be free, or went and waits for
 *  the lead's `Committed <name>:` line (hub/team/tidy.rs). Nothing for you to do meanwhile. */
const mateLeadCommits = (t) => !!(t.commit_wait_ms || t.commit_asked_ms);
/** Its fixes are kept for its busy lead (they go when the lead's turn ends, hub/team/mod.rs send_fixes): not at work yet,
 *  and nothing for you to do. */
const mateFixesKept = (t) => !!t.fixes_kept_ms;
/** Something Cue has for it waits on its lead: its commit, or its fixes. */
const mateOnLead = (t) => mateLeadCommits(t) || mateFixesKept(t);
/** The teammates of a lead that wait on you: ready (reviewed, its verdict waiting for your Commit or Send fixes), or
 *  asking or needing you. One whose files Cue never saw doesn't: Cue handles it (its review runs, then Handle it asks
 *  its lead to commit). */
const mateWaits = (sid) => mateList(sid).filter((t) => (t.state === "reviewed" && !mateOnLead(t) && !mateNothing(t) && !mateCueHandles(sid, t)) || mateNeeds(sid, t));
/** Handle it (team_send.js crewCommit): a reviewed member Cue settles by itself, its fixes sent back (while a round is
 *  left) or its clean work committed to its crew/ branch. Not one whose last button didn't go through (its reason
 *  waits for you), nor one out of fix rounds: those wait on you with their buttons. */
function mateCueHandles(sid, t) {
  if (t.state !== "reviewed" || mateOnLead(t) || mateNothing(t) || mateNeeds(sid, t) || mateNotes.has(mateKey(sid, t))) return false;
  if ((typeof crewCommit === "function" ? crewCommit(sid) : "auto") === "wait") return false;
  return mateReadyAct(t) !== "fixes" || (t.fix_rounds || 0) < AUTO_FIX_ROUNDS;
}
/** Per lead, what was already seen waiting on you ("sid|agent", and each ask by its id): a new one opens the tray
 *  once; closed after that, it stays closed until another starts waiting. */
// SHORTCUT: noticed while the tray is drawn (crewTray), not when the state arrives: fine while every draw of a lead's
// chat draws its tray. Upgrade path: call mateOpenOnWait for each lead from the "state" event handler.
const mateSeenWaiting = new Set();
function mateOpenOnWait(sid) {
  for (const t of mateWaits(sid)) {
    const ask = mateAsk(sid, t), k = ask ? `${mateKey(sid, t)}|${ask.id}` : mateKey(sid, t);
    if (mateSeenWaiting.has(k)) continue;
    mateSeenWaiting.add(k);
    mateOpenLeads.add(sid);
  }
}
/** The crew member's ask open in the pane (its card opened, or its chip on the title line): the tray opens for it,
 *  once per ask. */
let crewAskShown = null;
function crewOpenForAsk(it) {
  if (!it?.id || it.id === crewAskShown || !mateOfAsk(it)) return;
  crewAskShown = it.id;
  mateOpenLeads.add(it.session_id);
}
/** The line under the lead's chat while a teammate waits on you ("Waiting on you: docs is ready for review"),
 *  or while it waits on teammates at work ("Crew working: mac-loops"); "" when neither. */
function crewWaitLine(sid) {
  const wait = mateWaits(sid);
  if (wait.length) {
    const t = wait[0], more = wait.length > 1 ? ` and ${wait.length - 1} more` : "";
    return `<span class="cv-what">Waiting on you: <b>${esc(t.name)}</b> ${mateAsk(sid, t) ? "asks you something" : t.needs ? "needs you" : "is ready for review"}${more}</span>`;
  }
  const all = mateList(sid).filter((t) => t.state === "working");
  // None of them at work (#2049): the first one's few words, no live dot ("parser is out of usage", "parser looks stuck").
  const working = all.filter((t) => !mateHalted(t));
  if (!working.length && all.length) {
    const t = all[0], more = all.length > 1 ? ` and ${all.length - 1} more` : "";
    return `<span class="cv-what"><b>${esc(t.name)}</b>${esc(more)} ${t.quiet === "limited" ? (more ? "are out of usage" : "is out of usage") : (more ? "look stuck" : "looks stuck")}</span>`;
  }
  // Named and timed like the chat's other lines: "Waiting on inbox-removal and 1 more · 12m".
  const first = working[0], since = Math.min(...working.map((t) => t.started_ms || Infinity));
  return working.length ? `<span class="dot-live"></span><span class="cv-what">Waiting on ${esc(first.name)}${working.length > 1 ? ` and ${working.length - 1} more` : ""}</span>${Number.isFinite(since) ? `<span class="dim"> · <span data-ago="${since}">${ago(since)}</span></span>` : ""}` : "";
}

/** At work by its state, but not working (#2049): out of usage until its reset, or quiet with nothing open. */
const mateHalted = (t) => t.state === "working" && (t.quiet === "limited" || t.quiet === "stuck");

/** How long: at work, since it started; finished, how long it took. In whole minutes ("<1m" before the first), so a
 *  row's words don't shift every second while you read them. */
function mateSpan(t) {
  const end = t.state === "working" || !t.ended_ms ? now() : t.ended_ms, s = Math.max(0, Math.round((end - t.started_ms) / 1000));
  return s < 60 ? "<1m" : s < 3600 ? `${Math.floor(s / 60)}m` : `${Math.floor(s / 3600)}h`;
}

/** A member's files worth showing: not a scratch file in a temp folder (an edit outside the project, kept as an
 *  absolute path) nor anything in node_modules (a link to the dependencies a shell command made). Its files as the
 *  hub keeps them stay whole: commits and "which files" still go by them. */
const MATE_SCRATCH = /^(\/private)?\/(tmp|var\/folders)\//, MATE_DEPS = /(^|\/)node_modules(\/|$)/;
const mateShownFiles = (t) => (t.files || []).filter((f) => !MATE_SCRATCH.test(f) && !MATE_DEPS.test(f));

/** Minutes since a teammate's last line. */
const mateQuietMins = (t) => Math.max(1, Math.floor((now() - (t.step_ms || t.started_ms)) / 60000));
const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** A working (or finished) member's line after its name: "9m · Editing app.js · 3 files so far", what the hub says it
 *  needs, or its summary. */
function mateLine(t) {
  const files = mateShownFiles(t).length, parts = [mateSpan(t)];
  // Files known only from reading its shell commands (in the lead's folder) say so.
  const shell = (t.via_shell || []).length, via = shell ? ` (${shell === files ? (files === 1 ? "" : "all ") : `${shell} `}via shell)` : "";
  if (t.needs) parts.push(t.needs);
  // Quiet (src-tauri/src/sessions/quiet.rs): a long tool call left to it, or stuck (its lead was asked once).
  else if (t.state === "working" && t.quiet === "stuck") parts.push(`quiet for ${mateQuietMins(t)}m — looks stuck`);
  else if (t.state === "working" && t.quiet === "tool") parts.push(`${t.step || "Running a tool"} for ${mateQuietMins(t)}m`);
  else if (t.state === "working") { if (t.step) parts.push(t.step); if (files) parts.push(`${files} file${files === 1 ? "" : "s"} so far${via}`); }
  // What Cue does for it that waits on its lead (never drawn in the lead's chat: only what was sent shows there).
  else if (t.state === "queued") parts.push("review waits for the lead");
  else if (t.state === "reviewing") parts.push("reviewing its diff");
  else if (mateFixesKept(t)) parts.push("its fixes go to its lead when its turn ends");
  else if (t.commit_wait_ms) parts.push("Cue asks its lead to commit it when it's free");
  else if (t.commit_asked_ms) parts.push("its lead commits it");
  else if (t.state === "committed") parts.push(t.commit ? `committed ${t.commit.slice(0, 7)}` : "committed");
  // Changed nothing Cue can see: no files line, nor why it wasn't reviewed; its own words when it has some, else "done".
  else if (mateNothing(t)) { const said = [/^Not reviewed:/.test(t.step || "") ? "" : t.step, crewLastWords(t)].filter(Boolean); parts.push(...(said.length ? said : ["done"])); }
  // Finished: why it's back here when the hub says ("Its review didn't come back"), then its last words and size.
  else { if (t.step) parts.push(t.step); if (crewLastWords(t)) parts.push(crewLastWords(t)); if (t.stat) parts.push(t.stat); else if (files) parts.push(`${files} file${files === 1 ? "" : "s"}${via}`); }
  return parts.map(esc).join(" · ");
}

/** Finished, and changed nothing Cue can see (no files, no worktree of its own, no size): nothing to commit, review
 *  or diff, so it's just done: no Commit, nothing waiting on you (#1302). Not one its lead is already committing. */
const mateNothing = (t) => ["done", "reviewed"].includes(t.state) && !(t.files || []).length && !t.worktree && !t.stat && !mateLeadCommits(t);
/** One button of a member's: `look` "primary" (filled) or "" (outlined), both one fixed width so a group's line up, or
 *  "link" (a plain word, on one-line rows). Diff only for one with files Cue knows (or a worktree of its own). */
const mateBtn = (sid, t, act, label, look = "", held = false) => act === "diff" && !(t.files || []).length && !t.worktree ? "" :
  `<button class="${look === "link" ? "mt-lk" : `btn mt-b ${look}`} ${held ? "held" : ""}" data-mt-act="${act}" data-mt-sid="${esc(sid)}" data-mt-agent="${esc(t.agent_id || t.call)}" ${held ? `aria-disabled="true"` : ""}>${label}</button>`;
/** Commit for a member, held while another member has uncommitted changes in one of its files. */
const mateCommit = (sid, t, look = "primary") => mateBtn(sid, t, "commit", "Commit", look, (t.also || []).length > 0);

/** What a reviewed teammate's review recommends: "fixes", "commit", or "" when it said neither. */
// A commit that lists a finding that needs a change calls for its fixes first; notes alone don't (hub auto_next).
const mateRec = (t) => { const k = verdictKind(t.recommendation); return k === "commit" && fixCount(t.findings) ? "fixes" : k; };
/** How many of a review's numbered findings call for a change: an exact " — should-fix — " (must-fix, blocker); the
 *  rest are notes (sessions/team.rs fix_findings). */
const FIX_KIND = / — (blocker|must-fix|should-fix|nit|note|question) — /i;
const findingKind = (line) => FIX_KIND.exec(line)?.[1]?.toLowerCase() || "note";
const fixCount = (lines) => (lines || []).filter((l) => ["should-fix", "must-fix", "blocker"].includes(findingKind(l))).length;
/** A review's verdict as what it calls for: "fixes" (send fixes), "commit", or "" (neither). */
const verdictKind = (verdict) => /fix/.test(verdict || "") ? "fixes" : /^commit/.test(verdict || "") ? "commit" : "";
/** What a reviewed member's one button is: its review's call; said neither, its findings go back if it has any, else
 *  Commit. The other is in its menu. */
const mateReadyAct = (t) => mateRec(t) || ((t.findings || []).length ? "fixes" : "commit");
/** Fix rounds Cue sends back by itself while it handles reviews (hub/team/review.rs AUTO_FIX_ROUNDS). */
const AUTO_FIX_ROUNDS = 1;

/** A finding as a list item (its number is the list's): where, its words, its kind after them. */
function mateFinding(line) {
  const m = String(line).match(/^(?:\d+\.)?\s*(\S+:\d+\S*)?\s*(?:[—-]\s*)?(?:(blocker|must-fix|should-fix|nit|note|question)\s*[—-]\s*)?(.*)$/i);
  if (!m) return `<li>${esc(line)}</li>`;
  return `<li>${m[1] ? `<code>${esc(m[1])}</code> ` : ""}${esc(m[3])}${m[2] ? ` <em>${esc(m[2].toLowerCase().replace("-", " "))}</em>` : ""}</li>`;
}

/** What's under a row: why its last button didn't go through, then what you opened from its menu (its full review,
 *  or what it was asked). Commit refused on main (or a detached HEAD) offers Make a branch and commit. */
function mateUnderHtml(sid, t) {
  const k = mateKey(sid, t), note = mateNotes.get(k), offer = /Make a branch and commit/.test(note || "");
  const branch = offer ? `<div class="mt-note-acts">${mateBtn(sid, t, "branch", "Make a branch and commit", "primary")}</div>` : "";
  const open = mateUnder.get(k);
  const opened = open === "review" && t.review ? `<div class="mt-under mt-review msg" data-mt-for="${esc(k)}">${md(t.review)}</div>`
    : open === "asked" ? `<div class="mt-under mt-asked" data-mt-for="${esc(k)}">${esc(t.asked || t.what || "")}</div>` : "";
  return (note ? `<div class="mt-under mt-note ${offer ? "offer" : ""}" data-mt-for="${esc(k)}"><div>${esc(note)}</div>${branch}</div>` : "") + opened;
}

/** A member's name: it opens its menu (a Pi or Codex lead's member: its chat is the menu's first item). */
const mateName = (sid, t) => { const k = mateKey(sid, t); return `<button class="mt-name ${mateMenu === k ? "on" : ""}" data-mt-more="${esc(k)}" aria-expanded="${mateMenu === k}">${esc(t.name)}</button>`; };

/** Needs you: what it asks, with ↪, Deny and Allow on its row (a command, an edit), or the ask's own answers under it (a
 *  question, a form, a plan); else what the hub says it needs, and the one button its state has. */
function mateNeedRow(sid, t) {
  const ask = mateAsk(sid, t), k = mateKey(sid, t);
  if (!ask) return `<div class="mt-row" data-key="mt:${esc(k)}"><div class="mt-n">${mateName(sid, t)}<i>${esc(t.needs)}</i></div><div class="mt-btns">${mateOneAct(sid, t, "")}</div>${mateUnderHtml(sid, t)}</div>`;
  const id = esc(ask.id), yesNo = ask.kind === "permission" && !inTerminal(ask) && tool(ask) !== "exitplanmode";
  // ↪ tells it what to do instead, as on the ask's own card: its box then opens under the ask (decisionButtons).
  const redirecting = typeof redirectFor !== "undefined" && redirectFor === ask.id;
  const btns = yesNo ? `<button class="btn mt-redir" data-act="redirect" data-id="${id}" aria-label="Tell it what to do instead">↪</button><button class="btn mt-b deny" data-act="deny" data-id="${id}">Deny</button><button class="btn mt-b primary" data-act="allow" data-id="${id}">Allow</button>` : "";
  return `<div class="mt-row need" data-key="mt:${esc(k)}"><div class="mt-n">${mateName(sid, t)}<i>${esc(verb(ask))}</i></div><div class="mt-btns">${btns}</div><div class="mt-ask">${requestBody(ask)}${yesNo && !redirecting ? "" : decisionButtons(ask)}</div>${mateUnderHtml(sid, t)}</div>`;
}

/** Ready: its line says what its review found and what its one button does ("2 findings · fixes go back, round 1 of 2"
 *  → Send fixes; "clean review · commit it" or "1 note · commit it" → Commit; "commits after rows does" while rows holds
 *  it). Its findings as a plain numbered list under it; its files under a clean one. */
function mateReadyRow(sid, t) {
  const k = mateKey(sid, t), n = (t.findings || []).length, files = t.files || [];
  const after = (t.also || []).length ? `commits after ${t.also.join(", ")} does` : "commit it";
  let line, btn, under = "";
  if (mateReadyAct(t) === "fixes") {
    const round = (t.fix_rounds || 0) + 1;
    line = `${n ? plural(n, "finding") : "fixes asked"} · fixes go back, round ${round}${round <= AUTO_FIX_ROUNDS ? ` of ${AUTO_FIX_ROUNDS}` : ""}`;
    btn = mateBtn(sid, t, "fixes", "Send fixes", "primary");
    if (n) under = `<ol class="mt-fx">${t.findings.map(mateFinding).join("")}</ol>`;
  } else {
    // A commit whose findings are only notes is ready to commit too: its notes say so.
    line = `${!verdictKind(t.recommendation) ? "no verdict, nothing found" : n ? plural(n, "note") : "clean review"} · ${after}`;
    btn = mateCommit(sid, t);
    under = files.length ? `<div class="mt-l">${esc(`${t.stat || plural(files.length, "file")} · ${files.slice(0, 3).join(", ")}${files.length > 3 ? ", …" : ""}`)}</div>` : "";
  }
  return `<div class="mt-row" data-key="mt:${esc(k)}"><div class="mt-n">${mateName(sid, t)}<i>${esc(line)}</i></div><div class="mt-btns">${btn}</div>${under}${mateUnderHtml(sid, t)}</div>`;
}

/** The one action a working or finished member has, as `look`: Stop at work (Resume first when it looks stuck), Skip
 *  while its review waits for the lead, nothing while its lead commits it, Diff while its review runs or once it's done
 *  (none when it changed nothing Cue can see). */
function mateOneAct(sid, t, look = "link") {
  switch (t.state) {
    case "working": return (t.quiet === "stuck" ? mateBtn(sid, t, "resume", "Resume", look) : "") + mateBtn(sid, t, "stop", "Stop", look);
    case "queued": return `<button class="mt-lk" data-act="unqueue-review" data-exec="${esc(`team:${sid}:${t.agent_id}`)}">Skip</button>`;
    case "stopped": return mateBtn(sid, t, "diff", "Diff", look);
    default: return mateBtn(sid, t, "diff", "Diff", look);
  }
}
/** Working (or its review running), or finished: one line, its name, how long and what it's on, one plain action. */
const mateOneRow = (sid, t, line = mateLine(t)) => `<div class="mt-one" data-key="mt:${esc(mateKey(sid, t))}">${mateName(sid, t)}<span class="mt-line">${line}</span>${mateOneAct(sid, t)}</div>${mateUnderHtml(sid, t)}`;
/** A reviewed member Cue handles: one line, what Cue does with it next. */
const mateCueRow = (sid, t) => mateOneRow(sid, t, esc(`${mateSpan(t)} · reviewed · ${mateReadyAct(t) === "fixes" ? "Cue sends its fixes back" : "Cue commits it to its branch"}`));

/** Which group a member's row is in: "need", "ready" (its review back, or done with files Cue never saw while you
 *  handle reviews, so only your Commit settles it), "lead" (waiting on the lead: its review queued or under way, or
 *  its lead commits it for Cue, or its fixes are kept for the lead; nothing of its own runs), "working" (at work
 *  itself), "done". */
function mateGroup(sid, t) {
  if (mateNeeds(sid, t)) return "need";
  if (mateNothing(t)) return "done";
  if (mateCueHandles(sid, t)) return "cue";
  if (t.state === "working") return "working";
  if (["queued", "reviewing"].includes(t.state) || mateOnLead(t)) return "lead";
  if (t.state === "reviewed") return "ready";
  return "done";
}
/** Committed members still show among the finished ones for this long after they finished; older ones leave the tray
 *  (the team's list keeps every one, so "N done" would only grow). */
const DONE_SHOWN_MS = 3600000;
/** The finished members (done, stopped, committed in the last hour) out of the way: one line at the bottom, "N done ›", folded until
 *  you click it; unfolded, one line each with its Diff. */
function mateDoneHtml(sid, done) {
  const all = done.concat((sessionOf(sid)?.team || []).filter((t) => t.state === "committed" && now() - (t.ended_ms || 0) < DONE_SHOWN_MS));
  if (!all.length) return "";
  const open = mateDoneOpen.has(sid);
  const line = `<button class="mt-lk mt-done-line" data-mt-done="${esc(sid)}" aria-expanded="${open}">${all.length} done ${open ? "⌄" : "›"}</button>`;
  return `<div class="mt-done ${open ? "open" : ""}" data-mt-for="done:${esc(sid)}">${line}${open ? all.map((t) => mateOneRow(sid, t)).join("") : ""}</div>`;
}

/** The menu its name opens: its steps, the button its review didn't pick, Review, Diff when its row doesn't show it,
 *  its full review, what it was asked. */
function mateMenuHtml(sid, t) {
  const a = esc(t.agent_id || t.call), s = esc(sid), k = esc(mateKey(sid, t));
  const steps = mateSessionOf(t) ? `<button data-mt-session="${esc(mateSessionOf(t))}">Its chat</button>` : t.agent_id ? `<button data-helper="${esc(mateOpen(sid, t))}">Its steps</button>` : "";
  const review = t.state === "done" || t.state === "stopped" ? `<button data-mt-act="review" data-mt-sid="${s}" data-mt-agent="${a}">Review</button>` : "";
  // Reviewed: the button its row doesn't show.
  const act = t.state === "reviewed" && !mateNeeds(sid, t) ? mateReadyAct(t) : "";
  const other = act === "fixes" ? `<button data-mt-act="commit" data-mt-sid="${s}" data-mt-agent="${a}" ${(t.also || []).length ? `aria-disabled="true"` : ""}>Commit anyway</button>` : act === "commit" ? `<button data-mt-act="fixes" data-mt-sid="${s}" data-mt-agent="${a}">Send fixes</button>` : "";
  const onRow = ["queued", "reviewing", "done", "stopped"].includes(t.state) && !mateNeeds(sid, t);
  const diff = onRow || (!(t.files || []).length && !t.worktree) ? "" : `<button data-mt-act="diff" data-mt-sid="${s}" data-mt-agent="${a}">Diff</button>`;
  return `<div class="more-menu rv-menu mt-menu" data-mt-menu="${k}">${steps}${other}${review}${diff}${t.review ? `<button data-mt-full="${k}">Full review</button>` : ""}<button data-mt-asked="${k}">What it was asked</button></div>`;
}

/** The five stages of a member's meter, in order. */
const CREW_STAGES = ["working", "checking", "reviewed", "fixing", "committed"];
/** A step of its own that checks its work: a test, lint, type check or build run. */
const CREW_CHECKING = /^Running\b.*\b(test|tests|check|lint|clippy|tsc|build|pytest|jest|vitest|playwright)\b/i;
/** A member's state as every crew surface says it, the one place it's decided: its `word` (working, checking,
 *  fixing, queued, reviewing, reviewed, committed, set aside, stopped, done; needs you over any of them), its colour
 *  `look` ("need": red, yours now; "now": dark, at work; "done": grey, nobody's) and its mark, the stage `at` its
 *  meter stands at (CREW_STAGES). The tray and chips take their "needs you" from it. */
function crewMark(sid, t) {
  let at = 0, look = "done", word = { aside: "set aside", stopped: "stopped", committed: "committed", reviewed: "reviewed", queued: "queued", reviewing: "reviewing" }[t.state] || "done";
  if (t.state === "working") {
    look = "now";
    // Out of usage or silent (#2049): said so, not "working".
    if (t.quiet === "limited") word = "out of usage";
    else if (t.quiet === "stuck") word = "looks stuck";
    else if (t.fix_rounds) { at = 3; word = "fixing"; }
    else if (CREW_CHECKING.test(t.step || "")) { at = 1; word = "checking"; }
    else word = "working";
  } else if (["queued", "reviewing"].includes(t.state)) { at = 2; look = "now"; }
  else if (t.state === "reviewed") at = 2;
  else if (t.state === "committed") at = 4;
  if (mateNothing(t)) word = "done";
  if (mateNeeds(sid, t)) { look = "need"; word = "needs you"; }
  return { word, look, at };
}
/** A lead's members by the group their row is in (mateGroup). */
function crewGroups(sid) {
  const groups = { need: [], ready: [], cue: [], lead: [], working: [], done: [] };
  for (const t of mateList(sid)) groups[mateGroup(sid, t)].push(t);
  return groups;
}
/** Cue handles reviews by itself (Handle it), rather than leaving each to you (Ask me). */
const crewHandles = (sid) => (typeof crewCommit === "function" ? crewCommit(sid) : "auto") !== "wait";
/** Needs you: the members that wait on you, each its row with its buttons. Handle it: a reviewed member left to you
 *  (out of fix rounds, or its button refused) is among them; Ask me: every review waits under Ready instead, unless
 *  `ready` puts those here too. */
function crewNeedRows(sid, groups, ready = crewHandles(sid)) {
  const list = ready ? groups.need.concat(groups.ready) : groups.need;
  const items = list.map((t) => mateNeeds(sid, t) ? mateNeedRow(sid, t) : mateReadyRow(sid, t));
  return { list, items, rows: items.join("") };
}
/** What lead `sid`'s project asks you first about (Ask me before, config desk/one_way.rs): its kinds' words, in their
 *  order. A project never set has the default (a push to main). */
function crewOneWay(sid) {
  const ow = state.settings?.project?.oneway || {}, s = sessionOf(sid) || {};
  const keys = Array.isArray(ow.set?.[s.project]) ? ow.set[s.project] : ow.default || ["main"];
  return (ow.kinds || []).filter((k) => keys.includes(k.key)).map((k) => k.label);
}
/** Nothing needs you: what it would ask you about (its project's Ask me before, then a choice only you can make). */
function crewNone(sid) {
  const one = crewOneWay(sid).map((l) => l.toLowerCase());
  return `It asks here before ${one.length ? `${one.join(", ")} or ` : ""}a choice only you can make.`;
}
/** The same as HTML, with Change on a project no Desk runs (a Desk changes it from its own header). Main window only. */
function crewNoneHtml(sid) {
  const p = sessionOf(sid)?.project || "";
  const desk = (state.desk?.projects || []).some((d) => d.lead && d.ask_before?.project === p);
  const change = p && !desk && typeof askBeforeChange === "function" ? ` <button class="mt-lk" data-ab-change="${esc(p)}">Change</button>` : "";
  return `${esc(crewNone(sid))}${change}`;
}
/** The open member's menu, when it's one of this lead's. */
const mateMenuOf = (sid) => { const t = (sessionOf(sid)?.team || []).find((m) => mateKey(sid, m) === mateMenu); return t ? mateMenuHtml(sid, t) : ""; };

/** A lead's DECIDED lines (its crew log's decisions) in its chat at their time, each with Undo this (crewLogRow, big).
 *  `decided`: the call's words, so its reply leaves that line out (render.js withoutLogged): the call shows once. */
const crewDecidedRows = (sid) => (sessionOf(sid)?.crew_log || []).filter((d) => d.kind === "decided")
  .map((d) => ({ at: d.at_ms || 0, decided: d.what || "", html: `<div class="cp-dec" data-key="cd:${esc(d.id)}">${crewLogRow(sid, d, true)}</div>` }));
/** Which crew member's findings are open under its row in a lead's agents list, one per lead: sid → its key. */
const mateFxOpen = new Map();
/** A crew member's row in its lead's agents list (agents.js boardAgents), as any agent's: its mark, name, "· crew ·" and
 *  its state in grey, the live dot, its one button, and › (its menu: its steps, Review, Diff, Full review, what it was
 *  asked, Stop). Under it in grey: what it asks (Deny / Allow on the row), or its latest step. Reviewed: "2 findings ·
 *  round 3" with Send fixes (or Commit when clean); a click on it opens its numbered findings in place, with Send
 *  fixes, Commit and Set aside. `a`: the member as an agent (agents.js crewAgent). */
function crewRow(sid, a) {
  const t = a.t, k = mateKey(sid, t), ask = a.ask, n = (t.findings || []).length;
  const fx = a.state === "ready" && mateFxOpen.get(sid) === k, menu = mateMenu === k;
  let meta, line = "", acts = "";
  if (a.state === "needs") {
    meta = `<span class="ag-need">${esc(AGENT_WORDS.needs)}</span>`;
    line = ask ? `${esc(verb(ask))} <span class="${isBash(ask) ? "mono" : ""}">${esc(plain(summary(ask)))}</span>` : esc(t.needs || "");
    acts = ask?.kind === "permission" ? `<button class="btn small deny" data-act="deny" data-id="${esc(ask.id)}">Deny</button><button class="btn small primary" data-act="allow" data-id="${esc(ask.id)}">Allow</button>`
      : ask ? "" : mateOneAct(sid, t, "small");
  } else if (a.state === "ready") {
    const fixes = mateReadyAct(t) === "fixes";
    meta = esc(fixes ? `${n ? plural(n, "finding") : "fixes asked"} · round ${(t.fix_rounds || 0) + 1}` : !verdictKind(t.recommendation) ? "no verdict, nothing found" : n ? plural(n, "note") : "clean review");
    // No button on the row, only "Review" at its end saying a click opens it (its findings, with Send fixes, Commit,
    // Set aside); the row stays as tall as every other, its one › its menu.
    acts = `<span class="ag-fx-lk">${fx ? "Hide review" : "Review"}</span>`;
  } else {
    // One that looks stuck says so on its one line (with Resume and Stop); a long run is just its live dot.
    const stuck = t.state === "working" && t.quiet === "stuck" ? ` · quiet for ${mateQuietMins(t)}m — looks stuck` : "";
    meta = esc((a.state === "working" || a.state === "stuck" ? mateSpan(t) : crewMark(sid, t).word) + stuck);
    // Cue settles a reviewed one by itself (Handle it): what Cue does with it next, no button of yours.
    // One line: Cue settling a reviewed one by itself says so after its name; one at work shows only its live dot.
    // One waiting on its lead (its review queued, a commit asked, …) says what it waits on on its one line too: only an
    // asking row has a second line.
    if (mateGroup(sid, t) === "cue") meta = esc(`reviewed · ${mateReadyAct(t) === "fixes" ? "Cue sends its fixes back" : "Cue commits it to its branch"}`);
    else if (mateGroup(sid, t) !== "working") { const waits = mateLine(t).split(" · ").slice(1).join(" · "); if (waits) meta = `${esc(mateSpan(t))} · ${waits}`; }
    // Its one plain action on its row: Resume and Stop when it looks stuck (a working one's Stop is in its menu), Skip
    // while its review waits for the lead, Diff once it's done (none when it changed nothing Cue can see).
    // One that is a session of its own has no steps view with a Stop at its foot: its Stop stays on its row.
    acts = t.state === "working" && t.quiet !== "stuck" && !mateSessionOf(t) ? "" : mateOneAct(sid, t);
  }
  // The live dot only for one at work itself: one waiting on its lead (its review queued, its fixes kept) runs nothing.
  const dot = agentLive(a) && mateGroup(sid, t) === "working" ? `<span class="dot-live ${a.state === "stuck" ? "stuck" : ""}"></span>` : "";
  // Asking: a click opens its ask, as any agent's asking row does (its Deny / Allow are their own).
  // Its › goes where every agent's does, into its own view (its steps, what it was asked, Diff and Stop at its foot);
  // only one not started yet keeps the menu.
  // One that is a session of its own (a Pi or Codex lead's) opens that session's chat instead.
  const own = mateSessionOf(t), openAttrHtml = own ? `data-mt-session="${esc(own)}"` : `data-helper="${esc(mateOpen(sid, t))}"`;
  const go = a.state === "ready" ? `data-mt-fx="${esc(k)}"` : ask ? `data-big="${esc(ask.id)}"` : t.agent_id || own ? openAttrHtml : `data-mt-more="${esc(k)}"`;
  // One line, as every agent's row (#1497): its name, "crew · …", its action at the right; only an asking row has a
  // second line, what it asks.
  const row = `<div class="stx-line bg-row ag-row ag-crew ${line ? "ag-two" : ""} ${a.state === "needs" ? "need" : ""}" role="button" ${go}>${agentMark(a)}<span class="bg-name">${esc(a.name)}</span><span class="bg-meta"><span class="ag-lead">· </span>crew · ${meta}</span>${dot}`
    + `${line ? `<span class="bg-tail ag-sl">${line}</span>` : ""}${acts ? `<span class="ag-acts">${acts}</span>` : ""}${t.agent_id && !own ? `<button class="ag-chev" ${openAttrHtml} aria-label="Open ${esc(a.name)}">›</button>` : `<button class="ag-chev ${menu ? "on" : ""}" data-mt-more="${esc(k)}" aria-expanded="${menu}" aria-label="More for ${esc(a.name)}">›</button>`}</div>`;
  const stop = ["working", "queued", "reviewing"].includes(t.state) ? `<button data-mt-act="stop" data-mt-sid="${esc(sid)}" data-mt-agent="${esc(t.agent_id || t.call)}">Stop</button>` : "";
  const more = menu ? mateMenuHtml(sid, t).replace(/<\/div>$/, `${stop}</div>`) : "";
  const open = fx ? `<div class="ag-fx" data-mt-for="${esc(k)}"><ol class="mt-fx">${t.findings.map(mateFinding).join("")}</ol><div class="ag-fx-acts">${mateBtn(sid, t, "fixes", "Send fixes", "primary small")}${mateCommit(sid, t, "small")}${mateBtn(sid, t, "aside", "Set aside", "small")}</div></div>` : "";
  return `<div class="ag-w ${fx ? "open" : ""}" data-key="ag:${esc(k)}">${row}${more}${open}${mateUnderHtml(sid, t)}</div>`;
}

/** The crew's goal, four parts: its job (the lead's prompt that started its first teammate, or the session's name),
 *  when it's done well, what Cue may do alone and what asks you first (by the mode). Each [label, short label, text]. */
function crewGoalParts(sid, handles) {
  const s = sessionOf(sid) || {};
  const job = s.crew_job || (typeof nameOf === "function" ? nameOf(sid, s.project) : s.project) || "";
  return [["The job", "", job], ["Done well when", "Done well when", "Each part reviewed, with nothing blocking"],
    ["May do alone", "Alone", handles ? "Review, send fixes, commit to crew/ branches" : "Nothing: it asks you first"],
    ["Asks you first", "Asks first", handles ? [...crewOneWay(sid), "real choices"].join(", ").toLowerCase().replace(/^./, (c) => c.toUpperCase()) : "Every review, fix and commit"]];
}
/** The crew's goal on top of its open tray, four small boxes (crewGoalParts). */
function crewGoalHtml(sid, handles) {
  const box = ([label, , text]) => `<div class="cg-box"><div class="cg-l">${label}</div><div class="cg-t">${esc(text)}</div></div>`;
  return `<div class="crew-goal">${crewGoalParts(sid, handles).map(box).join("")}</div>`;
}

/** Decision lines opened in place ("sid|id"), and the ones you just went back on, until Cue's state says so. */
const crewLogOpen = new Set();
const crewBackAsked = new Set();
/** A decision's words: plain, `code` in backticks as code. */
const crewCode = (text) => esc(text).replace(/`([^`]+)`/g, "<code>$1</code>");
/** The kinds of the crew's log that can be undone, each with what its line is called in the lead's chat: a commit
 *  (a revert), a member set aside (brought back), the lead's judgment call (its `DECIDED:` line). The hub's
 *  sessions/crew_log.rs UNDO_KINDS says the same. Every other kind (a teammate started, a review, fixes sent, a hold)
 *  is activity: a quiet step, nothing to undo. */
const CREW_UNDO = { decided: "Decided", commit: "Committed", merge: "Merged", aside: "Set aside" };
/** What the crew did and decided, newest first: who · what · how long ago, and on what can be undone, Undo this
 *  (one-way: "one-way ·" and Make a revert), or "undoing…" once you did; activity quiet, with no button. A line whose
 *  member has a review or files opens in place on its review, what came of it and its Diff. "" when there's none. */
function crewLogHtml(sid) {
  const log = (sessionOf(sid)?.crew_log || []).slice().reverse().sort((a, b) => (b.at_ms || 0) - (a.at_ms || 0));
  return log.length ? `<div class="mt-grp">Decisions and steps · ${log.length}</div>${log.map((d) => crewLogRow(sid, d)).join("")}` : "";
}
/** One line of the crew's log, and what it opened under it. `big` (in the lead's chat, crewDecidedRows): what it's
 *  called (Decided, Committed…) or, for activity, a quiet step line; then what, who, why and when, its button
 *  outlined. */
function crewLogRow(sid, d, big = false) {
  const team = sessionOf(sid)?.team || [];
  const k = `${sid}|${d.id}`, t = team.find((m) => m.name === d.who), open = crewLogOpen.has(k);
  const has = !!t && !!(t.review || (t.findings || []).length || (t.files || []).length || t.worktree);
  const undo = Object.hasOwn(CREW_UNDO, d.kind), going = undo && (d.back === "asked" || crewBackAsked.has(k));
  const act = !undo ? "" : going ? `<span class="cd-going">undoing…</span>`
    : `<button class="${big ? "btn small cd-back" : "mt-lk"}" data-act="crew-back" data-sid="${esc(sid)}" data-id="${esc(d.id)}">${d.one_way ? "Make a revert" : "Undo this"}</button>`;
  const attrs = `class="cd-row ${big ? "big" : ""} ${undo ? "kinded" : "step"} ${open ? "on" : ""} ${has ? "can" : ""}" data-key="cd:${esc(k)}" ${has ? `data-crew-log="${esc(k)}" aria-expanded="${open}"` : ""}`;
  const at = d.at_ms ? ago(d.at_ms) : "", one = d.one_way ? `<span class="cd-one">one-way ·</span>` : "";
  const why = [d.why ? crewCode(d.why) : "", esc(at)].filter(Boolean).join(" · ");
  const row = big && undo
    ? `<div ${attrs}><span class="cd-kind">${CREW_UNDO[d.kind]}</span><div class="cd-main"><div class="cd-what">${crewCode(d.what)}</div>`
      + `<div class="cd-sub"><span class="cd-tag">${esc(d.who)}</span><span class="cd-why">${why}</span></div></div>${one}${act}</div>`
    : big
    ? `<div ${attrs}><span class="cd-who">${esc(d.who)}</span><span class="cd-what">${crewCode(d.what)}</span><span class="cd-why">${why}</span></div>`
    : `<div ${attrs}><b class="cd-who">${esc(d.who)}</b><span class="cd-what">${crewCode(d.what)}${d.why ? ` <span class="cd-why">· ${crewCode(d.why)}</span>` : ""}</span>`
      + `<span class="cd-at">${at}</span>${one}${act}</div>`;
  return row + (open && has ? crewLogDetail(sid, t, d, k) : "");
}
/** Under an opened decision: its member's review (or its findings), the commit it made, and its Diff. */
function crewLogDetail(sid, t, d, k) {
  const review = t.review ? `<div class="mt-review msg">${md(t.review)}</div>` : (t.findings || []).length ? `<ol class="mt-fx">${t.findings.map(mateFinding).join("")}</ol>` : "";
  const files = (t.files || []).length;
  const said = [d.sha ? `Committed <code>${esc(d.sha)}</code>` : "", t.stat ? esc(t.stat) : files ? esc(plural(files, "file")) : ""].filter(Boolean).join(" · ");
  const diff = mateBtn(sid, t, "diff", "Diff", "link");
  return `<div class="mt-under cd-under" data-mt-for="${esc(`log:${k}`)}">${review}${said || diff ? `<div class="cd-foot">${said ? `<span>${said}</span>` : ""}${diff}</div>` : ""}</div>`;
}

/** The least of the chat a tray leaves in view above it, in a short pane (the mini window's). */
const TRAY_LEAVES = 80;
/** After each draw: the open tray's body at most about half its pane (it scrolls inside past that; in a short pane,
 *  never so tall that the chat above it goes), the open menu under the name that opened it, and what just opened
 *  under a row scrolled into the body, its row with it. */
function placeTeamRows() {
  for (const tray of document.querySelectorAll(".crew-tray.open")) {
    const pane = tray.closest(".active-pane"), body = tray.querySelector(".crew-body");
    const head = tray.querySelector(".crew-head")?.offsetHeight || 0;
    // What's under the tray in the pane's flow: the box, or the ask's card.
    const under = [...(pane?.children || [])].filter((el) => el.compareDocumentPosition(tray) & Node.DOCUMENT_POSITION_PRECEDING && getComputedStyle(el).position !== "absolute").reduce((n, el) => n + el.offsetHeight, 0);
    if (pane && body) body.style.maxHeight = `${Math.max(60, Math.min(Math.max(120, Math.round(pane.clientHeight / 2) - head), pane.clientHeight - under - head - TRAY_LEAVES))}px`;
    const menu = tray.querySelector(".mt-menu"), name = menu && [...tray.querySelectorAll(".crew-body [data-mt-more]")].find((b) => b.dataset.mtMore === menu.dataset.mtMenu);
    if (menu && name) {
      const t = tray.getBoundingClientRect(), r = name.getBoundingClientRect();
      menu.style.left = `${Math.round(r.left - t.left)}px`;
      menu.style.top = `${Math.round(r.bottom - t.top + 4)}px`;
    }
  }
  const show = mateShow && [...document.querySelectorAll(".crew-body [data-mt-for], .ag-w [data-mt-for]")].filter((e) => e.dataset.mtFor === mateShow);
  mateShow = null;
  if (!show?.length) return;
  // What opened scrolls in the box it opened in: the drawer's, the chat's or the agents list's.
  const box = show[0].closest(".crew-body, [data-chat], .bg-rows"), row = show[0].closest(".mt-row") || (show[0].matches(".mt-under") && show[0].previousElementSibling) || show[0], last = show.filter((e) => box?.contains(e)).at(-1);
  if (!box) return;
  // The chat: the browser places it, just enough.
  if (!box.matches(".crew-body")) return last.scrollIntoView({ block: "nearest" });
  const top = row.offsetTop - box.offsetTop, bottom = last.offsetTop - box.offsetTop + last.offsetHeight;
  if (bottom > box.scrollTop + box.clientHeight) box.scrollTop = Math.min(top, bottom - box.clientHeight);
}
if (typeof window !== "undefined") window.addEventListener("resize", () => { if (typeof document !== "undefined") placeTeamRows(); });

/** On the lead's title line: a chip for each crew member that needs you ("hub · needs you"); "" when none does (the
 *  crew itself is in its tray on the box, crewTray). */
function mateChips(sid) {
  return mateList(sid).map((t) => [t, mateAsk(sid, t)]).filter(([, a]) => a).map(([t, a]) => `<button class="tm-chip need" data-big="${esc(a.id)}"><span class="tm-n">${esc(t.name)}</span> <span class="tm-sub">· ${crewMark(sid, t).word}</span></button>`).join("");
}

// ---------- Cue's own words to a lead, and its crew's reviews, in the chat ----------
// What Cue sends a lead for its crew (hub/team/mod.rs, team_out.rs) is drawn as Cue's bubble on the right, never as yours.
// The lead's reply to a review request isn't a message of its own: it folds into that request's bubble ("+ docs
// reviewed: commit · 1 note" unfolds it); its findings and buttons are on the member's row in the tray.

/** What Cue sends a lead, by how it starts: its few words for it (plain), from the crew member's name and,
 *  for a task handed out, the task's first line. The cases both windows are held to: tests/fixtures/crew-review.json. */
const CUE_SAID = [
  [/^Review your teammate (.+?)['’]s work with a (?:fork|fresh agent)/, (n) => `Cue asked for ${n}'s review`, "review"],
  [/^Send your teammate (.+?) its review['’]s findings with SendMessage/, (n) => `Cue sent ${n}'s findings back to it`],
  [/^Your teammate (.+?) \(carried over from the session before you\) can['’]t be messaged/, (n) => `Cue asked to start ${n} again with its fixes`],
  [/^Stop your teammate (.+?) now/, (n) => `Cue asked to stop ${n}`],
  [/^Commit your teammate (.+?)['’]s work now/, (n) => `Cue asked to commit ${n}'s work`],
  [/^(?:\(Cue\) )?Your teammate (.+?) has (?:gone quiet\.|been quiet for)/, (n) => `Cue asked ${n} where it is`],
  [/^Hand this to a new teammate:/, (n, text) => { const task = String(text).split(/\n\s*\n/)[1]?.trim().split("\n")[0] || ""; return `Cue handed out a task${task ? ` · ${task}` : ""}`; }],
];
/** A message Cue sent the lead for its crew: { words (plain), html (the name in bold), name, review }; null for
 *  anything else (your own words stay yours). */
function cueSaid(text) {
  for (const [re, words, kind] of CUE_SAID) {
    const m = re.exec(String(text || "").trim());
    if (!m) continue;
    const name = m[1] || "", plain = words(name, text), i = name ? plain.indexOf(name) : -1;
    const html = i < 0 ? esc(plain) : `${esc(plain.slice(0, i))}<b>${esc(name)}</b>${esc(plain.slice(i + name.length))}`;
    return { words: plain, html, name, review: kind === "review" };
  }
  return null;
}
/** Cue's words for its own bubble, where "Cue" is already its name: "Asked for <b>docs</b>'s review". */
const cueWords = (html) => html.replace(/^Cue (.)/, (_, c) => c.toUpperCase());
/** Cue's words for a message it hasn't sent yet: "Cue sent …" → "Cue will send …". */
const cueWill = (html) => html.replace(/^Cue (sent|asked|handed) /, (_, v) => `Cue will ${{ sent: "send", asked: "ask", handed: "hand" }[v]} `);
/** Cue's message to a lead for its crew (#501, messages.css): the family's card, "◔ Cue → lead · CREW", its few words,
 *  and "What Cue sent" opening the exact text under them (`key`, openAsks). `meta`: when it went or that it waits
 *  (a string), or msgLine's state ({ st, to, … }) for its foot (#422). `review`: for a review request, the lead's reply
 *  that is the review ({ name, text, team }), opened by its own one line in the foot. */
function cueSaidLine(said, key, text, meta, review = null) {
  const st = typeof meta === "string" ? null : meta;
  const folds = [text && [key, "What Cue sent", text], review && [`${key}:review`, esc(reviewLineParts(review.team, review.name, review.text).words), review.text]].filter(Boolean);
  const isOpen = (k) => typeof openAsks !== "undefined" && openAsks.has(k);
  const lks = folds.map(([k, label]) => `<button class="mg-lk" data-ask-open="${esc(k)}" aria-expanded="${isOpen(k)}">${isOpen(k) ? "−" : "+"} ${label}</button>`).join("");
  const full = folds.filter(([k]) => isOpen(k)).map(([, , t]) => `<div class="mg-full">${esc(t)}</div>`).join("");
  const head = `${cueMark()}<span class="mg-who">Cue</span>${st?.to ? `<span class="mg-to">→ ${esc(st.to)}</span>` : ""}<span class="mg-tag">Crew</span>`;
  const foot = st ? msgLine({ ...st, by: "", acts: `${st.acts ? `${st.acts} ` : ""}${lks}` }) : `<div class="mg-f"><span class="mg-st">${meta}</span>${lks ? `<span class="mg-acts">${lks}</span>` : ""}</div>`;
  return `<div class="mg cue-you${st && st.st !== "delivered" ? ` ${st.st}` : ""}"><div class="mg-h">${head}</div><div class="mg-t">${cueWords(said.html)}</div>${full}${foot}</div>`;
}
/** Cue's ring mark at the head of its own messages (window.js's small mark, accent through .mg-mk). */
const cueMark = () => (typeof CUE_MARK_SM === "string" ? CUE_MARK_SM.replace("<svg ", '<svg class="mg-mk" ') : "");
/** A review's Recommendation line: it starts the line ("**Recommendation**:" and "**Recommendation:**" both), and what
 *  follows it up to . ( , ; or * is the verdict. */
const RECOMMENDATION = /^\**recommendation\**\s*:\s*\**\s*([^.(,;*]*)/i;
const hasRecommendation = (text) => String(text || "").split("\n").some((l) => RECOMMENDATION.test(l.trim()));
/** A review's verdict and counts read off its words ("send fixes", "1 should-fix · 2 notes"): should-fix, must-fix and
 *  blocker count as should-fix; note, nit, question (or no kind) as notes; a zero group is left out. */
function reviewSays(text) {
  const lines = String(text || "").split("\n").map((l) => l.trim());
  const rec = lines.map((l) => RECOMMENDATION.exec(l)).find(Boolean);
  const found = reviewFindings(text), fix = fixCount(found), notes = found.length - fix;
  const counts = [fix ? `${fix} should-fix` : "", notes ? `${notes} note${notes === 1 ? "" : "s"}` : ""].filter(Boolean).join(" · ");
  return { verdict: rec ? rec[1].trim().toLowerCase() : "", counts };
}
/** A review's numbered findings, one line each. */
const reviewFindings = (text) => String(text || "").split("\n").map((l) => l.trim()).filter((l) => /^\d+\.\s/.test(l));
/** Which of a chat's replies are a crew member's review (index → its name): after Cue's review request for X, up to
 *  your own next message or Cue's next review request (Cue's other messages don't end it), the reply that is X's saved review word for word, else the last one with a Recommendation
 *  line. `review(name)`: that member's saved review, "" when none. */
function reviewReplies(ex, review = () => "") {
  const out = new Map();
  ex.forEach((e, n) => {
    const asked = e.role === "you" && cueSaid(e.text);
    if (!asked?.review) return;
    const span = [];
    const ends = (y) => { if (y.role !== "you") return false; const c = cueSaid(y.text); return !c || c.review; };
    for (let k = n + 1; k < ex.length && !ends(ex[k]); k++) if (askLnSaid(ex[k])) span.push(k);
    const saved = review(asked.name).trim();
    const hit = (saved ? span.find((k) => ex[k].text.trim() === saved) : undefined) ?? span.filter((k) => hasRecommendation(ex[k].text)).at(-1);
    if (hit != null) out.set(hit, asked.name);
  });
  return out;
}
/** A review's one line, in parts (tests/fixtures/crew-review.json "lines", shared with another window that draws it
 *  with a button): its plain words (here, the label its fold has in Cue's bubble), the button it calls for ("fixes",
 *  "commit" or "": only on that member's current review — the reply is its saved review — while it's reviewed),
 *  whether it can open the member's row (while it's still in the crew), and the member (the latest of that name). */
function reviewLineParts(team, name, text) {
  const t = [...(team || [])].reverse().find((m) => m.name === name) || null;
  const { verdict, counts } = reviewSays(text);
  const current = !!t && t.state === "reviewed" && (t.review || "").trim() === String(text).trim();
  // Send fixes for a verdict with "fix" in it, Commit for one that starts with "commit", nothing on a guess.
  // A commit that lists a finding that needs a change calls for its fixes first; notes alone don't (as the row's
  // mateRec, and Cue's own next step, hub auto_next).
  const kind = verdictKind(verdict), button = !current ? "" : kind === "commit" && fixCount(reviewFindings(text)) ? "fixes" : kind;
  const suffix = !t ? "not in the crew now" : t.state === "committed" ? "committed" : t.state === "aside" ? "set aside" : "";
  const words = [`${name} reviewed: ${verdict || "no verdict"}`, counts, suffix].filter(Boolean).join(" · ");
  return { words, verdict, counts, suffix, button, open: !!t && !suffix, member: t };
}

/** The lead's own words when it starts a member's review (hub/team/review.rs review_words has it reply only
 *  "Reviewing <name> in the background."): the member's name. */
const REVIEWING_SAID = /^\s*\**reviewing\s+(.+?)\s+in the background\.?\**\s*$/i;
/** The lead's "Reviewing <name> in the background." (the `n`th of chat `ex`) as one quiet line that follows the review
 *  it started: "Reviewing <name>…" with the live dot while it runs; back, "Review of <name>: 2 fixes to send · Send
 *  fixes · See review" or "Review of <name>: ready to commit · Commit · See review". The newest such line for a member
 *  is its crew row's: while the member is reviewed, its words come from the row's own findings and recommendation and
 *  its buttons are the row's (data-mt-act, only while the row shows them), See review opening the tray on its full
 *  review. An older line (or the newest once the member moved on) shows the review that followed it before the lead's
 *  next such line: a reply folded into Cue's bubble (`reviews`, index → name, chat/render.js reviewFolds) or headed
 *  "Review of <name>:" with a Recommendation, no buttons, See review opening it under the line. The newest line with no
 *  review to show: "fixes sent · <name> is fixing them" while it works, "committed" once it is. "" when the member or
 *  its review can't be found (an old chat): the reply is drawn as it was. */
function reviewingLineHtml(sid, team, ex, n, reviews) {
  const said = (y) => y?.role === "agent" ? REVIEWING_SAID.exec(y.text || "")?.[1] : undefined;
  const name = said(ex[n]), t = name && [...(team || [])].reverse().find((m) => m.name === name);
  if (!t) return "";
  const latest = !ex.some((y, k) => k > n && said(y) === name);
  let end = ex.findIndex((y, k) => k > n && said(y) === name);
  if (end < 0) end = ex.length;
  const head = new RegExp(`^\\W*review of ${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\b`, "i");
  const at = ex.findIndex((y, k) => k > n && k < end && y.role === "agent" && (reviews.get(k) === name || (head.test((y.text || "").trim()) && hasRecommendation(y.text))));
  const chat = at >= 0 ? ex[at].text : "";
  const line = (inner) => `<div class="cv-rv" data-at="${ex[n].at_ms}">${inner}</div>`;
  const quiet = (words, live = false) => line(`${live ? `<span class="dot-live"></span>` : ""}<span class="cv-rv-w">${esc(words)}</span>`);
  const current = latest && t.state === "reviewed";
  if (latest && ["queued", "reviewing"].includes(t.state)) return quiet(`Reviewing ${name}…`, true);
  if (!current && !chat) {
    if (!latest) return "";
    if (t.state === "working") return quiet(`Review of ${name}: fixes sent · ${name} is fixing them`, true);
    if (t.state === "committed") return quiet(`Review of ${name}: committed`);
    return "";
  }
  // What it calls for: the crew row's own reading (mateReadyAct) on the current review, else read off the chat's copy.
  const found = current ? t.findings || [] : reviewFindings(chat), fix = fixCount(found);
  const kind = verdictKind(current ? t.recommendation : reviewSays(chat).verdict);
  const act = current ? mateReadyAct(t) : kind === "commit" && fix ? "fixes" : kind || (found.length ? "fixes" : "commit");
  const many = fix || found.length;
  const words = act === "fixes" ? (many ? `${many} ${many === 1 ? "fix" : "fixes"} to send` : "fixes to send") : "ready to commit";
  const btn = current && !mateOnLead(t) && !mateCueHandles(sid, t) ? (act === "fixes" ? mateBtn(sid, t, "fixes", "Send fixes", "link") : mateCommit(sid, t, "link")) : "";
  // Not the current one (Cue's bubble that asked for it is Activity's now): See review opens it under the line, in place.
  const text = current && t.review ? "" : chat, key = `${sid}:${ex[n].at_ms}:rv`, open = !!text && typeof openAsks !== "undefined" && openAsks.has(key);
  const see = current && t.review ? `<button class="mt-lk" data-mt-see="${esc(mateKey(sid, t))}">See review</button>`
    : text ? `<button class="mt-lk" data-ask-open="${esc(key)}" aria-expanded="${open}">${open ? "Hide review" : "See review"}</button>` : "";
  const dot = `<span class="cv-rv-dot">·</span>`;
  return line(`<span class="cv-rv-w">${esc(`Review of ${name}: ${words}`)}</span>${[btn, see].filter(Boolean).map((b) => dot + b).join("")}`
    + (open ? `<div class="cv-rv-full msg">${md(text)}</div>` : ""));
}

/** The teammate an ask comes from, by name, when its session's team has it: "" otherwise. */
const mateOfAsk = (it) => it?.agent_id ? (sessionOf(it.session_id)?.team || []).find((t) => t.agent_id === it.agent_id)?.name || "" : "";
/** After the lead's name on an ask's card and in Waiting: "› <teammate>" (the space before it is the caller's: a
 *  card's top line spaces its parts itself). */
const mateTitle = (it) => { const n = mateOfAsk(it); return n ? `<span class="mt-of">› <b>${esc(n)}</b></span>` : ""; };

/** Diff: teammate `agent`'s changes so far over the page (diff_overlay.js), wherever its Diff was pressed (a Board
 *  card, its row, the Desk), as every Diff in Cue opens; you stay where you were. Without its scratch files
 *  and installed packages, as its row lists them (desk/files.js deskMateShown). */
async function mateDiff(sid, agent) {
  const t = (sessionOf(sid)?.team || []).find((x) => (x.agent_id || x.call) === agent) || {};
  let text;
  try { text = await invoke("team_action", { sessionId: sid, agent, action: "diff" }); } catch (e) { return toast(`Couldn't read its diff: ${e?.message || e}`); }
  const got = diffParse(text).files, files = typeof deskMateShown === "function" ? deskMateShown(got) : got;
  diffOverlay(t.name || "Teammate", "Diff so far", files);
}
/** A teammate's button: Review, Diff (its changes over the page: mateDiff), Commit, Send fixes, Stop, Resume. */
async function mateAct(sid, agent, action) {
  const k = `${sid}|${agent}`;
  if (action === "diff") return mateDiff(sid, agent);
  // Refused (Commit on main, say): the reason stays under its row until a button of its goes through.
  try { toast(await invoke("team_action", { sessionId: sid, agent, action })); mateNotes.delete(k); }
  catch (e) { mateNotes.set(k, String(e)); mateShow = k; }
  renderMain();
}

/** Esc on the open session's crew tray: its mode menu or a member's menu closes first, then the tray; not while you
 *  type in a box that has text (Esc is the box's there) or something is open over the window. True when it took the key. */
function crewEsc(e) {
  if (e.key !== "Escape" || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.isComposing) return false;
  const sid = active?.sid;
  if (!sid || sheet || lightbox) return false;
  const f = document.activeElement;
  if (f?.matches?.("textarea, input") && f.value) return false;
  if (typeof crewMenuFor !== "undefined" && crewMenuFor) crewMenuFor = null;
  else if (mateMenu && mateMenu.startsWith(`${sid}|`)) mateMenu = null;
  else if (mateFxOpen.has(sid)) mateFxOpen.delete(sid);
  else return false;
  renderMain();
  return true;
}

if (typeof document !== "undefined") {
  document.addEventListener("click", (e) => {
    const t = e.target;
    // The mode on the tray's line is team_send.js's: it doesn't open or close the tray.
    if (t.closest?.(".crew-pick")) return;
    // A decision line opens in place (its own button, Undo this, is clicks_chat.js's).
    const log = !t.closest?.("button, a, .cd-under") && t.closest?.("[data-crew-log]");
    if (log) {
      e.stopPropagation();
      const k = log.dataset.crewLog;
      if (crewLogOpen.has(k)) crewLogOpen.delete(k); else { crewLogOpen.add(k); mateShow = `log:${k}`; }
      return renderMain();
    }
    // A member's menu closes on any click but its name (one of its items runs as it closes).
    const closeMenu = mateMenu && !t.closest?.("[data-mt-more]");
    // A reviewed member's row in the agents list opens its findings in place, one at a time (its buttons are their own).
    const fxRow = !t.closest?.("button") && t.closest?.("[data-mt-fx]");
    if (fxRow) {
      e.stopPropagation();
      const k = fxRow.dataset.mtFx, lead = k.split("|")[0];
      if (mateFxOpen.get(lead) === k) mateFxOpen.delete(lead); else { mateFxOpen.set(lead, k); mateShow = k; }
      mateMenu = null;
      return renderMain();
    }
    const el = t.closest?.("[data-mt-session], [data-mt-open], [data-mt-act], [data-mt-more], [data-mt-done], [data-mt-asked], [data-mt-full], [data-mt-see]");
    if (closeMenu) mateMenu = null;
    if (!el) { if (closeMenu) renderMain(); return; }
    e.stopPropagation();
    const d = el.dataset;
    // A Pi or Codex lead's member: its own session's chat, in the area showing (the Desk's middle, Loops' middle, the Board).
    if (d.mtSession) { mateMenu = null; return openSessionHere(d.mtSession); }
    if (d.mtOpen) { mateOpenLeads.has(d.mtOpen) ? mateOpenLeads.delete(d.mtOpen) : mateOpenLeads.add(d.mtOpen); return renderMain(); }
    if (d.mtMore) { mateMenu = closeMenu || mateMenu === d.mtMore ? null : d.mtMore; return renderMain(); }
    // Unfolded, the finished ones are scrolled into the tray's body.
    if (d.mtDone) { if (mateDoneOpen.has(d.mtDone)) mateDoneOpen.delete(d.mtDone); else { mateDoneOpen.add(d.mtDone); mateShow = `done:${d.mtDone}`; } return renderMain(); }
    // See review on the lead's "Reviewing <name>" line (reviewingLineHtml): the tray opens on the member's full review.
    if (d.mtSee) { const m = (sessionOf(d.mtSee.split("|")[0])?.team || []).find((x) => mateKey(d.mtSee.split("|")[0], x) === d.mtSee); if (m?.state === "reviewed") mateFxOpen.set(d.mtSee.split("|")[0], d.mtSee); mateUnder.set(d.mtSee, "review"); mateShow = d.mtSee; return renderMain(); }
    const fold = d.mtAsked || d.mtFull, what = d.mtFull ? "review" : "asked";
    if (fold) { if (mateUnder.get(fold) === what) mateUnder.delete(fold); else { mateUnder.set(fold, what); mateShow = fold; } return renderMain(); }
    if (el.getAttribute("aria-disabled") === "true") return toast("Commit is held: another crew member has uncommitted changes in one of its files");
    renderMain();
    mateAct(d.mtSid, d.mtAgent, d.mtAct);
  }, true);
}
