// Answering a question card every way you can (#1554, #1555, #1556): the Board, a Desk item's page, the Desk lead's card,
// Before you go; several questions, pick any, your own words, one answer per card however you press.
import { test, expect, openDesk } from "./cue.mjs";

const Q3 = [
  { question: "Keep the stop button?", header: "Stop", multiSelect: false, options: [{ label: "Keep it" }, { label: "Drop it" }] },
  { question: "Which bands should it show?", header: "Bands", multiSelect: true, options: [{ label: "Working" }, { label: "Waiting" }, { label: "Done" }] },
  { question: "Which tests should it run after?", header: "Tests", multiSelect: false, options: [{ label: "Band only" }, { label: "Whole UI suite" }] },
];
const ANY = [{ question: "Which cache?", header: "Cache", multiSelect: true, options: [{ label: "Redis" }, { label: "LRU" }] }];
const decisionOf = async (cue, id) => (await cue.called("respond", { id })).args.decision;
/** Cue takes `ms` to say it's answered. */
const slowRespond = (cue, ms = 400) => cue.override("respond", (a, ms) => new Promise((r) => setTimeout(() => r(true), ms)), ms);

// ---------- the Board: a session's own question ----------
async function board(cue, page, qs = Q3) {
  await cue.open("board-waiting");
  await cue.change((st, qs) => { st.items.find((i) => i.id === "n6").tool_input.questions = qs; }, qs);
  await page.evaluate(() => setActive("n6", "api"));
  const pg = page.locator(".active-pane"), box = pg.locator('textarea[data-text="n6"]');
  return {
    pg, box,
    tab: (n) => pg.locator(".qc-tab").nth(n).click(),
    pick: (label) => pg.locator(".qc-opt", { hasText: label }).click(),
    open: async () => { if (!(await box.count())) await pg.locator('[data-act="redirect"][data-id="n6"]').click(); },
    type: async (text) => {
      if (!(await box.count())) await pg.locator('[data-act="redirect"][data-id="n6"]').click();
      await box.fill(text);
      await box.press("Enter");
    },
    send: pg.locator('[data-act="submit-answers"]'),
  };
}

test("several questions: words typed on question 3 answer question 3 only", async ({ cue, page }) => {
  const c = await board(cue, page);
  await c.pick("Keep it");
  await c.tab(1); await c.pick("Working");
  await c.tab(2); await c.type("only the band's spec");
  expect(await cue.calls("respond")).toEqual([]);
  await c.send.click();
  expect((await decisionOf(cue, "n6")).answers).toEqual({ [Q3[0].question]: "Keep it", [Q3[1].question]: "Working", [Q3[2].question]: "only the band's spec" });
});

test("pick any: your own words join what you ticked; typed again, the new words take the old ones' place", async ({ cue, page }) => {
  const c = await board(cue, page);
  await c.pick("Keep it");
  await c.tab(1); await c.pick("Working"); await c.pick("Done");
  await c.type("a Parked band");
  await c.type("a Parked band too");
  await expect(c.pg.locator(".typed-answer")).toHaveText("Your answer: “a Parked band too”");
  await expect(c.pg.locator(".qc-opt.on .qc-lt")).toHaveText(["Working", "Done"]);
  await c.tab(2); await c.pick("Band only");
  await c.send.click();
  expect((await decisionOf(cue, "n6")).answers[Q3[1].question]).toBe("Working, Done, a Parked band too");
});

test("your own words come back off with their ×; the ticks stay", async ({ cue, page }) => {
  const c = await board(cue, page, ANY);
  await c.pick("LRU");
  await c.type("a disk cache");
  await c.pg.locator(".typed-answer [data-qtyped-clear]").click();
  await expect(c.pg.locator(".typed-answer")).toHaveCount(0);
  await expect(c.pg.locator(".qc-opt.on .qc-lt")).toHaveText(["LRU"]);
  await expect(c.pg.locator(".qc [title]")).toHaveCount(0);
  await c.send.click();
  expect((await decisionOf(cue, "n6")).answers).toEqual({ "Which cache?": "LRU" });
});

