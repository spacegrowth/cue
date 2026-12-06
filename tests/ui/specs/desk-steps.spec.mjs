// A Desk's steps before and after landing (#1274, lands_steps.js ldfStepsHtml, landsStepEdHtml): in its settings each
// step is one short plain line, its command folded away; a tap opens that step alone in a roomy editor where the whole
// command wraps in a large box; Done puts it back in its place and saves at once (#1354), the other steps exactly as
// they were. Since #1354 the check's steps are under How is it checked?, the ones after landing under What happens
// after?. Light and dark.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

// The check step of the app's own Desk as it is saved: one long line with no name.
const LONG = `d="$TMPDIR/cue-landcheck"; git worktree remove --force "$d" 2>/dev/null; git worktree add --detach "$d" HEAD && ln -s "$PWD/node_modules" "$d/node_modules" && node scripts/check-window.mjs "$d" && sh -c 'cd "$1" && node tests/html_escape.test.js' _ "$d"; rc=$?; git worktree remove --force "$d"; exit $rc`;
const AFTER = ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"];

async function open(page, cue, scheme, set = { check: "command", check_steps: [LONG], after: "command", after_steps: AFTER }) {
  await page.emulateMedia({ colorScheme: scheme });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, set) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    Object.assign(d.lands.set, set);
  }, set);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  return page.locator(".ld-dialog");
}
/** The last how-work-lands save. */
const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args;

for (const scheme of ["light", "dark"]) {
  test(`steps are a short line each and open in a roomy editor; a renamed step is saved exactly (${scheme})`, async ({ page, cue }) => {
    const dlg = await open(page, cue, scheme);
    // Under How is it checked?: the long check is one plain line, named after the scripts it runs; no command box.
    await dlg.locator('[data-ld-q="check"]').click();
    const row = dlg.locator('[data-ld-step="check"]');
    await expect(row.locator(".ld-step-t")).toHaveText(["Check window and html escape"]);
    await expect(dlg.getByText("git worktree")).toHaveCount(0);
    await expect(dlg.locator("textarea:not(.ld-tell-box), input.ld-cmd")).toHaveCount(0);
    const [h] = await row.evaluateAll((rs) => rs.map((r) => r.getBoundingClientRect().height));
    expect(h).toBeLessThan(44);
    if (process.env.OUT) await page.screenshot({ path: `${process.env.OUT}/steps-list-${scheme}.png` });
    // Tapped: it alone, its whole command in a large box that wraps, nothing to scroll sideways.
    await row.click();
    const ed = page.locator(".ld-step-ed");
    await expect(ed.locator(".move-title")).toHaveText("A step before it lands");
    await expect(ed.locator(".ld-step-of")).toHaveText("Step 1 of 1");
    const name = ed.locator('[data-ld-step-f="name"]'), cmd = ed.locator('[data-ld-step-f="cmd"]');
    await expect(name).toHaveValue("");
    await expect(name).toHaveAttribute("placeholder", "Check window and html escape");
    await expect(cmd).toHaveValue(LONG);
    await expect(cmd).toBeFocused();
    const box = await cmd.evaluate((t) => ({ w: t.clientWidth, h: t.clientHeight, sw: t.scrollWidth, sh: t.scrollHeight, bg: getComputedStyle(t).backgroundColor, fg: getComputedStyle(t).color }));
    expect(box.w).toBeGreaterThan(600);
    expect(box.h).toBeGreaterThan(200);
    expect(box.sw).toBeLessThanOrEqual(box.w);
    expect(box.sh).toBeLessThanOrEqual(box.h);
    expect(box.bg).not.toBe(box.fg);
    await expect(page.locator("[title]")).toHaveCount(0);
    if (process.env.OUT) await page.screenshot({ path: `${process.env.OUT}/steps-editor-${scheme}.png` });
    // Done with nothing changed: nothing to save.
    await ed.locator('[data-ld-step-act="done"]').click();
    await expect(ed).toHaveCount(0);
    expect(await cue.calls("desk_lands_set")).toHaveLength(0);
    // Named: the line says its name; Enter saves it at once, the command and the steps after landing exactly as they were.
    await row.click();
    await name.fill("Check the window");
    await page.keyboard.press("Enter");
    await expect(ed).toHaveCount(0);
    await expect(dlg.locator('[data-ld-step="check"] .ld-step-t')).toHaveText(["Check the window"]);
    await expect.poll(async () => (await lastSet(cue))?.lands.check_steps).toEqual([`[Check the window] ${LONG}`]);
    expect((await lastSet(cue)).lands.after_steps).toEqual(AFTER);
    await expect(dlg.locator('.ld-undo [data-ld="undo"]')).toBeVisible();
  });
}

test("a step with no name and no script to name it by shows its whole command in monospace", async ({ page, cue }) => {
  const esbuild = "./node_modules/.bin/esbuild ui/app.js --bundle --minify --outfile=dist/app.js";
  const dlg = await open(page, cue, "light", { check: "none", after: "command", after_steps: ["[tidy] npm run tidy", esbuild, "[Build] app:build"] });
  await dlg.locator('[data-ld-q="after"]').click();
  const t = dlg.locator('[data-ld-step="after"] .ld-step-t');
  await expect(t).toHaveText(["tidy", esbuild, "Build"]);
  await expect(t.nth(0)).not.toHaveClass(/ld-mono/);
  await expect(t.nth(1)).toHaveClass(/ld-mono/);
  expect(await t.nth(1).evaluate((x) => /mono|menlo|courier/i.test(getComputedStyle(x).fontFamily))).toBe(true);
});

test("after landing: Build, Install, Restart, each opening alone; Esc and Cancel change nothing, Remove takes it out", async ({ page, cue }) => {
  const dlg = await open(page, cue, "light");
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(dlg.locator('[data-ld-step="after"] .ld-step-t')).toHaveText(["Build", "Install", "Restart"]);
  const ed = page.locator(".ld-step-ed");
  await dlg.locator('[data-ld-step="after"][data-ld-i="2"]').click();
  await expect(ed.locator(".move-title")).toHaveText("A step once it's on main");
  await expect(ed.locator(".ld-step-of")).toHaveText("Step 3 of 3");
  await expect(ed.locator('[data-ld-step-f="name"]')).toHaveValue("Restart");
  await expect(ed.locator('[data-ld-step-f="cmd"]')).toHaveValue("app:restart");
  // Typed then Esc: back, the step as it was; a click outside the editor doesn't close it.
  await ed.locator('[data-ld-step-f="cmd"]').fill("something else");
  await page.locator(".ld-step-scrim").click({ position: { x: 5, y: 5 } });
  await expect(ed).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(ed).toHaveCount(0);
  await expect(dlg).toHaveCount(1);
  await dlg.locator('[data-ld-step="after"][data-ld-i="1"]').click();
  await ed.locator('[data-ld-step-f="cmd"]').fill("app:install --now");
  await ed.getByRole("button", { name: "Cancel" }).click();
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  // Remove step: the others stay in order, saved at once.
  await dlg.locator('[data-ld-step="after"][data-ld-i="1"]').click();
  await ed.locator('[data-ld-step-act="remove"]').click();
  await expect(dlg.locator('[data-ld-step="after"] .ld-step-t')).toHaveText(["Build", "Restart"]);
  await expect.poll(async () => (await lastSet(cue))?.lands.after_steps).toEqual(["[Build] app:build", "[Restart] app:restart"]);
  expect((await lastSet(cue)).lands.check_steps).toEqual([LONG]);
});
