// Sessions and items on another machine: the machine's label beside the holder's name (on an item's row and
// the Desk's sessions list; nothing for this Mac), and an item worked there says how that machine is doing in one quiet
// line: not answering for how long, what it waits for, when it last pushed.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";
import { statusOf, fullOf, upHeadOf } from "./desk.mjs";

test("a holder on another machine shows the machine, and its item says how that machine is doing", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "host").machine = "remote-1";
    Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5"), {
      machine: "remote-1",
      remote: { machine: "remote-1", folder: "~/code/cue", branch: "desk/d5", sha: "abc1234", pushed_at: Date.now() - 5 * 60000, quiet_since: Date.now() - 12 * 60000, wait: "Its work is on the machine, not pushed" },
    });
  });
  await openDesk(page);
  const row = page.locator('.dkn-row[data-desk-item="d5"]');
  // The label on a line of its own under the number line, as Working rows have it (#1639); the machine's line its Now.
  await expect(row.locator(".dkn-where .mach")).toHaveText("remote-1");
  await expect(fullOf(page, "d5")).toHaveText("Machine not answering for 12 min · Its work is on the machine, not pushed · last pushed 5 min ago");
  // This Mac's: no label, no line.
  const mine = page.locator('.dkn-row[data-desk-item="d2"]');
  await expect(mine.locator(".mach")).toHaveCount(0);
  await expect(statusOf(page, "d2")).not.toContainText("machine");
  // The sessions list (All N sessions, in the chat's place): the label on the session there, none on the lead's card.
  await deskAllSessions(page);
  await expect(page.locator('.dk-sessions [data-desk-chat-of="host"] .dk-s1 .mach')).toHaveText("remote-1");
  await expect(page.locator(".dk-sessions .dk-lcard .mach")).toHaveCount(0);
  // The machine answers again and nothing waits (its row's Now goes back to its step; when it last pushed was on the
  // old item page, lost with it).
  await cue.change((st) => Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5").remote, { quiet_since: 0, wait: "" }));
  await expect(statusOf(page, "d5")).not.toContainText("not answering");
  // Quiet, and nothing of it was ever pushed (#598): its work is only there, and the item says so.
  await cue.change((st) => Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5").remote, { quiet_since: Date.now() - 31 * 60000, pushed_at: 0, sha: "" }));
  await expect(fullOf(page, "d5")).toHaveText("Machine not answering for 31 min · its work is on the machine, not pushed");
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});

// A machine that answers but can't run Cue's check (out of processes, #1358): its item keeps its session's progress
// while that session shows work; once it has shown nothing for 10 minutes, it says the machine is busy, never "not answering".
test("an item on a machine too busy for Cue's check keeps its progress, then says the machine is busy", async ({ page, cue }) => {
  await cue.open("desk");
  const busy = (doingAgo) => cue.change((st, ago) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    Object.assign(s, { machine: "remote-1", state: "working", doing: "Editing list.js", doing_ms: Date.now() - ago, since_ms: Date.now() - ago, running: "" });
    Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5"), {
      machine: "remote-1", state: "working", waiting: null,
      remote: { machine: "remote-1", folder: "~/code/cue", branch: "desk/d5", quiet_since: 0, busy_since: Date.now() - 15 * 60000, wait: "" },
    });
  }, doingAgo);
  await busy(60000);
  await openDesk(page);
  await expect(statusOf(page, "d5")).not.toContainText("busy");
  await expect(statusOf(page, "d5")).not.toContainText("not answering");
  await busy(12 * 60000);
  await expect(fullOf(page, "d5")).toHaveText("remote-1 is busy — can't check right now");
  await expect(statusOf(page, "d5")).not.toContainText("not answering");
});

