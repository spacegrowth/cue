// New Desk works out how a folder builds, checks and lands (#927, the picked mock DS924A): picking a folder starts a
// look, its lines ticked as each part answers, Next waiting for it. Since b19698047d the sheet is four steps and a
// Ready page: step 1 shows the look's ticked lines and its summary; steps 2 to 4 are Desk settings' own rows, filled
// from what the look found, each saying where its answer came from; Ready has a line per choice with Change back to
// its step, then Start Desk saves what you accepted. Skip starts with the usual settings, a failed look says so, and
// a newer look throws an older one's answers away.
import { test, expect } from "./cue.mjs";

/** The New Desk sheet open from Desk home, the look's fake steered by `fake` (fakes/desk.js w.lookFake). */
async function openSheet(page, cue, fake = {}) {
  await cue.open("desk");
  await page.evaluate((f) => { CueBridge.world.lookFake = f; }, fake);
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const sheet = page.locator(".nd");
  await expect(sheet).toBeVisible();
  // Name starts empty and Next waits for one (#1183).
  await sheet.locator("#nd-name").fill("my-desk");
  return sheet;
}
/** A settings row on steps 2 to 4 (lands.js ldfQ), by its key. */
const q = (sheet, key) => sheet.locator(`.ld-q[data-ld-key="${key}"]`);
/** A Ready line, by its name. */
const kv = (sheet, k) => sheet.locator(`.nd-kv[data-nd-kv="${k}"]`);
const go = (sheet) => sheet.locator('.nd-acts [type="submit"]');
const STEPS = ["Step 2 of 4 · Tests and checks", "Step 3 of 4 · When it's done", "Step 4 of 4 · Crew", "Ready"];
/** Next from step `from` (1 to 4), until `to` (a step's line in STEPS). */
async function nextTo(sheet, to, from = 1) {
  for (const step of STEPS.slice(from - 1, STEPS.indexOf(to) + 1)) {
    await go(sheet).click();
    await expect(sheet.locator(".nd-prog-t")).toHaveText(step);
  }
}
/** Next through to Ready, then Start Desk (as desk-spaces.spec.mjs startDesk). */
async function startDesk(sheet, from = 1) {
  await nextTo(sheet, "Ready", from);
  await expect(go(sheet)).toHaveText("Start Desk");
  await go(sheet).click();
}
/** Waits until the look's `part` for `folder` has answered (an answer the window may throw away). */
const answered = (page, folder, part) => page.waitForFunction(([f, p]) => CueBridge.called("desk_look").some((c) => c.args.folder === f && c.args.part === p && ("result" in c || "error" in c)), [folder, part]);

