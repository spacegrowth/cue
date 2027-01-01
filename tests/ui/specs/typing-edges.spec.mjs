// Typing to sessions when something goes wrong, as the window shows it: a send or reply that fails comes back to
// its box, a message Cue is still watching or that didn't go through says so (with Send again), a kept message
// that couldn't be sent says why, ⌘↵ with nothing typed sends the kept one, and blank or " /" messages.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
const openWorking = (page, sid) => page.locator(`.working[data-session="${sid}"]`).first().click();
/** Session `sid`'s last message of yours, changed by `fields` (as the hub's state says it after a look). */
const markLastYours = (cue, sid, fields) => cue.change((st, [sid, fields]) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  Object.assign(s.thread.filter((e) => e.role === "you").pop(), fields);
}, [sid, fields]);

test.beforeEach(async ({ cue }) => { await cue.open("board-waiting"); });

test("A reply that fails comes back to its box and says why", async ({ cue, page }) => {
  await cue.override("reply", () => { throw "tmux pane %1 is gone"; });
  await openCard(page, "n1");
  await box(page, "relay").pressSequentially("carry it over");
  await box(page, "relay").press("Enter");
  await expect(page.locator(".toast")).toContainText("Couldn't send: tmux pane %1 is gone");
  await expect(box(page, "relay")).toHaveValue("carry it over");
  await expect(page.locator('.nrow[data-big="n1"]')).toHaveCount(1);
});

test("⌘↵ that fails keeps the message in the box", async ({ cue, page }) => {
  await cue.override("send_to_session", () => { throw "tmux pane is gone"; });
  await openWorking(page, "alerts");
  await box(page, "alerts").pressSequentially("stop, check the retries");
  await box(page, "alerts").press("Meta+Enter");
  await expect(page.locator(".toast")).toContainText("Couldn't send: tmux pane is gone");
  await expect(box(page, "alerts")).toHaveValue("stop, check the retries");
});

test("Only spaces and newlines: Enter sends nothing to a working session", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await box(page, "eng").pressSequentially("   ");
  await box(page, "eng").press("Shift+Enter");
  await box(page, "eng").press("Enter");
  await expect(page.locator(".active-pane .btn.send")).toBeDisabled();
  expect(await cue.calls("send_to_session")).toEqual([]);
});

test("A message that starts with \" /\" goes with its space, as a message", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await box(page, "eng").pressSequentially(" /reomte is a typo");
  await box(page, "eng").press("Enter");
  expect((await cue.called("send_to_session", { sessionId: "eng" })).args.text).toBe(" /reomte is a typo");
});

test("A message Cue is still watching says it's waiting for it to take it", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, at_ms: Date.now() });
  await expect(page.locator(".active-pane .cv-you.pending").last()).toContainText("◌ Sending…");
});

test("A message that didn't go through offers Send again, which sends it", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { unsent: true });
  const again = page.locator('.active-pane .cv-you.unsent button[data-act="resend"]').last();
  const text = await again.getAttribute("data-resend");
  await again.click();
  expect((await cue.called("send_to_session", { sessionId: "relay" })).args).toMatchObject({ text, now: false });
});

test("A message that didn't go says why, as its agent said, and still offers Send again (#1125)", async ({ cue, page }) => {
  await openCard(page, "n1");
  const t = Date.now();
  await markLastYours(cue, "relay", { unsent: true, delivery: [{ at_ms: t, what: "handed to it directly" }, { at_ms: t, what: "not taken: Codex refused the message" }] });
  const row = page.locator(".active-pane .cv-you.unsent").last();
  await expect(row).toContainText("Codex refused the message");
  await expect(row).not.toContainText("may have run as a command");
  await expect(row.locator('button[data-act="resend"]')).toBeVisible();
});