// Where an item's session starts (#597): the Desk's own setting on its settings screen, under Where does work run?
// (#1354), a table of machines. build-box's whole name is longer than its short label: the settings show it whole (#938).
const machines = { machine: "build-box", machines: [{ name: "build-box", label: "build…buntu", full: "build-box-ubuntu", folder: "~/code/cue" }, { name: "gpu-1", label: "gpu-1", folder: "" }] };
const fresh = { id: "n597", project: "cue", kind: "bug", title: "Runs on the box", see: "", done_when: "", state: "new", holder: null, after: null, ask: null, files: [], created: 1, updated: 1, done_at: null, from: "you", machine: "build-box" };
/** The machines' last save: each machine added or taken off, folder typed or number changed is saved at once (#1354). */
const machSaved = async (cue) => (await cue.calls("desk_lands_set")).filter((c) => "machines" in c.args.lands).at(-1)?.args.lands;
const help = "New items start on these machines, the one with the fewest at work first; more wait their turn.";
const waitHelp = "Type the project's folder on a machine added and it's saved.";
/** Add machine `name` ("" This Mac) to the Desk through the Add a machine dropdown (#1480, option E). */
async function addMach(sec, name) {
  await sec.locator('[data-mp="ld-mach-add"] [data-mp-toggle]').click();
  await sec.locator(`[data-mp="ld-mach-add"] [data-mp-pick="${name}"] .mw-li-n`).click();
}

test("the Desk's settings say where its new sessions start, with the folder there for a machine", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, ms) => { st.desk.projects.find((x) => x.project === "cue").machines = ms; }, machines);
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const sec = dlg.locator('[data-ld-sec="machine"]');
  // Under Where does work run?, the question the sheet opens on.
  await expect(dlg.locator('[data-ld-q="run"]')).toHaveClass(/\bon\b/);
  await expect(dlg.locator('[data-ld-pane="run"] [data-ld-sec="machine"]')).toHaveCount(1);
  // A table, a row per machine in use (#938, #1480): its whole name, its folder there, its number; one line of help.
  // The last one has no ×: a Desk always starts its items somewhere.
  await expect(sec.locator('[role="table"]')).toHaveAttribute("aria-label", "Machines");
  await expect(sec.locator(".ld-mach-name")).toHaveText(["build-box-ubuntu"]);
  await expect(sec.locator(":scope > .ld-hint")).toHaveText([help]);
  await expect(sec.locator("[data-ld-mach-off]")).toHaveCount(0);
  await expect(sec.locator("[data-ld-folder]")).toHaveValue("~/code/cue");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  // A machine the Desk hasn't used, in build-box's place: it waits for its folder before it's saved.
  await addMach(sec, "gpu-1");
  await expect(sec.locator('[data-ld-folder="gpu-1"]')).toBeFocused();
  await sec.locator('[data-ld-mach-off="build-box"]').click();
  await expect(sec.locator(".ld-mach-name")).toHaveText(["gpu-1"]);
  await expect(sec.locator("[data-ld-folder]")).toHaveValue("");
  await expect(sec.locator(".ld-mach-wait")).toHaveText(waitHelp);
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  // Its folder typed, Enter saves it.
  await sec.locator("[data-ld-folder]").fill("/srv/cue");
  await sec.locator("[data-ld-folder]").press("Enter");
  await expect.poll(() => machSaved(cue)).toMatchObject({ machines: ["gpu-1"], machine_folders: { "gpu-1": "/srv/cue" } });
  await expect(sec.locator(".ld-mach-wait")).toHaveCount(0);
  await expect(dlg.locator(".ld-undo-t")).toHaveText("Saved: Machines");
  // Saved, it comes back as saved: reopened, gpu-1 with its folder.
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(sec.locator(".ld-mach-name")).toHaveText(["gpu-1"]);
  await expect(sec.locator("[data-ld-folder]")).toHaveValue("/srv/cue");
  // A folder that isn't a full path there isn't saved.
  await sec.locator("[data-ld-folder]").fill("code/cue");
  await sec.locator("[data-ld-folder]").press("Enter");
  await expect(page.locator(".toast")).toContainText("full path");
  await sec.locator("[data-ld-folder]").fill("/srv/cue");
  await sec.locator("[data-ld-folder]").press("Enter");
  // This Mac alone: no folder, and no × on the last one.
  await addMach(sec, "");
  await sec.locator('[data-ld-mach-off="gpu-1"]').click();
  await expect(sec.locator("[data-ld-folder]")).toHaveCount(0);
  await expect.poll(() => machSaved(cue)).toMatchObject({ machines: [""] });
  await expect(sec.locator(".ld-mach-name")).toHaveText(["This Mac"]);
  await expect(sec.locator("[data-ld-mach-off]")).toHaveCount(0);
  await expect(sec.locator(":scope > .ld-hint")).toHaveCount(1);
  await expect(dlg.locator("[title]")).toHaveCount(0);
});

