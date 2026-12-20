// Cue UI — Read: markdown files you opened from a chat (a .md path in a reply, or in the mini window) or picked with
// Open file… (any file: markdown drawn, other text as it is, a picture shown, anything else a line saying so), one
// open at a time with Listen, beside the ones you opened before and the open one's headings.
// ---------- Read: Recent | New docs · the file · Contents ----------
// Recent, Starred (#1033: no limit) and New docs are the left list's tabs; Recent and New docs at most 15 files. Recent is your latest files opened
// here (a longer list stored before is cut on load), newest first by when you first opened each (opening one again doesn't move
// it), kept in this window's storage: a list of paths, nothing copied. The
// file is read from disk each time it's opened, again when Cue comes forward and every 2s while Read shows it (an edit made meanwhile shows), by
// read_doc (ipc/docs.rs). Opened from a session, its head has ‹ <session> chat back to it.
const READ_KEEP = 15;
let readDoc = null;       // { path, kind, text, img, size, modified_ms, sid, from }: the file open in Read; from "new" when picked in New docs
let readTried = false;    // Read opened with nothing open: the newest of Recent asked for once
let readRecent = [];      // [{ path, sid, project, at }], newest first
try { readRecent = JSON.parse(localStorage.getItem("cue.readRecent") || "[]").filter((r) => r?.path).slice(0, READ_KEEP); } catch {}
let readNew = [];         // [{ path, top, created_ms, modified_ms }]: the newest .md files in your sessions' repos
let readNewAt = 0;        // when they were last asked for
let readTab = "recent";   // the left list's tab: "recent", "starred" or "new", kept in this window's storage
try { const t = localStorage.getItem("cue.readTab"); if (t === "new" || t === "starred") readTab = t; } catch {}
// Starred (#1033): docs you starred with ☆ in the open doc's head, newest starred first, no limit; kept in this
// window's storage as Recent is (paths only, nothing copied).
let readStars = [];       // [{ path, sid, at }], newest starred first
try { readStars = JSON.parse(localStorage.getItem("cue.readStars") || "[]").filter((r) => r?.path); } catch {}
const readStarred = (path) => readStars.some((r) => r.path === path);
/** ☆ / ★ on the open doc: starred goes to the top of Starred; starred again, it comes off. */
function readStar(path) {
  if (readStarred(path)) readStars = readStars.filter((r) => r.path !== path);
  else readStars = [{ path, sid: (readDoc?.path === path && readDoc.sid) || null, at: now() }, ...readStars];
  try { localStorage.setItem("cue.readStars", JSON.stringify(readStars)); } catch {}
  renderMain();
}
const readKeyOf = (path) => `file:${path}`;
const readName = (path) => String(path).split("/").pop();
/** A file's project, as Cue names it: the project of the session on this Mac whose folder holds it (the deepest), or
 *  one whose folder is in its repo (`top`); else the repo's folder name, else the file's own folder. */
function readProject(path, top = "") {
  return readPlace(path, top).name;
}
/** The project a file is in (readProject) and its folder within it ("docs/dev"; "" at the project's top); a file in
 *  no project's folder: its own folder, shortened, as `dir`. */
function readPlace(path, top = "") {
  const local = state.sessions.filter((s) => !s.machine && s.cwd && s.project);
  const into = local.filter((s) => path.startsWith(`${s.cwd.replace(/\/+$/, "")}/`)).sort((a, b) => b.cwd.length - a.cwd.length)[0]
    || (top && local.find((s) => s.cwd === top || s.cwd.startsWith(`${top}/`)));
  const dirOf = (root) => path.slice(root.replace(/\/+$/, "").length + 1).replace(/\/?[^/]*$/, "");
  if (into) return { name: projLabel(into.project), dir: dirOf(path.startsWith(`${into.cwd}/`) ? into.cwd : top) };
  if (top) return { name: readName(top), dir: dirOf(top) };
  const folder = path.replace(/\/[^/]*$/, "");
  return { name: readName(folder), dir: shortPath(folder.replace(/^\/Users\/[^/]+/, "~")) };
}

/** A file in Recent: one opened for the first time goes on top; one opened before stays where it is (the list never
 *  moves under your clicks), its session kept up to date. */
