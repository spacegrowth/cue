// + New opens short: a name, your three recent folders (the one it'll use filled), and Start. A click on another
// folder picks it without moving the others; … opens All options at the folder field.
import { test, expect, choose } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

// #1680: Pi's Model row lists Pi's own models; ChatGPT (no flag: Cue picks Pi's ChatGPT model) unless you pick another.
test("+ New's Model row for Pi lists Pi's models, starts on ChatGPT, and passes the model you pick", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("models_list", (a) => a.agent !== "pi" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, chatgpt: "openai-codex/gpt-5.5", error: null, models: [
      { value: "openai-codex/gpt-5.5", label: "gpt-5.5", desc: "ChatGPT · 272K context" }, { value: "deepseek/deepseek-flash", label: "deepseek-flash", desc: "deepseek · 1M context" }] });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const row = page.locator('.nf-row:has(#new-pi-model)');
  await expect(row.locator(".csel-v")).toHaveText("ChatGPT (gpt-5.5)");
  await expect(row.locator(".nf-hint")).toHaveText("Pi's ChatGPT model");
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["ChatGPT (gpt-5.5)", "openai-codex/gpt-5.5", "deepseek/deepseek-flash", "Other…"]);
  await page.keyboard.press("Escape");
  await page.locator('[data-text="new-name"]').fill("fix-login");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "pi", extra: "", name: "fix-login" });

  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await choose(page, "[data-pi-model]", "deepseek/deepseek-flash");
  await expect(page.locator('.nf-row:has(#new-pi-model) .nf-hint')).toHaveText("deepseek · 1M context");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "pi", extra: "--model deepseek/deepseek-flash" });
});

test("+ New's Model row for Pi says how to sign in to ChatGPT when Pi isn't", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("models_list", () => ({ reading: false, chatgpt: null, error: null, models: [{ value: "deepseek/deepseek-flash", label: "deepseek-flash", desc: "deepseek" }] }));
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const hint = page.locator('.nf-row:has(#new-pi-model) .nf-hint');
  await expect(hint).toHaveText(/^Pi isn't signed in to ChatGPT here: run pi in a terminal, type \/login and pick ChatGPT/);
  await expect(hint).toHaveClass(/\bwarn\b/);
});

// #1706: a long model list keeps each row its full height (it scrolls instead of squeezing the rows), so no name loses
// its letters' bottoms ("gpt" read "qpt") and the highlight sits on the row pointed at. Every Cue dropdown shares these
// rows (New Desk's Model, Desk settings' model too).
test("+ New's Model menu for Pi shows a long list of models whole, the highlight on the row pointed at", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  // The fake runs in the page, so it builds the list itself.
  await cue.override("models_list", (a) => a.agent !== "pi" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, chatgpt: "openai-codex/gpt-6.3-astra", error: null, models: ["deepseek/deepseek-flash", "deepseek/deepseek-v4-pro",
      ...["5.6-luna", "5.6-sol", "5.6-terra", "6-astra", "6-luna", "6-sol", "6.1-sol", "6.1-terra", "6.2-astra", "6.2-sol", "6.3-astra"].map((v) => `openai-codex/gpt-${v}`)]
      .map((value) => ({ value, label: value.split("/")[1], desc: "" })) });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const row = page.locator('.nf-row:has(#new-pi-model)');
  await row.locator(".csel-b").click();
  const pop = row.locator(".csel-pop"), opts = row.locator(".csel-o");
  await expect(opts).toHaveCount(15);   // ChatGPT, 13 models, Other…
  // Each row as tall as its text needs; the list scrolls to reach the rest.
  const fit = await opts.evaluateAll((os) => os.map((o) => ({ t: o.textContent, cut: o.scrollHeight - o.clientHeight, h: o.offsetHeight })));
  for (const f of fit) expect(f.cut, `"${f.t}" is cut off at the bottom`).toBe(0);
  expect(new Set(fit.map((f) => f.h)).size, "every row the same height").toBe(1);
  expect(await pop.evaluate((p) => p.scrollHeight > p.clientHeight), "the list scrolls").toBe(true);
  // The highlight is the row's own box, and the text sits inside it.
  const o = opts.nth(5);
  await o.hover();
  const [box, text] = await o.evaluate((el) => { const r = document.createRange(); r.selectNodeContents(el); return [el.getBoundingClientRect(), r.getBoundingClientRect()].map(({ top, bottom }) => ({ top, bottom })); });
  expect(text.top).toBeGreaterThanOrEqual(box.top);
  expect(text.bottom).toBeLessThanOrEqual(box.bottom);
  expect(await o.evaluate((el) => el.matches(":hover") && getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)"), "the row pointed at is highlighted").toBe(true);
  await page.mouse.move(0, 0);
  const r = compareShot("new-pi-model-long-list", await pop.screenshot({ animations: "disabled" }));
  expect(r.baseline, "baseline for new-pi-model-long-list").not.toBe("missing");
  expect(r.differ, "new-pi-model-long-list: pixels that differ from tests/ui/baseline/new-pi-model-long-list.png").toBe(0);
});

