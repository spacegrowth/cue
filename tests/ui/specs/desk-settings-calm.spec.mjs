// A Desk's settings, calm (#1258, design A6; #1263, option A of #1262): its Settings opens five rows, each a subject
// and its answer in a full sentence (desk_view's lands.qa), Change opening that row's choices in place and Done saving
// them; a box to tell the lead anything else, and a quiet All settings that opens every tab as before. The line under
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

test("the Desk's line says where its work goes; Settings opens five rows, a box for the lead and All settings", async ({ page, cue }) => {
  await open(page, cue);
  const line = page.locator(".dk-strip .dk-ab");
  await expect(line.locator(".dk-ab-words")).toHaveText(LINES[1]);
  await expect(line.locator(".dk-ab-change")).toHaveText("Settings");
  await line.locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator("#ld-title")).toHaveText(/^Settings for /);
  await expect(dlg.locator(".ld-esc")).toHaveText("Esc");
  await expect(dlg.locator(".ld-qa-q")).toHaveText(QA.map((r) => r.q));
  await expect(dlg.locator(".ld-qa-t")).toHaveText(QA.map((r) => r.a));
  await expect(dlg.locator(".ld-qa [data-ld-qa]")).toHaveText(["Change", "Change", "Change", "Change", "Change"]);
  await expect(dlg.locator(".ld-tell-box")).toHaveAttribute("placeholder", "Something else? Tell the lead…");
  // No tabs, no Save or Cancel here.
  await expect(dlg.locator("[data-ld-tab], [data-ld=save], [data-ld=cancel]")).toHaveCount(0);
  // All settings: every tab as before, with Save and Cancel.
  await dlg.locator("[data-ld=all]").click();
  await expect(dlg.locator("[data-ld-tab]")).toHaveCount(7);
  await expect(dlg.locator("[data-ld=save]")).toBeDisabled();
  await dlg.locator("[data-ld=cancel]").click();
  await expect(dlg).toHaveCount(0);
  // Opened again, it's the calm view; Esc closes it.
  await line.locator("[data-lands-change]").click();
  await expect(dlg.locator(".ld-qa")).toHaveCount(5);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
});

test("Change opens a row's choices in place and Done saves them; the sheet stays open", async ({ page, cue }) => {
  await open(page, cue);
  const desk = await page.evaluate(() => deskOf(deskSelection())?.id || deskOf(deskSelection())?.project);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const row = dlg.locator('[data-ld-qa-row="at_once"]');
  await row.locator("[data-ld-qa]").click();
  await expect(row.locator("[data-ld-qa]")).toHaveText("Done");
  await expect(row.locator(".ld-n")).toHaveText("3");
  await row.locator('[data-ld-n="at_once"][data-ld-by="-1"]').click();
  await expect(row.locator(".ld-n")).toHaveText("2");
  await row.locator("[data-ld-qa]").click();
  const sent = await cue.called("desk_lands_set", { desk });
  expect(sent.args.lands.at_once).toBe(2);
  await expect(row.locator("[data-ld-qa]")).toHaveText("Change");
  await expect(dlg).toHaveCount(1);
  // Nothing changed: Done just closes the row.
  const check = dlg.locator('[data-ld-qa-row="check"]');
  await check.locator("[data-ld-qa]").click();
  await expect(check.locator(".ld-seg")).toHaveCount(1);
  await check.locator("[data-ld-qa]").click();
  await expect(check.locator(".ld-seg")).toHaveCount(0);
});

