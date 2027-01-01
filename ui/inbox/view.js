// Cue UI inbox — the Inbox as drawn: its rows on the left (one list, unread in bold, Clear all at its head and the Archive a
// click away under it, #1673), the open one on the
// right. A loop's summary with its run's facts, an ask with its buttons, a message with a box to reply. What it holds
// and what you do to it: inbox/core.js.

const INB_SVG = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">`;
const INB_LOOP_IC = `${INB_SVG}<path d="m17 2 4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/></svg>`;
const INB_ASK_IC = `${INB_SVG}<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>`;
const INB_MSG_IC = `${INB_SVG}<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>`;
/** A row's icon: a lock for anything that asks, in the ask's colour while it still waits. */
const inbIconHtml = (row) => `<span class="inb-ic${row.kind === "perm" || row.kind === "dec" || row.kind === "q" ? " ask" : ""}">${row.kind === "loop" ? INB_LOOP_IC : row.kind === "msg" ? INB_MSG_IC : row.kind === "q" || inbPassedRec(row.rec) ? INB_Q_IC : INB_ASK_IC}</span>`;

/** Whether a row is still in the Inbox (not archived): it can be marked unread or read there. */
const inbInList = (row) => !row.rec?.done_ms;
/** A row's ⋯ and its menu while open: Mark as unread or read, and Done for what Done puts away. */
function inbMoreHtml(row) {
  const open = inbMore === row.key;
  const markHtml = row.unread ? `<button role="menuitem" data-inb-read="${esc(row.key)}">Mark as read</button>` : `<button role="menuitem" data-inb-unread="${esc(row.key)}">Mark as unread</button>`;
  // An archived one: Restore brings it back into the Inbox (not a question you dismissed: it was answered as passed).
  // A question waiting on you: Dismiss (#1944), which tells whoever asked; Archive for any other record.
  const putAwayHtml = row.kind === "q" ? `<button role="menuitem" data-inb-dismiss="${esc(row.key)}">Dismiss</button>` : row.rec ? `<button role="menuitem" data-inb-done="${esc(row.rec.id)}">Archive</button>` : "";
  const itemsHtml = !inbInList(row) ? (inbPassedRec(row.rec) ? "" : `<button role="menuitem" data-inb-restore="${esc(row.rec.id)}">Restore</button>`)
    : `${markHtml}${putAwayHtml}`;
  if (!itemsHtml) return "";
  return `<span class="more-wrap inb-more"><button class="inb-mb" data-inb-more="${esc(row.key)}" aria-label="More" aria-haspopup="menu" aria-expanded="${open ? "true" : "false"}">⋯</button>${open ? `<div class="more-menu inb-menu" role="menu">${itemsHtml}</div>` : ""}</span>`;
}
/** A row of the list: bold with a dot while unread, plain once read. */
function inbRowHtml(row) {
  const un = row.unread && inbInList(row);
  return `<div class="inb-row${row.key === inbSel ? " on" : ""}${un ? " un" : ""}"><button class="inb-it${row.key === inbSel ? " on" : ""}" data-inb-row="${esc(row.key)}" data-inb-kind="${esc(row.kind)}" data-inb-unread-row="${un ? "1" : "0"}">${inbIconHtml(row)}<span class="inb-itb">
    <span class="inb-l1">${un ? `<i class="inb-un" aria-label="Unread"></i>` : ""}<span class="inb-t1">${esc(row.title)}</span><span class="inb-tm">${esc(inbWhen(row.at))}</span></span>
    <span class="inb-t2">${esc(row.sub)}</span></span></button>${inbMoreHtml(row)}</div>`;
}
/** The reader's head: the row's icon and title, Mark as unread while it's in the Inbox, its buttons, and a line under it. */
const inbHeadHtml = (row, btnsHtml, meta) => `<div class="inb-rh">${inbIconHtml(row)}<span class="inb-rt">${esc(row.title)}</span><span class="grow"></span>${inbInList(row) ? `<button class="btn" data-inb-unread="${esc(row.key)}">Mark as unread</button>` : ""}${btnsHtml}</div><div class="inb-meta inb-rm">${esc([...meta, inbArchivedWords(row.rec)].filter(Boolean).join(" · "))}</div>`;
/** The reader's last line: what the button does, and the row that opens next. */
function inbFootHtml(row, fresh, words) {
  const at = fresh.findIndex((x) => x.key === row.key), next = at < 0 ? null : fresh[at + 1] || (at > 0 ? fresh[at - 1] : null);
  return `<div class="inb-meta inb-next"><span>${esc(words)}</span><span class="grow"></span>${next ? `<button class="inb-nx" data-inb-row="${esc(next.key)}">Next: ${esc(next.title)} ›</button>` : ""}</div>`;
}
/** The box that replies to session `sid`: a session's chat box, as its chat has it (its session closed or parked:
 *  Resume & send). None when Cue has no such session any more. */
