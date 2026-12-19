// Two ASKs in one lead reply (#1475): each answer goes under its own question, whichever you answer first and however
// (a picked choice, or your own words); an answer you typed is drawn as a picked one is, its words wrapping inside the
// chat; and once your answer reaches the lead, the line under its chat says it's replying, not that it waits on you.
import { test, expect, openDesk } from "./cue.mjs";

const Q1 = "What should a new machine mean?", Q2 = "Should I file the item about the first connection?";
const TYPED = "It worked after I connected by hand once. The first time you connect to a new machine it asks you to confirm you trust it and then to sign in, and nothing in the window can answer either of those.";

/** The lead's thread as Cue keeps it: its reply with two ASKs, the hub's ask lines, then each answer with Cue's word of
 *  it to the lead (`upTo`: how many of these rows, to stop just after an answer). */
const rows = (t) => [
  { role: "agent", text: `Two things.\n\nASK: ${Q1} | choices: Its own screen / Its own Desk\n\nASK: ${Q2} | choices: Yes / Not now` },
  { role: "agent", text: `asked: ${Q1}` },
  { role: "agent", text: `asked: ${Q2}` },
  { role: "you", text: "answered: Its own screen", decision: true },
  { role: "you", text: `Your ASK: ${Q1}\nThe answer: Its own screen`, cue: true },
  { role: "agent", text: "Got it: its own screen." },
  { role: "you", text: `answered: ${TYPED}`, decision: true },
  { role: "you", text: `Your ASK: ${Q2}\nThe answer: ${TYPED}`, cue: true },
  // Its reply to the typed answer, with a NOTE line Cue refused: its words to you show all the same.
  { role: "agent", text: "That's the cause: nothing to fix in the connection.\n\nNOTE: #9999 | Add to the mocks: the first connection asks to trust the machine." },
  { role: "you", text: "#9999 note not sent: no Desk has an item #9999", cue: true },
].map((e, n) => ({ ...e, at_ms: t + n * 1000 }));

async function replay(page, cue, upTo, state) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, [upTo, state, all]) => {
    const lead = st.sessions.find((s) => s.session_id === "lead");
    // Both asks answered or shown in its chat: none of the lead's open cards from the scenario.
    st.items = st.items.filter((i) => i.session_id !== "lead");
    lead.thread.push(...all.slice(0, upTo));
    lead.state = state;
    lead.since_ms = all[upTo - 1].at_ms;
  }, [upTo, state, rows(Date.now() - 10000)]);
  return page.locator(".dk-chat");
}

test("each of two asks shows its own answer, a typed one as a picked one is, wrapped (#1475)", async ({ page, cue }) => {
  const chat = await replay(page, cue, 10, "working");
  const asks = chat.locator(".cv-ask.mg.ask");
  // The lead's reply to your typed answer shows, though Cue refused the NOTE line in it.
  await expect(chat.locator(".cv-agent", { hasText: "That's the cause: nothing to fix in the connection." })).toHaveCount(1);
  await expect(chat.locator(".cv-agent").last()).toContainText("That's the cause");
  await expect(asks).toHaveCount(2);
  await expect(asks.nth(0).locator(".ask-q")).toHaveText(Q1);
  await expect(asks.nth(0).locator(".ask-ans")).toHaveText(/^Its own screen/);
  await expect(asks.nth(1).locator(".ask-q")).toHaveText(Q2);
  await expect(asks.nth(1).locator(".ask-ans")).toContainText(TYPED);
  // Neither answer is a line of its own, nor Cue's word of it to the lead.
  await expect(chat.locator(".cv-result.ask-done")).toHaveCount(0);
  await expect(chat).not.toContainText("Your ASK");
  // The typed answer: the picked one's size and weight, its words wrapped inside the chat, not cut off at its edge.
  const [picked, typed] = [asks.nth(0).locator(".ask-ans"), asks.nth(1).locator(".ask-ans")];
  for (const p of ["font-size", "font-weight", "font-family", "color"]) await expect(typed).toHaveCSS(p, await picked.evaluate((e, p) => getComputedStyle(e).getPropertyValue(p), p));
  const fit = await typed.evaluate((e) => { const c = e.closest(".dk-chat").getBoundingClientRect(), r = e.getBoundingClientRect(); return { lines: Math.round(r.height / parseFloat(getComputedStyle(e).lineHeight)), inside: r.right <= c.right + 0.5 }; });
  expect(fit.lines).toBeGreaterThan(1);
  expect(fit.inside).toBe(true);
  // Answered, said once (#1754): no tag on either.
  await expect(asks.locator(".mg-tag")).toHaveCount(0);
});

test("answered only the first ask: it shows under the first, the second still asks (#1475)", async ({ page, cue }) => {
  const chat = await replay(page, cue, 6, "waiting");
  const asks = chat.locator(".cv-ask.mg.ask");
  await expect(asks.nth(0).locator(".ask-ans")).toHaveText(/^Its own screen/);
  await expect(asks.nth(1).locator(".ask-ans")).toHaveCount(0);
  await expect(asks.nth(1).locator(".mg-tag")).toHaveText("Asks you");
  // Its tag in the head's own type.
  await expect(asks.nth(1).locator(".mg-tag")).toHaveCSS("text-transform", "none");
  await expect(asks.nth(1).locator(".mg-tag")).toHaveCSS("font-family", await asks.nth(1).locator(".mg-age").evaluate((e) => getComputedStyle(e).fontFamily));
});

test("just after your answer reaches the lead, the line under its chat says it's replying (#1475)", async ({ page, cue }) => {
  const chat = await replay(page, cue, 8, "waiting");
  const line = chat.locator(".cv-status");
  await expect(line).toContainText("Replying to your answer");
  await expect(line).not.toContainText("Waiting on you");
  // Its reply in: at its prompt again, waiting on you.
  await cue.change((st) => {
    const lead = st.sessions.find((s) => s.session_id === "lead");
    lead.thread.push({ role: "agent", text: "Filed it.", at_ms: Date.now() });
  });
  await expect(line).toContainText("Waiting on you for your reply");
});
