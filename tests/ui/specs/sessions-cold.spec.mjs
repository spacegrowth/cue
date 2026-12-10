// The Sessions tab's Cold group (#1604): on each machine, cold sessions holding no item leave the project tiles for a
// folded Cold section under them, its count on its heading, each row with its size; one at work or asking you, or
// holding an item, stays in its tile. The first-run question (how many would close; Close N / Keep them open) is at
// the top until answered.
import { test, expect } from "./cue.mjs";

const toSessions = (page) => page.evaluate(() => { view = "sessions"; renderMain(); });

const three = async (page, cue) => {
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    for (const [sid, m, machine] of [["frosty", 300, ""], ["chilly", 300, "build-box"], ["fresh", 5, ""]]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, state: "waiting", agent_pid: null, machine, since_ms: t - m * 60000, thread: [] });
  });
  await page.evaluate(() => { insCache.set("frosty", { tokens: 142000, until_ms: now() - 3 * 3600000, last_ms: now() - 5 * 3600000 }); renderMain(); });
};

for (const scheme of ["light", "dark"]) {
  test(`cold sessions fold under Cold per machine, with their size; the rest stay in their tiles (${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1400, height: 1000 });
    await cue.open("desk");
    await three(page, cue);
    await toSessions(page);
    const tiles = page.locator(".sx-tiles");
    await expect(tiles.locator('.sx-item[data-sid="fresh"]')).toHaveCount(1);
    await expect(tiles.locator('.sx-item[data-sid="frosty"]')).toHaveCount(0);
    const heads = page.locator(".sx-cold-sec .sx-sec-fold");
    await expect(heads).toHaveCount(2);   // this Mac's and the other machine's
    await expect(heads.first()).toHaveAttribute("aria-expanded", "false");
    await heads.first().click();
    await expect(heads.first()).toHaveAttribute("aria-expanded", "true");
    const frosty = page.locator('.sx-cold .sx-item[data-sid="frosty"]');
    await expect(frosty.locator(".sx-age").first()).toHaveText("142k");
    await expect(page.locator(".sx-cold-sec .sx-sec-h [title], .close-ask [title]")).toHaveCount(0);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/sessions-cold-${scheme}.png` });
    // It's woken for work: back in its tile.
    await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "frosty"); s.state = "working"; s.since_ms = Date.now(); });
    await expect(tiles.locator('.sx-item[data-sid="frosty"]')).toHaveCount(1);
  });
}

test("the first-run question sits at the top of Sessions until answered (#1604)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.close_due = 1; });
  await toSessions(page);
  const ask = page.locator(".sv-scroll > .close-ask");
  await expect(ask).toContainText("1 cold session nobody needs");
  await ask.getByRole("button", { name: "Keep them open" }).click();
  expect(await cue.calls("set_setting")).toMatchObject([{ args: { key: "hosted.close_cold", value: false } }]);
});