test("A message the session didn't wake for says so and offers Try again and Send to a fresh session", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { unsent: true, no_wake: true });
  const row = page.locator(".active-pane .cv-you.unsent").last();
  await expect(row).toContainText("didn't wake");
  await expect(row).toContainText("your message is kept here");
  await expect(row).not.toContainText("Sending…");
  const again = row.locator('button[data-act="resend"]');
  await expect(again).toHaveText("Try again");
  const text = await again.getAttribute("data-resend");
  await again.click();
  expect((await cue.called("send_to_session", { sessionId: "relay" })).args).toMatchObject({ text, now: false });
  await row.locator('button[data-act="fresh-send"]').click();
  expect((await cue.called("handoff_fresh", { sessionId: "relay" })).args).toMatchObject({ message: text });
});

test("A message on its way says where it is, with only Cancel to press and no stray separator", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "starting" });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Starting it · your message goes in once it's up");
  await expect(row).not.toContainText("didn't wake");
  for (const [step, words] of [["received", "Received · on its way into the session"], ["delivered", "Delivered · waiting for it to read it"]]) {
    await markLastYours(cue, "relay", { pending: true, step });
    await expect(row).toContainText(words);
    // Send again is only for a session that has really ended: while it's on its way only Cancel (#1790, once it has
    // been on its way a few seconds), and no "·" after.
    await expect(row.locator('button:not([data-act="cancel-send"])')).toHaveCount(0);
    await expect(row.locator(".ml-mark")).toHaveCount(0);
    expect((await row.locator(".msg-line").innerText()).trim().endsWith("·")).toBe(false);
  }
});

test("A message all in a session that is being started again says Starting it, not Delivered (#1468)", async ({ cue, page }) => {
  await openCard(page, "n1");
  // Its host has all of it in the new process's input, which is still loading: the hub keeps it at "starting".
  await markLastYours(cue, "relay", { pending: true, step: "starting", all_in: true, delivery: [{ at_ms: Date.now(), what: "all in its input, but it's still being started: it reads it once it's up" }] });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Starting it · your message goes in once it's up");
  await expect(row).not.toContainText("Delivered");
  await expect(row).not.toContainText("waiting for it to read it");
  await expect(row.locator('button:not([data-act="cancel-send"])')).toHaveCount(0);
});

test("A message handed to a busy session says Queued and never offers Send again", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "queued" });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Queued · goes in at its next step");
  await expect(row).not.toContainText("Received");
  await expect(row.locator('button[data-act="slow-again"], button[data-act="resend"]')).toHaveCount(0);
  await expect(row.locator(".ml-sep")).toHaveCount(0);
});

test("A message to a session that isn't reading says Cue starts it again, with only Cancel to press (#1361, #1790)", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "not_reading" });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Not reading · Cue starts it again if it stays idle");
  await expect(row.locator('button:not([data-act="cancel-send"])')).toHaveCount(0);
});

test("A message the session has but hasn't started on says so, with Send again and Cancel (#2039)", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "not_started", at_ms: Date.now() - 2 * 60_000 });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("The session has it · it hasn't started on it");
  await expect(row.locator(".ml-acts button")).toHaveText(["Send again", "Cancel"]);
  await row.locator('button[data-act="slow-again"]').click();
  expect((await cue.called("slow_send", { sessionId: "relay" })).args).toMatchObject({ again: true });
});

for (const [step, says, line] of [
  ["still_starting", "Still starting · your message goes in once it's up", "Still starting"],
  ["start_hook", "Still starting · it's waiting for a start hook", "Still starting"],
  ["stuck", "Not answering · Cue started it again once, and won't again by itself", "Not answering"],
]) {
  test(`A message at ${step} says what's known and offers Start it again and Cancel, and the chat never says it waits on you (#2162)`, async ({ cue, page }) => {
    await openCard(page, "n1");
    await markLastYours(cue, "relay", { pending: true, step, at_ms: Date.now() - 2 * 60_000 });
    const row = page.locator(".active-pane .cv-you.pending").last();
    await expect(row).toContainText(says);
    await expect(row.locator(".ml-acts button")).toHaveText(["Start it again", "Cancel"]);
    const status = page.locator(".active-pane .cv-status").last();
    await expect(status).toContainText(line);
    await expect(page.locator(".active-pane")).not.toContainText("Waiting on you");
    await row.locator('button[data-act="slow-again"]').click();
    expect((await cue.called("slow_send", { sessionId: "relay" })).args).toMatchObject({ again: true });
  });
}

