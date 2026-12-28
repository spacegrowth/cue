// Cue UI core: the helpers every view shares (formatting, names, sessions, caches, activity bars, scrolling).
// ---------- helpers ----------
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const now = () => Date.now() + clockSkew;
/** Cue's clock, from a state it sent (`now_ms`, when it was sent): how far it is from the window's. Under a second
 *  apart is the time the state took to get here, not a clock of its own: the window and Cue share the Mac's clock.
 *  Counted, it put the window's clock behind Cue's by that much, so a cache Cue gave exactly 8 minutes showed
 *  "cache 9m" (#1670). */
function takeClock(nowMs) {
  if (!nowMs) return;
  const d = nowMs - Date.now();
  clockSkew = Math.abs(d) < 1000 ? 0 : d;
}
/** In conversation: what you said in the last few minutes (Waiting's top group in Cue, the mini window's blinking tabs). */
const TALK_MS = 5 * 60000;
/** At work on what you said in the last few minutes: in conversation with you while it works. */
const workingOnYours = (s) => { const you = (s.thread || []).filter((e) => e.role === "you").pop(); return !!you && now() - you.at_ms <= TALK_MS; };
function ago(ms) {
  const s = Math.max(0, Math.round((now() - ms) / 1000));
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}
/** How long something has waited, to the minute: "1m" at least (no seconds), then as ago: "10m", "2h", "1d". */
const waitedFor = (ms) => (now() - ms < 60000 ? "1m" : ago(ms));
/** How long until `until`, counting down: "in 12m", "in 1h 05m", "in 40s"; "now" once it's passed. Rounded up, so
 *  it reads "in 1s" until it's due, never "now" before. */
function untilIn(until) {
  const s = Math.max(0, Math.ceil((until - now()) / 1000));
  return !s ? "now" : s < 60 ? `in ${s}s` : s < 3600 ? `in ${Math.ceil(s / 60)}m` : `in ${Math.floor(s / 3600)}h ${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}m`;
}
// ---------- How they write (Settings → Chat, reply.style) ----------
/** The line an agent writes alone between its short lines and its full reply when How they write is Short + full. */
const REPLY_FOLD_LINE = /^[ \t]*<!--\s*full reply\s*-->[ \t]*$/m;
/** Every such line, for taking them out of text that's shown. */
const REPLY_FOLD_LINES = /^[ \t]*<!--\s*full reply\s*-->[ \t]*$/gm;
/** A reply split at its fold line (the first): { short: the lines before it, trimmed; full: the reply after it, or null
 *  when it has none }. One split for every place a reply shows (the chats' fold, Copy, Read, Listen). */
