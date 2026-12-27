// Cue UI inbox — what the Inbox holds and what you do to it. Only what's stuck until you act lands here (#2007): a loop
// that stopped or left you something, a question any session or the Desk lead waits on you for (#1561,
// inbox/questions.js), a permission from any session (a Desk's too, #1523) or a loop step that can't be undone, and a
// message saying what only you can do; and news you asked a loop, a session or the Desk lead to send you (the lead's
// ids start "desk:"). Summaries and messages are records Cue keeps (src-tauri: inbox_list, inbox_mark, inbox_clear,
// inbox_restore, the "inbox" event), archived by you (Archive, Clear all) or by themselves after three days (news you
// asked for, a few minutes after you read it), never what work still waits on, and brought back from the Archive with
// Restore (#1673); the asks are live: the same card the Board shows and the same decision a loop's page shows, so
// answering in either place clears both. Drawn by inbox/view.js; clicks and the tab in inbox/clicks.js.

/** The records, newest first (null until read): { id, kind: "loop" | "msg" | "ask", run_id, session_id, title, body,
 *  said, at_ms, read_ms, done_ms (archived), auto_archived, restored_ms, needs (what only you can do), told (news you asked for), attachments: [{ name, path, kind: "image" | "svg" | "html" | "file" | "missing",
 *  size }] }. Every change comes from Cue ("inbox"). */
let inbList = null;
/** The open row's key ("rec:<id>", "ask:<card id>", "dec:<run id>:<decision id>"), or null. */
let inbSel = null;
/** The Archive open in the list (#1673): what you archived, or what archived itself after three days. */
let inbArchiveOn = false;
/** The row whose ⋯ menu is open (its key), or null. */
let inbMore = null;
/** The keys under New as last drawn: the one after a row that left is the one that opens. */
let inbOrder = [];
/** The live asks you've opened here (they have no record to mark read). */
const inbSeen = new Set();
/** The pictures a message came with, as the window can show them: path -> data: URL, false (couldn't be read), or
 *  null (being read). The window can't load them itself; image_data hands them over. */
const inbImgs = new Map();

/** A record's files that show inline (pictures and SVG charts). */
const inbShown = (rec) => (rec?.attachments || []).filter((f) => f.path && (f.kind === "image" || f.kind === "svg"));
/** A picture of a record as the window has it (a data: URL), asked for once and drawn again when it comes. */
function inbImg(path) {
  if (!inbImgs.has(path)) {
    inbImgs.set(path, null);
    invoke("image_data", { path }).then((d) => inbImgs.set(path, d || false), () => inbImgs.set(path, false)).then(() => { if (view === "inbox") renderMain(); });
  }
  return inbImgs.get(path);
}
/** Picture `n` of record `id` opened full size, the record's other pictures a ← → away. */
function inbFull(id, n) {
  const shown = inbShown((inbList || []).find((x) => x.id === id));
  const srcs = shown.map((f) => inbImgs.get(f.path)).filter(Boolean);
  const at = srcs.indexOf(inbImgs.get(shown[n]?.path));
  if (at >= 0) { lightbox = { srcs, i: at }; renderMain(); }
}

/** The records as Cue has them, now and from each change on (boot, inbox/clicks.js). */
function inbListen() {
  invoke("inbox_list").then((r) => { inbList = r || []; renderMain(); }).catch(() => { inbList ||= []; });
  T?.event?.listen("inbox", (e) => { inbList = e.payload || []; renderMain(); });
}

/** A record's run, while Cue still has it. */
const inbRunOf = (rec) => (rec?.run_id && typeof loopRuns !== "undefined" && (loopRuns || []).find((r) => r.id === rec.run_id)) || null;
/** A run's round that reached its end: its last one. */
const inbLastRound = (r) => (r.rounds || []).find((x) => x.n === r.round) || (r.rounds || []).at(-1) || {};
/** The calls a run made by itself (the ones that wait for you are asks). */
const inbOwnCalls = (r) => (r.decisions || []).filter((d) => d.status !== "asking");
/** A session on some Desk: its asks show here and on the Desk, answered in either. */
const inbOnDesk = (sid) => typeof deskForSession === "function" && !!deskForSession(sid);
/** A message the Desk lead sent (desk/hub/lead/inbox.rs): not one you asked a session for. */
const inbFromLead = (rec) => String(rec?.id || "").startsWith("desk:");
/** Cue's own message about a machine (#1855): one per machine, archived by Cue once it's fixed; no one to reply to. */
const inbFromCue = (rec) => String(rec?.id || "").startsWith("cue:");

/** A question you dismissed without an answer, as the Archive keeps it (hub/inbox.rs `inbox_dismiss`, #1944). */
const inbPassedRec = (rec) => String(rec?.id || "").startsWith("ask:pass:");

