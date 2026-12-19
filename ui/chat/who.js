// Cue UI — who said a message in a chat, and where it shows (#837): one rule for every chat. You see what you typed
// (your bubble) and what the AI wrote (its reply); everything Cue sends is Cue's: a quiet line, a card of its own, or
// in the Desk's Activity. Decided from the message's tags (the hub's `role`, `cue` and `kind`), never from its words;
// its words may only pick how Cue's message looks. A message from before the tags (no `cue` on it) is drawn as it
// always was (chat/render.js chatRowHtml).

/** Cue's kinds that keep a design of their own (docs/cue-messages.md "Kinds that keep their own design"): an item's
 *  hand-off card, the CREW card, another session's or Desk's band, your words on Cue's question. */
const CHAT_CUE_CARDS = new Set(["brief", "crew", "peer", "question"]);
/** The chats that move Cue's rows to their Activity tab (desk/runs.js): the Desk's lead, session and item chats. */
const CHAT_DESK_CHATS = new Set(["lead", "session", "item"]);
/** Who wrote message `e`: "you" (a message of yours without Cue's mark), "ai" (the agent's reply), or "cue" (one Cue
 *  sent: `cue` or a `kind` on it, as the hub marks a thread copy, a queued or a kept one; or another session's words
 *  Cue passed on, role "peer"). From its tags only. A queued or kept message may come without a role: it's yours-side. */
function chatFrom(e) {
  if (e?.role === "peer") return "cue";
  if (e && (e.role === "you" || e.role == null)) return e.cue || e.kind ? "cue" : "you";
  return "ai";
}
/** Cue's reply to the lead's own lines (a refusal, SHOW, Queued, a route's result: kind "answer"), or a change it saved
 *  for you at once (kind "saved", #1258): it starts no turn. */
const chatCueAnswer = (e) => chatFrom(e) === "cue" && (e.kind === "answer" || e.kind === "saved");
/** The turn reply `n` of thread `ex` answers (#837): the messages before its run of replies, back to the reply before
 *  them, their indexes oldest first. Cue's replies to the lead's lines (chatCueAnswer) are no part of a turn: a reply
 *  after one goes on with the turn before it. [] for a reply with no turn before it. */
function chatTurnOf(ex, n) {
  let i = n - 1;
  while (i >= 0 && (chatFrom(ex[i]) === "ai" || chatCueAnswer(ex[i]))) i--;
  const turn = [];
  for (; i >= 0 && chatFrom(ex[i]) !== "ai"; i--) if (!chatCueAnswer(ex[i])) turn.unshift(i);
  return turn;
}
/** The Desk lead's turns (#1338), by thread `ex` (kept while it's the same array): what each reply took in, paired
 *  first in, first out, as the lead takes them. A message waits in the lead's queue till it's free, so the thread's
 *  order isn't the lead's: Cue's answer to the lead's lines ("Queued #1332", "#1332 in full") is stamped as the lead's
 *  turn ends, while a message of yours sent during that turn is taken first. As Claude Code takes them: everything
 *  that was waiting when its last turn ended, as one; else (it was free) the first to come. Any message its delivery
 *  record says was taken a while before the reply (mid-turn) goes with that reply too. A reply with nothing waiting
 *  goes on with the turn before it. Your answers to its asks and messages that never went take no turn.
 *  { at: reply index → { turn: indexes oldest first, waiting: a message of yours was still waiting behind it },
 *  next: what its next turn takes }. */
const chatLeadMemo = new WeakMap();
/** How long a message waits, with no reply since, before Cue takes it that its turn had nothing to say (the lead's
 *  turns take seconds; a message of yours kept while it works goes the moment the turn ends). */