function inbBoxHtml(sid, placeholder) {
  if (!sid) return "";
  const s = sessionOf(sid);
  // A session's chat box, the one every chat draws (chat/compose.js chatSendBox): its quick phrases, pictures, the mic,
  // "/" and Send at; Send goes to the session as its box on the Desk sends. Drawn as one line under a hairline, no frame
  // (#1531 option B, styles/inbox.css .inb-line); it grows as you type.
  const chatBoxHtml = s ? chatSendBox({ key: deskBoxKey({ sid }), send: "desk", placeholder, rows: 1 }) : "";
  if (s) return `<div class="foot inb-line">${chatBoxHtml}</div>`;
  return parkedOf(sid) || closedOf(sid) || lpvWaking.has(sid) ? lpvWakeBox(sid) : "";
}
/** Archive on a record in the Inbox; Restore on one archived. */
const inbDoneHtml = (rec) => (rec.done_ms ? `<button class="btn primary" data-inb-restore="${esc(rec.id)}">Restore</button>` : `<button class="btn primary" data-inb-done="${esc(rec.id)}">Archive</button>`);
/** When a record was archived, for its reader's line: by you, or by itself after three days. */
const inbArchivedWords = (rec) => (!rec?.done_ms ? "" : rec.auto_archived ? "archived by itself after 3 days" : `archived ${inbWhen(rec.done_ms)}`);
/** Words of a message as paragraphs, each link and path in them one to open (core/md.js linkify, #2149), each item
 *  number a link to the item on the Desk it's on now and each session's name a link to its chat, as in the lead's chat
 *  (desk/lead_lines.js deskRefs, #1730). Links first: deskRefs leaves what's inside a link alone. */
const inbParaHtml = (p) => { const linkedHtml = linkify(esc(p)); return typeof deskRefs === "function" ? deskRefs(linkedHtml) : linkedHtml; };
const inbTextHtml = (t) => String(t || "").split(/\n{2,}/).map((p) => p.trim()).filter(Boolean).map((p) => `<p>${inbParaHtml(p)}</p>`).join("");
/** A round's last words as a list: one line each, its own bullets left off. */
function inbDidHtml(said) {
  const lines = String(said || "").split("\n").map((l) => l.replace(/^\s*(?:[-*•]|\d+[.)])\s+/, "").trim()).filter(Boolean);
  return lines.length ? `<ul>${lines.map((l) => `<li>${esc(l)}</li>`).join("")}</ul>` : "";
}
/** One of a run's facts: `words` plain, in `cls` when it's a verdict. */
const inbFactHtml = (k, words, cls = "") => `<div class="inb-fact"><div class="inb-fk">${esc(k)}</div><div class="inb-fv"><span class="${esc(cls)}">${esc(words)}</span></div></div>`;

