// The Inbox and the Desk (#1523): a Desk session's permission waits in the Inbox like any other (the Desk's own card,
// answered with the same respond, so it clears on the Desk too), and a message the Desk lead sent says it's from the
// Desk lead, with Open Desk chat instead of a reply box.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const tabOf = (page) => page.locator('.switch-view [data-view="inbox"]');
const rowOf = (page, key) => page.locator(`.inb-list [data-inb-row="${key}"]`);
const reader = (page) => page.locator(".inb-rd");

/** A permission from "host", a session on the Desk "cue", waiting now. */
const deskAsk = (cue) => cue.change((st) => {
  const at = now() - 3 * 60000;
  st.items.push({ id: "dp1", kind: "permission", harness: "claude", session_id: "host", cwd: "/x/cue", project: "cue", tool_name: "Bash",
    tool_input: { command: "npm run build", description: "Build the window" }, suggestions: [], context: [], created_ms: at, status: "pending", outcome: "" });
});
/** A message the Desk lead ("lead", of Desk "cue") sent when an item was done. */
const leadMsg = (cue, page) => page.evaluate(() => now()).then((at) => cue.emit("inbox", [
  { id: "desk:cue:when:d2:1:0", kind: "msg", run_id: "", session_id: "lead", title: "Header fix is in", body: "Scroll any chat: the header stays at the top.", said: "", at_ms: at - 60000, read_ms: null, done_ms: null },
]));

test("a Desk session's permission waits in the Inbox, and Allow there answers the Desk's own card", async ({ cue, page }) => {
  await cue.open("desk");
  await deskAsk(cue);
  await tabOf(page).click();
  const row = rowOf(page, "ask:dp1");
  await expect(row.locator(".inb-t2")).toHaveText(/a Desk session$/);
  await row.click();
  await expect(reader(page).locator(".inb-rm")).toContainText("Desk session · ");
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Mark as unread", "Open on the Desk"]);
  await expect(reader(page).locator(".inb-req")).toContainText("npm run build");
  await reader(page).locator('.inb-ask [data-act="allow"]').click();
  expect((await cue.called("respond", { id: "dp1" })).args.decision).toEqual({ behavior: "allow" });
  await expect(rowOf(page, "ask:dp1")).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => state.items.some((i) => i.id === "dp1" && i.status === "pending"))).toBe(false);
});

test("Open on the Desk opens the session where it lives on its Desk", async ({ cue, page }) => {
  await cue.open("desk");
  await deskAsk(cue);
  await tabOf(page).click();
  await rowOf(page, "ask:dp1").click();
  await reader(page).locator("[data-inb-chat]").click();
  await expect.poll(() => page.evaluate(() => view)).toBe("desk");
});

test("a message from the Desk lead says so, and opens the Desk chat instead of a reply box", async ({ cue, page }) => {
  await cue.open("desk");
  await leadMsg(cue, page);
  await tabOf(page).click();
  const row = rowOf(page, "rec:desk:cue:when:d2:1:0");
  await expect(row.locator(".inb-t2")).toHaveText("From the Desk lead · Scroll any chat: the header stays at the top.");
  await row.click();
  await expect(reader(page).locator(".inb-asked")).toHaveText("From the Desk lead");
  await expect(reader(page).locator(".inb-rm")).toContainText("Desk lead");
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Mark as unread", "Open Desk chat", "Archive"]);
  await expect(reader(page).locator(".inb-rf textarea")).toHaveCount(0);
  await reader(page).locator("[data-inb-chat]").click();
  await expect.poll(() => page.evaluate(() => view)).toBe("desk");
  await expect.poll(() => page.evaluate(() => deskTab)).toBe("lead");
});

test("what one Desk's lead told another is no high-risk call, whatever its words speak of (#2007)", async ({ cue, page }) => {
  await cue.open("desk");
  const risk = (text) => page.evaluate((t) => deskDecRisk({ text: t, why: "", undo: "can" }, { it: null, later: [] })[0], text);
  expect(await risk("Told docs's lead: nobody here will delete files or push")).toBe("lo");
  expect(await risk("docs's lead told this Desk: please delete old files")).toBe("lo");
  expect(await risk("Delete old files in the build folder")).toBe("hi");
});

const SCREENS = { "inbox-desk-ask": "ask:dp1", "inbox-desk-lead": "rec:desk:cue:when:d2:1:0" };
for (const [name, key] of Object.entries(SCREENS)) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    await page.setViewportSize({ width: 1120, height: 720 });
    await cue.open("desk", { frozen: true });
    await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
    if (name === "inbox-desk-ask") await deskAsk(cue);
    else await leadMsg(cue, page);
    await tabOf(page).click();
    await rowOf(page, key).click();
    await expect(reader(page)).toHaveAttribute("data-inb-open", key);
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
    const r = compareShot(name, await page.screenshot({ animations: "disabled", caret: "hide" }));
    expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
    expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
  });
}
