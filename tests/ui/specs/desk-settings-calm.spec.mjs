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

test("a new Desk's chat shows the lead's hello at once, Getting ready under it, until the lead's own reply", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const hello = "Hi, I run this Desk. Here's how I'll handle each item you add:\n\n- Before it counts as done, Cue runs your build and lint.\n- Nothing goes to GitHub.\n\nAdd your first item on the right, or tell me what to change.";
  // A lead just started: nothing in its chat yet, and no earlier messages to load.
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  await cue.change((st, hello) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    d.hello = hello;
    st.sessions.find((x) => x.session_id === d.lead.sid).thread = [];
  }, hello);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-hello")).toContainText("Hi, I run this Desk.");
  await expect(chat.locator(".dk-hello li")).toHaveText(["Before it counts as done, Cue runs your build and lint.", "Nothing goes to GitHub."]);
  await expect(chat.locator(".dk-hello-wait")).toHaveText("Getting ready · you can type now");
  // The lead's first reply is there: the hello is that reply, drawn once.
  await cue.change((st, hello) => {
    const d = st.desk.projects.find((x) => x.lead?.sid);
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread = [...(s.thread || []), { role: "agent", text: hello, at_ms: Date.now() }];
  }, hello);
  await expect(chat.locator(".dk-hello")).toHaveCount(0);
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