/** When, in a few characters: minutes within the hour, the time today, else the day. */
function inbWhen(ms) {
  const d = now() - ms, t = new Date(ms);
  if (d < 60000) return "now";
  if (d < 3600000) return `${Math.floor(d / 60000)}m`;
  const h = t.getHours(), clock = `${h % 12 || 12}:${String(t.getMinutes()).padStart(2, "0")}${h < 12 ? "am" : "pm"}`;
  if (new Date(now()).toDateString() === t.toDateString()) return clock;
  return d < 7 * 86400000 ? ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.getDay()] : `${t.getMonth() + 1}/${t.getDate()}`;
}

/** A loop summary's second line, from its run: "Check passes · 4 rounds · $1.84 · 2 decisions". */
function inbRunLine(r) {
  const last = inbLastRound(r), own = inbOwnCalls(r).length;
  const first = r.status === "stopped" ? LP_STOP_WORDS[r.stop] || "Stopped" : last.pass ? "Check passes" : last.pass === false ? "Check fails" : "";
  return [first, lpPlural(r.round || 0, "round"), lpUsd(lpSpent(r)), own ? lpPlural(own, "decision") : ""].filter(Boolean).join(" · ");
}
/** What a permission asks for, after the session's name. */
const inbPermWords = (it) => ({ bash: "asks to run a command", edit: "asks to edit a file", multiedit: "asks to edit a file", write: "asks to write a file", apply_patch: "asks to edit files", webfetch: "asks to fetch a page" })[tool(it)] || `asks to use ${it.tool_name || "a tool"}`;
/** What a session last said before `ms`, if the window has its chat. */
function inbLastWords(sid, ms) {
  const said = (sessionOf(sid)?.thread || []).filter((e) => e.role === "agent" && e.text && (!ms || !e.at_ms || e.at_ms <= ms)).pop();
  return said ? String(said.text).trim() : "";
}

/** A record as a row. */
function inbRecRow(rec) {
  const r = rec.kind === "loop" ? inbRunOf(rec) : null;
  const sub = rec.kind === "loop" ? (r ? inbRunLine(r) : firstLine(rec.body))
    : rec.kind === "msg" ? [inbFromLead(rec) ? "From the Desk lead" : inbFromCue(rec) ? "From Cue" : "You asked it to send this", rec.earlier?.length ? `${rec.earlier.length + 1} messages` : "", rec.attachments?.length ? lpPlural(rec.attachments.length, "file") : "", rec.done_ms ? "" : firstLine(rec.body)].filter(Boolean).join(" · ")
    : [rec.said, firstLine(rec.body)].filter(Boolean).join(" · ");
  // A message from the Desk lead that asks you something is a question while it waits (inbox/questions.js).
  const kind = rec.kind === "ask" ? "ask" : rec.kind !== "msg" ? "loop" : !rec.done_ms && inbLeadAsks(rec) ? "q" : "msg";
  return { key: `rec:${rec.id}`, kind, at: rec.at_ms, title: rec.title || "", sub, unread: !rec.read_ms, rec, r };
}
/** The asks that wait on you now: every question (inbox/questions.js inbQRows), a pending permission from any session
 *  (the Board's or the Desk's own card), and each decision a stopped loop waits on before a step it can't undo. */
function inbAskRows() {
  const perms = (state.items || []).filter((i) => i.kind === "permission" && i.status === "pending" && !answering.has(i.id) && !i.desk).map((it) => {
    const key = `ask:${it.id}`;
    return { key, kind: "perm", at: it.created_ms, title: `${nameOf(it.session_id, it.project)} ${inbPermWords(it)}`, sub: [firstLine(summary(it)), inbOnDesk(it.session_id) ? "a Desk session" : "a session on no Desk"].filter(Boolean).join(" · "), unread: !inbSeen.has(key), it };
  });
  const runs = typeof loopRuns === "undefined" ? [] : loopRuns || [];
  const decs = runs.filter((r) => r.status === "stopped" && r.stop === "decide").flatMap((r) => (r.decisions || []).filter((d) => d.status === "asking").map((d) => {
    const key = `dec:${r.id}:${d.id}`;
    return { key, kind: "dec", at: d.at_ms || r.updated_ms, title: `${lpRunName(r)}: ${d.text}?`, sub: "Can't be undone · the loop waits for you", unread: !inbSeen.has(key), r, d };
  }));
  return [...inbQRows(), ...perms, ...decs];
}
/** The Inbox's rows: New (the live asks and every record not archived), and the Archive (the records archived, by you
 *  or by themselves after three days; Cue hands over the newest few hundred), each newest first. */
