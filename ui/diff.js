// ---------- The Files tab: what the open session changed, from git ----------
// A tab beside Chat (after Agents) for a session with changes, its file count on it ("Files 17"), as the
// Desk's Files tab is named. Its list is the Desk's (diff_overlay.js fileListHtml: biggest first, the first 3, then
// "and N more files ›"), a click on a file opening it over the page with this tab's other files beside it. Git
// runs through Cue's read-only git (extensions.rs diff_git), in the session's folder, on this Mac or its machine:
//   This session's edits  the files the session edited (from its log), wherever they are: their changes not committed yet
//   This turn             the session's folder since its latest turn began (Cue's snapshot of it then)
//   Whole session         the session's folder since its first turn Cue saw began
//   Uncommitted           everything not committed in the session's folder, whoever changed it
// A crew member's Diff (team.js) opens it on that member's files only, its diff as the hub reads it (team_action
// "diff"), a chip on top to go back to the whole diff.
// It is every chat's Files tab (step 9 of docs/chat-surfaces-inventory.md): the Board's session pane, a Desk session's
// or item's page (the same sections, then one per item the session worked on: "#id · title" with that item's files)
// and a Desk crew member's page (that member's files only, as its Diff). One page at a time shows, so it is one element
// kept across redraws (so the list stays where you scrolled, per surface), moved into its slot after each draw
// (placeDiff). It follows the open session (on the Desk, the page whose tab row asked for it, diffWant) whether it
// shows or not, so the tab and its count show before it's opened.
const DIFF_TAB = ":diff";   // its tab's data-stab (extensions.js): no extension's name has a colon
/** What a chat's Files tab says while its session hasn't changed a file (the Board's and the Desk's, chat/tabs.js). */
const DIFF_EMPTY = "No files changed in this session yet.";
const DIFF_SCOPES = [["edits", "This session's edits"], ["turn", "This turn"], ["session", "Whole session"], ["uncommitted", "Uncommitted"]];
const DIFF_SINCE = { edits: "not committed yet", turn: "since its latest turn began", session: "since its first turn here", uncommitted: "not committed" };
/** How many files each list shows before "and N more files ›" (as the Desk's). */
const DIFF_LIST_FIRST = 3;
/** New files in a folder (two levels deep at most) with more than this many are one row, not one per file. */
const DIFF_BULK = 20;
const diffTabs = new Map();   // sid → { badge: "17" (its file count), any: it has changes }
/** What the page shows: the session, its scope, and a crew member's files when it's filtered to them. */
const dv = { el: null, cur: null, scope: null, seq: 0, key: "", picked: false, noTools: false, files: [], secs: [], top: 0, member: null,
  tgt: null, tops: new Map(), items: [], itemSig: "[]", last: null };
/** What the page is for: `{ key, sid }`, the surface (its scroll kept by `key`) and the session it reads; on the Desk
 *  `desk: true`, with `items()` (each item's section: { head, files: parsed or null while read, names, cwd }) or
 *  `member` (a crew member's files only: { sid: its lead, agent, name, fixed: true }) and `sig` (read again when it
 *  changes). The Board's is its open session's; the Desk's is the last asked for by a Desk tab row in this draw. */
let dvDeskWant = null;
/** A Desk chat's Files tab, drawn: the page is for target `t` (see dvDeskWant) after this draw. */
const diffWant = (t) => { dvDeskWant = t; };

const diffOn = (sid) => !!sid && chatTabOnBoard(sid) === "files";
const dvBase = (s, sc) => (sc === "turn" ? s.turn_from : sc === "session" ? s.session_from : null);
const dvUsable = (s, sc) => sc === "edits" || sc === "uncommitted" || !!dvBase(s, sc);
const dvHome = (p) => p.replace(/^\/(Users|home)\/[^/]+/, "~");
const dvPlural = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;

/** Read-only git in session `s`'s folder (Cue's record of it, not the page's). */
function dvGit(s, op, params = {}) {
  const x = sessionOf(s.id) || (state.live || []).find((q) => q.session_id === s.id) || {};
  return invoke("diff_git", { op, folder: x.cwd || "", machine: x.machine || null, against: params.against || null, path: params.path || null, transcript: x.transcript_path || null });
}

