// A Desk's settings (#1354, option D of #1351): six questions down the side, each with its answer in a few words, the
// picked one's choices on the right, each change saved at once with Undo; a box to tell the lead what to change. The line under
// the Desk's name says where its finished work goes. A new Desk shows its lead's hello in the chat at once.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const LINES = ["Checked with build and lint.", "Then into the project. Nothing goes to GitHub.", "Asks you before a release or deleting anything."];
const QA = [
  { key: "check", q: "Before an item counts as done", a: "Cue runs your build and lint. If either fails, the item goes back to be fixed." },
  { key: "done", q: "When an item is done", a: "Its changes are added to your project, here on this Mac. You check it under Waiting on you." },
  { key: "push", q: "Sent to GitHub", a: "Never." },
  { key: "ask", q: "Asks you first before", a: "A release or deleting anything." },
  { key: "at_once", q: "Items at the same time", a: "Up to 3." },
];
async function open(page, cue) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, [lines, qa]) => { for (const d of st.desk.projects) if (d.lands) { d.lands.lines = lines; d.lands.qa = qa; d.lands.set.push = "never"; d.lands.set.at_once = 3; } }, [LINES, QA]);
  await deskAllSessions(page);
}

test("the Desk's line says where its work goes; Settings opens six questions down the side and a box to tell the lead (#1354)", async ({ page, cue }) => {
  await open(page, cue);
  const line = page.locator(".dk-strip .dk-ab");
  await expect(line.locator(".dk-ab-words")).toHaveText(LINES[1]);
  await expect(line.locator(".dk-ab-change")).toHaveText("Settings");
  await line.locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator("#ld-title")).toHaveText(/^Settings for /);
  await expect(dlg.locator(".ld-esc")).toHaveText("Esc");
  await expect(dlg.locator(".ld-side-q .ld-side-t")).toHaveText(["Where does work run?", "How is it checked?", "How does it land?", "What happens after?", "When does it stop for you?", "Crew", "Limits"]);
  for (const a of await dlg.locator(".ld-side-q .ld-side-a").allTextContents()) expect(a.trim()).not.toBe("");
  await expect(dlg.locator(".ld-tell-box")).toHaveAttribute("placeholder", "Tell the lead what to change…");
  // No tabs, no Save or Cancel: each change saves at once.
  await expect(dlg.locator("[data-ld-tab], [data-ld=save], [data-ld=cancel]")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
});

test("a change saves at once and shows Undo; the sheet stays open", async ({ page, cue }) => {
  await open(page, cue);
  const desk = await page.evaluate(() => deskOf(deskSelection())?.id || deskOf(deskSelection())?.project);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator(".ld-n")).toHaveText("3");
  await dlg.locator('[data-ld="less"]').click();
  await expect(dlg.locator(".ld-n")).toHaveText("2");
  const sent = await cue.called("desk_lands_set", { desk });
  expect(sent.args.lands.at_once).toBe(2);
  await expect(dlg.locator('.ld-undo [data-ld="undo"]')).toBeVisible();
  await expect(dlg).toHaveCount(1);
  // Undo puts it back, saved again.
  await dlg.locator('.ld-undo [data-ld="undo"]').click();
  await expect(dlg.locator(".ld-n")).toHaveText("3");
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands.at_once).toBe(3);
});

test("a choice that sends work to GitHub asks Yes first; No puts it back", async ({ page, cue }) => {
  await open(page, cue);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="after"]').click();
  await dlg.locator('[data-ld-part="push"][data-ld-pick="after"]').click();
  await expect(dlg.locator(".ld-qa-yes")).toContainText("Finished work then goes to GitHub on its own. Save this?");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  // Another change while it asks saves nothing: only Yes does.
  await dlg.locator('[data-ld-q="run"]').click();
  await dlg.locator('[data-ld="less"]').click();
  await expect(dlg.locator(".ld-qa-yes")).toContainText("Finished work then goes to GitHub on its own. Save this?");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await dlg.locator('[data-ld-q="after"]').click();
  await dlg.locator("[data-ld=qa-no]").click();
  await expect(dlg.locator(".ld-qa-yes")).toHaveCount(0);
  await expect(dlg.locator('[data-ld-part="push"][data-ld-pick="never"]')).toHaveAttribute("aria-checked", "true");
  // Yes saves it.
  await dlg.locator('[data-ld-part="push"][data-ld-pick="ask"]').click();
  await expect(dlg.locator(".ld-qa-yes")).toContainText("each time you say yes");
  await dlg.locator("[data-ld=qa-yes]").click();
  const sent = await cue.called("desk_lands_set");
  expect(sent.args.lands.push).toBe("ask");
  await expect(dlg.locator(".ld-qa-yes")).toHaveCount(0);
});

