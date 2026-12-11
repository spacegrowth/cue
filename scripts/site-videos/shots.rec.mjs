// The website's screenshots (site/shots), taken from Cue's own window on the UI tests' world with every name in it
// renamed to made-up ones (rename.mjs). Each goes to $SHOTS_OUT/<name>.png at twice the window's size.
// The voice island and live captions are drawn by the Mac, not the window: they aren't taken here.
import { test, expect, openDesk } from "../../tests/ui/specs/cue.mjs";
import { renameInPage } from "./rename.mjs";
import { shopWorld } from "./world.mjs";

const OUT = process.env.SHOTS_OUT || "/tmp/cue-site-shots";
// A laptop's window (a 14" MacBook's default, 1512 × 945 points). Under 1500 wide the Desk's and Loops' left bar folds
// to a strip of dots with its names cut ("Get th…") and the Desk's columns squeeze their titles: the site's shots were
// taken at 1360 and showed that (#1632). The videos are the same width.
const WINDOW = { width: 1512, height: 945 };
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

// The Desk, an item ready to try, and Loops: on the videos' made-up shop (world.mjs), light and dark.
/** The shop's Desk, with `more` applied to the world first (its Desk is st.desk.projects[0]). */
async function shopDesk(cue, page, more) {
  await cue.open("desk", { frozen: true });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change(shopWorld, await page.evaluate(() => Date.now()));
  if (more) await cue.change(more);
  await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
  await openDesk(page, "shopfront");
}
/** One item ready to check (#11, a preview of the shop running) and cart-fix's chat about it. */
const readyToCheck = (st) => {
  const now = Date.now(), s = Math.floor(now / 1000), d = st.desk.projects[0];
  d.items.splice(1, 0, { project: "shopfront", id: "11", kind: "bug", title: "Saved carts survive sign-out", state: "to_check", preview: [5173],
    see: "Add two things to the cart, sign out and back in: both are still in the cart.", done_when: "", after: null, after_why: "", latest: "Done: the cart is kept with your account, not the browser tab.",
    ask: null, files: ["src/cart/store.ts"], done_at: null, from: "you", holder: { kind: "session", sid: "cart", name: "cart-fix" }, created: s - 4000, updated: s - 300 });
  const cart = st.sessions.find((x) => x.session_id === "cart");
  cart.thread.push(
    { at_ms: now - 30 * 60000, role: "you", text: "#11 Saved carts survive sign-out." },
    { at_ms: now - 6 * 60000, role: "agent", text: "The cart lived in the browser tab, so signing out emptied it. It's now saved with your account and read back when you sign in. Added a test that signs out and in; 46 tests pass." },
  );
};

for (const dark of [false, true]) {
  const sfx = dark ? "-dark" : "";
  test(`desk${sfx}`, async ({ cue, page }) => {
    if (dark) await page.emulateMedia({ colorScheme: "dark" });
    await shopDesk(cue, page, readyToCheck);
    await take(page, `desk${sfx}`);
  });
  test(`try first${sfx}`, async ({ cue, page }) => {
    if (dark) await page.emulateMedia({ colorScheme: "dark" });
    await shopDesk(cue, page, readyToCheck);
    await page.locator('.dkn-items [data-desk-item="11"]').first().click();
    await page.getByRole("button", { name: "Open preview" }).first().waitFor();
    await take(page, `try-first${sfx}`);
  });
  test(`loops${sfx}`, async ({ cue, page }) => {
    if (dark) await page.emulateMedia({ colorScheme: "dark" });
    await open(cue, page, "runs=decide");
    await page.locator('[data-view="loops"]').click();
    await page.locator('.lpv-row[data-lp-sel="r1"]').click();
    await page.locator(".lpv-mid .lpv-endcard .dk-ask").waitFor();
    await take(page, `loops${sfx}`);
  });
}

// A session's card alone, from the same window.
const CARD = WINDOW;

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
  await page.evaluate(() => openMachines("ci-box"));
  await page.locator(".mw-d").waitFor();
  await page.locator(".mw-d", { hasText: "Reachable" }).first().waitFor();
  await take(page, dark ? "machines-dark" : "machines");
});

test.afterEach(async ({ page }) => {
  // Nothing of the test world's own names reached the window.
  const text = await page.evaluate(() => document.body.innerText);
  expect(text).not.toMatch(/backtest|order-engine|filings|agent-relay|ubuntu|chart_lines|api-server|web-app|data-pipeline|build-box|broker/i);
});
