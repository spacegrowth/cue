// Cue UI desk — the chat card and its pages: Decisions, the lead's chat, a session's chat, one page pattern (deskPage) and its panel, an item page's parts (done when, mocks, checks, its ask, buttons, build log).
// Split from desk.js, which keeps the Desk's state and item basics; loaded after it (index.html, mini.html).
// ---------- the chat card: the lead's chat, Decisions, or what's open ----------

/** Decisions or steps as one quiet table: who | what | why (muted) | when | Undo (a small icon, shown on hover). The
 *  same line said again in a row is one row marked "×N" (its latest time and Undo). `about`: more for the muted line
 *  (the item a lead's decision was on). */
function deskLog(list, about = null) {
  const rows = [];
  for (const c of list) {
    const last = rows[rows.length - 1];
    if (last && last.c.text === c.text && (last.c.why || "") === (c.why || "") && last.c.call === c.call) { last.n++; if (deskMs(c.at) >= deskMs(last.c.at)) last.c = c; }
    else rows.push({ c, n: 1 });
  }
  return `<div class="dk-log">${rows.map(({ c, n }) => {
    const on = deskLogOpen.has(c.id), what = about?.(c) || "";
    return `<div class="dk-lr ${c.call ? "dk-dec" : "dk-step"}${on ? " open" : ""}" data-desk-log-row="${esc(c.id)}"><span class="dk-lby">${esc(c.by || "")}</span>`
      + `<span class="dk-d">${esc(c.text)}${n > 1 ? ` <span class="dk-x">×${n}</span>` : ""}${what ? ` <span class="dk-la">· ${what}</span>` : ""}</span>`
      + `<span class="dk-w">${c.why ? esc(c.why) : ""}</span><span class="dk-age">${ago(deskMs(c.at))} ago</span><span class="dk-lu">${deskTickBox(c)}${deskUndoLink(c)}</span></div>`;
  }).join("")}</div>`;
}
/** Rows of a Decisions or Steps table shown in full (a click on a row; long ones are cut at two lines). */
const deskLogOpen = new Set();
const DESK_UNDO_ICON = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/></svg>`;
/** Decisions you ticked to go back on together (their ids), whichever list they were ticked in. */
const deskTicked = new Set();
/** The lists showing housekeeping calls too (their keys): "show all" pressed there. */
const deskShowAll = new Set();
/** The list whose "Go back on these" box is open (its key), else null. */
let deskGoBackOpen = null;
const DESK_TICK_ICON = `<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5 10 17.5 19 7"/></svg>`;
/** A checkbox at a call's row end, to go back on it with others: only on a call that can still be undone. */
const deskTickBox = (c) => {
  if (!c.call || c.undo !== "can" || c.crew) return "";
  const on = deskTicked.has(c.id);
  return `<button class="dk-tick${on ? " on" : ""}" role="checkbox" aria-checked="${on}" aria-label="Go back on this" data-desk-tick="${esc(c.id)}">${on ? DESK_TICK_ICON : ""}</button>`;
};
/** Calls `list` drawn by `render` (deskLog or deskDecList) as a Decisions list `key`: key calls only (what gets built,
 *  how it looks or behaves, what's dropped), the housekeeping ones (DECIDED (minor): folders, routing, ordering,
 *  copies) behind a small "Show all"; and once some are ticked, "Go back on these", which asks for your new answer
 *  and sends each back to whoever decided it. `empty`: what shows with no calls at all. */
function deskCallsBox(list, key, render, empty) {
  if (!list.length) return empty;
  const all = deskShowAll.has(key), minor = list.filter((c) => c.minor).length;
  const shown = all ? list : list.filter((c) => !c.minor);
  const ticked = list.filter((c) => deskTicked.has(c.id) && c.undo === "can").length;
  const more = minor ? `<button class="dk-showall" data-desk-show-all="${esc(key)}">${all ? "Key decisions only" : `Show all · ${minor} more`}</button>` : "";
  const none = shown.length ? render(shown) : `<p class="dk-note">No key decisions yet.</p>`;
  return none + more + (ticked ? deskGoBackHtml(key, ticked) : "");
}
/** Under a Decisions list with `n` ticked: "Go back on these (n)", or, pressed, the box for your new answer. */
function deskGoBackHtml(key, n) {
  if (deskGoBackOpen !== key) return `<div class="dk-gb"><span class="dk-gb-n">${n} ticked</span><span class="grow"></span><button class="btn small" data-desk-go-back="clear">Clear</button><button class="btn primary small" data-desk-go-back="${esc(key)}">Go back on ${n === 1 ? "this" : `these (${n})`}</button></div>`;
  const label = "What should happen instead?";
  return boxHtml({ key: "goback", rows: 2, label, placeholder: "Your answer goes to each one with its decision", head: { label, cancel: 'data-desk-go-back="cancel"' }, sbClass: "dk-gb-box", drop: false, chips: false, mic: false, attach: false, send: { attrs: 'data-desk-go-back="send"' } });
}
/** Go back on every ticked call: each goes to whoever decided it, with your answer. */
async function deskGoBackSend() {
  const answer = draft("goback").text.trim();
  if (!answer) { toast("Say what should happen instead first", 4000); return document.querySelector('textarea[data-text="goback"]')?.focus(); }
  let sent = 0;
  for (const id of [...deskTicked]) {
    try { await invoke("desk_undo", { decisionId: id, answer }); deskTicked.delete(id); sent++; }
    catch (e) { toast(String(e), 5000); }
  }
  if (!deskTicked.size) { deskGoBackOpen = null; delete drafts.goback; saveDrafts(); }
  if (sent) toast(sent === 1 ? "Sent back with your answer" : `${sent} sent back with your answer`);
  renderMain();
}
/** Undo at a row's end: a small quiet icon shown while the pointer is on the row; "asked" once it was. A call from a
 *  session's crew log (`c.crew`: { sid, id }, chat/tabs.js chatTabSessCalls) goes back as its chat's Undo this does
 *  (app/clicks_chat.js crew-back); a Desk call by desk_undo. */
const deskUndoLink = (c) => (c.undo === "can" && c.crew ? `<button class="dk-undo-l" data-act="crew-back" data-sid="${esc(c.crew.sid)}" data-id="${esc(c.crew.id)}" aria-label="Undo">${DESK_UNDO_ICON}</button>`
  : c.undo === "can" ? `<button class="dk-undo-l" data-desk-undo="${esc(c.id)}" aria-label="Undo">${DESK_UNDO_ICON}</button>`
  : c.undo === "asked" ? `<span class="dk-u">Undo asked</span>` : "");
/** Lines Cue adds after your words on their way to the session (the hub's desk/hub/landing: a wait for a free copy,
 *  where its copy is, another machine; desk/mod.rs: your pictures, and not_done_words on an item to check, #2022): the
 *  session reads them, you don't see them. Up to a blank line: past one it's another message kept with this one. */
const DESK_CUE_TAIL = /\n(?:It waits for a free copy of |Work in its own copy of |You work on another machine: |Pictures you attached: |If there's more to do on it after all \(the user wants more, or you found something left\), say NOT DONE: #)(?:(?!\n[ \t]*\n)[\s\S])*/g;
/** Your words from an item's page as Cue sent them to a session or the lead (#605): "About #69 (its title)[, for x]: …"
 *  (a note, desk/hub/turn/act.rs) or "A question about Desk item #69 (its title), which is …: …\nAnswer it. …" (a
 *  question, desk/hub/turn/asked.rs), either maybe for a teammate. { id, title, words }: your words alone, Cue's around
 *  them left out. null for any other message. */
function deskYourWords(text) {
  const t = String(text || "").replace(/^For your teammate [^:\n]+: /, "");
  const m = /^(?:About|A question about Desk item) #([^\s(]+) \(/.exec(t);
  if (!m) return null;
  const ask = t.startsWith("A question"), rest = t.slice(m[0].length);
  const it = (state.desk?.projects || []).flatMap((d) => d.items).find((i) => deskIdIs(i, m[1]));
  // What closes the title: "): " (or "), for x: ") on a note, "), which is …: " on a question.
  const close = ask ? /^\), which is [^:\n]*: / : /^\)(?:, for [^:\n]+)?: /;
  // The title as sent; when the item is gone or renamed since, up to the first closing.
  let title = it && close.test(rest.slice(it.title.length)) && rest.startsWith(it.title) ? it.title : null;
  if (title == null) {
    const at = rest.search(ask ? /\), which is [^:\n]*: / : /\)(?:, for [^:\n]+)?: /);
    if (at < 0) return null;
    title = rest.slice(0, at);
  }
  let words = rest.slice(title.length).replace(close, "");
  if (ask) words = words.replace(/\nAnswer it\. If you change code for it, say DONE:(?:(?!\n[ \t]*\n)[\s\S])*/, "");
  // `crew`: for a teammate; `ask`: a question.
  const crew = t !== String(text || "") || !close.exec(rest.slice(title.length))?.[0].startsWith("): ");
  return { id: it?.id ?? m[1], it, title, ask, crew: !ask && crew, words: words.replace(DESK_CUE_TAIL, "").trim() };
}
/** Your words about an item (deskYourWords), or your send-back of it (cue_said.js cueBackOf, #688): a head over them
 *  with its kind's icon, its kind and number and its title (a click opens it, deskAboutBtn), and your words under it.
 *  null for any other words. */
function deskAboutHead(e) {
  const y = deskYourWords(e?.text) || (typeof cueBackOf === "function" && cueBackOf(e?.text));
  if (!y) return null;
  return { html: deskAboutBtn(y.id, y.it, y.title), text: y.words };
}
/** The head over your words about item `id` (`it` when it's still on the Desk; `title` as they named it). */
const deskAboutBtn = (id, it, title) => `<button class="dk-about" data-desk-chk-item="${esc(id)}">${deskKindIcon(it)}<b>${esc(it ? deskNum(it) : `#${id}`)}</b> · ${esc(title)}</button>`;
/** A chat the Desk shows: its earlier messages from Cue's log too (its thread keeps only the last few, all a restart
 *  starts with), loaded as it first shows, and Earlier messages above them, as in a session's chat (chat/thread.js). */
function deskChatRows(s, page) {
  const sid = s.session_id;
  if (!older.has(sid)) queueMicrotask(() => loadOlder(sid));
  const any = (s.thread || []).length || older.get(sid)?.msgs.length;
  // Nothing in its thread yet: only what you sent from the Desk's box (`page.pending`), drawn as the chat draws it.
  if (!any) return (page?.pending || []).map((o) => outboxRow(o, s, o.key || `p:${o.at}`, page)).join("");
  // A lead's chat: its Desk lines out, a count line for each run of them (desk/runs.js, #688), and Cue's notes as its
  // short lines (#616) wherever it shows, so one message is drawn one way. Any other session's chat draws its lines
  // for Cue as every chat does (core/md.js cueLineHook, #833): left out, IF PICKED one quiet line, DESIGNS a button.
  // From a time on (`page.since`, an item's page with its earlier holders' stints above, #1147): nothing before it.
  // Up to a time (`page.until`, #1903): a closed item's page ends where its session went on to its next item.
  convSince = page?.since || page?.until ? { sid, at: page.since || 0, until: page.until ?? null } : null;
  try { return chatHtml(null, s, s.harness || "claude", true, { ...deskChatPage(sid), ...page }); } finally { convSince = null; }
}
/** How session `sid`'s chat is drawn wherever it shows, on the Desk or the Board (#872): Cue's messages to it and its
 *  Desk lines go only to Activity (#789); a lead's own lines are its short lines. Item numbers and session names are
 *  links in all of them (#832), and Send to… is on every one, the lead's too (#854). chat/render.js chatHtml's `page`. */