test("one pick-any question: your words wait for Send, next to what you ticked", async ({ cue, page }) => {
  const c = await board(cue, page, ANY);
  await c.pick("Redis");
  await c.type("and a disk cache");
  expect(await cue.calls("respond")).toEqual([]);
  await c.send.click();
  expect((await decisionOf(cue, "n6")).answers).toEqual({ "Which cache?": "Redis, and a disk cache" });
});

test("one pick-one question: your words are its answer, sent at once", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.type("ask me later");
  expect((await decisionOf(cue, "n6")).answers).toEqual({ [Q3[0].question]: "ask me later" });
});

test("a question with no choices is answered by typing", async ({ cue, page }) => {
  const c = await board(cue, page, [{ question: "What should the band say?", header: "Words", multiSelect: false, options: [] }]);
  await c.type("Working on it");
  expect((await decisionOf(cue, "n6")).answers).toEqual({ "What should the band say?": "Working on it" });
});

test("words starting with ! answer the question; they're never run", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.type("! not that one");
  expect((await decisionOf(cue, "n6")).answers).toEqual({ [Q3[0].question]: "! not that one" });
  expect(await cue.calls("run_line")).toEqual([]);
});

test("Send pressed twice sends once, and it's off while the answer goes", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.pick("Keep it");
  await slowRespond(cue);
  await c.send.click();
  await c.send.click({ force: true, timeout: 500 }).catch(() => {});
  await page.waitForTimeout(600);
  expect(await cue.calls("respond")).toHaveLength(1);
});

test("A pressed twice answers once", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.pick("Keep it");
  await slowRespond(cue);
  await page.locator("body").press("a");
  await page.locator("body").press("a");
  await page.waitForTimeout(600);
  expect(await cue.calls("respond")).toHaveLength(1);
});

test("Enter pressed twice in the answer box answers once", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await slowRespond(cue);
  await c.open();
  await c.box.fill("later");
  await c.box.press("Enter");
  await c.box.press("Enter").catch(() => {});
  await page.waitForTimeout(600);
  expect(await cue.calls("respond")).toHaveLength(1);
});

test("answered elsewhere already: it says so", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.pick("Keep it");
  await cue.override("respond", () => false);
  await c.send.click();
  await expect(page.locator(".toast")).toContainText("Already answered somewhere else");
});

test("an answer that didn't go says why, and your picks and words stay to send again", async ({ cue, page }) => {
  const c = await board(cue, page, ANY);
  await c.pick("Redis");
  await c.type("and a disk cache");
  await cue.override("respond", () => { throw new Error("Cue is busy"); });
  await c.send.click();
  await expect(page.locator(".toast")).toContainText("Couldn't send");
  await expect(page.locator(".toast")).not.toContainText("Already answered");
  await expect(c.pg.locator(".typed-answer")).toHaveText("Your answer: “and a disk cache”");
  await expect(c.pg.locator(".qc-opt.on .qc-lt")).toHaveText(["Redis"]);
  await cue.override("respond", () => true);
  await c.send.click();
  await expect.poll(async () => (await cue.calls("respond")).at(-1)?.args.decision.answers).toEqual({ "Which cache?": "Redis, and a disk cache" });
});

test("Decline on a question declines it", async ({ cue, page }) => {
  const c = await board(cue, page, [Q3[0]]);
  await c.pg.locator('[data-act="deny"][data-id="n6"]').click();
  expect((await decisionOf(cue, "n6")).behavior).toBe("deny");
});

