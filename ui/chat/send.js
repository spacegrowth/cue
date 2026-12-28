// Cue UI chat — sending a message, "!" shell lines, and by-the-way questions.
/**
 * Send from a text box: your message shows in the chat right away ("Sending…"), the box clears,
 * and it settles to "Sent · via …" once delivered. On failure the text goes back in the box.
 */
const outbox = [];          // { sid, text, images, at, via } until the session's thread shows it
// Images on their way to a session's machine, by session: { sent, total, count, machine } while it copies.
const uploading = new Map();
const fmtBytes = (n) => n < 1024 * 1024 ? `${n ? Math.max(1, Math.round(n / 1024)) : 0} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`;
/** "Sending…", or how far the images' copy to its machine has got. */
function sendingMeta(sid) {
  const u = uploading.get(sid);
  if (!u) return "Sending…";
  const what = u.count > 1 ? `${u.count} images` : "image";
  return `Copying ${what} to ${machName(u.machine)} · ${fmtBytes(u.sent)} of ${fmtBytes(u.total)}`;
}
/** Cue's word on a copy ("upload"): the sending bubble's line follows it, without redrawing the pane. */
function onUpload(p) {
  if (p.done) uploading.delete(p.session_id);
  else uploading.set(p.session_id, p);
  for (const el of document.querySelectorAll(".msg-line.ml-sending[data-sid] .ml-words")) {
    if (el.parentElement.dataset.sid === p.session_id) el.textContent = sendingMeta(p.session_id);
  }
}
// ---------- "!": a shell line Cue runs for you, in the session's folder, shown as a card (shell.rs) ----------
// Never sent to the agent: the card offers that. For the + New session box, in its folder ("new").
const ranLog = new Map();   // sid | "new" -> [{ line, cwd, output, code, ms, at, running, err }]: this window's, oldest first
// "! " (a space after it) makes it one; "!!!" or "!important" is still a message.
const isBang = (text) => /^!\s+\S/.test(text.trimStart());
/** Already a "!" line as you type it (the hint and the Run button show once you've typed "! "). */
const bangTyped = (text) => /^!\s/.test(text.trimStart());
async function runLine(who, line, cwd = null, machine = null) {
  line = line.replace(/^\s*!\s+/, "").trim();
  if (!line) return;
  const log = ranLog.get(who) || ranLog.set(who, []).get(who);
  const e = { line, cwd: cwd || sessionOf(who)?.cwd || "", machine: machine ?? (who === "new" ? newMachine : sessionOf(who)?.machine || ""), output: "", code: 0, ms: 0, at: now(), running: true, err: null };
  log.push(e);
  renderMain();
  try {
    const r = await invoke("run_line", who === "new" ? { cwd, line, machine: e.machine } : { sessionId: who, line });
    Object.assign(e, r, { running: false });
  } catch (x) { e.err = String(x); e.running = false; }
  renderMain();
}
/** The card: the line, what it printed, and what to do with it. */
function ranCard(who, e, n) {
  const status = e.running ? `<span class="dot-live"></span>Running…` : e.err ? esc(e.err) : `${e.timed_out ? "stopped after 2 min" : e.code === 0 ? "ok" : `exit ${e.code}`} · ${e.ms < 1000 ? `${e.ms} ms` : `${(e.ms / 1000).toFixed(1)} s`}`;
  const acts = e.running || e.err ? "" : ` · <button class="q-now" data-act="ran-again" data-who="${esc(who)}" data-n="${n}">Run again</button> · <button class="q-now" data-act="ran-copy" data-who="${esc(who)}" data-n="${n}">Copy</button>${who !== "new" ? ` · <button class="q-now" data-act="ran-send" data-who="${esc(who)}" data-n="${n}">Send to ${esc(agentName(sessionOf(who)?.harness))}</button> · <button class="q-now" data-act="ran-term" data-who="${esc(who)}" data-n="${n}">Run in its terminal</button>` : ""}`;
  return `<div class="cv-you mg-you cv-ran"><pre class="ran-out"><span class="ran-cmd">${esc(e.line)}</span>${e.output ? `\n${esc(e.output)}` : e.running || e.err ? "" : `\n<span class="ran-dim">(no output)</span>`}</pre><div class="mg-f"><span class="mg-st">You ran · in ${esc(homeless(e.cwd))}${e.machine ? ` on ${esc(machName(e.machine))}` : ""} · ${status}${acts}</span></div></div>`;
}
/** The line and its output, as a message: what you checked becomes context for the agent. */
const ranAsMessage = (e) => `I ran \`${e.line}\` in ${homeless(e.cwd)}${e.machine ? ` on ${e.machine}` : ""}${e.code ? ` (exit ${e.code})` : ""}:\n\`\`\`\n${e.output || "(no output)"}\n\`\`\``;
/** Send box `key` to session `sid` through `call` (ui/box/send.js boxSend): "/btw", "/mcp" and "!" lines are dealt with
 *  here, a slash command this session doesn't have is refused, and your message shows in the chat while it goes (the
 *  outbox). `guard`: the restarting / asking-first guards look at `sid` (a reply to a card goes without them).
 *  boxSend's outcome. */