// The settings card's rows as desk_view's `card` gives them (desk/plain.rs card).
const CARD = [
  { key: "model", k: "Model", v: "Claude Code's default" },
  { key: "works_on", k: "Works on", v: "This Mac" },
  { key: "check", k: "Checks before done", v: "Your build and lint" },
  { key: "done", k: "When it's done", v: "Added to your project here" },
  { key: "push", k: "GitHub", v: "Never" },
  { key: "ask", k: "Asks you first", v: "Before a release or deleting anything" },
  { key: "at_once", k: "At the same time", v: "3 items" },
];
const HELLO = "Hi, I'm setting up cue's Desk. This is how it runs; it changes as you tell me. You can talk to me now.";
const QS = ["Where does work run?", "How is it checked?", "How does it land?", "What happens after?", "When does it stop for you?", "Crew", "Limits"];

test("a new Desk's hello ends with the seven Settings questions and Open Settings; Getting ready is under the tabs; nothing is pinned (#1734)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // A lead just started: nothing in its chat yet, and no earlier messages to load.
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  await cue.change((st, [hello, rows]) => {
    const d = st.desk.projects.find((x) => x.lead?.sid && x.lands);
    d.hello = hello;
    d.card = { rows };
    d.items = [];
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread = [];
    s.state = "working";
  }, [HELLO, CARD]);
  const chat = page.locator(".dk-chat");
  const hello = chat.locator(".dk-hello");
  await expect(hello).toContainText("Hi, I'm setting up");
  await expect(hello.locator(".dk-hset-q b")).toHaveText(QS);
  for (const a of await hello.locator(".dk-hset-q span").allTextContents()) expect(a.trim()).not.toBe("");
  await expect(hello.locator(".dk-hset-open")).toHaveText("Open Settings");
  await expect(hello.locator(".dk-hset-t")).toHaveText(/^Settings for /);
  // No pinned table, no down arrow.
  await expect(page.locator(".dk-setpin, .dk-setcard")).toHaveCount(0);
  // Getting ready: the line under the tabs, not in the chat.
  const ready = page.locator(".dk-ready");
  await expect(ready).toHaveText("Getting ready · you can type now");
  await expect(page.locator(".dk-chat .dk-ready")).toHaveCount(0);
  // A question opens Settings at it.
  await hello.locator('.dk-hset-q[data-lands-q="after"]').click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator(".ld-side-q.on .ld-side-t")).toHaveText("What happens after?");
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await hello.locator(".dk-hset-open").click();
  await expect(dlg.locator("#ld-title")).toHaveText(/^Settings for /);
  await page.keyboard.press("Escape");
  // The lead's first reply is in and its turn is over: the hello is that reply, its Settings under it, and ready.
  await cue.change((st, hello) => {
    const d = st.desk.projects.find((x) => x.lead?.sid && x.lands);
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread = [...(s.thread || []), { role: "agent", text: hello, at_ms: Date.now() }];
    s.state = "waiting";
  }, HELLO);
  await expect(chat.locator(".dk-hello")).toHaveCount(0);
  await expect(chat.locator(".dk-hset-row .dk-hset-q")).toHaveCount(QS.length);
  await expect(ready).toHaveCount(0);
});

test("the gear beside ⋯ on the Dispatcher's header opens Settings (#1734)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const gear = page.locator(".dk-hgear");
  await expect(gear).toHaveCount(1);
  await expect(gear).toHaveAttribute("aria-label", "Desk settings");
  await expect(page.locator(".dk-setpin")).toHaveCount(0);
  await gear.click();
  await expect(page.locator(".ld-dialog #ld-title")).toHaveText(/^Settings for /);
});