/** A loop's summary: its run's facts, what it did, what it decided on its own; with its run gone, its own words. */
function inbLoopHtml(row, fresh) {
  const { rec, r } = row;
  const openHtml = r ? `<button class="btn" data-inb-loop="${esc(r.id)}">Open loop</button>` : "";
  const stopped = r ? r.status === "stopped" : / stopped$/.test(rec.title || "");
  const headHtml = inbHeadHtml(row, `${openHtml}${inbDoneHtml(rec)}`, ["Loop", `${stopped ? "stopped" : "finished"} ${inbWhen(rec.at_ms)}`, r?.clock_ms ? `ran ${lpDur(r.clock_ms)}` : "", r?.project ? projLabel(r.project) : ""]);
  let bodyHtml = `<div class="inb-msg">${inbTextHtml(rec.body)}</div>`;
  if (r) {
    const last = inbLastRound(r), files = (r.changes?.files || []).length, own = inbOwnCalls(r);
    const said = [...(r.rounds || [])].reverse().find((x) => x.said)?.said || "";
    const didHtml = inbDidHtml(said) || inbTextHtml(rec.body);
    const checkHtml = !r.check_cmd ? inbFactHtml("CHECK", "None") : last.pass ? inbFactHtml("CHECK", "Passes", "inb-ok") : last.pass === false ? inbFactHtml("CHECK", "Fails", "inb-bad") : inbFactHtml("CHECK", "Not run");
    bodyHtml = `<div class="inb-facts">${checkHtml}${inbFactHtml("ROUNDS", String(r.round || 0))}${inbFactHtml("SPEND", [lpUsd(lpSpent(r)), "of", lpUsd(r.spend_usd || LP_SPEND)].join(" "))}${inbFactHtml("CHANGED", [lpPlural(files, "file"), r.status === "committed" || r.commit ? "committed" : "not committed"].join(" · "))}</div>
      ${r.status === "stopped" && r.why ? `<div class="inb-msg"><p class="inb-h">WHY IT STOPPED</p><p>${esc(r.why)}</p></div>` : ""}
      ${didHtml ? `<div class="inb-msg"><p class="inb-h">WHAT IT DID</p>${didHtml}</div>` : ""}
      ${own.length ? `<div><p class="inb-h">DECIDED ON ITS OWN · ${esc(String(own.length))}</p><div class="inb-decs">${own.map((d) => `<div class="inb-dec"><b>${esc(d.text)}</b>${d.why ? `<div class="inb-meta">${esc(d.why)}</div>` : ""}</div>`).join("")}</div></div>` : ""}`;
  }
  return `${headHtml}<div class="inb-body">${bodyHtml}</div><div class="inb-rf">${inbBoxHtml(rec.session_id || r?.session_id, "Reply to this loop…")}${rec.done_ms ? "" : inbFootHtml(row, fresh, "Archive puts it away and opens the next one")}</div>`;
}
const INB_FILE_IC = `${INB_SVG}<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/></svg>`;
/** The files a message came with: pictures and charts shown (click one for full size), the rest as a file to open
 *  (a page in the browser, anything else in its app), and one Cue couldn't keep said so. */
function inbFilesHtml(rec) {
  const files = rec.attachments || [];
  if (!files.length) return "";
  const shown = inbShown(rec);
  const picsHtml = shown.map((f, n) => {
    const src = inbImg(f.path);
    const innerHtml = src ? `<img src="${esc(src)}" alt="${esc(f.name)}"/>` : `<span class="inb-meta">${src === false ? "Couldn't show it" : "Loading…"}</span>`;
    return `<figure class="inb-pic"><button class="inb-pic-b" data-inb-full="${esc(rec.id + ":" + n)}"${src ? "" : " disabled"}>${innerHtml}</button><figcaption class="inb-meta">${esc(f.name)}</figcaption></figure>`;
  }).join("");
  const others = files.filter((f) => !shown.includes(f));
  const othersHtml = others.map((f) => f.path
    ? `<div class="inb-file"><span class="inb-ic">${INB_FILE_IC}</span><span class="inb-fn">${esc(f.name)}</span><span class="inb-meta">${esc(fmtBytes(f.size || 0))}</span><span class="grow"></span><button class="btn" data-inb-file="${esc(f.path)}">${f.kind === "html" ? "Open in browser" : "Open"}</button></div>`
    : `<div class="inb-file gone"><span class="inb-ic">${INB_FILE_IC}</span><span class="inb-fn">${esc(f.name)}</span><span class="inb-meta">Couldn't be read when it was sent</span></div>`).join("");
  return `<div class="inb-files"><p class="inb-h">${esc(lpPlural(files.length, "file").toUpperCase())}</p>${picsHtml ? `<div class="inb-pics">${picsHtml}</div>` : ""}${othersHtml}</div>`;
}
/** What the same sender said about the same thing before, folded into this message (#1674), newest first. */
function inbEarlierHtml(rec) {
  const earlier = [...(rec.earlier || [])].reverse();
  if (!earlier.length) return "";
  const itemsHtml = earlier.map((e) => `<li class="inb-ear"><span class="inb-ear-t">${esc(e.title)}</span><span class="inb-tm">${esc(inbWhen(e.at_ms))}</span>${e.body ? `<span class="inb-ear-b">${esc(firstLine(e.body))}</span>` : ""}</li>`).join("");
  return `<div class="inb-msg inb-earlier"><p class="inb-h">SAID BEFORE</p><ul>${itemsHtml}</ul></div>`;
}
/** A message you asked for: its words and files, and a box to reply to who sent it. */
function inbMsgHtml(row, fresh) {
  const { rec } = row;
  const lead = inbFromLead(rec), d = lead ? deskForSession(rec.session_id) : null;
  const who = lead ? (d ? deskName(d) : "") : rec.session_id && recordOf(rec.session_id) ? nameOf(rec.session_id, "") : "";
  // The Desk lead's: answered in its Desk's chat, which Open Desk chat opens (its own box sends as the Desk does).
  const openHtml = lead && d ? `<button class="btn" data-inb-chat="${esc(rec.session_id)}">Open Desk chat</button>` : "";
  const cue = inbFromCue(rec), from = lead ? "From the Desk lead" : cue ? "From Cue" : "You asked it to send this";
  return `${inbHeadHtml(row, `${openHtml}${inbDoneHtml(rec)}`, [lead ? "Desk lead" : cue ? "Cue" : "Message", inbWhen(rec.at_ms), who])}
    <div class="inb-body"><div class="inb-meta inb-asked">${esc(from)}</div>${inbLeadAboutHtml(rec)}<div class="inb-msg">${inbTextHtml(rec.body)}</div>${inbFilesHtml(rec)}${inbEarlierHtml(rec)}</div>
    <div class="inb-rf">${lead || cue ? "" : inbBoxHtml(rec.session_id, "Reply…")}${rec.done_ms ? "" : inbFootHtml(row, fresh, "Archive puts it away and opens the next one")}</div>`;
}
/** An ask already answered, kept in the Archive: what it was and what you said. */
function inbPastAskHtml(row) {
  const { rec } = row;
  // A question you dismissed (#1944): what it asked, in plain words; it stays in the Archive.
  const passed = inbPassedRec(rec), askedHtml = passed ? `<div class="inb-msg"><p class="inb-h">IT ASKED</p>${inbTextHtml(rec.body)}</div>` : `<div class="inb-cmd lp-mono">${esc(rec.body)}</div>`;
  return `${inbHeadHtml(row, passed ? "" : inbDoneHtml(rec), [passed ? "Question" : "Permission", inbWhen(rec.at_ms), rec.said])}<div class="inb-body">${rec.said ? `<div class="inb-msg"><p class="inb-h">YOU SAID</p><p>${esc(rec.said)}</p></div>` : ""}${rec.body ? askedHtml : ""}</div><div class="inb-rf"></div>`;
}
/** The ask's card: what it asks, the request itself, the buttons. */
const inbAskCardHtml = (q, whatHtml, btnsHtml) => `<div class="inb-ask"><div class="inb-q">${esc(q)}</div>${whatHtml}<div class="inb-acts">${btnsHtml}</div></div>`;
/** A permission from any session (a Desk's too): the Board's or the Desk's own card, answered with its own buttons (Allow, Deny, and
 *  Allow for this session when the agent offers it), so both places clear together. */