function deskChatPage(sid) {
  // Either side of a hand-off too (#1461): the old lead's chat and the new one's before the Desk names it.
  const lead = isDeskLead(sid);
  return { lines: lead ? deskLineHtml : undefined, refs: deskRefs, dkOut: true, you: lead ? deskLeadNote : deskCueNote, youHead: deskAboutHead };
}
/** Session `sid`'s Activity, newest first, as its Activity tab lists it on the Desk and the Board (#872): its Desk's
 *  moves about it and the lines out of its chat (deskActivity's rows), or, a session on no Desk, the lines out of its
 *  chat alone. */
function deskSessActivity(sid, d = deskForSession(sid)) {
  const rows = d ? deskActivity(d).filter((r) => r.line?.sid === sid || r.x?.sid === sid) : [];
  if (rows.some((r) => r.line)) return rows;
  return rows.concat(dkActivityOf(sid).filter((r) => !/^act:/.test(r.key) && r.at > (d?.moves_cleared || 0)).map((r) => ({ at: r.at, line: r }))).sort((a, b) => b.at - a.at);
}
/** For ↑ ↓ in a Desk's box (chat/compose.js recallSent): the session it goes to ({ s, item }: `item`, the item an
 *  item's page's box is about, whose words alone it steps through, #1453), the lead's for the lead's box; null for a
 *  box of no session's. */
function deskRecall(key) {
  const to = deskBoxes.get(key);
  if (!to) return null;
  const item = to.item || null;
  // An item's page sends to its holder while it has one, else to the lead (desk/act.js deskSendItem).
  const it = item && !to.sid ? deskItem(to.project || deskSelection(), item) : null, hs = it && sessionOf(deskHolderSid(it));
  if (hs) return { s: hs, item };
  if (to.sid) { const s = sessionOf(to.sid); return s ? { s, item } : null; }
  const d = deskOf(to.project), s = deskLead(d) && !deskLeadEnded(d) ? deskLeadSession(d) : null;
  return s ? { s, item } : null;
}
/** The session whose chat the Desk shows, when it's `sid`: its lead's (a parked one's kept messages too), or the one
 *  opened from the sessions on the left. Null otherwise. */
function deskShownChat(sid) {
  if (!deskSelection()) return null;
  if (deskOpen?.kind === "chat") return deskOpen.project === deskSelection() && deskOpen.sid === sid ? sessionOf(sid) : null;
  // An item opened shows its holder's chat (#744).
  if (deskOpen?.kind === "item") { const i = deskItem(deskSelection(), deskOpen.id); return i && deskHolderSid(i) === sid ? sessionOf(sid) : null; }
  if (deskOpen || deskTab !== "lead" || deskPick === deskSelection()) return null;
  const d = deskOf(deskSelection());
  return deskLead(d)?.sid === sid && !deskLeadEnded(d) ? deskLeadSession(d) : null;
}
/** The session whose chat the Desk shows now (deskShownChat's), for talking to it by voice (app/render.js
 *  tellChatOpen, #617): its lead's (a parked one's too: sending resumes it), a session opened from the left, or an item's
 *  holder on its page. Null when it shows none. */
function deskShownSid() {
  const p = deskSelection();
  if (!p) return null;
  if (deskOpen?.kind === "chat") return deskOpen.project === p ? deskOpen.sid || null : null;
  if (deskOpen?.kind === "item") { const i = deskItem(p, deskOpen.id), sid = i && deskHolderSid(i); return sid && deskShownChat(sid) ? sid : null; }
  if (deskOpen || deskTab !== "lead" || deskPick === p) return null;
  const d = deskOf(p);
  return deskLead(d) && !deskLeadEnded(d) ? deskLead(d).sid : null;
}
/** The Desk's open tab for session `sid`'s chat, by name, when it is Agents or Scripts (the way back from an agent
 *  opened from it, chat/helpers.js helperBack): the lead's (deskTab) on its chat card, else the session's own
 *  (chatTabOf by its id, desk/c.js deskCSessChat); "" for any other. */
function deskBgTabName(sid) {
  const d = deskOf(deskSelection());
  const t = !deskOpen && deskLead(d)?.sid === sid ? deskTab : chatTabOf.get(sid);
  return { agents: "Agents", scripts: "Scripts" }[t] || "";
}
/** What fills a Desk chat's place instead of it, as on the Board: a background agent or script opened from its tray
 *  (helperPane), or Read on a reply (chat/reader.js): the reader in the chat's place, its bar, the reply set larger at
 *  the size picked, and its foot (Listen's player; Back to chat while `ask` waits). Null when no reply of `s`'s is
 *  open in it. Not a .dk-chat: the Desk's chat-end scroll (deskSettle) leaves it alone. */
function deskReader(s, ask = null) {
  const sid = s?.session_id;
  // A background agent or script clicked in its tray, in full in the chat's place, as on the Board (chat/pane.js
  // fullView): its bar (‹ Chat its way back), its view, its foot.
  const hv = sid && helperViewed(sid), hp = hv && helperPane(sid, hv, deskBgTabName(sid));
  if (hp) return `${hp.bar}${hp.page || `<div class="dk-rd dk-hv" data-scroll-key="${esc(`h|${sid}|${hv.id}`)}">${hp.body}</div>`}${hp.foot}`;
  const rv = sid && readerViewed(sid, ask, s);
  if (!rv) return null;
  readerView.drawn = { it: ask, s };   // what ‹ › and Copy step through (chat/reader.js readerOf)
  const p = readerPane(sid, ask, s, s.harness || "claude", rv);
  return `${p.bar}<div class="dk-rd" data-scroll-key="rd:${esc(rv.all[rv.at].key)}">${p.body}</div>${p.foot}`;
}
/** The lead's chat: its session's messages, drawn as any session's chat is (chat/render.js), your words without the
 *  Desk's summary; then what you sent that it doesn't show yet, Sending… until its session has it: in its thread
 *  (delivered), or kept or queued in it (those rows say so, the moment its state has it, even before the send returns:
 *  never twice, #439). Given up ten minutes after the send returned, in case its
 *  words never match. */
function deskChat(d) {
  const s = deskLeadSession(d);
  const thread = s?.thread || [];
  const has = (e, p) => !!e && String(e.text || "").includes(p.text.slice(0, 200));
  const pending = (deskSent.get(d.project) || []).filter((p) => p.failed || !(p.sent && now() - p.sent > 600000)
    && !thread.some((e) => e.role === "you" && e.at_ms >= p.at - 60000 && has(e, p)) && !has(s?.held, p) && !has(s?.queued, p));
  deskSent.set(d.project, pending);
  // What you sent that it doesn't show yet: among its chat's own rows, drawn as the chat's outbox is (#688). One that
  // couldn't go: red, why, and Send again, as in a session's chat.
  const to = deskLeadName(d);
  const again = (p) => sendAgainBtn(`data-desk-act="lead_retry" data-id="${esc(d.project)}" data-at="${p.at}"`) + cancelUnsentBtn(`data-desk-act="lead_cancel" data-id="${esc(d.project)}" data-at="${esc(String(p.at))}"`);
  const mine = pending.map((p) => ({ text: p.text, images: p.images, at: p.at, hf: !!p.hf, key: `p:${p.at}`, m: p.failed ? { st: "failed", why: esc(p.failed), acts: again(p), to } : { st: "sending", to } }));
  // The lead's own Desk lines drawn as lines, not raw text.
  // Ready to check and the lead's own moves aren't in its chat (#789): they're in Activity. A loop it drafted is yours to start.
  // After a hand-off (#792): the chat starts at its band, Show earlier over it (desk/earlier.js); its own start needs
  // no Earlier messages row then.
  // The band itself sits where the new lead took over, in place of Cue's message that started it, its reply under it (#962).
  const band = s && deskHandoffBand(d, s);
  const top = deskEarlierTop(d, s, !!band);
  const helloHtml = deskHelloRowHtml(d, s);
  // The Desk's settings (#1734, option A1 of #1733): not pinned. The hello ends with them (under the lead's first
  // reply once it's gone), and a setting the lead changes is a Settings row with Undo, once, at its time.
  const extra = [...deskActRows(d, s), ...deskAwcRows(d), ...deskAwayReplyRows(d, s), ...deskSetRows(d), ...deskNotifyRows(d), ...deskHelloSetRows(d, s, !!helloHtml)];
  const rows = top + (s ? deskChatRows(s, { extra, you: deskLeadNote, pending: mine, noOlder: !!top, band })
    : mine.map((o) => outboxRow(o, null, o.key)).join(""));
  // Where the lead is now (working on what, its latest step, stuck, compacting), as under any session's chat. Not while
  // a message of yours is on its way: "Waiting on you for your reply" under it would be wrong (#587).
  const sending = pending.some((p) => !p.failed);
  // Handing off to a new lead (#841): that, in its place, till the new lead is ready.
  const handing = deskHanding(d);
  // The same status line as every other chat (chat/render.js statusLine, #1319): a hand-off, a cache gone, a rename.
  const where = helloHtml ? "" : handing ? deskHandingLine(d, handing) : s && sessionOf(s.session_id) && !sending ? statusLine(null, s) : "";
  // Each part keyed: the chat is kept in place across draws, brought up to date by key (chat/patch.js drawAround).
  const empty = (!rows || rows === top) && !where && !helloHtml ? `<div class="dk-empty" data-key="empty">Tell ${esc(deskLeadName(d))} about a bug, a feature or a task. It adds them here, hands each to a session, and says why.</div>` : "";
  // By the way's panel over the chat, as in a session's chat.
  // Under it, Cue updating itself as a row of the lead's tray (#867, chat/helpers.js cueInstallRow): only on a closed
  // Desk, whose box has no agents list. An open one's box lists it (desk/view.js agentsOnBox, agents.js boardAgents),
  // and both drew it as two identical rows (#1301).
  const tray = s && d.closed ? cueInstallTray(s.session_id) : "";
  return `${s ? btwPanel(s.session_id) : ""}<div class="dk-chat" data-desk-chat="${esc(d.project)}">${top}${empty}${helloHtml}${rows.slice(top.length)}${where ? keyed(where, "where") : ""}${tray}</div>`;
}
/** A new Desk's hello (#1263, option A of #1262): how it handles each item, in its lead's chat the moment the Desk
 *  opens, as the lead's, ending with the Desk's Settings (#1734, deskHelloSetHtml); "Getting ready" is on the line
 *  under the tabs (deskReadyLine). Gone once the lead's own first reply (the same words, desk/plain.rs first_message)
 *  is in its chat, the Settings then under that reply; the hub forgets it when another lead takes the Desk on. */