/** A unified diff (several files' worth) as files: path, new or not, lines, and +/- counts. Lines that aren't part of
 *  a diff (a crew member's "notes/x.md: not in a git repository", say) are `notes`. */
function diffParse(text) {
  const files = [], notes = [];
  let f = null;
  for (const line of String(text || "").split("\n")) {
    if (line.startsWith("diff --git ")) { const m = line.match(/^diff --git a\/(.*) b\/(.*)$/); f = { path: m ? (m[1] === "dev/null" ? m[2] : m[1]) : line.slice(11), to: m ? m[2] : "", lines: [], add: 0, del: 0, isNew: false }; files.push(f); continue; }
    if (f && line.startsWith("new file")) f.isNew = true;
    if (/^(index |--- |\+\+\+ |new file|deleted file|similarity|rename |old mode|new mode|Binary)/.test(line)) { if (f) continue; }
    if (line.startsWith("@@") && f) f.lines.push(["h", line]);
    else if (line.startsWith("+") && f) { f.add++; f.lines.push(["a", line]); }
    else if (line.startsWith("-") && f) { f.del++; f.lines.push(["d", line]); }
    else if (/^[ \\]/.test(line) && f) f.lines.push(["", line]);
    else if (line.trim()) { notes.push(line.trim()); f = null; }
  }
  return { files, notes };
}

/** New files, apart from folders full of them (build output git isn't told to ignore, say). */
const dvDirOf = (p) => { const parts = p.split("/"); return parts.length < 2 ? "" : parts.slice(0, Math.min(2, parts.length - 1)).join("/") + "/"; };
function diffBulk(paths) {
  const groups = new Map();
  for (const p of paths) { const d = dvDirOf(p); if (d) groups.set(d, (groups.get(d) || 0) + 1); }
  const bulk = [...groups].filter(([, n]) => n > DIFF_BULK).map(([dir, n]) => ({ dir, n }));
  const inBulk = new Set(bulk.map((b) => b.dir));
  return { single: paths.filter((p) => !inBulk.has(dvDirOf(p))), bulk };
}

/** A crew member's files, each with its repo when they span repos. The hub's diff names a file in the member's own
 *  folder's repo from that repo's top, and one in another repo under that repo's label ("site/x.md"). `files` are its
 *  files as the stream gave them; `tops` the repo top of each absolute one's folder (and of its own folder: `home`).
 *  Each parsed file gets `repo` (shown only when there's more than one) and its path within it. */
function diffRepos(parsed, files, home, tops) {
  const bare = (p) => (p.startsWith("/private/") ? p.slice(8) : p);
  const homeTop = bare(home || "").replace(/\/$/, "");
  const name = (top) => top.split("/").filter(Boolean).pop() || top;
  // Every other repo's files as the hub writes them: its label, then the path from its top.
  const known = [];
  for (const f of files) {
    if (!f.startsWith("/")) continue;
    const top = bare(tops[f] || "").replace(/\/$/, "");
    if (!top || top === homeTop || !bare(f).startsWith(top + "/")) continue;
    known.push({ rest: bare(f).slice(top.length + 1), top });
  }
  for (const x of parsed) {
    const k = known.find((r) => x.path.endsWith("/" + r.rest) && name(r.top) === x.path.slice(0, -r.rest.length - 1).split("/").pop());
    if (k) { x.repo = x.path.slice(0, -k.rest.length - 1); x.path = k.rest; } else x.repo = homeTop ? name(homeTop) : "";
  }
  return new Set(parsed.map((x) => x.repo)).size > 1;
}

function dvElement() {
  if (dv.el) return dv.el;
  const el = document.createElement("div");
  el.className = "dv";
  el.innerHTML = `<header class="dv-head"><span class="dv-chip-at"></span><span class="dv-seg"></span><span class="dv-sum"></span><span class="grow"></span><button class="dv-refresh" data-dv-refresh>Refresh</button></header><div class="dv-body dkn-sfiles"></div>`;
  // The list's look is the Desk Files tab's: .dkn-sfiles (desk-c.css) gives its padding and section heads.
  const body = el.querySelector(".dv-body");
  body.addEventListener("scroll", () => { if (body.isConnected) dv.top = body.scrollTop; });
  dv.el = el;
  return el;
}
const dvPart = (sel) => dvElement().querySelector(sel);
const dvNote = (html) => { dvPart(".dv-body").innerHTML = html; };