test("A message on its way to an idle session: the chat says so, never that it waits on you (#2162)", async ({ cue, page }) => {
  await openCard(page, "n1");
  for (const [step, line] of [["starting", "Starting"], ["received", "Your message is on its way"], ["delivered", "Your message is on its way"]]) {
    await markLastYours(cue, "relay", { pending: true, step });
    await expect(page.locator(".active-pane .cv-status").last()).toContainText(line);
    await expect(page.locator(".active-pane")).not.toContainText("Waiting on you");
  }
});

test("A message to a session compacting says Compacting · reads it after, and never offers Send again (#1361)", async ({ cue, page }) => {
  await openCard(page, "n1");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").compacting_ms = Date.now(); });
  const row = page.locator(".active-pane .cv-you.pending").last();
  for (const step of ["received", "not_reading", "delivered"]) {
    await markLastYours(cue, "relay", { pending: true, step });
    await expect(row).toContainText("Compacting · reads it after");
    await expect(row).not.toContainText("Received");
    await expect(row.locator("button")).toHaveCount(0);
  }
  // Done compacting: where it is again.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").compacting_ms = 0; });
  await expect(row).toContainText("Delivered · waiting for it to read it");
});

test("A message waiting its turn to start says so, with nothing to stop yet", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "waiting" });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Waiting to start · Cue starts a few sessions at a time");
  await expect(row.locator('button[data-act="slow-stop"]')).toHaveCount(0);
});

test("A message held while the connection to its machine is down says it waits for the connection, with nothing to stop or send again (#1346)", async ({ cue, page }) => {
  await openCard(page, "n1");
  await markLastYours(cue, "relay", { pending: true, step: "connection", at_ms: Date.now() - 10 * 60_000 });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText("Waiting for the connection · it goes once, when the connection to its machine is back");
  await expect(row.locator('button[data-act="slow-stop"]')).toHaveCount(0);
  await expect(row.locator('button[data-act="slow-again"]')).toHaveCount(0);
  await markLastYours(cue, "relay", { pending: true, step: "received" });
  await expect(row).toContainText("Received · on its way into the session");
});

test("A message the session didn't wake for says why in plain words", async ({ cue, page }) => {
  await openCard(page, "n1");
  const t = Date.now();
  await markLastYours(cue, "relay", { unsent: true, no_wake: true, delivery: [{ at_ms: t, what: "handed to it directly, once started again" }, { at_ms: t, what: "not taken: it didn't wake: started again, it took nothing in 50s" }] });
  const row = page.locator(".active-pane .cv-you.unsent").last();
  await expect(row).toContainText("didn't wake · it started but didn't pick up your message within 50 seconds · your message is kept here");
  await markLastYours(cue, "relay", { unsent: true, no_wake: true, delivery: [{ at_ms: t, what: "not taken: it didn't wake: claude exited: No conversation found" }] });
  await expect(row).toContainText("it couldn't start: claude exited: No conversation found");
});

test("A kept message that couldn't be sent says why", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: "use the new pool", at_ms: Date.now(), images: [], unsent: true, delivery: [{ at_ms: Date.now(), what: "couldn't send: tmux pane is gone" }] };
  });
  await expect(page.locator(".active-pane .cv-you.held")).toContainText("! Couldn't send · tmux pane is gone");
});