function readRemember(path, sid) {
  const was = readRecent.find((r) => r.path === path);
  if (was) { if (sid) Object.assign(was, { sid, project: sessionOf(sid)?.project || was.project }); }
  else readRecent = [{ path, sid: sid || null, project: (sid && sessionOf(sid)?.project) || "", at: now() }, ...readRecent].slice(0, READ_KEEP);
  try { localStorage.setItem("cue.readRecent", JSON.stringify(readRecent)); } catch {}
}
/** A file in Read: found from `cwd` when it's a session's (ipc/docs.rs read_doc: as written, from the folders up to
 *  its repo's top, or by name; else in session `sid`'s scratch folder, or another's of that folder), remembered in Recent, its start in view. */
function readOpen(path, sid = null, cwd = null, from = "") {
  if (typeof rdeSave === "function" && rdePending()) rdeSave();   // what you typed in the open doc, saved first (read_edit.js)
  return readFetch(path, cwd, sid).then((f) => {
    if (readDoc?.path !== f.path) readPicked = null, readAt = 0;
    if (typeof rdeFresh === "function") rdeFresh();
    readDoc = { ...f, sid, from };
    readRemember(f.path, sid);
    view = "read";
    sheet = null;
    renderMain();
    document.querySelector(".rdv-scroll")?.scrollTo(0, 0);
  }, (err) => toast(String(err)));
}
/** A file as Read shows it, `kind` saying how: "md" (read_doc: found as a reply names it), else as the pop-up viewer
 *  reads any file (ipc/docs.rs peek_file): "text", "image" (its picture in `img`), or "other" (not text, or too big). */
function readFetch(path, cwd = null, sid = null) {
  if (isDocPath(path)) return invoke("read_doc", { path, cwd, sid }).then((f) => ({ ...f, kind: "md" }));
  return invoke("peek_file", { path, cwd, sid }).then((f) => f.kind !== "image" ? f
    : invoke("image_data", { path: f.path }).then((img) => ({ ...f, img }), () => ({ ...f, kind: "other" })));
}
/** Open file…: the Mac's file picker; the file chosen opens in Read as one opened from a chat does. */
function readPick() {
  invoke("pick_file", { prompt: "Open a file in Read" }).then((path) => path && readOpen(path), (err) => toast(`Couldn't open the file picker: ${err}`));
}
/** The open file read again when Cue comes forward, and every READ_POLL ms while Read shows it (#1839: an edit made
 *  with Cue in front shows within seconds; the page keeps its place, render.js SCROLLERS). Not while Listen reads it:
 *  its sentences would move under it; not while your own save is on its way (it would come back as the old file). */
function readRefresh() {
  const d = readDoc;
  if (!d || view !== "read" || listening?.key === readKeyOf(d.path)) return;
  if (typeof rdeSaving !== "undefined" && rdeSaving) return;
  const was = d.modified_ms;
  readFetch(d.path).then((g) => {
    // Your save landed meanwhile (it moved modified_ms on): what was read may be from before it.
    if (readDoc !== d || d.modified_ms !== was || g.modified_ms === d.modified_ms) return;
    // Changed on disk while you have edits not saved yet: you're told, and choose (read_edit.js).
    if (typeof rdeOnRefresh === "function" && rdeOnRefresh(d, g)) return;
    if (typeof rdeFresh === "function") rdeFresh();
    readDoc = { ...d, ...g };
    renderMain();
  }, () => {});
}
addEventListener("focus", readRefresh);
const READ_POLL = 2000;
// Pictures are read again only when Cue comes forward: each read carries the whole picture.
setInterval(() => { if (!document.hidden && readDoc && readDoc.kind !== "image") readRefresh(); }, READ_POLL);
/** New docs: the markdown files made most recently in the repos of your sessions on this Mac (ipc/docs.rs
 *  recent_docs; another machine's folders are never looked at here). Asked for when Read shows, at most once a
 *  minute, and when Cue comes forward. */
function readLoadNew(force = false) {
  if (!force && now() - readNewAt < 60000) return;
  readNewAt = now();
  const folders = [...new Set(state.sessions.filter((s) => !s.machine && s.cwd).map((s) => s.cwd))];
  invoke("recent_docs", { folders, limit: READ_KEEP }).then((list) => { readNew = list || []; if (view === "read") renderMain(); }, () => {});
}
addEventListener("focus", () => { if (view === "read") readLoadNew(true); });
/** Read's ‹: Back, the window's own (app/goback.js), to where you were before; with nothing to go back to, the chat
 *  you came from (open behind Read), else the Board. */