function deskHelloRowHtml(d, s) {
  if (!d?.hello) return "";
  const said = (e) => e.role === "agent";
  if ((s?.thread || []).some(said) || (s && older.get(s.session_id)?.msgs.some(said))) return "";
  // As the lead's own replies are headed (chat/render.js mgAgentHead: its words escaped there).
  const headHtml = mgAgentHead(s?.harness || "claude", s?.machine, s?.since_ms || Date.now(), DESK_LEAD_WHO);
  return `<div class="cv-agent mg-agent last dk-hello" data-key="hello"><div class="mg-h">${headHtml}</div>
    <div class="msg mg-text cv-text">${md(d.hello, { refs: deskRefs })}</div>${deskHelloSetHtml(d)}</div>`;
}
/** The lead's first reply in chat `s` (its thread or what's loaded before it), or undefined. */
function deskFirstSaid(s) {
  const said = (e) => e.role === "agent";
  const all = [...(s?.thread || []), ...((s && older.get(s.session_id)?.msgs) || [])].filter(said);
  return all.sort((a, b) => a.at_ms - b.at_ms)[0];
}
/** The gear that stands for the Desk's settings (#1734): on the Dispatcher's header and its chat's Settings rows. */
const deskSetGearHtml = (px = 14) => `<svg width="${esc(String(px))}" height="${esc(String(px))}" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2.2" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>`;
/** The gear on the Dispatcher's header, beside ⋯ (#1734, option A1 of #1733): opens Settings for its Desk. "" for a
 *  Desk without settings. */
const deskSetGearBtn = (d) => (d?.lands ? `<button class="btn dk-hgear" data-lands-change="${esc(d.id || d.project)}" aria-label="Desk settings">${deskSetGearHtml(16)}</button>` : "");
/** What a new Desk's hello ends with (#1734, option A1 of #1733): Settings' seven questions, each with its answer in a
 *  few words as Settings' side list says it (lands.js landsAnswer), a click opening Settings at it, and Open Settings.
 *  A message, not pinned: it scrolls up as the chat goes on. "" for a Desk without settings. */
function deskHelloSetHtml(d) {
  if (!d?.lands || typeof landsRead !== "function") return "";
  const desk = d.id || d.project;
  let a;
  try { a = { desk, ...landsRead(d) }; } catch (e) { console.error(e); return ""; }
  const qHtml = ([k, t]) => `<button type="button" class="dk-hset-q" data-lands-change="${esc(desk)}" data-lands-q="${esc(k)}"><b>${esc(t)}</b><span>${esc(landsAnswer(a, k) || "As usual")}</span></button>`;
  return `<div class="dk-hset"><div class="dk-hset-h">${deskSetGearHtml()}<span class="dk-hset-t">Settings for ${esc(d.name || d.project)}</span><button type="button" class="dk-hset-open" data-lands-change="${esc(desk)}">Open Settings</button></div>`
    + `<div class="dk-hset-qs">${LD_QS.map(qHtml).join("")}</div></div>`
    + `<p class="dk-hset-foot">Tell me what to change, or open Settings. You can find them again with ⚙ at the top.</p>`;
}
/** A new Desk's settings after its lead's first reply, once the hello (which carried them) has gone: right under that
 *  reply, as a row of its chat (chat/render.js chatHtml `extra`). None while the hello shows, nor on a Desk the hub
 *  has forgotten the hello of. */
function deskHelloSetRows(d, s, helloShown) {
  const first = !helloShown && d?.hello && deskFirstSaid(s);
  const html = first ? deskHelloSetHtml(d) : "";
  return html ? [{ at: first.at_ms + 0.5, html: keyed(`<div class="dk-hset-row">${html}</div>`, "hello-set") }] : [];
}
/** "Getting ready · you can type now" on the line under a new Desk's tabs (#1734, option A1 of #1733), till its lead's
 *  first turn is over. "" otherwise. */
function deskReadyLine(d, s) {
  if (!d?.hello || !s || (deskFirstSaid(s) && s.state !== "working")) return "";
  return `<div class="dk-ready"><i class="dk-ready-ring" aria-hidden="true"></i><span>Getting ready · you can type now</span></div>`;
}
/** A setting the lead changed (#1734, option A1 of #1733): once, in its chat at when it saved it, a Settings row (the
 *  setting, what it was struck through, what it is now) with Undo while Cue can still put it back; Undone after. Each
 *  setting's latest change (desk_view's card rows, `how` "said"). */
const deskSetRows = (d) => (d?.card?.rows || []).filter((r) => r.how === "said" && r.at).map((r) => {
  const can = r.said && (d.lands_undo || []).includes(r.said);
  const undoHtml = r.said && deskLandsUndone.has(r.said) ? `<span class="dk-setrow-done">Undone</span>` : can ? `<button class="btn small dk-setrow-undo" data-desk-lands-undo="${esc(r.said)}">Undo</button>` : "";
  const wasHtml = r.was && r.was !== r.v ? `<span class="dk-setrow-was">${esc(r.was)}</span> → ` : "";
  return { at: r.at, html: keyed(`<div class="dk-setrow">${deskSetGearHtml()}<span class="dk-setrow-t"><b>Settings</b> · ${esc(r.k)}: ${wasHtml}${esc(r.v)}</span><span class="dk-setrow-m"><span class="mg-age">${esc(bgClock(r.at))}</span>${undoHtml}</span></div>`, `set:${r.key}:${r.at}`) };
});
/** How long the chat holds its box for a hand-off before it opens again (#841). */
const DESK_HANDOFF_WAIT = 3 * 60000;
let deskHandingTimer = 0;
/** Desk `d` handing off to a new lead (#841: from its old lead's note till the new lead's first turn ends, the Rust
 *  side's lead.handoff): { since, over }, `over` once it's taken longer than DESK_HANDOFF_WAIT; null when it isn't. */
function deskHanding(d) {
  const h = deskLead(d)?.handoff;
  if (!h?.since_ms) return null;
  const left = h.since_ms + DESK_HANDOFF_WAIT - Date.now();
  if (left > 0 && !deskHandingTimer) deskHandingTimer = setTimeout(() => { deskHandingTimer = 0; renderMain(); }, left + 50);
  return { since: h.since_ms, over: left <= 0 };
}
/** The line at the chat's end while it hands off: "Handing off to a new lead…", or, past the wait, that it's taking
 *  long and the box is open again. */
function deskHandingLine(d, h) {
  if (!h.over) return `<div class="mg-status cv-status dk-hwait"><span class="dot-live"></span>Handing off to a new lead…</div>`;
  const mins = Math.round(DESK_HANDOFF_WAIT / 60000);
  return `<div class="mg-status cv-status dk-hwait"><span class="lim-dot"></span><span><b>The hand-off is taking longer than ${mins} minutes.</b> The message box is open again: what you send goes to ${esc(deskLeadName(d))}.</span></div>`;
}

/** What the lead did on its own (#360: closed, started, sent back, moved up, took back a copy, answered a session; #420: its
 *  routing and housekeeping calls, already in its chat as its own DECIDED lines), newest first. */
const deskActs = (d) => (d?.decisions || []).filter((x) => x.act && x.sid === deskLead(d)?.sid).sort((a, b) => b.at - a.at);
/** One of those as a line: its words, the item's number opening its page (the family's chip with `chip`, #501), and why
 *  (left out with `bare`). */
function deskActLine(x, d, bare, chip) {
  const id = x.item_id || "", it = id && deskItem(d.project, id), at = x.text.indexOf(`#${id}`);
  const num = chip ? `<button class="mg-id" data-desk-chk-item="${esc(id)}">${it ? deskKindIcon(it) : ""}#${esc(id)}</button>`
    : `<button class="dk-act-it" data-desk-chk-item="${esc(id)}">${it ? deskKindIcon(it) : ""}<b class="dk-inum">#${esc(id)}</b></button>`;
  const text = id && at >= 0 ? `${esc(x.text.slice(0, at))}${num}${esc(x.text.slice(at + id.length + 1))}` : esc(x.text);
  return bare ? text : `${text}${x.why ? `<span class="dk-act-why"> · ${esc(x.why)}</span>` : ""}`;
}
/** A loop the lead drafted, for the lead's chat (chat/render.js chatHtml `extra`), at its time: its line and its card
 *  (Start loop…), which is yours to start. Its other moves aren't in the chat (#789): Activity lists them. */
const deskActRows = (d, s) => deskActs(d).filter((x) => x.act === "loop" && x.draft).map((x) => {
  const key = `act:${x.id}`;
  const head = `<div class="mg-line"><span class="mg-lh">${deskActLine(x, d, true, true)}</span><span class="mg-age">${ago(x.at * 1000)}</span></div>`;
  return { at: deskLoopAt(s, x), html: keyed(`<div class="dk-act dk-ln dk-sgl" data-dk="${esc(x.act || "act")}" data-dk-id="${esc(x.item_id || "")}">${deskSign(x.act === "start" ? "start" : "act")}${head}${x.why ? deskCut(key, "mg-full", esc(x.why), x.why) : ""}${deskLoopCard(d, x)}</div>`, key) };
});
/** Where loop move `x` goes in lead chat `s` (#970): right under the reply that wrote it, the lead's latest reply with
 *  a LOOP: line by the time Cue heard it. A move keeps whole seconds, so its own time can fall before that reply's. */
function deskLoopAt(s, x) {
  const by = x.at * 1000 + 999, sid = s?.session_id;
  const msgs = (s?.thread || []).concat(sid ? older.get(sid)?.msgs || [] : []);
  const e = msgs.filter((m) => m.role === "agent" && m.at_ms <= by && /^[-*+ ]*LOOP\**\s*:/m.test(m.text || "")).sort((a, b) => b.at_ms - a.at_ms)[0];
  return e ? e.at_ms + 0.5 : by;
}
/** A loop the lead drafted (#583, its LOOP: line): the add-on's loop card for it (Start loop, Edit, Not now), as a
 *  chat's drafted loop shows; "" without the add-on. Drawn as the Desk's own, not the lead's chat's: Start gives the
 *  loop a session of its own in that project's folder, never the lead, which only dispatches. */
const deskLoopCard = (d, x) => (x.act === "loop" && x.draft ? addOn.reply(`desk:${d.project}`, `\`\`\`cue-loop\n${JSON.stringify(x.draft)}\n\`\`\``, x.at * 1000).after : "");
/** A session's chat, opened from the sessions on the left: its name, Open its session, its messages and where it is
 *  now, as under any session's chat. */
/** What every chat on the Desk is (chat type mark, pick O): one solid label in the theme color, the kind's icon (the
 *  same icon the item list and About bubbles use) and its word, at the left of the header before the chat's name.
 *  `kind`: "desk" (the Desk's dispatcher), "session", "crew", "lead", "task", "bug" or "feature"; "" for none. `name`: the
 *  name's html. The same on every chat's head: the Dispatcher's, a session's, a holder's and a crew member's pane (#170).
 *  The left list keeps its own corner mark (Type marks pick 8, deskSessRow), not this one. */
const DESK_MARKS = { desk: "Dispatcher", session: "Session", crew: "Crew", lead: "Lead", task: "Task", bug: "Bug", feature: "Feature" };
/** Desk screens, one pattern (#200, pick B): every page in the middle card (an item, a session's chat, a crew member,
 *  a lead and its crew, the Dispatcher) is one header (back and the page's buttons, then its kind's icon, "Bug #197 · "
 *  quiet and its name, then one quiet line), the page's own column at the left (its chat or thread, the box under it)
 *  and a panel at the right: NOW (its state said once, a sentence, its buttons), then what else it is (DONE WHEN, WHO…).
 *  Hide panel folds the panel into one line under the header (its NOW: dot, word, counts, buttons), remembered by kind
 *  of page; a narrow card folds it on its own (desk-page.css). */
