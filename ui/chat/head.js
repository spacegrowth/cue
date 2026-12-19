// Cue UI chat — the one header over every chat (step 4 of docs/chat-surfaces-inventory.md): the Board's session and
// the Desk's session, item, lead and crew member pages draw it here, with no hover words anywhere in it.

/** A session's buttons at its header's right, the Board's and the Desk's: ⋯ (its menu), btw for a Claude, Pi or Codex session, Stop
 *  (faded while it isn't working), Close (faded while it can't be closed). `harness`: its agent, when the open card
 *  knows it before the session does. The Desk lead's chat has them too (#1200). */
function chatHeadActs(sid, s, closable, harness = s?.harness) {
  return `${moreMenu(sid, s, closable)}${s && btwWorks(harness) ? `<button class="btn btw-btn ${btwFor === sid ? "on" : ""}" data-act="btw" data-sid="${esc(sid)}">btw</button>` : ""}`
    + `${chatHeadStop(sid, s)}${chatHeadClose(sid, closable)}`;
}
/** Close at a chat header's right (#1233), always there as Stop is: faded and not pressable while the session works or
 *  asks you (svClosable), so it never comes and goes. Two clicks as everywhere (closeBtn): the armed "Close?" fits in
 *  the same button (a hidden "Close?" under its words, .hd-close::after, sets its width), so arming it moves nothing and the gap
 *  after Stop is the header's own 8px. */
function chatHeadClose(sid, closable) {
  const armed = closable && svCloseArm === sid;
  return `<button class="btn sx-close hd-close${armed ? " deny on" : ""}" data-sv="close" data-sid="${esc(sid)}"${closable ? "" : " disabled"}><span>${armed ? "Close?" : "Close"}</span></button>`;
}
/** Stop at a chat header's right (#1200), always in its place: full while session `s` works (Esc twice does the same),
 *  faded and not pressable otherwise, so it never comes and goes with each turn. Close after it does the same
 *  (chatHeadClose). `cls`: more classes (an item's "small"). */
const chatHeadStop = (sid, s, cls = "") => `<button class="btn deny hd-stop${cls ? ` ${esc(cls)}` : ""}" data-act="interrupt" data-sid="${esc(sid)}"${s?.state === "working" ? "" : " disabled"}>Stop</button>`;
/** The Board's variant (chat/pane.js paneArgs' `a`): its state's dot (the working green while it works, else ink; #865,
 *  the headers' option B), the tada while you wait to be told, the agent's letter, its name, the machine it runs on, the
 *  pill, its chips (an agent that needs you, Crew settings ▾, Compact or Fresh session ▾), Commit for a finished turn
 *  that changed files; at the right its buttons and the esc hint. The path and star line under it is subHead's. */
function chatHeadBoard(a) {
  const { it, s, sid, harness, project, pending, ch } = a;
  const closable = sid && svClosable({ sid, st: pending && it.kind !== "waiting" ? "asks" : s?.state || "idle" });
  return `<div class="ap-head">${s ? `<i class="ap-dot${s.state === "working" ? " w" : ""}" aria-hidden="true"></i>` : ""}${s?.watch_ms ? watchMark(project) : ""}${agentBadge(harness)}${nameHead(sid, project)}${sid ? itemNoHtml(sid) : ""}${a.pill}${sid ? agentChips(sid) + crewHead(sid) + titleChips(sid) : ""}${ch ? `<button class="btn small commit-btn" data-act="commit" data-id="${esc(it.id)}">Commit</button>` : ""}<span class="grow"></span>
      ${sid ? chatHeadActs(sid, s, closable, harness) : ""}${focus && s?.state !== "working" ? `<span class="esc-hint">esc</span>` : ""}</div>`;
}
/** The one header (#865, the headers' option B). On the Board (`board`, paneArgs' `a`): chatHeadBoard. On the Desk, the
 *  same for its four pages, a session's, an item's, the lead's (Dispatcher) and a crew member's: one line with its
 *  kind's icon, its kind ("Dispatcher", "Session", "Crew", "Task #12") and its name, where it stands in a few words
 *  (`state`, the turning mark with `turn`), its buttons at the right; then one quiet line (`meta`: what it's on, whose
 *  crew, who has the item). A session's page passes `sid` and its session `s` for the session's own buttons (as the
 *  Board has them); the others pass theirs as `acts`. `side`: quiet words at that line's right end, as the Board's folder
 *  sits under its buttons (the Desk lead's role and counts, #1030); on a narrow window they give way first. `item`: an
 *  item's page, whose buttons sit on their own line under the title. `renSid`: a page that passes its own buttons but
 *  whose name is a session's to rename all the same (the Desk lead's, #1495). */
function deskHead({ board, kind, mark, name, state = "", turn = false, meta = "", side = "", acts = "", sid = null, s = null, item = false, renSid = null, noHtml = null, cls = "" }) {
  if (board) return chatHeadBoard(board);
  if (sid) acts = chatHeadActs(sid, s, svClosable({ sid, st: s?.state || "idle" })) + acts;
  // A session's page, and the lead's: ✎ by its name renames it, as its row's does (#200); renaming, its name is the box.
  sid = sid || renSid;
  const ren = !sid ? "" : renaming === sid ? `<input class="rename-in dk-ren-in" data-text="rename:${esc(sid)}" maxlength="60" placeholder="Name this session" aria-label="Rename this session" spellcheck="false" value="${esc(draft(`rename:${sid}`).text)}"/>`
    : `<button class="rename-btn" data-rename="${esc(sid)}" aria-label="Rename this session">✎</button>`;
  // `noHtml`: the item number in its place (a Desk session's, a link to its item, #1729); else the session's own.
  const numHtml = noHtml ?? (sid && !item ? itemNoHtml(sid) : "");
  return `<div class="dkh${item ? " dkh-item" : ""}${cls ? ` ${esc(cls)}` : ""}" data-desk-head="${esc(kind)}"><div class="dkh-r"><h1 class="dkh-t">${deskKindIcon(kind)}<span class="dkh-k">${mark}</span><span class="dkh-sep">·</span>${renaming === sid && sid ? "" : `<span class="dkh-n">${name}</span>`}${numHtml}${ren}${state ? `<span class="dkh-st">${esc(state)}${turn ? DESK_TURN : ""}</span>` : ""}</h1><div class="dkh-acts">${acts}</div></div>${side ? `<div class="dkh-m dkh-m2"><span class="dkh-ml">${meta}</span><span class="dkh-side">${side}</span></div>` : `<div class="dkh-m">${meta || "&nbsp;"}</div>`}</div>`;
}
