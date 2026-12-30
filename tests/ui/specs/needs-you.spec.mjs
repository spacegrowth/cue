// The Desk lead chat's "Needs you" strip (#1625, option A of the lead-chat mocks): fixed just above the box, outside the
// scrolling chat, a row for each thing that waits on you with its own buttons. The lead's open ask is there, not in the
// chat; answered, its row goes; an item asking you has a row; with nothing waiting the strip isn't there at all.
// Scenario needs-you.json: the Desk scenario with its open question as the lead's own ask, and item #d1 asking you a
// question of its own.
import { test, expect, openDesk } from "./cue.mjs";

const Q = "Keep focus in the box, or move to the next item?";

test("the lead's open ask is a row of the strip over the box, not in the chat; answered, its row goes", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const strip = page.locator(".dk-right [data-needs-you]");
  await expect(strip).toHaveCount(1);
  await expect(strip.locator(".ny-h")).toHaveText(/Needs you\s*2/);
  const ask = strip.locator('.ny-r[data-ny="n-focus-ask"]');
  await expect(ask).toContainText(Q);
  // Not in the chat, and the box is still there under the strip, outside the chat's scroll.
  await expect(page.locator(".dk-right .dk-chat")).not.toContainText(Q);
  const box = page.locator(".dk-right .dk-pgf textarea").last();
  await expect(box).toBeVisible();
  expect(await strip.evaluate((el) => !!el.closest(".dk-pgf") && !el.closest(".dk-chat"))).toBe(true);
  const [sb, bb] = [await strip.boundingBox(), await box.boundingBox()];
  expect(sb.y + sb.height).toBeLessThanOrEqual(bb.y);
  // Answered with the ask card's own buttons.
  await ask.locator(".qc-opt", { hasText: "Keep it in the box" }).click();
  await ask.locator('[data-act="submit-answers"]').click();
  await cue.called("respond", { id: "n-focus-ask" });
  await expect(strip.locator('.ny-r[data-ny="n-focus-ask"]')).toHaveCount(0);
  await expect(strip.locator(".ny-r")).toHaveCount(1);
  await expect(strip.locator(".ny-h")).toHaveText(/Needs you\s*1/);
});

test("while the lead's own question waits, the box under the strip is held, saying so, and nothing goes", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const box = page.locator(".dk-right .dk-pgf textarea").last();
  await expect(box).toHaveAttribute("placeholder", /Answer first/);
  const composer = page.locator(".dk-right .dk-pgf .composer").last();
  await expect(composer).toHaveClass(/\bheld\b/);
  await expect(composer).toHaveAttribute("inert", "");
  expect((await cue.calls("respond")).length + (await cue.calls("desk_send")).length).toBe(0);
  // Answered in the strip, the box is free again.
  const ask = page.locator('.dk-right [data-needs-you] .ny-r[data-ny="n-focus-ask"]');
  await ask.locator(".qc-opt", { hasText: "Keep it in the box" }).click();
  await ask.locator('[data-act="submit-answers"]').click();
  await cue.called("respond", { id: "n-focus-ask" });
  await expect(page.locator(".dk-right .dk-pgf .composer").last()).not.toHaveClass(/\bheld\b/);
});

test("a Desk ASK card takes your words while it's open, and its question stays only in the strip after you write", async ({ page, cue }) => {
  await cue.open("needs-you");
  await cue.change((st) => {
    st.items.find((i) => i.id === "n-focus-ask").desk = true;
    const s = st.sessions.find((x) => x.session_id === "lead");
    const at = st.items.find((i) => i.id === "n-focus-ask").created_ms + 1000;
    s.thread.push({ role: "agent", text: "asked: Keep focus in the box, or move to the next item?", at_ms: at }, { role: "you", text: "And the footer too", at_ms: at + 1000 });
  });
  await openDesk(page);
  await expect(page.locator(".dk-right .dk-chat")).toContainText("And the footer too");
  await expect(page.locator(".dk-right .dk-chat")).not.toContainText(Q);
  await expect(page.locator(".dk-right [data-needs-you]")).toContainText(Q);
  const box = page.locator(".dk-right .dk-pgf textarea").last();
  await expect(box).not.toHaveAttribute("placeholder", /Answer first/);
});

