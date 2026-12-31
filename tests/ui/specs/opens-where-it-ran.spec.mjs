// #2093: a session opens on the machine it ran on, and says which one before you open it: search's results and the
// conversation they open, closed rows, and where + New starts. This Mac is never named on a session, only on + New.
import { test, expect } from "./cue.mjs";

/** Light and dark pictures of `el` into SHOT_DIR, when set. */
async function shots(page, el, name) {
  if (!process.env.SHOT_DIR) return;
  for (const c of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: c });
    await el.screenshot({ path: `${process.env.SHOT_DIR}/${name}-${c}.png` });
  }
  await page.emulateMedia({ colorScheme: "light" });
}

const found = (over) => ({ kind: "session", session_id: "old-1", name: "checkout-flow", project: "web-shop", harness: "claude", at_ms: Date.now() - 864e5, ended: true, machine: "", last_role: "agent", last: "Merged the coupon fix.", ...over });

test("search names the machine a closed session ran on, on its row, its messages and the conversation it opens; this Mac isn't named", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.override("search", (_a, rows) => rows, [found({ session_id: "far", name: "coupon-far", machine: "build-box" }), found({ session_id: "near", name: "coupon-near" }),
    found({ kind: "message", session_id: "far", name: "coupon-far", machine: "build-box", role: "agent", snippet: "the coupon total", text: "the coupon total" })]);
  await page.keyboard.press("Meta+k");
  await page.locator('[data-text="find-live"]').pressSequentially("coupon");
  const row = (name) => page.locator(".sr:not(.in-group)", { hasText: name });
  await expect(row("coupon-far").locator(".sr-top .mi-mach")).toHaveText("build-box");
  await expect(row("coupon-near")).toBeVisible();
  await expect(row("coupon-near").locator(".mi-mach")).toHaveCount(0);
  await expect(page.locator(".sr-group .mi-mach")).toHaveText("build-box");
  await expect(page.locator(".sr .mi-mach[title], .sr-group .mi-mach[title]"), "no hover text").toHaveCount(0);
  await shots(page, page.locator(".lv-pop"), "search");
  await row("coupon-far").click({ position: { x: 20, y: 30 } });
  await expect(page.locator(".convo-sheet .sheet-head .mi-mach")).toHaveText("build-box");
  await shots(page, page.locator(".convo-sheet .sheet-head"), "conversation");
});

test("a machine that can't be reached: Resume from search says so, and nothing opens", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.override("search", (_a, rows) => rows, [found({ session_id: "far", name: "coupon-far", machine: "build-box" })]);
  await cue.override("resume_session", () => { throw "can't reach build-box, where it ran, so nothing was started (ssh: Operation timed out)"; });
  await page.keyboard.press("Meta+k");
  await page.locator('[data-text="find-live"]').pressSequentially("coupon");
  await page.locator('[data-resume="far"]').click();
  await expect(page.getByText("Couldn't resume it: can't reach build-box, where it ran, so nothing was started")).toBeVisible();
});

test("+ beside a project starts on that project's machine, not the one + New used last, and + New goes back to its own", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.change((st) => {
    const base = st.sessions[0];
    st.sessions = [{ ...base, session_id: "here", name: "here", project: "shop", cwd: "/work/shop", machine: "", state: "working" }, { ...base, session_id: "there", name: "there", project: "depot", cwd: "/srv/depot", machine: "build-box", state: "working" }];
  });
  // + New last used build-box.
  await page.evaluate(() => { setNewMachine("build-box"); rememberFolder("build-box", "/srv/last"); });
  const plus = (dir) => page.locator(`.sx-plus[data-cwd="${dir}"]`).first();
  const where = page.locator('.nf [data-mp="new-machine"] .mp-name');
  await page.keyboard.press("Meta+k");
  await plus("/work/shop").click();
  await expect(where).toHaveText("This Mac");
  await expect(page.locator(".nf-sum")).toContainText("Runs in Cue on this Mac");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { machine: "", cwd: "/work/shop" });
  await page.keyboard.press("Meta+n");
  await expect(where).toHaveText("build-box");
  await expect(page.locator(".nf-sum")).toContainText("Runs in Cue on build-box");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { machine: "build-box", cwd: "/srv/last" });

  await page.evaluate(() => { setNewMachine(""); rememberFolder("", "~/here"); });
  await page.keyboard.press("Meta+k");
  await plus("/srv/depot").click();
  await expect(where).toHaveText("build-box");
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.keyboard.press("Meta+n");
  await expect(where).toHaveText("This Mac");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { machine: "", cwd: "~/here" });
});

test("+ New's short form names the machine and changes it there; with no machines added it only says this Mac", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.keyboard.press("Meta+n");
  const pick = page.locator('.nf [data-mp="new-machine"]');
  await expect(pick.locator(".mp-name")).toHaveText("This Mac");
  await shots(page, page.locator(".lv-pop, .nf-pop").first(), "new-session");
  await pick.locator("[data-mp-toggle]").click();
  await expect(pick.locator(".mp-pop")).toBeVisible();
  await shots(page, page.locator("body"), "new-session-machines");
  await pick.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  await expect(pick.locator(".mp-name")).toHaveText("build-box");
  await page.evaluate(() => { machinesList = []; renderMain(); });
  await expect(pick).toHaveCount(0);
  await expect(page.locator(".nf-sum")).toContainText("Runs in Cue on this Mac");
});
