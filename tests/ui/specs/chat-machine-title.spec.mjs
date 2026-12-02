// #1268: a chat on another machine names that machine once, at the head of its title's quiet line (with the model,
// context and who has it), in that line's own size and on its baseline: plain words and the small computer icon, no
// border or fill. Its messages' heads just say "Claude Code · 2m ago". A chat on this Mac shows no machine at all.
import { test, expect, openDesk } from "./cue.mjs";

const META = { model: "claude-opus-5-5", context: 400000, window: 1000000 };

/** Machine `m` on the line `line`: the same font size and baseline as that line's model, no border, fill or hover text. */
async function plainOnLine(line, m) {
  const tag = line.locator(".mi-mach");
  await expect(tag).toHaveCount(1);
  await expect(tag).toHaveText(m);
  const look = await tag.evaluate((el) => {
    const cs = getComputedStyle(el), model = el.parentElement.querySelector("b"), r = el.getBoundingClientRect(), mr = model.getBoundingClientRect();
    return { size: cs.fontSize, modelSize: getComputedStyle(model).fontSize, border: parseFloat(cs.borderTopWidth) || 0, bg: cs.backgroundColor, dBottom: Math.abs(r.bottom - mr.bottom), title: el.closest("[title]") ? 1 : 0 };
  });
  expect(look.size).toBe(look.modelSize);
  expect(look.border).toBe(0);
  expect(look.bg).toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
  expect(look.dBottom, "on the line's baseline").toBeLessThanOrEqual(1);
  expect(look.title).toBe(0);
}

/** Light and dark pictures of `el`'s top `h` pixels (its title) into SHOT_DIR, when set. */
async function shots(page, el, name, h = 0) {
  if (!process.env.SHOT_DIR) return;
  const b = await el.boundingBox(), clip = { x: b.x, y: b.y, width: b.width, height: h || b.height };
  for (const c of ["light", "dark"]) { await page.emulateMedia({ colorScheme: c }); await page.screenshot({ path: `${process.env.SHOT_DIR}/${name}-${c}.png`, clip }); }
  await page.emulateMedia({ colorScheme: "light" });
}

test("a Desk item's chat on another machine names it once in the title's quiet line, none on its messages; this Mac's none", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.override("session_steps", (_, m) => ({ version: 1, meta: m, turns: [] }), META);
  await cue.change((st) => {
    const now = Date.now(), s = st.sessions.find((x) => x.session_id === "host");
    s.machine = "studio";
    s.thread = [{ role: "you", text: "Look at the rail dot", at_ms: now - 300000 }, { role: "agent", text: "Looking at the rail dot.", at_ms: now - 200000 }, { role: "agent", text: "Fixed it.", at_ms: now - 120000 }];
    delete st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5").machine;
  });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await expect(sp.getByText("Fixed it.")).toBeVisible();
  const line = sp.locator(".dkh-m");
  await expect(line.locator(".ap-meta")).toContainText("Opus 5.5");
  await plainOnLine(line.locator(".ap-meta"), "studio");
  await expect(line).toHaveText(/^studio · Opus 5\.5 · /);
  // Once on the page: not on the messages' heads, nor anywhere else in the chat.
  await expect(sp.locator(".mi-mach")).toHaveCount(1);
  await expect(sp.locator(".mach")).toHaveCount(0);
  await expect(sp.locator(".mg-th:visible").last()).toHaveText(/^Claude Code · \d+m ago$/);
  await shots(page, sp.locator(".dkh"), "chat-machine-desk-remote");
  // The same session on this Mac: nothing.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").machine = ""; });
  await expect(sp.locator(".mi-mach, .mach")).toHaveCount(0);
  await expect(line).toHaveText(/^Opus 5\.5 · /);
  await shots(page, sp.locator(".dkh"), "chat-machine-desk-local");
});

test("a Board chat on another machine names it once under its title, on the model's line; this Mac's none", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await cue.override("session_steps", (_, m) => ({ version: 1, meta: m, turns: [] }), META);
  await page.locator('.nrow[data-big="n2"]').click();
  const pane = page.locator(".active-pane");
  const sub = pane.locator(".ap-sub");
  await expect(sub.locator(".ap-meta")).toContainText("Opus 5.5");
  await plainOnLine(sub.locator(".ap-meta"), "build-box");
  await expect(pane.locator(".ap-head .mach, .ap-head .mi-mach")).toHaveCount(0);
  await expect(pane.locator(".mg-h .mach, .mg-h .mi-mach")).toHaveCount(0);
  await expect(pane.locator(".mi-mach")).toHaveCount(1);
  await shots(page, pane, "chat-machine-board-remote", 110);
  // A session on this Mac.
  await page.locator('.nrow[data-big="n1"]').click();
  await expect(pane.locator(".ap-sub .ap-meta")).toContainText("Opus 5.5");
  await expect(pane.locator(".mi-mach, .mach")).toHaveCount(0);
  await shots(page, pane, "chat-machine-board-local", 110);
});