test("a folder picked starts a look: its lines tick as parts answer, Next waits, then each step's rows say what was found and where from", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { files: 50, github: 1500, history: 100, sessions: 200 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await sheet.locator("#nd-name").fill("shop-web");
  const look = sheet.locator(".nd-looking");
  await expect(look.locator(".nd-lk-hd")).toHaveText("Working out how shop-web builds, checks and lands…");
  // The files answered and ticked; GitHub still asking, with its spinner line.
  await expect(look.locator('.nd-done[data-nd-part="files"]').first()).toContainText("Read package.json · build, test, lint scripts");
  await expect(look.locator('.nd-done[data-nd-part="files"] .nd-mono').first()).toHaveText("package.json");
  await expect(look.locator('.nd-done[data-nd-part="sessions"]')).toHaveText("12 past sessions here: 9 ran tests, 4 pushed");
  await expect(look.locator('.nd-wait[data-nd-part="github"]')).toHaveText("Asking GitHub whether main needs a pull request…");
  await expect(go(sheet)).toBeDisabled();
  await expect(sheet.locator("[data-nd-skip]")).toHaveText("Skip, use the usual settings");
  // All in: the header with what it found, every part ticked; Next comes on, Skip goes.
  const found = sheet.locator(".nd-look-found");
  await expect(found.locator(".nd-lk-hd")).toContainText("How shop-web builds, checks and lands");
  await expect(found.locator(".nd-lk-sum")).toHaveText("4 found · 1 to pick");
  await expect(found.locator(".nd-lk-ln.nd-wait")).toHaveCount(0);
  await expect(found.locator('.nd-done[data-nd-part="github"]')).toHaveText("GitHub: main needs a pull request with 1 review");
  await expect(found.locator('.nd-done[data-nd-part="history"]')).toHaveText("Last 30 changes on main: 28 pull requests, 2 direct");
  await expect(go(sheet)).toBeEnabled();
  await expect(sheet.locator("[data-nd-skip]")).toHaveCount(0);
  if (process.env.SHOT_DIR) for (const c of ["light", "dark"]) {
    await page.setViewportSize({ width: 1280, height: 1150 });
    await page.emulateMedia({ colorScheme: c }); await page.waitForTimeout(150);
    await page.screenshot({ clip: await sheet.boundingBox(), path: `${process.env.SHOT_DIR}/nd-look-found-${c}.png` });
  }
  await expect(sheet.locator("[title]")).toHaveCount(0);
  // Tests and checks: the build and the GitHub checks' steps, each from its file; a pull request, from GitHub.
  await nextTo(sheet, STEPS[0]);
  await expect(q(sheet, "tests").locator(".ld-seg button.on")).toHaveText("All of them");
  await expect(q(sheet, "check").locator(".ld-seg button.on")).toHaveText("Yes, run my checks");
  await expect(q(sheet, "check").locator(".ld-steps-t")).toHaveText("3 steps: Build · Lint · Test");
  await expect(q(sheet, "check").locator(".nd-src")).toHaveText("From package.json, its build script. The same steps your GitHub checks run, from .github/workflows/ci.yml.");
  await expect(q(sheet, "check").locator(".nd-src .nd-mono")).toHaveText(["package.json", ".github/workflows/ci.yml"]);
  await expect(q(sheet, "how").locator(".ld-seg button.on")).toHaveText("A pull request");
  await expect(q(sheet, "how").locator(".nd-src")).toHaveText("main on GitHub needs a pull request with one review, and your last 30 changes came in as pull requests.");
  await expect(q(sheet, "tests").locator(".nd-src")).toHaveCount(0);   // the look doesn't answer it
  await expect(sheet.locator("[title]")).toHaveCount(0);
  // When it's done: Couldn't tell what runs after, so the safe Nothing until you pick; sent to GitHub as a pull request needs.
  await nextTo(sheet, STEPS[1], 2);
  await expect(q(sheet, "after").locator(".ld-seg button")).toHaveText(["Nothing", "Deploy it", "Run my steps"]);
  await expect(q(sheet, "after").locator(".ld-seg button.on")).toHaveText("Nothing");
  await expect(q(sheet, "after").locator(".nd-src")).toHaveText("Couldn't tell. Found scripts/deploy.sh, but nothing says it runs after each change. Until you pick, nothing runs.");
  await expect(q(sheet, "after").locator(".nd-src .nd-mono")).toHaveText("scripts/deploy.sh");
  await expect(q(sheet, "push").locator(".ld-seg button.on")).toHaveText("Right away");
  await expect(q(sheet, "push").locator(".nd-src")).toHaveText("A pull request needs the item's work on GitHub, so it's sent as each item finishes.");
  await expect(sheet.locator("[title]")).toHaveCount(0);
  // Crew isn't something the look answers: no sources.
  await nextTo(sheet, STEPS[2], 3);
  await expect(sheet.locator(".nd-sn .nd-src")).toHaveCount(0);
  // Ready: a line per choice, the found ones with Change back to their step.
  await nextTo(sheet, "Ready", 4);
  await expect(sheet.locator(".nd-who")).toHaveText("shop-web · /work/shop-web · Claude Code");
  await expect(kv(sheet, "Tests").locator(".nd-kv-t")).toHaveText("All of them before done");
  await expect(kv(sheet, "Before it lands").locator(".nd-kv-t")).toHaveText("Run Build · Lint · Test");
  await expect(kv(sheet, "Onto main as").locator(".nd-kv-t")).toHaveText("A pull request");
  await expect(kv(sheet, "Then").locator(".nd-kv-t")).toHaveText("Nothing");
  await expect(kv(sheet, "GitHub").locator(".nd-kv-t")).toHaveText("Send right away");
  await expect(kv(sheet, "Works in").locator(".nd-kv-t")).toHaveText("Its own copy, 3 at once");
  for (const [k, step] of [["Tests", "2"], ["Before it lands", "2"], ["Onto main as", "2"], ["Then", "3"], ["GitHub", "3"]]) await expect(kv(sheet, k).locator("[data-nd-goto]")).toHaveAttribute("data-nd-goto", step);
  await expect(go(sheet)).toHaveText("Start Desk");
  await expect(sheet.locator("[title]")).toHaveCount(0);
});