// ---------- the Desk: a holder's question on an item's page ----------
test("an item's page, several questions: words typed on question 2 answer question 2 only", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st, qs) => { st.items.find((i) => i.id === "n-focus-ask").tool_input.questions = qs; }, Q3);
  await openDesk(page);
  await page.locator('.dk-items [data-desk-item="d1"]').click();
  const pg = page.locator(".dk-right"), box = pg.locator('textarea[data-text="n-focus-ask"]');
  await pg.locator(".qc-opt", { hasText: "Drop it" }).click();
  await pg.locator(".qc-tab").nth(1).click();
  await pg.locator('[data-act="redirect"][data-id="n-focus-ask"]').click();
  await box.fill("just Working");
  await box.press("Enter");
  expect(await cue.calls("respond")).toEqual([]);
  await pg.locator(".qc-tab").nth(2).click();
  await pg.locator(".qc-opt", { hasText: "Whole UI suite" }).click();
  await pg.locator('[data-act="submit-answers"]').click();
  expect((await decisionOf(cue, "n-focus-ask")).answers).toEqual({ [Q3[0].question]: "Drop it", [Q3[1].question]: "just Working", [Q3[2].question]: "Whole UI suite" });
});

test("an item's IF PICKED options: Pick sends that option", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const it = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1");
    Object.assign(it, { ask: null, state: "needs_you", next: [{ option: "A", title: "Build A" }, { option: "B", title: "Build B" }] });
  });
  await openDesk(page);
  await page.locator('.dk-items [data-desk-item="d1"]').click();
  await page.locator('[data-desk-act="pick"][data-on="B"]').first().click();
  expect(JSON.stringify(await cue.calls("desk_item_act"))).toContain("\"B\"");
});

// ---------- the Desk lead's own card ----------
async function leadAsk(cue, page, qs) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, qs) => {
    st.sessions.find((s) => s.session_id === "lead").state = "deciding";
    st.items.push({ ...st.items[0], id: "n-lq", agent_id: "", agent_name: "", desk: true, hosted: false, tool_input: { questions: qs } });
  }, qs);
  const ask = page.locator(".dk-right .dk-ask");
  await ask.locator(".act-card").waitFor();
  return ask;
}

test("the lead's card: your own words answer it at once", async ({ cue, page }) => {
  const ask = await leadAsk(cue, page, [{ question: "Land #12 first, or #14?", header: "Desk", multiSelect: false, options: [{ label: "#12 first" }, { label: "#14 first" }] }]);
  await ask.locator('[data-act="redirect"]').click();
  await ask.locator('textarea[data-text="n-lq"]').fill("together, one landing");
  await ask.locator('textarea[data-text="n-lq"]').press("Enter");
  expect((await decisionOf(cue, "n-lq")).answers).toEqual({ "Land #12 first, or #14?": "together, one landing" });
});

test("the lead's card of two questions: words typed on question 2 answer question 2 only", async ({ cue, page }) => {
  const ask = await leadAsk(cue, page, [Q3[0], Q3[2]]);
  await ask.locator(".qc-opt", { hasText: "Keep it" }).click();
  await ask.locator(".qc-tab").nth(1).click();
  await ask.locator('[data-act="redirect"]').click();
  await ask.locator('textarea[data-text="n-lq"]').fill("none yet");
  await ask.locator('textarea[data-text="n-lq"]').press("Enter");
  expect(await cue.calls("respond")).toEqual([]);
  await ask.locator('[data-act="submit-answers"]').click();
  expect((await decisionOf(cue, "n-lq")).answers).toEqual({ [Q3[0].question]: "Keep it", [Q3[2].question]: "none yet" });
});

// #1625: the card is a row of Needs you over the box (the box used to give way to it); the box stays under it.
test("the lead's card: a row of Needs you, its chat box under it; nothing answers it but you", async ({ cue, page }) => {
  await leadAsk(cue, page, [Q3[0]]);
  await expect(page.locator(".dk-right [data-needs-you] .dk-ask")).toHaveCount(1);
  await expect(page.locator(".dk-right .dk-pgf > .foot:not(.held) .composer")).toHaveCount(1);
  expect(await cue.calls("respond")).toEqual([]);
});

