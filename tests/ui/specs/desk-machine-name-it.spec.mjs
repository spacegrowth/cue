// Machine names stay short (#1668, option C of #1666): nothing is cut any more. A machine added before names were kept
// to 12 letters, whose name is longer, shows whole on the Desk's rows, with Name it on the first row showing it only;
// Name it opens a box filled with the name's first word, 12 letters at most, and Save shows the new name on every row.
// Adding a machine fills its Name in from the address, counts its 12 letters, and says how the Desk will show it.
// On a Desk that has used more than one machine, this Mac's sessions say "This Mac" too.
import { test, expect, openDesk } from "./cue.mjs";

const working = (page, id) => page.locator(`.dkn-b-working .dkn-row[data-desk-item="${id}"]`);
const done = (page, id) => page.locator(`[data-dkn-drawer="done"] .dkn-nx[data-desk-item="${id}"]`);

/** A Desk with machine `name` (its address `host`, `label` if given) added, and items d3 (Working) and d7 (Done
 *  today) run there, shown as `shown` (the hub's display name). */
async function deskOn(page, cue, { name, host, label = null, shown = name }) {
  await page.setViewportSize({ width: 1500, height: 1100 });
  await cue.open("desk");
  await page.evaluate((m) => invoke("machine_add", { host: m.host, name: m.name, label: m.label, folder: null, trust: null }), { name, host, label });
  await cue.change((st, on) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    for (const id of ["d3", "d7"]) its.find((i) => i.id === id).machine = on;
  }, shown);
  await page.evaluate(() => loadMachines());
  await page.waitForFunction((n) => machinesList?.some((m) => m.name === n), name);
  await openDesk(page);
}

test("a 14-letter machine shows whole with one Name it, and Save names it on every row", async ({ page, cue }) => {
  await deskOn(page, cue, { name: "longname-box-1", host: "me@longname-box-1.local" });
  // Whole, not cut, on Working's machine line and Done today's; Name it on the first row only.
  await expect(working(page, "d3").locator(".dkn-where .mach")).toHaveText("longname-box-1");
  await expect(done(page, "d7").locator(".dkn-a3 .mach")).toHaveText("longname-box-1");
  await expect(page.locator("[data-desk-name-it]")).toHaveCount(1);
  await expect(working(page, "d3").locator("[data-desk-name-it]")).toHaveText("Name it");
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
  await page.locator(".dkn-items").screenshot({ path: test.info().outputPath("name-it.png") });

  // Name it: the box in the line's place, its first word in it, 12 letters at most; Esc puts the line back.
  await working(page, "d3").locator("[data-desk-name-it]").click();
  const box = page.locator("[data-desk-name-in]");
  await expect(box).toHaveValue("longname");
  await expect(box).toBeFocused();
  await expect(page.locator(".dkn-namecount")).toHaveText("8 / 12");
  await box.press("End");
  await page.keyboard.type("-b");
  // The Desk draws again mid-edit (a state change): the box keeps the cursor where it was, and typing goes on.
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5").title += " "; });
  await expect(box).toBeFocused();
  await page.keyboard.type("ox-1");
  await expect(box).toHaveValue("longname-box");
  await expect(page.locator(".dkn-namecount")).toHaveText("12 / 12");
  await page.locator(".dkn-items").screenshot({ path: test.info().outputPath("name-it-box.png") });
  await page.keyboard.press("Escape");
  await expect(box).toHaveCount(0);
  await expect(working(page, "d3").locator(".dkn-where .mach")).toHaveText("longname-box-1");

  // Save: renamed through the Mac's own rename, and every row shows the new name, with no Name it left.
  await working(page, "d3").locator("[data-desk-name-it]").click();
  await box.fill("lab-box");
  await page.locator("[data-desk-name-save]").click();
  await cue.called("machine_rename", { name: "longname-box-1", label: "lab-box" });
  await expect(working(page, "d3").locator(".dkn-where .mach")).toHaveText("lab-box");
  await expect(done(page, "d7").locator(".dkn-a3 .mach")).toHaveText("lab-box");
  await expect(page.locator("[data-desk-name-it]")).toHaveCount(0);
});

test("an old long name of its own: Name it starts from that name's first word, and leaving the Desk shuts the box", async ({ page, cue }) => {
  await deskOn(page, cue, { name: "box", host: "me@box", label: "my old long label", shown: "my old long label" });
  await expect(working(page, "d3").locator(".dkn-where .mach")).toHaveText("my old long label");
  await working(page, "d3").locator("[data-desk-name-it]").click();
  await expect(page.locator("[data-desk-name-in]")).toHaveValue("my");
  // Off the Desk and back: the box was shut, not brought back with its old words.
  await page.evaluate(() => { view = "board"; renderMain(); view = "desk"; renderMain(); });
  await expect(page.locator("[data-desk-name-in]")).toHaveCount(0);
  await expect(page.locator("[data-desk-name-it]")).toHaveCount(1);
});