test("past sessions show as a row's source when no file says it", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { plain: ["/work/notes-plain"] });
  await cue.override("desk_look", (args, _, area) => area(args).then((r) => (args.part === "files" ? { ...r, found: { ...r.found, ci: null } } : r)));
  await sheet.locator("#nd-folder").fill("/work/notes-plain");
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await nextTo(sheet, STEPS[0]);
  await expect(q(sheet, "check").locator(".ld-steps-t")).toHaveText("2 steps: Build · Test");
  await expect(q(sheet, "check").locator(".nd-src")).toHaveText("From package.json, its build script. From 9 past sessions: fix-cart, api-tests, +7.");
  await expect(q(sheet, "how").locator(".nd-src")).toHaveCount(0);   // not a repository: nothing found for it
  // After a why of its own that doesn't name them, the sessions follow it.
  await cue.override("desk_look_rows", (args, _, area) => area(args).then((l) => ({ ...l, rows: l.rows.map((r) => (r.part === "check" ? { ...r, why: "Your tests, as they've run here." } : r)) })));
  await sheet.locator("[data-nd-back]").click();
  await expect(sheet.locator(".nd-prog-t")).toHaveText("Step 1 of 4 · Folder and name");
  await sheet.locator("#nd-folder").fill("/work/notes-plain/");
  // What it found stays, dimmed, until typing pauses (#1146); then the look again.
  await expect(sheet.locator(".nd-look-at.nd-stale")).toHaveCount(1);
  await expect(sheet.locator(".nd-look-at.nd-stale")).toHaveCount(0);
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await nextTo(sheet, STEPS[0]);
  await expect(q(sheet, "check").locator(".nd-src")).toHaveText("From package.json, its build script. Your tests, as they've run here. From 9 past sessions: fix-cart, api-tests, +7.");
});

test("Changing how it lands picks another; Ready says it, Change goes back; Start Desk starts it, then saves the settings you accepted", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue);
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await sheet.locator("#nd-name").fill("shop-web");
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await nextTo(sheet, STEPS[0]);
  const how = q(sheet, "how");
  await expect(how.locator(".ld-seg button")).toHaveText(["One commit", "A merge", "A pull request", "I commit it"]);
  await expect(how.locator(".ld-seg button.on")).toHaveText("A pull request");
  await how.locator('[data-ld-pick="merge"]').click();
  await expect(how.locator(".ld-seg button.on")).toHaveText("A merge");
  await expect(how.locator(".ld-hint").first()).toHaveText("A merge commit, the item's commits under it.");
  // Then runs: your own steps, typed in the box that opens at once.
  await nextTo(sheet, STEPS[1], 2);
  const after = q(sheet, "after");
  await after.locator('[data-ld-pick="command"]').click();
  await expect(after.locator(".ld-seg button.on")).toHaveText("Run my steps");
  // A "[Word] " name is only shown; a command that starts with "[ " is kept whole.
  await after.locator('[data-ld-steps="after"]').fill("[Deploy] ./scripts/deploy.sh\n[ -f dist/app ] && make publish");
  await nextTo(sheet, "Ready", 3);
  await expect(kv(sheet, "Onto main as").locator(".nd-kv-t")).toHaveText("A merge");
  await expect(kv(sheet, "Then").locator(".nd-kv-t")).toHaveText("Run Deploy · [ -f dist/app ] && make publish");
  await expect(kv(sheet, "GitHub").locator(".nd-kv-t")).toHaveText("Send right away");
  // Change goes back to its step, the choice kept.
  await kv(sheet, "Onto main as").locator("[data-nd-goto]").click();
  await expect(sheet.locator(".nd-prog-t")).toHaveText(STEPS[0]);
  await expect(q(sheet, "how").locator(".ld-seg button.on")).toHaveText("A merge");
  await startDesk(sheet, 2);
  const started = await cue.called("desk_start", { folder: "/work/shop-web", name: "shop-web" });
  const set = await cue.called("desk_lands_set", { desk: started.result.id });
  // Steps keep their "[Word] " names; Cue runs a step without it (desk/lands.rs step_run).
  expect(set.args.lands).toMatchObject({ where: "copy", how: "merge", push: "after", check: "command", check_steps: ["[Build] npm run build", "[Lint] npm run lint", "[Test] npm test"], after: "command", after_steps: ["[Deploy] ./scripts/deploy.sh", "[ -f dist/app ] && make publish"] });
  expect(set.error).toBeUndefined();
  await expect(sheet).toHaveCount(0);
});