function readBackName() {
  const sid = readBackSid();
  return (typeof goBackName === "function" && goBackName()) || (sid ? `${nameOf(sid, sessionOf(sid).project)} chat` : "");
}
/** The chat ‹ goes back to without a Back: the one you came from, open behind Read. */
function readBackSid() {
  const sid = current()?.s?.session_id;
  return sid && sessionOf(sid) ? sid : null;
}
function readBack() {
  if (typeof goStep === "function" && goStep(-1)) return;
  const sid = readBackSid();
  if (sid) setActive(null, sid);
  else { view = "board"; renderMain(); }
}
/** The left list's tab: Recent, Starred or New docs. */
function readSetTab(tab) {
  readTab = tab === "new" || tab === "starred" ? tab : "recent";
  try { localStorage.setItem("cue.readTab", readTab); } catch {}
  renderMain();
}
function readForget(path) {
  readRecent = readRecent.filter((r) => r.path !== path);
  try { localStorage.setItem("cue.readRecent", JSON.stringify(readRecent)); } catch {}
  if (readDoc?.path === path) readDoc = null;
  renderMain();
}

/** Contents: the headings of the file as drawn (md's doc headings carry their level), in order; `text` is md's
 *  own escaped HTML with the tags taken out, so it goes into the page as it is. */
function readHeadings(html) {
  return [...html.matchAll(/<h4[^>]*? class="dh(\d)">([\s\S]*?)<\/h4>/g)].map((m, n) => ({ n, lv: +m[1], text: m[2].replace(/<[^>]+>/g, "") }));
}
/** The heading you're in: the last one whose top is above the top of the page, marked in Contents as you scroll (or
 *  Listen scrolls). Without a redraw. */
let readPicked = null;    // the heading picked in Contents: stays marked while it's in view (the end of a short file can't scroll it to the top)
let readAt = 0;           // the heading marked in Contents (kept across a redraw)
function readTrack() {
  const sc = document.querySelector(".rdv-scroll");
  if (!sc) return;
  const box = sc.getBoundingClientRect(), top = box.top + 48;
  const hs = [...sc.querySelectorAll(".msg h4")];
  let at = 0;
  hs.forEach((h, i) => { if (h.getBoundingClientRect().top <= top) at = i; });
  const p = readPicked != null && hs[readPicked]?.getBoundingClientRect();
  if (p && p.top >= box.top && p.bottom <= box.bottom) at = readPicked;
  else readPicked = null;
  readAt = at;
  document.querySelectorAll("[data-read-h]").forEach((b) => b.classList.toggle("on", +b.dataset.readH === at));
}
document.addEventListener("scroll", (e) => { if (e.target?.classList?.contains("rdv-scroll")) readTrack(); }, true);
/** Listen in Read starts at the section you're in (the one marked in Contents): its heading's sentence. */
function readListenFrom() {
  const root = document.querySelector(".rdv-scroll .msg"), on = document.querySelector(".rdv-toc .on[data-read-h]");
  // Ask open on the right (no Contents drawn): the section last marked.
  const h = root && (on || readAt) && root.querySelectorAll("h4")[on ? +on.dataset.readH : readAt];
  if (!h) return 0;
  const after = (n) => n && (h.contains(n) || !!(h.compareDocumentPosition(n) & Node.DOCUMENT_POSITION_FOLLOWING));
  return Math.max(0, listenSents(root).findIndex((x) => after(x.range ? x.range.startContainer : x.el)));
}
function readJump(n) {
  const sc = document.querySelector(".rdv-scroll"), h = sc?.querySelectorAll(".msg h4")[n];
  if (!h) return;
  readPicked = n;
  // Its heading to the top of the page, by the page's own scroll (WebKit's scrollIntoView can move the window too).
  sc.scrollTop += h.getBoundingClientRect().top - sc.getBoundingClientRect().top - 16;
  readTrack();
}

