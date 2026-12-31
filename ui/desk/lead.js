// Cue UI desk/lead — who runs a Desk, and adding to it (ui/desk/desk.js draws the rest). Each project's Desk has one lead:
// a normal session you pick ("Who runs this Desk?") or a new one Cue starts; you tell it, it does the work or hands it
// out. Here: the picker (zero, one or several sessions; "Keep <name>" when changing), ⋯ in the head strip, the
// ended lead's line, "Give to…" on an item no one holds, and the quick-add line at the top of Items (Enter adds;
// several pasted lines add one item a line; ⌘N focuses it). An item you add has no kind: the lead says whether it's
// a bug, a feature or a task as it routes it, and writes its You'll see (#382, #400). Commands: desk_set_lead, desk_add, desk_give.

/** The project whose lead is being changed (the picker shows over the lead's chat, with Keep), or null. */
let deskPick = null;
/** A lead being set: the session's id ("" for a new one) while desk_set_lead runs, or null. */
let deskLeadBusy = null;
/** The item whose "Give to…" menu is open: { id, at: "row" | "pane" }, or null. */
let deskGiveFor = null;
/** The lead's lines in its chat you opened (their word and body): shut by default, a redraw keeps them open (#157). */
const deskLnOpen = new Set();
/** The title of the last ITEM line drawn: a ROUTE "#new" after it is that item (parse.rs reads it so). */
let deskSaidItem = "";

// ---------- the lead ----------

/** A message another Desk's session sent this lead (#472; #640 option B): the band in that Desk's colour
 *  (deskBand), headed by the Desk, the session and the item it holds there. Null for any other message: one from the
 *  lead's own Desk, from no Desk, or in a chat that isn't a lead's (chat/render.js draws those as today). The sender
 *  is found by its session id (the hub notes it when the message came through its hook), else by its name. */
function deskPeerBand(sid, e) {
  const own = (state.desk?.projects || []).find((d) => deskLead(d)?.sid === sid);
  if (!own) return null;
  const from = e.from_sid || (state.sessions || []).find((x) => e.from && nameOf(x.session_id, x.project) === e.from)?.session_id;
  const d = from && from !== sid ? deskForSession(from) : null;
  if (!d || d.project === own.project) return null;
  const it = deskSessItem(d, from);
  return deskBand({ d, label: deskName(d), from: true, who: nameOf(from, e.from) || e.from || "a session", id: it?.id, title: it?.title, at: e.at_ms, text: e.text, dest: `<b>${esc(deskLeadName(own) || "the lead")}</b>`,
    foot: `<span class="dk-band-st">${esc(deskLeadName(own) || "The lead")} answers it below; you don't need to.</span>` });
}
/** The head of a band Cue sent this lead for another Desk's lead (#540, desk/tell.rs `band_text`): its Desk's name, its
 *  lead's, the item it's about; then the words, and the line on how to answer, which the band leaves out. */
