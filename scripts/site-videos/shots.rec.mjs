// The website's screenshots (site/shots), taken from Cue's own window on the UI tests' world with every name in it
// renamed to made-up ones (rename.mjs). Each goes to $SHOTS_OUT/<name>.png at twice the window's size.
// The voice island and live captions are drawn by the Mac, not the window: they aren't taken here.
import { test, expect } from "../../tests/ui/specs/cue.mjs";
import { renameInPage } from "./rename.mjs";

const OUT = process.env.SHOTS_OUT || "/tmp/cue-site-shots";
const WINDOW = { width: 1360, height: 860 };
test.use({ viewport: WINDOW, deviceScaleFactor: 2 });

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
/** The open session's card: its chat, steps and tabs. */
const pane = (page) => page.locator(".active-pane").first();

/** The window drawn and still: fonts in, two frames since the last change, nothing under the pointer. */
async function still(page) {
  await page.mouse.move(0, 0);
  await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
  await page.waitForTimeout(400);
}
const take = async (page, name, loc) => { await still(page); await (loc || page).screenshot({ path: `${OUT}/${name}.png`, animations: "disabled", caret: "hide" }); };

async function open(cue, page, flags) {
  await renameInPage(page);
  await cue.open("board-waiting", { frozen: true, flags });
  await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
}

test("board", async ({ cue, page }) => {
  await open(cue, page);
  await page.locator('.nrow[data-big="n6"]').waitFor();
  await take(page, "board");
});

test("board, dark", async ({ cue, page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open(cue, page);
  await page.locator('.nrow[data-big="n6"]').waitFor();
  await take(page, "board-dark");
});

test("insights", async ({ cue, page }) => {
  await open(cue, page);
  await page.locator('[data-view="insights"]').click();
  await page.waitForFunction(() => CueBridge.called("insights_summary").some((c) => "result" in c));
  await take(page, "insights");
});

test("first launch", async ({ cue, page }) => {
  await open(cue, page);
  await cue.change((st) => {
    st.settings.setup = { done: false };
    for (const h of ["claude", "codex"]) st.connections[h] = { ...(st.connections[h] || {}), present: true, ok: false };
    st.connections.pi = { ...(st.connections.pi || {}), present: true, ok: true };
  });
  await page.locator("[data-setup-done]").waitFor();
  await take(page, "setup");
});

// A session's card alone, from a laptop's window (its card a little wider than at the Board's smallest).
const CARD = { width: 1512, height: 945 };

test("steps", async ({ cue, page }) => {
  await page.setViewportSize(CARD);
  await open(cue, page);
  await openCard(page, "n1");
  await page.locator(".active-pane pre").first().waitFor();
  await take(page, "steps", pane(page));
});

// Files: a file opened to its changes, over the whole window.
test("diff", async ({ cue, page }) => {
  await open(cue, page, "diff=1");
  await openCard(page, "n1");
  await page.locator('[data-stab=":diff"]').click();
  await page.locator(".dv-body .ib-file code").first().click();
  await page.waitForTimeout(500);
  await take(page, "diff");
});

test("agents", async ({ cue, page }) => {
  await page.setViewportSize(CARD);
  await open(cue, page, "many=1");
  await page.evaluate(() => openSession("names"));
  await page.locator('.ag-row[data-key="h:h4"]').first().waitFor();
  await page.waitForTimeout(800);
  await take(page, "agents", pane(page));
});

// Machines (+ New → New machine), a machine on the network picked; light and dark.
for (const dark of [false, true]) test(`machines${dark ? ", dark" : ""}`, async ({ cue, page }) => {
  if (dark) await page.emulateMedia({ colorScheme: "dark" });
  await open(cue, page);
  await page.evaluate(() => openMachines("build-server"));
  await page.locator(".mw-d").waitFor();
  await page.locator(".mw-d", { hasText: "Reachable" }).first().waitFor();
  await take(page, dark ? "machines-dark" : "machines");
});

test.afterEach(async ({ page }) => {
  // Nothing of the test world's own names reached the window.
  const text = await page.evaluate(() => document.body.innerText);
  expect(text).not.toMatch(/backtest|order-engine|filings|agent-relay|ubuntu|chart_lines|api-server|web-app|data-pipeline|build-box|broker/i);
});
