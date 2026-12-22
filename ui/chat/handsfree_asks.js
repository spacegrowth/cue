// Cue UI chat — Hands-free answers permission prompts by voice (#1918). While hands-free is on (the headset on the
// Desk lead's line, chat/handsfree.js; never in read only), each prompt waiting on you, from any session (Claude
// Code, Pi or Codex, a crew member's too) and each step Ask me before held, is read aloud in a few plain words
// ("Bug 12 wants to run the tests. Allow?"), one at a time, oldest first, before the lead's next reply. Then it
// listens: "allow" (all you say) answers that one prompt as its Allow button does, "deny" or "no" as its Deny button
// does; anything else, or nothing for a while, leaves it on screen for you. It's never allowed without "allow" heard
// as the whole answer. What you say here never goes in the box. A prompt you're mid-sentence over waits till you've
// sent. One Cue can't answer (a prompt in a session's terminal) is read, said to be answered there, and passed over.
const HF_ASK_WAIT_MS = 10000;   // after "Allow?", this long with nothing said: left on screen

/** Every prompt hands-free reads, oldest first: sessions' permissions (state.items: "permission", and "terminal",
 *  a prompt in its terminal Cue can't answer) and Ask me before's held steps (each Desk's `held`). `key` is the
 *  prompt's own; `it` or `held` what it is. */
function hfAsksWaiting() {
  const items = state.items.filter((it) => actionableRequest(it) && (it.kind === "permission" || inTerminal(it)))
    .map((it) => ({ key: `i:${it.id}`, at: it.created_ms || 0, it }));
  const held = (state.desk?.projects || []).flatMap((d) => (d.held || []).map((h) => ({ key: `h:${h.id}`, at: deskMs(h.at), held: h })));
  return [...items, ...held].sort((a, b) => a.at - b.at);
}
/** Whether prompt `a` is still waiting on you. */
const hfAskLive = (a) => hfAsksWaiting().some((x) => x.key === a.key);

