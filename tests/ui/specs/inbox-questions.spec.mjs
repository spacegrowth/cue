// Questions in the Inbox (#1561, step 6 of #1554): every question that waits on you is a question card there, the
// Board's own, answered the same way, and it leaves the Inbox once it's answered anywhere: a session's card, the Desk
// lead's ASK, an item's IF PICKED options, a holder's question in its own chat, and a message the lead sent that asks.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const tabOf = (page) => page.locator('.switch-view [data-view="inbox"]');
const rowOf = (page, key) => page.locator(`.inb-list [data-inb-row="${key}"]`);
const reader = (page) => page.locator(".inb-rd");
const card = (page) => page.locator(".inb-rd .inb-qa");
const decisionOf = async (cue, id) => (await cue.called("respond", { id })).args.decision;

const Q3 = [
  { question: "Keep the stop button?", header: "Stop", multiSelect: false, options: [{ label: "Keep it" }, { label: "Drop it" }] },
  { question: "Which bands should it show?", header: "Bands", multiSelect: true, options: [{ label: "Working" }, { label: "Waiting" }, { label: "Done" }] },
  { question: "Which tests should it run after?", header: "Tests", multiSelect: false, options: [{ label: "Band only" }, { label: "Whole UI suite" }] },
];

/** The Board's world, its session's question (n6) opened in the Inbox. */
async function boardQuestion(cue, page, qs = null) {
  await cue.open("board-waiting");
  if (qs) await cue.change((st, qs) => { st.items.find((i) => i.id === "n6").tool_input.questions = qs; }, qs);
  await tabOf(page).click();
  await rowOf(page, "ask:n6").click();
  await expect(reader(page)).toHaveAttribute("data-inb-open", "ask:n6");
}

test("a session's question is a question card in the Inbox, and Send there answers it as the Board does", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await tabOf(page).click();
  const row = rowOf(page, "ask:n6");
  await expect(row).toHaveAttribute("data-inb-kind", "q");
  await expect(row.locator(".inb-t2")).toHaveText("a session on no Desk");
  await row.click();
  await expect(card(page).locator(".qc .qtext")).toBeVisible();
  await expect(card(page).locator('[data-act="redirect"]')).toHaveText("Type answer…");
  const opts = card(page).locator(".qc-opt");
  expect(await opts.count()).toBeGreaterThan(1);
  await opts.nth(1).click();
  await expect(opts.nth(1)).toHaveAttribute("aria-pressed", "true");
  const label = await page.evaluate(() => questions(findItem("n6"))[0].options[1].label);
  await card(page).locator('[data-act="submit-answers"]').click();
  const q = await page.evaluate(() => questions(findItem("n6"))[0].question);
  expect((await decisionOf(cue, "n6")).answers).toEqual({ [q]: label });
  await expect(rowOf(page, "ask:n6")).toHaveCount(0);
});

test("a card of several questions: tabs, your own words on one, every answer sent together", async ({ cue, page }) => {
  await boardQuestion(cue, page, Q3);
  await expect(card(page).locator(".qc-tab")).toHaveCount(3);
  await card(page).locator(".qc-opt", { hasText: "Keep it" }).click();
  await card(page).locator(".qc-tab").nth(1).click();
  await card(page).locator('[data-act="redirect"]').click();
  const box = card(page).locator('textarea[data-text="n6"]');
  await box.fill("only Working");
  await box.press("Enter");
  expect(await cue.calls("respond")).toEqual([]);
  await card(page).locator(".qc-tab").nth(2).click();
  await card(page).locator(".qc-opt", { hasText: "Band only" }).click();
  await expect(card(page).locator('[data-act="submit-answers"]')).toHaveText("Send 3 answers");
  await card(page).locator('[data-act="submit-answers"]').click();
  expect((await decisionOf(cue, "n6")).answers).toEqual({ [Q3[0].question]: "Keep it", [Q3[1].question]: "only Working", [Q3[2].question]: "Band only" });
});

test("a question answered somewhere else (the Board, the phone) leaves the Inbox by itself", async ({ cue, page }) => {
  await boardQuestion(cue, page);
  await expect(tabOf(page)).toHaveText("Inbox 2");
  await cue.change((st) => { st.items.find((i) => i.id === "n6").status = "answered"; });
  await expect(rowOf(page, "ask:n6")).toHaveCount(0);
  await expect(reader(page)).not.toHaveAttribute("data-inb-open", "ask:n6");
});