const DESK_PANEL_ICON = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M15 4v16"/></svg>`;
/** Kinds of page whose panel you hid ("item", "session", "crew", "lead", "dispatcher"), kept across restarts. */
const deskPanelHid = (() => { try { return new Set(JSON.parse(localStorage.getItem("cue.deskPanelHidden") || "[]")); } catch { return new Set(); } })();
/** What Hide panel remembers each kind of page by. */
const deskPanelKey = (page) => (page === "dispatcher" ? "dispatcher-hidden" : page);
// The lead's chat has no panel: its Now and Waits on you are always the strip over the chat, with no Hide panel.
const deskPanelHidden = (page) => page === "dispatcher" || deskPanelHid.has(deskPanelKey(page));
function deskPanelToggle(page) {
  if (!deskPanelHid.delete(page)) deskPanelHid.add(page);
  try { localStorage.setItem("cue.deskPanelHidden", JSON.stringify([...deskPanelHid])); } catch { /* kept for this window only */ }
  renderMain();
}
/** A panel section: its small head, then `html` ("" leaves it out). */
const deskPsec = (head, html, cls = "") => (html ? `<section class="dk-psec${cls ? ` ${cls}` : ""}"><h4 class="dk-psh">${head}</h4>${html}</section>` : "");
/** The panel's NOW: the state's dot (`dot`: "ask", "work", "stop", "done") and word, once; one plain sentence; its
 *  buttons. `fold`: the counts said after the word only when the panel is folded into a line. */
const deskPnow = ({ dot, word, say = "", acts = "", fold = "", box = false }) => {
  const body = `<div class="dk-pnr"><i class="dk-pdot ${dot}" aria-hidden="true"></i><b class="dk-pword">${esc(word)}</b>${fold ? `<span class="dk-pfc"> · ${fold}</span>` : ""}</div>${say ? `<div class="dk-psay">${say}</div>` : ""}${acts ? `<div class="dk-pacts">${acts}</div>` : ""}`;
  // `box`: all of it in a filled box at the panel's top (an item to check, #526); folded, the same one line.
  return `<section class="dk-psec dk-pnow"><h4 class="dk-psh">Now</h4>${box ? `<div class="dk-pbox">${body}</div>` : body}</section>`;
};
/** A WHO line: a quiet label, then its value. */
const deskPwho = (label, html) => (html ? `<div class="dk-pw"><span class="dk-pwl">${label}</span><span class="dk-pwv">${html}</span></div>` : "");
/** Item `i`'s number as a link to its page ("#191"). */
const deskItemLink = (i) => `<button class="dk-sch-t" data-desk-chk-item="${esc(i.id)}">${deskKindIcon(i)}#${esc(i.id)}</button>`;
/** Session `sid`'s name, opening its chat when Cue has it; else just the name, bold. */
const deskChatLink = (sid, name, d) => (sessionOf(sid) ? `<button class="dk-pwa" ${deskChatAttrs(sid, d)}>${esc(name)}</button>` : `<b>${esc(name)}</b>`);
/** One page: `page` the kind of page (what Hide panel remembers), `kind` its icon and mark (DESK_MARKS), `mark` the
 *  quiet words before its name ("Bug #197 · "), `title` its name's html, `meta` its quiet line, `now` and `panel` the
 *  panel's sections, `main` its own column and `foot` the box under it; `side` the quiet line's right end (deskHead). */
function deskPage({ page, kind, back, acts = "", mark, title, meta = "", side = "", state = "", turn = false, now = "", panel = "", main, foot = "", aside = "", activity = null, renSid = null, coverHtml = "" }) {
  // `coverHtml`: the restart card (chat/parked.js restartCoverOf), over everything under the header (#1529).
  // `aside`: more attributes on its panel. `activity`: the panel's Activity at
  // its foot (#688); left out, the open page's own chat's (deskPageActivity).
  panel += activity ?? deskPageActivity();
  const hid = deskPanelHidden(page);
  const tog = page === "dispatcher" ? "" : `<button class="btn small dk-ptog" data-desk-panel="${deskPanelKey(page)}" aria-pressed="${!hid}">${DESK_PANEL_ICON}<span>${hid ? "Show panel" : "Hide panel"}</span></button>`;
  // Its header is the Desk's one header (chat/head.js deskHead, #865); a way back over it when there is one.
  return `<div class="dk-pg${hid ? " hid" : ""}" data-desk-page="${page}"><div class="dk-ph">${back ? `<div class="dk-ph1">${back}</div>` : ""}`
    + `${deskHead({ kind, mark: esc(mark.replace(/ · $/, "")), name: title, state, turn, meta, side, acts: acts + tog, renSid })}</div>`
    // The box runs under both the chat and the panel (the panel stops above it), so what you type has the whole width;
    // an item's page keeps it in its column (its rows are laid out for that).
    + `<aside class="dk-panel"${aside}>${now}${panel}</aside>` + (page === "item" || !foot ? `<div class="dk-pgm">${main}${foot}</div>${coverHtml}</div>` : `<div class="dk-pgm">${main}</div><div class="dk-pgf">${foot}</div>${coverHtml}</div>`);
}
/** A session's dot and word for the panel, from deskSessState. */
const deskPstate = (s) => { const [dot, word] = s ? deskSessWithHelpers(s) : ["idle", "idle"]; return [dot === "ask" ? "ask" : dot === "idle" ? "stop" : "work", word[0].toUpperCase() + word.slice(1)]; };
/** What session `sid` is on Desk `d`, as the left list's corner mark says it: "desk" (it runs the Desk: its
 *  Dispatcher, one name wherever it shows), "lead" (the Desk gave it a lead's work or it has a crew), else "session". */
const deskSessKind = (sid, d) => (sid === deskLead(d)?.sid ? "desk" : deskIsLead(sid, d.items.filter((i) => deskGroupKey(i.holder) === sid)) ? "lead" : "session");
/** The way back from a session's chat: to what opened it (an item's page, a holder's), else to the lead's chat. */
function deskChatBack(from, d) {
  const i = from?.kind === "item" && deskItem(d.project, from.id);
  const label = i ? deskNum(i) : from?.kind === "sessions" ? "All sessions" : from?.kind === "holder" ? deskHolderName(from.sid, d.items.find((x) => deskGroupKey(x.holder) === from.sid && x.state !== "done" && x.holder?.kind !== "crew")?.holder?.name) : deskB2ItemsWord(d);
  // Opened from the sessions on the left, there's nothing to go back to: Items are in view beside it.
  if (!from) return "";
  return `<button class="dk-back" data-desk-chat-back>‹ ${esc(label)}</button>`;
}
/** The session whose steps the Desk follows live (chat/thread.js followSteps): its lead's, while its chat shows, or
 *  the session's whose chat is open. */
function deskFollowSid() {
  // An item opened: its holder's steps, for its chat (desk/c.js deskCItemChat).
  if (deskOpen?.kind === "item" && deskOpen.project === deskSelection()) {
    const i = deskItem(deskOpen.project, deskOpen.id), sid = deskHolderSid(i), s = sid && sessionOf(sid);
    if (s) return sid;
  }
  if (deskOpen?.kind === "chat" && deskOpen.project === deskSelection()) return sessionOf(deskOpen.sid) ? deskOpen.sid : null;
  // A crew member's page: its lead's steps, where its own steps are (deskCrewPane's Doing).
  if (deskOpen?.kind === "crew" && deskOpen.project === deskSelection()) return sessionOf(deskOpen.lead) ? deskOpen.lead : null;
  if (!deskSelection() || deskOpen || deskTab !== "lead" || deskPick === deskSelection()) return null;
  const d = deskOf(deskSelection()), l = deskLead(d);
  return l && !deskLeadEnded(d) && sessionOf(l.sid) ? l.sid : null;
}
/** The Desk's judgment calls (DECIDED lines), the only decisions worth your look: routes, gives, sessions started,
 *  contexts kept and Cue's hand-off asks are steps. */
const deskCalls = (d) => d.decisions.filter((c) => c.call);
/** The Desk's Decisions list (#420): a call on an item that's over (you checked it, or it was dropped) is settled, so it
 *  goes behind "Show all" with the housekeeping. A High or Medium call (#1563, desk/decisions.js deskDecRisk) never
 *  does, housekeeping or not: it stays in view. */
const deskOpenCalls = (d) => deskCalls(d).map((c) => {
  const ch = deskDecChain(c.project || d.project, c);
  if (deskDecRisk(c, ch)[0] !== "lo") return c.minor ? { ...c, minor: false } : c;
  return !c.minor && ch.it && ["done", "dropped"].includes(ch.it.state) ? { ...c, minor: true, settled: true } : c;
});
/** Desk `d`'s Decisions page (chat/tabs.js CHAT_TABS.decisions): `calls`, its open ones unless a surface gives its own.
 *  `o`: a session's chat's own list (chat/tabs.js), `key` (its show-all and scroll) and `empty`, what it says with none. */
function deskDecisions(d, calls = deskOpenCalls(d), o = {}) {
  const key = o.key || `desk:${d.project}`;
  const empty = o.empty ? `<div class="dk-pane" data-scroll-key="decisions:${esc(key)}"><div class="dk-empty">${esc(o.empty)}</div></div>` : `<div class="dk-empty">No judgment calls yet. Routes and hand-offs are on each item.</div>`;
  if (!calls.length) return empty;
  const listHtml = deskCallsBox(calls, key, (l) => deskDecRowsHtml(d?.project, l), "");
  return `<div class="dk-pane" data-scroll-key="decisions:${esc(o.key || d.project)}"><div class="dk-sec">${listHtml}</div></div>`;
}
/** "Done when" as its points, one per line: its own lines (a "-", "*", "•" or "1." in front dropped), else its
 *  sentences and "; " parts. "e.g." / "i.e." / "etc." don't end one; a point's last "." goes. */