function inbPermHtml(row, fresh) {
  const { it } = row, s = sessionOf(it.session_id), said = inbLastWords(it.session_id, it.created_ms);
  const forSession = (it.suggestions || []).findIndex((x) => x.destination === "session" || /this session/i.test(x.title || ""));
  const reqHtml = requestBody(it);
  const btnsHtml = `<button class="btn primary" data-act="allow" data-id="${esc(it.id)}">Allow</button>${forSession >= 0 ? `<button class="btn" data-always="${esc(String(forSession))}" data-id="${esc(it.id)}">Allow for this session</button>` : ""}<button class="btn deny" data-act="deny" data-id="${esc(it.id)}">Deny</button>`;
  const d = inbOnDesk(it.session_id) ? deskForSession(it.session_id) : null;
  return `${inbHeadHtml(row, `<button class="btn" data-inb-chat="${esc(it.session_id)}" data-id="${esc(it.id)}">${d ? "Open on the Desk" : "Open its chat"}</button>`, [d ? "Desk session" : "Session on no Desk", d ? deskName(d) : "", `asked ${ago(it.created_ms)} ago`, s?.cwd ? shortPath(s.cwd) : it.project ? projLabel(it.project) : ""])}
    <div class="inb-body">${inbAboutHtml(inbSessItem(it.session_id))}${said ? `<div class="inb-msg"><p class="inb-h">WHAT IT SAID BEFORE ASKING</p>${inbTextHtml(said)}</div>` : ""}
    ${inbAskCardHtml(tool(it) === "bash" ? "Run this command?" : "Allow this?", `<div class="inb-req">${reqHtml}</div>`, btnsHtml)}</div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Answering opens the next one")}</div>`;
}
/** A loop's step that can't be undone: its decision, answered as its own page answers it (loops/core.js lpDecide). */
function inbDecHtml(row, fresh) {
  const { r, d } = row;
  const decideHtml = (act, label, cls) => `<button class="btn ${esc(cls)}" data-inb-decide="${esc(act)}" data-inb-run="${esc(r.id)}" data-inb-did="${esc(d.id)}">${esc(label)}</button>`;
  const btnsHtml = `${decideHtml("approve", "Approve", "primary")}${decideHtml("stop", "Stop", "deny")}<span class="grow"></span><span class="inb-meta">To change what it does, open the loop</span>`;
  return `${inbHeadHtml(row, `<button class="btn" data-inb-loop="${esc(r.id)}">Open loop</button>`, ["Loop", ["round", r.round, "of", r.max_rounds].join(" "), d.at_ms ? `asked ${ago(d.at_ms)} ago` : "", r.project ? projLabel(r.project) : ""])}
    <div class="inb-body">${d.why ? `<div class="inb-msg"><p class="inb-h">WHAT IT SAID BEFORE ASKING</p><p>${esc(d.why)}</p></div>` : ""}
    ${inbAskCardHtml("It wants to do this, and waits for you first", `<div class="inb-cmd${d.does ? " lp-mono" : ""}">${esc(d.does || d.text)}</div>${d.cue || d.kind_why ? `<div class="inb-meta">Can't be undone: ${esc(d.cue || d.kind_why)}</div>` : ""}`, btnsHtml)}</div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Answering opens the next one")}</div>`;
}
/** Nothing new, and nothing open. */
const inbEmptyHtml = () => `<div class="inb-empty"><div class="inb-e1">Nothing new</div><div class="inb-meta">Only what's stuck until you act lands here: a question, a permission or a step that can't be undone, a loop that stopped or left you something to do, and what only you can do for a session or a machine.</div><div class="inb-meta">Each leaves by itself once it's settled. News stays where it is (the Board, the Desk, Loops), unless you asked to be told: that comes once, and leaves after you've read it.</div></div>`;

