// + New opens short: a name, your three recent folders (the one it'll use filled), and Start. A click on another
// folder picks it without moving the others; … opens All options at the folder field.
import { test, expect, choose } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

// #1680, #1709: Pi's Model row lists Pi's own models; Pi's model (no flag: Cue starts Pi on Pi's own default) unless you
// pick another.
test("+ New's Model row for Pi lists Pi's models, starts on Pi's own default, and passes the model you pick", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("models_list", (a) => a.agent !== "pi" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, start: "openai-codex/gpt-5.5", error: null, models: [
      { value: "openai-codex/gpt-5.5", label: "gpt-5.5", desc: "ChatGPT · 272K context", default: true }, { value: "deepseek/deepseek-flash", label: "deepseek-flash", desc: "deepseek · 1M context", default: false }] });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const row = page.locator('.nf-row:has(#new-pi-model)');
  await expect(row.locator(".csel-v")).toHaveText("Pi's model (gpt-5.5)");
  await expect(row.locator(".nf-hint")).toHaveText("Pi's default · ChatGPT · 272K context");
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["Pi's model (gpt-5.5)", "openai-codex/gpt-5.5", "deepseek/deepseek-flash", "Other…"]);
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

// #1709: a Pi set up only for your own proxy (no ChatGPT sign-in) lists it and starts on it; one with nothing but
// Claude models says how to set Pi up.
test("+ New's Model row for Pi with only your own proxy starts on it, and says how to set Pi up when it has nothing", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("models_list", () => ({ reading: false, start: "my-proxy/kimi-k3", error: null, models: [
    { value: "my-proxy/qwen3-coder", label: "qwen3-coder", desc: "my-proxy · 256K context", default: false }, { value: "my-proxy/kimi-k3", label: "kimi-k3", desc: "my-proxy · 1M context", default: true }] }));
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const row = page.locator('.nf-row:has(#new-pi-model)'), hint = row.locator(".nf-hint");
  await expect(row.locator(".csel-v")).toHaveText("Pi's model (kimi-k3)");
  await expect(hint).toHaveText("Pi's default · my-proxy · 1M context");
  await expect(hint).not.toHaveClass(/\bwarn\b/);
  await expect(row).not.toContainText("ChatGPT");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "pi", extra: "" });

  await cue.override("models_list", () => ({ reading: false, start: null, error: null, models: [{ value: "anthropic/claude-opus-5-5", label: "claude-opus-5-5", desc: "anthropic", default: true }] }));
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="pi-models-reload"]').click();
  await expect(hint).toHaveText(/^Pi has no model here but Claude ones: run pi in a terminal and type \/login, or add your own in Pi's models.json/);
  await expect(hint).toHaveClass(/\bwarn\b/);
});

// #1713: Codex's Model row lists what Codex's own app server lists there; Codex's default (no flag) unless you pick
// one, which goes as --model (Cue hands it to the hosted Codex's thread/start).
test("+ New's Model row for Codex lists Codex's models, starts on Codex's default, and passes the model you pick", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("agents_installed", () => ["claude", "codex", "pi"]);
  await cue.override("models_list", (a) => a.agent !== "codex" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, start: "gpt-6.3-astra", error: null, models: [
      { value: "gpt-6.3-astra", label: "GPT-6.3-Astra", desc: "Most capable", default: true }, { value: "gpt-6.3-mini", label: "GPT-6.3-Mini", desc: "Fast and cheap", default: false }] });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="codex"]').click();
  const row = page.locator('.nf-row:has(#new-codex-model)');
  await expect(row.locator(".csel-v")).toHaveText("Codex's default (GPT-6.3-Astra)");
  await expect(row.locator(".nf-hint")).toHaveText("Codex's default · Most capable");
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["Codex's default (GPT-6.3-Astra)", "GPT-6.3-Astra", "GPT-6.3-Mini"]);
  await page.keyboard.press("Escape");
  await page.locator('[data-text="new-name"]').fill("fix-login");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "codex", extra: "", name: "fix-login" });
  expect((await cue.calls("models_list")).some((c) => c.args.agent === "codex" && c.args.machine === ""), "asked on the machine it starts on").toBe(true);

  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await choose(page, "[data-codex-model]", "gpt-6.3-mini");
  await expect(page.locator('.nf-row:has(#new-codex-model) .nf-hint')).toHaveText("Fast and cheap");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "codex", extra: "--model gpt-6.3-mini" });

  // Codex can't be asked there: why, in the row; it still starts, on Codex's default.
  await cue.override("models_list", () => ({ models: [], reading: false, start: null, error: "couldn't read Codex's models on this Mac: Codex stopped before it answered" }));
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="codex-models-reload"]').click();
  await expect(page.locator('.nf-row:has(#new-codex-model) .nf-hint')).toHaveText("couldn't read Codex's models on this Mac: Codex stopped before it answered");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "codex", extra: "" });
});