// Several machines in use (#661): the Desk's new items spread over them. Each machine has its folder, and both are
// still there when the settings open again.
test("the Desk's settings can use two machines, each with its folder, and both stay", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, ms) => { st.desk.projects.find((x) => x.project === "cue").machines = ms; }, machines);
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const sec = dlg.locator('[data-ld-sec="machine"]');
  await dlg.locator('[data-ld-q="run"]').click();
  await addMach(sec, "gpu-1");
  await expect(sec.locator(".ld-mach-name")).toHaveText(["build-box-ubuntu", "gpu-1"]);
  // Each machine's folder in its row, in the list's order.
  await expect(sec.locator(".ld-mach-f [data-ld-folder]")).toHaveCount(2);
  await expect(sec.locator("[data-ld-folder]").first()).toHaveAttribute("data-ld-folder", "build-box");
  await expect(sec.locator('[data-ld-folder="build-box"]')).toHaveValue("~/code/cue");
  await expect(sec.locator(":scope > .ld-hint")).toHaveText([help, waitHelp]);
  // gpu-1 has no folder yet: nothing is saved till it has one.
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await sec.locator('[data-ld-folder="gpu-1"]').fill("/srv/cue");
  await sec.locator('[data-ld-folder="gpu-1"]').press("Enter");
  await expect.poll(() => machSaved(cue)).toMatchObject({ machines: ["build-box", "gpu-1"], machine_folders: { "build-box": "~/code/cue", "gpu-1": "/srv/cue" } });
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(sec.locator(".ld-mach-name")).toHaveText(["build-box-ubuntu", "gpu-1"]);
  await expect(sec.locator('[data-ld-folder="gpu-1"]')).toHaveValue("/srv/cue");
  await expect(dlg.locator(".ld-undo")).toHaveCount(0);
  for (const c of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: c });
    if (process.env.SHOT_DIR) await sec.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-two-machines-${c}.png` });
  }
  await expect(dlg.locator("[title]")).toHaveCount(0);
});

// How many items at once on each machine (#711): a − n + on each ticked machine's row, 1 to 9, saved as it's changed and
// there when the settings open again.
test("Desk settings' Where does work run? has, for every machine in use, how many items may work there at once", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, ms) => { st.desk.projects.find((x) => x.project === "cue").machines = { ...ms, machine: "", picked: [""] }; }, machines);
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator('[data-ld-q="run"]')).toHaveAttribute("aria-current", "true");
  const sec = dlg.locator('[data-ld-sec="machine"]');
  await expect(sec.locator('[role="columnheader"]')).toHaveText(["Machine", "Project folder there", "At once"]);
  // Only This Mac in use: its number (the Desk's Items at once, now only here: no Desk-wide row).
  await expect(sec.locator(".ld-mach-name")).toHaveText(["This Mac"]);
  const n = sec.locator(".ld-mach-n .ld-n");
  await expect(n).toHaveText(["3"]);
  await expect(dlg.locator(".ld-label", { hasText: "At once" })).toHaveCount(0);
  await expect(dlg.locator('[data-ld-sec="model"] [data-ld-model]')).toHaveCount(1);
  // build-box added (its folder known: saved at once), its number down to 1, each saved.
  await addMach(sec, "build-box");
  await expect(n).toHaveText(["3", "3"]);
  for (let k = 0; k < 2; k++) await sec.locator('[data-ld-mach-n="build-box"][data-ld-by="-1"]').click();
  await expect(n).toHaveText(["3", "1"]);
  await expect.poll(() => machSaved(cue)).toMatchObject({ machines: ["", "build-box"], machine_at_once: { "build-box": 1 } });
  // Down to 0 (#1667): it takes no new items, said under its name, and goes no lower; then back to 1.
  await sec.locator('[data-ld-mach-n="build-box"][data-ld-by="-1"]').click();
  await expect(n).toHaveText(["3", "0"]);
  await expect(sec.locator('[data-ld-mach-n="build-box"][data-ld-by="-1"]')).toBeDisabled();
  await expect(sec.locator(".ld-mach-none")).toHaveText(["Takes no new items"]);
  await expect.poll(() => machSaved(cue)).toMatchObject({ machine_at_once: { "build-box": 0 } });
  await sec.locator('[data-ld-mach-n="build-box"][data-ld-by="1"]').click();
  await expect(n).toHaveText(["3", "1"]);
  await expect(sec.locator(".ld-mach-none")).toHaveCount(0);
  // Two places in use: still the one line of help.
  await expect(sec.locator(":scope > .ld-hint")).toHaveCount(1);
  await sec.locator('[aria-label="More at once on This Mac"]').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ at_once: 4 });
  // gpu-1 too, its folder typed, one more on it.
  await addMach(sec, "gpu-1");
  await sec.locator('[data-ld-folder="gpu-1"]').fill("/srv/cue");
  await sec.locator('[data-ld-folder="gpu-1"]').press("Enter");
  await sec.locator('[data-ld-mach-n="gpu-1"][data-ld-by="1"]').click();
  await expect(n).toHaveText(["4", "1", "4"]);
  await expect.poll(() => machSaved(cue)).toMatchObject({ machines: ["", "build-box", "gpu-1"], machine_at_once: { "build-box": 1, "gpu-1": 4 } });
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(n).toHaveText(["4", "1", "4"]);
  await expect(dlg.locator(".ld-undo")).toHaveCount(0);
  for (const c of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: c });
    if (process.env.SHOT_DIR) await sec.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-machine-at-once-${c}.png` });
  }
  await expect(dlg.locator("[title]")).toHaveCount(0);
});