function deliver(sid, key, call, guard = false) {
  return boxSend({ sid }, key, {
    call, guard,
    before: (text, d) => {
      if (isParked(sid) && (text || d.images.length)) setParked(sid, false);   // you replied: decided
      // "/btw …": a side question, in its panel (the session never sees it).
      const bt = /^\/btw(?:\s+([\s\S]*))?$/.exec(text);
      if (bt && btwWorks(sessionOf(sid)?.harness)) { delete drafts[key]; openBtw(sid, bt[1] || ""); return false; }
      // "/mcp" in a hosted Claude Code session: Cue's MCP servers list (chat/mcp.js), which headless Claude Code doesn't have.
      if (/^\/mcp(\s|$)/.test(text) && isLiveMcp(sid)) { delete drafts[key]; openMcp(sid); return false; }
      // "! …": a shell line, run by Cue in the session's folder (the card offers to send it on).
      if (isBang(text) && !d.images.length) { delete drafts[key]; runLine(sid, text); return false; }
      // " /…" (a leading space) is a message that starts with a slash; "/…" is a command. Keep the space.
      const typed = text.startsWith("/") && /^\s/.test(d.text) ? ` ${text}` : text;
      // A command this session doesn't have ("/reomte"): it would just fail in the terminal. Say so instead.
      if (typed.startsWith("/") && cmdOf(key) === null) { toast(`“${typed.split(/\s/)[0]}” isn't a command in this session. Use “Send as a message instead” under the box.`); return false; }
      return typed;
    },
    pending: (text, images) => { const entry = { sid, text, images, at: now(), via: null }; outbox.push(entry); return entry; },
    draw: drawAtChatEnd,
    sent: (r, entry) => {
      if (entry.cancelled) return;   // Cancel took it out already (cancelSend)
      entry.via = String(r || "sent").replace(/^sent via /, "");
      sent(sid, entry.text, entry.images.length, r);
      renderMain();
    },
    // Out of the chat; boxSend puts the words back in the box (ahead of anything typed since) and says why.
    // Cancelled: its words are back in the box already, and it says nothing more.
    // The send can say so before Cancel's own answer is back (hub/cancel_send.rs CANCELLED).
    failed: (e, entry) => { if (entry.cancelled || String(e) === "you cancelled it") return true; outbox.splice(outbox.indexOf(entry), 1); return false; },
  });
}
/** Cancel on your message `text` (under id `id`, when it has one) still on its way to session `sid` (#1790, chat/thread.js
 *  withCancel): stopped, it leaves the chat and its own words and pictures go back in the box. One the session has already
 *  stays in the chat, and a toast says so (#2040): it will read it, so its words back in the box would reach it twice. */