function deskDoneWhenPoints(t) {
  // Numbered in a line ("(1) … (2) …"): a point each.
  const lines = String(t || "").split(/\n+|\s*(?:^|\s)\(\d+\)\s+/).map((l) => l.replace(/^\s*(?:[-*•]|\d+[.)])\s+/, "").trim()).filter(Boolean);
  const out = [];
  for (const l of lines) {
    let cur = "";
    for (const part of l.split(/(?<=[.!?;]["”')]?)\s+/)) {
      cur = cur ? `${cur} ${part}` : part;
      if (!/\b(?:e\.g|i\.e|etc|vs)\.$|\b[A-Z]\.$/i.test(cur) || /[;!?]$/.test(cur)) { out.push(cur); cur = ""; }
    }
    if (cur) out.push(cur);
  }
  return out.map((p) => p.replace(/(?<!\.)[.;]$/, "").trim()).filter(Boolean);
}
/** "Done when" as a short checklist of what you'll see: a quiet ring, then the point, a line each. */
const deskDoneWhenHtml = (t, base = null) => {
  const pts = deskDoneWhenPoints(t);
  return pts.length ? `<ul class="dk-dwl">${pts.map((p) => `<li><i aria-hidden="true"></i><span>${linkify(esc(p), base)}</span></li>`).join("")}</ul>` : "";
};
const deskDesignsA = (url) => `<a class="dk-dlink" href="#" data-href="${esc(url)}">Open the mocks ↗</a>`;
/** Its mocks' canvas: the DESIGNS: link its session gave, or for an item whose work was only mocks (#408, #436), the
 *  link it made. "" for none. */
const deskCanvas = (i) => /^https?:\/\//.test(i?.designs || "") ? i.designs : i?.finish?.mocks ? (i.made || []).find((m) => /^https?:\/\//.test(m)) || "" : "";
/** Its work is mocks to look at, not something in the app: Cue found it put nothing in the app (#408), or it asks you to
 *  pick an option. A build of a picked option keeps that option's canvas as its designs (its session says DESIGNS:),
 *  yet its work is in the app: it's no mocks item (#1539). */
const deskMocksWork = (i) => !!(i?.finish?.mocks || i?.mocks_only || (i?.next || []).length);
/** "open the canvas" on its row, for a mocks item whose canvas is known (#1539); "" else. */
const deskCanvasLinkHtml = (i) => (deskMocksWork(i) && deskCanvas(i) ? `<a class="dk-dlink" href="#" data-href="${esc(deskCanvas(i))}">open the canvas</a>` : "");
/** Where an item's options can be picked: waiting on you, to check, or still with its holder, at work or finishing
 *  (#667: a pick closes it whatever stage it's at). */
const DESK_PICK_STATES = new Set(["needs_you", "to_check", "working", "finishing"]);
/** Its holder's latest answer (#2098): its newest reply, or null before any, and null once it's sent back until the
 *  next one is in (`answer_due`): an older round's answer, and its options, are never shown as this one's. */
const deskAnswer = (i) => {
  const s = i?.answer_due ? null : i?.said?.at(-1);
  // The turn's last message alone when it said more (#1584, `last`), its progress notes on the way left out.
  return s ? { ...s, text: s.last || s.text } : null;
};
/** An item waiting on you to pick an option, one with a canvas or with what follows each option (IF PICKED: lines,
 *  #543): the line of its holder's newest words that asks you to, plain, for under its page's header ("Pick one for
 *  working items: D, E or F"). Its question first while it asks you, then its latest reply. An earlier pick can
 *  already have been answered. */
function deskPickLine(i) {
  if (i.picked || (!deskCanvas(i) && !(i.next || []).length) || !DESK_PICK_STATES.has(i.state)) return "";
  for (const t of [i.state === "needs_you" ? deskQuestion(i) : "", deskAnswer(i)?.text || ""]) {
    const line = deskPickLineIn(t);
    if (line) return line;
  }
  return "";
}
/** The line of `t` that asks you to pick (deskPickLine): one starting "Pick", "Choose" or "Which", else a question
 *  that says pick, choose or "which option", else the first that does (#539: "Which option do you want built: A, B or
 *  C?" says neither pick nor choose). Line by line before its markdown goes (plain() can run lines together), then
 *  sentence by sentence. "" for none. */
function deskPickLineIn(t) {
  const lines = String(t || "").split(/\n+/).flatMap((l) => plain(l).split(/(?<=[.?!])\s+/)).map((x) => x.trim())
    .filter((x) => /\b(pick|choose)\b|\bwhich\s+(option|one|mock|way)s?\b/i.test(x));
  const line = lines.find((x) => /^(pick|choose|which)\b/i.test(x)) || lines.find((x) => x.endsWith("?")) || lines[0];
  return line ? line.replace(/^(not done yet|still to do)\s*:\s*/i, "").replace(/^./, (c) => c.toUpperCase()) : "";
}
/** What its newest reply says of each option, on a line of its own, its key first (only a name for an option its
 *  IF PICKED: lines offer, #859, never an option of its own) ("A: compact rows", "**M2** — a
 *  strip", "- Option C) …", "4. a calm list"): Map key → its words, cut short (#445, #619). */
function deskOptionWords(i) {
  const out = new Map();
  for (const l of (deskAnswer(i)?.text || "").split("\n")) {
    // Its key, then a note on it ("B (suggested)", #539), then its mark: a colon, dot, bracket or dash, or its bold's
    // end; a comma too inside bold ("**A, heads-up only:** …").
    const m = l.match(/^\s*(?:[-*•]\s+)?(\*\*|__)?(?:option\s+)?([A-Z]\d{0,2}|\d{1,2}(?!\d))(?:\s*\(([^)]{1,30})\))?(.*)$/i);
    if (!m || (m[2].length === 1 && m[2] !== m[2].toUpperCase())) continue;
    const mark = m[4].match(m[1] ? /^\s*(?:\*\*|__)?\s*[:.)\u2014\u2013,-]|^\s*(?:\*\*|__)/ : /^\s*[:.)\u2014\u2013-]/);
    if (!mark) continue;
    const words = plain(m[4].slice(mark[0].length)).replace(/^[\s:.)\u2014\u2013-]+/, "").trim();
    const note = m[3] && !words.toLowerCase().includes(m[3].toLowerCase()) ? ` (${m[3].trim()})` : "", max = 70 - note.length;
    const k = m[2].toUpperCase();
    if (words && !out.has(k)) out.set(k, `${words.length > max ? `${words.slice(0, max - 1).trimEnd()}…` : words}${note}`);
  }
  return out;
}
/** An option's key: A, B… M1, M2… or 1, 2… 10 (#619). */
const DESK_OPT = String.raw`(?:\b[A-Z]\d{0,2}\b|\b\d{1,2}\b)`;
/** The options a pick line runs through: "D, E or F", "4, 6, 8 and 9", else a range, "1 to 10", "A–F" (#619). */
function deskPickRun(line) {
  const run = line.match(new RegExp(String.raw`${DESK_OPT}(?:\s*(?:,|\/|\bor\b|\band\b)\s*(?:(?:or|and)\s+)?${DESK_OPT})+`));
  if (run) return [...new Set(run[0].match(new RegExp(DESK_OPT, "g")))];
  const range = line.match(new RegExp(String.raw`\b([A-Z]|\d{1,2})\s*(?:to|-|\u2013|\u2014)\s*([A-Z]|\d{1,2})\b`));
  if (range && /\d/.test(range[1]) === /\d/.test(range[2])) {
    const num = /\d/.test(range[1]), [a, b] = [range[1], range[2]].map((k) => (num ? +k : k.charCodeAt(0)));
    if (b > a && b - a < 20) return Array.from({ length: b - a + 1 }, (_, k) => (num ? String(a + k) : String.fromCharCode(a + k)));
  }
  return [];
}
/** The options an item asks you to pick from, A, B, C…, M1, M2… or 1, 2… (#445, #543, #619, #859): only those its
 *  session offers for picking, its IF PICKED: lines. Those lines' options, or, for one IF PICKED: line for any option,
 *  those its pick line runs through ("… working items: D, E or F" → D, E, F; "Which option, 1 to 10?"). Never from
 *  lines of its reply that only look like options ("- D3 it stays just above…"); none once picked. */
function deskPickOptions(i) {
  if (i.picked || !DESK_PICK_STATES.has(i.state)) return [];
  const opts = (i.next || []).map((n) => String(n.option || ""));
  // In order, A before B and 4 before 10, however its lines came.
  const named = [...new Set(opts.filter((o) => o && o !== "any"))].sort((a, b) => a.localeCompare(b, "en", { numeric: true }));
  if (named.length > 1) return named;
  if (!opts.includes("any")) return [];
  const run = deskPickRun(deskPickLine(i));
  return run.length > 1 ? run : [];
}
/** Its options as a short list, each with what it is (when its reply says) and a Pick (#281, #445, #543): Cue closes
 *  the item, then files and routes what its holder said follows the one you picked. */
function deskPickBtns(i, cls = "") {
  const opts = deskPickOptions(i);
  if (!opts.length) return "";
  const words = deskOptionWords(i);
  // Its name: what its reply says of it, else the title of what follows it (IF PICKED:, #619).
  const named = (o) => (i.next || []).find((n) => String(n.option) === o)?.title || "";
  const row = (o) => `<li><b class="dk-optk">${esc(o)}</b><span class="dk-optw">${esc(words.get(o) || named(o) || `Option ${o}`)}</span><button class="btn small" data-desk-act="pick" data-id="${esc(i.id)}" data-on="${esc(o)}" aria-label="Pick ${esc(o)}">Pick</button></li>`;
  return `<ul class="dk-opts${cls ? ` ${cls}` : ""}">${opts.map(row).join("")}</ul>`;
}
/** Item `id` wherever the window has it: a Desk's open items, or the finished ones fetched for its Done list. */
const deskItemAnywhere = (id) => (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.id === id)
  || [...deskDonePages.values()].flatMap((pg) => pg.items).find((x) => x.id === id) || null;
/** A finished item and the item that carries it on, each linking to the other (#281, #606, #667): one line, "You
 *  picked B2 on #652; #666 builds it" (built: "#666 built it"; nothing filed: "nothing follows it"), or, not a pick,
 *  "Followed by #604"; on the other end "From your pick on #593", or "Follows #593". Empty when it has neither. */
function deskBuiltWords(i) {
  const a = (id) => `<a href="#" data-desk-item="${esc(id)}">#${esc(id)}</a>`;
  if (i.picked) {
    const b = i.built_as && deskItemAnywhere(i.built_as);
    const next = !i.built_as ? "nothing follows it" : `${a(i.built_as)} ${b?.state === "done" ? "built it" : "builds it"}`;
    return `You picked ${esc(i.picked)} on #${esc(i.id)}; ${next}`;
  }
  if (i.built_as) return `Followed by ${a(i.built_as)}`;
  if (!i.builds) return "";
  const from = i.from_pick || deskItemAnywhere(i.builds)?.picked;
  return from ? `From your pick on ${a(i.builds)}` : `Follows ${a(i.builds)}`;
}
const deskBuiltLink = (i) => {
  const words = deskBuiltWords(i);
  return words ? `<p class="dk-built">${words}</p>` : "";
};
const deskSec = (title, html) => (html ? `<div class="dk-sec"><h3>${title}</h3>${html}</div>` : "");
/** Back to `to` (a holder's sid), else to what shows with nothing open: the lead's chat ("‹ Items 40"). */
const deskBack = (label, to = "") => (!to ? `<button class="dk-back dk2b-items" data-desk-back="">‹ ${esc(deskB2ItemsWord(deskOf(deskSelection())))}</button>` : `<button class="dk-back" data-desk-back="${esc(to)}">‹ ${esc(label)}</button>`);

/** What you answered an item's holder on its page, by item: { q, a, ask, at }. Shown there until its holder asks again
 *  goes back to work, or ten minutes pass (board/board.js respond calls deskAnswered). */
const deskAnswers = new Map();
/** Card `it` answered with `decision`: kept for the Desk item whose holder asked it, so its page says what you picked. */
function deskAnswered(it, decision) {
  const item = (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.ask?.item_id === it.id);
  if (!item) return;
  const picked = decision.answers ? Object.values(decision.answers).join("; ") : decision.message || "";
  const a = decision.behavior === "deny" ? (picked ? `Declined: ${picked}` : "Declined") : picked || (decision.behavior === "allow_always" ? "Always allowed" : "Allowed");
  deskAnswers.set(item.id, { q: item.ask.text, a, ask: it.id, at: now(), kind: item.ask.kind, sid: item.ask.sid || it.session_id || "" });
}
/** Cue's word to a lead of your answer to its ASK about an item (desk/hub/core/desk.rs desk_answered). */
const DESK_ASK_TOLD = /^Your ASK about #(\S+): ([^\n]*)\nThe answer: ([\s\S]*)$/;
/** Each Desk lead's messages from Cue's log, fetched for its items' pages (#1124): an answered ASK about an item stays
 *  in that item's chat however long ago it was, not only while the lead's last few messages hold it. By lead sid:
 *  { msgs, newest: the newest message fetched, from: how far back it's fetched, busy, at: when last fetched }. */
