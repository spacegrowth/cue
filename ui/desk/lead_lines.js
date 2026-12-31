// Cue UI desk/lead_lines — the lead's own lines, drawn in its chat: its ITEM/ROUTE/DONE/NOTE/… lines and a session's
// CHECK/IF PICKED/TO LEAD lines as cards, item refs as links, and Cue's notes to the lead (new items, done, stops, relays).
// Split from desk/lead.js; loaded right after it (index.html, mini.html).
// ---------- the lead's own lines, drawn in its chat ----------
/** A card's words in the lead's chat cut to two lines under its one-line head (#452: at most three lines a card), with
 *  More to open the rest in place and Less to fold it (core/md.js reqCut, the permission cards' own). `key`: what keeps it
 *  open through redraws; `html` the words drawn, `text` them plain (how long they are). */
const deskCut = (key, cls, html, text) => reqCut(`dk:${key}`, `<div class="${cls} req-t">${html}</div>`, String(text ?? "").replace(/<[^>]*>/g, ""), 2, 140);
/** A Desk line as desk/parse.rs reads it: its word in capitals, a list mark or bold around it. DECIDED is md's own
 *  block, so not here; ASK is left out of the text (#427): Cue files it as a question, which the chat shows once as a
 *  small card ("Asked: …", your answer beside it once you give it) and the pop-up answers. NOTE (#449) is a small card
 *  too: "Note to cue-387 · Feature #418", the message under it. */
const DESK_SAY = /^[-*+ ]*(ITEM|ROUTE|DONE|CONTEXT|DESIGNS|TITLE|SEE|MERGE|ASK|LOOP|NOTE|TELL DESKS|TELL DESK|FINDING|START|CLOSE|LOOKS RIGHT|PARK|HOLD|UNPARK|DROP|PAUSE|RESUME|TAKE COPY|LAND FIRST|COPY FIRST|SHOW|UNHOLD|CREW TO|CREW STOP|CREW)\**\s*:(.*)$/;
const DESK_KINDS = ["bug", "feature", "task"];
/** Lines a Desk chat never draws (#1624): the lead's INBOX and INBOX DONE lines (the Inbox has them, #1855). */
const DESK_UNSHOWN = /^[-*+ ]*(?:\d+[.)]\s+)?`?\**INBOX(?: DONE)?\**`?\s*:/;
/** `line` of a Desk chat's reply as one short plain sentence at the left (md's `lines` hook; #157, #173): ROUTE "Gave
 *  Task #2 to who" (or "Task #2 waits on #1"); ITEM "Added Bug #2: title"; DONE "Bug #2 is done"; TITLE "Renamed Bug
 *  #2"; MERGE "Folded #3 into Bug #2"; CONTEXT "Kept who's context"; DESIGNS "Open the mocks ↗", a link in the accent colour. An item's number is a
 *  link that opens it; a click on the rest of the line opens what's longer under it (deskLnOpen: the title, why, done
 *  when). No arrow, no chevron. "" for any other line, or one parse.rs wouldn't act on (an empty or "<…>" body). */
