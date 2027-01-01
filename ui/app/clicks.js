// Cue UI app — a click anywhere in the window: the rules in their order (the first that takes it ends the walk),
// then the buttons that say what they do by data-act alone.

/** data-act buttons with nothing more specific above: by name, each with its element. */
const ACTS = {
  next: () => goNext(),
  "set-tab": (el) => { setTab = el.dataset.tab; try { localStorage.setItem("cue.setTab", setTab); } catch {} const b = document.querySelector(".sheet-body"); if (b) b.scrollTop = 0; renderMain(); },
  // A Desk chat's count line, or the panel's "N more in Activity ›": the Desk's Activity tab (desk/runs.js, #688).
  "desk-activity": () => deskOpenActivity(),
  "test-notify": () => invoke("test_notification").then(toast).catch((e) => toast(`Couldn't send: ${e}`)),
  "hear-needs-sound": () => invoke("hear_needs_sound").catch((e) => toast(`Couldn't play it: ${e}`)),
  "open-history": () => { view = "history"; sheet = null; renderMain(); },
  "shell-new": () => openShell(""),
  // "Not sent" for an agent's own screen (/login, /design-login): Cue's terminal, in its folder, running it.
  "run-here": (el) => openShell(el.dataset.cwd, { line: el.dataset.line }),
  // Hand-off note on Cue's hand-off band in a session's chat (chat/handoff_band.js, #1132): the note in Read.
  "hoff-note": (el) => readOpen(el.dataset.note, el.dataset.sid, sessionOf(el.dataset.sid)?.cwd || null),
  "open-search": () => openFind(),
  shells: () => toggleShellView(),
  "load-older": (el) => loadOlder(el.dataset.sid, false, true),
  "load-transcript": (el) => loadOlder(el.dataset.sid, true, true),
  "open-settings": () => { sheet = sheet === "settings" ? null : "settings"; extSections = null; renderMain(); },
  // Buttons that name a session, not a card (no data-id): the "!" cards, Send again, Move to Cue.
  "move-cue": (el) => el.dataset.why ? toast(`Move to Cue: ${el.dataset.why}`) : moveToCue(el.dataset.sid),
  // ⋯ → Move to terminal (chat/render.js moveOutItem): the menu closes, and Cue says where it went.
  "move-term": (el) => { moreFor = null; renderMain(); invoke("move_to_terminal", { sessionId: el.dataset.sid }).then(toast).catch((e) => toast(`Couldn't move it: ${e}`)); },
  "move-dismiss": () => { moving = null; renderMain(); },
  "delete-yes": () => deleteAnswer(true),
  "delete-no": () => deleteAnswer(false),
  // Close Desk's dialog (#1144, desk/lead.js).
  "desk-close-yes": () => deskCloseAnswer(true),
  "desk-close-no": () => deskCloseAnswer(false),
  "quit-go": () => quitAnswer(true),
  "quit-keep": () => quitAnswer(false),
  // Start now's warning on the Desk (#712): raise the limit and start, or keep waiting.
  "desk-full-raise": (el) => deskAct(el.dataset.id, "full_raise"),
  "desk-full-wait": (el) => deskAct(el.dataset.id, "full_wait"),
  "trust-start": () => trustAnswer(true),
  "trust-cancel": () => trustAnswer(false),
  "host-restart": () => hostRestart(),
  // A message a session didn't wake for (#857): a fresh session in its place, starting from its last reply with it.
  "fresh-send": (el) => invoke("handoff_fresh", { sessionId: el.dataset.sid, message: el.dataset.text }).then((r) => { if (r.session_id) setActive(null, r.session_id); toast(r.detail); }, (x) => toast(`Couldn't start it: ${x}`)),
  // A message a session is slow to start for or read (#1343, chat/render.js slowSending): closed with the message kept,
  // or started afresh with it.
  "slow-stop": (el) => invoke("slow_send", { sessionId: el.dataset.sid, again: false }).then(() => toast("Stopped it: your message is kept, Send again when you want"), (x) => toast(`Couldn't stop it: ${x}`)),
  "slow-again": (el) => invoke("slow_send", { sessionId: el.dataset.sid, again: true }).then(() => toast("Started it again with your message"), (x) => toast(`Couldn't send it again: ${x}`)),
  // A message still on its way (#1790, chat/render.js withCancel): Cue stops trying, its words back in the box.
  "cancel-send": (el) => cancelSend(el.dataset.sid, el.dataset.text, el.dataset.id),
  // A message that didn't go, let go (#2196): out of its chat, nothing sent.
  "dismiss-unsent": (el) => invoke("dismiss_unsent", { sessionId: el.dataset.sid, text: el.dataset.text, id: el.dataset.id || null }).then(renderMain).catch((x) => toast(`Couldn't dismiss it: ${x}`)),
  resend: (el) => invoke("send_to_session", { sessionId: el.dataset.sid, text: el.dataset.resend, images: [], now: false }).then((r) => toast(`Sent ${r}`)).catch((x) => toast(`Couldn't send: ${x}`)),
  "ran-again": (el) => ranAct(el, (who, r) => runLine(who, r.line, r.cwd, r.machine)),
  // The line and what it printed, as the card shows them.
  "ran-copy": (el) => ranAct(el, (who, r) => invoke("copy_text", { text: r.output ? `${r.line}\n${r.output}` : r.line }).then(() => toast("Copied"), () => toast("Couldn't copy"))),
  "ran-send": (el) => ranAct(el, (who, r) => invoke("send_to_session", { sessionId: who, text: ranAsMessage(r), images: [], now: false }).then((x) => toast(`Sent ${x}`)).catch((x) => toast(`Couldn't send: ${x}`))),
  "ran-term": (el) => ranAct(el, (who, r) => invoke("send_to_session", { sessionId: who, text: `! ${r.line}`, images: [], now: false }).then(() => toast("Typed into its terminal")).catch((x) => toast(`Couldn't: ${x}`))),
};
/** A "!" card's button: `run(session, entry)` for the line it shows, if Cue still has it. */
function ranAct(el, run) {
  const who = el.dataset.who, r = (ranLog.get(who) || [])[+el.dataset.n];
  return r && run(who, r);
}