function readView() {
  queueMicrotask(() => readLoadNew());
  if (!readDoc && !readTried && readRecent.length) { readTried = true; const r = readRecent[0]; queueMicrotask(() => readOpen(r.path, r.sid)); }
  const d = readDoc, key = d ? readKeyOf(d.path) : "";
  const list = readRecent.length
    ? readRecent.map((r) => `<div class="rdv-item ${d?.path === r.path && !d.from ? "on" : ""}"><button class="rdv-open" data-read-open="${esc(r.path)}"><span class="rdv-name">${esc(readName(r.path))}</span><span class="rdv-sub">${esc(`${readProject(r.path)} · ${ago(r.at)} ago`)}</span></button><button class="rdv-x" data-read-forget="${esc(r.path)}" aria-label="Take it off the list">×</button></div>`).join("")
    : `<div class="quiet-line">Files you open show here. Click a .md path in any reply, or Open file….</div>`;
  const pick = `<div class="rdv-pick"><button class="btn" data-read-pick="1">Open file…</button></div>`;
  // New docs: the newest docs in your sessions' repos, whether or not you opened them.
  const fresh = `<div class="rdv-new">${readNew.length ? readNew.map((r) => `<div class="rdv-item ${readDoc?.path === r.path && readDoc.from === "new" ? "on" : ""}"><button class="rdv-open" data-read-new="${esc(r.path)}"><span class="rdv-name">${esc(readName(r.path))}</span><span class="rdv-sub">${esc(`${readProject(r.path, r.top)} · ${ago(r.created_ms)} ago`)}</span></button></div>`).join("") : `<div class="quiet-line">No new docs in your sessions' folders.</div>`}</div>`;
  // Starred: opens as Recent does (with the session it was starred from); × takes it off.
  const starred = `<div class="rdv-starred">${readStars.length ? readStars.map((r) => `<div class="rdv-item ${d?.path === r.path && d.from === "star" ? "on" : ""}"><button class="rdv-open" data-read-star-open="${esc(r.path)}"><span class="rdv-name">${esc(readName(r.path))}</span><span class="rdv-sub">${esc(`${readProject(r.path)} · starred ${ago(r.at)} ago`)}</span></button><button class="rdv-x" data-read-unstar="${esc(r.path)}" aria-label="Unstar">×</button></div>`).join("") : `<div class="quiet-line">Docs you star show here. Open a doc and click ☆ at its top.</div>`}</div>`;
  const tabs = `<div class="rdv-tabs"><div class="seg">${[["recent", "Recent"], ["starred", "Starred"], ["new", "New"]].map(([t, l]) => `<button class="${readTab === t ? "on" : ""}" data-read-tab="${t}">${l}</button>`).join("")}</div></div>`;
  const left = `<div class="rdv-list">${pick}${tabs}${readTab === "new" ? fresh : readTab === "starred" ? starred : list}</div>`;
  if (!d) return `<div class="rdv">${left}<div class="rdv-doc rdv-none"><div class="quiet-line">${readRecent.length ? "Opening…" : "Nothing open yet."}</div></div></div>`;
  // Markdown drawn as a page you type into (read_edit.js); other text as it is; a picture; anything else, a line
  // saying Open shows it in its app.
  const pageHtml = d.kind === "md" && typeof rdeHtml === "function" ? rdeHtml(d) : "";
  const html = pageHtml ? pageHtml : d.kind === "text" ? `<div class="rdv-text">${String(d.text || "").split(/\n\s*\n/).filter((t) => t.trim()).map((t) => `<p>${esc(t)}</p>`).join("")}</div>`
    : d.kind === "image" ? `<img class="rdv-img" src="${esc(d.img)}" alt="${esc(readName(d.path))}">`
    : d.kind === "other" ? `<p class="rdv-cant">Cue can't show ${esc(readName(d.path))} here: ${d.size > 1024 * 1024 ? "it's too big" : "it isn't text"}. Open shows it in its app.</p>`
    : md(d.text, { pathsOf: d.sid && sessionOf(d.sid) ? d.sid : null, doc: true });
  const hearable = d.kind === "md" || d.kind === "text";
  const heads = readHeadings(html).filter((h) => h.lv > 0);
  const back = readBackName();
  const head = `<div class="bg-view-head rd-head rdv-head">${back ? `<button class="bg-back" data-read-back="1" title="Back (⌘[)"><span class="bg-back-ch">‹</span>${esc(back)}</button>` : ""}<span class="rdv-title"><span class="rd-file">${esc(readName(d.path))}</span><span class="rdv-where">${esc((({ name, dir }) => [name, dir].filter(Boolean).join(" · "))(readPlace(d.path)))}${d.modified_ms ? ` · changed ${ago(d.modified_ms)} ago` : ""}</span></span><span class="grow"></span>
    <span class="rd-seg"><button class="rd-a small" data-reader-size="-1" aria-label="Smaller text" ${readerSize ? "" : "disabled"}>A</button><button class="rd-a big" data-reader-size="1" aria-label="Larger text" ${readerSize < READER_SIZES.length - 1 ? "" : "disabled"}>A</button></span>
    ${listenPlainBox()}
    ${listening?.key === key || !hearable ? "" : `<button class="btn ls-btn" data-listen="${esc(key)}" data-listen-reader="1">${SPEAKER_ICON}Listen</button>`}${(({ on }) => `<button class="btn rdv-star ${on ? "on" : ""}" data-read-star="${esc(d.path)}" aria-pressed="${on}" aria-label="${on ? "Unstar" : "Star"}">${on ? "★" : "☆"}</button>`)({ on: readStarred(d.path) })}<button class="btn" data-reader-open="${esc(d.path)}">Open</button></div>`;
  const body = `${typeof rdeConflictHtml === "function" ? rdeConflictHtml(d) : ""}<div class="rdv-scroll"><div class="rd" data-key="rd:${esc(key)}:${readerSize}" data-rdkey="${esc(key)}" style="--rd-size: ${READER_SIZES[readerSize]}px">${pageHtml || `<div class="msg">${html}</div>`}</div></div>`;
  const contents = heads.map((h) => `<button class="rdv-h l${Math.min(h.lv, 4)} ${h.n === readAt ? "on" : ""}" data-read-h="${h.n}">${h.text}</button>`).join("");
  // A doc you can ask about (#1016): Contents | Ask on the right, whatever its headings; Ask is readAskSide.
  if (hearable) {
    const side = readSide === "ask" ? "ask" : "contents";
    const tabs = `<div class="rdv-stabs"><div class="seg">${[["contents", "Contents"], ["ask", "Ask"]].map(([t, l]) => `<button class="${side === t ? "on" : ""}" data-read-side="${t}">${l}</button>`).join("")}</div></div>`;
    const right = side === "ask" ? `<div class="rdv-toc rdv-ask">${tabs}${readAskSide(d)}</div>`
      : `<div class="rdv-toc">${tabs}${heads.length ? contents : `<div class="quiet-line">No headings in this doc.</div>`}</div>`;
    return `<div class="rdv tabbed">${left}<div class="rdv-doc">${head}${body}${listenPlayer(key)}</div>${right}</div>`;
  }
  const toc = heads.length > 1 ? `<div class="rdv-toc"><div class="col-head">CONTENTS</div>${contents}</div>` : "";
  return `<div class="rdv ${toc ? "" : "no-toc"}">${left}<div class="rdv-doc">${head}${body}${listenPlayer(key)}</div>${toc}</div>`;
}