async function cancelSend(sid, text, id = "") {
  const h = await takeBackOnce(sid, id || text, () => invoke("cancel_send", { sessionId: sid, text, id }), "Too late to cancel: it already has this message");
  if (!h) return;
  const o = outbox.find((x) => x.sid === sid && x.text === text && !x.cancelled);
  if (o) { o.cancelled = true; outbox.splice(outbox.indexOf(o), 1); }
  const s = sessionOf(sid);
  if (id && s?.thread) s.thread = s.thread.filter((x) => x.msg_id !== id);
  chatPutBack(sid, h.text, h.images?.length ? await boxHeldImages(h.images) : o?.images || []);
}
/** Has the session's own thread (or queue) caught up with this outbox entry? Once Cue says it's sent
 *  (`via`), Cue has noted it: a message of yours since you pressed send is this one, whatever became of
 *  its text (spacing, image paths, or glued to one you stopped: then it shows what you typed, marked as
 *  gone with the one above). Before that, by how it starts: the first 300
 *  characters that aren't spaces (a terminal may join lines; a long one may be cut short). */
const msgStart = (t) => String(t ?? "").replace(/\s+/g, "").slice(0, 300);
function landed(o) {
  const s = sessionOf(o.sid);
  if (!s) return !!o.via;
  const want = msgStart(o.text);
  // Kept in Cue: shown as the kept bubble, once the session's state carries it (from a machine that can
  // take a moment; dropped before then, the message would vanish and come back). Once seen, it's that
  // bubble's, even if you take it back to edit; and it doesn't wait forever.
  // Kept before the send even returned (the session's state can come first): the kept bubble is this one, so it
  // never shows twice, "Not sent yet" and a Sending copy (#439).
  if (want && s.held && msgStart(s.held.text).includes(want) && (!o.via || /^kept in Cue/.test(o.via))) o.seenHeld = true;
  if (o.seenHeld) return true;
  if (/^kept in Cue/.test(o.via || "") && now() - o.at > 30000) return true;
  // Nothing typed (just an image): no words to tell it by, so only a message from the moment you sent.
  const since = (e) => e && e.role === "you" && e.at_ms >= o.at - (want ? 5000 : 1000);
  const mine = (e) => since(e) && msgStart(e.text).startsWith(want);
  if ((s.thread || []).some(mine) || mine({ role: "you", ...s.queued })) return true;
  return !!o.via && (s.thread || []).some((e) => e.role === "you" && e.at_ms >= o.at - 1000);
}
/** What a session's thread now shows, out of the outbox (with each new state, in both windows: app.js, mini.js). */
function dropLanded() {
  for (let n = outbox.length - 1; n >= 0; n--) if (outbox[n].via && landed(outbox[n])) outbox.splice(n, 1);
}
// ---------- by the way: side questions about the open session, in a panel under its btw button ----------
// A copy of the conversation answers (see btw.rs): the session keeps working and its chat never shows them.
// Kept in this window's storage, so a restart (an install) mid-ask leaves the question there, saying it went
// unanswered, rather than an empty panel (#1745).
// Read when used, inside the guards: where send.js runs without a window (tests/box.test.js) there's no location.
const btwKey = () => `cue.btw:${location.pathname}`;
const BTW_LOST = "No answer: Cue restarted before it came. Ask again.";
const btwLog = loadBtw();   // sid -> [{ q, a, err }]: this window's, newest last
let btwFor = null;          // the session whose panel is open
function loadBtw() {
  try {
    const saved = JSON.parse(localStorage.getItem(btwKey()) || "[]");
    return new Map(saved.map(([sid, log]) => [sid, log.map((e) => (e.a == null && !e.err ? { ...e, err: BTW_LOST } : e))]));
  } catch { return new Map(); }
}
/** Each session's last 20 side questions, saved. */
function saveBtw() {
  try { localStorage.setItem(btwKey(), JSON.stringify([...btwLog].map(([sid, log]) => [sid, log.slice(-20)]))); } catch { /* full: kept in this window only */ }
}
function openBtw(sid, q = "") {
  btwFor = sid;
  renderMain();
  document.querySelector(`[data-text="${CSS.escape(`btw:${sid}`)}"]`)?.focus();
  if (q.trim()) askBtw(sid, q);
}
/** Ask `q` by the way (ui/box/send.js boxSend, no guards: the session is never written to): it shows in the panel at
 *  once, the panel's box emptied, and its answer, or why there's none, in its place. */