const deskAskLogs = new Map();
const DESK_ASK_PAGE = 200, DESK_ASK_PAGES = 10;
/** Lead `lead`'s log fetched back to `since` (ms), the newest first; again at most once a minute for what came since. */
async function deskAskLogFetch(lead, since) {
  const o = deskAskLogs.get(lead) || { msgs: [], newest: 0, from: Infinity, busy: false, at: 0 };
  deskAskLogs.set(lead, o);
  if (o.busy || (now() - o.at < 60000 && o.from <= since)) return;
  o.busy = true;
  const got = [];
  let before = Date.now() + 1, start = false;
  try {
    for (let n = 0; n < DESK_ASK_PAGES; n++) {
      const page = await invoke("session_log_page", { sessionId: lead, beforeMs: before, limit: DESK_ASK_PAGE });
      if (!Array.isArray(page) || !page.length) { start = true; break; }
      got.push(...page);
      before = page[0].at_ms;
      // The log's start: nothing older to fetch, so it covers `since` too (else every draw fetched it again).
      if (page.length < DESK_ASK_PAGE) { start = true; break; }
      // Far enough: past the item's start, or back to what an earlier fetch already has.
      if (before <= since || (o.newest && before <= o.newest && o.from <= since)) break;
    }
  } catch (e) { console.error(e); }
  const seen = new Set(o.msgs.map((e) => `${e.at_ms}:${e.role}`));
  const fresh = got.filter((e) => !seen.has(`${e.at_ms}:${e.role}`));
  o.msgs = o.msgs.concat(fresh).sort((a, b) => a.at_ms - b.at_ms);
  o.newest = fresh.reduce((m, e) => Math.max(m, e.at_ms), o.newest);
  o.from = Math.min(o.from, start || !got.length ? since : before);
  o.busy = false;
  o.at = now();
  if (fresh.length && view === "desk") renderMain();
}
/** The lead's ASKs about item `i` you answered, each as an answered card in the item's chat (#1124), placed when it
 *  asked: what it asked, your answer, by whom and when. Never taken away: they come from the lead's own messages. */
function deskItemAsked(d, i) {
  const lead = deskLead(d)?.sid;
  if (!lead || !i) return [];
  queueMicrotask(() => deskAskLogFetch(lead, (i.created || 0) * 1000));
  const s = sessionOf(lead);
  const msgs = [...(deskAskLogs.get(lead)?.msgs || []), ...(older.get(lead)?.msgs || []), ...(s?.thread || [])].sort((a, b) => a.at_ms - b.at_ms);
  const found = new Map();
  msgs.forEach((e, n) => {
    if (e.role !== "you" || found.has(e.at_ms)) return;
    const m = DESK_ASK_TOLD.exec(String(e.text || "").replace(/^\s*<desk\b[\s\S]*?<\/desk>\s*/, "").trim());
    if (!m || !deskIdIs(i, m[1])) return;
    // When it asked: its ask line before the answer ("asked: …", hub/asks.rs), else when you answered.
    const asked = msgs.slice(0, n).findLast((x) => x.role === "agent" && String(x.text || "").trim() === `asked: ${m[2].trim()}`);
    found.set(e.at_ms, { at: asked?.at_ms || e.at_ms, answered: e.at_ms, q: m[2].trim(), a: m[3].trim(), no: false });
  });
  const rows = [...found.values()];
  // Answered here a moment ago, before Cue's word of it reaches the lead's messages.
  const own = deskAnswers.get(i.id);
  if (own && own.kind !== "permission" && own.sid && own.sid !== i.holder?.sid && !rows.some((r) => r.q === String(own.q || "").trim())) rows.push({ at: own.at, answered: own.at, q: String(own.q || "").trim(), a: own.a, no: /^Declined/.test(own.a) });
  const who = esc(deskLeadName(d) || "The lead");
  return rows.map((r) => ({ at: r.at, html: keyed(askPairHtml(`<span class="mg-who">${who}</span> · ${ago(r.at)} ago`, askQHtml(r.q), r.a, r.no, r.answered, "lead-ask"), `lead-ask:${r.answered}`) }));
}
/** What item `i`'s holder asks you: its ask's question, or, for a turn that ended on it, the last paragraph of its last
 *  words (all of it, not a line cut short; the hub's latest when its session isn't here). */
function deskQuestion(i) {
  if (i.ask) return i.ask.text || "";
  // Cue's own, while it finishes it ("The build failed"): not its holder's words.
  if (i.finish?.question) return i.finish.question;
  const last = [...(sessionOf(i.holder?.sid)?.thread || [])].reverse().find((e) => e.role === "agent")?.text || "";
  // Its calls made on its own (DECIDED) and its Desk lines (DONE, ITEM…) aren't what it asks you: they're dropped.
  const asked = last.split("\n").filter((l) => !DECIDED_LINE.test(l) && !DESK_SAY.test(l.trim())).join("\n").trim();
  return asked.split(/\n\s*\n/).pop().trim() || (last.trim() ? "" : i.latest || "");
}
/** What you last answered on item `i`'s page, while it's fresh and its holder isn't asking something new; else null. */
function deskAnswerOf(i) {
  const said = deskAnswers.get(i.id);
  if (!said || now() - said.at > 600000 || (i.ask && i.ask.item_id !== said.ask)) return null;
  if (i.state === "needs_you" && deskQuestion(i) !== said.q) return null;
  // Once its holder is at work again (your answer went through, or you sent it more), the old ask is gone.
  const s = i.holder?.kind === "crew" ? null : sessionOf(i.holder?.sid);
  if (i.state !== "needs_you" && s && ["working", "deciding", "agent"].includes(s.state)) return null;
  return said;
}
/** What holds an item up: the item it waits for, then this one; or what its holder asks you (only the question: it's
 *  answered at the page's foot, deskItemFoot), then what you answered. */
function deskChain(i) {
  const said = deskAnswerOf(i);
  // A command you allowed or denied (#611): its first lines, folded, with more; not the whole script.
  const asked = (q) => said?.kind === "permission" ? reqCut(`said:${i.id}`, `<pre class="slab">${esc(q)}</pre>`, q) : `<div class="dk-lt dk-md">${deskMd(q)}</div>`;
  if (said) return `<div class="dk-chain"><div class="dk-cn dk-q"><div>${asked(said.q)}<div class="dk-ls dk-picked"><span class="sent-check">✓</span> You answered: ${esc(said.a)}</div></div></div></div>`;
  if (i.state === "needs_you") {
    // A tool it waits to run (#611): its card at the page's foot has the command, folded, with Deny and Allow. Its
    // whole command here as well put the full script above that card and pushed the card down.
    if (deskItemRequest(i)?.kind === "permission") return "";
    const q = deskQuestion(i);
    return q ? `<div class="dk-chain"><div class="dk-cn dk-q"><div class="dk-lt dk-md">${deskMd(q)}</div></div></div>` : "";
  }
  if (i.state !== "queued" || !i.after) return "";
  const first = deskItemAny(i.project, i.after);
  if (!first) return "";
  const who = first.holder?.kind === "crew" ? `${first.holder.name} (${deskHolderName(first.holder.lead_sid)}'s crew)` : first.crew && first.holder ? `${first.holder.name} → ${first.crew}` : first.holder?.name || "";
  const files = deskFilesShort(first.files);
  const sub = [who, first.latest, files ? `has ${files} open` : ""].filter(Boolean).join(" · ");
  return `<div class="dk-chain"><div class="dk-cn"><i></i><div><div class="dk-lt">${first.project !== i.project ? `${esc(deskAfterName(i))} · ` : ""}${esc(first.title)}</div><div class="dk-ls">${esc(sub)}</div></div></div>
    <div class="dk-cn"><i class="wait"></i><div><div class="dk-lt">This one</div><div class="dk-ls">starts when ${esc(deskShort(first.title))} is done${i.after_why ? `: ${esc(i.after_why)}` : ""}</div></div></div></div>`;
}
/** An item's files, short: a few names, the rest as "+N more" ("" for none). */
function deskFilesShort(files, sep = ", ") {
  const names = (files || []).map((f) => f.split("/").pop());
  const more = names.length > 3 ? ` +${names.length - 3} more` : "";
  return names.slice(0, 3).join(sep) + more;
}
/** Item `i`'s project as the hub sends it (its waits and circles in it). */
const deskProjOf = (i) => (state.desk?.projects || []).find((p) => p.project === i.project || (p.items || []).some((x) => x.id === i.id));
/** The circle item `i` is in, if any (desk/hub/core/waits.rs): its links in order, when it was found, whether its lead was told. */
const deskCircleOf = (i) => (deskProjOf(i)?.circles || []).find((c) => c.items.includes(i.id)) || null;
const deskSince = (ms) => (ms ? `Since ${clockAt(ms)} · ${ago(ms)}` : "");
const DESK_NTH = ["no", "one", "two", "three", "four", "five"];
/** A landing waiting on a git lock file a git that's gone left behind (#2055), as deskWaitsOn's box takes it: what it
 *  is, the file and when it was made, and `clearHtml` (Clear it), your one press for every item waiting on it. */
function deskLockWait(f, clearHtml) {
  const made = f.lock_at ? `made ${clockAt(f.lock_at)}, ` : "";
  return ["A git that stopped part-way left its lock file in the project's folder. Till it's gone, git can't change the folder, so nothing lands.",
    `${f.lock} · ${made}empty, and no program has it open`, `<div class="dk-acts">${clearHtml}</div>`];
}
/** What item `i` waits on, in a box, with the buttons that clear it (#250, the "How work lands" waits): a circle and
 *  its links to cut; or what stopped its landing, a failed check among them (Send back to fix, Show the output; Run the landing again only
 *  when Cue can name nothing in its way). "" when it waits on nothing. */