function deskLineHtml(line, inline, ctx = null) {
  // An Inbox message (#1624): never drawn as text; the Inbox shows it.
  if (DESK_UNSHOWN.test(line.trim())) return MD_DROP;
  const m = DESK_SAY.exec(line.trim()) || DESK_SESS.exec(line.trim());
  // Any other line the hub reads (ANSWER, PASS, SPLIT…: core/md.js MD_DESK_WORDS, the hub's own list) is Cue's, not
  // yours: left out (#1203), so a new kind is never drawn raw. One with no words for Cue (empty, "<…>") stays, and a
  // plain DECIDED line is md's own "Decided on its own" block.
  if (!m) return !DECIDED_LINE.test(line) && mdDeskLineStart(line) && deskBareBody(line) ? MD_DROP : "";
  // Its further lines (core/md.js mdJoinDeskLines, #1172) are its words too.
  const body = m[2].replace(MD_JOIN_G, "\n").trim().replace(/^\*\*/, "").trim().replace(/\*+$/, "").trim();
  if (!body || body.startsWith("<")) return "";
  if (m[1] === "ASK") return MD_DROP;
  // A question to another item's session (#1824): its band, in the chat; a REPLY ITEM or CHOICE is under that band.
  if (m[1] === "ASK ITEM" || m[1] === "REPLY ITEM" || m[1] === "CHOICE") return (ctx?.sid && deskPeerAskLine(ctx.sid, m[1], body, ctx.at)) || MD_DROP;
  const k = deskLineKit(m, body, inline, ctx);
  if (m[1] === "LOOP") return deskLineLoop(k);
  const kinds = { ITEM: deskLineItem, SEE: deskLineSee, ROUTE: deskLineRoute, DONE: deskLineDone, TITLE: deskLineTitle,
    MERGE: deskLineMerge, NOTE: deskLineNote, SHOW: deskLineShow, DESIGNS: deskLineDesigns, "TELL DESK": deskLineTell, "TELL DESKS": deskLineTell, FINDING: deskLineFinding,
    CHECK: deskLineCheck, "IF PICKED": deskLinePicked, "TO LEAD": deskLineSaid, "USER VERIFY": deskLineSaid, "NOT DONE": deskLineSaid,
    "DECIDED (minor)": deskLineMinor, CREW: deskLineCrew, "CREW TO": deskLineCrew, "CREW STOP": deskLineCrew };
  const run = DESK_ACTS[m[1]] ? deskLineAct : kinds[m[1]] || deskLineContext;
  const html = run(k);
  // Marked as the Desk's own (desk/runs.js): it leaves the chat for Activity (a count line says it), unless it's for you.
  return html && html !== MD_DROP ? dkMark(html, deskSignOf(m[1])) : html;
}
/** A Desk line's words after its word and colon, list marks, numbers and bold off; "" for none or a "<…>" placeholder. */
function deskBareBody(line) {
  const l = String(line).trim().replace(/^`+/, "").replace(/^(?:[-*+•]\s+|\d+[.)]\s+)/, "").replace(/^\*+/, "");
  const body = l.slice(l.indexOf(":") + 1).replace(MD_JOIN_G, "\n").trim().replace(/^[*`]+/, "").trim().replace(/[*`]+$/, "").trim();
  return body.startsWith("<") ? "" : body;
}
/** A LOOP line (#583): left out once Cue made its draft's card (desk/page.js deskActRows draws it under the reply);
 *  a line Cue refused (no card) stays as its words. */
function deskLineLoop(k) {
  const project = k.p[0].replace(/^["`*]+|["`*]+$/g, "").trim(), name = k.find("name");
  const d = deskOf(typeof deskSelection === "function" ? deskSelection() : "");
  return (d?.decisions || []).some((x) => x.act === "loop" && x.draft?.project === project && (x.draft.name || "") === name) ? MD_DROP : "";
}
/** An item named in a message: "#826", or with its kind before it ("Bug #826"); not "&#39;" (an escaped quote) or a
 *  path's "/#x". A session named: a word with a dash in it ("cue-826"), linked only when it is a session's name. */
const DESK_REF = /(^|[^\w&/#-])(?:((?:bug|feature|task)\s+)?#([a-z0-9]+)\b|([a-z0-9][\w.]*-[\w.-]*\w))/gi;
/** The lead chat's words (md's `refs`, html with its links made): each item number a link that opens that item, each
 *  session's name a link that opens its chat. Only what exists: a number no item has, a word no session is named, stays
 *  as it is. Never inside a link, a button or inline code already there. `names` false: item numbers only (the Needs
 *  you strip, desk/needs_you.js). */
function deskRefs(h, { names: withNames = true } = {}) {
  if (!/#|-/.test(h)) return h;
  const p = typeof deskSelection === "function" ? deskSelection() : "";
  let names = null;
  const sessBy = (n) => {
    names ??= new Map(state.sessions.map((s) => [nameOf(s.session_id, s.project).toLowerCase(), s.session_id]));
    return names.get(n.toLowerCase());
  };
  const swap = (t) => t.replace(DESK_REF, (m, pre, kind, id, name) => {
    if (id) {
      const it = deskItemAny(p, id.toLowerCase());
      // Its project too: a link outside the Desk (the Board's chat) opens the item on its own Desk (app/clicks_chat.js).
      const of = (state.desk?.projects || []).find((d) => (d.items || []).includes(it))?.project || p;
      return it ? `${pre}<a href="#" class="dk-ref" data-desk-chk-item="${esc(it.id)}" data-desk-project="${esc(of)}">${kind || ""}#${id}</a>` : m;
    }
    const sid = withNames && sessBy(name);
    return sid ? `${pre}<a href="#" class="dk-ref" data-desk-session="${esc(sid)}">${name}</a>` : m;
  });
  // Tags as they are; text between them changed only outside <a>, <button> and <code>.
  let deep = 0;
  return h.split(/(<[^>]*>)/).map((part) => {
    const tag = /^<(\/?)(a|button|code)\b/i.exec(part);
    if (tag) { deep = Math.max(0, deep + (tag[1] ? -1 : 1)); return part; }
    return part.startsWith("<") || deep ? part : swap(part);
  }).join("");
}
/** A session's own Desk lines (#685: CHECK, IF PICKED, TO LEAD…), drawn as the lead's are, each with its sign. */
const DESK_SESS = /^[-*+ ]*(CHECK|IF PICKED|TO LEAD|USER VERIFY|NOT DONE|DECIDED \(minor\)|ASK ITEM|REPLY ITEM|CHOICE)\**\s*:(.*)$/;
/** A Desk line's kind as its sign and mark name it: "TAKE COPY" → "take-copy", "DECIDED (minor)" → "minor". */
const deskSignOf = (word) => (word === "DECIDED (minor)" ? "minor" : word.toLowerCase().replace(/ /g, "-"));
/** Each kind's sign (option A of #676): a 14px stroke drawing in a small round tile. */
const DESK_SIGNS = {
  route: "M4 12h15M13 6l6 6-6 6", item: "M12 5v14M5 12h14", merge: "M6 4v6a6 6 0 0 0 6 6h6M14 12l4 4-4 4", note: "M4 5h16v11H9l-5 4z",
  minor: "M12 8v8M8 12h8", "to-lead": "M12 19V5M6 11l6-6 6 6", check: "M6 4l14 8-14 8z", done: "M5 12.5l4.5 4.5L19 7",
  "if-picked": "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  designs: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
  title: "M4 20h4L19 9l-4-4L4 16zM13 7l4 4", see: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
  context: "M5 7h14M5 12h14M5 17h9", "user-verify": "M6 4l14 8-14 8z", "not-done": "M7 7l10 10M17 7L7 17",
  crew: "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 19a6 6 0 0 1 12 0M16 5.5a3 3 0 0 1 0 5.5M18 19a6 6 0 0 0-2-4.5",
  "crew-to": "M4 12h15M13 6l6 6-6 6", "crew-stop": "M7 7l10 10M17 7L7 17",
  start: "M7 5l11 7-11 7z", close: "M5 12.5l4.5 4.5L19 7", "looks-right": "M5 12.5l4.5 4.5L19 7", act: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z",
};
/** Kind `kind`'s sign: its tile and drawing (the done ones filled in the accent, desk-lead.css .dk-sg). */
function deskSign(kind) {
  const d = DESK_SIGNS[kind] || DESK_SIGNS.act, w = kind === "done" || kind === "close" || kind === "looks-right" ? 2.6 : kind === "minor" ? 1.8 : 2;
  return `<span class="dk-sg" data-sg="${esc(kind)}" aria-hidden="true"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg></span>`;
}
/** A CHECK line (a session's, deskLineHtml): "How to check Feature #685", its parts (Where, Do, Expect…) in a box under it. */
function deskLineCheck(k) {
  const { inline, p, id, known, ref, ln } = k;
  const at = p[0].startsWith("#") && id(p[0]);
  if (!at) return "";
  const rows = p.slice(1).filter(Boolean).map((s) => { const l = /^([A-Za-z][A-Za-z' ]{1,18}):\s*([\s\S]*)$/.exec(s); return `<div class="dk-opt-r">${l ? `<b>${esc(l[1])}</b> ${inline(l[2])}` : inline(s)}</div>`; });
  return ln(`<span class="mg-v">How to check</span> ${ref(at, known(at))}`, "", rows.length ? `<div class="dk-opt">${rows.join("")}</div>` : "");
}
/** An IF PICKED line (deskLineHtml): "If you pick B", what follows it in a box under it. */
function deskLinePicked(k) {
  const { inline, p, ln } = k;
  const rest = p.slice(1).filter(Boolean);
  return ln(`<span class="mg-v">If you pick</span> <b>${inline(p[0])}</b>`, "", rest.length ? `<div class="dk-opt">${rest.map((s) => `<div class="dk-opt-r">${inline(s)}</div>`).join("")}</div>` : "");
}
/** A TO LEAD, USER VERIFY or NOT DONE line (deskLineHtml): its words after a quiet "To the lead:", "For you to try:",
 *  "Not done:". */
function deskLineSaid(k) {
  const { m, body, inline, ln, ctx } = k;
  // A TO LEAD in the chat of the session that wrote it (#1172): the band saying which lead it reached and how it went.
  const band = m[1] === "TO LEAD" && ctx?.sid && deskToLeadBand(ctx.sid, body, ctx.at);
  if (band) return band;
  const say = { "TO LEAD": "To the lead:", "USER VERIFY": "For you to try:", "NOT DONE": "Not done:" }[m[1]];
  return ln(`<span class="mg-v">${say}</span> <span class="dk-ln-w">${inline(body)}</span>`);
}
/** A lead's CREW, CREW TO or CREW STOP line (#1864, hub/team/members.rs): "Gave crew member ayla-check: its task",
 *  "Told crew member …: words", "Stopped crew member …"; never the raw line. The member itself is under the lead's card. */
function deskLineCrew(k) {
  const { m, inline, p, name, ln, who } = k;
  const member = name(p[0]);
  if (!member) return "";
  const words = p.slice(1).filter((s) => !/^model\s*:/i.test(s)).join(" · ");
  const memberHtml = who(member), wordsHtml = inline(words);
  if (m[1] === "CREW STOP") return ln(`<span class="mg-v">Stopped crew member</span> ${memberHtml}`);
  if (!words) return "";
  return ln(`<span class="mg-v">${m[1] === "CREW TO" ? "Told crew member" : "Gave crew member"}</span> ${memberHtml}<span class="mg-v">:</span> <span class="dk-ln-w">${wordsHtml}</span>`);
}
/** A DECIDED (minor) line (deskLineHtml): "Small call: what", why under it once opened. */
function deskLineMinor(k) {
  const { body, inline, ln } = k;
  const d = /\s+(?:—|–|--)\s+/.exec(body), what = d ? body.slice(0, d.index) : body, why = d ? body.slice(d.index + d[0].length) : "";
  return ln(`<span class="mg-v">Small call:</span> <span class="dk-ln-w">${inline(what)}</span>`, why ? inline(why) : "");
}
/** What deskLineHtml's kinds share: the line's match `m`, its `body` and parts `p`, and the helpers that read and draw
 *  them. */
function deskLineKit(m, body, inline, ctx = null) {
  const p = body.split("|").map((x) => x.trim());
  // A part without its label ("done when:", any case), as parse.rs labelled(); null without it.
  const lab = (s, k) => (s.slice(0, k.length).toLowerCase() === k ? s.slice(k.length).trimStart().replace(/^:/, "").trim() : null);
  const find = (k) => p.slice(1).map((s) => lab(s, k)).find((v) => v !== null) ?? "";
  const id = (s) => (/^#?([a-z0-9]+)/i.exec(s.trim())?.[1] || "").toLowerCase();
  const name = (s) => s.trim().replace(/^@/, "").replace(/^["`*]+|["`*]+$/g, "").trim();
  const arrow = (s) => { const a = /\s*(->|→|=>)\s*/.exec(s); return a ? [s.slice(0, a.index), s.slice(a.index + a[0].length)] : null; };
  const known = (x) => (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, x));
  // An item as "Bug #2", a link that opens it (just "#2" when `bare`); plain until the Desk has it.
  const ref = (x, it = known(x), bare) => {
    const t = bare || !it ? `#${it?.id ?? x}` : deskNum(it);
    return it ? `<button class="mg-id" data-desk-chk-item="${esc(it.id)}">${bare ? "" : deskKindIcon(it)}${esc(t)}</button>` : `<span class="mg-id">${esc(t)}</span>`;
  };
  // Its title under the line, a click opening it.
  const titled = (it, t = it?.title) => (!t ? "" : it ? `<button class="dk-ln-it" data-desk-chk-item="${esc(it.id)}">${esc(t)}</button>` : `<span>${esc(t)}</span>`);
  // The line (messages.css .mg-line, its verbs quiet in .mg-v), and what opens under it as .mg-full (none: a plain
  // line). A click on the line opens it; its item's chip opens the item.
  // Its kind's sign at its left (#685, option A of #676); `box`: what shows under it always (a CHECK's parts).
  const ln = (head, more, box = "") => {
    const key = `${m[1]}:${body}`, open = !!more && deskLnOpen.has(key);
    const row = more ? `<div class="mg-line" role="button" tabindex="0" data-desk-why="${esc(key)}" aria-expanded="${open}"><span class="mg-lh">${head}</span></div>` : `<div class="mg-line"><span class="mg-lh">${head}</span></div>`;
    return `<div class="dk-ln dk-sgl${open ? " open" : ""}">${deskSign(deskSignOf(m[1]))}${row}${box}${open ? deskCut(key, "mg-full", more, more) : ""}</div>`;
  };
  const who = (s) => `<b class="mg-who">${esc(s)}</b>`;
  const dot = (xs) => xs.filter(Boolean).join(" · ");
  const and = (xs) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}`);
  return { m, body, inline, ctx, p, lab, find, id, name, arrow, known, ref, titled, ln, who, dot, and };
}
/** An ITEM line (deskLineHtml): "Added Bug #2: title". */
function deskLineItem(k) {
  const { inline, p, lab, ref, ln } = k;
  const first = p[0].toLowerCase();
  const kind = DESK_KINDS.includes(first) ? first : "";
  const rest = kind ? p.slice(1) : p;
  const title = deskItemTitle(p);
  if (!title) return "";
  deskSaidItem = title;
  // What you'll see (#382); its done when is the session's check, not shown.
  const see = rest.map(deskSeeOf).find((v) => v !== null) || "";
  const it = deskNewlySaid(title);
  const what = it ? ref(it.id, it) : kind ? `a ${kind}` : "";
  return ln(`<span class="mg-v">Added</span> ${what ? `${what}: ` : ""}${inline(title)}`, see ? `You'll see ${inline(see)}` : "");
}
/** An ITEM line's title, from its parts (split at "|"): the first that isn't its kind, you'll see, done when or why. */
function deskItemTitle(p) {
  const rest = DESK_KINDS.includes((p[0] || "").toLowerCase()) ? p.slice(1) : p;
  return rest.find((s) => !/^done when\s*:/i.test(s) && deskSeeOf(s) === null && !/^why\s*:/i.test(s)) || "";
}
/** Reply `text` with each "#new" as the number Cue gave the item it means (#934), so "filed it as Bug #new" reads
 *  "filed it as Bug #933". "Bug #new" is the reply's one bug ITEM, when it has one (#1842); any other #new under an ITEM
 *  line is the ITEM nearest above it (a ROUTE, START or FEATURE line's too, as parse.rs reads it), and above them all
 *  (the short lines, a summary first) the next ITEM not named yet, in order, so "Bug #new and #new" with two filed is
 *  each. Callers fill the whole reply before splitting it at its fold (replyFold): the short lines have no ITEM line.
 *  Left as it is until the Desk has the item, and in a reply with no ITEM line. */
function deskFillNew(text) {
  const t = String(text ?? "");
  if (!/#new\b/i.test(t)) return t;
  const lines = t.split("\n");
  const said = lines.map((l) => {
    const m = /^[-*+ ]*\**ITEM\**\s*:(.*)$/.exec(l.trim());
    if (!m) return null;
    const body = m[1].trim().replace(/^\*\*/, "").trim().replace(/\*+$/, "").trim();
    if (!body || body.startsWith("<")) return null;
    const p = body.split("|").map((x) => x.trim()), kind = (p[0] || "").toLowerCase();
    return { id: deskNewlySaid(deskItemTitle(p))?.id || "", kind: DESK_KINDS.includes(kind) ? kind : "" };
  });
  const items = said.filter(Boolean);
  if (!items.length) return t;
  const named = new Set();
  const ofKind = (w) => { const k = (w || "").toLowerCase(), of = items.filter((x) => x.kind === k); return k && of.length === 1 ? of[0] : null; };
  let above = null;
  return lines.map((l, i) => {
    if (said[i]) { above = said[i]; return l; }
    return l.replace(/(\b([A-Za-z]+)(\**\s+\**))?#new\b/gi, (all, pre, word, gap) => {
      const it = ofKind(word) || above || items.find((x) => !named.has(x)) || items.at(-1);
      named.add(it);
      return it.id ? `${pre || ""}#${it.id}` : all;
    });
  }).join("\n");
}
/** A SEE line (deskLineHtml): "Said what you'll see for Bug #12". */
function deskLineSee(k) {
  const { inline, p, lab, id, known, ref, ln } = k;
  // "SEE: #12 | <what you'll see> | done when: <check>" (#382): "Said what you'll see for Bug #12", the words under it.
  if (!p[0].startsWith("#")) return "";
  const it = known(id(p[0]));
  const see = p.slice(1).map((s) => deskSeeOf(s) ?? (lab(s, "done when") === null ? s : null)).find((v) => v) || "";
  return ln(`<span class="mg-v">Said what you'll see for</span> ${ref(id(p[0]), it)}`, see ? `You'll see ${inline(see)}` : "");
}
/** A ROUTE line (deskLineHtml): "Gave Task #2 to who", or "Task #2 waits on #1". */
function deskLineRoute(k) {
  const { inline, p, find, id, name, arrow, known, ref, titled, ln, who, dot } = k;
  const ht = arrow(p[0]), at = ht && id(ht[0]), to = ht && name(ht[1]);
  if (!at || !to) return "";
  const after = id(find("after")), why = find("why"), crew = name(find("crew"));
  // "#new" is the ITEM just above it, once the Desk has it; "→ new" (or "me") the session Cue started for it, once there is one.
  const it = at === "new" ? deskNewlySaid(deskSaidItem) : known(at);
  const fresh = /^(new|me)$/i.test(to) && it?.holder;
  const to2 = fresh ? who(deskHolderName(it.holder.sid, it.holder.name)) : /^new$/i.test(to) ? "a new session" : who(to);
  const to3 = crew ? `${esc(crew)} on ${to2}'s crew` : to2;
  const what = at === "new" && !it ? "the new item" : ref(at, it);
  const head = after ? `${what} <span class="mg-v">waits on</span> ${ref(after, undefined, true)}` : `<span class="mg-v">Gave</span> ${what} <span class="mg-v">to</span> ${to3}`;
  const title = it?.title || (at === "new" ? deskSaidItem : "");
  return ln(head, dot([titled(it, title), after ? `Then to ${to3}` : "", why ? inline(why) : ""]));
}
/** A DONE line (deskLineHtml): "Bug #2 is done". */
function deskLineDone(k) {
  const { body, id, known, ref, titled, ln, dot, and } = k;
  const ids = body.split(/[, ]/).filter((x) => x.trim().startsWith("#")).map(id).filter(Boolean);
  return ids.length ? ln(`${and(ids.map((x) => ref(x)))} <span class="mg-v">${ids.length > 1 ? "are" : "is"} done</span>`, dot(ids.map((x) => titled(known(x))))) : "";
}
/** A TITLE line (deskLineHtml): "Renamed Bug #2". */
function deskLineTitle(k) {
  const { p, id, known, ref, titled, ln } = k;
  const at = p[0].startsWith("#") && id(p[0]), t = (p[1] || "").replace(/^["`*]+|["`*]+$/g, "").trim();
  return at && t ? ln(`<span class="mg-v">Renamed</span> ${ref(at)}`, titled(known(at), t)) : "";
}
/** A MERGE line (deskLineHtml): "Folded #3 into Bug #2". */
function deskLineMerge(k) {
  const { inline, p, find, id, known, ref, titled, ln, dot } = k;
  // "#320 into #319" (or an arrow), as parse.rs merge: the copy is gone once Cue folds it, so it's its number alone.
  const pr = /^(#\S+)\s+(?:into|->|→|=>)\s+(#\S+)/i.exec(p[0]), from = pr && id(pr[1]), to = pr && id(pr[2]);
  if (!from || !to || from === to) return "";
  const why = find("why");
  return ln(`<span class="mg-v">Folded</span> ${ref(from, undefined, true)} <span class="mg-v">into</span> ${ref(to)}`, dot([titled(known(to)), why ? inline(why) : ""]));
}
/** A NOTE line (deskLineHtml): the family's card, "lead → who NOTE Feature #418", the words under it. */
function deskLineNote(k) {
  const { body, inline, p, id, known, ref, who } = k;
  // "NOTE: #418 | words" (desk/hub/turn/route.rs note): who it went to, as Cue noted it ("note to cue-387"), else who holds it.
  const at = p[0].startsWith("#") && !p[0].includes(" ") && id(p[0]), words = body.slice(body.indexOf("|") + 1).trim();
  if (!body.includes("|")) return "";
  if (!at || !words) return "";
  const it = known(at), d = it && deskOf(it.project);
  const sent = (d?.decisions || []).find((x) => x.item_id === it.id && x.text === words && /^note to /.test(x.why || ""));
  const to = sent ? sent.why.slice(8) : it?.holder ? deskHolderName(it.holder.sid, it.holder.name) : "";
  // The family's card (#501): "cue-lead → cue-481 NOTE Feature #418", the words under it.
  return deskMg({ kind: "note", who: esc(d ? deskLeadName(d) : "The lead"), to: to ? esc(to) : "", tag: "NOTE", id: ref(at, it),
    body: deskCut(`note:${body}`, "mg-t whole", inline(words), words) });
}
/** A DESIGNS line (deskLineHtml): the mocks' link alone. */
function deskLineDesigns(k) {
  const { body } = k;
  // "#135 https://…" (as parse.rs designs): the link alone, under the words, as the item page has it.
  const url = /^#\S+\s.*?(https?:\/\/[^\s>)\]"`*]+)/.exec(body)?.[1]?.replace(/[.,;]+$/, "");
  return url ? `<div class="dk-ln dk-sgl">${deskSign("designs")}<div class="mg-line dk-dsay">${deskDesignsA(url)}</div></div>` : "";
}
/** What the lead's lines that act on an item say (#622; desk/parse.rs unstick, hold, whole_desk): START "Started Bug
 *  #612", the why under it. PAUSE and RESUME without an item are the whole Desk's. */
const DESK_ACTS = { START: "Started", CLOSE: "Closed", "LOOKS RIGHT": "Closed", PARK: "Parked", HOLD: "Parked", UNPARK: "Unparked", DROP: "Dropped",
  PAUSE: "Paused", RESUME: "Resumed", "TAKE COPY": "Took back the copy of", "LAND FIRST": "Put first to land", "COPY FIRST": "Put first for a copy", UNHOLD: "Let go of the hold for" };
/** A START, CLOSE, PARK… line (deskLineHtml): "Started Bug #612", its why (and a CLOSE's commit) under it. */
function deskLineAct(k) {
  const { m, inline, lab, id, known, ref, titled, ln, dot } = k;
  // UNPARK's why may follow a dash ("#12 — why: …", parse.rs dashed); the others have it after a "|", label or not.
  const body = k.body.replace(/^(#\S+)\s+[—–-]\s*/, "$1 | ");
  const p = body.split("|").map((x) => x.trim());
  const verb = DESK_ACTS[m[1]];
  const why = p.slice(1).map((s) => lab(s, "why")).find((v) => v !== null) ?? p.slice(1).find((s) => lab(s, "commit") === null && lab(s, "area") === null && lab(s, "till") === null) ?? "";
  if (!p[0].startsWith("#") && !/^\S+\s*#\S+$/.test(p[0])) {
    // The whole Desk (PAUSE: why: …), or a line Cue won't act on: its words alone, no capitals.
    if (m[1] !== "PAUSE" && m[1] !== "RESUME") return "";
    const w = lab(body, "why") ?? body;
    return ln(`<span class="mg-v">${verb} this Desk</span>`, w ? inline(w) : "");
  }
  const at = p[0].startsWith("#") ? id(p[0]) : "", it = at && known(at);
  // Once Cue did it, its own line says so at its time (desk/page.js deskActRows: "Started #612 now", the why under it):
  // the lead's line isn't drawn twice.
  const acts = (deskOf(it?.project)?.decisions || []).filter((x) => x.act && x.item_id === it?.id);
  if (it && acts.some((x) => (x.why || "").trim() === why.trim())) return MD_DROP;
  const what = at ? ref(at, it) : `<span class="mg-id">${esc(p[0].replace(/\s+/g, ""))}</span>`;
  const area = m[1] === "HOLD" ? p.slice(1).map((s) => lab(s, "area")).find((v) => v !== null) : null;
  const head = area ? `<span class="mg-v">Held</span> ${esc(area)} <span class="mg-v">for</span> ${what}` : `<span class="mg-v">${verb}</span> ${what}`;
  const commit = m[1] === "CLOSE" ? (p.slice(1).map((s) => lab(s, "commit")).find((v) => v !== null) || "").replace(/`/g, "") : "";
  return ln(head, dot([titled(it), commit ? `On main as ${esc(commit.slice(0, 9))}` : "", why ? inline(why) : ""]));
}
/** A SHOW line (deskLineHtml, #1137; parse.rs show): "Looked at Bug #936", "Looked at the whole Desk", "Read the rules:
 *  name". Cue's answer to it is Activity's, so the line is too. "" for one Cue wouldn't act on (no item, desk or rules). */
function deskLineShow(k) {
  const { body, id, known, ref, ln, and } = k;
  const words = body.split(/[\s,|]+/).filter(Boolean), first = (words[0] || "").replace(/[`*.:]/g, "").toLowerCase();
  if (/^(rules|skills?)$/.test(first)) return ln(`<span class="mg-v">Read the rules${words.length > 1 ? ":" : ""}</span> ${esc(words.slice(1).join(" ").replace(/[`*]/g, ""))}`);
  if (first === "desk") return ln(`<span class="mg-v">Looked at the whole Desk</span>`);
  const ids = words.filter((w) => w.startsWith("#")).map(id).filter(Boolean);
  return ids.length ? ln(`<span class="mg-v">Looked at</span> ${and(ids.map((x) => ref(x, known(x))))}`) : "";
}
/** A CONTEXT line (deskLineHtml): "Kept who's context". */
function deskLineContext(k) {
  const { inline, p, find, name, arrow, ln, who } = k;
  const ht = arrow(p[0]), whom = ht && name(ht[0]), what = ht && (ht[1].trim().split(/\s+/)[0] || "").replace(/["`*.]/g, "").toLowerCase();
  if (!whom || !what) return "";
  const why = find("why");
  const said = /^(me|lead)$/i.test(whom) ? "my" : `${who(whom)}'s`;
  const verb = { keep: "Kept", clear: "Cleared", drop: "Dropped", compact: "Compacted" }[what];
  return ln(verb ? `<span class="mg-v">${verb}</span> ${said} <span class="mg-v">context</span>` : `${said === "my" ? "My" : said} <span class="mg-v">context:</span> ${esc(what)}`, why ? inline(why) : "");
}
/** The newest item titled `title` (as the lead's ITEM line said it), or undefined. */
const deskNewlySaid = (title) => (title ? (state.desk?.projects || []).flatMap((d) => d.items).filter((i) => i.title === title).sort((a, b) => (b.created ?? 0) - (a.created ?? 0))[0] : undefined);
/** Cue's message to the lead as the family's card (#501), when it's one of Cue's own (new items, or a DONE it couldn't act on);
 *  null for any other (chat/render.js chatHtml `you`). */
const deskCueNote = (e) => deskNewItems(e) ?? deskDoneNotes(e) ?? deskStopNote(e) ?? deskFromSession(e) ?? deskAskAnswered(e);
/** The lead's own chat (#616): deskCueNote's cards, and any other message Cue wrote it (Away's rules, what you sent
 *  back, the Desk's changes, a reply to its lines: desk/cue_said.js CUE_MSGS) as one short line, folded. */
const deskLeadNote = (e) => deskCueNote(e) ?? deskCueLine(e);
/** Cue's message `e` to the lead as one short line at the left saying what it is: "+ Cue · Desk changes  3m", then
 *  "#528 finished · #535 sent back" (two lines at most in a narrow chat). A click on it opens what matters in it under it (#625, cueFoldHtml: whose words, the item, what's next), as + on a voice message does (the
 *  lead still got all of it); the item's chip opens the item. null for a message that isn't one of Cue's. */
function deskCueLine(e) {
  const c = typeof cueMsgOf === "function" && cueMsgOf(e.text);
  if (!c) return null;
  const key = `lead:${e.at_ms}:cue`, open = openAsks.has(key), full = deskSaid(String(e.text ?? "")).trim();
  const it = c.id ? (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, c.id)) : null;
  const chip = c.id ? ` ${deskMgId(c.id, it?.kind || "", deskNum(it || { id: c.id }))}` : "";
  const what = c.what || c.verb;
  const words = `${esc(what[0].toUpperCase() + what.slice(1))}${c.more ? ` <span class="mg-v">· ${esc(c.more)}</span>` : ""}`;
  const st = e.unsent ? " · not sent" : e.pending ? " · not read yet" : "";
  return `<div class="dk-ln dk-cue${open ? " open" : ""}"><div class="mg-line"><button class="dk-cue-t" data-ask-open="${esc(key)}" aria-expanded="${open}">`
    + `<span class="dk-cue-pm">${open ? "−" : "+"}</span>${cueMark()}<b class="mg-who">Cue</b> <span class="mg-v">· ${esc(c.tag)}${st}</span></button>${chip}`
    + `${c.go ? `<button class="dk-cue-go" data-desk-tab="${esc(c.go[0])}">${esc(c.go[1])} ›</button>` : ""}`
    // A change the lead saved at once (#1258): Undo, till you've undone it.
    // Offered only while Cue still has it (its Desk's `lands_undo`): not once undone, changed since, or Cue restarted.
    + `${c.undo ? (deskLandsUndone.has(c.undo) ? `<span class="mg-v">Undone</span>` : deskLandsUndoDesk(c.undo) ? `<button class="dk-cue-go" data-desk-lands-undo="${esc(c.undo)}">Undo</button>` : "") : ""}`
    + `${e.at_ms ? `<span class="mg-age">${ago(e.at_ms)}</span>` : ""}</div><button class="dk-cue-w" data-ask-open="${esc(key)}" aria-expanded="${open}">${words}</button>`
    + `${open ? cueFoldHtml(c, full, c.mate || "", it?.title || "") : ""}</div>`;
}
/** Cue telling the lead your answer to its ASK (desk/hub/core/desk.rs desk_answered: "Your ASK[ about #12]: question\nThe answer:
 *  …"): not drawn (#427), the question's card above already has your answer beside it. null for any other message.
 *  SHORTCUT: queued (the lead busy when it was sent) it shows as an empty "Queued" row; rare, a lead waits idle on its
 *  ASK. Upgrade: laterOwn skips a hidden note. */
const deskAskAnswered = (e) => (/^Your ASK(?: about #\S+)?: [^\n]*\nThe answer: [^\n]*$/.test(String(e.text || "").replace(/^\s*<desk\b[\s\S]*?<\/desk>\s*/, "").trim()) ? `<i hidden></i>` : null);
/** What Cue told the lead of an item that stopped (desk/hub/stall/stall.rs stop_words: "#224 (title) stopped[, not committed]:
 *  holder ended its turn on it with no DONE…(files)… Its last line: …", then its words for the lead from "Settle it:
 *  ROUTE", not shown) or that it couldn't start a session for (desk/hub/lead/run.rs start_failed), as a card from Cue (#244):
 *  what happened, the item's icon, number and title (a click opens it), its holder and one plain line, its last line, and
 *  the files not committed folded. null for any other message. */
function deskStopNote(e) {
  const text = String(e.text || "").replace(/^\s*<desk\b[\s\S]*?<\/desk>\s*/, "").trim();
  const stop = /^#(\S+) \(([\s\S]*)\) stopped(, not committed)?: ([\s\S]+?) ended its turn on it with no DONE(?:, and its work isn't committed \(([\s\S]*)\), so it isn't in the user's app| and no question for the user)\. Its last line: ([\s\S]*?)\nSettle it: ROUTE #\1 /.exec(text);
  const fail = !stop && /^Cue couldn't start a new session for #(\S+) \(([\s\S]*)\): ([\s\S]*)\. It's still [^;\n]*; ROUTE it to a session, or to new to try again\.$/.exec(text);
  if (!stop && !fail) return null;
  const [, id, said] = stop || fail;
  const it = (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, id));
  const loose = !!stop?.[3], files = loose ? stop[5].split(", ").filter(Boolean) : [];
  const tag = fail ? "COULDN'T START" : loose ? "STOPPED, NOT COMMITTED" : "STOPPED";
  const plain = fail ? `Cue couldn't start a session for it: ${esc(fail[3])}.`
    : `<b class="mg-who">${esc(stop[4])}</b> ended its turn with no DONE${loose ? ", and its work isn't in your app yet." : " and no question for you."}`;
  const last = stop?.[6]?.trim();
  const num = deskNum(it || { id });
  const folded = files.length ? `<details class="dk-mfiles mg-st"><summary>${files.length} file${files.length > 1 ? "s" : ""} not committed</summary><div class="dk-mfl">${files.map(esc).join("<br>")}</div></details>` : "";
  return deskMg({ kind: "stop", attrs: ' data-dk="stopped"', cue: true, who: "Cue", tag, id: deskMgId(id, it?.kind || "", num), age: e.at_ms,
    body: `<div class="mg-t whole">${esc(it?.title || said)}</div><div class="mg-t whole dk-mq">${plain}</div>`
      + (last ? deskCut(`last:${id}:${e.at_ms}`, "mg-full", `Its last line: ${esc(last)}`, `Its last line: ${last}`) : ""),
    foot: `${folded}<span class="mg-acts"><button class="mg-btn" data-desk-chk-item="${esc(id)}">Open #${esc(id)}</button></span>` });
}
/** A session's words for the lead (#474: its TO LEAD: line, desk/hub/turn/heard.rs to_lead_said: "From <name> on #<id> (title):\n
 *  <words>\nAnswer it with NOTE: …", or "From <name>:\n<words>\nIt holds no item here…" when it's on none) as a card:
 *  who it's from, the item it's about (a click opens it), its words. Cue's last line, for the lead, isn't shown. A
 *  message that joined several (Cue keeps what comes while the lead is busy, one message when its turn ends): a card
 *  each. In a message that holds your words too (#812), these cards are Activity's; your words stay in the chat
 *  (deskRelaySplit). null for any other message. */
function deskFromSession(e) {
  const split = deskRelaySplit(e.text);
  if (!split) return null;
  return split.relays.map(({ who, id, said, words }, k) => {
    const it = id ? (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, id)) : null;
    return deskMg({ kind: "from", who: esc(who), tag: "TO LEAD", id: id ? deskMgId(id, it?.kind || "", deskNum(it || { id })) : "", age: e.at_ms,
      body: `${id ? `<div class="mg-t whole">${esc(it?.title || said)}</div>` : ""}${deskCut(`from:${e.at_ms}${k ? `:${k}` : ""}`, "mg-t whole", esc(words).replace(/\n/g, "<br>"), words)}` });
  }).join("");
}
/** A session's words for the lead as Cue sent them (to_lead_said), each between blank lines: one or more of them. */
const DESK_RELAY = /(^|\n\n)From ([^\n]+?)(?: on #(\S+) \(([^\n]*)\))?:\n([\s\S]+?)\n(?:Answer it with NOTE: #\S+ \| <your words>\.|It holds no item here, so a NOTE can't reach it\.)(?=\n\n|$)/g;
/** Message `text` to the lead taken apart (#812): the sessions' words Cue passed on in it ({ who, id, said: the item's
 *  title then, words }), and `yours`, whatever else it holds: your words, when you wrote while the lead was busy and
 *  Cue sent them in one message with a session's. null when it passes on none. */
function deskRelaySplit(text) {
  const t = deskSaid(String(text ?? "")).trim();
  const relays = [...t.matchAll(DESK_RELAY)].map(([, , who, id, said, words]) => ({ who, id, said, words: words.trim() }));
  if (!relays.length) return null;
  return { relays, yours: t.replace(DESK_RELAY, "$1").replace(/\n{3,}/g, "\n\n").trim() };
}
/** What Cue told the lead of a DONE it couldn't act on (desk/hub/core/desk.rs lead_done: "#69 not closed: it's done already",
 *  a line each, then its words for the lead, not shown, ending "Don't say DONE for these again." as older notes did):
 *  one card from Cue (NOT CLOSED), a line an item: "[task] Task #69 title · why", its number opening it. null for any
 *  other message. */
function deskDoneNotes(e) {
  const lines = String(e.text || "").split("\n").map((l) => l.trim()).filter(Boolean);
  if (lines.length < 2 || !/Don't say DONE for these again\.$/.test(lines[lines.length - 1])) return null;
  const notes = lines.slice(0, -1).map((l) => /^#([^\s:]+) not closed: (.*)$/.exec(l));
  if (notes.some((m) => !m)) return null;
  const known = (x) => (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, x));
  return deskMg({ kind: "done", cue: true, who: "Cue", tag: "NOT CLOSED", age: e.at_ms, body: notes.map(([, id, why]) => {
    const it = known(id);
    const head = it ? `${deskMgId(it.id, it.kind, deskNum(it))} ${esc(it.title)}` : `<span class="mg-id">#${esc(id)}</span>`;
    return `<div class="mg-line"><span class="mg-lh">${head} <span class="mg-v">· ${esc(why)}</span></span></div>`;
  }).join("") });
}
/** `part` without its "you'll see:" label (or "you will see:", "see:"), as parse.rs see_of(); null without it. */
function deskSeeOf(part) {
  const m = /^(?:you['’]ll see|you will see|see)\s*:(.*)$/i.exec(String(part).trim());
  return m ? m[1].trim() : null;
}
/** What Cue told the lead of new items (desk/mod.rs new_items_words: "New item #72 (bug): title | done when: … |
 *  pictures: `a.png` | from x", a line each, then one line of words for the lead, none of it shown: sometimes "If one
 *  of yours holds two separate problems, SPLIT it first…", always "Route it now…" or "Route each now…", sometimes "Say
 *  what one without a kind is…". Cue never sends new items without the Route words, so they mark the message) as one
 *  card (NEW ITEMS), a line an item: its kind's icon, number and title, a muted line under them (you'll see, who it's
 *  from), then its pictures as thumbnails; a click on the item opens it. null for any other message (chat/render.js chatHtml
 *  `you`). */
function deskNewItems(e) {
  const lines = String(e.text || "").split("\n").map((l) => l.trim()).filter(Boolean);
  const NEW = /^New item #([^\s:(]+)(?: \((bug|feature|task)\))?: (.*)$/;
  const n = lines.findIndex((l) => !NEW.test(l));
  // Cue's own: New item lines first, then its words for the lead, which always ask for a ROUTE.
  if (n < 1 || !lines.slice(n).some((l) => /\bRoute (it|each) now:/.test(l)) || lines.slice(n).some((l) => NEW.test(l))) return null;
  const known = (x) => (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, x));
  return deskMg({ kind: "new", who: "You", tag: "NEW ITEMS", age: e.at_ms, body: lines.slice(0, n).map((l) => deskNewCard(NEW.exec(l), known)).join("") });
}
/** One new item in the NEW ITEMS card (deskNewItems, #501): "[icon] Feature #72 title" as one line, then the words it was
 *  added with, plain and lighter (once the lead gave it a shorter title), a quiet
 *  line (what you'll see, who it's from: not its done when, the session's check, #382), and its pictures as a small row. */
function deskNewCard([, id, said = "", rest], known) {
  const p = rest.split(" | "), it = known(id), kind = it?.kind || said;
  // The line holds the title it was added with; the item may have a shorter one since (TITLE:), its words kept.
  const title = it?.title || p[0], words = it?.words || (p[0] !== title ? p[0] : "");
  let pics = [];
  const sub = p.slice(1).flatMap((x) => {
    const see = /^you'll see: (.*)$/.exec(x), pc = /^pictures: (.*)$/.exec(x);
    if (pc) { pics = [...pc[1].matchAll(/`([^`]+)`/g)].map((m) => m[1]); return []; }
    // Its ABOUT (#2088) is on its chat's top, not this quiet line.
    if (/^about: /.test(x)) return [];
    // Its done when is the session's check (#382): not on the card.
    if (/^done when: /.test(x)) return [];
    return [see ? `you'll see ${esc(see[1])}` : esc(x)];
  });
  return `<div class="dk-ni" role="button" tabindex="0" data-desk-chk-item="${esc(id)}"><div class="mg-line"><span class="mg-lh"><span class="mg-id">${deskKindIcon(kind)}${esc(deskNum({ id, kind }))}</span> <span class="dk-ni-t">${esc(title)}</span></span></div>`
    + `${words ? deskCut(`nc:${id}`, "dk-ni-w", esc(words), words) : ""}`
    + `${sub.length ? `<div class="dk-ni-s">${sub.join(" · ")}</div>` : ""}${thumbs(pics)}</div>`;
}