const LEAD_TURN_GAP_MS = 120_000;
function chatLeadTurns(ex) {
  const hit = chatLeadMemo.get(ex);
  if (hit) return hit;
  const asks = typeof chatAsks === "function" ? chatAsks(ex).asks : new Set();
  const takenAt = (e) => (e.delivery || []).find((d) => /^taken/.test(d.what || ""))?.at_ms ?? 0;
  const q = [], at = new Map(), together = new Set();
  // `prev`: the reply before, by its place in the thread (the thread is in the order Cue saw them).
  let last = { turn: [], waiting: false }, prev = -1;
  ex.forEach((e, n) => {
    if (e.role === "agent") {
      if (asks.has(n)) return;
      // One its delivery record says was taken after this reply isn't this turn's, wherever it is in the thread (#1370:
      // a message of yours stuck on its way, then sent again after Cue restarted the lead, reached it after one sent
      // later, so it went with the reply after, not this one).
      const later = (i) => takenAt(ex[i]) > e.at_ms;
      if (q.some((i) => !later(i))) {
        // Waiting when its last turn ended (sent before that reply), or taken mid-turn: all of them; else the first.
        const took = (i) => !later(i) && (i < prev || (takenAt(ex[i]) && takenAt(ex[i]) < e.at_ms - 1000));
        let k = q.findLastIndex(took) + 1;
        if (!k) k = q.findIndex((i) => !later(i)) + 1;
        while (k < q.length && together.has(q[k])) k++;
        const turn = q.slice(0, k).filter((i) => !later(i));
        q.splice(0, q.length, ...q.filter((i) => !turn.includes(i)));
        last = { turn, waiting: q.some((i) => chatFrom(ex[i]) === "you") };
      }
      prev = n;
      at.set(n, last);
      return;
    }
    if (e.decision || e.unsent) return;
    // A message that got no reply (a turn with nothing to say, or stopped) would pair every reply after it with the
    // message before its own. One that waited long with no reply since it, and something else comes: whichever turn
    // took it, it's the one that takes this too, so they go as one (`together`).
    const before = q.at(-1);
    if (before > prev && e.at_ms - ex[before].at_ms > LEAD_TURN_GAP_MS) together.add(n);
    q.push(n);
  });
  const waited = q.filter((i) => i < prev);
  const out = { at, next: waited.length ? waited : q.slice(0, 1) };
  chatLeadMemo.set(ex, out);
  return out;
}
/** The messages reply `n` of thread `ex` took in, as the hub stamped it as it was noted (#1439, sessions/answers.rs:
 *  `answers` and `took`, their moments), never guessed: their indexes, oldest first. null for a reply with no stamp
 *  (saved before it), or whose messages aren't in `ex` (on an earlier page). */
function chatTook(ex, n) {
  const e = ex[n];
  if (!e?.answers) return null;
  const turn = (e.took || []).map((t) => ex.findIndex((x) => x.at_ms === t && x.role !== "agent")).filter((i) => i >= 0 && i < n);
  return turn.length ? turn : null;
}
/** Whether reply `n` of thread `ex` answers a turn Cue started: its turn (chatTurnOf) is all Cue's, by the tags (a
 *  notice, a session's question, another Desk's band…). Such a turn goes to the lead's Activity whole, every reply in
 *  it with it; a turn with any message of yours stays in the chat. */
function chatCueTurn(ex, n) {
  const turn = chatTurnOf(ex, n);
  return turn.length > 0 && turn.every((i) => chatFrom(ex[i]) === "cue");
}
/** Session `s`'s prompt, as a one-line place shows it (a card, a starred or later row, the line under a chat while it
 *  works): "" when the turn's prompt is a message of Cue's (#1440, docs/reviews/notice-flow-review.md fix 6). Those
 *  places say what the session does, never quote Cue's notice as if you had asked it. Whose it is comes from the
 *  thread's copy of it, by its tags (chatFrom): the newest your-side message with the same words. */