function deskWaitsOn(i) {
  const btn = (act, label, look = "", extra = "") => `<button class="btn small ${look}" data-desk-act="${act}" data-id="${esc(i.id)}"${extra}>${esc(label)}</button>`;
  const box = (text, sub, more = "", tag = "") => `<div class="dk-wo${tag ? " circle" : ""}"><div class="dk-wo-l">Waits on${tag ? `<span class="dk-wo-tag">${tag}</span>` : ""}</div><div class="dk-wo-t">${text}</div>${sub ? `<div class="dk-wo-s">${esc(sub)}</div>` : ""}${more}</div>`;
  const ref = (id) => { const it = deskItem(i.project, id); return `<a href="#" data-desk-item="${esc(id)}">#${esc(id)}</a>${it ? ` ${esc(deskShort(it.title))}` : ""}`; };
  // Send back, your words to its holder, only on an item that's yours to check (#435); "Send back to fix" is the same.
  const back = i.holder && deskToCheck(i) ? btn("send_back", "Send back") : "";
  const c = deskCircleOf(i);
  if (c) {
    const others = c.items.length - 1;
    const links = c.links.map((l) => `<div class="dk-wo-link"><span>#${esc(l.item)} waits on #${esc(l.on)} · ${esc(l.why)}</span><button class="btn small" data-desk-act="cut" data-id="${esc(l.item)}" data-on="${esc(l.on)}">Cut this link</button></div>`).join("");
    const found = c.at ? `Found at ${clockAt(c.at)} · ${c.told ? "the lead was told at once" : "no lead to tell: cut a link here"}` : "";
    return box(`Itself, through ${DESK_NTH[others] || others} other${others === 1 ? "" : "s"}. None can move until one link is cut.`, found, `<div class="dk-wo-loop">${esc(c.words)}</div>${links}${back ? `<div class="dk-acts">${back}</div>` : ""}`, "Circle");
  }
  // Queued after another item: "What's holding it up" on its page says so, with Start now / Put it before here.
  const f = i.finish;
  // In review: its pull request, and a way to it. It lands once that's merged; closed unmerged, it goes back.
  if (f?.step === "review" && f.pr) {
    const sub = f.wait || deskSince(f.at);
    return box(`${f.queue ? "Its pull request, through GitHub's merge queue" : "A review of its pull request"} · <a href="#" data-href="${esc(f.pr)}">${esc(f.pr.replace(/^https?:\/\//, ""))}</a>`, sub,
      `<div class="dk-acts"><a class="btn small primary" href="#" data-href="${esc(f.pr)}">Open the PR</a></div>`);
  }
  if (f?.step === "line" && f.lock) return box(...deskLockWait(f, btn("clear_lock", "Clear it", "primary")));
  if (!f?.question) return "";
  const q = esc(f.question);
  // Its landing's steps (#1127): what passed (not run again on a retry) and the command that failed, its first error lines.
  const ran = deskRanHtml(f);
  // Its work is on main already (its commit passed, or it stopped after it): to you to review as it is, not landed again.
  const landed = (f.ran || []).some((r) => r.step === "commit" && r.ok) || f.step === "after_failed" || ((f.step === "failed" || f.step === "rolled_back") && !!f.commit);
  const reviewB = landed ? [["to_review", "Review without landing again"]] : [];
  // With its steps kept: the bar at the foot of its chat (#1142), not here (deskCHowTo draws it there).
  const fold = (acts, more = "") => deskLandBar(i, f, landed, acts, more);
  // A check (the build, the new Cue starting) that failed: its holder fixes it; the output is its log. Or, when main
  // was what broke it and is fixed now, run again on main as it is (#343).
  if (f.step === "failed" || f.step === "rolled_back" || f.step === "check_failed") {
    const show = f.log ? btn("log_all", deskFinLogOpen.has(i.id) ? "Hide the output" : "Show the output") : "";
    if (ran) return fold([["fix_back", "Send back to fix"], ["rerun", "Run the landing again"], ...reviewB], f.log ? `<button class="dk-landlnk" data-desk-act="log_all" data-id="${esc(i.id)}">${deskFinLogOpen.has(i.id) ? "Hide the output" : "Show the output"}</button>` : "");
    return box(q, deskSince(f.at), `<div class="dk-acts">${btn("fix_back", "Send back to fix", "primary")}${btn("rerun", "Run the landing again")}${show}</div>`);
  }
  // Edits in the main folder already on its branch (#659): Clear and land, your one OK. Files that also hold another
  // session's edits are named and left alone.
  if (deskClearable(i)) {
    const names = (l) => l.length === 1 ? l[0] : `${l.slice(0, -1).join(", ")} and ${l[l.length - 1]}`;
    const one = f.clear.length === 1;
    const text = `Leftover edits in the main folder are in its way. ${esc(names(f.clear))} already ${one ? "has" : "have"} this item's changes.`;
    const keep = (f.clear_keep || []).map(([p, who]) => `${esc(p)} also has ${esc(who)}'s edits: left alone.`).join(" ");
    const how = `Clear and land saves ${one ? "its" : "each file's"} diff to work/, sets ${one ? "it" : "them"} back to main, and lands it.`;
    return box(text, deskSince(f.at), `${keep ? `<div class="dk-wo-s">${keep}</div>` : ""}<div class="dk-wo-s">${esc(how)}</div><div class="dk-acts">${btn("clear_land", "Clear and land", "primary")}${btn("fix_back", "Send back to fix")}</div>`);
  }
  // A word that mustn't go in, a clash with the main line: its holder's to fix.
  if (f.step === "word" || f.step === "conflict") return box(q, deskSince(f.at), `<div class="dk-acts">${btn("fix_back", "Send back to fix", "primary")}</div>`);
  // Its branch couldn't be pushed or its pull request opened (it says why), or the pull request was closed unmerged.
  if ((f.step === "pr_failed" || f.step === "pr_closed") && ran) return fold([["rerun", f.step === "pr_failed" ? "Run the landing again" : "Open a new pull request"], ...(back ? [["send_back", "Send back"]] : [])]);
  if (f.step === "pr_failed" || f.step === "pr_closed") return box(q, deskSince(f.at), `<div class="dk-acts">${btn("rerun", f.step === "pr_failed" ? "Run the landing again" : "Open a new pull request")}${back}</div>`);
  // A step after landing failed: run again, it carries on from that step; or reviewed as it is.
  if (f.step === "after_failed" && ran) return fold([["rerun", "Carry on from the failed step"], ...reviewB, ["fix_back", "Send back to fix"]]);
  if (f.step === "after_failed") return box(q, deskSince(f.at), `<div class="dk-acts">${btn("rerun", "Carry on from the failed step", "primary")}${btn("to_review", "Review without landing again")}${btn("fix_back", "Send back to fix")}</div>`);
  // Nothing Cue can name: a plain retry, said so.
  if (ran) return fold([["rerun", "Run the landing again"], ...reviewB, ...(back ? [["send_back", "Send back"]] : [])]);
  return box(q, deskSince(f.at), `<div class="dk-acts">${btn("rerun", "Run the landing again")}${landed ? btn("to_review", "Review without landing again") : ""}${back}</div><div class="dk-wo-s">A plain retry: nothing known is in its way.</div>`);
}
/** Items whose landing bar is open (#1142). */
const deskLandOpen = new Set();
/** What one failed step of a landing comes to, in plain words (#1142): `short` for the bar's line ("not sent to GitHub"),
 *  `detail` after it ("\"word\" is in NOTES.md"). */
function deskLandSaid(r) {
  const first = (t) => String(t || "").split("\n").find((l) => l.trim())?.trim() || "";
  if (r.step === "push") {
    const why = r.why || "", m = why.match(/"([^"]+)" in [0-9a-f]{6,}(?::\s*([^\s,;]+))?/);
    const priv = /must not go public|private/i.test(why);
    return { short: "not sent to GitHub", priv, detail: m ? `"${m[1]}" is in ${m[2] || "a commit"}` : priv ? "words that must stay private are in it" : first(why) };
  }
  if (r.step === "after") return { short: `${r.name || r.cmd || "a step after it landed"} failed`, detail: first(r.said) };
  if (r.step === "check") return { short: `its check${r.name ? ` "${r.name}"` : ""} failed`, detail: first(r.said) };
  if (r.step === "install") return { short: "installing it failed", detail: first(r.said) };
  return { short: `its ${DESK_RAN_PART[r.step]?.toLowerCase() || r.step} failed`, detail: first(r.said || r.why) };
}
/** A stopped landing with its steps kept, in the bar at the foot of its chat, like How to check (#1142, #1140's A):
 *  folded, one line ("Landed, but not sent to GitHub ▸ "word" is in NOTES.md") and one button, the first of `acts`
 *  ([act, label]), or Send back to fix when what stopped it is its holder's to fix (words that must stay private);
 *  opened in place, its steps, the failed command and its error, and the other choices as links. */
function deskLandBar(i, f, landed, acts, more = "") {
  const id = esc(i.id), bad = (f.ran || []).filter((r) => !r.ok), said = bad.map(deskLandSaid);
  let list = acts;
  if (said.some((x) => x.priv)) list = [list.find(([a]) => a === "fix_back") || ["fix_back", "Send back to fix"], ...list.filter(([a]) => a !== "fix_back")];
  const [first, ...rest] = list;
  const one = first ? `<span class="dkn-hcb"><button class="btn small dkn-hok" data-desk-act="${first[0]}" data-id="${id}">${esc(first[1])}</button></span>` : "";
  const short = said[0] ? `${landed ? "Landed, but" : "Not landed:"} ${said[0].short}` : landed ? "Landed ✓" : "Not landed yet";
  const cap = said[0] ? `${landed ? "Landed" : "Not landed"} · ${said[0].short}` : short;
  const tail = [said[0]?.detail, said.length > 1 ? `${said.slice(1).map((x) => x.short).join(", ")} too` : ""].filter(Boolean).join(" · ") || f.question || "";
  if (!deskLandOpen.has(i.id)) {
    return `<div class="dkn-hc fold dk-landbar" data-desk-land="${id}"><button class="dkn-hcw dkn-hco2" data-desk-act="land_fold" data-id="${id}" aria-expanded="false"><b>${esc(short)} ▸</b><span>${esc(tail)}</span></button>${one}</div>`;
  }
  const links = rest.map(([a, l]) => `<button class="dk-landlnk" data-desk-act="${a}" data-id="${id}">${esc(l)}</button>`).join('<span aria-hidden="true">·</span>');
  return `<div class="dkn-hc dk-landbar" data-desk-land="${id}"><div class="dkn-hct"><span class="dkn-hcc">${esc(cap)}</span>${one}<button class="dkn-hcf" data-desk-act="land_fold" data-id="${id}" aria-expanded="true">Fold ▾</button></div>${deskRanHtml(f)}${links || more ? `<div class="dk-landlnks">${links}${more}</div>` : ""}</div>`;
}
/** The quiet line in an item's chat once every step of its landing passed (#1142), in plain words (#1328): "Done: on
 *  main, sent to GitHub and installed · 9:06pm"; "" otherwise. It's news only till the chat moves on: gone once you
 *  write to its session `s` (sent or on its way) or the session's next turn starts. */