// #1713: a failed read of Codex's models is kept, as Cue keeps it, and shown each time + New opens without asking
// again; Reload clears it at once and asks Cue afresh.
test("+ New's Codex Model row keeps a failed read until Reload, which clears it and reads again", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("agents_installed", () => ["claude", "codex", "pi"]);
  await cue.override("models_list", (a) => a.agent !== "codex" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { models: [], reading: false, start: null, error: "couldn't read Codex's models on this Mac: Codex took too long" });
  const codexReads = async () => (await cue.calls("models_list")).filter((c) => c.args.agent === "codex");
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="codex"]').click();
  const hint = page.locator('.nf-row:has(#new-codex-model) .nf-hint');
  await expect(hint).toHaveText("couldn't read Codex's models on this Mac: Codex took too long");
  expect((await codexReads()).length).toBe(1);

  // Codex can be read now, but nothing asks until Reload: + New opened again still says why it couldn't.
  await cue.override("models_list", (a) => a.agent !== "codex" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, start: "gpt-6", error: null, models: [{ value: "gpt-6", label: "GPT-6", desc: "Most capable", default: true }] });
  await page.locator(".nf-x").click();
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await expect(hint).toHaveText("couldn't read Codex's models on this Mac: Codex took too long");
  expect((await codexReads()).length, "the failure kept: not asked again on an open").toBe(1);

  await page.locator('[data-lv="codex-models-reload"]').click();
  await expect(hint).toHaveText("Codex's default · Most capable");
  await expect(hint).not.toHaveClass(/\bwarn\b/);
  await expect(page.locator('.nf-row:has(#new-codex-model) .csel-v')).toHaveText("Codex's default (GPT-6)");
  const reads = await codexReads();
  expect(reads.length).toBe(2);
  expect(reads[1].args.fresh, "Reload has Cue read it afresh").toBe(true);
});

// #1706: a long model list keeps each row its full height (it scrolls instead of squeezing the rows), so no name loses
// its letters' bottoms ("gpt" read "qpt") and the highlight sits on the row pointed at. Every Cue dropdown shares these
// rows (New Desk's Model, Desk settings' model too).
test("+ New's Model menu for Pi shows a long list of models whole, the highlight on the row pointed at", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  // The fake runs in the page, so it builds the list itself.
  await cue.override("models_list", (a) => a.agent !== "pi" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, start: "openai-codex/gpt-6.3-astra", error: null, models: ["deepseek/deepseek-flash", "deepseek/deepseek-v4-pro",
      ...["5.6-luna", "5.6-sol", "5.6-terra", "6-astra", "6-luna", "6-sol", "6.1-sol", "6.1-terra", "6.2-astra", "6.2-sol", "6.3-astra"].map((v) => `openai-codex/gpt-${v}`)]
      .map((value) => ({ value, label: value.split("/")[1], desc: "" })) });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="pi"]').click();
  const row = page.locator('.nf-row:has(#new-pi-model)');
  await row.locator(".csel-b").click();
  const pop = row.locator(".csel-pop"), opts = row.locator(".csel-o");
  await expect(opts).toHaveCount(15);   // Pi's model, 13 models, Other…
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