test("Skip, use the usual settings starts at once, without saving any settings", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { github: 3000 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await sheet.locator("#nd-name").fill("shop-web");
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await expect(go(sheet)).toBeDisabled();
  await cue.called("desk_look", { folder: "/work/shop-web", part: "github" });   // the look under way, its answer pending
  await sheet.locator("[data-nd-skip]").click();
  await cue.called("desk_start", { folder: "/work/shop-web" });
  await expect(sheet).toHaveCount(0);
  await answered(page, "/work/shop-web", "github");   // the look's late answers change nothing
  expect(await cue.calls("desk_lands_set")).toEqual([]);
  expect((await cue.calls("desk_look_rows")).filter((c) => c.args.folder === "/work/shop-web")).toEqual([]);
});

test("a failed look says so, and Start Desk starts with the usual settings", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { fail: { github: "gh didn't answer in 6 seconds" } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await expect(sheet.locator(".nd-look-err .nd-lk-hd")).toHaveText("Couldn't read how this project builds; it starts with the usual settings.");
  await expect(go(sheet)).toBeEnabled();
  // The steps go by the usual settings: no row says it was found.
  await nextTo(sheet, STEPS[0]);
  await expect(sheet.locator(".nd-sn .nd-src")).toHaveCount(0);
  await expect(q(sheet, "how").locator(".ld-seg button.on")).toHaveText("One commit");
  await startDesk(sheet, 2);
  await cue.called("desk_start", { folder: "/work/shop-web" });
  await expect(sheet).toHaveCount(0);
  expect(await cue.calls("desk_lands_set")).toEqual([]);
});

test("a new folder starts a new look; the old one's late answer is thrown away", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { plain: ["/work/old-notes"] });
  // The old folder's GitHub part answers late.
  await cue.override("desk_look", (args, _, area) => new Promise((r) => setTimeout(r, args.folder === "/work/old-notes" && args.part === "github" ? 1500 : 0)).then(() => area(args)));
  await sheet.locator("#nd-folder").fill("/work/old-notes");
  await cue.called("desk_look", { folder: "/work/old-notes", part: "github" });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  const found = sheet.locator(".nd-look-found");
  await expect(found.locator(".nd-lk-sum")).toHaveText("4 found · 1 to pick");
  await expect(found.locator('.nd-done[data-nd-part="github"]')).toHaveText("GitHub: main needs a pull request with 1 review");
  await answered(page, "/work/old-notes", "github");
  // The old folder's "Not a git repository" answer never shows; the steps are shop-web's.
  await expect(found.locator('.nd-done[data-nd-part="github"]')).toHaveText("GitHub: main needs a pull request with 1 review");
  await expect(found.locator(".nd-lk-sum")).toHaveText("4 found · 1 to pick");
  await nextTo(sheet, STEPS[0]);
  await expect(q(sheet, "how").locator(".ld-seg button.on")).toHaveText("A pull request");
  await expect(q(sheet, "check").locator(".nd-src .nd-mono")).toHaveText(["package.json", ".github/workflows/ci.yml"]);
  expect((await cue.calls("desk_look_rows")).filter((c) => c.args.folder !== "/work/shop-web").map((c) => c.args.folder)).not.toContain("/work/old-notes");
  // Esc still closes the sheet.
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
});