function chatPromptOf(s) {
  const p = String(s?.prompt ?? "");
  const words = (t) => deskSaid(t).replace(/\s+/g, " ").trim();
  const w = words(p);
  if (!w) return "";
  const same = (t) => { const x = words(t); return x === w || (Math.min(x.length, w.length) >= 20 && (x.startsWith(w) || w.startsWith(x))); };
  const m = (s.thread || []).findLast((e) => e && e.role !== "agent" && same(e.text));
  return m && chatFrom(m) === "cue" ? "" : p;
}
/** Whether session `s` is mid-turn on work `chat` doesn't show (#1463): its turn began on nothing in thread `ex` (a
 *  background step's finish, a teammate's report), or on a message of Cue's that this chat leaves for Activity (a Cue
 *  notice to the lead; any of Cue's in the Desk's chats). The message that began it is the newest one taken after the
 *  reply before the turn and by its start; with no reply before it, nothing is known: false. Compacting says so itself.
 *  A turn that took any message tagged with your request (`reqs`) is never busy elsewhere. */
function chatBusyElsewhere(s, ex, chat) {
  if (s?.state !== "working" || s.compacting_ms || !Array.isArray(ex)) return false;
  const from = s.since_ms || 0;
  const before = ex.reduce((m, e) => (e?.role === "agent" && e.at_ms < from ? Math.max(m, e.at_ms) : m), 0);
  if (!before) return false;
  const took = (e) => e && e.role !== "agent" && !e.pending && !e.unsent && msgTaken(e) > before && msgTaken(e) <= from + 5000;
  // A turn that took a message carrying your request's tag (#1534: Cue's answer to the lead's SHOW, a refusal, your
  // answer passed on) works on your request: not something else, whoever began it.
  if (ex.some((e) => took(e) && e.reqs?.length)) return false;
  const began = ex.findLast((e) => took(e) && !chatCueAnswer(e));
  if (!began) return true;
  const yours = chatFrom(began) === "you" || (typeof cueMsgOf === "function" && cueMsgOf(began.text)?.tag === "Your words");
  return !yours && chatPlace(began, chat) === "activity";
}
/** The kind of Cue's message `e` (the hub's `kind`); a marked one saved before kinds is a "notice". "" for one that
 *  isn't Cue's. */
const chatCueKind = (e) => (chatFrom(e) !== "cue" ? "" : e.role === "peer" ? "peer" : e.kind || "notice");
/** Where message `e` shows in `chat` ("lead" | "session" | "item" | "board" | "crew"): "bubble" (yours), "reply" (the
 *  AI's), "card" (Cue's with a design of its own), "activity" (Cue's, out of a Desk chat into its Activity tab, as
 *  desk/runs.js moves them) or "line" (Cue's quiet line). Another session's or Desk's band stays in every chat but the
 *  lead's; in the Desk's chats the hand-off and CREW cards, and a session's question for the lead (its TO LEAD card, the lead's answer
 *  under it), go to Activity with Cue's other rows. */
function chatPlace(e, chat) {
  const from = chatFrom(e);
  if (from === "you") return "bubble";
  if (from === "ai") return "reply";
  const kind = chatCueKind(e);
  // Another Desk's band: Activity's in the lead's chat (that chat holds only your words and the lead's answers to
  // them), its band anywhere else.
  if (kind === "peer") return chat === "lead" ? "activity" : "card";
  // A change the lead saved at once for you (#1258), with its Undo, is Activity's too (#1286): the lead's chat holds
  // only messages between Desks (#1199).
  if (CHAT_DESK_CHATS.has(chat)) return "activity";
  return CHAT_CUE_CARDS.has(kind) ? "card" : "line";
}
/** Kept message `h` as its row reads it (render.js chatWaitRows), its words now `text` (without the Desk's blocks, and
 *  without the sessions' words for a lead, which go apart): Cue's parts of it (the hub's cue_parts) read the same way, so
 *  Cue's words still in it stay Cue's (#1725: a band from another Desk's lead or the Desk's changes kept with a session's
 *  words for the lead were drawn as yours), whatever summary the lead's block carried when each was kept. */
function chatKeptCue(h, text) {
  const plainOf = (p) => {
    const r = typeof deskRelaySplit === "function" && deskRelaySplit(p);
    return r ? r.yours : deskSaid(p).trim();
  };
  return { ...h, text, cue_parts: (h.cue_parts || []).map(plainOf).filter((p) => p && text.includes(p)) };
}