// ---------- Ask (#1016, option B on #1012): talk about the open doc, beside it ----------
// The right column has Contents | Ask. Ask writes to the session that wrote the doc while it's on this Mac (doc_writer,
// ipc/docs.rs: its own log says it wrote or edited the file; else the chat you opened the doc from), so it can say
// why, not only what. Fresh instead, or no such session left, hands the doc to a new session in its folder, kept for
// that doc. Your words go in the shared message box (box/markup.js boxHtml) and the answers show as that session's
// chat does on the Desk (desk/page.js deskChatRows). Words selected in the doc go in as a quote (right-click: Ask
// about this).
let readSide = "contents";       // the right column's tab, kept in this window's storage
try { if (localStorage.getItem("cue.readSide") === "ask") readSide = "ask"; } catch {}
const readWriters = new Map();   // path → { sid (null: none found), at, asking }: doc_writer's answer, asked again after a minute
let readAsks = {};               // path → { fresh: the new session the doc was given to, mode: "fresh" when you chose Fresh instead }
try { readAsks = JSON.parse(localStorage.getItem("cue.readAsks") || "{}") || {}; } catch {}
let readQuote = null;            // { path, text }: the doc's words going with your next question
let readAskEnd = true;           // the Ask chat sits at its end (it follows the answer)
let readAskAt = "";              // the doc the Ask chat last showed
let readAskBusy = false;         // a new session starting for the first question
const readAskKeep = () => { try { localStorage.setItem("cue.readAsks", JSON.stringify(readAsks)); } catch {} };
const readAskKey = (path) => `read-ask:${path}`;
const readLive = (sid) => !!(sid && sessionOf(sid) && !sessionOf(sid).machine);
const READ_ASK_PHRASES = ["Summarize it", "What's still open?"];
function readSetSide(t) {
  readSide = t === "ask" ? "ask" : "contents";
  try { localStorage.setItem("cue.readSide", readSide); } catch {}
  readAskEnd = true;
  renderMain();
  if (readSide === "ask" && readDoc) document.querySelector(`textarea[data-text="${CSS.escape(readAskKey(readDoc.path))}"]`)?.focus();
}
/** The session that wrote doc `d`, while it's on this Mac: { sid, wrote } (wrote false: the chat you opened it from,
 *  which named it), or null. The sessions asked about: the one it was opened from, then this Mac's sessions in its
 *  folder or repo, the latest first. */