test("+ New starts in the recent folder you clicked, the others staying where they were", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await page.keyboard.press("Meta+n");
  const pills = page.locator(".nf-recent .nf-rf[data-cwd]");
  await expect(pills).toHaveCount(3);
  const before = await pills.allInnerTexts();
  await pills.nth(1).click();
  await expect(pills.nth(1)).toHaveClass(/\bon\b/);
  expect(await pills.allInnerTexts()).toEqual(before);
  const cwd = await pills.nth(1).getAttribute("data-cwd");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { cwd });
});

test("+ New's … opens All options with the folder field ready to type", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="folder-more"]').click();
  await expect(page.locator('[data-text="new-cwd"]')).toBeFocused();
});

test("All options' Folder field lists the folders on disk as you type, and Tab goes on into one", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  const field = page.locator('[data-text="new-cwd"]');
  await field.fill("~/code/api-t");
  await expect(page.locator(".nf-drop .nf-dopt")).toHaveText(["~/code/api-tools"]);
  await field.press("Tab");
  await expect(field).toHaveValue("~/code/api-tools/");
  await expect(field).toBeFocused();
  await expect(page.locator(".nf-drop .nf-dopt")).toHaveText(["~/code/api-tools/cli", "~/code/api-tools/lib"]);
  await field.press("ArrowDown"); await field.press("ArrowDown"); await field.press("Enter");
  await expect(field).toHaveValue("~/code/api-tools/lib");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { cwd: "~/code/api-tools/lib" });
});

test("+ New on a machine starts it hosted on that machine, and says so", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-mp="new-machine"] [data-mp-toggle]').click();
  await page.locator('[data-mp="new-machine"] [data-mp-pick="build-box"] .mw-li-n').click();
  await expect(page.locator('.nf-row:has(.nf-k:text-is("Runs in"))')).toHaveCount(0);
  await page.locator('[data-text="new-cwd"]').fill("~/code/api");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { machine: "build-box", cwd: "~/code/api" });
});

test("Hosted Claude Code in a folder it isn't trusted in: Cue asks first, and Trust and start starts it trusted", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  // The backend says the folder isn't trusted until the start says you trust it.
  await cue.override("new_session", (args) => {
    if (!args.trust) throw "untrusted folder: /Users/me/code/new-thing";
    return { session_id: "s-trusted", detail: "Started Claude Code, runs in Cue" };
  });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-text="new-cwd"]').fill("~/code/new-thing");
  await page.locator('[data-lv="start"]').click();
  await expect(page.locator("#trust-title")).toHaveText("Trust this folder?");
  await expect(page.locator(".end-dialog .end-text")).toContainText("~/code/new-thing");
  // Esc: no, and nothing starts.
  await page.keyboard.press("Escape");
  await expect(page.locator("#trust-title")).toHaveCount(0);
  expect((await cue.calls("new_session")).filter((c) => c.args.trust)).toHaveLength(0);
  await page.locator('[data-lv="start"]').click();
  await page.locator('[data-act="trust-start"]').click();
  await cue.called("new_session", { cwd: "~/code/new-thing", trust: true });
});