function replyFold(text) {
  // A Desk reply's "#new" as the item it filed, read over the whole reply (#1842): its ITEM lines are below the fold,
  // so its short lines, drawn alone, would have none to go by.
  const t = typeof deskFillNew === "function" ? deskFillNew(text) : String(text ?? "");
  // Only a line outside a ``` block: one shown inside code is the code's (as md() keeps it there).
  let at = 0, fence = false, m = null;
  for (const line of t.split("\n")) {
    if (/^\s*```/.test(line)) fence = !fence;
    else if (!fence && REPLY_FOLD_LINE.test(line)) { m = { index: at, len: line.length }; break; }
    at += line.length + 1;
  }
  if (!m) return { short: t.trim(), full: null };
  return { short: t.slice(0, m.index).trim(), full: t.slice(m.index + m.len).replace(/^(?:[ \t]*\n)+/, "").trimEnd() };
}
/** A reply as one text, its fold line out (the short lines and the full reply, a blank line between): what Copy, Send
 *  to… and every plain-text view of a reply take. Text without the line comes back as it is. */
function replyWhole(text) {
  const f = replyFold(text);
  return f.full == null ? String(text ?? "") : [f.short, f.full].filter(Boolean).join("\n\n");
}
const firstLine = (s) => String(s ?? "").split("\n").find((l) => l.trim() && !REPLY_FOLD_LINE.test(l)) || "";
const shortPath = (p) => { const parts = String(p).split("/"); return parts.length > 3 ? "…/" + parts.slice(-3).join("/") : p; };
const questions = (it) => it.tool_input?.questions || [];
const tool = (it) => (it.tool_name || "").toLowerCase();
const isBash = (it) => (it.kind === "permission" || it.kind === "terminal") && tool(it) === "bash";
/** A command as wrapping text: it breaks only between its words, so a flag never parts from its dash ("-" / "q -x");
 *  a word longer than the line still breaks inside itself (.cmd-w). */
const cmdWords = (text) => String(text).split(/(\s+)/).map((w, i) => i % 2 ? w : w && `<span class="cmd-w">${esc(w)}</span>`).join("");
/** A prompt waiting in its terminal that Cue can't answer (a sandboxed command's network access): you go there. */
const inTerminal = (it) => it?.kind === "terminal";
/** How each agent is named on screen. */
const agentName = (h) => ({ claude: "Claude Code", codex: "Codex", pi: "Pi" }[h] || h || "agent");
// Each agent gets a Moss letter. (Anthropic's logo needs their written permission, so it isn't used.)
/** The agent's mark: a letter in its own colour (Claude's orange, Pi's black), so you can tell them apart at a glance. */
const agentLetter = (h) => h === "pi" ? "π" : h === "codex" ? "X" : esc((h || "?")[0].toUpperCase());
const badge = (h) => `<span class="badge h-${esc(h || "other")}" title="${esc(agentName(h))}">${agentLetter(h)}</span>`;
const agentBadge = (h) => `<span class="badge h-${esc(h)}" role="img" aria-label="${esc(agentName(h))}">${agentLetter(h)}</span>`;
/** The agent most of your sessions run (live, parked, closed). */
function usualAgent() {
  const n = {};
  for (const x of [...state.sessions, ...(state.parked || []), ...closedAll()]) if (x.harness) n[x.harness] = (n[x.harness] || 0) + 1;
  return Object.keys(n).sort((a, b) => n[b] - n[a])[0] || "claude";
}
/** A card's agent, on the board's cards and the Parked drawer's rows: nothing for your usual one (it
 *  would repeat on every card), its mark for any other, so the odd one out is what you see. */
const oddAgent = (h) => h && h !== usualAgent() ? agentBadge(h) : "";
const draft = (id) => (drafts[id] ||= { text: "", choices: {}, images: [] });
/** A choice's label without its "(Recommended)", and whether it had one: [label, recommended]. */
function choiceLabel(label) {
  const m = /^(.*?)\s*\(recommended\)\s*$/i.exec(label || "");
  return m ? [m[1], true] : [label || "", false];
}
/** The Desk's mark before a session's name while it works for a Desk (desk/lead.js deskNameMark), "" without one. */
const deskSessMark = (sid) => (typeof deskNameMark === "function" ? deskNameMark(sid) : "");
/** A session's name: the Desk's mark and an add-on's before it. */
const nameSpan = (sid, project, cls = "proj") => `${deskSessMark(sid)}${addOn.nameMark(sid)}<span class="${cls}">${esc(nameOf(sid, project))}</span>${hearing(sid)}`;
/** Beside a session's name on any card while one of its replies is read out (Listen): a speaker, its waves
 *  moving while it reads, still while paused. */
const hearing = (sid) => {
  const l = typeof listening === "undefined" ? null : listening;
  if (!l || !sid || l.sid !== sid) return "";
  return `<span class="hearing ${l.playing ? "on" : ""}" role="img" aria-label="${l.playing ? "Reading it out" : "Paused reading it out"}">${SPEAKER_ICON}</span>`;
};
/** A speaker (Listen, and the cards' mark while it reads); its waves move where an "on" class around it says. */
const SPEAKER_ICON = `<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9v6h4l5 4V5L8 9z" fill="currentColor"/><path class="hw1" d="M16 9.5a3.5 3.5 0 0 1 0 5"/><path class="hw2" d="M18.5 7a7 7 0 0 1 0 10"/></svg>`;
/** A machine's name with no user@ and no domain (an IP address stays whole): what Cue shows for one you never named. */
const machBare = (m) => {
  const h = String(m || "").replace(/^[^@]*@/, "");
  return /^[\d.]+$/.test(h) ? h : h.split(".")[0] || h;
};
/** A machine's name, always whole (#1668: nothing is cut): what you renamed it to, else machBare. (Notifications do
 *  the same: machines::display_name.) */
const machName = (m) => machinesList?.find((x) => x.name === m)?.label || machBare(m);
/** The most letters a machine's name (its label) may have (machines::LABEL_MAX), so it always shows whole. */
const MACH_LABEL_MAX = 12;
/** How many letters `s` has as Rust counts them (machines::label_checked counts chars): an emoji is one, not two. */
const machLen = (s) => [...String(s || "")].length;
/** `s` cut to MACH_LABEL_MAX letters (never half an emoji). */
const machCap = (s) => [...String(s || "")].slice(0, MACH_LABEL_MAX).join("");
/** How many of a name's 12 letters `label` uses: "8 / 12". */
const machCountWords = (label) => `${machLen(label)} / ${MACH_LABEL_MAX}`;
/** A name field stops taking letters at MACH_LABEL_MAX, counted as Rust counts them (maxlength counts an emoji as two,
 *  so it can't): past it, what was typed is cut back and the caret kept where it was. */
function machCapField(el) {
  if (machLen(el.value) <= MACH_LABEL_MAX) return;
  const at = Math.min(el.selectionStart ?? el.value.length, machCap(el.value).length);
  el.value = machCap(el.value);
  el.setSelectionRange(at, at);
}
/** A first name for a machine from its address or the name it shows ("me@longname-box-1.local" → "longname", "my old
 *  long label" → "my"): the part before the first "." (no user@; an IP address whole), kept as it is when it fits in
 *  MACH_LABEL_MAX, else its first word split at a space, "-" or "_", and that cut to MACH_LABEL_MAX if it's still too
 *  long. */
const machFirstWord = (h) => {
  const bare = machBare(h).trim();
  if (machLen(bare) <= MACH_LABEL_MAX) return bare;
  return machCap(bare.split(/[\s_-]+/)[0] || bare);
};
/** The machine (its record in machinesList) a hub's shown name stands for: the name it shows now, or the one it showed
 *  before you renamed it (the hub's next draw catches up). null when it isn't one of yours. */
const machOfShown = (shown) => (machinesList || []).find((x) => x.name === shown || machName(x.name) === shown || machBare(x.name) === shown) || null;
/** The label on everything about a session that runs on another machine (none for this Mac); on a card,
 *  in its top line, by the name (#1275): plain words with the small computer icon (sessions.css .mi-mach), no border
 *  or fill. A card's top line spaces it from the name; a line of text puts " · " before it. */
const machWords = (n) => `<span class="mach mi-mach"><span>${esc(n)}</span></span>`;
const machTag = (m) => m ? machWords(machName(m)) : "";
/** The machine a chat's session runs on, once, at the head of its title's meta line (#1268): plain words in that
 *  line's size and colour with the small computer icon, no border or fill. Nothing for this Mac. */
const machMeta = (m) => m ? `<span class="mi-mach">${esc(machName(m))}</span>` : "";
/** The same label in full, at the head of a line of text (Parked's rows). */
const machLead = (m) => m ? `<span class="mach mi-mach lead">${esc(machName(m))}</span>` : "";
/** What Cue calls a session: the name you gave it, else its folder's name, else its project. */
// A session that has stopped (parked or closed) keeps its name: its record as it was.
const recordOf = (sid) => sessionOf(sid) || parkedOf(sid) || closedOf(sid);
/** A folder's last part ("…/cue-mini" → "cue-mini"). */
const baseName = (p) => String(p || "").split("/").filter(Boolean).pop() || "";
/** The Desk item a session was started for (#1722), its number as digits ("1413"); "" for one the Desk didn't start. */
const itemNoOf = (sid, rec = recordOf(sid)) => { const n = String(rec?.item_no ?? "").trim(); return /^\d+$/.test(n) ? n : ""; };
/** That number, small and muted beside the session's name ("#1413"); "" when it has none. */
const itemNoHtml = (sid, rec) => { const n = itemNoOf(sid, rec); return n ? `<span class="item-no">#${esc(n)}</span>` : ""; };
/** Words a search matches a session's item by, "1413 #1413" (empty without one). */
const itemNoWords = (sid, rec) => { const n = itemNoOf(sid, rec); return n ? `${n} #${n}` : ""; };
const nameOf = (sid, project) => addOn.name(sid, String(recordOf(sid)?.name || "")) || baseName(recordOf(sid)?.cwd) || project;
const findItem = (id) => state.items.find((i) => i.id === id) || fullItem(state.history.find((i) => i.id === id));
/** History's rows come brief (hub/kept_history.rs: no conversation, the request cut to a line): a row opened
 *  asks Cue for its card in full, once, and is drawn again with it. Until then (and if it's gone) the row stands in.
 *  A row that changes (its project moved, say) asks again: the card kept was the row as it was. */
const fullItems = new Map();   // id -> { row: the brief row as it was asked for (JSON), full: its card, once here }
function fullItem(it) {
  if (!it?.brief) return it;
  const row = JSON.stringify(it), kept = fullItems.get(it.id);
  if (kept?.row === row) return kept.full || it;
  const asked = { row, full: null };
  fullItems.set(it.id, asked);
  invoke("history_item", { id: it.id }).then(
    (full) => { if (full && fullItems.get(it.id) === asked) { asked.full = full; renderMain(); } },
    () => { if (fullItems.get(it.id) === asked) fullItems.delete(it.id); });
  return it;
}
const sessionOf = (sid) => state.sessions.find((s) => s.session_id === sid);
/** Session `s` in a turn but getting nowhere (#2051): quiet too long (stuck_ms) or Claude retrying a request that
 *  doesn't get through (retry). Its line says so; no count of what's working counts it. Compacting is still work. */
const sessStuck = (s) => !!s && s.state === "working" && !s.compacting_ms && (!!s.stuck_ms || !!s.retry);
/** Session `s` at work in a turn and getting somewhere: what the counts of working sessions count. */
const sessWorking = (s) => !!s && s.state === "working" && !sessStuck(s);
/** A session you parked (stopped, kept to resume): not live, so not in state.sessions. */
const parkedOf = (sid) => (state.parked || []).find((p) => p.session_id === sid);
/** Sessions that ended in the last 30 days (at most 30), the Parked drawer's Closed tab: asked for when
 *  that tab shows (again after a minute), not part of every state update. */
let closedList = null, closedAt = 0, closedLoading = false, closedAskedFor = null;
/** Every closed session of the last 30 days as [id, project] (#1604): Closed headers count these, not the newest few listed. */
let closedIds = null;
/** Every closed session Cue knows of, newest first: the saved list (full records) and the ones that ended
 *  while Cue ran (in each state update, from the moment the row goes, so a name never lapses to the
 *  folder's on the way: name, folder, project, agent, machine, when), each once, the full record first. */
const closedAll = () => { const seen = new Set(); return [...(closedList || []), ...(state.ended || [])].filter((c) => !seen.has(c.session_id) && seen.add(c.session_id)).sort((a, b) => b.ended_ms - a.ended_ms); };
/** How many closed sessions `keep([id, project])` keeps: every one of the last 30 days, with the ones that ended since
 *  the last read (state.ended); at least `listed`, the rows shown. */
function closedCount(keep, listed = 0) {
  const ids = new Set((closedIds || []).filter(keep).map(([id]) => id));
  for (const c of state.ended || []) if (keep([c.session_id, c.project])) ids.add(c.session_id);
  for (const s of state.sessions || []) ids.delete(s.session_id);
  return Math.max(ids.size, listed);
}
const closedOf = (sid) => closedAll().find((c) => c.session_id === sid);
async function loadClosed() {
  if (closedLoading) return;
  closedLoading = true;
  try { [closedList, closedIds] = await Promise.all([invoke("closed_sessions"), invoke("closed_ids")]); closedAt = now(); }
  catch (e) { closedList ||= []; toast(`Couldn't list closed sessions: ${e}`); }
  finally { closedLoading = false; renderMain(); }
}
/** The open session is a parked or a closed one (Active shows it read-only, with Resume): its record,
 *  with `kind` and when it stopped (`at`). */
function parkedActive() {
  if (!active?.sid || sessionOf(active.sid)) return null;
  const p = parkedOf(active.sid);
  if (p) return { ...p, kind: "parked", at: p.parked_ms };
  const c = closedOf(active.sid);
  // Ended since the saved list was read: only its name and folder are here; its chat needs the record.
  if (c && !c.thread && !closedLoading && closedAt < c.ended_ms) queueMicrotask(loadClosed);
  return c ? { ...c, kind: "closed", at: c.ended_ms } : null;
}

/** A stretch narrower than this share of the bar can't show its stripes (one stripe is about 3.5% of a Sessions card's
 *  bar): its outline closed round a sliver of stripe read as a "0". It's drawn solid in the stripes' color. */
const BAR_THIN = 3.5;
/** A session's activity bar: its last 30 minutes, solid = working, striped = waiting on you, faint = idle. Each
 *  kind of stretch is one layer the bar's width, masked to where that kind held, so a bar is a handful of
 *  elements however many stretches it has: the window is drawn whole on every change, and an element a
 *  stretch made a busy board's bars most of what each draw laid out (700 of them ten minutes into a soak,
 *  every draw slower with each). The stretch still going stays an element of its own: its stripes march. */
function bar(sid) {
  const s = sessionOf(sid);
  const w = state.window_ms || 1800000;
  const from = now() - w;
  const layers = new Map();   // its classes -> [[left %, right %]]
  let live = "";
  for (const g of s?.segments || []) {
    const start = Math.max(g.start_ms, from);
    const left = ((start - from) / w) * 100;
    const width = Math.min(Math.max(0.6, (((g.end_ms ?? now()) - start) / w) * 100), 100 - left);
    const kind = g.kind === "working" ? "w" : g.kind === "idle" ? "i" : "z";
    const thin = width < BAR_THIN ? " thin" : "";
    if (g.end_ms == null) { live = `<i class="${kind} live${thin}" style="left:${left.toFixed(2)}%;width:${width.toFixed(2)}%"></i>`; continue; }
    const cls = kind === "z" ? kind + thin : kind;   // only stripes are drawn otherwise when thin
    if (!layers.has(cls)) layers.set(cls, []);
    layers.get(cls).push([left, left + width]);
  }
  const drawn = [...layers].map(([cls, spans]) => `<i class="${cls} layer" style="${barLayerStyle(cls, spans)}"></i>`);
  return `<div class="bar" title="last 30 min · solid = working, striped = waiting on you">${drawn.join("")}${live}<b class="now"></b></div>`;
}
/** A bar layer's style: masked to its stretches (`spans`, % of the bar). Striped stretches each keep their
 *  outline: its top and bottom are the layer's own, its two ends drawn here (`--ends`). */
function barLayerStyle(cls, spans) {
  const pc = (v) => `${v.toFixed(2)}%`;
  const mask = `linear-gradient(to right,${spans.map(([a, b]) => `transparent ${pc(a)},#000 ${pc(a)},#000 ${pc(b)},transparent ${pc(b)}`).join(",")})`;
  const line = (at, to) => `transparent ${at},var(--accent) ${at},var(--accent) ${to},transparent ${to}`;
  const ends = cls === "z" ? `--ends:linear-gradient(to right,${spans.map(([a, b]) => `${line(pc(a), `calc(${pc(a)} + 1px)`)},${line(`calc(${pc(b)} - 1px)`, pc(b))}`).join(",")});` : "";
  return `${ends}-webkit-mask-image:${mask};mask-image:${mask}`;
}
/** Above the big bar: how long each stretch lasted, over the ones wide enough to hold a label. */
function barLabels(sid) {
  const s = sessionOf(sid), w = state.window_ms || 1800000, from = now() - w;
  const dur = (ms) => ms < 60000 ? `${Math.max(1, Math.round(ms / 1000))}s` : `${Math.round(ms / 60000)}m`;
  const spans = (s?.segments || []).filter((g) => g.kind !== "idle").map((g) => {
    const start = Math.max(g.start_ms, from), end = g.end_ms ?? now();
    return { kind: g.kind, left: ((start - from) / w) * 100, width: ((end - start) / w) * 100, ms: end - start };
  }).filter((g) => g.width >= 6);
  return `<div class="bar-labels">${spans.map((g) => `<span class="${g.kind === "working" ? "w" : "z"}" style="left:${g.left.toFixed(2)}%;width:${g.width.toFixed(2)}%">${dur(g.ms)}</span>`).join("")}</div>`;
}
/** Under the big bar: what the stripes mean and which end is now, so you needn't hover. */
/** Under a session's bar: what its colors mean. The faint one (waiting on its lead or its background
 *  agents, stopped, out of usage: not on you) only when the bar has some. */
const barKey = (sid) => {
  const from = now() - (state.window_ms || 1800000);
  const faint = (sessionOf(sid)?.segments || []).some((g) => g.kind === "idle" && (g.end_ms ?? now()) > from);
  const word = "not on you";
  return `<div class="bar-key"><span>30 min ago</span><span class="grow"></span><span><i class="sw w"></i>working</span><span><i class="sw z"></i>waiting on you</span>${faint ? `<span><i class="sw i"></i>${word}</span>` : ""}<span class="grow"></span><span>now</span></div>`;
};

/** The selected card in each list (Waiting, Sessions, Starred, Recently answered), by list, with whether
 *  it shows in full inside the list's scrolling area. */
function selectedCards() {
  const out = new Map();
  for (const el of document.querySelectorAll(".working.on, .nrow.on, .tl.on")) {
    const sc = scrollerOf(el);
    const a = el.getBoundingClientRect(), b = (sc || document.documentElement).getBoundingClientRect();
    out.set(el.closest(".sec, .col")?.className || "", { el, full: a.top >= b.top + pinnedOver(el) - 1 && a.bottom <= b.bottom + 1 });
  }
  return out;
}
/** The list that scrolls a card (its nearest scrolling ancestor), or null. */
function scrollerOf(el) {
  let sc = el?.parentElement;
  while (sc && sc !== document.body && !/(auto|scroll)/.test(getComputedStyle(sc).overflowY)) sc = sc.parentElement;
  return sc && sc !== document.body ? sc : null;
}
/** How much of a list's top its group label covers while you're at `el`: the label of `el`'s group stays pinned there
 *  (#706), so a card at the very top would sit half under it. 0 when no label is pinned above it. */
function pinnedOver(el) {
  const body = el.closest(".sec-body");
  if (!body) return 0;
  const above = [...body.querySelectorAll(":scope > .col-sub")].filter((l) => l.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING && getComputedStyle(l).position === "sticky");
  return above.length ? above[above.length - 1].getBoundingClientRect().height : 0;
}
/** Waiting scrolled to its end rests with a whole card at its top, not one half under the pinned label (#737: with
 *  taller cards the list overflows more often): the list gets just the room below its last card that takes
 *  (box.css --end-room; kept on the window's root, as a redraw makes new elements). None while the list fits. */
function fitWaitingEnd() {
  const sc = document.querySelector(".col.split.col-waiting"), root = document.documentElement;
  const had = sc && parseFloat(getComputedStyle(sc, "::after").height) || 0;
  let room = 0;
  // As far as it scrolls without the room; each card's place when its top is just under its label.
  const max = sc ? sc.scrollHeight - had - sc.clientHeight : 0;
  if (max > 0) {
    const top = sc.getBoundingClientRect().top - sc.scrollTop;
    const stops = [...sc.querySelectorAll(".sec-body > :not(.col-sub)")].map((c) => c.getBoundingClientRect().top - top - pinnedOver(c)).filter((y) => y >= max - 0.5);
    if (stops.length) room = Math.ceil(Math.min(...stops) - max);
  }
  if (room > 0) root.style.setProperty("--end-room", `${room}px`); else root.style.removeProperty("--end-room");
}
/** Glide a list just enough to show a card in full (with a little room past it). Your own scrolling stops it. */
let glide = null;
function glideIntoView(el) {
  const sc = scrollerOf(el);
  if (!sc) return;
  const a = el.getBoundingClientRect(), b = sc.getBoundingClientRect(), M = 12;
  // The list's top as you see it: below its group label pinned there.
  const top = b.top + pinnedOver(el);
  // Cut off below: up, but never past its top. Cut off above: down to its top.
  let delta = a.bottom + M > b.bottom ? Math.min(a.bottom + M - b.bottom, a.top - M - top) : a.top - M < top ? a.top - M - top : 0;
  if (Math.abs(delta) < 1) return;
  // Down: on to where a card starts, so the one at the list's top isn't cut in half (it was, under the card you'd
  // just replied to, until the list was drawn again). Never past this card's own top.
  if (delta > 0) {
    const tops = [...el.parentElement.children].filter((c) => !c.classList.contains("col-sub")).map((c) => c.getBoundingClientRect().top - top).filter((t) => t >= delta - 1);
    if (tops.length) delta = Math.min(Math.min(...tops), a.top - top);
  }
  // Found again by its list and what it is (a redraw makes new elements).
  const list = el.closest(".sec, .col"), attr = ["data-session", "data-detail", "data-big"].find((n) => el.hasAttribute(n));
  const key = list && attr ? `.${[...list.classList].join(".")} [${attr}="${CSS.escape(el.getAttribute(attr))}"]` : null;
  glideTo(key ? () => scrollerOf(document.querySelector(key)) : () => sc, sc.scrollTop + delta);
}
/** Scroll what `find()` gives (found again each frame) to `to`, easing out over 280 ms; instant with reduced
 *  motion. Driven frame by frame, not the browser's smooth scroll: a redraw (every few seconds while sessions
 *  work) replaces or moves the element, which stops that part-way, and in WebKit one started just after a
 *  redraw moved the element runs from its top. A glide to where one is already going goes on. */
function glideTo(find, to) {
  const sc = find();
  if (!sc) return;
  to = Math.round(Math.max(0, Math.min(sc.scrollHeight - sc.clientHeight, to)));
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { glide = null; sc.scrollTop = to; return; }
  if (glide?.to === to) return;
  const from = sc.scrollTop, g = (glide = { t0: performance.now(), to });
  const step = (t) => {
    if (glide !== g) return;
    const s = find();
    if (!s) { glide = null; return; }
    const k = Math.max(0, Math.min(1, (t - g.t0) / 280));
    s.scrollTop = from + (to - from) * (1 - Math.pow(1 - k, 3));   // eases out
    if (k < 1) requestAnimationFrame(step); else glide = null;
  };
  requestAnimationFrame(step);
}