function deskLandedLine(i, s = null) {
  const ran = i?.finish?.ran || [];
  if (!ran.length || ran.some((r) => !r.ok) || !ran.some((r) => r.step === "commit")) return "";
  const at = Math.max(...ran.map((r) => r.at || 0));
  if (s && at) {
    if ((s.thread || []).some((e) => e.role === "you" && (e.at_ms || 0) > at)) return "";
    if (s.state === "working" && (s.since_ms || 0) > at) return "";
  }
  if ((deskPending.get(i.id) || []).some((p) => (p.at || 0) > at)) return "";
  const steps = new Set(ran.map((r) => r.step));
  const parts = ["on main", steps.has("push") && "sent to GitHub", i.finish.in_app === "window" ? "in the app, no install needed" : steps.has("install") && "installed"].filter(Boolean);
  const all = parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}` : parts[0];
  return `<div class="dk-landok"><i aria-hidden="true"></i><b>Done:</b><span> ${esc(all)}${at ? ` · ${esc(clockAt(at))}` : ""}</span></div>`;
}
/** Item finish `f`'s landing steps as they ran (#1127), one line each in order: ✓ passed, ✗ failed with the command it
 *  ran and its first error lines. "" when none were kept. */
const DESK_RAN_PART = { check: "Check", commit: "Commit", push: "Push", after: "After landing", install: "Install", review: "Review" };
function deskRanHtml(f) {
  const ran = f.ran || [];
  if (!ran.length) return "";
  const rows = ran.map((r) => {
    const what = `${DESK_RAN_PART[r.step] || esc(r.step)}${r.name ? ` · ${esc(r.name)}` : ""}`;
    if (r.ok) return `<li class="dk-ran ok"><span class="dk-ran-m">✓</span><span>${what}</span></li>`;
    const cmd = r.cmd && r.cmd !== r.name ? `<code class="dk-ran-cmd">${esc(r.cmd)}</code>` : "";
    const why = r.why ? `<span class="dk-ran-why">${esc(r.why)}</span>` : "";
    const said = r.said ? `<pre class="dk-ran-said">${esc(r.said)}</pre>` : "";
    return `<li class="dk-ran bad"><span class="dk-ran-m">✗</span><span>${what} ${why}${cmd}${said}</span></li>`;
  }).join("");
  return `<ul class="dk-ran-list">${rows}</ul>`;
}
/** An item's buttons, by where it is. */
const deskCanRestart = (i) => (i.state === "needs_resume" || i.stopped) && !!sessionOf(i.holder?.lead_sid || i.holder?.sid);

function deskItemActs(i, bare = false) {
  const b = (act, label, look = "") => `<button class="btn small ${look}" data-desk-act="${act}" data-id="${esc(i.id)}">${esc(label)}</button>`;
  if (deskBackFor === i.id) return deskBackHtml(i.id);
  // A feature nobody holds is only its pieces (#282): they're given out, not it.
  // With no session on it (`bare`, desk/c_item.js deskCItemNoSess): Drop this item in its ⋯ too, as its row's (#1147).
  const drop = bare && i.state !== "done" && i.state !== "dropped" ? deskDropMi(i) : "";
  if (deskFeat(i) && !i.holder) return drop && deskMore(i, drop) ? `<div class="dk-acts">${deskMore(i, drop)}</div>` : "";
  // What it waits on, and what clears that (#250): in place of a plain Try again.
  const wo = deskWaitsOn(i);
  // A stopped landing's bar (#1142) sits at the foot of its chat; only an item without one shows it here.
  if (wo && !bare && wo.includes("dk-landbar")) return "";
  // Pause and Park whatever it waits on (#1727).
  if (wo) return wo + deskMore(i, (deskClosed(i.project) ? "" : deskPauseParkMi(i)) + drop);
  // Waiting for install: nothing to try yet, so no Looks right (Send back stays: what it says can be wrong already).
  // On show: what answers its check (Send back) or reopens it. In its ⋯ menu: starting, parking, installing.
  const acts = deskInstallWait(i) ? (deskToCheck(i) ? b("send_back", "Send back") : "") : deskToCheck(i) ? (deskLooksSoon.has(i.id) ? "" : b("send_back", "Send back"))
    // Done by your pick on its mocks (#281): its build item says where it went (deskBuiltLink), nothing to undo here.
    // Reopen (#577): your words back to the session that did it, or a fresh one when it's closed or on other work.
    : i.state === "done" && !i.picked ? `<div class="dk-chk-after">${deskCommitLine(i)}</div>${i.holder ? b("reopen_closed", "Reopen") : ""}` : "";
  const give = !i.holder && !["done", "held", "paused"].includes(i.state) ? deskGive(i, "pane") : "";
  // Parked (#847): Start out as its main button, Drop this item in its ⋯ (its page's only: a row's has both).
  const start = i.state === "held" ? b("start_now", "Start", "primary") : "";
  const dots = deskMore(i, i.state === "held" ? drop : deskMoreItems(i) + drop);
  return acts || give || start || dots ? `<div class="dk-acts">${give}${start}${acts}${dots}</div>` : "";
}
/** What item `i`'s ⋯ menu holds (#669), by where it is: Start, Park, Put it before…, Resume, the install choices; ""
 *  when nothing fits (and when its page shows something else in their place: Send back's box, a feature's pieces, what
 *  it waits on). Its page and its row in the item list (#839) both draw their menu from here. */
function deskMoreItems(i) {
  if (deskBackFor === i.id || (deskFeat(i) && !i.holder) || deskWaitsOn(i)) return "";
  // Start, Park and the rest (#669): in its ⋯ menu, not a row of buttons always on show.
  const m = (act, label) => `<button role="menuitem" data-desk-act="${act}" data-id="${esc(i.id)}"><span>${esc(label)}</span></button>`;
  const mi = (html) => html.replace("<button ", '<button role="menuitem" ');
  const first = i.after && deskItem(i.project, i.after);
  // Pause (or Resume) and Park on every item not done or parked, whatever its state (#1727); Tell me when it lands
  // before them while it can still take one (#1761).
  const pp = deskNotifyMi(i) + deskPauseParkMi(i);
  return i.state === "done" ? ""
    : deskToCheck(i) ? pp
    : (i.state === "new" || i.state === "queued") && !i.holder && i.start_failed ? m("start_now", "Retry") + pp
    // Parked (#385): Start puts it back where it was (#1727); or drop it (#847).
    : i.state === "held" ? m("start_now", "Start") + deskDropMi(i)
    // Waiting for a free working folder (#401): its session starts on it now, without one.
    : deskCopyWaits(i) ? m("start_now", "Start now") + pp
    : i.state === "queued" ? m("start_now", "Start now") + (first ? m("put_before", `Put it before ${deskShort(first.title)}`) : "") + pp
    : i.state === "new" ? m("start_now", "Start now") + pp
    // Its holder's turn cut off (a crash, a quit) leaves it "working" with nobody on it: Resume wakes that same
    // session where it left off (#375).
    : deskCanRestart(i) && !i.paused ? m("start_now", "Resume") + pp
    : deskFinishing(i) && !i.paused && !i.park_due ? mi(deskInstallNow(i, "")) + mi(deskSkipInstall(i, "")) + pp
    // At work: Pause; paused: Resume (#982), as the lead's PAUSE: / RESUME: on it.
    : pp;
}
/** A row's ⋯ in the item list (#839, as asked): only Start now, Pause or Resume, Park, Start on a parked one, and
 *  Drop; the page's other choices (Put it before…, the install ones) stay on its page. Start now on every item nobody
 *  is at work on yet (new or queued, whatever it waits for), and to wake one whose session stopped mid-turn; Pause and
 *  Park on every item not done or parked, whatever its state (#982, #1727); Drop on any item not done. "" for a done one. */
function deskRowMoreItems(i) {
  if (i.state === "done" || i.state === "dropped") return "";
  // A row at work has Open, Tell me when it's done, Open its chat and Park (#2089, desk/tell_when.js).
  if (deskTellAtWork(i)) return deskTellRowMenu(i);
  const m = (act, label) => `<button role="menuitem" data-desk-act="${act}" data-id="${esc(i.id)}"><span>${esc(label)}</span></button>`;
  const start = i.state === "held" ? m("start_now", "Start")
    : i.state === "new" || i.state === "queued" ? m("start_now", "Start now")
    : deskCanRestart(i) && !i.paused ? m("start_now", "Start now") : "";
  return start + deskNotifyMi(i) + deskPauseParkMi(i) + deskDropMi(i);
}
/** Drop this item as a choice in an item's ⋯ (#847): two presses, as the button was; the first arms it ("Drop it",
 *  in red) and leaves the menu open (act.js deskAct). */
function deskDropMi(i) {
  const armed = deskDropArm === i.id;
  return `<button role="menuitem" class="dk-mi-drop${armed ? " armed" : ""}" data-desk-act="drop" data-id="${esc(i.id)}"><span>${armed ? "Drop it" : "Drop this item"}</span></button>`;
}
/** Whether `at` names an item's ⋯ menu: its page's ("more") or its row's in the item list ("rmore", #839); its way
 *  to land's menu ("way", #954) stays and shuts as those do. */
const deskMoreAt = (at) => at === "more" || at === "rmore" || at === "way";
/** An item's ⋯ button and, open, its menu of `items` (#669): placed as Give to…'s is (lead.js deskGivePlace), shut by
 *  Esc, a click outside it or any of its choices. "" with nothing in it. `at` "rmore" is a row's in the item list
 *  (#839): the quiet round ⋯, shown as you point at the row (desk-c.css). */
function deskMore(i, items, at = "more") {
  if (!items || deskClosed(i.project)) return "";
  const open = deskGiveFor?.id === i.id && deskGiveFor.at === at;
  if (open) queueMicrotask(deskGivePlace);
  const menu = open ? `<span class="dk-givemenu dk-moremenu" role="menu">${items}</span>` : "";
  const row = at === "rmore";
  const btn = row
    ? `<button class="dk-more-btn dkn-rmore" data-desk-more="${esc(i.id)}" data-at="rmore" aria-label="More" aria-haspopup="menu" aria-expanded="${open}"><svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg></button>`
    : `<button class="dk-more-btn dk-more" data-desk-more="${esc(i.id)}" aria-label="More" aria-haspopup="menu" aria-expanded="${open}"><svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg></button>`;
  return `<span class="dk-givewrap dk-morewrap${row ? " dkn-rwrap" : ""}">${btn}${menu}</span>`;
}
/** Which items' build logs are open in full (Show all), by id. */
const DESK_LOG_FOLD = 6;
const deskFinLogOpen = new Set();
/** A failed build's or start's log tail, under its item's bar: mono, folded to a few lines, Show all opens it (and it
 *  scrolls). Its last lines show folded. */
function deskFinLog(i) {
  const log = i.state === "needs_you" ? (i.finish?.log || "").trimEnd() : "";
  if (!log) return "";
  // Folded: its last lines, where a build says what went wrong.
  const lines = log.split("\n"), open = deskFinLogOpen.has(i.id), long = lines.length > DESK_LOG_FOLD;
  return `<pre class="dk-flog${open ? " open" : ""}">${esc(open ? log : lines.slice(-DESK_LOG_FOLD).join("\n"))}</pre>${long ? `<button class="dk-flog-more" data-desk-act="log_all" data-id="${esc(i.id)}">${open ? "Show less" : "Show all"}</button>` : ""}`;
}
/** An item's decisions as sentences: what was decided (its age at the right), why under it, then who and Undo. The
 *  same decision said again in a row is one entry marked "×N"; a click shows a long one in full. */
function deskDecList(list) {
  const rows = [];
  for (const c of list) {
    const last = rows[rows.length - 1];
    if (last && last.c.text === c.text && (last.c.why || "") === (c.why || "")) { last.n++; if (deskMs(c.at) >= deskMs(last.c.at)) last.c = c; }
    else rows.push({ c, n: 1 });
  }
  return `<div class="dk-decs">${rows.map(({ c, n }) => `<div class="dk-lr dk-dec dk-dl${deskLogOpen.has(c.id) ? " open" : ""}" data-desk-log-row="${esc(c.id)}">`
    + `<div class="dk-dl1"><span class="dk-d">${esc(c.text)}${n > 1 ? ` <span class="dk-x">×${n}</span>` : ""}</span><span class="dk-age">${ago(deskMs(c.at))} ago</span></div>`
    + (c.why ? `<div class="dk-w">${esc(c.why)}</div>` : "")
    + `<div class="dk-dl3">${c.by ? `<span class="dk-lby">by <b>${esc(c.by)}</b></span>` : ""}<span class="grow"></span><span class="dk-lu">${deskTickBox(c)}${deskUndoLink(c)}</span></div></div>`).join("")}</div>`;
}