/** data-act buttons on a card (data-id): what they do to its item. */
const ITEM_ACTS = {
  "form-send": (it) => formSend(it),
  "submit-answers": (it) => { const a = answersFor(it); return a && respond(it, { behavior: "allow", answers: a }); },
  // A folded question's Choose…: its whole card, where it is (the Board's Active pane).
  choose: (it) => setActive(it.id),
  back: (it) => invoke("send_to_back", { id: it.id }).catch((e) => toast(`Couldn't move it to the bottom: ${e}`)),
  allow: (it) => allow(it),
  deny: (it) => deny(it),
  send: (it) => submitText(it),
  commit: (it) => invoke("reply", { id: it.id, text: "Commit", images: [] }).then((r) => toast(`“Commit” ${r}`)).catch((e) => toast(`Couldn't send: ${e}`)),
  continue: (it) => invoke("reply", { id: it.id, text: "continue", images: [] }).then((r) => toast(`“continue” ${r}`)).catch((e) => toast(`Couldn't send: ${e}`)),
  go: (it) => goTo(it),
  "choose-option": (it, el) => invoke("choose_option", { id: it.id, n: +el.dataset.n }).catch((e) => toast(`Couldn't answer it: ${e}`)),
  dismiss: (it) => { cleared.add(it.id); return invoke("dismiss", { id: it.id }); },
  menu: (it) => { menuFor = menuFor === it.id ? null : it.id; renderMain(); },
  redirect: (it) => { redirectFor = it.id; renderMain(); document.querySelector(`[data-text="${CSS.escape(it.id)}"]`)?.focus(); },
};

/** The last rule: a data-act button, by its name (an insight's, one of ACTS, or one of its card's ITEM_ACTS).
 *  Pressing a pending card's button (but Dismiss and Send to back) makes that card the one shown. */
function clickAct(t) {
  const el = t.closest("[data-act]"), act = el?.dataset.act;
  if (act?.startsWith("ins-")) { insAct(act, el.dataset); return true; }
  if (act && Object.hasOwn(ACTS, act)) { ACTS[act](el); return true; }
  const it = el?.dataset.id ? findItem(el.dataset.id) : null;
  if (!act || !it) return false;
  if (it.status === "pending" && act !== "dismiss" && act !== "back") active = { id: it.id, sid: it.session_id };
  if (Object.hasOwn(ITEM_ACTS, act)) ITEM_ACTS[act](it, el);
  return true;
}

const CLICKS = [
  ...OVERLAY_CLOSERS, headViewClick, ...BTW_CLICKS, ...PROJECT_CLICKS, ...TERM_CLICKS, ...WATCH_CLICKS, ...QUEUE_CLICKS, ...SETUP_CLICKS,
  ...MORE_MENU_CLICKS, ...UPDATE_CLICKS, ...THREAD_CLICKS, ...LISTEN_CLICKS, ...READER_CLICKS, ...READ_CLICKS, ...BOX_CLICKS, ...DRAWER_CLICKS,
  ...FIND_CLICKS, ...CARD_CLICKS, ...MESSAGE_CLICKS, ...USAGE_CLICKS, ...SETTING_CLICKS, ...CHAT_FOOT_CLICKS, ...LIVE_CLICKS,
  ...START_CLICKS, ...PARKED_CLICKS, ...BOARD_CLICKS, clickAct,
];
/** The clicks of a session's chat, what's under it (its ask's card, the crew's tray, the box) and a picture opened
 *  from it, in CLICKS' order: the mini window's (mini.js), so its chat's buttons do what they do here. */
const CHAT_CLICKS = [
  ...OVERLAY_CLOSERS, ...WATCH_CLICKS, ...QUEUE_CLICKS, ...MORE_MENU_CLICKS, ...THREAD_CLICKS, ...LISTEN_CLICKS,
  ...READER_CLICKS, ...BOX_CLICKS, ...CARD_CLICKS, ...MESSAGE_CLICKS, ...USAGE_CLICKS, ...CHAT_FOOT_CLICKS, ...START_CLICKS,
  ...FOLD_CLICKS, ...ANSWER_CLICKS, clickAct,
];
