// Pause (#366): a Pause button in the Items head pauses the whole Desk (desk_pause); while paused, "Paused" shows by
// the Items title and the button reads Resume.
import { test, expect, openDesk } from "./cue.mjs";


test("Pause pauses the Desk; while paused it shows Paused and Resume", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const btn = page.locator(".dk-items .dk2b-ih .dk-pz");
  await expect(btn).toHaveText("Pause");
  await expect(page.locator(".dk-items .dk-pz-tag")).toHaveCount(0);
  await btn.click();
  await cue.called("desk_pause", { desk: "cue", on: true });
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").paused = { on: true, since: Date.now(), by: "You", held: 0 }; });
  await expect(page.locator(".dk-items .dk-pz-tag")).toHaveText("Paused");
  await expect(btn).toHaveText("Resume");
  await btn.click();
  await cue.called("desk_pause", { desk: "cue", on: false });
});

// #969: while paused, what the Pause stopped and the landings it holds sit in a PAUSED group, not Working, and a line
// under the Items head says what's paused and held.
test("A paused Desk groups what it stopped and says what's held", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const open = d.items.filter((i) => i.holder && !["done", "dropped"].includes(i.state));
    const [a, b] = open.length >= 2 ? open : d.items.slice(0, 2);
    Object.assign(a, { state: "paused", paused: [Math.floor(Date.now() / 1000), "the Desk is paused"], stopped: false, waiting: "", spec969: true });
    Object.assign(b, { state: "finishing", finish: { step: "commit", at: Date.now(), question: "", wait: "" }, stopped: false, spec969: true });
    d.paused = { on: true, since: Date.now() - 12 * 60000, by: "You", held: 1, stopped: 1, lands: 1, starts: 1, sends: 0 };
  });
  const line = page.locator(".dk-items .dk-pz-line");
  await expect(line).toContainText("Paused 12m · 1 item stopped · 1 landing held · 1 waiting to start");
  await expect(line).not.toContainText("message");
  const titles = await page.evaluate(() => CueBridge.world.state.desk.projects.find((x) => x.project === "cue").items.filter((i) => i.spec969).map((i) => i.title));
  expect(titles.length).toBe(2);
  const band = page.locator(".dkn-b-paused");
  await expect(band.locator(".dkn-gh")).toContainText("PAUSED");
  for (const t of titles) {
    await expect(band).toContainText(t);
    await expect(page.locator(".dkn-b-working")).not.toContainText(t);
  }
  // No hover text on any of it.
  await expect(page.locator(".dk-pz-line [title], .dkn-b-paused .dkn-gh[title]")).toHaveCount(0);
  // Resumed: the line and the group go.
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").paused = { on: false }; });
  await expect(line).toHaveCount(0);
});