test("a choice that sends work to GitHub asks Yes in its row; No puts it back", async ({ page, cue }) => {
  await open(page, cue);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const row = dlg.locator('[data-ld-qa-row="push"]');
  await row.locator("[data-ld-qa]").click();
  await row.locator('[data-ld-pick="after"]').click();
  await row.locator("[data-ld-qa]").click();
  await expect(row.locator(".ld-qa-yes")).toContainText("Finished work then goes to GitHub on its own. Save this?");
  await row.locator("[data-ld=qa-no]").click();
  await expect(row.locator(".ld-qa-yes")).toHaveCount(0);
  await expect(row.locator('[data-ld-pick="never"]')).toHaveAttribute("aria-checked", "true");
  // Yes saves it.
  await row.locator('[data-ld-pick="ask"]').click();
  await row.locator("[data-ld-qa]").click();
  await expect(row.locator(".ld-qa-yes")).toContainText("each time you say yes");
  await row.locator("[data-ld=qa-yes]").click();
  const sent = await cue.called("desk_lands_set");
  expect(sent.args.lands.push).toBe("ask");
  await expect(row.locator("[data-ld-qa]")).toHaveText("Change");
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

test("a new Desk's chat shows the hello and its settings pinned at the top, Getting ready till the lead's first reply, then Ready", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const hello = "Hi, I'm setting up cue's Desk. This is how it runs; it changes as you tell me. You can talk to me now.";
  // A lead just started: nothing in its chat yet, and no earlier messages to load.
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  await cue.change((st, [hello, rows]) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    d.hello = hello;
    d.card = { rows };
    d.items = [];
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread = [];
    s.state = "working";
  }, [hello, CARD]);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-hello")).toContainText("Hi, I'm setting up");
  const card = chat.locator(".dk-setcard");
  await expect(card.locator(".dk-setcard-st")).toHaveText("Getting ready");
  await expect(card.locator(".dk-setcard-k")).toHaveText(CARD.map((r) => r.k));
  await expect(card.locator(".dk-setcard-v")).toHaveText(CARD.map((r) => r.v));
  // Pinned at the top of the chat (#1320), above the hello, open while the Desk has no items.
  await expect(chat.locator(":scope > .dk-setpin:first-child .dk-setcard")).toHaveCount(1);
  await expect(chat.locator(".dk-setpin")).toHaveCSS("position", "sticky");
  // The lead's first reply is there and its turn is over: the hello is that reply, drawn once, Ready.
  await cue.change((st, hello) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread = [...(s.thread || []), { role: "agent", text: hello, at_ms: Date.now() }];
    s.state = "waiting";
  }, hello);
  await expect(chat.locator(".dk-hello")).toHaveCount(0);
  await expect(card.locator(".dk-setcard-st")).toHaveText("Ready");
  await expect(chat.locator(".dk-setcard")).toHaveCount(1);
});

test("what you tell the lead changes the card's row at once, marked you said, with Undo; a change off this Mac asks Yes or No on its row", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  // "only two at a time": the lead saved it at once (change lands-1, undoable).
  await cue.change((st, rows) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    d.hello = "Hi, I'm setting up cue's Desk. This is how it runs; it changes as you tell me. You can talk to me now.";
    d.card = { rows: rows.map((r) => (r.key === "at_once" ? { ...r, v: "2 items", said: "lands-1", at: Date.now() - 60000, how: "said" } : r)) };
    d.lands_undo = ["lands-1"];
    d.items = [];
    st.sessions.find((x) => x.session_id === d.lead.sid).thread = [];
  }, CARD);
  const card = page.locator(".dk-chat .dk-setcard");
  const atOnce = card.locator('[data-card-row="at_once"]');
  await expect(atOnce.locator(".dk-setcard-v")).toHaveText("2 items");
  await expect(atOnce.locator(".dk-setcard-when")).toHaveText(/^you said \d{1,2}:\d\d[ap]m$/);
  await expect(card.locator(".dk-setcard-r.hl")).toHaveCount(1);
  await atOnce.locator(".dk-setcard-undo").click();
  await cue.called("desk_lands_undo", { id: "lands-1" });
  await expect(atOnce.locator(".dk-setcard-undo")).toHaveCount(0);
  await expect(card.locator(".dk-setcard-r.hl")).toHaveCount(0);
  // "send finished work to GitHub too": the lead's card for it waits on you, shown on the GitHub row.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    st.items.push({ id: "ask-gh", kind: "question", desk: true, session_id: d.lead.sid, project: d.project, at: Date.now(), tool_name: "AskUserQuestion",
      tool_input: { desk_id: d.project, questions: [{ question: "Change how work lands on cue: push → ask me first?", header: "", options: [{ label: "Yes" }, { label: "No" }], multiSelect: false }],
        desk_lands: { now: "Then into the project. Nothing goes to GitHub.", after: "Then into the project, and to GitHub once you say yes.", card: [{ key: "push", was: "Never", to: "Once you say yes" }] } } });
  });
  const gh = card.locator('[data-card-row="push"]');
  await expect(gh.locator(".dk-setcard-was")).toHaveText("Never");
  await expect(gh).toContainText("→ Once you say yes");
  await gh.locator('[data-desk-card-ans="yes"]').click();
  await cue.called("respond", { id: "ask-gh", decision: { behavior: "allow", answers: { "Change how work lands on cue: push → ask me first?": "Yes" } } });
});