test("the Desk lead's ASK is a question card in the Inbox; your own words answer it", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.items.push({ ...st.items[0], id: "n-lq", session_id: "lead", agent_id: "", agent_name: "", desk: true, hosted: false, status: "pending", created_ms: now() - 60000,
      tool_input: { questions: [{ question: "Should #12 wait for #11?", header: "Desk", multiSelect: false, options: [{ label: "Yes" }, { label: "No" }] }] } });
  });
  await tabOf(page).click();
  const row = rowOf(page, "ask:n-lq");
  await expect(row.locator(".inb-t1")).toHaveText("Desk lead: Should #12 wait for #11?");
  await expect(row.locator(".inb-t2")).toHaveText("From the Desk lead");
  await row.click();
  await expect(reader(page).locator(".inb-rm")).toContainText("Desk lead");
  await card(page).locator('[data-act="redirect"]').click();
  const box = card(page).locator('textarea[data-text="n-lq"]');
  await box.fill("only if #11 is still open");
  await box.press("Enter");
  expect((await decisionOf(cue, "n-lq")).answers).toEqual({ "Should #12 wait for #11?": "only if #11 is still open" });
  await expect(rowOf(page, "ask:n-lq")).toHaveCount(0);
});

/** Desk item d1 asks you to pick A or B (its IF PICKED lines), with no card of its holder's. */
const pickWorld = async (cue) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.items = st.items.filter((i) => i.id !== "n-focus-ask");
    const it = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1");
    Object.assign(it, { ask: null, asks: null, state: "needs_you", next: [{ option: "A", title: "Build the strip" }, { option: "B", title: "Build the panel" }] });
  });
};

test("an item's IF PICKED options are a question card; Pick there picks, as Pick on its page does", async ({ cue, page }) => {
  await pickWorld(cue);
  await tabOf(page).click();
  await rowOf(page, "pick:d1").click();
  await expect(card(page).locator(".qc-opt .qc-lt")).toHaveText(["A", "B"]);
  await expect(card(page).locator(".qc-opt .qc-d")).toHaveText(["Build the strip", "Build the panel"]);
  const pickBtn = card(page).locator("[data-inb-pick]");
  await expect(pickBtn).toBeDisabled();
  await card(page).locator(".qc-opt").nth(1).click();
  await expect(pickBtn).toHaveText("Pick B");
  await pickBtn.click();
  const call = await cue.called("desk_item_act", { id: "d1", act: "pick" });
  expect(call.args.text).toBe("B");
  // Picked (here or anywhere): it leaves the Inbox.
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").picked = "B"; });
  await expect(rowOf(page, "pick:d1")).toHaveCount(0);
});

test("a holder's question in its own chat is a card with a box; it leaves once its holder's ask is settled", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.items = st.items.filter((i) => i.id !== "n-focus-ask");
    const it = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1");
    Object.assign(it, { ask: null, next: [], state: "needs_you", asks: ["Should I keep the old flag for a week?", now() - 120000] });
  });
  await tabOf(page).click();
  const row = rowOf(page, "said:d1");
  await expect(row.locator(".inb-t1")).toContainText("Should I keep the old flag for a week?");
  await row.click();
  await expect(card(page).locator(".qtext")).toHaveText("Should I keep the old flag for a week?");
  const box = card(page).locator(".inb-qbox textarea");
  await box.fill("yes, a week");
  await card(page).locator(".inb-qbox [data-desk-send]").click();
  // Sent as the item page's box sends it: to its holder, about #d1.
  await expect.poll(async () => JSON.stringify(await cue.calls())).toContain("yes, a week");
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").asks = null; });
  await expect(rowOf(page, "said:d1")).toHaveCount(0);
});

/** A message the Desk lead ("lead", of Desk "cue") sent that asks you something. */
const leadAsks = (cue, page) => page.evaluate(() => now()).then((at) => cue.emit("inbox", [
  { id: "desk:cue:msg:1", kind: "msg", run_id: "", session_id: "lead", title: "Two items touch the header", body: "Should #12 go first, or #14?", said: "", at_ms: at - 60000, read_ms: null, done_ms: null },
]));