test("⌘↵ with nothing typed sends the kept message now", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await box(page, "eng").pressSequentially("use the new pool");
  await box(page, "eng").press("Enter");
  await expect(page.locator(".active-pane .cv-you.held")).toContainText("use the new pool");
  await box(page, "eng").press("Meta+Enter");
  await cue.called("send_held_now", { sessionId: "eng" });
  await expect(page.locator(".active-pane .cv-you.held")).toHaveCount(0);
});

test("Your kept message says it isn't sent yet", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: "use the new pool", at_ms: Date.now(), images: [] };
  });
  await expect(page.locator(".active-pane .cv-you.held")).toContainText("◌ Not sent yet · Cue sends it when its turn ends");
});

// #1868: kept only when it can't go in at the next step, it says what it waits for.
test("A kept message says what it waits for: compacting, or your answer on its prompt", async ({ cue, page }) => {
  await openWorking(page, "eng");
  const held = page.locator(".active-pane .cv-you.held .ml-words");
  await cue.change((st) => {
    Object.assign(st.sessions.find((x) => x.session_id === "eng"), { compacting_ms: Date.now(), held: { role: "you", text: "use the new pool", at_ms: Date.now(), images: [] } });
  });
  await expect(held).toHaveText("Not sent yet · waiting for it to finish compacting");
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "eng"), { compacting_ms: 0, state: "deciding" }); });
  await expect(held).toHaveText("Not sent yet · waiting for your answer on its prompt, then for its turn to end");
});

// #1868: handed to it mid-turn, it says the step it waits on, by what the step does.
test("A queued message names the step it waits for", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    Object.assign(st.sessions.find((x) => x.session_id === "eng"), { doing: "Running: cargo test", queued: { role: "you", text: "and the docs", at_ms: Date.now(), images: [] } });
  });
  await expect(page.locator(".active-pane .cv-you.queued .ml-words").last()).toContainText("· waiting for its step to finish: Running: cargo test");
});

test("Cancel on a kept message puts it back in the box, cursor there, without sending it (#1349)", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: "use the new pool", at_ms: Date.now(), images: [] };
  });
  const held = page.locator(".active-pane .cv-you.held");
  await expect(held).toContainText("Not sent yet · Cue sends it when its turn ends · Edit · Send now · Cancel");
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/chat-held-cancel.png` });
  await held.locator('button[data-act="held-x"]').click();
  await cue.called("unhold_message", { sessionId: "eng" });
  await expect(held).toHaveCount(0);
  await expect(box(page, "eng")).toHaveValue("use the new pool");
  await expect(box(page, "eng")).toBeFocused();
  expect(await cue.calls("send_held_now")).toHaveLength(0);
});

test("Cancel that loses the race with its turn's end says it had already gone", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: "use the new pool", at_ms: Date.now(), images: [] };
  });
  // Its turn ended and Cue sent it just before the click reached the hub: nothing kept to take back.
  await cue.override("unhold_message", () => null);
  await page.locator('.active-pane .cv-you.held button[data-act="held-x"]').click();
  await expect(page.locator(".toast")).toContainText("Too late: it had already gone");
});

test("In a narrow pane a kept message's actions stay on one line", async ({ cue, page }) => {
  await page.setViewportSize({ width: 760, height: 800 });
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: "use the new pool", at_ms: Date.now(), images: [] };
  });
  const acts = page.locator(".active-pane .cv-you.held .msg-line .ml-acts");
  await expect(acts).toContainText("Edit · Send now · Cancel");
  const lines = await acts.evaluate((el) => el.getClientRects().length);
  expect(lines).toBe(1);
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/chat-held-narrow.png` });
});