function dvDrawScope() {
  const s = dv.cur, member = dvMemberOn();
  dvPart(".dv-seg").hidden = !!member;
  dvPart(".dv-seg").innerHTML = DIFF_SCOPES.map(([k, label]) => `<button data-dv-scope="${k}" class="${k === dv.scope ? "on" : ""}" ${s && dvUsable(s, k) ? "" : "disabled"}>${label}</button>`).join("");
  dvPart(".dv-chip-at").innerHTML = member && !member.fixed ? `<span class="dv-chip">${esc(member.name)}'s ${dvPlural(member.n ?? 0, "file")}<button data-dv-all aria-label="The whole diff">✕</button></span>` : "";
}

/** The tab's count and whether it shows: `badge` "" leaves the count off. Redraws when either changes. */
function dvTab(sid, badge, any) {
  const was = diffTabs.get(sid) || {}, now = { badge: badge ?? was.badge ?? "", any: any ?? was.any ?? false };
  diffTabs.set(sid, now);
  if (was.badge !== now.badge || !!was.any !== !!now.any) renderMain();
}

async function dvLoad() {
  const s = dv.cur, my = ++dv.seq;
  if (!s) { dvPart(".dv-sum").textContent = ""; dvNote(`<div class="dv-note">Open a session to see what it changed.</div>`); return; }
  if (dvMemberOn()) return dvLoadMember(my);
  if (!dv.scope || !dvUsable(s, dv.scope)) { dv.scope = "edits"; dv.picked = false; }
  dvDrawScope();
  dvNote(`<div class="dv-note">Reading git…</div>`);
  try {
    if (dv.scope === "edits") {
      const r = await dvGit(s, "edited");
      if (my !== dv.seq) return;
      // No edits with its edit tools (an agent that edits through shell commands, say: the log can't say which files
      // those changed): unless you picked this view, show the folder since this turn began.
      if (!(r.files || []).length && !dv.picked) { dv.scope = dvUsable(s, "turn") ? "turn" : "uncommitted"; dv.noTools = true; return dvLoad(); }
      dv.noTools = false;
      return await dvEdits(s, r.files || [], my);
    }
    const got = await diffSince(s, dvBase(s, dv.scope));
    if (my !== dv.seq) return;
    if (!got) { dvShow(s, [], [], `<div class="dv-note">${esc(s.machine ? `Couldn't read git on ${s.machine}.` : "This folder isn't in a git repository.")}</div>`); return; }
    dvShow(s, got.files, got.bulk);
  } catch (e) {
    if (my === dv.seq) dvNote(`<div class="dv-note">${esc(e?.message || e)}</div>`);
  }
}

/** What session `s`'s folder changed since `base` (a commit and the files git wasn't tracking then; none: since
 *  HEAD), as { files, bulk }: new files git isn't tracking come with their content (the first 20; the rest by name).
 *  Null when the folder isn't in a git repository (or its machine can't be reached). The Desk reads a turn's this way (desk/files.js). */
async function diffSince(s, base) {
  const top = await dvGit(s, "toplevel");
  if (top.code !== 0) return null;
  const [diff, others] = await Promise.all([dvGit(s, "diff", { against: base ? base.commit : "HEAD" }), dvGit(s, "untracked")]);
  // Untracked before: listed, or inside a folder untracked as a whole (an entry ending in "/", changes.rs Base).
  const before = new Set(base ? base.untracked : []), dirs = [...before].filter((u) => u.endsWith("/"));
  const had = (p) => before.has(p) || dirs.some((d) => p.startsWith(d));
  const { single, bulk } = diffBulk(others.stdout.split("\n").filter((p) => p && !had(p)));
  const shown = await Promise.all(single.slice(0, 20).map((p) => dvGit(s, "new_file", { path: p }).then((r) => r.stdout, () => "")));
  const files = diffParse(diff.stdout + shown.join("")).files;
  for (const p of single.slice(20)) files.push({ path: p, isNew: true, lines: [], add: 0, del: 0, unread: true });
  return { files, bulk };
}

/** What session `s`'s folder's repo changed since the session began, tracked files only, as { top, files }: what an
 *  edited file that's committed now changed. Two git reads (no untracked files: a committed file is tracked). Null
 *  outside a git repository. */
async function dvSessionDiff(s) {
  const top = await dvGit(s, "toplevel");
  if (top.code !== 0) return null;
  const diff = await dvGit(s, "diff", { against: s.session_from.commit });
  return { top: top.stdout.trim().replace(/\/$/, ""), files: diffParse(diff.stdout).files };
}

/** This session's edits: each file it edited, with its changes now. The session's own files come first; what each of
 *  its background agents edited follows, under a heading per agent (`by`: "" for the session, else the agent's
 *  description). Files with nothing left uncommitted are "Already committed", each with what the session changed in it
 *  (Whole session's diff of that file), or, with no change left even since the session began, "Edited, then changed
 *  back". `my`: the read this is for (dv.seq). */
async function dvEdits(s, results, my) {
  const files = [], quiet = [], done = [];
  const root = (s.folder || "").replace(/\/$/, "");
  const short = (p) => (root && p.startsWith(root + "/") ? p.slice(root.length + 1) : dvHome(p));
  for (const r of results) {
    const f = r.diff && diffParse(r.diff).files[0];
    if (f) files.push({ ...f, path: short(r.path), isNew: !!r.new, by: r.by || "" });
    else if ((r.note || "no uncommitted changes") === "no uncommitted changes") done.push(r);
    else quiet.push({ path: short(r.path), full: r.path, note: r.note || "" });
  }
  // Committed since: the folder's repo's diff since the session began has their changes (by the name a file has
  // now, so a renamed one too). A file outside that repo isn't in it, and keeps the plain line.
  const committed = [];
  if (done.length) {
    const whole = dvUsable(s, "session") ? await dvSessionDiff(s).catch(() => null) : null;
    if (my !== dv.seq) return;
    for (const r of done) {
      const inside = whole && r.path.startsWith(whole.top + "/");
      const f = inside && whole.files.find((x) => r.path === whole.top + "/" + (x.to || x.path));
      if (f?.add || f?.del) committed.push({ ...f, path: short(r.path) });
      else quiet.push({ path: short(r.path), full: r.path, note: "", head: inside ? "Edited, then changed back" : "Also edited, nothing uncommitted now" });
    }
  }
  const byAgent = new Map();
  for (const f of files) if (f.by) (byAgent.get(f.by) || byAgent.set(f.by, []).get(f.by)).push(f);
  const sections = [{ head: DIFF_SCOPES[0][1], files: files.filter((f) => !f.by) }, ...[...byAgent].map(([by, fs]) => ({ head: `Edited by the ${by} agent`, files: fs })),
    { head: "Already committed", files: committed }];
  dvShow(s, files, [], "", quiet, results.length, sections);
}

const dvLines = (x) => (x.unread ? `<div class="h">A new file git isn't tracking yet.</div>` : x.lines.map(([k, l]) => `<div class="${k}">${esc(l)}</div>`).join(""));
const dvCounts = (files) => ({ add: files.reduce((n, x) => n + x.add, 0), del: files.reduce((n, x) => n + x.del, 0), count: files.length });

/** The files as the Desk lists them (fileListHtml), one section per `{ head, files, cls }` (by repo, or by who edited
 *  them), each biggest first; folders full of new files as rows in the first list; then files with nothing left.
 *  `dv.files` is every listed file in that order, so the overlay's ↑ ↓ go through all of them. */
function dvFilesHtml(sections, bulk = [], quiet = []) {
  const all = [];
  const bulkRows = bulk.map((b) => `<div class="ib-file dv-bulk"><code>${esc(b.dir)}</code><span class="ib-new">${b.n.toLocaleString()} new files</span></div>`).join("");
  const html = sections.filter((x) => x.files.length || (bulkRows && x === sections[0])).map((x, k) => {
    const files = deskBySize(x.files), from = all.length;
    all.push(...files);
    const at = (n) => `data-dv-file="${from + n}"`;
    let list = fileListHtml(files, { attrs: at, more: at(DIFF_LIST_FIRST), max: DIFF_LIST_FIRST, extra: k === 0 ? bulkRows : "" });
    if (k === 0 && bulkRows) list += `<div class="dv-why dv-bulk-note">Files git isn't tracking and isn't told to ignore. If it's build output, add ${bulk.map((b) => esc(b.dir)).join(", ")} to .gitignore.</div>`;
    return deskPsec(`${esc(x.head)} · ${files.length}`, list, `dk-pfiles${x.cls ? ` ${x.cls}` : ""}`);
  }).join("");
  dv.files = all;
  dv.secs = sections.map((x) => ({ head: `${x.head} · ${x.files.length}`, n: x.files.length }));
  // Files with nothing to list, under their heading (each its own, else the list's, else "Also edited…").
  const groups = new Map();
  // A plain name opens the file as it is now, in the file viewer (file_view.js), for a session on this Mac only: one on
  // another machine is never looked up here.
  const local = !(dv.cur && typeof sessionOf === "function" && sessionOf(dv.cur.id)?.machine);
  for (const q of quiet) { const h = q.head || quiet.head || "Also edited, nothing uncommitted now"; (groups.get(h) || groups.set(h, []).get(h)).push(q); }
  return html + [...groups].map(([h, qs]) => `<div class="dv-quiet"><div class="dv-quiet-h">${esc(h)}</div>${qs.map((q) => { const cells = `<code>${esc(q.path)}</code>${q.note && q.note !== "no uncommitted changes" ? `<span>${esc(q.note)}</span>` : ""}`; return local ? `<button class="dv-quiet-r" data-dv-view="${esc(q.full || q.path)}"${q.cwd ? ` data-dv-cwd="${esc(q.cwd)}"` : ""}>${cells}</button>` : `<div class="dv-quiet-r">${cells}</div>`; }).join("")}</div>`).join("");
}

/** File `n` of the list, over the page, the tab's other files beside it (diff_overlay.js). */
function dvOpenFile(n) {
  const s = dv.cur, m = dvMemberOn(), name = m?.fixed ? m.name : s ? nameOf(s.id, sessionOf(s.id)?.project || "") : "";
  const sub = m ? `${m.name}'s files` : (DIFF_SCOPES.find(([k]) => k === dv.scope) || [])[1] || "";
  diffOverlay(name || "Files", sub, dv.files, n, dv.secs);
}

function dvShow(s, files, bulk, note = "", quiet = [], edited = 0, sections = null) {
  const { add, del, count } = dvCounts(files), scope = dv.scope, since = DIFF_SINCE[scope];
  const nBulk = bulk.reduce((n, b) => n + b.n, 0);
  const also = bulk.length ? ` · and ${nBulk.toLocaleString()} new files in ${bulk.length === 1 ? esc(bulk[0].dir) : `${bulk.length} folders`}` : "";
  const what = scope === "edits" ? (edited ? `of the ${dvPlural(edited, "file")} it edited, ` : "") : "";
  const why = dv.noTools && scope !== "edits" ? `<div class="dv-why">It hasn't edited files with its edit tools (shell commands don't say which files they change), so this shows its folder.</div>` : "";
  dvPart(".dv-sum").innerHTML = (count ? `<b>${dvPlural(count, "file")}</b> <span class="dv-n"><span class="dv-add">+${add}</span> <span class="dv-del">−${del}</span></span> · ${what}${since}` : scope === "edits" && !edited ? "It hasn't edited any files" : `No changes ${since}`) + also;
  const auto = scope === "edits" || scope === "turn";
  dvTab(s.id, auto ? (count ? String(count) : "") : undefined, auto || !dv.picked ? count > 0 || bulk.length > 0 : undefined);
  dv.last = [s, files, bulk, note, quiet, edited, sections];
  // On the Desk, each item's files after git's (dvItemParts).
  const it = dvItemParts();
  if (note) return dvNote(why + note + (it.any ? dvFilesHtml(it.secs, [], it.quiet) : ""));
  // Nothing at all and no view picked (the tab is always there): the one line every chat's Files says.
  if (!count && !bulk.length && !quiet.length && !(sections || []).some((x) => x.files.length) && !it.any) return dvNote(!dv.picked ? `<div class="dv-note">${DIFF_EMPTY}</div>`
    : why + `<div class="dv-note">${scope === "edits" ? "It hasn't edited any files yet." : `No changes ${since}.`}</div>`);
  // A list only: a file's lines are drawn when it's opened over the page, so a change to hundreds of files stays quick.
  dvNote(why + dvFilesHtml([...(sections || [{ head: DIFF_SCOPES.find(([k]) => k === scope)[1], files }]), ...it.secs], bulk, [...quiet, ...it.quiet]));
}

/** The items' sections (a Desk session's, dv.items): each item's files read, as a section of the list; the files it
 *  says it's on that have no change to show (not read yet, or nothing left), as plain names under its heading, each
 *  opening the file as it is. `any`: there's something to list. */
function dvItemParts() {
  const secs = [], quiet = [];
  for (const x of dv.items) {
    const files = x.files || [];
    if (files.length) secs.push({ head: x.head, files });
    else for (const p of x.names) quiet.push({ path: p, full: p, note: "", head: x.head, cwd: x.cwd || "" });
  }
  return { secs, quiet, any: secs.length > 0 || quiet.length > 0 };
}
/** The Files page shown on the Desk: its items as they are now (each item's files are read as they're asked for);
 *  changed since the list was drawn, it's drawn again from the git it last read. */
function dvItemsNow() {
  const list = dv.tgt?.items ? dv.tgt.items() : [];
  const sig = JSON.stringify(list.map((x) => [x.head, x.files ? x.files.map((f) => [f.path, f.add, f.del]) : null, x.names]));
  if (sig === dv.itemSig) return;
  dv.itemSig = sig;
  dv.items = list;
  if (dv.last && !dvMemberOn()) dvShow(...dv.last);
}

// ---------- a crew member's files ----------
/** The crew member the page is filtered to, when it's for the session showing. */
const dvMemberOn = () => dv.tgt?.member || (dv.member && dv.cur && !dv.tgt?.desk && dv.member.sid === dv.cur.id ? dv.member : null);

/** A crew member's Diff (team.js): the session's Files tab, on that member's files. */
function diffShowMember(sid, agent, name) {
  chatTabSetBoard(sid, "files");
  dv.member = { sid, agent, name, n: null };
  if (dv.cur?.id === sid && !dv.tgt?.desk) dvLoad();
  renderMain();
}

async function dvLoadMember(my) {
  const m = dvMemberOn(), s = dv.cur;
  dvDrawScope();
  dvPart(".dv-sum").textContent = "";
  dvNote(`<div class="dv-note">Reading its diff…</div>`);
  let text;
  try { text = await invoke("team_action", { sessionId: m.sid, agent: m.agent, action: "diff" }); }
  catch (e) { if (my === dv.seq) dvNote(`<div class="dv-note">Couldn't read its diff: ${esc(e?.message || e)}</div>`); return; }
  if (my !== dv.seq) return;
  const parsed = diffParse(text);
  // On its own page (the Desk's), without its scratch files and installed packages, as its row lists them.
  const files = m.fixed && typeof deskMateShown === "function" ? deskMateShown(parsed.files) : parsed.files, notes = parsed.notes;
  // Its files outside its own folder: each one's repo, so a file can say which repo it's in.
  const t = (sessionOf(m.sid)?.team || []).find((x) => x.agent_id === m.agent || x.call === m.agent) || {};
  const given = t.files || [], folder = t.worktree || s.folder || "";
  const away = given.filter((f) => f.startsWith("/") && !(folder && f.startsWith(folder.replace(/\/$/, "") + "/")));
  const tops = {};
  let home = "";
  if (away.length) {
    const topOf = (dir) => invoke("diff_git", { op: "toplevel", folder: dir, machine: s.machine || null, against: null, path: null, transcript: null }).then((r) => (r.code === 0 ? r.stdout.trim() : ""), () => "");
    const dirs = [...new Set(away.map((f) => f.replace(/\/[^/]*$/, "") || "/"))];
    const [h, ...rest] = await Promise.all([folder ? topOf(folder) : "", ...dirs.map(topOf)]);
    if (my !== dv.seq) return;
    home = h;
    for (const f of away) tops[f] = rest[dirs.indexOf(f.replace(/\/[^/]*$/, "") || "/")];
  }
  const spans = diffRepos(files, given, home, tops);
  m.n = files.length;
  if (m.fixed) dvTab(dv.tgt.key, files.length ? String(files.length) : "", files.length > 0);
  dvDrawScope();
  const { add, del, count } = dvCounts(files);
  dvPart(".dv-sum").innerHTML = count ? `<span class="dv-n"><span class="dv-add">+${add}</span> <span class="dv-del">−${del}</span></span> · not committed yet` : "";
  const quiet = notes.map((n) => { const i = n.indexOf(": "); return i > 0 ? { path: n.slice(0, i), note: n.slice(i + 2) } : { path: n, note: "" }; });
  quiet.head = "Not shown";
  if (!count && !quiet.length) return dvNote(`<div class="dv-note">No changes.</div>`);
  // One list, or one per repo when its files span repos.
  const repos = spans ? [...new Set(files.map((f) => f.repo))] : [];
  const sections = spans ? repos.map((r) => ({ head: r || "Other", files: files.filter((f) => f.repo === r), cls: "dv-repo" })) : [{ head: "Changed so far", files }];
  dvNote(dvFilesHtml(sections, [], quiet));
}

// ---------- the tab, its slot, and following the open session ----------
/** The tab's count, after its word. */
const diffBadge = (sid) => { const b = diffTabs.get(sid)?.badge; return b ? `<span class="stab-n">${esc(b)}</span>` : ""; };
/** Where the page goes, in place of the chat (extensions.js placeExt hides the chat under it). */
const diffSlot = (sid) => (diffOn(sid) ? `<div class="dv-slot" data-diff-slot></div>` : "");

/** Cue's view of the page's session changed (a different one or surface, or a turn began or ended): read it again.
 *  `t`: what the page is for (dvDeskWant), null for nothing. */
function dvFollow(t) {
  const s = t?.sid ? extSessionInfo(t.sid) : null;
  const key = s ? JSON.stringify([t.key, s.id, s.state, s.turn_from?.commit, s.session_from?.commit, t.sig || ""]) : "";
  if (key === dv.key) { dv.cur = s || dv.cur; if (t) dv.tgt = t; return; }
  const other = !dv.cur || !s || dv.tgt?.key !== t.key;
  // Each surface keeps where its list was scrolled.
  if (other && dv.tgt) dv.tops.set(dv.tgt.key, dv.top);
  dv.key = key;
  dv.cur = s;
  dv.tgt = s ? t : null;
  if (other) {
    dv.scope = null; dv.noTools = false; dv.top = (s && dv.tops.get(t.key)) || 0; dv.items = []; dv.itemSig = "[]"; dv.last = null;
    if (dv.member && dv.member.sid !== s?.id) dv.member = null;
  }
  if (s) dvLoad();
}

/** After each draw: follow the open session (on the Desk, the page whose Files tab was drawn), and put the page in its
 *  slot (where it was scrolled). */
function placeDiff() {
  const desk = view === "desk", sid = desk ? null : openSid();
  dvFollow(desk ? dvDeskWant : sid ? { key: chatTabBoardKey(sid), sid } : null);
  dvDeskWant = null;
  const slot = document.querySelector(desk ? ".dk-right [data-diff-slot]" : ".active-pane [data-diff-slot]");
  if (!slot) return;
  dvItemsNow();
  const el = dvElement(), top = dv.top;
  if (el.parentNode !== slot) { slot.append(el); el.querySelector(".dv-body").scrollTop = top; }
}

if (typeof document !== "undefined") document.addEventListener("click", (e) => {
  // The tab itself (extensions.js opens it): the whole diff, not a crew member's.
  if (e.target.closest?.(`[data-stab="${DIFF_TAB}"]`) && dvMemberOn()) { dv.member = null; dv.top = 0; dvLoad(); return; }
  const t = e.target.closest?.("[data-dv-scope], [data-dv-refresh], [data-dv-all], [data-dv-file], [data-dv-view]");
  if (!t) return;
  e.stopPropagation();
  if (t.dataset.dvView != null) return fileView(t.dataset.dvView, dv.cur?.id || null, t.dataset.dvCwd || null);
  if (t.dataset.dvFile != null) return dvOpenFile(+t.dataset.dvFile);
  if (t.dataset.dvAll != null) { dv.member = null; dv.top = 0; return dvLoad(); }
  if (t.dataset.dvRefresh != null) return dvLoad();
  if (t.disabled) return;
  dv.scope = t.dataset.dvScope;
  dv.picked = true;
  dvLoad();
}, true);