test("a setting the lead changes shows once in its chat as a Settings row, what it was struck through, with Undo (#1734)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  // "only two at a time": the lead saved it at once (change lands-1, undoable).
  await cue.change((st, rows) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    d.card = { rows: rows.map((r) => (r.key === "at_once" ? { ...r, v: "2 items", was: "3 items", said: "lands-1", at: Date.now() - 60000, how: "said" } : r)) };
    d.lands_undo = ["lands-1"];
    st.sessions.find((x) => x.session_id === d.lead.sid).thread = [{ role: "agent", text: "Saved: two at a time.", at_ms: Date.now() - 30000 }];
  }, CARD);
  const row = page.locator(".dk-chat .dk-setrow");
  await expect(row).toHaveCount(1);
  await expect(row.locator(".dk-setrow-t")).toHaveText("Settings · At the same time: 3 items → 2 items");
  await expect(row.locator(".dk-setrow-was")).toHaveText("3 items");
  await row.locator(".dk-setrow-undo").click();
  await cue.called("desk_lands_undo", { id: "lands-1" });
  await expect(row.locator(".dk-setrow-undo")).toHaveCount(0);
  await expect(row.locator(".dk-setrow-done")).toHaveText("Undone");
});

test("a setting the card has no row for, changed by the lead itself, shows as a Settings row with Undo; no Yes/No card (#1747)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  // The lead raised a limit and sent work to GitHub itself: both saved at once (changes lands-2, lands-3).
  await cue.change((st, rows) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    const at = Date.now() - 60000;
    d.card = { rows: [
      ...rows.map((r) => (r.key === "push" ? { ...r, v: "Right away", was: "Never", said: "lands-3", at: at + 1000, how: "said" } : r)),
      { key: "x:queue wait", k: "A queued item waits", v: "40 minutes", was: "", said: "lands-2", at, how: "said", pick: null },
    ] };
    d.lands_undo = ["lands-2", "lands-3"];
    st.sessions.find((x) => x.session_id === d.lead.sid).thread = [{ role: "agent", text: "Done: both saved.", at_ms: Date.now() - 30000 }];
  }, CARD);
  const rows = page.locator(".dk-chat .dk-setrow");
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0).locator(".dk-setrow-t")).toHaveText("Settings · A queued item waits: 40 minutes");
  await expect(rows.nth(1).locator(".dk-setrow-t")).toHaveText("Settings · GitHub: Never → Right away");
  // Nothing asks Yes or No in the lead's chat.
  await expect(page.locator(".dk-chat").getByRole("button", { name: "Yes", exact: true })).toHaveCount(0);
  await rows.nth(0).locator(".dk-setrow-undo").click();
  await cue.called("desk_lands_undo", { id: "lands-2" });
  await expect(rows.nth(0).locator(".dk-setrow-done")).toHaveText("Undone");
  await expect(rows.nth(1).locator(".dk-setrow-undo")).toHaveCount(1);
});

test("what you tell the lead goes to it as a message; the settings stay open and say it was sent", async ({ page, cue }) => {
  await open(page, cue);
  const desk = await page.evaluate(() => deskOf(deskSelection())?.project);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator("[data-ld=tell]").click();   // nothing typed: nothing sent
  await expect(dlg.locator(".ld-told")).toHaveCount(0);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await dlg.locator(".ld-tell-box").fill("only 2 at a time");
  await dlg.locator("[data-ld=tell]").click();
  const sent = await cue.called("desk_send", { project: desk });
  expect(sent.args.text).toBe("only 2 at a time");
  await expect(dlg).toHaveCount(1);
  await expect(dlg.locator(".ld-told")).toHaveText("Sent to the lead. What it changes opens here, lit, with Undo.");
  // Enter sends too.
  await dlg.locator(".ld-tell-box").fill("send finished work to GitHub too");
  await dlg.locator(".ld-tell-box").press("Enter");
  await cue.called("desk_send", { project: desk, text: "send finished work to GitHub too" });
});