test("a machine of 12 letters or fewer shows whole, with no Name it", async ({ page, cue }) => {
  await deskOn(page, cue, { name: "twelve-lettr", host: "me@twelve-lettr" });
  await expect(working(page, "d3").locator(".dkn-where .mach")).toHaveText("twelve-lettr");
  await expect(page.locator("[data-desk-name-it]")).toHaveCount(0);
});

// #1724 (pick B of #1723): each machine named once per group on a thin line over its rows; none on one machine; a long
// name wraps whole.
test("sessions on two machines: each machine named once per group over its rows; on one machine, no machine lines", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  const side = page.locator(".dkn-side"), lines = side.locator(".dkn-ml");
  await expect(page.locator(".dkn-ss").first()).toBeVisible();
  await expect(lines).toHaveCount(0);
  // An idle session with a long name, and another, on a second machine.
  await cue.change((st, t) => {
    const host = st.sessions.find((s) => s.session_id === "host"), d = st.desk.projects.find((x) => x.project === "cue");
    for (const [sid, name] of [["s-box1", "Session list machine named once over its rows"], ["s-box2", "box-two"]]) {
      st.sessions.push({ ...host, session_id: sid, name, state: "waiting", since_ms: t - 5 * 60000, running: "", scripts: 0, background: 0, machine: "box", team: [], thread: [] });
      d.members.push(sid);
    }
  }, await page.evaluate(() => now()));
  // The heads in column order: group headings and machine lines.
  const order = () => side.locator(".dkn-sg, .dkn-ml").evaluateAll((els) => els.map((e) => (e.classList.contains("dkn-sg") ? e.querySelector("b").textContent : e.querySelector(".dkn-mln").textContent)));
  await expect.poll(order).toContain("box");
  // This Mac's heading starts with a capital, as a label does (#1787).
  await expect.poll(order).toContain("This Mac");
  const seq = await order();
  for (const g of ["WORKING", "IDLE"]) {
    const from = seq.indexOf(g), to = seq.findIndex((x, i) => i > from && /^[A-Z]+$/.test(x));
    const names = seq.slice(from + 1, to < 0 ? undefined : to);
    expect(new Set(names).size).toBe(names.length);
  }
  // box has idle sessions only: named once, under Idle, its busy count with it; its rows say no machine of their own.
  await expect(lines.filter({ hasText: "box" }).filter({ hasNotText: "This Mac" })).toHaveCount(1);
  await expect(lines.filter({ hasText: /^box/ }).locator(".dkn-busy")).toHaveText(/^· \d+ (of \d+ )?busy$/);
  await expect(lines.filter({ hasText: "This Mac" }).first().locator("svg")).toHaveCount(1);
  // The long name is whole, on two lines, and its line under it is #item-less "idle Nm".
  const long = side.locator('[data-desk-chat-of="s-box1"]');
  const nm = long.locator(".dkn-nm");
  await expect(nm).toHaveText("Session list machine named once over its rows");
  expect(await nm.evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().height > parseFloat(getComputedStyle(el).lineHeight) * 1.5)).toBe(true);
  await expect(long.locator(".dkn-s")).toHaveText(/^idle \d+m$/);
  await side.screenshot({ path: test.info().outputPath("machine-lines.png") });
  await expect(page.locator(".dkn-side [title]")).toHaveCount(0);
  // Back to one machine: no machine lines.
  await cue.change((st) => { for (const s of st.sessions) if (s.machine === "box") s.machine = ""; });
  await expect(lines).toHaveCount(0);
});

test("New machine: its Name is filled in from the address, counts its 12 letters and shows how the Desk will", async ({ page, cue }) => {
  await cue.open("many-sessions");
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-mw-open]").click();
  const win = page.locator(".mw-d"), name = page.locator("#mw-label");
  await expect(win.locator(".mw-count")).toHaveText("0 / 12");
  await page.locator("#mw-host").fill("me@longname-box-1.local");
  await expect(name).toHaveValue("longname");
  await expect(win.locator(".mw-count")).toHaveText("8 / 12");
  await expect(win.locator(".mw-ondesk")).toHaveText("On the Desk: longname");
  await expect(win.locator(".mw-ondesk .mach.mi-mach")).toHaveCount(1);
  await expect(win.locator('[data-mw="add"]')).toHaveText("Add longname");
  await win.screenshot({ path: test.info().outputPath("new-machine-name.png") });
  // A name you type stays yours: the address no longer fills it.
  await name.fill("lab");
  await expect(win.locator(".mw-count")).toHaveText("3 / 12");
  await expect(win.locator(".mw-ondesk")).toHaveText("On the Desk: lab");
  await page.locator("#mw-host").fill("me@other-box.lan");
  await expect(name).toHaveValue("lab");
  // It stops taking letters at 12, an emoji counted as one letter, as Cue counts them.
  await name.fill("");
  await name.pressSequentially("🙂🙂abcdefghijkl");
  await expect(name).toHaveValue("🙂🙂abcdefghij");
  await expect(win.locator(".mw-count")).toHaveText("12 / 12");
  await expect(win.locator("[title]")).toHaveCount(0);
});