test("an item asking you has a row with its question, and Open takes you to it", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const row = page.locator('.dk-right [data-needs-you] .ny-r[data-ny="d1"]');
  await expect(row).toContainText("#d1");
  await expect(row).toContainText("Keep the old group name, or use the new one?");
  await row.locator('button[data-desk-chk-item="d1"]').click();
  await expect.poll(() => page.evaluate(() => deskOpen?.kind === "item" && deskOpen.id)).toBe("d1");
});

const itemOpen = (page) => page.evaluate(() => (view === "desk" && deskOpen?.kind === "item" ? deskOpen.id : ""));
const itemPage = (page) => page.locator(".dk-board .dk-right.dk2b-open");

test("an item's number in the strip opens its page beside the chat, by click or from the keyboard, and Open does the same", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const row = page.locator('.dk-right [data-needs-you] .ny-r[data-ny="d1"]');
  const num = row.getByRole("link", { name: "#d1", exact: true });
  for (const go of [() => num.click(), async () => { await num.focus(); await page.keyboard.press("Enter"); }, () => row.getByRole("button", { name: "Open" }).click()]) {
    await go();
    await expect.poll(() => itemOpen(page)).toBe("d1");
    await expect(itemPage(page)).toContainText("Reply box loses focus after Send");
    await page.evaluate(() => deskShow(null));
    await expect(num).toBeVisible();
  }
  expect(await num.getAttribute("title")).toBe(null);
});