test("once the Desk has items its settings close to an icon; open, its buttons set a row; a change opens it a moment, then a dot stays", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const picks = { model: { on: "default", of: [["default", "Default"], ["sonnet", "Sonnet"], ["opus", "Opus"]] }, at_once: { on: "3", of: ["1", "2", "3", "4"].map((n) => [n, n]) } };
  await cue.change((st, [rows, picks]) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    d.card = { rows: rows.map((r) => ({ ...r, pick: picks[r.key] || null })) };
  }, [CARD, picks]);
  const chat = page.locator(".dk-chat");
  expect(await page.evaluate(() => deskOf(deskSelection()).items.length)).toBeGreaterThan(0);
  // Closed: the icon alone, no strip, no dot.
  const icon = chat.locator(".dk-setpin.shut .dk-setpin-btn");
  await expect(icon).toBeVisible();
  await expect(chat.locator(".dk-setcard")).toHaveCount(0);
  await expect(icon.locator(".dk-setpin-dot")).toHaveCount(0);
  // Just a mild down arrow: one icon, no border, fill or shadow.
  await expect(icon.locator("svg")).toHaveCount(1);
  await expect(icon).toHaveCSS("border-top-style", "none");
  await expect(icon).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(icon).toHaveCSS("box-shadow", "none");
  await icon.click();
  const model = chat.locator('[data-card-row="model"]');
  await expect(model.locator(".dk-setcard-seg button")).toHaveText(["Default", "Sonnet", "Opus"]);
  await expect(model.locator("button.on")).toHaveText("Default");
  await model.locator('[data-desk-card-set="sonnet"]').click();
  await cue.called("desk_card_set", { key: "model", to: "sonnet" });
  await expect(model.locator("button.on")).toHaveText("Sonnet");
  await expect(model.locator(".dk-setcard-when")).toHaveText(/^you set /);
  await chat.locator(".dk-setcard-fold").click();
  await expect(chat.locator(".dk-setcard")).toHaveCount(0);
  // The lead saves "two at a time": the block opens with just that row lit, then closes again, a dot on its icon.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    Object.assign(d.card.rows.find((r) => r.key === "at_once"), { v: "2 items", at: Date.now(), how: "said" });
    d.card.rows.find((r) => r.key === "at_once").pick.on = "2";
  });
  await expect(chat.locator(".dk-setcard-r.hl")).toHaveCount(1);
  await expect(chat.locator(".dk-setcard-r")).toHaveCount(1);
  await expect(chat.locator('.dk-setcard-r.hl[data-card-row="at_once"] button.on')).toHaveText("2");
  await expect(chat.locator(".dk-setcard")).toHaveCount(0, { timeout: 9000 });
  await expect(icon.locator(".dk-setpin-dot")).toHaveCount(1);
  await icon.click();
  await chat.locator(".dk-setcard-fold").click();
  await expect(icon.locator(".dk-setpin-dot")).toHaveCount(0);
});

test("what you tell the lead goes to it as a message; the sheet closes on the lead's chat", async ({ page, cue }) => {
  await open(page, cue);
  const desk = await page.evaluate(() => deskOf(deskSelection())?.project);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator("[data-ld=tell]").click();   // nothing typed: nothing sent
  await expect(dlg).toHaveCount(1);
  await dlg.locator(".ld-tell-box").fill("only 2 at a time");
  await dlg.locator("[data-ld=tell]").click();
  await expect(dlg).toHaveCount(0);
  const sent = await cue.called("desk_send", { project: desk });
  expect(sent.args.text).toBe("only 2 at a time");
  await expect(page.locator(".dk-right, .dk-board").first()).toContainText("only 2 at a time");
  // Enter sends too.
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await dlg.locator(".ld-tell-box").fill("send finished work to GitHub too");
  await dlg.locator(".ld-tell-box").press("Enter");
  await expect(dlg).toHaveCount(0);
  await cue.called("desk_send", { project: desk, text: "send finished work to GitHub too" });
});
