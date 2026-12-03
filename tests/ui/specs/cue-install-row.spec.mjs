// Cue updating itself is one of every chat's background rows (#963): drawn as a script's row above the box (its name,
// its live dot, its newest log line), not only in the Desk lead's chat; a click opens the chat's Scripts tab with the
// update in full as any script opens (its log), and ‹ Scripts comes back to that tab. A failed one still has Show why.
import { test, expect, openDesk } from "./cue.mjs";

const install = (cue, x) => cue.change((st, x) => { st.desk.install = x && { ...x, at: Date.now(), began: Date.now() - 120000 }; }, x);

test("a Desk session that isn't the lead shows Cue's update as a script row; a click opens it in its Scripts tab with its log (#963)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await install(cue, { step: "building", items: ["d3"], line: "Compiling cue v0.1.90", log: "Building from main\nCompiling cue v0.1.90" });
  const row = sp.locator('.ag-board [data-key="cue-install"]');
  await expect(row).toHaveCount(1);
  await expect(row.locator(".bg-name")).toHaveText("Cue update");
  await expect(row.locator(".bg-meta")).toContainText("· #d3 · Building ·");
  await expect(row.locator(".dot-live")).toHaveCount(1);
  // What it's doing right now: its newest log line, as it changes.
  await expect(row.locator(".bg-tail")).toHaveText("Compiling cue v0.1.90");
  await install(cue, { step: "installing", items: ["d3"], line: "Copying Cue.app", log: "Building from main\nCompiling cue v0.1.90\nCopying Cue.app" });
  await expect(row.locator(".bg-tail")).toHaveText("Copying Cue.app");
  await expect(row.locator(".bg-meta")).toContainText("Installing");
  // The Scripts tab counts it as running.
  await expect(sp.locator('[data-desk-c-stab="scripts"] .stab-n .dot-live')).toHaveCount(1);

  // A click: the Scripts tab, the update in full.
  await row.click();
  // On the Desk the view fills the page in the chat's place (desk/page.js deskReader, b7d670dd55): the Scripts tab shows
  // again, picked, on ‹ Scripts.
  const head = page.locator(".dk-right .ag-view-head");
  await expect(head).toContainText("Cue update");
  await expect(page.locator(".dk-right .bg-view-out")).toContainText("Copying Cue.app");
  // ‹ Scripts: its Scripts tab, the update at the top of it.
  const back = page.locator(".dk-right .bg-view-head [data-helper-back]");
  await expect(back).toHaveText("‹Scripts");
  await back.click();
  await expect(head).toHaveCount(0);
  await expect(sp.locator('[data-desk-c-stab="scripts"]')).toHaveAttribute("aria-selected", "true");
  await expect(sp.locator('.dkn-spm .bg-page [data-key="cue-install"]')).toHaveCount(1);
  expect(await page.evaluate(() => chatTabOnBoard("host")), "not the Board's tab").toBe("");
  await expect(sp.locator("[title]")).toHaveCount(0);

  // Once it's over the row goes (how it ended is the Desk's Activity).
  await install(cue, null);
  await expect(sp.locator('[data-key="cue-install"]')).toHaveCount(0);
});

// The Desk lead's chat drew the update in its own tray, and the agents list on its box (#1285) drew it again: two
// identical "Cue update · Building" rows for one install (#1301). Now the box's list has it, once.
test("the Desk lead's chat shows one Cue update row while it builds, on its box (#1301)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await install(cue, { step: "building", items: ["d3"], line: "Compiling cue v0.1.90", log: "Compiling cue v0.1.90" });
  const right = page.locator(".dk-right");
  await expect(right.locator('.ag-board [data-key="cue-install"]')).toHaveCount(1);
  await expect(right.locator('[data-key="cue-install"]'), "one row in the whole page, none in the chat").toHaveCount(1);
  await expect(right.locator('.dk-chat [data-key="cue-install"]')).toHaveCount(0);
  await install(cue, null);
  await expect(right.locator('[data-key="cue-install"]')).toHaveCount(0);
});

test("a failed Cue update's row still has Show why, which opens its log (#963)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  // A failed one as cueInstallNow would hand it over: drawn straight from the row's own function.
  const html = await page.evaluate(() => {
    const keep = cueInstallNow;
    cueInstallNow = () => ({ step: "failed", bad: true, failed_step: "building", at: Date.now(), began: Date.now() - 60000, log: "error[E0425]: cannot find value" });
    try { return cueInstallRow("host"); } finally { cueInstallNow = keep; }
  });
  expect(html).toContain("data-cue-install-why");
  expect(html).toContain("failed</span> at build");
  expect(html).toContain("error[E0425]: cannot find value");
  await expect(sp).toBeVisible();
});