const hfLast = (p) => String(p || "").replace(/\/+$/, "").split("/").pop().replace(/\.[A-Za-z]\w{0,7}$/, "");
const hfLower = (s) => s.charAt(0).toLowerCase() + s.slice(1);
/** A word of a command, to hear: a web address by its site, a path by its last part, else as it is. */
function hfWord(w) {
  if (/^[a-z]+:\/\//i.test(w)) { try { return new URL(w).hostname.replace(/^www\./, ""); } catch { return ""; } }
  return w.includes("/") ? hfLast(w) : w;
}
/** A command in a few words to hear: its first part (before &&, |, ;), without settings, flags and quotes, a path by
 *  its last part ("scripts/release.sh 1.2" → "release 1.2"); 8 words at most. */
function hfCmdWords(cmd) {
  const first = String(cmd || "").split(/\s*(?:&&|\|\||[|;\n])\s*/).find((p) => p.trim()) || "";
  const words = first.trim().split(/\s+/).filter((w) => w && !/^\w+=/.test(w) && !/^-/.test(w))
    .map((w) => w.replace(/^["'`]+|["'`]+$/g, "")).map(hfWord).filter(Boolean);
  return words.slice(0, 8).join(" ") || "a command";
}
/** What a command is for, said: its reason when it's short ("Run the tests" → "run the tests"), else the command. */
function hfRunWords(i) {
  const why = typeof i.description === "string" ? plain(i.description).replace(/[.!]+$/, "") : "";
  if (why && why.length <= 80 && /^(?:run|start|build|install|check|list|show|push|delete|remove|create|make|open|stop|fetch|update|commit|test|release|publish|deploy|move|copy|rename|search|find|read|clean)\b/i.test(why)) return hfLower(why);
  const net = i.networkApprovalContext ? "reach the internet to " : "";
  return `${net}run ${hfCmdWords(i.command)}`;
}
/** What a session's permission `it` wants, in plain words after "wants to" (or a whole phrase for a plan). Every
 *  kind Cue shows: Claude Code's tools (Bash, Edit, MultiEdit, Write, NotebookEdit, Read, Glob, Grep, WebFetch,
 *  WebSearch, Task, Skill, an MCP server's tools, ExitPlanMode), Pi's (bash, edit, write, read…, lower case), and
 *  Codex's (a command, apply_patch, Permissions: more access). */
function hfWants(it) {
  const i = it.tool_input || {}, file = hfLast(i.file_path || i.path || i.notebook_path || "") || "a file";
  const t = tool(it);
  if (t === "bash") return `wants to ${hfRunWords(i)}`;
  if (t === "edit" || t === "multiedit") return `wants to edit ${file}`;
  if (t === "write") return `wants to write ${file}`;
  if (t === "notebookedit") return `wants to edit the notebook ${file}`;
  if (t === "apply_patch") { const fs = (i.files || [i.file_path]).filter(Boolean); return fs.length > 1 ? `wants to edit ${hfLast(fs[0])} and ${fs.length - 1} more file${fs.length > 2 ? "s" : ""}` : `wants to edit ${hfLast(fs[0]) || "files"}`; }
  if (t === "read") return `wants to read ${file}`;
  if (t === "glob" || t === "grep" || t === "ls") return "wants to look through files";
  if (t === "webfetch") { let host = ""; try { host = new URL(i.url).hostname.replace(/^www\./, ""); } catch {} return `wants to open a web page${host ? ` on ${host}` : ""}`; }
  if (t === "websearch") return `wants to search the web${i.query ? ` for ${plain(i.query)}` : ""}`;
  if (t === "task" || t === "agent") return `wants to start an agent${i.description ? ` to ${hfLower(plain(i.description))}` : ""}`;
  if (t === "skill") return `wants to use the ${String(i.skill || i.command || "").replace(/[:_-]+/g, " ").trim() || "a"} skill`;
  if (t === "exitplanmode") return `has a plan ready${typeof i.plan === "string" && plain(firstLine(i.plan)) ? `: ${plain(firstLine(i.plan)).split(" ").slice(0, 12).join(" ")}` : ""}`;
  if (t === "permissions") return `wants more access${i.description ? `: ${plain(i.description)}` : ""}`;
  const mcp = /^mcp__(.+?)__(.+)$/.exec(it.tool_name || "");
  if (mcp) return `wants to use ${mcp[2].replace(/[_-]+/g, " ")} from ${mcp[1].replace(/[_-]+/g, " ")}`;
  return `wants to use ${String(it.tool_name || "a tool").replace(/[_-]+/g, " ")}`;
}
/** Who asks: the session by its name; a crew member's ask by its name too ("Bug 12's parser-tests"). */
function hfAsker(it) {
  const name = nameOf(it.session_id, it.project);
  return it.agent_name ? `${name}'s ${it.agent_name}` : name;
}
/** What hands-free says of prompt `a`: who, what in plain words, "This can't be undone." for a step Ask me before
 *  holds (a push to main, a release, a delete), then "Allow?"; for one in its terminal, that it's answered there. */
function hfAskWords(a) {
  if (a.held) return `${a.held.who || deskHolderName(a.held.sid)} wants to ${a.held.what}. This can't be undone. Allow?`;
  const it = a.it;
  if (inTerminal(it)) return `${hfAsker(it)} asks something in its terminal. Answer it there.`;
  return `${hfAsker(it)} ${hfWants(it)}.${it.one_way ? " This can't be undone." : ""} Allow?`;
}
/** Your answer, from all you said: "allow" only for allow (with "it", "yes" or "please" around it at most), "deny"
 *  for deny, no or don't allow; "unclear" for anything else; "" for nothing. */
function hfAnswerOf(said) {
  const t = String(said || "").toLowerCase().replace(/[’]/g, "'").replace(/[^\p{L}\p{N}' ]+/gu, " ").replace(/\s+/g, " ").trim();
  if (!t) return "";
  if (/^(?:yes )?allow(?: it)?(?: please)?$/.test(t)) return "allow";
  if (/^(?:no|nope|deny|deny it|no deny|no deny it|don't allow|do not allow|don't allow it|do not allow it)(?: please)?$/.test(t)) return "deny";
  return "unclear";
}

/** Each hands-free redraw (handsFreeTick): the next prompt not yet read is read now, unless it's reading, waiting
 *  for an answer, or you're mid-sentence (words in the box). True when the tick is over (a prompt is the thing now). */
function hfAskTick(h) {
  if (h.phase === "answer") { if (h.ask?.stage === "listen" && !hfAskLive(h.ask)) hfAskGone(h); return true; }
  if (h.phase === "read" || (h.phase === "listen" && draft(h.key).text.trim())) return false;
  const next = hfAsksWaiting().find((a) => !h.asked.has(a.key));
  if (!next) return false;
  h.asked.add(next.key);
  hfMicOff();
  h.ask = { ...next, stage: next.it && inTerminal(next.it) ? "told" : "q", heard: "", prev: "" };
  hfAskSay(h, hfAskWords(next));
  return true;
}
/** Says `words` (as Listen reads a reply, its end coming back through handsFreeReadDone). */
function hfAskSay(h, words) {
  h.phase = "read";
  listenPlay(h.sid, `hfask:${h.ask.key}:${h.ask.stage}`, false, 0, `<p>${esc(words)}</p>`, true);
}
/** Its words were said (handsFreeReadDone): after "Allow?", listen for the answer; after the rest, on with the next
 *  thing. True when it goes on listening here. */
function hfAskReadDone(h) {
  if (h.ask?.stage !== "q") { h.ask = null; return false; }
  // Answered on screen while it was being read: nothing to ask.
  if (!hfAskLive(h.ask)) { h.ask = null; return false; }
  h.phase = "answer";
  h.ask.stage = "listen";
  invoke("music_hold").catch(() => {});
  if (!h.micBusy) hfAskMicOn(h);
  clearTimeout(h.askT);
  h.askT = setTimeout(() => hfAskSettle(h), HF_ASK_WAIT_MS);
  renderMain();
  return true;
}
/** The mic on for an answer: its words come to handsFreeAskHeard, never into the box. */
function hfAskMicOn(h) {
  h.mic = h.micBusy = true;
  dictating = { ...dictationFor(h.key, true), ask: true };
  dictateStart().catch((e) => { dictating = null; h.mic = h.micBusy = false; handsFreeEnd(`the mic couldn't start (${e})`); });
}
/** The mic heard `text` while it waits for an answer: judged once you've stopped a moment. */
function handsFreeAskHeard(text) {
  const h = handsFree;
  if (!h || h.phase !== "answer" || h.ask?.stage !== "listen") return;
  h.ask.heard = [h.ask.prev, text].filter((x) => String(x || "").trim()).join(" ");
  clearTimeout(h.askT);
  h.askT = setTimeout(() => hfAskSettle(h), HF_SETTLE_MS);
}
/** The mic's helper quit while it waits for an answer (handsFreeMicDone): what it heard is the answer; with
 *  nothing heard yet, or an earlier helper's end, it listens again. */
function hfAskMicDone(h, own) {
  if (h.ask?.stage !== "listen") return;
  if (own && h.ask.heard.trim()) { clearTimeout(h.askT); return hfAskSettle(h); }
  h.ask.prev = h.ask.heard;
  hfAskMicOn(h);
}
/** Answered on screen (or gone) while it listened: the mic off, on with the next thing, nothing said. */
function hfAskGone(h) {
  clearTimeout(h.askT);
  hfMicOff();
  h.ask = null;
  h.phase = "read";
  handsFreeReadDone();
}
/** The answer is in (or the wait is over): allow or deny sent as its buttons send them; anything else leaves it.
 *  Then a word to say what happened. */
async function hfAskSettle(h) {
  if (handsFree !== h || h.phase !== "answer" || h.ask?.stage !== "listen") return;
  clearTimeout(h.askT);
  hfMicOff();
  const a = h.ask, verdict = hfAnswerOf(a.heard);
  a.stage = "sending";
  if (!hfAskLive(a)) return hfAskGone(h);
  let said = "Left on screen.";
  if (verdict === "allow" || verdict === "deny") {
    const ok = await hfAskSend(a, verdict === "allow");
    said = ok ? (verdict === "allow" ? "Allowed." : "Denied.") : "Couldn't answer it here. It's on screen.";
  }
  if (handsFree !== h) return;
  a.stage = "done";
  hfAskSay(h, said);
}
/** Prompt `a` answered as its own buttons answer it: a session's Allow or Deny (board.js respond), a held step's
 *  Allow or No (desk/away.js deskHeldAnswer). */
async function hfAskSend(a, yes) {
  if (a.held) { await deskHeldAnswer(a.held.id, yes); return true; }
  return !!(await (yes ? allow(a.it) : deny(a.it)));
}