// An item waiting for room on its machine (#711): its row and page say so.
test("an item waiting for room on a full machine says so on its row", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, [ms, it]) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.machines = ms;
    d.items.push({ ...it, id: "w711", title: "Waits for the box", state: "queued", machine_wait: "build-box" });
  }, [machines, fresh]);
  await openDesk(page);
  // Its row in Up next: the line under its title.
  // Said by the heading over its group (#1760).
  await expect.poll(() => upHeadOf(page, "w711")).toBe("Waits for room on build-box");
});

// An item started again while the machine with its work is away (#2194): it waits for that machine and says why, never
// that the machine is full.
test("an item whose work is on a machine that's away says it waits for it", async ({ page, cue }) => {
  await cue.open("desk");
  const why = "build-box isn't taking work: it didn't answer; its work so far is there";
  await cue.change((st, [ms, it, off]) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.machines = ms;
    d.items.push({ ...it, id: "w2194", title: "Half done on the box", state: "queued", room_wait: true, machine_wait: "build-box", machine_off: off });
  }, [machines, fresh, why]);
  await openDesk(page);
  await expect.poll(() => upHeadOf(page, "w2194")).toBe("Waits for build-box");
  await page.locator('.dk-it[data-desk-item="w2194"]').click();
  await expect(page.getByText(`It waits: ${why}.`)).toBeVisible();
});

// Up next has no machine on a row nobody has yet (#776): where it starts is picked as it leaves the queue, so the row
// says only why it waits. At a laptop window and at the smallest.
for (const [name, size] of [["a laptop window", { width: 1440, height: 900 }], ["the smallest window", { width: 900, height: 600 }]]) {
  test(`at ${name}, an Up next row nobody has shows why it waits and no machine`, async ({ page, cue }) => {
    await page.setViewportSize(size);
    await cue.open("desk");
    await cue.change((st, [ms, it]) => {
      const d = st.desk.projects.find((x) => x.project === "cue");
      d.machines = { ...ms, machines: [...ms.machines, { name: "", label: "This Mac", folder: "" }] };
      // As an older Cue might send it: a machine on it too. The row still shows none.
      d.items.push({ ...it, id: "w776", title: "Waits for any free place", state: "queued", room_wait: true, machine_wait: "build-box or This Mac", machine: "build-box" });
      d.items.push({ ...it, id: "n776", title: "Not given out yet", state: "new" });
    }, [machines, fresh]);
    await openDesk(page);
    const row = page.locator('.dk-it[data-desk-item="w776"]');
    await row.scrollIntoViewIfNeeded();
    await expect(row).toBeVisible();
    await expect.poll(() => upHeadOf(page, "w776")).toBe("Waits for room on build-box or This Mac");
    await expect(row.locator(".mach")).toHaveCount(0);
    await expect(page.locator('.dk-it[data-desk-item="n776"] .mach')).toHaveCount(0);
    // Its text fits its row: nothing runs past the right edge.
    const [r, box] = await Promise.all([row.boundingBox(), page.locator(".dkn-items").first().boundingBox()]);
    expect(r.x + r.width).toBeLessThanOrEqual(box.x + box.width + 1);
    if (process.env.SHOT_DIR) await row.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-up-next-${size.width}.png` });
    await expect(page.locator(".dkn-items [title], .dk-right [title]")).toHaveCount(0);
  });
}