test("A kept message stays at the foot of the chat till it goes, then sits where it went", async ({ cue, page }) => {
  await openWorking(page, "eng");
  const t = await page.evaluate(() => Date.now());
  await cue.change((st, t) => {
    const s = st.sessions.find((x) => x.session_id === "eng");
    s.thread = [
      { role: "you", text: "Fix the retry loop.", at_ms: t - 600000, delivery: [{ at_ms: t - 599000, what: "taken: it started a turn" }] },
      { role: "agent", text: "Looking at the retry loop now.", at_ms: t - 300000 },
    ];
    s.held = { role: "you", text: "Run the queue tests too.", at_ms: t - 200000, images: [] };
    s.thread.push({ role: "agent", text: "Found it: the backoff never resets.", at_ms: t - 100000 });
  }, t);
  const chat = page.locator(".active-pane [data-chat]");
  // The newest four: the chat fills from Cue's log above them (the fake's made-up earlier messages), older than all.
  const order = async () => (await chat.locator(".cv-you .cv-you-text, .cv-agent .cv-text").allInnerTexts()).slice(-4);
  const last = ["Fix the retry loop.", "Looking at the retry loop now.", "Found it: the backoff never resets.", "Run the queue tests too."];
  // Written before the agent's last words, it still waits under them: the last thing in the chat.
  await expect.poll(order).toEqual(last);
  const held = chat.locator(".cv-you.held");
  await expect(held.locator(".msg-line")).toContainText("Not sent yet");
  expect(await held.evaluate((el) => !el.nextElementSibling || !el.nextElementSibling.querySelector(".cv-text, .cv-you-text")), "nothing of the chat's after it").toBe(true);
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/chat-held-at-foot.png` });
  // Its turn ends and Cue sends it: the thread's copy sits where it went (at_ms), not where you wrote it (written_ms).
  await cue.change((st, t) => {
    const s = st.sessions.find((x) => x.session_id === "eng");
    delete s.held;
    s.thread.push({ role: "you", text: "Run the queue tests too.", at_ms: t - 1000, written_ms: t - 200000, delivery: [{ at_ms: t - 900, what: "taken: it started a turn" }] });
  }, t);
  await expect(chat.locator(".cv-you.held")).toHaveCount(0);
  await expect(chat.locator(".cv-you").last().locator(".msg-line")).toHaveText(/^You · .+ ago$/);
  await expect.poll(order).toEqual(last);
});

test("Cue's own kept crew message is Cue's bubble in the future tense, not yours, and Send now sends it", async ({ cue, page }) => {
  await openWorking(page, "eng");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "eng").held = { role: "you", text: 'Send your teammate docs its review\'s findings with SendMessage (to: "docs") and let it fix them; don\'t fix them yourself:\n1. a.md:1 — fix', at_ms: Date.now(), images: [] };
  });
  const line = page.locator(".active-pane .mg.cue-you").last();
  await expect(line).toContainText("Will send docs's findings back to it");
  await expect(line).toContainText("Not sent yet · Cue sends it when its turn ends");
  await expect(page.locator(".active-pane .cv-you.held")).toHaveCount(0);
  await line.locator('button[data-act="held-now"]').click();
  await cue.called("send_held_now", { sessionId: "eng" });
});

test("↑ in a long wrapped message moves up a row first; only from the top row does it bring back what you sent", async ({ cue, page }) => {
  await openCard(page, "n1");
  const b = box(page, "relay");
  const long = "check the retries on every queue ".repeat(12).trim();
  await b.fill(long);
  await b.evaluate((ta) => ta.setSelectionRange(ta.value.length, ta.value.length));
  await b.press("ArrowUp");
  await expect(b).toHaveValue(long);
  expect(await b.evaluate((ta) => ta.selectionStart)).toBeLessThan(long.length);
  await b.evaluate((ta) => ta.setSelectionRange(3, 3));
  await b.press("ArrowUp");
  await expect(b).not.toHaveValue(long);
  await b.press("ArrowDown");
  await expect(b).toHaveValue(long);
  await b.evaluate((ta) => ta.setSelectionRange(ta.value.length - 3, ta.value.length - 3));
  await b.press("ArrowDown");
  await expect(b).toHaveValue(long);
});