function inbRows() {
  inbSettleLeadAsks();
  const recs = (inbList || []).map(inbRecRow);
  const byAt = (a, b) => (b.at || 0) - (a.at || 0);
  return { fresh: [...inbAskRows(), ...recs.filter((x) => !x.rec.done_ms)].sort(byAt), earlier: recs.filter((x) => x.rec.done_ms).sort(byAt) };
}
/** The records Clear all archives: every one in the Inbox but what work still waits on (as Cue's inbox_clear): a
 *  question, or a message that says what only you can do (`needs`). */
const inbClearable = (fresh) => fresh.filter((x) => x.rec && x.kind !== "q" && !x.rec.needs);
/** The number on the tab: the unread rows in the Inbox. Opening one takes it off the count at once; it stays in the
 *  list, plain, until it's done or answered. */
const inbCount = () => inbRows().fresh.filter((x) => x.unread).length;

/** Row `key` opened: it's read from now on. */
function inbPick(key) {
  inbSel = key || null;
  if (!key) return;
  if (!key.startsWith("rec:")) { inbSeen.add(key); return; }
  const rec = (inbList || []).find((x) => `rec:${x.id}` === key);
  if (!rec || rec.read_ms) return;
  rec.read_ms = now();
  invoke("inbox_mark", { id: rec.id, read: true, done: !!rec.done_ms }).catch(() => {});
}
/** Row `key` marked as unread: bold again with its dot, counted on the tab; the reader shuts when it was the open one
 *  (opening it again reads it). */
function inbUnread(key) {
  if (key.startsWith("rec:")) {
    const rec = (inbList || []).find((x) => `rec:${x.id}` === key);
    if (!rec || rec.done_ms) return;
    rec.read_ms = null;
    invoke("inbox_mark", { id: rec.id, read: false, done: false }).catch((e) => toast(`Couldn't mark it unread: ${e}`));
  } else inbSeen.delete(key);
  if (inbSel === key) inbSel = null;
  renderMain();
}
/** Row `key` marked as read from its menu, without opening it. */
function inbRead(key) {
  const open = inbSel;
  inbPick(key);
  inbSel = open;
  renderMain();
}
/** Before a draw: the open row left (Done, or an ask answered, here or elsewhere): the row that took its place in the
 *  list opens. Nothing opens by itself otherwise: a message is unread until you open it. */
function inbSettle(fresh, earlier) {
  const keys = fresh.map((x) => x.key);
  if (inbSel && ![...fresh, ...earlier].some((x) => x.key === inbSel)) {
    const was = inbOrder.indexOf(inbSel);
    inbPick(keys[Math.min(Math.max(was, 0), keys.length - 1)] || null);
    // The row that opened is seen now: the header, drawn before this with it still counted, is drawn again.
    if (inbSel) setTimeout(renderMain, 0);
  }
  inbOrder = keys;
}
/** Archive on record `id`: it moves to the Archive, and the next row under New opens. */
function inbDone(id) {
  const rec = (inbList || []).find((x) => x.id === id);
  if (!rec || rec.done_ms) return;
  const at = inbOrder.indexOf(`rec:${id}`);
  rec.done_ms = now();
  rec.read_ms ||= rec.done_ms;
  invoke("inbox_mark", { id, read: true, done: true }).catch((e) => toast(`Couldn't archive it: ${e}`));
  const rest = inbOrder.filter((k) => k !== `rec:${id}`);
  inbOrder = rest;
  // Archive on the open one opens the next; from another row's menu, what's open stays.
  if (inbSel === `rec:${id}`) inbPick(rest[Math.min(Math.max(at, 0), rest.length - 1)] || null);
  renderMain();
}
/** Restore on archived record `id`: back in the Inbox (its three days start again), and still open where it was. */
function inbRestore(id) {
  const rec = (inbList || []).find((x) => x.id === id);
  if (!rec || !rec.done_ms) return;
  Object.assign(rec, { done_ms: null, auto_archived: false, restored_ms: now() });
  invoke("inbox_restore", { id }).catch((e) => toast(`Couldn't restore it: ${e}`));
  renderMain();
}
/** Clear all: every record in the Inbox archived at once, but a question still waiting on you; the asks stay too. */
function inbClearAll() {
  const recs = inbClearable(inbRows().fresh).map((x) => x.rec);
  if (!recs.length) return;
  const at = now();
  for (const rec of recs) { rec.done_ms = at; rec.read_ms ||= at; }
  if (recs.some((rec) => inbSel === `rec:${rec.id}`)) inbSel = null;
  invoke("inbox_clear").catch((e) => toast(`Couldn't clear the Inbox: ${e}`));
  renderMain();
}