test("item numbers inside a question's words open those items: an item's question and the lead's own; its choices stay choices", async ({ page, cue }) => {
  await cue.open("needs-you");
  await cue.change((st) => {
    st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1").latest = "Should web-lead do this before #d3, or after #zz9?";
    const q = st.items.find((i) => i.id === "n-focus-ask").tool_input.questions[0];
    q.question = "Start #d4 now?";
    q.options[0].label = "Yes, before #d2";
  });
  await openDesk(page);
  const strip = page.locator(".dk-right [data-needs-you]");
  const row = strip.locator('.ny-r[data-ny="d1"]'), ask = strip.locator('.ny-r[data-ny="n-focus-ask"]');
  // A number no item has, and a session's name, stay plain words.
  await expect(row.getByRole("link")).toHaveText(["#d1", "#d3"]);
  await row.getByRole("link", { name: "#d3" }).click();
  await expect.poll(() => itemOpen(page)).toBe("d3");
  await page.evaluate(() => deskShow(null));
  await expect(ask.getByRole("link")).toHaveText(["#d4"]);
  // The choice picked stays picked while the item's page is opened and shut.
  await ask.locator(".qc-opt", { hasText: "before #d2" }).click();
  await ask.getByRole("link", { name: "#d4" }).click();
  await expect.poll(() => itemOpen(page)).toBe("d4");
  await page.evaluate(() => deskShow(null));
  await expect(ask.locator(".qc-opt.on")).toContainText("before #d2");
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("a row with permission buttons has no Open, and its number opens the item without answering", async ({ page, cue }) => {
  await cue.open("needs-you");
  await cue.change((st) => {
    st.items.push({ id: "ny-perm", session_id: "host", harness: "codex", hosted: true, project: "cue", kind: "permission", status: "pending", tool_name: "Bash", tool_input: { command: "printf check" }, suggestions: [], created_ms: Date.now() });
    const d3 = st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d3");
    Object.assign(d3, { state: "needs_you", ask: { item_id: "ny-perm", sid: "host", kind: "permission", text: "printf check" } });
  });
  await openDesk(page);
  const row = page.locator('.dk-right [data-needs-you] .ny-r[data-ny="d3"]');
  await expect(row.locator('[data-act="allow"]')).toBeVisible();
  await expect(row.getByRole("button", { name: "Open", exact: true })).toHaveCount(0);
  await row.getByRole("link", { name: "#d3" }).click();
  await expect.poll(() => itemOpen(page)).toBe("d3");
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("with nothing waiting on you the strip isn't there and takes no space", async ({ page, cue }) => {
  await cue.open("needs-you");
  await cue.change((st) => {
    st.items = st.items.filter((i) => i.id !== "n-focus-ask");
    const d = st.desk.projects.find((p) => p.project === "cue");
    d.items.find((i) => i.id === "d1").state = "queued";
  });
  await openDesk(page);
  await expect(page.locator(".dk-right .dk-pgf textarea").last()).toBeVisible();
  await expect(page.locator("[data-needs-you]")).toHaveCount(0);
});

// Dismiss (#2072): on every item's row, and on the lead's ask about an item; it only hides, kept by the hub on the item.

test("Dismiss on an item's row hides it, the count drops, and the item stays in Items, from the keyboard too (#2072)", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const strip = page.locator(".dk-right [data-needs-you]");
  const row = strip.locator('.ny-r[data-ny="d1"]');
  const dismiss = row.getByRole("button", { name: "Dismiss", exact: true });
  await expect(dismiss).toBeVisible();
  // After the row's own button.
  await expect(row.locator(".ny-b button")).toHaveText(["Open", "Dismiss"]);
  expect(await strip.locator("[title]").count()).toBe(0);
  await dismiss.focus();
  await page.keyboard.press("Enter");
  await cue.called("desk_item_act", { id: "d1", act: "dismiss_ask" });
  await expect(row).toHaveCount(0);
  await expect(strip.locator(".ny-h")).toHaveText(/Needs you\s*1/);
  await expect(page.locator('.dk-items [data-desk-item="d1"]')).toHaveCount(1);
  // Something new on it (the hub drops the dismissal): its row is back.
  await cue.change((st) => { delete st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1").dismissed; });
  await expect(row).toHaveCount(1);
});

test("every kind of row has Dismiss: a finished item with options to pick, and a crew member's permission by its own id (#2072)", async ({ page, cue }) => {
  await cue.open("needs-you");
  await cue.change((st) => {
    const d = st.desk.projects.find((p) => p.project === "cue");
    const at = Date.now() - 60000;
    // Nothing in the app to try (no You'll see, no done when): what's left is the pick, a row of the strip.
    Object.assign(d.items.find((i) => i.id === "d2"), { state: "to_check", see: "", done_when: "", finish: { step: "checked", at, commit: "c71e0b4" },
      next: ["A", "B"].map((o) => ({ option: o, kind: "feature", title: `Build ${o}`, by: "new" })), said: [{ at, by: "focus-fix", text: "Two ways.\nA: a strip\nB: a card\nPick one: A or B?", done: true }] });
    st.items.push({ id: "ny-perm", session_id: "host", harness: "codex", hosted: true, project: "cue", kind: "permission", status: "pending", tool_name: "Bash", tool_input: { command: "printf check" }, suggestions: [], created_ms: Date.now() });
    Object.assign(d.items.find((i) => i.id === "d3"), { state: "needs_you", ask: { item_id: "ny-perm", sid: "host", kind: "permission", text: "printf check" } });
  });
  await openDesk(page);
  const strip = page.locator(".dk-right [data-needs-you]");
  const pick = strip.locator('.ny-r[data-ny="d2"]'), perm = strip.locator('.ny-r[data-ny="d3"]');
  await expect(pick).toContainText("#d2");
  await pick.getByRole("button", { name: "Dismiss", exact: true }).click();
  await cue.called("desk_item_act", { id: "d2", act: "dismiss_ask", text: "" });
  await expect(pick).toHaveCount(0);
  await perm.getByRole("button", { name: "Dismiss", exact: true }).click();
  await cue.called("desk_item_act", { id: "d3", act: "dismiss_ask", text: "ny-perm" });
  await expect(perm).toHaveCount(0);
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("the lead's ask about an item has Dismiss, one about nothing on the Desk has none; dismissing the last row takes the strip away (#2072)", async ({ page, cue }) => {
  await cue.open("needs-you");
  await openDesk(page);
  const strip = page.locator(".dk-right [data-needs-you]");
  const ask = strip.locator('.ny-r[data-ny="n-focus-ask"]');
  await expect(ask).toBeVisible();
  await expect(ask.getByRole("button", { name: "Dismiss", exact: true })).toHaveCount(0);
  await cue.change((st) => {
    // An ASK line about #d1: a Desk ask, which doesn't hold the box.
    Object.assign(st.items.find((i) => i.id === "n-focus-ask"), { desk: true });
    st.items.find((i) => i.id === "n-focus-ask").tool_input.desk_item = "d1";
    Object.assign(st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1"), { ask: { item_id: "n-focus-ask", sid: "lead", kind: "question", text: "Keep focus in the box, or move to the next item?" } });
  });
  // The item's own row is that ask's row now.
  await expect(strip.locator(".ny-r")).toHaveCount(1);
  await ask.getByRole("button", { name: "Dismiss", exact: true }).click();
  await cue.called("desk_item_act", { id: "d1", act: "dismiss_ask" });
  await expect(page.locator(".dk-right [data-needs-you]")).toHaveCount(0);
  expect(await cue.calls("respond")).toHaveLength(0);
});
