// A message of yours on its way to a session: where it is, in its own line, and the line under the chat meanwhile
// (hub/message_step.rs, hub/not_reading.rs, hub/still_starting.rs say which step). Moved out of chat/render.js.

/** Your message `e` on its way to session `sid`: where it is, from what Cue and the session's host said (#1345),
 *  not a guess: waiting its turn to start, starting, received, delivered (all of it in the session's input), or queued
 *  (handed to it mid-turn: it reads it at its next step). Read is it being taken. Cue keeps waiting and closes nothing;
 *  you can Cancel it (withCancel, #1790). Send again is for a session that has ended, or has it and minutes on hasn't
 *  started on it (#2039). Its line, as msgLine takes it; null when nothing has said where it is. Not reading: Cue
 *  starts it again itself once it's idle a few seconds (#1361). Compacting says so first (thread.js typedQueued). */
function slowSending(sid, e, text = e?.text) {
  if (e?.step === "queued") return { st: "queued", say: queuedSay(sessionOf(sid)), bare: true };
  const words = {
    waiting: "<b>Waiting to start</b> · Cue starts a few sessions at a time",
    starting: "<b>Starting it</b> · your message goes in once it's up",
    still_starting: "<b>Still starting</b> · your message goes in once it's up. Starting it again makes it begin from scratch",
    start_hook: "<b>Still starting</b> · it's waiting for a start hook (a script set up to run first) to finish. Your message goes in once that's done",
    connection: "<b>Waiting for the connection</b> · it goes once, when the connection to its machine is back",
    received: "<b>Received</b> · on its way into the session",
    not_reading: "<b>Not reading</b> · Cue starts it again if it stays idle",
    delivered: "<b>Delivered</b> · waiting for it to read it",
    not_started: "<b>The session has it</b> · it hasn't started on it",
    stuck: "<b>Not answering</b> · Cue started it again once, and won't again by itself. Your message is kept",
  }[e?.step];
  // Started again, it gets what it hadn't read: by your word where Cue won't do it by itself (#2039, #2162).
  const againBtn = sendAgainBtn(`data-act="slow-again" data-sid="${esc(sid)}"`);
  const again = { not_started: againBtn, ...Object.fromEntries(["still_starting", "start_hook", "stuck"].map((k) => [k, againBtn.replace(">Send again<", ">Start it again<")])) }[e?.step];
  const acts = again ? { acts: `${again} · ${cancelSendHtml(sid, text, e.msg_id || "")}` } : {};
  return words ? { st: "sending", note: words, bare: true, ...acts } : null;
}
/** The line under the chat of idle session `s` while a message of yours is on its way to it (#2162): what the message
 *  itself says, short; "" when none is, or it waits on your answer to a card (`it`). */
function onWayLine(it, s) {
  if (s?.state !== "waiting" || waitingFor(it, s) !== "your reply") return "";
  const e = (s?.thread || []).filter((x) => x.role === "you" && x.pending).at(-1);
  if (!e) return "";
  const say = { waiting: "Waiting to start", starting: "Starting", still_starting: "Still starting", start_hook: "Still starting", connection: "Waiting for the connection", stuck: "Not answering", not_started: "Hasn't started on your message" }[e.step] || "Your message is on its way";
  return `<div class="mg-status cv-status">${e.step === "stuck" || e.step === "not_started" ? "" : `<span class="dot-live"></span>`}<span class="cv-what">${esc(say)}</span></div>`;
}