function readWriterOf(d) {
  const w = readWriters.get(d.path);
  if ((!w || now() - w.at > 60000) && !w?.asking) {
    const top = readNew.find((r) => r.path === d.path)?.top || "";
    const near = state.sessions.filter((s) => !s.machine && s.cwd && (d.path.startsWith(`${s.cwd.replace(/\/+$/, "")}/`) || (top && (s.cwd === top || s.cwd.startsWith(`${top}/`)))))
      .sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0)).map((s) => s.session_id);
    const sids = [...new Set([d.sid, ...near].filter(Boolean))];
    readWriters.set(d.path, { sid: w?.sid ?? null, at: now(), asking: true });
    invoke("doc_writer", { path: d.path, sids }).then((sid) => {
      readWriters.set(d.path, { sid: sid || null, at: now() });
      if (view === "read") renderMain();
    }, () => readWriters.set(d.path, { sid: null, at: now() }));
  }
  const sid = readWriters.get(d.path)?.sid;
  if (readLive(sid)) return { sid, wrote: true };
  return readLive(d.sid) ? { sid: d.sid, wrote: false } : null;
}
/** Who Ask writes to for doc `d`: { sid (null: a new session starts with the first question), fresh, writer }. */
function readAskTo(d) {
  const a = readAsks[d.path] || {}, writer = readWriterOf(d);
  if (writer && a.mode !== "fresh") return { sid: writer.sid, fresh: false, writer };
  return { sid: readLive(a.fresh) ? a.fresh : null, fresh: true, writer };
}
/** The folder a new session about doc `d` starts in: the deepest of this Mac's sessions' folders that holds it, else
 *  its repo's top (New docs), else its own folder. */