function askBtw(sid, q) {
  const key = `btw:${sid}`;
  return boxSend({}, key, {
    text: q, guard: false,
    pending: (text) => {
      const log = btwLog.get(sid) || btwLog.set(sid, []).get(sid);
      const e = { q: text, a: null, err: null };
      log.push(e);
      saveBtw();
      delete drafts[key];   // a "/btw …" from the chat's box too: the panel's box starts empty
      return e;
    },
    call: (text) => invoke("btw", { sessionId: sid, question: text }),
    // Never a blank answer, nor "Thinking…" for good: no words, or no reason, says so.
    sent: (a, e) => { if (String(a ?? "").trim()) e.a = a; else e.err = "No answer came back"; saveBtw(); renderMain(); },
    failed: (err, e) => { e.err = err.trim() || "No answer, and no reason given"; saveBtw(); renderMain(); return true; },
  });
}
// Fork: the conversation copied into a new session that keeps going ("<name>-fork", then -fork-2…), in Active
// beside this one, which goes on untouched. From ⋯ it starts with nothing said; under a btw answer, that side
// question and its answer are its first message (the copy that answered was never saved), so it picks up there.
let btwForking = null;     // the fork being started: "menu", or the answer's index
async function forkBtw(sid, i) {
  const e = i == null ? null : btwLog.get(sid)?.[i];
  if (btwForking != null || (i != null && e?.a == null)) return;
  btwForking = i ?? "menu";
  renderMain();
  const message = e ? `On the side I asked: ${e.q}\n\nYou answered:\n\n${e.a.trim()}\n\nLet's take this further from here.` : "";
  try { toast(`Forked as ${(await invoke("fork_session", { sessionId: sid, message })).name}`); } catch (x) { toast(`Couldn't fork it: ${x}`); }
  btwForking = null;
  renderMain();
}
const forkBtn = (sid, i) => `<button class="btw-fork" data-act="btw-fork" data-sid="${esc(sid)}" data-i="${i}" ${btwForking != null ? "disabled" : ""}>${btwForking === i ? "Forking…" : "Fork"}</button>`;
function btwPanel(sid) {
  if (!sid || btwFor !== sid) return "";
  const log = btwLog.get(sid) || [];
  const rows = log.map((e, i) => [e, i]).reverse().map(([e, i]) => `<div class="btw-q">${esc(e.q)}</div>${e.a != null ? `<div class="btw-a msg">${md(e.a)}</div><div class="btw-a-acts">${forkBtn(sid, i)}</div>` : e.err ? `<div class="btw-a bad">${esc(e.err)}</div>` : `<div class="btw-a dim"><span class="dot-live"></span>Thinking…</div>`}`).join("");
  return `<div class="btw-pop">
    <div class="btw-head">BY THE WAY · NOT PART OF THE CHAT${log.length ? `<button class="btw-clear" data-act="btw-clear" data-sid="${esc(sid)}">Clear</button>` : ""}<button class="btw-x" data-act="btw-close" aria-label="Close">×</button></div>
    ${boxHtml({ look: "btw", key: `btw:${sid}`, placeholder: "Ask without interrupting it…  ↵" })}
    <div class="btw-body">${rows || `<div class="dim btw-empty">A copy of this conversation answers, so the session never sees it. Each question costs about one turn.</div>`}</div></div>`;
}
