// Settings → Chat → "Bullets with a clock" (#931), off unless you turn it on: a turn's words as bullets, each with
// when it started on the left; the live one pulses with its running step under it; "N steps ›"
// opens a bullet's steps as rows. The turn's count sits in a bar at the top while it works; once done, one grey
// sentence of what it did opens and closes the bullets (#1299), and a one-step reply shows just that step.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

/** host-lead at work on #d5: two steps (one failed), what it found, two steps, then one running now. `one`: a single
 *  step. `finish(page, cue)` (below) turns a working one done, as when its reply lands. */
const open = async (page, cue, { bullets = true, working = true, extra = 0, mid = false, one = false, short = 0, frozen = false } = {}) => {
  await cue.open("desk", { frozen });
  await cue.override("session_steps", ({ sessionId }, working0) => {
    const working = working0 && !window.__done;
    const at = (window.__t0 ||= Date.now());
    const step = (id, kind, verb, subject, result, ago, o = {}) => ({ t: "step", id, kind, verb, subject, mono: true, result, bad: false, done: true, at_ms: at - ago * 1000, ...o });
    const items = [
      step("s1", "read", "Read", "header.js", "40 lines", 110),
      window.__mid ? step("s2", "run", "Running", "npm test", "", 100, { done: false }) : step("s2", "run", "Ran", "npm test", "exit 1", 100, { bad: true }),
      { t: "say", text: "Found it: the header centres on the wrong box.", at_ms: at - 90000 },
      step("s3", "edit", "Edited", "header.js", "+1 −1", 80),
      step("s4", "run", "Ran", "git diff --stat", "1 file", 70),
      ...Array.from({ length: window.__extra || 0 }, (_, n) => step(`x${n}`, "read", "Read", `file${n}.js`, "10 lines", 69 - n * 0.1)),
      working ? step("s5", "run", "Running", "cargo test --lib", "", 60, { done: false }) : step("s5", "run", "Ran", "cargo test --lib", "ok", 60),
      ...(working ? [] : [{ t: "say", text: "Fixed: the header centres on its own box now.", at_ms: at - 30000 }]),
    ];
    // `short`: that many reads, no words between them; the last one running while it works.
    if (window.__short) {
      const reads = Array.from({ length: window.__short }, (_, n) => step(`r${n}`, "read", "Read", `part${n}.js`, "10 lines", 50 - n));
      if (working) Object.assign(reads.at(-1), { verb: "Reading", result: "", done: false });
      return { version: 1, turns: sessionId !== "host" ? [] : [{ at_ms: at - 120000, prompt: "About #d5 (x): go on", more: 0, items: working ? reads : [...reads, { t: "say", text: "Fixed: the header centres on its own box now.", at_ms: at - 30000 }] }] };
    }
    const only = working ? [step("p1", "run", "Running", "xcrun notarytool history", "", 50, { done: false })]
      : window.__oneRun ? [step("p1", "run", "Ran", "xcrun notarytool history", "done", 50), { t: "say", text: "Fixed: the header centres on its own box now.", at_ms: at - 30000 }]
      : [step("p1", "read", "Read", "shot-0.png", "image", 50), { t: "say", text: "Fixed: the header centres on its own box now.", at_ms: at - 30000 }];
    return sessionId !== "host" ? { version: 1, turns: [] } : { version: 1, turns: [{ at_ms: at - 120000, prompt: "About #d5 (x): go on", more: 0, items: window.__one ? only : items }] };
  }, working);
  await cue.override("step_detail", ({ ids }) => Object.fromEntries(ids.map((id) => [id, id === "s3"
    ? { full: "/repo/ui/header.js", diff: [["-", "  return box.parent;"], ["+", "  return box;"]], skipped: 0 }
    : { full: `full ${id}`, output: [`out ${id}`], skipped: 0 }])));
  await page.evaluate(([e, m, o, s]) => { window.__t0 ||= Date.now(); window.__extra = e; window.__mid = m; window.__one = o; window.__short = s; }, [extra, mid, one, short]);
  await cue.change((st, [bullets, working, mid]) => {
    st.settings = { ...(st.settings || {}), steps: { ...(st.settings?.steps || {}), mode: "line", bullets } };
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: working ? "working" : "review", now_on: working, said: [] });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: working ? "working" : "idle",
      thread: [{ role: "you", text: "About #d5 (x): go on", at_ms: window.__t0 - 125000 }, ...(mid ? [{ role: "you", text: "also check the footer", at_ms: window.__t0 - 95000 }] : []), ...(working ? [] : [{ role: "agent", text: "Fixed: the header centres on its own box now.", at_ms: window.__t0 - 30000 }])] });
  }, [bullets, working, mid]);
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  return page.locator(".dk-right .dkn-sp[data-desk-page='session'] .stx");
};
/** Its reply lands: the steps done, the session idle with the reply in its chat. */
const finish = async (page, cue) => {
  await page.evaluate(() => { window.__done = 1; window.__oneRun = 1; });
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    Object.assign(s, { state: "idle", thread: [...s.thread, { role: "agent", text: "Fixed: the header centres on its own box now.", at_ms: window.__t0 - 30000 }] });
  });
};
/** Every height animation a turn's block starts, from where to where (chat/patch.js settleHeight). */
const watchGlides = (page) => page.evaluate(() => {
  window.__glides = [];
  const was = Element.prototype.animate;
  Element.prototype.animate = function (frames, o) {
    if (this.matches?.(".stx") && frames?.[0]?.height) window.__glides.push([parseFloat(frames[0].height), parseFloat(frames.at(-1).height)]);
    return was.call(this, frames, o);
  };
});
/** A turn's look saved as shot `name` and compared with its baseline. */
const turnShot = async (page, turn, name) => {
  await page.mouse.move(0, 0);
  await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
  const r = compareShot(name, await turn.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
  expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png`).toBe(0);
};

for (const scheme of ["light", "dark"]) {
  test(`working settles into its finished line in place: the same line, its clock turned into ⌄, nothing redrawn (${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const turn = await open(page, cue, { frozen: true });
    const head = turn.locator(".stx-head");
    await expect(head).toHaveText(/^Read 1 file, edited 1, ran the tests twice, ran 1 command · 1 failed · \d+:\d\d$/);
    await expect(head).toHaveClass(/bul-pin/);
    await expect(turn.locator(".bul-run")).toHaveCount(1);
    await turnShot(page, turn, `steps-settle-working-${scheme}`);
    const lineH = (await head.boundingBox()).height;
    await turn.evaluate((el) => { el.__kept = 1; el.querySelector(".stx-head").__kept = 1; el.querySelector(".stx-did").__kept = 1; el.querySelectorAll(".bul-row").forEach((r) => { r.__kept = 1; }); });
    const was = await turn.evaluate((el) => el.offsetHeight);
    await watchGlides(page);
    await finish(page, cue);
    await expect(head).toHaveText("Read 1 file, edited 1, ran the tests twice, ran 1 command · 1 failed ⌄");
    // The same elements, changed in place: no row went away and came back.
    expect(await turn.evaluate((el) => [el.__kept, el.querySelector(".stx-head").__kept, el.querySelector(".stx-did").__kept, ...[...el.querySelectorAll(".bul-row")].map((r) => r.__kept)])).toEqual([1, 1, 1, 1, 1]);
    await expect(head).not.toHaveClass(/bul-pin/);
    expect((await head.boundingBox()).height).toBe(lineH);
    // Its running line under the bullet goes: the block glides from its working height to its finished one.
    await expect.poll(() => page.evaluate(() => window.__glides.length)).toBe(1);
    const [[from, to]] = await page.evaluate(() => window.__glides);
    expect(from).toBe(was);
    expect(to).toBeLessThan(was);
    await expect.poll(() => turn.evaluate((el) => el.offsetHeight)).toBe(to);
    await turnShot(page, turn, `steps-settle-done-${scheme}`);
  });
}

test("a short reply, no words between its steps: the same rows while it works and once done, no Working line, no First steps", async ({ page, cue }) => {
  const turn = await open(page, cue, { short: 3 });
  const rows = turn.locator(".stx-line");
  await expect(rows).toHaveText([/Read part0\.js/, /Read part1\.js/, /Reading part2\.js/]);
  await expect(rows.nth(2).locator(".dot-live")).toHaveCount(1);
  await expect(turn.locator(".stx-head, .bul-row")).toHaveCount(0);
  await rows.evaluateAll((els) => els.forEach((el) => { el.__kept = 1; }));
  await finish(page, cue);
  await expect(rows.nth(2)).toContainText("Read part2.js");
  await expect(rows.locator(".dot-live")).toHaveCount(0);
  expect(await rows.evaluateAll((els) => els.map((el) => el.__kept))).toEqual([1, 1, 1]);
  await expect(turn.locator(".stx-head, .bul-row")).toHaveCount(0);
});

test("a longer one with no words between: the sentence over its rows, its clock turning into ⌄ when done", async ({ page, cue }) => {
  const turn = await open(page, cue, { short: 5 });
  const head = turn.locator(".stx-head");
  await expect(head).toHaveText(/^Read 5 files · \d+:\d\d$/);
  await expect(turn.locator(".stx-line")).toHaveCount(5);
  await expect(turn.locator(".bul-row")).toHaveCount(0);
  await head.evaluate((el) => { el.__kept = 1; });
  await finish(page, cue);
  await expect(head).toHaveText("Read 5 files ⌄");
  expect(await head.evaluate((el) => el.__kept)).toBe(1);
  await expect(turn.locator(".stx-line")).toHaveCount(5);
  await head.locator(".stx-did").click();
  await expect(turn.locator(".stx-line")).toHaveCount(0);
});

test("a one-step reply: the running step is the row it keeps once done, changed in place", async ({ page, cue }) => {
  const turn = await open(page, cue, { one: true });
  const row = turn.locator(".stx-line");
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("Running xcrun notarytool history");
  await expect(row.locator(".dot-live")).toHaveCount(1);
  await expect(turn.locator(".stx-head, .bul-row")).toHaveCount(0);
  await row.evaluate((el) => { el.__kept = 1; });
  await finish(page, cue);
  await expect(row).toContainText("Ran xcrun notarytool history");
  await expect(row.locator(".stx-res")).toHaveText("done");
  expect(await row.evaluate((el) => el.__kept)).toBe(1);
  await expect(turn.locator(".stx-head, .bul-row")).toHaveCount(0);
});

test("off by default: the steps as rows under Working · N steps, no bullets", async ({ page, cue }) => {
  const turn = await open(page, cue, { bullets: false });
  await expect(turn.locator(".stx-fold")).toContainText("Working · 5 steps");
  await expect(turn.locator(".stx-line")).toHaveCount(5);
  await expect(turn.locator(".bul-row")).toHaveCount(0);
});

test("while it works: a bar with what it did so far and its clock, a bullet per thing it said, times and marks, the live one with its running step", async ({ page, cue }) => {
  const turn = await open(page, cue);
  const bar = turn.locator(".bul-pin");
  await expect(bar).toHaveText(/^Read 1 file, edited 1, ran the tests twice, ran 1 command · 1 failed · \d+:\d\d$/);
  await expect(bar.locator(".dot-live")).toHaveCount(1);
  await expect(bar.locator(".bul-bad")).toHaveText("1 failed");
  await expect(bar.locator(".stx-all")).toHaveCount(0);
  const rows = turn.locator(".bul-row");
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText("First steps");
  await expect(rows.nth(0)).toHaveClass(/done/);
  await expect(rows.nth(0)).toHaveClass(/fail/);
  await expect(rows.nth(0).locator(".bul-t")).toHaveText("0:10");
  // No marks per step: the time alone on the left; the red ring and the count say what failed.
  await expect(rows.nth(0).locator(".bul-c")).toHaveText("0:10");
  await expect(rows.nth(0).locator(".bul-n")).toHaveText("1 failed · 2 steps ›");
  const live = rows.nth(1);
  await expect(live).toHaveClass(/now/);
  await expect(live.locator(".bul-x")).toHaveText("Found it: the header centres on the wrong box.");
  await expect(live.locator(".bul-t")).toHaveText(/^2:0\d$/);
  await expect(live.locator(".bul-run")).toContainText("Running cargo test --lib");
  await expect(live.locator(".bul-run [data-ago]")).toHaveCount(1);
  // No step rows until you open a bullet's steps.
  await expect(turn.locator(".stx-line")).toHaveCount(0);
});

test("a click anywhere on a bullet's line opens its steps and closes them again; an open bullet has no panel of its own", async ({ page, cue }) => {
  const turn = await open(page, cue, { working: false });
  const first = turn.locator(".bul-row").first();
  await expect(first.locator(".bul-x")).toHaveText("First steps");
  // Closed, its line shows a soft ground under the mouse; open, none.
  await first.locator(".bul-x").hover();
  expect(await first.evaluate((e) => getComputedStyle(e).backgroundColor)).not.toBe("rgba(0, 0, 0, 0)");
  await first.locator(".bul-x").click();
  await expect(first).toHaveClass(/open/);
  await expect(first.locator(".stx-line")).toHaveText([/Read header\.js/, /Ran npm test/]);
  // The chat's own ground, as steps had before bullets: no tinted box around the open bullet.
  expect(await first.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
  await first.locator(".bul-x").click();
  await expect(first.locator(".stx-line")).toHaveCount(0);
});

test("a bullet's steps open under it, a step opens its diff, and close again", async ({ page, cue }) => {
  const turn = await open(page, cue);
  const live = turn.locator(".bul-row").nth(1);
  await live.locator(".bul-n").click();
  await expect(live).toHaveClass(/open/);
  await expect(live.locator(".stx-line")).toHaveText([/Edited header\.js/, /Ran git diff --stat/, /Running cargo test/]);
  await expect(live.locator(".bul-run")).toHaveCount(0);
  await expect(live.locator(".bul-n")).toHaveText("3 steps ⌄");
  await live.locator(".stx-line").filter({ hasText: "Edited header.js" }).click();
  await expect(live.locator(".stx-diff")).toHaveCount(1);
  await live.locator(".bul-n").click();
  await expect(live.locator(".stx-line")).toHaveCount(0);
  await expect(live.locator(".bul-run")).toHaveCount(1);
});

test("once it's done: one grey sentence of what it did; the reply once; a click folds the bullets away and back", async ({ page, cue }) => {
  const turn = await open(page, cue, { working: false });
  const chip = turn.locator(".stx-fold");
  await expect(chip).toHaveText("Read 1 file, edited 1, ran the tests twice, ran 1 command · 1 failed ⌄");
  await expect(chip.locator(".bul-bad")).toHaveText("1 failed");
  await expect(turn.locator(".stx-all")).toHaveCount(0);
  await expect(turn.getByText(/Worked/)).toHaveCount(0);
  await expect(turn.locator(".bul-pin")).toHaveCount(0);
  await expect(turn.locator(".bul-row")).toHaveCount(2);
  await expect(turn.locator(".bul-row.now")).toHaveCount(0);
  await expect(page.getByText("Fixed: the header centres on its own box now.")).toHaveCount(1);
  await chip.click();
  await expect(turn.locator(".bul-row")).toHaveCount(0);
  await expect(chip).toHaveAttribute("aria-expanded", "false");
  await expect(chip).toHaveText(/ ›$/);
  await chip.click();
  await expect(turn.locator(".bul-row")).toHaveCount(2);
});

test("a reply of one step shows just that step: no sentence, no bullet", async ({ page, cue }) => {
  const turn = await open(page, cue, { working: false, one: true });
  await expect(turn.locator(".stx-line")).toHaveCount(1);
  await expect(turn.locator(".stx-line")).toContainText("Read shot-0.png");
  await expect(turn.locator(".stx-fold")).toHaveCount(0);
  await expect(turn.locator(".bul-row")).toHaveCount(0);
});

test("opening a bullet's steps low in the chat glides them up into view", async ({ page, cue }) => {
  const turn = await open(page, cue);
  await page.setViewportSize({ width: 1280, height: 520 });
  const live = turn.locator(".bul-row").nth(1);
  // Its line at the chat's bottom, as when the reply's newest bullet is what you see last.
  await live.evaluate((row) => { const c = scrollerOf(row); c.scrollTop += row.getBoundingClientRect().bottom - c.getBoundingClientRect().bottom + 4; });
  const chat = page.locator(".dk-right .dkn-sp[data-desk-page='session'] .dk-chat");
  await live.locator(".bul-n").click();
  const last = live.locator(".stx-line").last();
  await expect(last).toHaveText(/Running cargo test/);
  await expect.poll(async () => {
    const [r, b] = await Promise.all([last.boundingBox(), chat.boundingBox()]);
    return r.y + r.height <= b.y + b.height;
  }).toBe(true);
  await expect.poll(async () => (await live.boundingBox()).y >= (await chat.boundingBox()).y).toBe(true);
});

test("a long bullet's steps opened at the chat's end: its own line stays in view, under the bar", async ({ page, cue }) => {
  const turn = await open(page, cue, { extra: 30 });
  await page.setViewportSize({ width: 1280, height: 520 });
  const live = turn.locator(".bul-row").nth(1);
  await live.evaluate((row) => { const c = scrollerOf(row); c.scrollTop = c.scrollHeight; });
  const chat = page.locator(".dk-right .dkn-sp[data-desk-page='session'] .dk-chat");
  await live.locator(".bul-n").click();
  await expect(live.locator(".stx-line")).toHaveCount(33);
  await page.waitForTimeout(400);   // past the glide and the chat's own settling
  const [r, bar] = await Promise.all([live.boundingBox(), turn.locator(".bul-pin").boundingBox()]);
  expect(r.y).toBeGreaterThanOrEqual(bar.y + bar.height - 1);
  expect(r.y).toBeLessThan((await chat.boundingBox()).y + 120);
});

test("a reply you wrote into while it worked: only the bullet at work now pulses and shows its running step", async ({ page, cue }) => {
  const turn = await open(page, cue, { mid: true });
  const msgs = page.locator(".dk-right .dkn-sp[data-desk-page='session']");
  await expect(msgs.locator(".bul-row")).toHaveCount(2);
  await expect(msgs.locator(".bul-row.now")).toHaveCount(1);
  await expect(msgs.locator(".bul-run")).toHaveCount(1);
  await expect(msgs.locator(".bul-row.now .bul-run")).toContainText("Running cargo test --lib");
  await expect(turn.first().locator(".bul-row").first()).toContainText("First steps");
  await expect(turn.first().locator(".bul-row.now")).toHaveCount(0);
});

test("closing a bullet's steps folds them up, then they're gone and the chat stays in place", async ({ page, cue }) => {
  const turn = await open(page, cue, { extra: 6 });
  await page.setViewportSize({ width: 1280, height: 520 });
  const live = turn.locator(".bul-row").nth(1);
  await live.locator(".bul-n").click();
  await expect(live.locator(".stx-line")).toHaveCount(9);
  await page.waitForTimeout(400);
  const full = (await live.locator(".stx-steps").boundingBox()).height;
  // Part-way (90 ms of its 200): still there, shorter than it was. Clicked and read in one go, the fold held at 90 ms
  // while read: a wait from out here can outlast the whole fold when other browsers keep the Mac busy (#1591).
  const mid = await live.locator(".bul-n").evaluate((n) => {
    n.click();
    const steps = n.closest(".bul-row").querySelector(".stx-steps");
    const fold = steps?.getAnimations()[0];
    if (!fold) return null;
    fold.pause();
    fold.currentTime = 90;
    const h = steps.getBoundingClientRect().height;
    fold.play();
    return h;
  });
  expect(mid).not.toBeNull();
  expect(mid).toBeGreaterThan(0);
  expect(mid).toBeLessThan(full);
  await expect(live.locator(".stx-steps")).toHaveCount(0);
  await expect(live.locator(".bul-n")).toHaveText("9 steps ›");
  await expect(live.locator(".bul-run")).toHaveCount(1);
});