function readAskDir(d) {
  const into = state.sessions.filter((s) => !s.machine && s.cwd && d.path.startsWith(`${s.cwd.replace(/\/+$/, "")}/`)).sort((a, b) => b.cwd.length - a.cwd.length)[0];
  return into?.cwd || readNew.find((r) => r.path === d.path)?.top || d.path.replace(/\/[^/]*$/, "");
}
// What a session is sent, and how Ask's chat draws it back: the doc named, the quote, then your words.
const READ_ASK_HEAD = "About the doc ", READ_FRESH_HEAD = "Read the doc ";
const readQuoteLines = (q) => q.replace(/\n\s*\n+/g, "\n").split("\n").map((l) => `> ${l}`).join("\n");
const readAskWords = (path, q, typed) => `${READ_ASK_HEAD}${path}${q ? `, where it says:\n${readQuoteLines(q)}` : ":"}\n\n${typed}`;
const readFreshWords = (path, q, typed) => `${READ_FRESH_HEAD}${path}. I'm reading it in Cue's Read and asking you about it: answer from the doc, briefly, and look in this folder only for what the doc doesn't say. Don't change any files.\n\n${q ? `Where it says:\n${readQuoteLines(q)}\n\n` : ""}${typed}`;
/** One of those messages taken apart ({ quote, words }), or null for any other. */
function readAskParse(t) {
  t = String(t ?? "");
  if (!t.startsWith(READ_ASK_HEAD) && !t.startsWith(READ_FRESH_HEAD)) return null;
  const cut = t.indexOf("\n\n");
  if (cut < 0) return null;
  let rest = t.slice(cut + 2), quote = "";
  const inHead = /, where it says:\n([\s\S]*)$/.exec(t.slice(0, cut));
  if (inHead) quote = inHead[1];
  else if (t.startsWith(READ_FRESH_HEAD)) {
    const m = /^Where it says:\n((?:> .*(?:\n|$))+)\n?/.exec(rest);
    if (m) { quote = m[1]; rest = rest.slice(m[0].length); }
  }
  return { quote: quote.trim().split("\n").map((l) => l.replace(/^> ?/, "")).join("\n"), words: rest.trim() };
}
/** Your message in Ask's chat: the quote over your words, without what Cue put round them. */
function readAskYou(m, n) {
  const p = readAskParse(m?.text);
  if (!p) return typeof deskCueNote === "function" ? deskCueNote(m, n) : null;
  return `<div class="cv-you rda-you"><div class="cv-you-text">${p.quote ? `<span class="rda-qin"><b>From the doc</b>${esc(p.quote)}</span>` : ""}${esc(p.words).replace(/\n/g, "<br>")}</div><div class="mg-f"><span class="mg-st">You${m.at_ms ? ` · ${ago(m.at_ms)} ago` : ""}</span></div></div>`;
}
/** Send what's in Ask's box (Send, Enter, a quick phrase): to the writer, or the new session given the doc; with no
 *  one yet, a new session starts in the doc's folder with the doc and your question. */
async function readAskSend(key, sendNow = false) {
  const d = readDoc;
  if (!d || readAskKey(d.path) !== key) return;
  const text = draft(key).text.trim();
  if (!text && !draft(key).images.length) return;
  const q = readQuote?.path === d.path ? readQuote.text : "";
  const to = readAskTo(d);
  readAskEnd = true;
  if (to.sid) {
    readQuote = null;
    return deliver(to.sid, key, (typed, images) => boxToSession(to.sid, { now: sendNow })(readAskWords(d.path, q, typed), images), true);
  }
  if (readAskBusy || !text) return;
  readAskBusy = true;
  renderMain();
  try {
    const r = await invoke("new_session", { agent: "claude", cwd: readAskDir(d), message: readFreshWords(d.path, q, text), name: `Ask: ${readName(d.path)}`.slice(0, 40), perm: savedPerm("claude"), extra: modelFlag() });
    if (!r?.session_id) throw new Error(r?.detail || "it started without a session");
    readAsks[d.path] = { ...readAsks[d.path], fresh: r.session_id };
    readAskKeep();
    Object.assign(draft(key), { text: "", images: [] });
    readQuote = null;
  } catch (e) {
    toast(String(e).startsWith(UNTRUSTED) ? "Cue hasn't started a session in that folder yet: start one there from + New first, then try again" : `Couldn't start it: ${e}`);
  }
  readAskBusy = false;
  renderMain();
}
/** Fresh instead (a new session given the doc) or back to the writer. */
function readAskMode(mode) {
  const d = readDoc;
  if (!d) return;
  readAsks[d.path] = { ...readAsks[d.path], mode: mode === "fresh" ? "fresh" : "" };
  readAskKeep();
  readAskEnd = true;
  renderMain();
}
/** Ask, under Contents | Ask: who answers, their chat, the box (quick phrases, the quote). */
function readAskSide(d) {
  const to = readAskTo(d), key = readAskKey(d.path), s = to.sid && sessionOf(to.sid), w = to.writer;
  const name = (sid) => nameOf(sid, sessionOf(sid)?.project || "");
  // Was the chat at its end before this draw (still the old page here)? A doc just opened starts at its end.
  const c = document.querySelector(".rda-chat");
  if (readAskAt !== d.path) { readAskAt = d.path; readAskEnd = true; }
  else if (c) readAskEnd = c.scrollHeight - c.scrollTop - c.clientHeight < 40;
  queueMicrotask(() => { const c = document.querySelector(".rda-chat"); if (c && readAskEnd) c.scrollTop = c.scrollHeight; });
  const who = !to.fresh
    ? `<span class="rda-dot"></span><span class="rda-whot"><b>${esc(name(w.sid))}</b> ${w.wrote ? "wrote this" : "sent you this doc"}${sessionOf(w.sid).state === "working" ? " · at work" : ""}</span><button class="rda-lnk" data-read-ask-mode="fresh">Fresh instead</button>`
    : `<span class="rda-dot off"></span><span class="rda-whot">${s ? `<b>${esc(name(s.session_id))}</b> was given this doc` : w ? "A new session reads the doc" : "The session that wrote it isn't here. A new session reads the doc"}</span>${w ? `<button class="rda-lnk" data-read-ask-mode="writer">Ask ${esc(name(w.sid))}</button>` : ""}`;
  const rows = s ? deskChatRows(s, { dkOut: false, you: readAskYou }) : "";
  const q = readQuote?.path === d.path ? readQuote.text : "";
  const quote = q ? `<div class="rda-quote"><span class="rda-qs">“${esc(q)}”</span><button class="rda-x" data-read-unquote="1" aria-label="Drop the quote">×</button></div>` : "";
  const quick = `<div class="quick">${READ_ASK_PHRASES.map((p) => `<button class="qp" data-quick="${esc(key)}" data-phrase="${esc(p)}">${esc(p)}</button>`).join("")}</div>`;
  const box = boxHtml({ key, look: "composer", rows: 2, placeholder: s ? `Ask ${name(s.session_id)}…` : "Ask about this doc…", top: `${quick}${quote}`, send: { attrs: `data-read-ask-send="${esc(key)}"`, disabled: readAskBusy } });
  return `<div class="rda-who">${who}</div><div class="dk-chat rda-chat" data-scroll-key="rda:${esc(d.path)}">${rows || `<div class="dk-empty">${readAskBusy ? "Starting…" : "Ask for a summary, or anything about it."}</div>`}</div><div class="foot rda-foot">${box}</div>`;
}
// Ask's box on the window's shared box (box/send.js BOX_OWNERS): Send, Enter and a quick phrase go through readAskSend.
BOX_OWNERS.push({
  owns: (key) => key.startsWith("read-ask:"),
  send: (key) => readAskSend(key),
  enter: (e, key) => boxEnter(e, key, readDoc ? readAskTo(readDoc).sid : null, (now) => readAskSend(key, now)),
  sid: (key) => (readDoc && readAskKey(readDoc.path) === key ? readAskTo(readDoc).sid : null),
});
/** Right-click on words selected in the doc: Ask about this (they go in Ask's box as a quote) and Copy. The reply
 *  menu's look and closing (sheets.js msgMenuOpen: a click elsewhere, Esc, the wheel). */