test("a message from the Desk lead that asks something is a question card; answering it there sends it to the lead and puts it away", async ({ cue, page }) => {
  await cue.open("desk");
  await leadAsks(cue, page);
  await tabOf(page).click();
  const row = rowOf(page, "rec:desk:cue:msg:1");
  await expect(row).toHaveAttribute("data-inb-kind", "q");
  await row.click();
  await expect(card(page).locator(".qtext")).toHaveText("Should #12 go first, or #14?");
  const box = card(page).locator(".inb-qbox textarea");
  await box.fill("#14 first");
  await card(page).locator(".inb-qbox [data-desk-send]").click();
  await expect.poll(async () => JSON.stringify(await cue.calls())).toContain("#14 first");
  expect((await cue.called("inbox_mark", { id: "desk:cue:msg:1", done: true })).args.read).toBe(true);
  await expect(page.locator(".inb-list > .inb-row [data-inb-row='rec:desk:cue:msg:1']")).toHaveCount(0);
});

test("a message from the Desk lead that asks something leaves the Inbox once you've answered the lead anywhere", async ({ cue, page }) => {
  await cue.open("desk");
  await leadAsks(cue, page);
  await tabOf(page).click();
  await expect(rowOf(page, "rec:desk:cue:msg:1")).toHaveAttribute("data-inb-kind", "q");
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.thread = [...(s.thread || []), { role: "you", text: "#12 first", at_ms: now() }]; });
  await expect.poll(async () => (await cue.calls("inbox_mark")).some((c) => c.args.id === "desk:cue:msg:1" && c.args.done)).toBe(true);
  await expect(page.locator(".inb-list > .inb-row [data-inb-row='rec:desk:cue:msg:1']")).toHaveCount(0);
});

test("Cue's own notes to the lead answer nothing: its question stays in the Inbox until you do (#2007)", async ({ cue, page }) => {
  await cue.open("desk");
  await leadAsks(cue, page);
  await tabOf(page).click();
  const row = rowOf(page, "rec:desk:cue:msg:1");
  await expect(row).toHaveAttribute("data-inb-kind", "q");
  // As the hub marks them: Cue's (cue), of a kind, and another session's words Cue passed on.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), at = now();
    s.thread = [...(s.thread || []), { role: "you", cue: true, text: "#12 finished: it's ready for your check.", at_ms: at }, { role: "you", cue: true, kind: "answer", text: "Noted: #14 waits.", at_ms: at + 1 }, { role: "peer", text: "The footer is done", at_ms: at + 2 }];
  });
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await expect(row).toHaveAttribute("data-inb-kind", "q");
  expect(await cue.calls("inbox_mark")).toEqual([]);
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.thread = [...s.thread, { role: "you", text: "#12 first", at_ms: now() + 5 }]; });
  await expect.poll(async () => (await cue.calls("inbox_mark")).some((c) => c.args.id === "desk:cue:msg:1" && c.args.done)).toBe(true);
});

test("Clear all leaves what only you can do", async ({ cue, page }) => {
  await cue.open("desk");
  const at = await page.evaluate(() => now());
  await cue.emit("inbox", [
    { id: "desk:cue:5:0", kind: "msg", run_id: "", session_id: "lead", title: "Sign in on box", body: "Needs you: sign in there", needs: "sign in there", said: "", at_ms: at - 60000, read_ms: null, done_ms: null },
    { id: "desk:cue:when:d2:1:0", kind: "msg", run_id: "", session_id: "lead", title: "Header fix is in", body: "Scroll any chat.", told: true, said: "", at_ms: at - 90000, read_ms: null, done_ms: null },
  ]);
  await tabOf(page).click();
  expect(await page.evaluate(() => inbClearable(inbRows().fresh).map((x) => x.rec.title))).toEqual(["Header fix is in"]);
});

// Dismiss (#1944): every question's ⋯ menu and its reader have it; it moves the question to the Archive and tells
// whoever asked that you passed, and the question stays out of the Inbox while it asks the same thing.
const menuOf = (page, key) => page.locator(`.inb-list .inb-row:has([data-inb-row="${key}"])`);
const archived = async (page, key) => {
  await page.locator("[data-inb-archive='1']").click();
  const row = rowOf(page, `rec:ask:pass:${key}`);
  await row.click();
  await expect(reader(page).locator(".inb-rm")).toContainText("Question");
  await expect(reader(page).locator(".inb-rm")).toContainText("Dismissed");
  return row;
};