test("You commit lands in the shared folder: the settings saved are ones Cue takes", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue);
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await nextTo(sheet, STEPS[0]);
  await q(sheet, "how").locator('[data-ld-pick="owner"]').click();
  await expect(q(sheet, "how").locator(".ld-seg button.on")).toHaveText("I commit it");
  await nextTo(sheet, "Ready", 2);
  await expect(kv(sheet, "Works in").locator(".nd-kv-t")).toHaveText("The project's own folder, 3 at once");
  await go(sheet).click();
  const started = await cue.called("desk_start", { folder: "/work/shop-web" });
  const set = await cue.called("desk_lands_set", { desk: started.result.id });
  expect(set.args.lands).toMatchObject({ how: "owner", where: "shared" });
  expect(set.error).toBeUndefined();
  await expect(sheet).toHaveCount(0);
});

test("Enter does nothing while the look goes; Skip when the Desk can't start leaves the sheet ready to start again", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { github: 1500 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await sheet.locator("#nd-name").fill("shop-web");
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await sheet.locator("#nd-name").press("Enter");
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  expect(await cue.calls("desk_start")).toEqual([]);
  // Skip with the Desk failing to start: the look is over, Start works again.
  await sheet.locator("#nd-folder").fill("/work/shop-web2");
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await cue.called("desk_look", { folder: "/work/shop-web2", part: "github" });
  await cue.override("desk_start", () => { throw "no such folder"; });
  await sheet.locator("[data-nd-skip]").click();
  await cue.called("desk_start", { folder: "/work/shop-web2" });
  await expect(sheet.locator(".nd-looking, .nd-look")).toHaveCount(0);
  await expect(sheet.locator(".nd-hint")).toBeVisible();
  await expect(go(sheet)).toBeEnabled();
  await answered(page, "/work/shop-web2", "github");
  await expect(sheet.locator(".nd-look")).toHaveCount(0);
  await page.evaluate(() => CueBridge.override("desk_start", null));
  await startDesk(sheet);
  await expect(sheet).toHaveCount(0);
  expect(await cue.calls("desk_lands_set")).toEqual([]);
});

test("closing and opening the sheet again leaves nothing of the last look behind", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { github: 1500 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await sheet.locator("#nd-name").fill("shop-web");
  await cue.called("desk_look", { folder: "/work/shop-web", part: "github" });
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await page.evaluate(() => { CueBridge.world.lookFake = {}; });
  await page.locator(".dh-add").click();
  const folder = await sheet.locator("#nd-folder").inputValue();
  expect(folder).not.toBe("/work/shop-web");
  await expect(sheet.locator("#nd-name")).toHaveValue("");
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await answered(page, "/work/shop-web", "github");
  await expect(sheet.locator(".nd-look-found .nd-lk-hd")).not.toContainText("shop-web");
  await expect(go(sheet)).toBeDisabled();
  await sheet.locator("#nd-name").fill("my-desk");
  await expect(go(sheet)).toBeEnabled();
  expect((await cue.calls("desk_look_rows")).filter((c) => c.args.folder === "/work/shop-web")).toEqual([]);
});