function readMenuOpen(e, sel) {
  document.querySelector(".msg-menu")?.remove();
  const m = document.createElement("div");
  m.className = "msg-menu";
  m.setAttribute("role", "menu");
  m.innerHTML = `<button role="menuitem" data-rd-ask>Ask about this</button><button role="menuitem" data-rd-copy>Copy</button>`;
  m.addEventListener("click", (ev) => {
    const b = ev.target.closest?.("button");
    if (!b) return;
    ev.stopPropagation();
    m.remove();
    if (b.hasAttribute("data-rd-copy")) return void invoke("copy_text", { text: sel }).then(() => toast("Copied"), () => toast("Couldn't copy"));
    readQuote = { path: readDoc.path, text: sel.slice(0, 800) };
    readSetSide("ask");
  });
  document.body.appendChild(m);
  m.style.left = `${Math.max(8, Math.min(e.clientX, innerWidth - m.offsetWidth - 8))}px`;
  m.style.top = `${Math.max(8, Math.min(e.clientY, innerHeight - m.offsetHeight - 8))}px`;
  m.querySelector("button")?.focus({ preventScroll: true });
}
if (typeof document !== "undefined") document.addEventListener("contextmenu", (e) => {
  const doc = e.target?.closest?.(".rdv-scroll .msg"), sel = String(getSelection?.() || "").trim();
  if (!doc || !readDoc || !sel || !doc.contains(getSelection().anchorNode)) return;
  // Before the reply menu's own listener (sheets.js, loaded after this file), which would shut this one.
  e.preventDefault();
  e.stopImmediatePropagation();
  readMenuOpen(e, sel);
});