/** The list's head: INBOX and its count with Clear all, or (the Archive open) ARCHIVE and its count with ‹ Inbox. */
function inbListHeadHtml(fresh, earlier) {
  if (inbArchiveOn) return `<div class="inb-sh"><div class="inb-sect">ARCHIVE · ${esc(String(earlier.length))}</div><button class="inb-sb" data-inb-archive="0">‹ Inbox</button></div>`;
  const clearHtml = inbClearable(fresh).length ? `<button class="inb-sb" data-inb-clear="1">Clear all</button>` : "";
  return `<div class="inb-sh"><div class="inb-sect">INBOX · ${esc(String(fresh.length))}</div>${clearHtml}</div>`;
}

/** The Inbox. */
function inboxView() {
  const { fresh, earlier } = inbRows();
  inbSettle(fresh, earlier);
  const open = [...fresh, ...earlier].find((x) => x.key === inbSel) || null;
  const unread = fresh.filter((x) => x.unread).length;
  // Nothing open with messages in the list: say so, and how many are unread; what lands here only when it's empty.
  const pickHtml = `<div class="inb-empty"><div class="inb-e1">${unread ? `${esc(String(unread))} unread` : "Nothing unread"}</div><div class="inb-meta">Pick one on the left to read it. Archive puts it away; what's settled leaves by itself.</div></div>`;
  const archHtml = `<div class="inb-empty"><div class="inb-e1">Archive</div><div class="inb-meta">What you archived, and what archived itself after three days. Pick one to read it; Restore brings it back into the Inbox.</div></div>`;
  const readerHtml = !open ? (inbArchiveOn ? archHtml : fresh.length ? pickHtml : inbEmptyHtml())
    : open.kind === "q" ? inbQHtml(open, fresh)
    : open.kind === "perm" ? inbPermHtml(open, fresh)
    : open.kind === "dec" ? inbDecHtml(open, fresh)
    : open.kind === "loop" ? inbLoopHtml(open, fresh)
    : open.kind === "msg" ? inbMsgHtml(open, fresh)
    : inbPastAskHtml(open);
  const rows = inbArchiveOn ? earlier : fresh;
  const noneHtml = `<div class="inb-meta inb-none">${inbArchiveOn ? "Nothing archived." : "Nothing new."}</div>`;
  const footHtml = !inbArchiveOn && earlier.length ? `<button class="inb-fold" data-inb-archive="1">Archive · ${esc(String(earlier.length))} ›</button>` : "";
  return `<div class="inb" data-inbox="1"><div class="inb-pane">
    <div class="inb-list" data-inb-list="${inbArchiveOn ? "archive" : "inbox"}">${inbListHeadHtml(fresh, earlier)}${rows.length ? rows.map(inbRowHtml).join("") : noneHtml}
      <span class="grow"></span>${footHtml}</div>
    <div class="inb-rd" data-inb-open="${esc(open?.key || "")}">${readerHtml}</div>
  </div></div>`;
}