const DESK_TOLD = /^\[From another Desk: (.+?) · lead (.*?)(?: · about #([A-Za-z0-9]+))?(?: · finding for ([^\]\n]+))?\]\n([\s\S]*?)(?:\n\n\(To answer: TELL DESK: [^\n]*\))?$/;
/** A TELL DESK, TELL DESKS or HOLD from another Desk's lead, as Cue delivered it to this lead (#540, #640 option B):
 *  the band in that Desk's colour, its lead as the sender, and whether this lead has answered it (the hub's bands,
 *  desk/tell.rs `Band.answered`); a FINDING from one (#1129), which this lead decides whether to file. Null for any
 *  other message, or outside a lead's chat. */
function deskToldBand(sid, e) {
  const own = (state.desk?.projects || []).find((d) => deskLead(d)?.sid === sid);
  if (!own) return null;
  // Several that reached a busy lead together come as one message, each with its own head (#1143): a band apiece.
  const parts = deskSaid(e.text).trim().split(/\n\n(?=\[From another Desk: )/).map((p) => deskToldOne(own, p.trim(), e));
  return parts.every(Boolean) ? parts.join("") : null;
}
/** One band another Desk's lead sent Desk `own`'s lead, `t` its words with their head (deskToldBand's); null when it isn't one. */
function deskToldOne(own, t, e) {
  const desks = state.desk?.projects || [];
  const m = DESK_TOLD.exec(t);
  if (!m) return null;
  const d = desks.find((x) => x.project !== own.project && deskName(x) === m[1]) || null;
  const from = d && deskLead(d)?.sid, words = m[5].trim();
  const b = deskBandOf(own, (x) => x.to === own.project && (!d || x.from === d.project) && x.text.trim() === words, e.at_ms);
  const me = esc(deskLeadName(own) || "the lead");
  // A finding (#1129): this lead decides whether to file it.
  const st = m[4] ? `<span class="dk-band-st">A finding for ${esc(m[4])} · ${me} decides whether to file it</span>`
    : b?.answered ? `<span class="dk-band-ok"><i></i>Answered by ${me} · ${ago(b.answered)}</span>`
    : b && !b.ask ? `<span class="dk-band-st">A heads-up; nothing to answer</span>` : `<span class="dk-band-st">${me} answers it below; you don't need to.</span>`;
  const it = d && m[3] ? (d.items || []).find((i) => deskIdIs(i, m[3])) : null;
  const who = [(from && nameOf(from, m[2])) || m[2] || "its lead", b?.from_project].filter(Boolean).join(" · ");
  return deskBand({ d, label: d ? deskName(d) : m[1], from: true, who, id: m[3], title: it?.title, at: e.at_ms, text: words, foot: st, dest: `<b>${me}</b>` });
}
/** The band Desk `own` sent or got that `ok` picks (the hub's bands, desk/hub/core/view.rs), the one nearest `at`. */
function deskBandOf(own, ok, at) {
  const all = (state.desk?.projects || []).flatMap((d) => d.bands || []).filter(ok);
  return all.sort((a, b) => Math.abs(a.at - at) - Math.abs(b.at - at))[0] || null;
}
/** A lead's own TELL DESK / TELL DESKS line in its reply (#640): the same band, in the colour of the Desk it went to,
 *  "To Loops Desk", the words, and whether that lead has answered yet (the hub's bands). "" when no Desk by that name
 *  is loaded and the hub kept no band of it (the line stays as the lead wrote it). */
function deskLineTell(k) {
  const { m, body } = k;
  const desks = state.desk?.projects || [];
  const many = /DESKS$/.test(m[1]);
  const to = many ? "" : body.slice(0, body.indexOf("|")).trim().replace(/^["`*]+|["`*]+$/g, "");
  const words = many ? body : body.slice(body.indexOf("|") + 1).trim();
  if (!many && (!body.includes("|") || !to)) return "";
  if (!words) return "";
  const named = (d) => d.project === to || deskName(d).toLowerCase() === to.toLowerCase();
  // Both Desks carry a band between them: each once (#1143).
  const sent = [...new Map(desks.flatMap((d) => d.bands || []).filter((b) => b.text.trim() === words && (many || desks.some((d) => d.project === b.to && named(d)) || b.to === to)).map((b) => [`${b.from}>${b.to}@${b.at}`, b])).values()];
  const targets = many ? [...new Set(sent.map((b) => b.to))].map((p) => desks.find((d) => d.project === p)).filter(Boolean) : desks.filter(named).slice(0, 1);
  const d = targets.length === 1 ? targets[0] : null;
  if (!many && !d && !sent.length) return "";
  const label = many ? (targets.length ? targets.map(deskName).join(", ") : "every other Desk on this code") : d ? deskName(d) : to;
  const b = sent.at(-1);
  const answered = sent.filter((x) => x.answered);
  const st = !b ? `<span class="dk-band-st">Sending…</span>`
    : !b.ask ? `<span class="dk-band-st">A heads-up; nothing to answer</span>`
    : answered.length === sent.length ? `<span class="dk-band-ok"><i></i>Answered${many ? "" : ` by ${esc(d ? deskLeadName(d) || "its lead" : "its lead")}`} · ${ago(Math.max(...answered.map((x) => x.answered)))}</span>`
    : `<span class="dk-band-st">Not answered yet${answered.length ? ` · ${answered.length} of ${sent.length} answered` : ""}</span>`;
  const item = b?.item, it = item ? desks.flatMap((x) => x.items || []).find((i) => deskIdIs(i, item)) : null;
  return deskBand({ d, label, to: true, id: item, title: it?.title, at: b?.at ?? null, text: words, foot: st, replies: answered.map((x) => deskBandReply(x, many)).join("") });
}
/** Words as a band keeps them, for matching: each line trimmed. */
const deskBandWords = (t) => String(t ?? "").split("\n").map((x) => x.trim()).join("\n").trim();
/** A session's TO LEAD line (#1172; `body` its words, all its lines, as core/md.js joined them; `at` its reply's time),
 *  in that session's chat: the band "To <the lead it reached>", the item it's about, the words, and how it went from
 *  the hub's band of it (kind "lead", by this session, these words): Sending…, Delivered to <lead>, Answered by <lead>
 *  with the answer under it, or Didn't reach the lead: why. The lead named is the one it reached, else the Desk's lead
 *  now. "" when the session is on no Desk and the hub kept no band of it. */
function deskToLeadBand(sid, body, at) {
  const desks = state.desk?.projects || [];
  const t = String(body ?? "").trim();
  // "#d5 | words", as parse.rs to_lead reads it: the item, then the words.
  const hd = /^#([A-Za-z0-9]+)/.exec(t);
  const item = hd ? hd[1].toLowerCase() : null;
  const words = hd ? t.slice(hd[0].length).replace(/^[:,.)]+/, "").trim().replace(/^[|:\-\u2014]+/, "").trim() : t;
  if (!words) return "";
  const w = deskBandWords(words);
  const b = deskBandOf(null, (x) => x.kind === "lead" && x.sid === sid && deskBandWords(x.text) === w, at ?? Date.now());
  const d = (b && desks.find((x) => x.project === b.to)) || deskForSession(sid);
  if (!b && !d) return "";
  const name = b?.lead || (d && deskLeadName(d)) || "the lead", leadHtml = esc(name);
  const foot = b?.why ? `<span class="dk-band-st dk-band-fail">Didn't reach the lead: ${esc(b.why)}</span>`
    : b?.answered ? `<span class="dk-band-ok"><i></i>Answered by ${leadHtml} · ${ago(b.answered)}</span>`
    : b?.delivered ? `<span class="dk-band-ok"><i></i>Delivered to ${leadHtml} · ${ago(b.delivered)}</span>`
    : `<span class="dk-band-st">Sending…</span>`;
  const reply = b?.answered && b.answer ? `<div class="dk-band-re"><div class="dk-band-re-h"><b>${leadHtml}</b> replied</div><div class="dk-band-t dk-md">${md(b.answer)}</div></div>` : "";
  const iid = b?.item || item, it = iid ? desks.flatMap((x) => x.items || []).find((i) => deskIdIs(i, iid)) : null;
  const lsid = b?.lead_sid || (d && deskLead(d)?.sid);
  const open = lsid && lsid !== sid && sessionOf(lsid) ? `<button class="dk-band-open" data-peer-open="${esc(lsid)}">Open its chat</button>` : "";
  return deskBand({ d, label: name, bare: true, to: true, id: iid, title: it?.title, at: b?.at ?? at ?? null, text: words, foot, replies: reply, openBtn: open, tone: "lead",
    attrsHtml: ` data-to-lead="sent" data-sent="${b?.why ? "failed" : b?.answered ? "answered" : b?.delivered ? "delivered" : "sending"}"` });
}
/** Cue's message `e` to the lead of the Desk session `sid` leads, passing on sessions' TO LEAD words (#1172,
 *  deskRelaySplit): a band each across its chat, "From <sender> → <lead>", the item, the words, "Delivered · <lead>
 *  answers it below" (or Answered · <age>, from the hub's band of it); the lead's answer under it in the chat. null for
 *  any other message, or outside a lead's chat. */
function deskRelayBands(sid, e) {
  if (e?.role !== "you") return null;
  const own = (state.desk?.projects || []).find((d) => deskLead(d)?.sid === sid);
  const split = own && typeof deskRelaySplit === "function" && deskRelaySplit(e.text);
  // Only words from another Desk's session are bands (#1199): its own sessions' are Activity's.
  const bands = split ? split.relays.map((r) => deskRelayBand(own, r, e)).filter(Boolean) : [];
  return bands.length ? bands.join("") : null;
}
/** Chat row `n` (message `e`) in session `sid`'s chat `c`, when it's Cue passing sessions' TO LEAD words on to this lead
 *  (#1172, chat/render.js chatRowHtml): a band each, the lead's answer under it in the chat; your words that went in the
 *  same message (#812) stay your bubble under them. null for any other message. */
function deskRelayRowHtml(c, sid, e, n) {
  // Another item's question Cue handed this session (#1824): its band, the answer under it. The answer Cue passed back
  // to the asker is an empty mark: the asker's band has it under its question.
  const pask = deskPeerAskRow(sid, e);
  if (pask != null) return pask || `<i hidden data-ask-back></i>`;
  // The lead's NOTE to this session (#1847): the lead's band; one that answered its TO LEAD is under that band instead.
  const note = deskLeadNoteRow(sid, e);
  if (note != null) return note || `<i hidden data-note-back></i>`;
  const relay = e?.role === "you" && deskRelayBands(sid, e);
  if (!relay) return null;
  const yours = deskRelaySplit(e.text)?.yours;
  return yours ? relay + chatYouHtml(c, { ...e, text: yours }, n) : relay;
}
/** How the lead's NOTE reaches its holder (desk/hub/turn/route.rs note): "[For your teammate <name>: ]Note from <the
 *  Desk lead | the lead of the <name> Desk> on Desk item #<id> (<title>[, <stage>]): <words>", then Cue's own lines. */
const DESK_NOTE_GOT = /^(?:For your teammate .+?: )?Note from (the Desk lead|the lead of the (.+?) Desk) on Desk item #([\w.-]+) \(/;
/** Cue's lines after the lead's words in a NOTE (desk/mod.rs not_done_words, landing/trees.rs wait_words): not its words. */
const DESK_NOTE_TAIL = /\n+(?:If there's more to do on it after all|It waits for a free copy of )[\s\S]*$/;
/** The lead's NOTE `e` in session `sid`'s chat (#1847): { id, words, d (its lead's Desk) }; null for any other message. */
function deskLeadNoteOf(sid, e) {
  if (e?.role !== "you" || isDeskLead(sid)) return null;
  const t = String(e.text || "").replace(/^\s*<desk\b[\s\S]*?<\/desk>\s*/, "").trim();
  const m = DESK_NOTE_GOT.exec(t);
  if (!m) return null;
  const desks = state.desk?.projects || [], id = m[3].toLowerCase(), it = deskPeerAskItem(id);
  // Past its title (the item's own, so a title with "): " in it is read whole) and stage, to the words.
  let rest = t.slice(m[0].length);
  if (it?.title && rest.startsWith(it.title)) rest = rest.slice(it.title.length);
  const cut = rest.indexOf("): ");
  if (cut < 0) return null;
  const words = rest.slice(cut + 3).replace(DESK_NOTE_TAIL, "").trim();
  const d = m[2] ? desks.find((x) => deskName(x).toLowerCase() === m[2].toLowerCase()) : desks.find((x) => (x.items || []).some((i) => deskIdIs(i, id)));
  return words ? { id, words, d: d || deskForSession(sid), title: it?.title || "" } : null;
}
/** The lead's NOTE `e` in session `sid`'s chat, on the Board and on its item's page alike (#1847): the lead's band (the
 *  deeper moss, #1824), "From <lead> → <this session>", the item, the words, "<this session> answers it below". ""
 *  when it answered a TO LEAD of this session's on that item: its words are under that band (deskToLeadBand) already.
 *  null for any other message. */
function deskLeadNoteRow(sid, e) {
  const n = deskLeadNoteOf(sid, e);
  if (!n) return null;
  const w = deskBandWords(n.words);
  const answered = (state.desk?.projects || []).flatMap((d) => d.bands || [])
    .some((b) => b.kind === "lead" && b.sid === sid && String(b.item || "").toLowerCase() === n.id && b.answered && deskBandWords(b.answer) === w);
  if (answered) return "";
  const lsid = n.d && deskLead(n.d)?.sid, lead = (n.d && deskLeadName(n.d)) || "the lead";
  const me = nameOf(sid, sessionOf(sid)?.project) || "This session";
  const open = lsid && lsid !== sid && sessionOf(lsid) ? `<button class="dk-band-open" data-peer-open="${esc(lsid)}">Open its chat</button>` : "";
  // What Cue sent (#2088): the exact text the session got, Cue's own lines after the lead's words too.
  const key = `note:${sid}:${e.at_ms || 0}`, shown = openAsks.has(key);
  const foot = `<span class="dk-band-st">${esc(me)} answers it below</span>${deskTopFoldHtml(key, shown ? "Hide what Cue sent" : "What Cue sent")}`;
  const band = deskBand({ d: n.d, label: lead, bare: true, from: true, id: n.id, title: n.title, at: e.at_ms, text: n.words, foot, dest: `<b>${esc(me)}</b>`, openBtn: open, tone: "lead", attrsHtml: ' data-lead-note="got"' });
  return shown ? band.replace(/<\/div>$/, `<div class="mg-full dk-note-full">${esc(String(e.text || ""))}</div></div>`) : band;
}
/** One session's words Cue passed on to Desk `own`'s lead (deskRelayBands). */
function deskRelayBand(own, { who, id, said, words }, e) {
  const desks = state.desk?.projects || [];
  const w = deskBandWords(words);
  const b = deskBandOf(null, (x) => x.kind === "lead" && x.to === own.project && x.by === who && deskBandWords(x.text) === w, e.at_ms);
  const d = b?.from && b.from !== own.project && desks.find((x) => x.project === b.from);
  if (!d) return "";
  const leadHtml = esc(b?.lead || deskLeadName(own) || "the lead");
  const it = id ? desks.flatMap((x) => x.items || []).find((i) => deskIdIs(i, id)) : null;
  const foot = b?.answered ? `<span class="dk-band-ok"><i></i>Answered · ${ago(b.answered)}</span>`
    : `<span class="dk-band-st">Delivered · ${leadHtml} answers it below; you don't need to.</span>`;
  const from = b?.sid || (state.sessions || []).find((s) => nameOf(s.session_id, s.project) === who)?.session_id;
  const open = from && sessionOf(from) ? `<button class="dk-band-open" data-peer-open="${esc(from)}">Open its chat</button>` : "";
  return deskBand({ d, label: who, bare: true, from: true, id, title: it?.title || said, at: e.at_ms, text: words, foot, dest: `<b>${leadHtml}</b>`, openBtn: open, tone: "lead", attrsHtml: ' data-to-lead="got"' });
}
// ---------- questions between two items' sessions (#1824, option A of the plan: bands in each chat) ----------
/** The two-arrow tile of a band, drawn as an outline on the grey band (desk-lead.css .dk-band-peer). */
const DESK_ASK_TILE = `<span class="dk-band-tile" aria-hidden="true"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h14l-3-3"/><path d="M20 16H6l3 3"/></svg></span>`;
/** The states that end a thread (desk/tell.rs Band.state): the closing line goes after its band. */
const DESK_ASK_ENDS = new Set(["done", "choice", "to_lead"]);
/** The hub's question bands (kind "peer", desk/tell.rs Band): each Desk's, one per round. */
const deskPeerAsks = () => (state.desk?.projects || []).flatMap((d) => d.bands || []).filter((b) => b.kind === "peer");
/** "#d3 | words | done" (an ASK ITEM, REPLY ITEM or CHOICE line's body): { id, words }; null without an item. */
function deskPeerAskParts(body) {
  const t = String(body ?? "").trim();
  const hd = /^#([A-Za-z0-9]+)/.exec(t);
  if (!hd) return null;
  const words = t.slice(hd[0].length).replace(/^[:,.)]+/, "").trim().replace(/^[|:\-—]+/, "").trim().replace(/\s*\|\s*done\s*$/i, "").trim();
  return { id: hd[1].toLowerCase(), words };
}
/** The item `id` on any Desk, or null. */
const deskPeerAskItem = (id) => (id ? (state.desk?.projects || []).flatMap((x) => x.items || []).find((i) => deskIdIs(i, id)) || null : null);
/** Who holds item `id` now (its holder's name), "" for none. */
const deskPeerAskHolder = (id) => { const h = deskPeerAskItem(id)?.holder; return h ? deskHolderName(h.sid, h.name) : ""; };
/** How question band `b` went, in words (`mine`: the chat of the session that asked; else the one asked, named `me`). */
function deskPeerAskState(b, mine, me) {
  const st = b?.state || "sending", agoHtml = (t) => (t ? ` · <span data-ago="${esc(t)}">${ago(t)}</span> ago` : "");
  const whyHtml = b?.why ? ` · ${esc(b.why)}` : "";
  if (st === "choice") return `<span class="dk-band-ok"><i></i>Sent to you${whyHtml}</span>`;
  if (st === "to_lead") return `<span class="dk-band-ok"><i></i>Sent to the lead${whyHtml}</span>`;
  if (st === "answered" || ((st === "done" || st === "closed") && b.answered)) return `<span class="dk-band-ok"><i></i>Answered${agoHtml(b.answered)}</span>`;
  if (st === "done" || st === "closed") return `<span class="dk-band-ok"><i></i>Done</span>`;
  if (!mine) return `<span class="dk-band-st">${esc(me)} answers it here</span>`;
  if (st === "machine_away") return `<span class="dk-band-st">Waiting for the machine${agoHtml(b.at)}${whyHtml}</span>`;
  if (st === "delivered") return `<span class="dk-band-ok"><i></i>Delivered${agoHtml(b.delivered)}</span>`;
  return `<span class="dk-band-st">Sending…</span>`;
}
/** The thin centred line after thread `b`'s last band once it ended: "Done · 2 rounds · the lead was told" when it
 *  settled (the lead's Activity line), "· sent to you" for a CHOICE, "· went to the lead" for one handed to the lead. */
function deskPeerAskEndHtml(b) {
  if (!b || !DESK_ASK_ENDS.has(b.state)) return "";
  const n = Math.max(1, ...deskPeerAsks().filter((x) => b.thread && x.thread === b.thread).map((x) => Number(x.round) || 1), Number(b.round) || 1);
  const how = b.state === "choice" ? "sent to you" : b.state === "to_lead" ? "went to the lead" : "the lead was told";
  return `<div class="dk-ask-end" data-ask-end="${esc(b.state)}">Done · ${esc(n)} round${n === 1 ? "" : "s"} · ${esc(how)}</div>`;
}
/** One question band (the grey kind, desk-lead.css .dk-band-peer): its head, the question, the answer under it, then
 *  "Round N of 3" and how it went, Open its chat; the closing line after it when its thread ended. */
function deskPeerAskBand({ b, out, headHtml, text, answerBy, footHtml, openHtml, at }) {
  const round = Number(b?.round) || 1;
  // The answer under it: the REPLY ("<name> replied"); for a CHOICE its question for you, then your answer (`user_answer`).
  const said = (who, how, words) => `<div class="dk-band-re"><div class="dk-band-re-h"><b>${esc(who)}</b> ${esc(how)}</div><div class="dk-band-t dk-md">${md(words)}</div></div>`;
  const reHtml = (b?.answer ? said(answerBy, b.state === "choice" ? "asked you" : "replied", b.answer) : "") + (b?.user_answer ? said("You", "answered", b.user_answer) : "");
  const ageHtml = at != null ? `<span class="dk-band-age">${ago(at)}</span>` : "";
  return `<div class="dk-band dk-band-peer ask-band${out ? " out" : ""}" data-ask="${out ? "sent" : "got"}" data-state="${esc(b?.state || "sending")}" data-round="${esc(round)}"><div class="dk-band-h">${DESK_ASK_TILE}${headHtml}${ageHtml}</div><div class="dk-band-t dk-md">${md(text || "")}</div>${reHtml}<div class="dk-band-f"><span class="dk-band-round">Round ${esc(round)} of 3</span>${footHtml}${openHtml}</div></div>${deskPeerAskEndHtml(b)}`;
}
/** A session's ASK ITEM, REPLY ITEM or CHOICE line (`word`, `body` its words; `at` its reply's time) in its own chat
 *  (core/md.js cueLineHook, desk/lead_lines.js deskLineHtml). An ASK ITEM is the band "To #<item> <its holder>", the
 *  question, the answer under it and how it went, from the hub's band of it (kind "peer", by this session). A REPLY ITEM
 *  or CHOICE is never drawn as written: its words are under the band of the question it answers (deskPeerAskRow). */
function deskPeerAskLine(sid, word, body, at) {
  if (word !== "ASK ITEM") return "";
  const p = deskPeerAskParts(body);
  if (!p || !p.words) return "";
  const w = deskBandWords(p.words);
  const mine = deskPeerAsks().filter((x) => x.sid === sid && String(x.to_item || "").toLowerCase() === p.id);
  const b = mine.filter((x) => deskBandWords(x.text) === w).sort((x, y) => Math.abs(x.at - at) - Math.abs(y.at - at))[0]
    || mine.filter((x) => w.startsWith(deskBandWords(x.text).split("\n")[0])).sort((x, y) => Math.abs(x.at - at) - Math.abs(y.at - at))[0] || null;
  const it = deskPeerAskItem(p.id), holder = b?.to_name || deskPeerAskHolder(p.id) || "its holder";
  const head = `<span class="dk-band-desk">To #${esc(p.id)} ${esc(holder)}</span>${it?.title ? `<span class="dk-band-by">· <span class="dk-band-sub">${esc(it.title)}</span></span>` : ""}`;
  const to = b?.to_sid || it?.holder?.sid;
  const open = to && to !== sid && sessionOf(to) ? `<button class="dk-band-open" data-peer-open="${esc(to)}">Open its chat</button>` : "";
  return deskPeerAskBand({ b, out: true, headHtml: head, text: p.words, answerBy: holder, footHtml: deskPeerAskState(b, true, ""), openHtml: open, at: b?.at ?? at ?? null });
}
/** Cue's message handing session `sid` another item's question (desk/tell.rs: "[From #<item> <name> · question for
 *  #<item> · round N of 3]", the question, then how to answer), or what it passes on about a thread already drawn as
 *  bands (desk/hub/turn/peer.rs, peer_hub.rs): the answer back to the asker ("[Reply from #<item> <name> · to your
 *  question on #<item> · round N of 3]"), the asker closing it ("[Reply from #<item> <name> · thread closed]"), and
 *  that it went to the lead ("[Question to #<item> · went to the lead]"). */
const DESK_ASK_GOT = /^\[From #([A-Za-z0-9]+) (.*?) · question for #([A-Za-z0-9]+) · round (\d+) of 3\]\s*([\s\S]*)$/;
const DESK_ASK_BACK = /^\[(?:Reply from #[A-Za-z0-9]+ .*? · (?:to your question on #[A-Za-z0-9]+ · round \d+ of 3|thread closed)|Question to #[A-Za-z0-9]+ · went to the lead)\]/;
/** Message `e` in session `sid`'s chat when it is one of those (DESK_ASK_GOT): the band "From #<item> <name> → <this
 *  session>", the question (Cue's line on how to answer left out), its REPLY ITEM under it, Round N of 3 and how it
 *  went. The answer Cue passed back to the asker (DESK_ASK_BACK) is "": the asker's band already has it under its
 *  question. null for any other message. */
function deskPeerAskRow(sid, e) {
  if (e?.role !== "you") return null;
  const t = String(e.text || "").replace(/^\s*<desk\b[\s\S]*?<\/desk>\s*/, "").trim();
  if (DESK_ASK_BACK.test(t)) return "";
  const m = DESK_ASK_GOT.exec(t);
  if (!m) return null;
  const [, from, name, toId, roundN, rest] = m;
  // The question, without Cue's closing line on how to answer (a paragraph naming REPLY ITEM or CHOICE, or in brackets).
  const paras = rest.trim().split(/\n\s*\n/);
  while (paras.length > 1 && /REPLY ITEM:|CHOICE:|^\(.*\)$/s.test(paras.at(-1).trim())) paras.pop();
  const words = paras.join("\n\n").trim();
  const fromId = from.toLowerCase(), round = Number(roundN);
  const b = deskPeerAsks().filter((x) => String(x.item || "").toLowerCase() === fromId && String(x.to_item || "").toLowerCase() === toId.toLowerCase() && (Number(x.round) || 1) === round && (!x.to_sid || x.to_sid === sid))
    .sort((x, y) => Math.abs(x.at - e.at_ms) - Math.abs(y.at - e.at_ms))[0] || { round, state: "delivered" };
  const me = nameOf(sid, sessionOf(sid)?.project) || b.to_name || "This session";
  const head = `<span class="dk-band-desk">From #${esc(fromId)} ${esc(b.by || name)}</span><span class="dk-band-to">→ <b>${esc(me)}</b></span>`;
  const open = b.sid && b.sid !== sid && sessionOf(b.sid) ? `<button class="dk-band-open" data-peer-open="${esc(b.sid)}">Open its chat</button>` : "";
  return deskPeerAskBand({ b, out: false, headHtml: head, text: words || b.text || "", answerBy: me, footHtml: deskPeerAskState(b, false, me), openHtml: open, at: e.at_ms ?? b.at ?? null });
}
/** The answer band `b` got (#1143): the TELL DESK its Desk's lead sent back (desk/tell.rs `send` marks `b` answered
 *  at that band's time), "<its lead> replied" and its words; the Desk's name too when it went to several (`many`). */
function deskBandReply(b, many) {
  const desks = state.desk?.projects || [];
  const r = desks.flatMap((d) => d.bands || []).find((x) => x.from === b.to && x.to === b.from && x.at === b.answered);
  if (!r) return "";
  const d = desks.find((x) => x.project === b.to);
  const who = [many && d ? deskName(d) : "", d ? deskLeadName(d) || r.by : r.by].filter(Boolean).join(" · ");
  return `<div class="dk-band-re"><div class="dk-band-re-h"><b>${esc(who || "its lead")}</b> replied</div><div class="dk-band-t dk-md">${md(r.text || "")}</div></div>`;
}
/** A lead's own FINDING line in its reply (#1129, desk/tell.rs finding_said): the band, "Finding for web", what's
 *  wrong with its steps and evidence, and where it went: delivered to a Desk's lead, or held till you give it to one,
 *  with a button per other Desk with a lead. "" until the hub kept it (a refused one stays as the lead wrote it). */
function deskLineFinding(k) {
  const aim = k.name(k.p[0]), words = k.p.slice(1).filter(Boolean).join("\n");
  if (!aim || !words) return "";
  const desks = state.desk?.projects || [];
  const b = desks.flatMap((d) => d.bands || []).filter((x) => x.kind === "finding" && x.aim === aim && x.text.trim() === words).sort((x, y) => y.at - x.at)[0];
  if (!b) return "";
  const to = b.to ? desks.find((d) => d.project === b.to) || null : null;
  const lead = to ? esc(deskLeadName(to) || "its lead") : "";
  const foot = b.to ? `<span class="dk-band-ok"><i></i>Delivered to ${lead}${b.given ? " · you gave it" : ""} · ${lead} decides whether to file it</span>`
    : `<span class="dk-band-st">Held: no Desk clearly owns ${esc(aim)}. Give it to</span>`
      + desks.filter((d) => d.project !== b.from && deskLead(d)).map((d) => `<button class="dk-band-open" data-desk-finding="${esc(b.from)}" data-at="${b.at}" data-to="${esc(d.project)}">${esc(deskName(d))} Desk</button>`).join("");
  return to ? deskBand({ d: to, label: deskName(to), to: true, who: `Finding for ${aim}`, at: b.at, text: words, foot })
    : deskBand({ d: null, label: `Finding for ${aim}`, bare: true, at: b.at, text: words, foot });
}
/** The band between Desks (#640 option B): across the whole chat in Desk `d`'s colour (its project's, styles
 *  desk-lead.css .dk-band; the app's own when `d` isn't loaded), headed by a tile and the Desk ("Loops Desk", or "To
 *  Loops Desk" for one this lead sent, `to`), `who` sent it, the item it's about (`id`, its `title`), its age; then
 *  the words; the answers it got (`replies`, #1143); then the foot (`foot`: whether it was answered) and Open <Desk>.
 *  One another Desk sent this lead says "From Loops Desk" (`from`, #1143). */
function deskBand({ d, label, to = false, from = false, who = "", id = "", title = "", at = null, text = "", foot = "", dest = "", bare = false, replies = "", openBtn = null, attrsHtml = "", tone = "" }) {
  const name = `${esc(label)}${bare || /desks?$/i.test(label) || label.includes(",") ? "" : " Desk"}`;
  const tile = `<span class="dk-band-tile" aria-hidden="true"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h14l-3-3"/><path d="M20 16H6l3 3"/></svg></span>`;
  const sub = [who ? `<b class="dk-band-who">${esc(who)}</b>` : "", id ? `<span class="dk-band-sub">#${esc(id)}${title ? ` ${esc(title)}` : ""}</span>` : ""].filter(Boolean).join(" · ");
  // Where it went (#1123): "→ cue-desk-lead-26", "→ #1119 Say Cue, not hosted", after who sent it.
  const where = dest ? `<span class="dk-band-to">→ ${dest}</span>` : "";
  const head = `${tile}<span class="dk-band-desk">${to ? "To " : from ? "From " : ""}${name}</span>${sub ? `<span class="dk-band-by">· ${sub}</span>` : ""}${where}${at != null ? `<span class="dk-band-age">${ago(at)}</span>` : ""}`;
  const open = openBtn ?? (d ? `<button class="dk-band-open" data-desk-hand="${esc(d.project)}">Open ${esc(deskName(d))} Desk</button>` : "");
  // `tone` (#1824): "lead" for a band to or from a Desk's lead, the deeper moss (desk-lead.css .dk-band-lead).
  return `<div class="dk-band${tone ? ` dk-band-${esc(tone)}` : ""}${to ? " out" : ""}" data-band="${to ? "to" : "from"}" data-from-desk="${esc(d ? d.project : label)}"${attrsHtml}><div class="dk-band-h">${head}</div><div class="dk-band-t dk-md">${md(text || "")}</div>${replies}${foot || open ? `<div class="dk-band-f">${foot}${open}</div>` : ""}</div>`;
}
/** Notes on item `i` from another Desk's session or lead (#1123, desk/tell.rs note_band), each as the band between
 *  Desks (deskBand): the sender's Desk, who sent it and its project, the words; for the item's own chat, by time
 *  ({ at, html }, chat/render.js withSteps' rows), oldest first. The lead has it in its chat too. */
function deskItemNotes(d, i) {
  const desks = state.desk?.projects || [];
  return (d?.bands || []).filter((b) => b.kind === "note" && b.to === d.project && b.item && deskIdIs(i, b.item)).sort((a, b) => a.at - b.at).map((b) => {
    const from = desks.find((x) => x.project === b.from && x.project !== d.project) || null;
    const label = from ? deskName(from) : b.from_desk || "Another project";
    const who = [b.by || "a session", b.from_project].filter(Boolean).join(" · ");
    const foot = `<span class="dk-band-st">A note on #${esc(i.id)} · ${esc(deskLeadName(d) || "the lead")} has it too</span>`;
    const dest = `<b>#${esc(i.id)}</b>${i.title ? ` ${esc(i.title)}` : ""}`;
    return { at: b.at, html: keyed(deskBand({ d: from, label, who, at: b.at, text: b.text, foot, dest }), `note:${b.from}>${b.to}@${b.at}`) };
  });
}
/** One message of the family (#501, option B, ui/styles/messages.css): the card on panel-2, its head row (Cue's mark
 *  with `cue`, another Desk's `chip`, who → to, the TAG, the item's chip, the age at the right), then `body` (its
 *  .mg-t / .mg-line / .mg-full rows) and the foot (`foot`: how it went, actions). `kind` names it for the page and
 *  its tests (data-mg). */
function deskMg({ kind, cls = "", attrs = "", cue = false, chip = "", who = "", to = "", tag = "", id = "", age = null, body = "", foot = "" }) {
  const mark = cue && typeof CUE_MARK_SM === "string" ? CUE_MARK_SM.replace("<svg ", '<svg class="mg-mk" ') : "";
  const head = `${mark}${chip}${who ? `<span class="mg-who">${who}</span>` : ""}${to ? `<span class="mg-to">→ ${to}</span>` : ""}`
    + `${tag ? `<span class="mg-tag">${esc(tag[0] + tag.slice(1).toLowerCase())}</span>` : ""}${id}${age != null ? `<span class="mg-age">${ago(age)}</span>` : ""}`;
  return `<div class="mg${cls ? ` ${cls}` : ""}" data-mg="${kind}"${attrs}><div class="mg-h">${head}</div>${body}${foot ? `<div class="mg-f">${foot}</div>` : ""}</div>`;
}
/** An item's chip in a message (messages.css .mg-id): its kind's icon and number ("Bug #12"), a button that opens it. */
const deskMgId = (id, kind, num) => `<button class="mg-id" data-desk-chk-item="${esc(id)}">${deskKindIcon(kind)}${esc(num)}</button>`;

/** Desks a session runs, has work on, belongs to, or worked for however long ago (#921: off its list since, its
 *  items done and gone), in that order. */
function deskForSession(sid) {
  if (!sid) return null;
  const desks = state.desk?.projects || [];
  const held = (d) => (d.items || []).some((i) => i.state !== "done" && i.state !== "dropped" && (i.holder?.sid === sid || i.holder?.lead_sid === sid));
  return desks.find((d) => d.lead?.sid === sid) || desks.find(held) || desks.find((d) => (d.members || []).includes(sid)) || desks.find((d) => (d.worked || []).includes(sid)) || null;
}
const deskWorksFor = (sid) => !!deskForSession(sid);
/** The session's actual Desk role, using the same type icons as the Desk. */
function deskNameMark(sid) {
  const d = deskForSession(sid);
  if (!d) return "";
  const kind = deskSessKind(sid, d), label = DESK_MARKS[kind], name = deskName(d);
  return `<span class="dk-name-ic" role="img" data-desk-type="${kind}" aria-label="${esc(`${label} · ${name}`)}">${deskKindIcon(kind)}</span>`;
}
/** The Desk link under a session's name on the Board: one quiet line, the tray, "Desk", its name, › (#260). */
function deskCardLine(sid) {
  const d = deskForSession(sid);
  if (!d) return "";
  return `<div class="dk-chip-line"><button class="dk-chip" data-desk-hand="${esc(d.project)}" data-desk-wake>${deskKindIcon("tray")}<span class="dk-chip-k">Desk</span><span class="dk-chip-t">${esc(deskName(d))}</span><span aria-hidden="true">›</span></button></div>`;
}
/** Desk `d`'s lead ({ sid, name, state }), or null. */
const deskLead = (d) => (d?.lead?.sid ? d.lead : null);
/** Whether session `sid` runs a Desk as its lead, or is either side of a lead hand-off (#842: the old lead, and the new
 *  one from the moment it starts, before the Desk names it its lead). By its role on the Desk, never by where its
 *  process runs: a lead's chat offers nothing about terminals. */
const isDeskLead = (sid) => !!sid && (state.desk?.projects || []).some((d) => d.lead?.sid === sid || d.lead?.handoff?.from === sid || d.lead?.handoff?.to === sid);
/** The lead's name: one you just gave it (before the hub's next update has it), else what the hub named it, else its
 *  session's. */
const deskLeadName = (d) => { const l = deskLead(d); return l ? deskHolderName(l.sid, renamedNow.get(l.sid)?.name || l.name) : ""; };
/** The name of the Desk lead session `sid` is (isDeskLead's sides of a hand-off too), for the "To the Desk lead" line
 *  over its box (#1789); null when it leads no Desk. */
function deskLeadNameOf(sid) {
  if (!isDeskLead(sid)) return null;
  const d = (state.desk?.projects || []).find((p) => p.lead?.sid === sid) || (state.desk?.projects || []).find((p) => p.lead?.handoff?.from === sid || p.lead?.handoff?.to === sid);
  return (d && deskLeadName(d)) || "";
}
/** Whether the lead has ended (its session is gone for good). */
const deskLeadEnded = (d) => deskLead(d)?.state === "ended";
/** The lead's session for its chat: a live one, else a parked one's kept messages, else, on a closed Desk (#1144),
 *  what Cue kept of its chat. */
function deskLeadSession(d) {
  const l = deskLead(d);
  if (!l) return null;
  const s = sessionOf(l.sid);
  if (s) return s;
  const p = (state.parked || []).find((x) => x.session_id === l.sid);
  if (p) return { session_id: l.sid, project: p.project, harness: p.harness || l.harness || "claude", thread: p.thread || [] };
  return d.closed ? { session_id: l.sid, project: deskWorkspace(d), harness: l.harness || "claude", thread: deskClosedLog(l.sid) } : null;
}

// ---------- Close Desk (#1144) ----------

/** Whether Desk `project` is closed: its lead and sessions closed, kept in All Desks to look through. */
const deskClosed = (project) => !!(state.desk?.projects || []).find((d) => d.project === project)?.closed;
/** A closed Desk's lead's chat as Cue kept it, by session: its messages, [] while they load. */
const deskClosedLogs = new Map();
function deskClosedLog(sid) {
  if (deskClosedLogs.has(sid)) return deskClosedLogs.get(sid);
  deskClosedLogs.set(sid, []);
  invoke("session_log", { sessionId: sid }).then((msgs) => { deskClosedLogs.set(sid, Array.isArray(msgs) ? msgs : []); renderMain(); }, () => {});
  return [];
}
/** The Desk Close Desk (in the Desks menu, app/head_view.js) asks about, in a dialog as Delete does (Esc no, Enter
 *  yes), or null. */
let deskCloseAsk = null;
/** Close Desk's dialog: what closing does, then Cancel or Close Desk. */
function deskCloseDialog() {
  if (!deskCloseAsk) return "";
  const d = deskOf(deskCloseAsk);
  return `<div class="move-scrim"><div class="move-dialog end-dialog" role="alertdialog" aria-labelledby="dkc-title">
    <div class="move-title" id="dkc-title">Close ${esc(deskName(d))}?</div>
    <div class="end-text">Its lead and its sessions close, each once it's done with what it's on. Nothing is deleted: it stays in All Desks under Closed, where you can look through its items and chats and open it again.</div>
    <div class="row-btns"><span class="grow"></span><button class="btn" data-act="desk-close-no">Cancel <kbd>Esc</kbd></button><button class="btn deny" data-act="desk-close-yes">Close Desk <kbd>↵</kbd></button></div>
  </div></div>`;
}
/** Close Desk's dialog answered: yes closes the Desk. */
async function deskCloseAnswer(yes) {
  const project = deskCloseAsk;
  deskCloseAsk = null;
  renderMain();
  if (!yes || !project) return;
  try {
    const r = await invoke("desk_close", { id: project });
    const n = r?.left?.length || 0;
    toast(n ? `Closed ${deskName(deskOf(project))}: ${n} session${n === 1 ? "" : "s"} close${n === 1 ? "s" : ""} when ${n === 1 ? "it's" : "they're"} done` : `Closed ${deskName(deskOf(project))}`);
  } catch (e) { toast(String(e)); }
}
/** Where the lead's box was, on a closed Desk: that it's closed, and how it comes back. */
const deskClosedLine = (d) => `<div class="dk-endlead dk-closedline"><p><b>${esc(deskName(d))}</b> is closed. Its items and chats stay here to look through.</p><div class="dk-acts"><button class="btn small primary" data-desk-open-again="${esc(d.project)}"${deskReopening ? " disabled" : ""}>${deskReopening === d.project ? "Opening…" : "Open Desk again"}</button></div></div>`;
/** The closed Desk being opened again, "" for none. */
let deskReopening = "";
/** Closed Desk `project` open again (#1218: Open Desk again on it, in the Desks menu, or its line on the Board): its
 *  lead back (its last one resumed when it can be), its items as they were, its chat in front. */
async function deskOpenAgain(project) {
  if (deskReopening || !project) return;
  deskReopening = project;
  renderMain();
  try {
    await invoke("desk_reopen", { id: project });
    openInDesk(project);
    deskOpen = null; deskTab = "lead"; deskChatEnd = true;
  } catch (e) { toast(`Couldn't open the Desk again: ${e}`); }
  finally { deskReopening = ""; renderMain(); }
}

/** The project's sessions to run its Desk or take an item, leads first: [{ sid, name, sub, lead }]. */
function deskSessionsOf(project, d = deskOf(project)) {
  const rows = (state.sessions || []).filter((s) => deskOwns(d, s) && !(state.desk?.projects || []).some((other) => other.project !== project && other.lead?.sid === s.session_id)).map((s) => {
    const sid = s.session_id, crew = deskCrew(sid).length;
    const lead = crew > 0 || deskLead(d)?.sid === sid || d.items.some((i) => i.holder?.kind === "lead" && i.holder.sid === sid);
    return { sid, name: deskHolderName(sid), lead, work: deskHasWork(d, sid), sub: !lead ? "session" : crew ? `lead, crew of ${crew}` : "lead, on its own" };
  });
  return rows.sort((a, b) => (b.lead ? 1 : 0) - (a.lead ? 1 : 0));
}

/** Whether session `sid` has work on Desk `d` (#363): the hub's list of the ones a Desk's lists show (its lead, one
 *  holding an item, or whose item was done in the last day, or busy on the Desk now). */
const deskHasWork = (d, sid) => !d.with_work || d.with_work.includes(sid);
/** Older lines open now, by where they are ("give:<id>", "lead:<desk>", "add:<desk>", "side:<desk>"): shut by default,
 *  and shut again when the window opens. */
const deskOlderOpen = new Set();
/** A list's `rows` with work, each by `draw`; then the rest (idle, no recent item) folded into one "N older" line
 *  (`word`: "cold" on the Desk's left column, #428) that opens in place (data-desk-older). `rows` carry `work`, as
 *  deskSessionsOf's do. */
function deskWithOlder(key, rows, draw, cls = "dk-sfold dk-older", word = "older") {
  const now = rows.filter((r) => r.work), older = rows.filter((r) => !r.work), open = deskOlderOpen.has(key);
  const fold = older.length ? `<button class="${cls}" data-desk-older="${esc(key)}" aria-expanded="${open}">${older.length} ${word} · ${open ? "hide" : "show"}</button>${open ? older.map(draw).join("") : ""}` : "";
  return now.map(draw).join("") + fold;
}

/** The chat card when no one runs the Desk yet, or when changing who does: "Who runs this Desk?" and one button that
 *  starts a new lead (#1189: no list of sessions to pick from; New Desk starts its lead itself), with Keep <name> under
 *  it when changing. */
function deskPicker(d) {
  const cur = deskLead(d), busy = deskLeadBusy;
  const startHtml = `<button class="btn primary" data-desk-lead="" ${busy !== null ? "disabled" : ""}>${busy === "" ? "Starting…" : cur ? "Start a new lead" : "Start a lead"}</button>`;
  const keep = cur ? `<button class="dk-link dk-keep" data-desk-keep>Keep ${esc(deskLeadName(d))}</button>` : "";
  return `<div class="dk-card dk-right"><div class="dk-pick"><h2>Who runs this Desk?</h2><p>A lead takes what you bring here, hands each item to a session, and tells you why.</p>${startHtml}${keep}</div></div>`;
}
/** The chat pane of a lead that has ended: one line, Resume it and Start a new lead. */
const deskEndedLine = (d) => {
  const busy = deskLeadBusy, dis = busy !== null ? "disabled" : "";
  return `<div class="dk-endlead"><p><b>${esc(deskLeadName(d))}</b> has ended. Items stay here.</p><div class="dk-acts"><button class="btn small primary" data-desk-lead="${esc(deskLead(d).sid)}" ${dis}>${busy === deskLead(d).sid ? "Resuming…" : "Resume it"}</button><button class="btn small" data-desk-lead="" ${dis}>${busy === "" ? "Starting…" : "Start a new lead"}</button></div></div>`;
};

/** Session `sid` (or a new lead: no `sid`) runs project's Desk. With no folder known for a new one, + New's folder
 *  flow opens instead. */
async function deskSetLead(project, sid) {
  if (deskLeadBusy !== null) return;
  deskLeadBusy = sid || "";
  renderMain();
  try {
    await invoke("desk_set_lead", sid ? { project, sid } : { project });
    deskPick = null;
    deskChatEnd = true;
  } catch (e) {
    if (/no folder/i.test(String(e)) && typeof lvAct === "function") { toast("No folder known for this project yet: pick one for the new lead"); sheet = lightbox = null; liveSpot = true; lvAct("new", {}); }
    else toast(`Couldn't set the lead: ${e}`);
  } finally { deskLeadBusy = null; renderMain(); }
}

// ---------- Give to… ----------

/** "Give to…" and, open, its menu: the project's sessions (leads first) and New session. */
function deskGive(i, at) {
  const open = deskGiveFor?.id === i.id && deskGiveFor.at === at;
  const draw = (r) => `<button role="menuitem" data-desk-give-to="${esc(r.sid)}" data-id="${esc(i.id)}"><span>${esc(r.name)}</span><span class="dk-ls">${esc(r.sub)}</span></button>`;
  const rows = open ? deskWithOlder(`give:${i.id}`, deskSessionsOf(i.project), draw, "dk-older-mi") : "";
  const menu = open ? `<span class="dk-givemenu" role="menu">${rows}<button role="menuitem" data-desk-act="start_now" data-id="${esc(i.id)}"><span>New session</span></button></span>` : "";
  // Drawn again while open: where you'd scrolled it, read off the menu still on screen. The draw places the menu
  // before the list's scroll is put back, which moves its button: sized for the wrong place, the browser cuts its
  // scroll short. Placed again once all is back (this microtask), from the place noted here (#308).
  if (open) {
    deskGiveTop = document.querySelector(".dk-givemenu")?.scrollTop ?? null;
    queueMicrotask(() => { deskGivePlace(); deskGiveTop = null; });
  }
  return `<span class="dk-givewrap"><button class="${at === "row" ? "dk-link dk-give" : "btn small"}" data-desk-give="${esc(i.id)}" data-at="${at}" aria-expanded="${open}">Give to…</button>${menu}</span>`;
}
/** The open menu, whole inside the window wherever its button sits (#152): under the button from its left edge, moved
 *  left as far as it must, above it when there's more room there, and scrolling inside when even that is too short.
 *  Fixed to the window so no column cuts it; it follows its button as the list scrolls or the window resizes. */
let deskGiveTop = null;
function deskGivePlace() {
  const m = document.querySelector(".dk-givemenu"), b = m?.previousElementSibling;
  if (!m || !b) return;
  const r = b.getBoundingClientRect(), pad = 8, H = innerHeight, top = deskGiveTop ?? m.scrollTop;
  // Kept inside the pane it opens in (#847), not only the window: the item page, the item list.
  const p = b.closest(".dk-right, .dkn-items")?.getBoundingClientRect(), L = Math.max(0, p?.left ?? 0), R = Math.min(innerWidth, p?.right ?? innerWidth);
  Object.assign(m.style, { position: "fixed", right: "auto", maxWidth: `${Math.max(0, R - L - 2 * pad)}px`, maxHeight: "", overflowY: "" });
  const w = m.offsetWidth, h = m.scrollHeight, below = H - r.bottom - 4 - pad, above = r.top - 4 - pad;
  const up = h > below && above > below, room = up ? above : below;
  // A ⋯ menu opens leftward from its button's right edge (it sits at a bar's or row's right end); Give to… rightward.
  const want = m.classList.contains("dk-moremenu") ? r.right - w : r.left;
  m.style.left = `${Math.max(L + pad, Math.min(want, R - pad - w))}px`;
  if (h > room) Object.assign(m.style, { maxHeight: `${room}px`, overflowY: "auto" });
  m.style.top = `${up ? r.top - 4 - Math.min(h, room) : r.bottom + 4}px`;
  deskRowMoreClear(m, b, r, pad);
  m.scrollTop = top;   // measuring it unscrolled dropped where you'd scrolled it to (#308)
}
/** A row's ⋯ menu in the item card (#839, #896): never over its own row's sentence (lying on it, it read as that
 *  sentence turning into "Start now"). Narrow, where the ⋯ sits at the row's top right over the sentence's line, it
 *  opens under the sentence when there's room, else over the ⋯. */
function deskRowMoreClear(m, b, r, pad) {
  const fl = b.closest(".dkn-row")?.querySelector(".dkn-t > .dkn-fl")?.getBoundingClientRect();
  if (!fl) return;
  const mb = m.getBoundingClientRect();
  if (!(mb.left < fl.right && mb.right > fl.left && mb.top < fl.bottom && mb.bottom > fl.top)) return;
  const h = mb.height;
  if (innerHeight - fl.bottom - 4 - pad >= h) m.style.top = `${fl.bottom + 4}px`;
  else if (r.top - 4 - pad >= h) m.style.top = `${r.top - 4 - h}px`;
}
addEventListener("scroll", (e) => { if (deskGiveFor && !e.target?.closest?.(".dk-givemenu")) deskGivePlace(); }, true);
addEventListener("resize", () => { if (deskGiveFor) deskGivePlace(); });
async function deskGiveTo(id, sid) {
  deskGiveFor = null;
  try { await invoke("desk_give", { id, sid }); } catch (e) { toast(`Not given: ${e}`); }
  renderMain();
}

// ---------- the quick-add line ----------

/** The quick-add line's draft key, one a project (what you half-typed stays on its own project's Desk). */
const deskQaKeys = (project = deskSelection()) => ({ line: `desk-qa:${project}` });
/** The line on screen. */
const deskQaEl = (which = "line") => document.querySelector(`.dk-board .dk-qa [data-qa="${which}"]`);
const deskQaFocusEl = (which) => deskQaEl(which)?.focus();

/** At the top of Items: "Search or add an item…" (find_box.js: it searches the list as you type, and adds when nothing
 *  matches) with its picture button (or paste or drop one on it), and the pictures added. Nothing more: the lead
 *  writes what you'll see, and the session's check (#382, #400). */
function deskQuickAdd() {
  const k = deskQaKeys();
  const magHtml = `<svg class="dk-qa-mg" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="7" cy="7" r="4.2"/><path d="m10.2 10.2 3.3 3.3"/></svg>`;
  return `<div class="dk-qa" data-drop="${esc(k.line)}"><div class="dk-qa-row">${magHtml}<input class="dk-qa-in" data-qa="line" data-text="${esc(k.line)}" placeholder="Search or add an item…" aria-label="Search or add an item" spellcheck="false" value="${esc(draft(k.line).text)}"/><button class="icon-btn" data-attach="${esc(k.line)}" aria-label="${ATTACH_LABEL}">${ATTACH_ICON}</button></div>${draftChips(k.line)}</div>`;
}
/** What you added that isn't on the Desk yet (#940): a row each at the foot of Up next, where a new item lands,
 *  "Adding…" till the item it made is in the list (then that row takes its place); one that failed says why for a
 *  while, its words back in the line. */
let deskQaPending = [], deskQaSeq = 0;
const DESK_QA_FAILED_MS = 8000, DESK_QA_LATE_MS = 15000;
/** Project `project`'s rows still pending, `items` its items now: one whose item came (by the id it was given, or a
 *  new item with its words while the add was on its way) goes, as does one that failed a while ago. */
function deskQaPendingOf(project, items = []) {
  const now = Date.now();
  deskQaPending = deskQaPending.filter((p) => {
    if (p.project !== project) return true;
    if (p.until && now > p.until) return false;
    const came = items.find((i) => (p.id ? i.id === p.id : !p.before.has(i.id) && i.title === p.title));
    // Its item takes its place on the band, which then fades (#974, option D).
    if (came) { deskQaLanded.set(came.id, now); setTimeout(renderMain, DESK_QA_BAND_MS + 20); }
    return !came;
  });
  for (const [id, at] of deskQaLanded) if (now - at > DESK_QA_BAND_MS) deskQaLanded.delete(id);
  return deskQaPending.filter((p) => p.project === project);
}
/** Items that just took an "Adding…" row's place, by id → when: their row keeps the band while it fades. */
const deskQaLanded = new Map(), DESK_QA_BAND_MS = 2500;
/** The band's class and how far along it is (a redraw mid-way doesn't start it again): on a row being added (its
 *  room opening, the band steady), or on the item that just took its place (the band fading). */
const deskQaBand = (cls, since) => ` ${cls}" style="animation-delay:-${Math.max(0, since)}ms`;
/** An Up next row's band class, for item `i` ("" when it wasn't just added here). */
const deskQaLandedBand = (i) => (deskQaLanded.has(i.id) ? deskQaBand("dkn-landed", Date.now() - deskQaLanded.get(i.id)) : "");
const deskQaPendingRow = (p) => `<div class="dk-it dkn-nx dkn-adding${p.failed ? " failed" : deskQaBand("dkn-band", Date.now() - p.at)}" data-desk-qa-pending="${p.key}"><div class="dkn-a1"><span class="dkn-tx">${esc(p.title)}</span></div><div class="dkn-a2"><span>${p.failed ? esc(`Not added: ${p.why}`) : "Adding…"}</span></div></div>`;
/** How long what you typed takes to glide from the line to its Up next row; the row's words and band show as it lands. */
const DESK_QA_GLIDE_MS = 500;
/** What you typed for row `p` glides down from the add line to its row as a moss chip, then fades as the row's own
 *  words show under it (#974, option D). Not under reduced motion, nor when either end isn't on screen. */
function deskQaGlide(p) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const from = deskQaEl("line")?.getBoundingClientRect(), row = document.querySelector(`#app [data-desk-qa-pending="${p.key}"]`);
  const to = row?.querySelector(".dkn-tx")?.getBoundingClientRect();
  if (!from?.width || !to || !row.closest(".dkn-dl") || to.top > innerHeight || to.bottom < 0) return;
  const chip = document.createElement("div");
  chip.className = "dkn-chip";
  chip.textContent = p.title;
  chip.style.left = `${from.left}px`;
  chip.style.top = `${from.top + (from.height - 32) / 2}px`;
  chip.style.maxWidth = `${Math.max(120, Math.min(from.width, row.getBoundingClientRect().width))}px`;
  document.body.appendChild(chip);
  // Its words land on the row's: the chip's padding sits just left of where the row's title starts.
  const dx = to.left - 12 - from.left, dy = to.top + to.height / 2 - (from.top + from.height / 2);
  const glide = chip.animate([{ transform: "translate(0, 0)" }, { transform: `translate(${dx}px, ${dy}px)` }],
    { duration: DESK_QA_GLIDE_MS, easing: "cubic-bezier(.45, 0, .2, 1)", fill: "forwards" });
  glide.onfinish = () => {
    const out = chip.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 300, easing: "ease-out", fill: "forwards" });
    out.onfinish = () => chip.remove();
  };
  setTimeout(() => chip.remove(), DESK_QA_GLIDE_MS + 1000);
}
/** Pending row `p` goes after `ms` unless its item came first. */
const deskQaExpire = (p, ms) => { p.until = Date.now() + ms; setTimeout(renderMain, ms + 20); };
/** Add what's in the line (or `titles`, pasted lines): one item each, of no kind (the lead says); the pictures go
 *  with a single one. The line keeps the cursor for the next. */
async function deskQaAdd(titles = null) {
  const project = deskSelection(), k = deskQaKeys(project);
  const list = (titles || [draft(k.line).text]).map((t) => t.trim()).filter(Boolean);
  if (!list.length) return deskQaFocusEl("line");
  const kind = "", images = titles ? [] : draft(k.line).images;
  if (!titles) { delete drafts[k.line]; saveDrafts(); }
  // Its row shows at once, in Up next (opened if Parked had its place).
  const before = new Set((deskOf(project)?.items || []).map((i) => i.id));
  const rows = list.map((title) => ({ key: `qa${++deskQaSeq}`, project, title, before, id: "", failed: false, why: "", until: 0, at: Date.now() }));
  deskQaPending.push(...rows);
  if (deskCLowOpen() !== "next") try { localStorage.setItem("cue.deskCLow", "next"); } catch { /* this window only */ }
  renderMain();
  deskQaFocusEl("line");
  requestAnimationFrame(() => {
    document.querySelector(`#app [data-desk-qa-pending="${rows[0].key}"]`)?.scrollIntoView({ block: "nearest" });
    for (const p of rows) deskQaGlide(p);
  });
  const failed = [];
  for (const p of rows) {
    try {
      const it = await invoke("desk_add", { project, kind, title: p.title, ...(images.length && { images }) });
      p.id = it?.id || "";
      // Its item should be in the list by now; if the Desk never shows it, the row doesn't stay for good.
      deskQaExpire(p, DESK_QA_LATE_MS);
    } catch (e) {
      Object.assign(p, { failed: true, why: String(e) });
      deskQaExpire(p, DESK_QA_FAILED_MS);
      failed.push(p.title);
    }
  }
  // What didn't go: its row says why, and the first goes back in the line (when it's empty).
  if (failed.length && !draft(k.line).text) {
    draft(k.line).text = failed[0];
    if (images.length && !draft(k.line).images.length) draft(k.line).images = images;
    saveDrafts();
  }
  renderMain();
  deskQaFocusEl("line");
}
/** Keys in the quick-add line (find_box.js deskFindKey: Enter, ⌘Enter, Esc). True when it was the line's. */
const deskQaKey = (e, key) => key === deskQaKeys().line && deskFindKey(e);
/** ⌘N on a project's Desk: the quick-add line. */
function deskQaFocus() {
  const el = deskQaEl("line");
  if (!el) return false;
  el.focus();
  return true;
}

/** The Desk's clicks for the lead and adding (desk/clicks.js). */
deskClicks({
  deskLead: (el) => deskSetLead(deskSelection(), el.dataset.deskLead),
  // The picker takes the chat card: whatever's open there closes.
  deskChange: () => { deskPick = deskSelection(); deskGiveFor = null; deskOpen = null; deskDropArm = null; renderMain(); },
  deskKeep: () => { deskPick = null; renderMain(); },
  // An item's ⋯ menu (#669): open and shut as Give to…'s, under the same one-open-at-a-time note.
  deskMore: (el) => { const at = el.dataset.at || "more"; deskGiveFor = deskGiveFor?.id === el.dataset.deskMore && deskGiveFor.at === at ? null : { id: el.dataset.deskMore, at }; renderMain(); },
  deskGive: (el) => { const at = el.dataset.at; deskGiveFor = deskGiveFor?.id === el.dataset.deskGive && deskGiveFor.at === at ? null : { id: el.dataset.deskGive, at }; renderMain(); },
  deskGiveTo: (el) => deskGiveTo(el.dataset.id, el.dataset.deskGiveTo),
  deskWhy: (el) => { const k = el.dataset.deskWhy; if (!deskLnOpen.delete(k)) deskLnOpen.add(k); renderMain(); },
});

if (typeof document !== "undefined") {
  // Leaving the Desk's name box (its Sessions head) keeps what's in it, as Enter does; Esc has closed it already.
  // Checked a moment later: a redraw puts the cursor back in the new box, and that isn't leaving it.
  document.addEventListener("focusout", (e) => {
    if (!e.target?.matches?.(".dk-sh .pj-name-in")) return;
    const key = e.target.dataset.text;
    setTimeout(() => {
      if (!pjRenaming || `pjname:${pjRenaming}` !== key || document.activeElement?.dataset?.text === key) return;
      saveProjName(pjRenaming);
    }, 0);
  }, true);
  // Several lines pasted into the quick-add line: an item a line.
  document.addEventListener("paste", (e) => {
    if (e.target?.dataset?.qa !== "line") return;
    const lines = (e.clipboardData?.getData("text/plain") || "").split(/\r?\n/).map((l) => l.replace(/^\s*(?:[-*•]|\d+[.)])\s+/, "").trim()).filter(Boolean);
    if (lines.length < 2) return;
    e.preventDefault();
    deskQaAdd(lines);
  }, true);
}

// ---------- the Desk's hand-off, as a card in the chat of the session it went to (#174) ----------
/** The hand-off of an item built from your pick (desk/mod.rs handed_words: "You picked option A on #904.", #917): the
 *  one line its chat opens with, "From your pick of A on #904", the number opening that item; its hand-off card goes
 *  to Activity as any other. "" for any other message. */
function deskFromPickChat(e, sid) {
  const m = /(?:^|\n)You picked option (\S+) on #([\w.-]+?)[.:]?(?:\s|$)/.exec(String(e?.text || ""));
  if (!m || !deskHandHtml(e)) return "";
  return `<div class="dk-quiet dk-picked">${cueMark()}<b class="mg-who">Cue</b><span class="dk-quiet-w">From your pick of ${esc(m[1])} on ${cueItemLink(m[2], sid)}</span></div>`;
}
/** The Desk's hand-off (desk/mod.rs handed_words: "Desk item #171 (task): title", then "You'll see:", "Done when:", "Pictures with
 *  it", "Why you:", then Cue's standing words to the session, not shown) as a card on the right: "From <the Desk's
 *  lead> · Task #171" (its number opening the item), its title, You'll see as short lines (not its Done when: the
 *  session's check is in its message, #382), Why. Lines before it (Cue's
 *  "Done? Write DONE: #171…") stay as a quiet line over it. null for any other message. */
function deskHandHtml(e, meta) {
  const text = String(e.text || "");
  // Cue's other messages about an item start the same way ("Desk item #d5: the Desk lead took back its copy…"): a
  // short line, not a hand-off (desk/cue_said.js, #478).
  if (typeof cueMsgOf === "function" && cueMsgOf(text)) return null;
  const at = /(?:^|\n)(?:For your teammate (.+?): )?Desk item #([^\s:(]+)(?: \((bug|feature|task)\))?: (.*)/.exec(text);
  if (!at) return null;
  const [, mate, id, kind = "", title] = at;
  const pre = text.slice(0, at.index).trim();
  const rest = text.slice(at.index + at[0].length).split("\n");
  // Its labelled parts, each running to the next label; Cue's standing words end it.
  const parts = {};
  let cur = null;
  for (const l of rest) {
    // "Filed from the owner's message:" (#1634): your words, quoted; the chat shows them at its top (deskCItemFirstHtml).
    // "About:" (#2088): what it's about in plain words, the lead's, right after the title.
    const m = /^(About|You'll see|Done when|Pictures with it \(open each to see it\)|Filed from the owner's message|Why you): ?(.*)$/.exec(l);
    if (m) { cur = m[1] === "You'll see" ? "S" : m[1][0]; parts[cur] = m[2]; continue; }
    if (/^(Fixes and next steps for it stay in|If you put its designs on a canvas|If what you build opens in a browser|Say DONE: #|PLAN: #)/.test(l)) { cur = null; continue; }
    if (cur) parts[cur] += `\n${l}`;
  }
  const projects = state.desk?.projects || [];
  const d = projects.find((x) => x.items.some((i) => deskIdIs(i, id) && i.title === title)) || projects.find((x) => x.items.some((i) => deskIdIs(i, id)));
  const it = d?.items.find((i) => deskIdIs(i, id));
  const lead = d ? deskLeadName(d) : "";
  const num = deskKindIcon(kind || it?.kind) + esc(deskNum({ id, kind: kind || it?.kind }));
  const ref = d ? `<button class="mg-id" data-desk-hand="${esc(d.project)}" data-id="${esc(it?.id ?? id)}">${num}</button>` : `<span class="mg-id">${num}</span>`;
  // Its pictures went as pictures (#1634): shown on it, opening full size; an older one named them by path, counted.
  const shownHtml = thumbs(e.images);
  const pics = shownHtml ? 0 : (parts.P || "").split(",").map((x) => x.trim()).filter(Boolean).length;
  // The family's card (#501), short (#2088): "web-lead HAND-OFF Bug #d5 for x", the title, what it's about in one
  // line, the pictures; the item's own story is at the top of its chat (desk/item_top.js). What Cue sent opens the
  // exact text the session got, nothing left out.
  const about = parts.A?.trim() || (it && typeof deskTopAbout === "function" ? deskTopAbout(it) : "") || "";
  const key = `hand:${id}:${e.at_ms || 0}`, open = openAsks.has(key);
  const lkHtml = deskTopFoldHtml(key, open ? "Hide what Cue sent" : "What Cue sent");
  const card = deskMg({ kind: "hand", cls: open ? "open" : "", cue: !lead, who: esc(lead || "The Desk"), tag: "HAND-OFF", id: ref, to: mate ? esc(mate) : "",
    body: `<div class="mg-t whole dk-hand-t"><b>${esc(title)}</b></div>`
      + (about ? `<div class="mg-t dk-hand-a">${esc(about)}</div>` : "")
      + (shownHtml ? `<div class="dk-tpics">${shownHtml}</div>` : "")
      + (open ? `<div class="mg-full dk-hand-full">${esc(text)}</div>` : ""),
    foot: `${pics ? `<span class="mg-st dk-hand-p">${pics} picture${pics === 1 ? "" : "s"} with it</span>` : ""}<span class="mg-acts">${lkHtml}</span>` });
  return `<div class="mg-you mg-hand">${pre ? `<div class="mg-f dk-hand-pre">${esc(pre)}</div>` : ""}${card}`
    + `${/^<div /.test(meta || "") ? meta : `<div class="mg-f"><span class="mg-st">${meta ?? `Cue · ${ago(e.at_ms)} ago`}</span></div>`}</div>`;
}
if (typeof document !== "undefined") {
  // A held finding's Desk button (#1129): it goes to that Desk's lead.
  document.addEventListener("click", async (e) => {
    const el = e.target.closest?.("[data-desk-finding]");
    if (!el) return;
    e.stopPropagation();
    el.disabled = true;
    try { await invoke("desk_give_finding", { from: el.dataset.deskFinding, at: Number(el.dataset.at), to: el.dataset.to }); } catch (err) { el.disabled = false; toast(`Couldn't give the finding to that Desk: ${err}`); }
  }, true);
  // A hand-off's item number: that item on its Desk, from any chat. A closed Desk's line on the Board opens it again
  // (#1218); Open Desk again on its page does too.
  document.addEventListener("click", (e) => {
    const again = e.target.closest?.("[data-desk-open-again]");
    if (again) { e.stopPropagation(); deskOpenAgain(again.dataset.deskOpenAgain); return; }
    const el = e.target.closest?.("[data-desk-hand]");
    if (!el) return;
    e.stopPropagation();
    if (el.hasAttribute("data-desk-wake") && deskClosed(el.dataset.deskHand)) return deskOpenAgain(el.dataset.deskHand);
    openInDesk(el.dataset.deskHand, el.dataset.id);
  }, true);
}