test("Dismiss in a question's ⋯ menu: its holder is told you passed, and it moves to the Archive", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.items = st.items.filter((i) => i.id !== "n-focus-ask");
    const it = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1");
    Object.assign(it, { ask: null, next: [], state: "needs_you", asks: ["Should I keep the old flag for a week?", now() - 120000] });
  });
  await tabOf(page).click();
  const menu = menuOf(page, "said:d1");
  await menu.locator("[data-inb-more]").click();
  await expect(menu.locator('[role="menuitem"]')).toHaveText(["Mark as read", "Dismiss"]);
  await menu.locator("[data-inb-dismiss]").click();
  const note = await cue.called("desk_item_act", { id: "d1", act: "notice" });
  expect(note.args.text).toContain("dismissed your question");
  expect(note.args.text).not.toMatch(/\?\s*$/);
  await expect(rowOf(page, "said:d1")).toHaveCount(0);
  const row = await archived(page, "said:d1");
  await expect(reader(page).locator(".inb-msg").last()).toContainText("Should I keep the old flag for a week?");
  // Nothing to bring back: it was answered, as passed.
  await expect(reader(page).locator(".inb-rh [data-inb-restore]")).toHaveCount(0);
  await expect(row.locator("xpath=..").locator("[data-inb-more]")).toHaveCount(0);
});

test("Dismiss in a session's question card: the card is declined with words that say you passed", async ({ cue, page }) => {
  await boardQuestion(cue, page);
  await reader(page).locator(".inb-rh [data-inb-dismiss]").click();
  const decision = await decisionOf(cue, "n6");
  expect(decision.behavior).toBe("deny");
  expect(decision.message).toContain("dismissed your question");
  await expect(rowOf(page, "ask:n6")).toHaveCount(0);
  await archived(page, "ask:n6");
});

test("Dismiss on an item's options: its holder is told, and the same options don't come back", async ({ cue, page }) => {
  await pickWorld(cue);
  await tabOf(page).click();
  await rowOf(page, "pick:d1").click();
  await reader(page).locator(".inb-rh [data-inb-dismiss]").click();
  expect((await cue.called("desk_item_act", { id: "d1", act: "notice" })).args.text).toContain("without picking one");
  await expect(rowOf(page, "pick:d1")).toHaveCount(0);
  // Cue's state comes again with the same options (a restart, any change): still dismissed, as the Archive keeps it.
  await page.evaluate(() => inbPassed.clear());
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").updated = Date.now() / 1000; });
  await expect(rowOf(page, "pick:d1")).toHaveCount(0);
  // New options are a new question: back in the Inbox.
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").next = [{ option: "C", title: "Build a bar" }, { option: "D", title: "Build a sheet" }]; });
  await expect(rowOf(page, "pick:d1")).toHaveCount(1);
});

test("Dismiss on the Desk lead's asking message: archived, and the lead is told you passed", async ({ cue, page }) => {
  await cue.open("desk");
  await leadAsks(cue, page);
  await tabOf(page).click();
  await rowOf(page, "rec:desk:cue:msg:1").click();
  await expect(reader(page).locator(".inb-rh [data-inb-done]")).toHaveCount(0);
  await reader(page).locator(".inb-rh [data-inb-dismiss]").click();
  expect((await cue.called("inbox_mark", { id: "desk:cue:msg:1", done: true })).args.read).toBe(true);
  expect((await cue.called("desk_send", { project: "cue" })).args.text).toContain("passing on your question");
  await expect(page.locator(".inb-list > .inb-row [data-inb-row='rec:desk:cue:msg:1']")).toHaveCount(0);
});

// How a question looks in the Inbox: a card of several questions, and the lead's message that asks.
for (const name of ["inbox-question", "inbox-lead-asks"]) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    await page.setViewportSize({ width: 1120, height: 720 });
    await cue.open(name === "inbox-question" ? "board-waiting" : "desk", { frozen: true });
    await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
    if (name === "inbox-question") await cue.change((st, qs) => { st.items.find((i) => i.id === "n6").tool_input.questions = qs; }, Q3);
    else await leadAsks(cue, page);
    await tabOf(page).click();
    const key = name === "inbox-question" ? "ask:n6" : "rec:desk:cue:msg:1";
    await rowOf(page, key).click();
    await expect(reader(page)).toHaveAttribute("data-inb-open", key);
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
    const r = compareShot(name, await page.screenshot({ animations: "disabled", caret: "hide" }));
    expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
    expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
  });
}