// #1146: the sheet stays still as the folder changes. The note under Agent keeps what it said (dimmed) until typing
// pauses, then looks again; the sheet hangs from a fixed top and the note is one height whatever it says, so neither
// typing, the look going, what it found, why it couldn't, nor a folder picked from Folder's suggestions moves anything.
test("typing a folder letter by letter keeps the sheet still; the look waits until typing pauses", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { files: 20, github: 1200, history: 20, sessions: 20 }, fail: { github: "gh didn't answer in 6 seconds" } });
  const folder = sheet.locator("#nd-folder");
  await folder.fill("/work/shop-web");
  const err = sheet.locator(".nd-look-err .nd-lk-hd");
  await expect(err).toHaveText("Couldn't read how this project builds; it starts with the usual settings.");
  const looks = (await cue.calls("desk_look")).length;
  // Every frame from here on: where the sheet, the note and the buttons are.
  await page.evaluate(() => {
    const seen = window.ndSeen = new Set();
    const at = (q) => { const r = document.querySelector(q)?.getBoundingClientRect(); return r ? `${Math.round(r.top)}/${Math.round(r.height)}` : "-"; };
    const tick = () => { if (document.querySelector(".nd")) seen.add([".nd", ".nd-look-at", ".nd-acts"].map(at).join(" ")); window.ndRaf = requestAnimationFrame(tick); };
    tick();
  });
  const seen = () => page.evaluate(() => [...window.ndSeen]);
  const before = await seen();
  expect(before).toHaveLength(1);
  await folder.fill("");
  await folder.pressSequentially("/work/shop-app", { delay: 60 });
  // No look while typing: none started between the keys.
  expect((await cue.calls("desk_look")).length).toBe(looks);
  await expect(sheet.locator(".nd-look-at.nd-stale")).toHaveCount(1);
  // Then one look, for the folder as typed: going, then why it couldn't, in the same place.
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await expect(err).toHaveText("Couldn't read how this project builds; it starts with the usual settings.");
  await expect(sheet.locator(".nd-look-at.nd-stale")).toHaveCount(0);
  // A folder whose look finds it all: what it found, in the same place.
  await page.evaluate(() => { CueBridge.world.lookFake = { wait: { files: 20, github: 1200, history: 20, sessions: 20 } }; });
  await folder.pressSequentially("-2", { delay: 60 });
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await expect(sheet.locator(".nd-look-found .nd-lk-sum")).toHaveText("4 found · 1 to pick");
  // A folder picked from Folder's suggestions, and the folder cleared: still in the same place.
  await folder.fill("");
  await sheet.locator('[data-nd-at="0"]').click();
  await expect(sheet.locator(".nd-looking")).toBeVisible();
  await expect(sheet.locator(".nd-look-found")).toBeVisible();
  await folder.fill("");
  await expect(sheet.locator(".nd-hint")).toBeVisible();
  const all = await page.evaluate(() => { cancelAnimationFrame(window.ndRaf); return [...window.ndSeen]; });
  expect(all).toEqual(before);
  // Only the folder the sheet opened on and the ones typed in full were looked at, none half typed.
  expect([...new Set((await cue.calls("desk_look")).map((c) => c.args.folder))].sort()).toEqual(["/work/cue", "/work/shop-app", "/work/shop-app-2", "/work/shop-web"]);
});

// #1192: why the look couldn't, in plain words: the folder gone (Next waits for another), a folder that isn't a
// project, anything else (the usual settings).
test("the look says in plain words why it couldn't: a folder that's gone, one that isn't a project", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { fail: { files: "No folder at /work/gone" }, plain: ["/work/notes-plain"] });
  await sheet.locator("#nd-name").fill("gone");
  await sheet.locator("#nd-folder").fill("/work/gone");
  await expect(sheet.locator(".nd-look-err .nd-lk-hd")).toHaveText("That folder isn't there anymore. Pick another one.");
  await expect(sheet.locator(".nd-look-err .nd-src")).toHaveCount(0);
  await expect(go(sheet)).toBeDisabled();
  await page.evaluate(() => { CueBridge.world.lookFake = { plain: ["/work/notes-plain"] }; });
  await sheet.locator("#nd-folder").fill("/work/notes-plain");
  await expect(sheet.locator(".nd-look-found .nd-lk-hd")).toContainText("That folder isn't a project (no git repository).");
  await expect(go(sheet)).toBeEnabled();
  await expect(sheet.locator("[title]")).toHaveCount(0);
});
