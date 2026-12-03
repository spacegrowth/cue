// A Desk's steps before and after landing (#1274, lands.js ldfStepsHtml, landsStepEdHtml): in its settings each step is
// one short plain line, its command folded away; a tap opens that step alone in a roomy editor where the whole command
// wraps in a large box; Done puts it back in its place, the other steps exactly as they were. Light and dark.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

// The check step of the app's own Desk as it is saved: one long line with no name.
const LONG = `d="$TMPDIR/cue-landcheck"; git worktree remove --force "$d" 2>/dev/null; git worktree add --detach "$d" HEAD && ln -s "$PWD/node_modules" "$d/node_modules" && node scripts/check-window.mjs "$d" && sh -c 'cd "$1" && node tests/html_escape.test.js' _ "$d"; rc=$?; git worktree remove --force "$d"; exit $rc`;
const AFTER = ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"];
// The sentences desk/plain.rs gives this Desk: its long check named by the scripts it runs, never said whole.
const QA = [
  { key: "check", q: "Before an item counts as done", a: "Cue runs your check window and html escape. If it fails, the item goes back to be fixed." },
  { key: "done", q: "When an item is done", a: "Its changes are added to your project. Then it's built, installed and restarted." },
];

async function open(page, cue, scheme) {
  await page.emulateMedia({ colorScheme: scheme });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, [qa, long, after]) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.lands.qa = qa;
    Object.assign(d.lands.set, { check: "command", check_steps: [long], after: "command", after_steps: after });
  }, [QA, LONG, AFTER]);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  return page.locator(".ld-dialog");
}

for (const scheme of ["light", "dark"]) {
  test(`the row's sentence names the check plainly; its command is a code block under it, one line until tapped (${scheme})`, async ({ page, cue }) => {
    const dlg = await open(page, cue, scheme);
    const check = dlg.locator('[data-ld-qa-row="check"]');
    await expect(check.locator(".ld-qa-t")).toHaveText(QA[0].a);
    const code = check.locator("[data-ld-code]");
    await expect(code.locator(".ld-qa-cmd")).toHaveText([LONG]);
    await expect(code).toHaveAttribute("aria-expanded", "false");
    const line = () => code.locator(".ld-qa-cmd").evaluate((c) => ({ h: c.getBoundingClientRect().height, lh: parseFloat(getComputedStyle(c).lineHeight), cut: c.scrollWidth > c.clientWidth, mono: /mono|menlo|courier/i.test(getComputedStyle(c).fontFamily), bg: getComputedStyle(c.parentElement).backgroundColor, fg: getComputedStyle(c).color }));
    const folded = await line();
    expect(folded.h).toBeLessThanOrEqual(folded.lh + 1);
    expect(folded.cut).toBe(true);
    expect(folded.mono).toBe(true);
    expect(folded.bg).not.toBe(folded.fg);
    if (process.env.OUT) await page.screenshot({ path: `${process.env.OUT}/calm-code-${scheme}.png` });
    // Tapped: all of it, wrapped; tapped again, one line.
    await code.click();
    await expect(code).toHaveAttribute("aria-expanded", "true");
    const whole = await line();
    expect(whole.h).toBeGreaterThan(folded.lh * 2);
    expect(whole.cut).toBe(false);
    if (process.env.OUT) await page.screenshot({ path: `${process.env.OUT}/calm-code-open-${scheme}.png` });
    await code.click();
    await expect(code).toHaveAttribute("aria-expanded", "false");
    // Cue's own build, install and restart are said in words: no code block under When an item is done.
    await expect(dlg.locator('[data-ld-qa-row="done"] [data-ld-code]')).toHaveCount(0);
    // Change on the row: its steps list takes the block's place.
    await dlg.locator('[data-ld-qa="check"]').click();
    await expect(check.locator("[data-ld-code]")).toHaveCount(0);
    await expect(check.locator("[data-ld-step]")).toHaveCount(1);
    await expect(page.locator("[title]")).toHaveCount(0);
  });

  test(`steps are a short line each and open in a roomy editor; a renamed step is saved exactly (${scheme})`, async ({ page, cue }) => {
    const dlg = await open(page, cue, scheme);
    // Before landing: the long check is one plain line, named after the script it runs; no command box on the screen.
    await dlg.locator('[data-ld-qa="check"]').click();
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
    expect(await page.evaluate(() => landsChanged(lands))).toBe(false);
    // Named: the line says its name; the row's Done saves it, the command and the steps after landing exactly as they were.
    await row.click();
    await name.fill("Check the window");
    await page.keyboard.press("Enter");
    await expect(ed).toHaveCount(0);
    await expect(dlg.locator('[data-ld-step="check"] .ld-step-t')).toHaveText(["Check the window"]);
    await dlg.locator('[data-ld-qa="check"]').click();
    const call = await cue.called("desk_lands_set");
    expect(call.args.lands.check_steps).toEqual([`[Check the window] ${LONG}`]);
    expect(call.args.lands.after_steps).toEqual(AFTER);
  });
}

test("your own steps after landing show their commands under When an item is done; Cue's own install steps don't", async ({ page, cue }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, qa) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.lands.qa = [qa[0], { ...qa[1], a: "Its changes are added to your project. Then Cue runs tidy and esbuild." }];
    Object.assign(d.lands.set, { check: "none", after: "command", after_steps: ["[tidy] npm run tidy", "./node_modules/.bin/esbuild ui/app.js --bundle --minify --outfile=dist/app.js", "[Build] app:build"] });
  }, QA);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator('[data-ld-qa-row="check"] [data-ld-code]')).toHaveCount(0);
  await expect(dlg.locator('[data-ld-qa-row="done"] .ld-qa-cmd')).toHaveText(["npm run tidy", "./node_modules/.bin/esbuild ui/app.js --bundle --minify --outfile=dist/app.js"]);
});

test("after landing: Build, Install, Restart, each opening alone; Esc and Cancel change nothing, Remove takes it out", async ({ page, cue }) => {
  const dlg = await open(page, cue, "light");
  await dlg.locator('[data-ld-qa="done"]').click();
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
  expect(await page.evaluate(() => landsChanged(lands))).toBe(false);
  // Remove step: the others stay in order.
  await dlg.locator('[data-ld-step="after"][data-ld-i="1"]').click();
  await ed.locator('[data-ld-step-act="remove"]').click();
  await expect(dlg.locator('[data-ld-step="after"] .ld-step-t')).toHaveText(["Build", "Restart"]);
  await dlg.locator('[data-ld-qa="done"]').click();
  const call = await cue.called("desk_lands_set");
  expect(call.args.lands.after_steps).toEqual(["[Build] app:build", "[Restart] app:restart"]);
  expect(call.args.lands.check_steps).toEqual([LONG]);
});
