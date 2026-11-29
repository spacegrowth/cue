// A message handed to a session while it works (⌘↵, or Cue's own words to a lead at work) shows Queued only until it
// takes it in (#990): then it reads as any sent message ("You · 1m ago"), while the turn goes on, never Sending…
// Several messages that reached it during one turn are taken in as one; the hub settles each (sessions/delivery.rs
// taken), so each of them turns sent at once. In the Desk lead's chat and a session's chat.
import { test, expect, openDesk } from "./cue.mjs";

/** `cmd` answered as the hub does for a message handed to a session at work: in its thread at once, not yet taken
 *  (`pending`), the session still working. `sidOf`: the session it goes to, from its args. */
const handMidTurn = (cue, cmd, sidOf) => cue.override(cmd, (args, [sidSrc, lead]) => {
  const sid = (0, eval)(`(${sidSrc})`)(args);
  const s = CueBridge.world.state.sessions.find((x) => x.session_id === sid);
  s.state = "working";
  (s.thread ||= []).push({ role: "you", text: args.text, at_ms: Date.now(), images: [], pending: true });
  CueBridge.emit("state", CueBridge.world.snapshot());
  return lead ? { sid } : "queued: it reads this at its next step";
}, [sidOf.toString(), cmd === "desk_send"]);
/** Session `sid` takes in every message of yours it hadn't yet, mid-turn, as the hub records it: still working. */
const takenMidTurn = (cue, sid) => cue.change((st, sid) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  for (const e of s.thread) if (e.role === "you" && e.pending) { delete e.pending; e.delivery = [...(e.delivery || []), { at_ms: Date.now(), what: "taken: it took it mid-turn" }]; }
  s.state = "working";
}, sid);

/** Each of `texts`, sent in `pane` through `box`: one bubble each, Queued (never Sending) while not taken, then sent
 *  ("You · … ago") once taken, the session still at work. */
async function sentThenTaken(page, cue, pane, box, texts, sid) {
  for (const t of texts) {
    await box.fill(t);
    await box.press("Meta+Enter");
    await expect(pane.locator(".cv-you", { hasText: t })).toHaveCount(1);
  }
  for (const t of texts) await expect(pane.locator(".cv-you", { hasText: t }).locator(".msg-line")).toContainText("Queued");
  await expect(pane.locator(".msg-line.ml-sending")).toHaveCount(0);
  await takenMidTurn(cue, sid);
  for (const t of texts) {
    const line = pane.locator(".cv-you", { hasText: t }).locator(".msg-line");
    await expect(line).toContainText(/^You · .+ ago/);
    await expect(line).not.toContainText(/Sending|Queued/);
  }
  await expect(pane.locator(".cv-you.msg-sending, .cv-you.msg-queued")).toHaveCount(0);
}

test("the Desk lead's chat: messages sent while it works turn sent once it takes them in, mid-turn (#990)", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  const lead = await page.evaluate(() => deskOf("cue").lead.sid);
  await handMidTurn(cue, "desk_send", () => deskOf("cue").lead.sid);
  await page.evaluate(() => { deskOpen = null; deskTab = "lead"; renderMain(); });
  const box = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await sentThenTaken(page, cue, page.locator(".dk-chat"), box, ["And the footer too", "and the header"], lead);
});

test("a session's chat: messages sent while it works turn sent once it takes them in, mid-turn (#990)", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await handMidTurn(cue, "send_to_session", (a) => a.sessionId);
  await page.locator('.working[data-session="eng"]').first().click();
  const box = page.locator('.active-pane textarea[data-text="s:eng"]');
  await sentThenTaken(page, cue, page.locator(".active-pane"), box, ["use the new pool", "and log the retries"], "eng");
});