// ---------- the notch: a Desk's tab is its lead's chat (#1767), its question card the Board's own ----------
/** The notch opened on the cue Desk's tab, the lead's own question (`qs`) at the foot of its chat. */
async function notch(cue, page, qs) {
  await page.setViewportSize({ width: 588, height: 491 });
  await page.addInitScript(() => Object.defineProperty(Screen.prototype, "height", { get: () => 982 }));
  await cue.openMini("desk", "notch", {});
  await cue.change((st, qs) => { Object.assign(st.items.find((i) => i.id === "n-focus-ask"), { agent_id: "", agent_name: "", tool_input: { questions: qs } }); }, qs);
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator('.m-chat .m-tab.on[data-mopen="lead"]').waitFor();
  const pg = page.locator(".m-chat .active-pane"), box = pg.locator('textarea[data-text="n-focus-ask"]');
  return {
    pg,
    type: async (text) => {
      if (!(await box.count())) await pg.locator('[data-act="redirect"][data-id="n-focus-ask"]').click();
      await box.fill(text);
      await box.press("Enter");
    },
    send: pg.locator('[data-act="submit-answers"]'),
  };
}

test("the notch: a card of several questions answers all of them at once; words typed on question 3 answer question 3 only", async ({ cue, page }) => {
  const c = await notch(cue, page, Q3);
  await c.pg.locator(".qc-opt", { hasText: "Keep it" }).click();
  await c.pg.locator(".qc-tab").nth(1).click();
  await c.pg.locator(".qc-opt", { hasText: "Working" }).click();
  await c.pg.locator(".qc-tab").nth(2).click();
  await c.type("only the band's spec");
  expect(await cue.calls("respond")).toEqual([]);
  await c.send.click();
  expect((await decisionOf(cue, "n-focus-ask")).answers).toEqual({ [Q3[0].question]: "Keep it", [Q3[1].question]: "Working", [Q3[2].question]: "only the band's spec" });
});

test("the notch: a pick-any question it suggests answers for: your words go with the ticks", async ({ cue, page }) => {
  const c = await notch(cue, page, [{ ...ANY[0], options: [{ label: "Redis (Recommended)" }, { label: "LRU" }] }]);
  await c.type("and a disk cache");
  expect(await cue.calls("respond")).toEqual([]);
  await c.send.click();
  expect((await decisionOf(cue, "n-focus-ask")).answers).toEqual({ "Which cache?": "Redis (Recommended), and a disk cache" });
});

// ---------- Before you go (Away) ----------
test("Before you go: pick any, ticked plus your words, sent once", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("desk_away_set", (args) => (CueBridge.world.state.desk.projects.find((x) => x.project === args.desk).away = { ...args.away, active: args.away.on, ended: "", since: Date.now(), spent: 0 }));
  await cue.override("desk_away_sweep", () => false);
  await openDesk(page);
  await cue.change((st, any) => {
    st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d1").state = "working";
    const ask = st.items.find((i) => i.id === "n-focus-ask");
    ask.status = "answered";
    st.items.push({ ...ask, status: "pending", desk: true, id: "n-away", session_id: "lead", agent_id: "", agent_name: "", tool_input: { questions: any } });
  }, ANY);
  await page.locator(".dk-items .dk-aw-sw").click();
  const card = page.locator(".dk-aw-dialog .dk-aw-ask");
  await card.locator(".qc-opt", { hasText: "LRU" }).click();
  await card.locator('[data-act="redirect"]').click();
  await card.locator('textarea[data-text="n-away"]').fill("and a disk cache");
  await card.locator('textarea[data-text="n-away"]').press("Enter");
  expect(await cue.calls("respond")).toEqual([]);
  await slowRespond(cue);
  await card.locator('[data-act="submit-answers"]').click();
  await card.locator('[data-act="submit-answers"]').click({ force: true, timeout: 500 }).catch(() => {});
  await page.waitForTimeout(600);
  const sent = await cue.calls("respond");
  expect(sent).toHaveLength(1);
  expect(sent[0].args.decision.answers).toEqual({ "Which cache?": "LRU, and a disk cache" });
});
