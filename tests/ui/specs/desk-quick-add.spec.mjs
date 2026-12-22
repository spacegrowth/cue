// The Desk: the quick-add line, the lead's own lines and Cue's notes as its chat draws them, an item's pane,
// paused and parked items, and items back to check.
import { test, expect, openDesk, deskAllSessions, deskPick } from "./cue.mjs";
// The Desk's own lines left its chats for Activity (#688, option D; #789: no count line in their place): its tab has
// them, newest first, each line as it was drawn in the chat.
const deskActivityOpen = async (page) => {
  await expect(page.locator(".dk-chat .dk-cnt")).toHaveCount(0);
  await page.evaluate(() => deskOpenActivity());
  return page.locator(".dk-moves");
};
import { listOrder, groupOf, statusOf, openMore, fullOf, backToLead, lineOf } from "./desk.mjs";
/** Item `id` is open in the middle (desk/c.js): its session's chat or, with no session, its own page; its head either way
 *  (the item's bar is its head since #865, a1c241a979). */
const itemShown = async (page, id) => {
  await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", id]);
  await expect(page.locator(".dk-right .dkn-sp .dkh")).toHaveCount(1);
};

// ---------- the quick-add line ----------

test("the quick-add line keeps its height as you type (a one-line field doesn't grow or shrink)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const line = page.locator('.dk-qa [data-qa="line"]');
  const h = async () => (await line.boundingBox()).height;
  const before = await h();
  expect(before).toBe(32);
  await line.pressSequentially("Logo blurs");
  expect(await h()).toBe(before);
  await line.fill("");
  await line.pressSequentially("x");
  expect(await h()).toBe(before);
});

test("the quick-add line: Enter adds an item of no kind (the lead says which), the line keeps the cursor; no New item, no kind switch", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await expect(page.locator("[data-desk-new]")).toHaveCount(0);
  await expect(page.locator(".dk-qa button", { hasText: /^(Bug|Feature|Task)$/ })).toHaveCount(0);
  const line = page.locator('.dk-qa [data-qa="line"]');
  await expect(line).toHaveAttribute("placeholder", "Search or add an item…");
  await line.fill("Dark mode for the Desk");
  await line.press("Enter");
  await cue.called("desk_add", { project: "cue", kind: "", title: "Dark mode for the Desk" });
  await expect(line).toHaveValue("");
  await expect(line).toBeFocused();
  // No kind yet: the pane shows no kind before where it is.
  const row = page.locator(".dkn-items [data-desk-item]", { hasText: "Dark mode for the Desk" });
  await row.click();
  const pg = page.locator('.dk-right .dkn-sp[data-desk-page="item"]');
  // No kind word before its number (#865: deskCItemBar's mark is "<Kind> #id" only for a bug, feature or task).
  await expect(pg.locator(".dkh-k")).toHaveText(`#${await row.getAttribute("data-desk-item")}`);
  await expect(pg.locator(".dkh-n")).toHaveText("Dark mode for the Desk");
  await expect(pg.locator(".dkh-m")).toHaveText("Nobody has it yet");   // the header's quiet line since #865 (a1c241a979)
});

test("Add an item is one box and the picture button: no You'll see box; the lead writes it (#400)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const qa = page.locator(".dk-qa"), line = qa.locator('[data-qa="line"]');
  await expect(qa.locator("input")).toHaveCount(1);
  await expect(qa.locator('[data-qa="done"], [data-desk-qa-done]')).toHaveCount(0);
  await expect(qa).not.toContainText("You'll see");
  await expect(qa.locator("[data-attach]")).toBeVisible();
  await line.fill("Search keeps its place");
  await line.press("Shift+Enter");
  const c = await cue.called("desk_add", { project: "cue", kind: "", title: "Search keeps its place" });
  expect(c.args.see).toBeUndefined();
  await expect(line).toHaveValue("");
  await expect(qa.locator("input")).toHaveCount(1);
});

test("several lines pasted: an item a line (bullets dropped); one line pastes as text", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dk-qa [data-qa="line"]').focus();
  const paste = (text) => page.evaluate((t) => {
    const el = document.querySelector('.dk-qa [data-qa="line"]'), dt = new DataTransfer();
    dt.setData("text/plain", t);
    return el.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
  }, text);
  expect(await paste("- First thing\n\n2. Second thing\n* Third thing")).toBe(false);
  await expect.poll(async () => (await cue.calls("desk_add")).map((c) => c.args.title)).toEqual(["First thing", "Second thing", "Third thing"]);
  expect((await cue.calls("desk_add")).every((c) => !("see" in c.args) && !("doneWhen" in c.args))).toBe(true);
  expect(await paste("Just one")).toBe(true);
  expect((await cue.calls("desk_add")).length).toBe(3);
});

test("what's half-typed in the quick-add line stays on its own project's Desk", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const line = page.locator('.dk-qa [data-qa="line"]');
  await line.fill("Only for cue");
  await deskPick(page, "website");
  await expect(line).toHaveValue("");
  await deskPick(page, "cue");
  await expect(line).toHaveValue("Only for cue");
});

test("a picture dropped on the quick-add line (or picked with its button) goes with the item; its pane shows it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const qa = page.locator(".dk-qa");
  await expect(qa.locator('[data-attach^="desk-qa:"]')).toHaveCount(1);
  await page.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(new File([new Uint8Array([137, 80, 78, 71])], "shot.png", { type: "image/png" }));
    const el = document.querySelector('.dk-qa [data-qa="line"]');
    for (const type of ["dragover", "drop"]) el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }));
  });
  await expect(qa.locator(".chip")).toHaveCount(1);
  const line = qa.locator('[data-qa="line"]');
  await line.fill("Logo blurs on the Desk");
  await line.press("Enter");
  const call = await cue.called("desk_add", { project: "cue", kind: "", title: "Logo blurs on the Desk" });
  expect(call.args.images.map((i) => [i.name, i.mime])).toEqual([["shot.png", "image/png"]]);
  await expect(qa.locator(".chip"), "the picture went with it").toHaveCount(0);
  await expect(line).toBeFocused();
  // The item, with its picture kept: the pane shows it under Pictures.
  const id = await page.evaluate(() => deskOf("cue").items[0].id);
  await cue.change((st, id) => { Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === id), { images: ["data:image/png;base64,iVBORw0KGgo="], holder: null }); }, id);
  await page.locator(`[data-desk-item="${id}"]`).click();
  await expect(page.locator(".dk-right .dkn-iadded .thumbs .thumb")).toHaveCount(1);   // in its chat's first message (#1147)
});

test("pasted lines that don't go: each row says why, the first back in the line", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("desk_add", () => { throw "offline"; });
  await page.evaluate(() => deskQaAdd(["One", "Two", "Three"]));
  const rows = page.locator('[data-dkn-drawer="next"] .dkn-adding.failed');
  await expect(rows.locator(".dkn-tx")).toHaveText(["One", "Two", "Three"]);
  await expect(rows.locator(".dkn-a2")).toHaveText(Array(3).fill("Not added: offline"));
  await expect(page.locator('.dk-qa [data-qa="line"]')).toHaveValue("One");
});

test("one item that doesn't go: its row says why and its words come back in the line (#940)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("desk_add", () => { throw "offline"; });
  const line = page.locator('.dk-qa [data-qa="line"]');
  await line.fill("Search keeps its place");
  await line.press("Enter");
  const row = page.locator('[data-dkn-drawer="next"] .dkn-adding.failed');
  await expect(row.locator(".dkn-tx")).toHaveText("Search keeps its place");
  await expect(row.locator(".dkn-a2")).toHaveText("Not added: offline");
  await expect(line).toHaveValue("Search keeps its place");
  // It doesn't stay: a while later the row goes.
  await page.evaluate(() => { for (const p of deskQaPending) p.until = Date.now() - 1; renderMain(); });
  await expect(row).toHaveCount(0);
});

test("an item you add shows Adding… at once at Up next's foot, and its item takes that row's place (#940)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // Parked had Up next's place: adding opens Up next.
  await page.evaluate(() => localStorage.setItem("cue.deskCLow", "parked"));
  await page.evaluate(() => { window.qaGo = null; });
  await cue.override("desk_add", (args, _a, real) => new Promise((go) => { window.qaGo = () => go(real(args)); }));
  const line = page.locator('.dk-qa [data-qa="line"]');
  await line.fill("Dark mode for the Desk");
  await line.press("Enter");
  const next = page.locator('[data-dkn-drawer="next"]');
  await expect(next).not.toHaveClass(/fold/);
  const adding = next.locator(".dkn-adding");
  await expect(adding.locator(".dkn-tx")).toHaveText("Dark mode for the Desk");
  await expect(adding.locator(".dkn-a2")).toHaveText("Adding…");
  await expect(next.locator(".dk-it").last()).toHaveClass(/dkn-adding/);
  await expect(line).toHaveValue("");
  await expect(line).toBeFocused();
  const box = await adding.boundingBox();
  await page.evaluate(() => window.qaGo());
  const row = next.locator("[data-desk-item]", { hasText: "Dark mode for the Desk" });
  await expect(row).toHaveCount(1);
  await expect(adding).toHaveCount(0);
  expect((await row.boundingBox()).y, "in the row's place, no jump").toBe(box.y);
  await expect(next.locator(".dk-it").last()).toHaveAttribute("data-desk-item", /.+/);
});

test("an item you add glides down to Up next as a moss chip and becomes its row; none under reduced motion (#974, option D)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // The test window turns CSS animations off (load.js ?still=1, cue.mjs); the row's words wait by a CSS animation, so
  // motion is put back for this test, as desk-check-still and desk-ask-fold do.
  await page.evaluate(() => { for (const st of document.querySelectorAll("style")) if (st.textContent.includes("animation:none!important")) st.remove(); });
  await page.evaluate(() => { window.qaGo = null; });
  await cue.override("desk_add", (args, _a, real) => new Promise((go) => { window.qaGo = () => go(real(args)); }));
  const line = page.locator('.dk-qa [data-qa="line"]');
  const from = await line.boundingBox();
  await line.fill("Dark mode for the Desk");
  await line.press("Enter");
  const chip = page.locator("body > .dkn-chip");
  await expect(chip).toHaveCount(1);
  await expect(chip).toHaveText("Dark mode for the Desk");
  const next = page.locator('[data-dkn-drawer="next"]'), adding = next.locator(".dkn-adding.dkn-band");
  await expect(adding).toHaveCount(1);
  // While it glides the row's own words wait under it; the chip leaves from the line.
  const start = await chip.evaluate((el) => { const r = el.getBoundingClientRect(); return { y: r.top + r.height / 2, words: getComputedStyle(el.ownerDocument.querySelector(".dkn-adding .dkn-a1")).opacity }; });
  expect(Math.abs(start.y - (from.y + from.height / 2)), "it leaves from the add line").toBeLessThan(from.height);
  expect(start.words, "the row's words wait for it").toBe("0");
  // It lands on the row's title, then goes; the row's words show on its band.
  await expect.poll(() => chip.count(), { timeout: 3000 }).toBe(0);
  await expect.poll(() => adding.locator(".dkn-a1").evaluate((el) => getComputedStyle(el).opacity)).toBe("1");
  expect(await adding.evaluate((el) => getComputedStyle(el, "::before").backgroundColor)).not.toBe("rgba(0, 0, 0, 0)");
  await page.evaluate(() => window.qaGo());
  await expect(next.locator("[data-desk-item].dkn-landed", { hasText: "Dark mode for the Desk" })).toHaveCount(1);
  await expect(adding).toHaveCount(0);
  // Reduced motion: no chip, the row's words at once.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await line.fill("Search keeps its place");
  await line.press("Enter");
  const still = next.locator(".dkn-adding", { hasText: "Search keeps its place" });
  await expect(still).toHaveCount(1);
  await expect(page.locator(".dkn-chip")).toHaveCount(0);
  expect(await still.locator(".dkn-a1").evaluate((el) => getComputedStyle(el).opacity)).toBe("1");
  await page.evaluate(() => window.qaGo());
});

test("the gliding chip is moss in light and dark, from the window's own colours (#974)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("desk_add", () => new Promise(() => {}));
  const colours = {};
  for (const c of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: c, reducedMotion: "no-preference" });
    const line = page.locator('.dk-qa [data-qa="line"]');
    await line.fill(`In ${c}`);
    await line.press("Enter");
    const chip = page.locator(".dkn-chip", { hasText: `In ${c}` });
    await expect(chip).toHaveCount(1);
    colours[c] = await chip.evaluate((el) => getComputedStyle(el).backgroundColor);
    await expect(chip).toHaveCount(0, { timeout: 3000 });
  }
  expect(colours.light).not.toBe(colours.dark);
  for (const c of Object.values(colours)) expect(c).not.toBe("rgba(0, 0, 0, 0)");
});

test("⋯ in the head strip with an item open: the open pane closes and the picker shows", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d6"]').click();
  // Drop this item in its page's ⋯ (#1147).
  await openMore(page.locator(".dk-right"));
  await page.locator('.dk-right .dkh-acts .dk-moremenu [data-desk-act="drop"]').click();
  await expect(page.locator(".dk-right .dkh-acts .dk-mi-drop.armed")).toHaveCount(1);
  await deskAllSessions(page);
  await page.locator(".dk-sessions [data-desk-change]").first().click();
  await expect(page.locator(".dk-pick h2")).toHaveText("Who runs this Desk?");
  await expect(page.locator(".dk-right .dkn-sp")).toHaveCount(0);
  await expect(page.locator(".dkn-items [data-desk-item].on")).toHaveCount(0);
  expect(await page.evaluate(() => deskDropArm)).toBe(null);
});

// #1189: the escaped "Let <name> run it" test went with the list of sessions to pick a lead from.

test("⌘N on a project's Desk focuses the quick-add line", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator(".dk-tab.on").click();
  await page.keyboard.press("Meta+n");
  await expect(page.locator('.dk-qa [data-qa="line"]')).toBeFocused();
});

test("the shots: the lead's Desk, Give to…, Change, the picker", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  const dir = process.env.TMPDIR || "/tmp";
  await page.screenshot({ path: `${dir}/cue-desk-lead.png` });
  // Give to… is on the item's page (B2, #666).
  await page.locator('[data-desk-item="d6"]').click();
  await page.locator(".dk-right [data-desk-give]").click();
  await page.screenshot({ path: `${dir}/cue-desk-give.png` });
  await page.locator("body").press("Escape");
  await deskAllSessions(page);
  await page.locator(".dk-sessions [data-desk-change]").first().click();
  await page.screenshot({ path: `${dir}/cue-desk-change.png` });
  await deskPick(page, "website");
  await page.locator(".dk-pick").waitFor();
  await page.screenshot({ path: `${dir}/cue-desk-pick1.png` });
});

test("the lead's own Desk lines are drawn as lines in its chat, code blocks left as they are; Send to… on its reply (#854)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => {
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: [
      "Here's the plan.",
      "",
      "ITEM: bug | Box loses focus | you'll see: typing keeps focus | done when: focus.spec passes",
      "- **ROUTE:** #d7k2 -> web-lead | after: #a1 | why: it knows the box",
      "DONE: #d3",
      "CONTEXT: host-lead -> keep | why: more to come",
      "",
      "```",
      "ITEM: task | an example | done when: never",
      "```",
    ].join("\n") });
    renderMain();
  });
  const reply = page.locator(".dk-chat .cv-agent").last();
  // The Desk's lines leave the chat for Activity (#688, option D): the reply keeps its words and its code block.
  await expect(reply.locator(".dk-ln")).toHaveCount(0);
  await expect(reply.locator(".cv-text")).toContainText("Here's the plan.");
  await expect(reply.locator("pre")).toContainText("ITEM: task | an example");
  await expect(reply).not.toContainText("ROUTE:");
  // Send to… is on the lead's replies as on every chat (#854), on their right-click (#988).
  await expect(reply).toHaveAttribute("data-fwd-msg", /.+/);
  const said = await deskActivityOpen(page);
  // Each line one short quiet line at the left (#157): no rules, no box, no chip.
  const ln = said.locator(".own-lines .dk-ln");
  await expect(ln).toHaveCount(4);
  await expect(ln.nth(0)).toHaveText("Added a bug: Box loses focus");
  await expect(ln.nth(0).locator("svg.dk-kic")).toHaveCount(0);
  await expect(ln.first().locator("..")).toHaveCSS("border-top-width", "0px");
  expect(await said.locator(".own-lines .dk-cl").count()).toBe(0);
  // A hand-off that waits: "#d7k2 waits on #a1", a plain sentence at the left, one line, its why shut; no arrow, no chevron.
  const route = ln.nth(1);
  await expect(route.locator(".mg-lh")).toHaveText("#d7k2 waits on #a1");
  await expect(ln.nth(1)).not.toContainText("→");
  await expect(ln.nth(1)).not.toContainText("⌄");
  // Its kind's sign at its line's left edge (in Activity, #688) (#685, option A of #676), its words right after it.
  const lay = await route.evaluate((el) => { const r = el.getBoundingClientRect(), t = el.querySelector(".mg-lh").getBoundingClientRect(), g = el.querySelector(".dk-sg").getBoundingClientRect(), m = el.closest(".dk-mv-line").getBoundingClientRect(); return { sign: g.left - m.left, left: t.left - g.right, h: r.height }; });
  expect(lay.sign).toBeLessThan(4);
  expect(lay.left).toBeLessThan(12);
  expect(lay.h).toBeLessThan(26); // one line at the chat's size and 1px above and below
  await expect(route.locator(".mg-full")).toHaveCount(0);
  await expect(route.locator(".mg-line")).toHaveAttribute("aria-expanded", "false");
  // A click opens its why under it, the family's .mg-full (no border, #501; no fill, #688: only your messages have a
  // background); it stays open through a redraw, and a click shuts it.
  await route.locator(".mg-line").dispatchEvent("click");
  await expect(route.locator(".mg-full")).toHaveText("Then to web-lead · it knows the box");
  await expect(route.locator(".mg-full")).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(route.locator(".mg-full")).toHaveCSS("border-top-width", "0px");
  await page.evaluate(() => renderMain());
  await expect(said.locator(".dk-ln").nth(1).locator(".mg-full")).toHaveCount(1);
  await said.locator(".dk-ln").nth(1).locator(".mg-line").dispatchEvent("click");
  await expect(said.locator(".mg-full")).toHaveCount(0);
  // Done: "Feature #d3 is done", its number a link; its title on a click, which opens the item.
  await expect(ln.nth(2).locator(".mg-lh")).toHaveText("Feature #d3 is done");
  await expect(ln.nth(2).locator("button.mg-id")).toHaveText("Feature #d3");
  // Its kind's icon before its number, as on every item line (#292).
  await expect(ln.nth(2).locator("button.mg-id svg.dk-kic")).toHaveCount(1);
  await ln.nth(2).locator(".mg-line").dispatchEvent("click");
  await expect(ln.nth(2).locator(".dk-ln-it")).toHaveCount(1);
  await expect(ln.nth(3).locator(".mg-lh")).toHaveText("Kept host-lead's context");
  // The number is a link: it opens its item, not the line's why; Enter on the line opens the why.
  await page.evaluate(() => deskLnOpen.clear());
  await page.evaluate(() => renderMain());
  await said.locator(".dk-ln").nth(1).locator(".mg-line").focus();
  await page.keyboard.press("Enter");
  await expect(said.locator(".dk-ln").nth(1).locator(".mg-full")).toHaveCount(1);
  await said.locator(".dk-ln").nth(2).locator("button.mg-id").click();
  await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", "d3"]);
  await expect(said.locator(".dk-ln").nth(2).locator(".mg-full")).toHaveCount(0);
});

test("the dispatcher chat keeps the plain answer above its routing update", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: "Yes. All approvals should appear under Waiting on you.\n\nROUTE: #d2 -> web-lead | why: warm" }); renderMain(); });
  const reply = page.locator(".dk-chat .cv-agent").last();
  await expect(reply.locator(".cv-text > p:first-child")).toHaveText("Yes. All approvals should appear under Waiting on you.");
  // Its routing line is in Activity (#688, option D), newest first.
  await expect(reply.locator(".dk-ln")).toHaveCount(0);
  const l = (await deskActivityOpen(page)).locator(".dk-ln").first();
  await expect(l.locator(".mg-lh")).toHaveText(/^Gave \w+ #d2 to web-lead$/);
  await expect(l.locator(".mg-who")).toHaveText("web-lead");
});

test("a hand-off to a new session names that session once Cue has started it, and #new is the item just above", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const say = (text) => page.evaluate((t) => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: t }); renderMain(); }, text);
  // Its lines are in Activity (#688, option D), one reply's lines in their own order.
  const last = page.locator(".dk-moves");
  const open = () => page.evaluate(() => deskOpenActivity());
  await say(["ITEM: bug | \"Looks right\" is too loud | done when: it's quiet", "ROUTE: #new -> new | why: no one has the header"].join("\n"));
  await open();
  await expect(last.locator(".dk-ln").nth(1).locator(".mg-lh")).toHaveText("Gave the new item to a new session");
  // Cue makes the item and starts a session for it: the card says both.
  await page.evaluate(() => {
    const d = state.desk.projects.find((p) => p.project === "cue");
    d.items.push({ id: "q9", project: "cue", kind: "bug", title: "\"Looks right\" is too loud", state: "working", created: Date.now(), updated: Date.now(), holder: { kind: "session", sid: "s-new", name: "cue-117" } });
    renderMain();
  });
  await expect(last.locator(".dk-ln").nth(1).locator(".mg-lh")).toHaveText("Gave Bug #q9 to cue-117");
  await expect(last.locator(".dk-ln").nth(0).locator(".mg-lh")).toHaveText("Added Bug #q9: \"Looks right\" is too loud");
  // A named session stays as the lead named it.
  await say("ROUTE: #q9 -> web-lead | why: warm");
  await expect(last.locator(".dk-ln").first().locator(".mg-who")).toHaveText("web-lead");
});

test("the lead's words say the number of each item it files, where it wrote #new (#934)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const say = (text) => page.evaluate((t) => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: t }); renderMain(); }, text);
  const words = page.locator(".dk-chat .cv-agent").last().locator(".cv-text");
  await say(["Filed it as Bug #new; the footer one is #new too.", "", "ITEM: bug | Header jumps | done when: it stays put", "ROUTE: #new -> new | why: no one has it",
    "ITEM: task | Footer gap | done when: none", "Then #new waits on nothing."].join("\n"));
  // Not numbered yet: as the lead wrote it.
  await expect(words).toContainText("Filed it as Bug #new");
  await page.evaluate(() => {
    const d = state.desk.projects.find((p) => p.project === "cue");
    d.items.push({ id: "q7", project: "cue", kind: "bug", title: "Header jumps", state: "working", created: Date.now(), updated: Date.now() });
    d.items.push({ id: "q8", project: "cue", kind: "task", title: "Footer gap", state: "todo", created: Date.now(), updated: Date.now() });
    renderMain();
  });
  // Words above the ITEM lines are each item in turn (#1842); words under an ITEM line are that one.
  await expect(words).toContainText("Filed it as Bug #q7; the footer one is #q8 too.");
  await expect(words).toContainText("Then #q8 waits on nothing.");
  await expect(words).not.toContainText("#new");
  await expect(words.locator("a.dk-ref").first()).toHaveText("Bug #q7");
  // Its ROUTE line is that item too.
  const l = (await deskActivityOpen(page)).locator(".dk-ln");
  await expect(l.filter({ hasText: "Gave" }).first().locator(".mg-lh")).toHaveText("Gave Bug #q7 to a new session");
});

test("a Short + full reply that files items says their numbers in its short lines and its Full reply too (#1842)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const msg = page.locator(".dk-chat .cv-agent").last();
  await page.evaluate(() => {
    const d = state.desk.projects.find((p) => p.project === "cue");
    d.items.push({ id: "q7", project: "cue", kind: "bug", title: "Header jumps", state: "working", created: Date.now(), updated: Date.now() });
    d.items.push({ id: "q8", project: "cue", kind: "task", title: "Footer gap", state: "todo", created: Date.now(), updated: Date.now() });
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: [
      "Filed Task #new for the footer and Bug #new for the header.", "Both go to new sessions.", "", "<!-- full reply -->", "",
      "What each is:", "", "ITEM: bug | Header jumps | done when: it stays put", "Bug #new moves when you scroll.", "",
      "ITEM: task | Footer gap | done when: none", "Then #new closes the gap, and Bug #new stays as it is."].join("\n") });
    renderMain();
  });
  // The short lines, above the fold, have no ITEM line of their own: each "Kind #new" is the item of that kind.
  await expect(msg.locator(".cv-text").first()).toContainText("Filed Task #q8 for the footer and Bug #q7 for the header.");
  await msg.locator(".rf-btn").click();
  const full = msg.locator(".rf-full");
  await expect(full).toContainText("Bug #q7 moves when you scroll.");
  await expect(full).toContainText("Then #q8 closes the gap, and Bug #q7 stays as it is.");
  await expect(msg).not.toContainText("#new");
});

test("a reply of only routing lines is short lines at the left: TITLE and ROUTE, its title and why on a click (#157)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: "TITLE: #d2 | A longer title the lead gave it, long enough that it would wrap on a narrow chat\nROUTE: #d2 -> web-lead | kind: feature | after: #d3 | why: free and warm, and it knows the header code from the last change" }); renderMain(); });
  // The reply leaves the chat whole for Activity (#688, option D), its two lines in their own order.
  await expect(page.locator(".dk-chat")).not.toContainText("TITLE:");
  await expect(page.locator(".dk-chat .dk-ln")).toHaveCount(0);
  const last = await deskActivityOpen(page), ln = last.locator(".dk-mv-ln .dk-ln");
  await expect(ln).toHaveCount(2);
  await expect(ln.nth(0).locator(".mg-lh")).toHaveText(/^Renamed \w+ #d2$/);
  await expect(ln.nth(1).locator(".mg-lh")).toHaveText(/^\w+ #d2 waits on #d3$/);
  // Each its own Activity row, one right after the other (#688; tight in a chat's block until then, #157).
  await expect(last.locator(".dk-mv-ln").nth(0).locator(".dk-ln")).toHaveCount(1);
  await expect(last.locator(".dk-mv-ln").nth(1).locator(".dk-ln")).toHaveCount(1);
  const [a, b] = [await ln.nth(0).boundingBox(), await ln.nth(1).boundingBox()];
  // Their rows' spacing (desk-page.css .dk-mv: 7px padding above and below, a 1px rule between): 15px from one line's
  // foot to the next line's top.
  expect(Math.abs(b.y - (a.y + a.height) - 15)).toBeLessThanOrEqual(2);
  // One body line at the chat's size (a 22px line, #703) and the row's 1px above and below; two lines would be 46px.
  expect(a.height).toBeLessThan(28);
  // In the words, only the item numbers carry an icon, their kind's (#292); each line's sign sits before them (#685).
  await expect(last.locator(".dk-ln .mg-line svg")).toHaveCount(2);
  await expect(last.locator(".dk-ln > .dk-sg")).toHaveCount(2);
  await expect(last.locator(".dk-ln button.mg-id > svg.dk-kic")).toHaveCount(2);
  await expect(last).not.toContainText("TITLE:");
  for (const l of await ln.all()) expect(await l.evaluate((el) => el.getBoundingClientRect().height)).toBeLessThan(28);
  await ln.nth(1).locator(".mg-line").dispatchEvent("click");
  await expect(ln.nth(1).locator(".mg-full")).toContainText("free and warm");
  await expect(ln.nth(1).locator(".mg-full .dk-ln-it")).toHaveCount(1);
  await ln.nth(0).locator(".mg-line").dispatchEvent("click");
  await expect(ln.nth(0).locator(".mg-full")).toHaveText("A longer title the lead gave it, long enough that it would wrap on a narrow chat");
  const dir = process.env.SHOT_DIR || process.env.TMPDIR || "/tmp";
  await expect(() => last.screenshot({ path: `${dir}/cue-desk-lead-lines-light.png`, timeout: 1000 })).toPass(); // (a steps load can redraw the row mid-shot)
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(ln.nth(1).locator("button.mg-id").first()).not.toHaveCSS("color", "rgb(0, 0, 0)");
  await expect(() => last.screenshot({ path: `${dir}/cue-desk-lead-lines-dark.png`, timeout: 1000 })).toPass(); // (a steps load can redraw the row mid-shot)
  // Its title opens the item.
  await ln.nth(1).locator(".dk-ln-it").click();
  await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", "d2"]);
});

test("a reply with little to read has no Listen or Read: a lone ROUTE line, a short answer; a long one (#988: a list, a heading or over 30 words) has both", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const say = (text) => page.evaluate((t) => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: t }); renderMain(); }, text);
  const last = page.locator(".dk-chat .cv-agent").last();
  await say("ROUTE: #d2 -> web-lead | why: it's free and warm, and the owner wants mocks first. Make 2-3 quick mocks on the Desk picks canvas of how Looks right could show less: a quiet tick that turns into Looks right on hover, one \"Check 3\" button, and so on. Post the link here.");
  // The lone line leaves the chat for Activity (#688, option D; #789): nothing of it stays, so no Listen or Read on it.
  await expect(page.locator(".dk-chat .dk-ln")).toHaveCount(0);
  await expect(page.locator(".dk-chat")).not.toContainText("quick mocks");
  const moves = await deskActivityOpen(page), row = moves.locator(".dk-mv-ln").first();
  await expect(row.locator(".dk-ln")).toHaveCount(1);
  // No box around it; its why shut until you click.
  await expect(row.locator(".own-lines")).toHaveCSS("border-top-width", "0px");
  await expect(row.locator(".mg-full")).toHaveCount(0);
  await expect(row.locator("[data-listen], [data-read]")).toHaveCount(0);
  await page.evaluate(() => { deskTab = "lead"; renderMain(); });
  await say("Sent it to web-lead.");
  await expect(last.locator("[data-listen]")).toHaveCount(0);
  // 30 words are still a short answer (#988, #1353)…
  await say("Sent it to web-lead, who has the header code warm from the last change; it can start right away and should be done within the hour, then you check it.");
  await expect(last.locator("[data-listen]")).toHaveCount(0);
  await expect(last.locator(".cv-acts")).toHaveCount(0);
  // …one more word makes it long.
  await say("Sent it to web-lead, who has the header code warm from the last change; it can start right away and should be done within the hour, then you check it, please.");
  await expect(last.locator("[data-listen]")).toHaveCount(1);
  await expect(last.locator("[data-read]")).toHaveCount(1);
  await say("Sent it to web-lead. What it will do:\n\n- make the quick mocks on the Desk picks canvas\n- post the link here\n- wait for your pick");
  await expect(last.locator("[data-listen]")).toHaveCount(1);
  await expect(last.locator("[data-read]")).toHaveCount(1);
});

test("Cue's New item note shows as a small card an item, without its words for the lead", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => {
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "you", text: '<desk project="cue">\n3 open\n</desk>\n\n' + [
      "New item #d2 (feature): Quick phrases | you'll see: they sit by Send | done when: compose.spec passes | from web-lead",
      "New item #d9: Something new",
      "Route each now: ROUTE it to a session, or -> new. Say what one without a kind is in its ROUTE line: | kind: bug, feature or task.",
    ].join("\n") });
    renderMain();
  });
  // Cue's words for the lead never show; the card itself is in Activity (#688, option D).
  await expect(page.locator(".dk-chat")).not.toContainText("Route each now");
  await expect(page.locator('.dk-chat [data-mg="new"]')).toHaveCount(0);
  // One card for them (#501): New items and its age in the head, a line an item.
  const news = (await deskActivityOpen(page)).locator('[data-mg="new"]').first();
  await expect(news.locator(".mg-tag")).toHaveText("New items");
  await expect(news.locator(".mg-h .mg-age")).toHaveText(/^\d+s$/);
  const cards = news.locator(".dk-ni");
  await expect(cards).toHaveCount(2);
  // Its kind, number and title on one line.
  await expect(cards.nth(0).locator(".mg-id")).toHaveText("Feature #d2");
  // The Desk's title for it now leads; the words it came with sit under it, lighter.
  await expect(cards.nth(0).locator(".dk-ni-t")).toHaveText("Quick phrases at the right of Send");
  await expect(cards.nth(0).locator(".dk-ni-w")).toHaveText("Quick phrases");
  // What you'll see, not its done when: that's the session's check (#382).
  await expect(cards.nth(0).locator(".dk-ni-s")).toHaveText("you'll see they sit by Send · from web-lead");
  await expect(cards.nth(0).locator("svg.dk-kic")).toHaveCount(1);
  // Said without a kind, but the Desk has it as a bug by now: the card shows what it is now.
  await expect(cards.nth(1).locator(".mg-id")).toHaveText("Bug #d9");
  // No "New item" line, and nothing under a title with no more to say.
  await expect(cards.nth(1).locator(".dk-ni-s")).toHaveCount(0);
  for (const c of await cards.all()) await expect(c).not.toContainText("New item");
  await expect(news).not.toContainText("Route each now");
  await cards.nth(0).click();
  await itemShown(page, "d2");
});

test("Cue's word on a stopped item is a card from Cue in Activity, not in the chat, not a message from You; its words for the lead stay hidden (#244, #789)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // As desk/hub/stall/stall.rs stop_words and desk/hub/lead/run.rs start_failed say them.
  await page.evaluate(() => {
    const t = Date.now(), lead = sessionOf("lead");
    lead.thread.push({ at_ms: t, role: "you", text: "#d2 (Quick phrases) stopped, not committed: desk-ui ended its turn on it with no DONE, and its work isn't committed (ui/desk.js, ui/styles/desk.css), so it isn't in the user's app. Its last line: The row keeps its seat; tests next.\nSettle it: ROUTE #d2 to desk-ui again with what's left as the why (Cue commits its work when it says DONE: #d2), or route it on; only if the user must decide, ASK: #d2 | <question> | choices: … Until then it isn't shown as waiting on the user." });
    lead.thread.push({ at_ms: t, role: "you", text: "#d9 (Something new) stopped: web-lead ended its turn on it with no DONE and no question for the user. Its last line: Checking the box next.\nSettle it: ROUTE #d9 to web-lead again with what to do next as the why, or route it on; only if the user must decide, ASK: #d9 | <question> | choices: … Until then it isn't shown as waiting on the user." });
    lead.thread.push({ at_ms: t, role: "you", text: "Cue couldn't start a new session for #d9 (Something new): no folder for cue. It's still new; ROUTE it to a session, or to new to try again." });
    renderMain();
  });
  // Not in the lead's chat (#789): Cue's notes are in Activity.
  const chat = page.locator(".dk-chat");
  await expect(chat.locator('[data-mg="stop"]')).toHaveCount(0);
  await expect(chat).not.toContainText("ended its turn");
  // Cards from Cue in the message family (#501): what happened as the tag, the item as the id, its title, one plain line.
  await page.evaluate(() => deskOpenActivity());
  const act = page.locator(".dk-moves"), cards = act.locator('[data-mg="stop"]');
  await expect(cards).toHaveCount(3);
  await expect(cards.nth(0).locator(".mg-who")).toHaveText(["Cue", "desk-ui"]);
  await expect(cards.nth(0).locator(".mg-tag")).toHaveText("Stopped, not committed");
  await expect(cards.nth(0).locator(".mg-h .mg-id")).toHaveText("Feature #d2");
  await expect(cards.nth(0).locator(".mg-t").first()).toHaveText("Quick phrases at the right of Send");
  await expect(cards.nth(0).locator(".dk-mq")).toHaveText("desk-ui ended its turn with no DONE, and its work isn't in your app yet.");
  await expect(cards.nth(0).locator(".mg-full")).toHaveText("Its last line: The row keeps its seat; tests next.");
  await expect(cards.nth(0).locator(".mg-f .mg-btn")).toHaveText("Open #d2");
  // The files folded: a count, the paths only once opened.
  const fold = cards.nth(0).locator(".dk-mfiles");
  await expect(fold.locator("summary")).toHaveText("2 files not committed");
  await expect(fold.locator(".dk-mfl")).toBeHidden();
  await fold.locator("summary").click();
  await expect(fold.locator(".dk-mfl")).toHaveText("ui/desk.jsui/styles/desk.css");
  await expect(cards.nth(1).locator(".mg-tag")).toHaveText("Stopped");
  await expect(cards.nth(1).locator(".dk-mq")).toHaveText("web-lead ended its turn with no DONE and no question for you.");
  await expect(cards.nth(1).locator(".dk-mfiles")).toHaveCount(0);
  await expect(cards.nth(2).locator(".mg-tag")).toHaveText("Couldn't start");
  await expect(cards.nth(2).locator(".dk-mq")).toHaveText("Cue couldn't start a session for it: no folder for cue.");
  // Not from You, and none of Cue's words for the lead.
  await expect(act).not.toContainText("Settle it");
  await expect(act).not.toContainText("ROUTE it to a session");
  await expect(act.locator('[data-mg="stop"] [title]')).toHaveCount(0);
  if (process.env.SHOT_DIR) await act.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-stop-card.png` });
  await cards.nth(1).locator(".mg-h .mg-id").click();
  await itemShown(page, "d9");
});

test("a session's TO LEAD: words are Activity's card from that session about its item, never the lead's chat; Cue's NOTE hint stays hidden (#474, #1199)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // As desk/hub/turn/heard.rs to_lead_said says them.
  await page.evaluate(() => {
    const t = Date.now(), lead = sessionOf("lead");
    lead.thread.push({ at_ms: t, role: "you", text: "From desk-ui on #d2 (Quick phrases):\nShould the row wrap on narrow windows?\nAnswer it with NOTE: #d2 | <your words>." });
    lead.thread.push({ at_ms: t, role: "you", text: "From web-lead:\nI'm free for more work.\nIt holds no item here, so a NOTE can't reach it." });
    renderMain();
  });
  // Cue's NOTE hints never show; neither do the sessions' words in the lead's chat (#1199): a card each in Activity.
  const chat = page.locator(".dk-chat");
  for (const w of ["Answer it with NOTE", "a NOTE can't reach it", "Should the row wrap", "I'm free for more work."]) await expect(chat).not.toContainText(w);
  await expect(chat.locator('.dk-band[data-to-lead="got"]')).toHaveCount(0);
  const moves = await deskActivityOpen(page);
  await expect(moves.locator('[data-mg="from"]')).toHaveCount(2);
  await expect(moves).not.toContainText("Answer it with NOTE");
});

test("a new item with a picture, no kind, and Cue's SPLIT words before its Route words: a card with a thumbnail; no path, no words for the lead (#147)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  const pic = "/site/shots/board.png";   // a picture in the repo: tests/ui/shots is git-ignored, so a clean copy has none
  await page.evaluate((pic) => {
    // Into the Desk's own items (deskOf gives a copy).
    state.desk.projects.find((x) => x.project === "cue").items.push({ id: "p1", project: "cue", kind: "", title: "The rail's dot is off by a pixel", state: "new", created: Date.now(), updated: Date.now(), holder: null, from: "you", images: [pic] });
    // As desk/mod.rs new_items_words says it: the SPLIT words on the Route line, and the kind words after it.
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "you", text: '<desk project="cue">\n4 open\n</desk>\n\n' + [
      `New item #p1: The rail's dot is off by a pixel | you'll see: it sits centred | pictures: \`${pic}\``,
      "If one of yours holds two separate problems, SPLIT it first (Cue tells you the new numbers); if its title isn't short and plain, TITLE it. Route it now: ROUTE it to a session, or -> new. Say what one without a kind is in its ROUTE line: | kind: bug, feature or task.",
    ].join("\n") });
    renderMain();
  }, pic);
  // Cue's words for the lead never show; the card is in Activity (#688, option D).
  const chat = page.locator(".dk-chat");
  for (const t of [pic, "pictures:", "SPLIT", "Route it now", "Say what one without a kind", "1 picture"]) await expect(chat).not.toContainText(t);
  await expect(chat.locator('[data-mg="new"]')).toHaveCount(0);
  const moves = await deskActivityOpen(page);
  const news = moves.locator('[data-mg="new"]'), card = news.locator(".dk-ni");
  await expect(card).toHaveCount(1);
  // No kind yet: no kind icon (as on its row), just its number.
  await expect(card.locator("svg.dk-kic")).toHaveCount(0);
  await expect(card.locator(".mg-id")).toHaveText("#p1");
  await expect(card.locator(".dk-ni-t")).toHaveText("The rail's dot is off by a pixel");
  // No "New item" line (#203): just what you'll see, quiet, under the title.
  await expect(card.locator(".dk-ni-s")).toHaveText("you'll see it sits centred");
  await expect(card).not.toContainText("New item");
  // As wide as what it says (#167); it sits in its Activity line now, not at the chat's right (#688).
  const cb = await news.boundingBox();
  expect(cb.width).toBeLessThan(360);
  if (process.env.SHOT_DIR) await moves.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-new-card.png` });
  // Its picture as a small thumbnail under the text (#203), rounded, with a line round it; loaded, not a path.
  const img = card.locator(".thumb img");
  await expect(img).toHaveCount(1);
  await expect(img).toHaveAttribute("src", pic);
  await expect.poll(() => img.evaluate((el) => el.complete && el.naturalWidth)).toBeGreaterThan(0);
  const box = await card.locator(".thumb").boundingBox();
  expect(Math.round(box.height)).toBe(40);
  expect(box.y).toBeGreaterThan((await card.locator(".dk-ni-s").boundingBox()).y);
  await expect(card.locator(".thumb")).toHaveCSS("border-top-width", "1px");
  await expect(card.locator(".thumb")).toHaveCSS("border-top-left-radius", "6px");
  // Nothing of the raw message: no path, no words for the lead, no "picture" count.
  for (const t of [pic, "pictures:", "SPLIT", "Route it now", "Say what one without a kind", "1 picture"]) await expect(news).not.toContainText(t);
  await page.screenshot({ path: `${process.env.SHOT_DIR || process.env.TMPDIR || "/tmp"}/cue-desk-new-item-light.png` });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: `${process.env.SHOT_DIR || process.env.TMPDIR || "/tmp"}/cue-desk-new-item-dark.png` });
  // A click on the card opens the item.
  await card.locator(".dk-ni-s").click();
  await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", "p1"]);
  await itemShown(page, "p1");
  // By keyboard too: Tab reaches it (a ring shows), and Enter or Space opens it.
  for (const key of ["Enter", " "]) {
    await page.evaluate(() => deskShow(null));
    await page.keyboard.press("Shift");   // the keyboard in use, as after a Tab: focus shows its ring
    await card.focus();
    await expect(card).toHaveCSS("outline-style", "solid");
    await page.keyboard.press(key === " " ? "Space" : key);
    await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", "p1"]);
  }
});

test("a new item the lead gave a short title: its number on one line, the short title under it, your words lighter below, no narrow column (#203)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  const words = "The new-item card in the Dispatcher chat wraps its long text into a thin column right beside the icon, and its label takes a line of its own, which wastes room and is hard to read";
  await page.evaluate((words) => {
    state.desk.projects.find((x) => x.project === "cue").items.push({ id: "t9", project: "cue", kind: "feature", title: "A tidy new-item card", words, state: "new", created: Date.now(), updated: Date.now(), holder: null, from: "you" });
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "you", text: '<desk project="cue">\n4 open\n</desk>\n\n' + [
      `New item #t9 (feature): ${words} | done when: one compact card`,
      "Route it now: ROUTE it to a session, or -> new.",
    ].join("\n") });
    renderMain();
  }, words);
  // The card is in Activity (#688, option D).
  await expect(page.locator('.dk-chat .dk-ni[data-desk-chk-item="t9"]')).toHaveCount(0);
  const moves = await deskActivityOpen(page), card = moves.locator('.dk-ni[data-desk-chk-item="t9"]');
  await expect(card.locator(".mg-line .mg-id")).toHaveText("Feature #t9");
  await expect(card.locator(".mg-line svg.dk-kic")).toHaveCount(1);
  await expect(card.locator(".dk-ni-t")).toHaveText("A tidy new-item card");
  await expect(card.locator(".dk-ni-w")).toHaveText(words);
  await expect(card).not.toContainText("New item");
  // The words sit under the item's line, as wide as the card, not in a column beside the icon.
  const cb = await card.boundingBox(), w = await card.locator(".dk-ni-w").boundingBox(), l1 = await card.locator(".mg-line").boundingBox();
  expect(w.y).toBeGreaterThanOrEqual(l1.y + l1.height - 1);
  expect(w.width).toBeGreaterThan(cb.width - 30);
  // Your words lighter than the title.
  const col = (loc) => loc.evaluate((el) => getComputedStyle(el).color);
  expect(await col(card.locator(".dk-ni-w"))).not.toBe(await col(card.locator(".dk-ni-t")));
  for (const c of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: c });
    if (process.env.SHOT_DIR) await moves.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-new-card-203-${c}.png` });
  }
});

test("Cue's new-item note waiting to go to the lead: the same card as once it's sent, only the line under it says so (#370)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  const note = (id, t) => '<desk project="cue">\n4 open\n</desk>\n\n' + [`New item #${id} (feature): ${t} | done when: it works`, "Route it now: ROUTE it to a session, or -> new."].join("\n");
  await page.evaluate((args) => {
    const [a, b] = args;
    const d = state.desk.projects.find((x) => x.project === "cue");
    for (const [id, title] of [["h1", "One Away switch"], ["h2", "Another switch"], ["h3", "A third switch"]]) d.items.push({ id, project: "cue", kind: "feature", title, state: "new", created: Date.now(), updated: Date.now(), holder: null, from: "you" });
    const lead = sessionOf("lead");
    lead.thread.push({ at_ms: Date.now() - 5000, role: "you", text: a });
    lead.state = "working";
    lead.held = { role: "you", text: b, at_ms: Date.now(), images: [] };
    renderMain();
  }, [note("h1", "One Away switch"), note("h2", "Another switch")]);
  const chat = page.locator(".dk-chat");
  // Once sent, it's in Activity (#688, option D); waiting, it's at the chat's foot.
  const sent = page.locator('.dk-moves .dk-ni[data-desk-chk-item="h1"]'), held = chat.locator('.cv-later .dk-ni[data-desk-chk-item="h2"]');
  await expect(chat.locator('.dk-ni[data-desk-chk-item="h1"]')).toHaveCount(0);
  await expect(held).toHaveCount(1);
  await expect(chat.locator(".cv-you.held")).toHaveCount(0);
  await expect(chat.locator('.cv-later > .mg-f')).toContainText("Not sent yet · Cue sends it when its turn ends");
  await expect(chat).not.toContainText("Route it now");
  // The same look; where it sits differs, the sent one in its Activity line (#688), so no right edge to match.
  const look = (l) => l.evaluate((el) => { const c = getComputedStyle(el); return [el.className, c.backgroundColor, c.borderTopColor, c.boxShadow]; });
  const toLead = () => page.evaluate(() => { deskTab = "lead"; renderMain(); });
  const heldLook = await look(held);
  await deskActivityOpen(page);
  const sentLook = await look(sent);
  expect(heldLook, "waiting looks like sent").toEqual(sentLook);
  await toLead();
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-held-note.png`, animations: "disabled" });
  // Queued in the agent: the same.
  await page.evaluate((c) => { const lead = sessionOf("lead"); delete lead.held; lead.queued = { role: "you", text: c, at_ms: Date.now(), images: [] }; renderMain(); }, note("h3", "A third switch"));
  const queued = chat.locator('.cv-later .dk-ni[data-desk-chk-item="h3"]');
  await expect(queued).toHaveCount(1);
  await expect(chat.locator('.cv-later > .mg-f')).toContainText("Queued");
  expect(await look(queued)).toEqual(sentLook);
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-queued-note.png`, animations: "disabled" });
});

test("Desk handoff shows only the routing note in Desk and session chat", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const note = "Successor now runs Feature A's Desk. Please route Fix the header.";
  await page.evaluate((note) => {
    const s = sessionOf("lead");
    s.harness = "codex";
    const at_ms = Date.now();
    const context = "Desk lead: successor\nNeeds routing: #193\nOther session (sid:abcdef, 142k)";
    s.thread.push({ role: "you", at_ms, text: `<desk project="cue">\n${context}\n</desk>\n\nEarlier handoff` });
    s.thread.push({ role: "you", at_ms: at_ms + 1, text: `<desk id="feature-a" name="Feature A" project="cue">\n${context}\n</desk>\n\n${note}` });
    renderMain();
  }, note);
  const chat = page.locator(".dk-chat");
  // The new lead's hello is Cue's (#816): in Activity, not your bubble in the chat.
  await expect(chat.locator(".cv-you-text", { hasText: "now runs Feature A's Desk" })).toHaveCount(0);
  await expect(chat).toContainText("Earlier handoff");
  await expect(chat).not.toContainText(/<desk|#193|abcdef|142k/);
  // ↑ brings back only what you typed (#1453): your earlier message, never the new lead's hello, which is Cue's.
  const deskComposer = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await deskComposer.press("ArrowUp");
  await expect(deskComposer).toHaveValue("Earlier handoff");
  await page.evaluate(() => openSession("lead"));
  const sessionChat = page.locator("[data-chat]");
  await expect(sessionChat.locator(".cv-you-text", { hasText: "now runs Feature A's Desk" })).toHaveCount(0);
  // On the Board too, Cue's messages leave the chat for the Activity tab beside it since #872 (4a46bf0b98).
  await expect(sessionChat.locator(".cue-msg", { hasText: "now runs Feature A's Desk" })).toHaveCount(0);
  await expect(sessionChat).toContainText("Earlier handoff");
  await expect(sessionChat).not.toContainText(/<desk|#193|abcdef|142k/);
  const sessionComposer = page.locator('textarea[data-text="s:lead"]');
  await sessionComposer.press("ArrowUp");
  await expect(sessionComposer).toHaveValue("Earlier handoff");
  await page.locator('[data-bg-tab="activity"][data-sid="lead"]').click();
  await expect(page.locator(".bg-acts")).toContainText("now runs Feature A's Desk");
});

test("Cue's note on a lead's DONE it couldn't act on shows as one card from Cue, a line an item, without its words for the lead", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => {
    sessionOf("lead").thread.push({ at_ms: Date.now(), role: "you", text: '<desk project="cue">\n3 open\n</desk>\n\n' + [
      "#d2 not closed: it waits on your check",
      "#zz9 not closed: this Desk has no item #zz9",
      "Only the person closes an item that waits on their check (Looks right). Don't say DONE for these again.",
    ].join("\n") });
    renderMain();
  });
  // Cue's words for the lead never show; the card is in Activity (#688, option D).
  await expect(page.locator(".dk-chat")).not.toContainText("Don't say DONE");
  await expect(page.locator('.dk-chat [data-mg="done"]')).toHaveCount(0);
  const notes = (await deskActivityOpen(page)).locator('[data-mg="done"]').first();
  await expect(notes.locator(".mg-h")).toHaveText(/^Cue\s*Not closed\s*\d+s$/);
  await expect(notes.locator(".mg-line")).toHaveCount(2);
  await expect(notes.locator(".mg-line").nth(0)).toHaveText("Feature #d2 Quick phrases at the right of Send · it waits on your check");
  await expect(notes.locator(".mg-line").nth(1)).toHaveText("#zz9 · this Desk has no item #zz9");
  await expect(notes).not.toContainText("Don't say DONE");
  await notes.locator('[data-desk-chk-item="d2"]').click();
  await itemShown(page, "d2");
});

test("an item's pane: its words select and copy, its buttons don't", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const sel = (loc) => loc.evaluate((el) => getComputedStyle(el).webkitUserSelect || getComputedStyle(el).userSelect);
  // An item its session has: the line over its chat (desk/c.js deskCSessChat).
  await page.locator('[data-desk-item="d2"]').click();
  // The quiet line under the Desk's one header since #865 (a1c241a979).
  expect(await sel(page.locator('.dk-right .dkn-sp[data-desk-page="session"] .dkh-m'))).toBe("text");
  // One no session has yet: its own page, title and where it stands.
  await page.locator('[data-desk-item="d6"]').click();
  const pane = page.locator('.dk-right .dkn-sp[data-desk-page="item"]');
  expect(await sel(pane.locator("h1"))).toBe("text");
  expect(await sel(pane.locator(".dkh-m"))).toBe("text");
  expect(await sel(pane.locator("button").first())).toBe("none");
  const h1 = pane.locator("h1"), box = await h1.boundingBox();
  // Along its first line: with its number in front, the title can wrap (#134).
  await page.mouse.move(box.x + 2, box.y + 14);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 2, box.y + 14, { steps: 5 });
  await page.mouse.up();
  expect((await page.evaluate(() => String(getSelection()))).length).toBeGreaterThan(3);
});

test("an interrupted assignment needs resume while a dependency stays queued", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').click();
  // Its session's chat, with the item's bar over it (desk/c.js).
  const pane = page.locator(".dk-right");
  await itemShown(page, "d5");
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveCount(0);
  await cue.change((st) => {
    st.sessions.find((s) => s.session_id === "host").state = "stopped";
    const items = st.desk.projects.find((d) => d.project === "cue").items;
    items.find((i) => i.id === "d5").state = "needs_resume";
    items.find((i) => i.id === "d4").after = "d5";
  });
  const rows = page.locator(".dkn-items");
  await backToLead(page);
  // Under PAUSED (#1586: Resume picks it up), right after what's at work, saying so; what waits after it says so too.
  expect(await groupOf(page, "d5")).toBe("PAUSED");
  await expect(fullOf(page, "d5")).toHaveText("Stopped before it was done");
  const o = await listOrder(page);
  expect(o.slice(o.indexOf("# WORKING"), o.indexOf("# WORKING") + 4)).toEqual(["# WORKING", "d3", "# PAUSED", "d5"]);
  await expect(statusOf(page, "d4")).toHaveText("After #d5");
  await rows.locator('[data-desk-item="d5"]').click();
  await openMore(pane);
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveText("Resume");
  await pane.locator('[data-desk-act="start_now"]').click();
  await cue.called("desk_item_act", { id: "d5", act: "start_now" });
  // A crew member's item: Resume only when that teammate isn't at work.
  await backToLead(page);
  await page.locator('[data-desk-item="d3"]').click();
  await itemShown(page, "d3");
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveCount(0);
  // At work, its ⋯ holds Pause since #982 (26621eef1a), and still no Resume.
  await openMore(pane);
  await expect(pane.locator('[data-desk-act="pause"]')).toHaveText("Pause");
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveCount(0);
  await cue.change((st) => {
    st.sessions.find((s) => s.session_id === "lead").team.find((m) => m.agent_id === "id-search").state = "done";
    st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d3").state = "needs_resume";
  });
  await openMore(pane);
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveText("Resume");
});

test("an item the lead paused shows as paused and keeps its holder (#365)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    st.sessions.find((s) => s.session_id === "host").state = "waiting";
    const d5 = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5");
    d5.state = "paused";
    d5.paused = [Math.floor(Date.now() / 1000), "#9 is urgent"];
  });
  const rows = page.locator(".dkn-items");
  // Under PAUSED (its own group, apart from Working, since #969, 27a69be2b5), saying who paused it.
  expect(await groupOf(page, "d5")).toBe("PAUSED");
  await expect(fullOf(page, "d5")).toHaveText("Paused by the Desk lead");
  await rows.locator('[data-desk-item="d5"]').click();
  const pane = page.locator(".dk-right");
  await itemShown(page, "d5");
  await expect(pane.locator('[data-desk-act="start_now"]')).toHaveCount(0);
  await backToLead(page);
  // The lead's chat has no panel (692dc421), so no "1 item is paused." summary there; its row says it (above).
  await expect(page.locator('.dkn-items .dkn-row.on[data-desk-item="d5"]')).toHaveCount(0);
});

test("a parked item sits in its own quiet group with a Start button; queued rows have Park (#385, #391)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const it = d.items.find((i) => i.state === "new" || i.state === "queued") || d.items[0];
    Object.assign(it, { id: "h1", state: "held", holder: null, after: null, held: [Math.floor(Date.now() / 1000), "You", ""] });
    d.items.push({ id: "q7", project: "cue", kind: "task", title: "Tidy the footer", state: "queued", created: Date.now() / 1000, updated: Date.now() / 1000, holder: null, from: "you" });
  });
  const rows = page.locator(".dkn-items");
  // Parked rows have their own section under UP NEXT (147f6e329e), folded while Up next is open, their status saying
  // how they start; no Start or Park on a row: they're on the item's page.
  expect(await groupOf(page, "h1")).toBe("PARKED");
  expect(await groupOf(page, "q7")).toBe("UP NEXT");
  const o = await listOrder(page);
  expect(o.indexOf("h1")).toBeGreaterThan(o.indexOf("q7"));
  await expect(rows.locator(".dkn-dh", { hasText: "PARKED" })).toHaveCount(1);
  await expect(rows.locator(".dkn-gh, .dkn-dh", { hasText: /On hold/ })).toHaveCount(0);
  await rows.locator('[data-desk-c-fold="parked"]').click();
  await expect(rows.locator('[data-desk-item="h1"]')).toBeVisible();
  // Parked's heading says how they start (#1760: not again on each row).
  await expect(rows.locator('[data-dkn-drawer="parked"] .dkn-dh')).toContainText("press Start to begin one");
  await expect.poll(() => lineOf(page, "h1")).toBe("");
  await expect(rows.locator('[data-desk-act="start_now"], [data-desk-act="park"]')).toHaveCount(0);
  await rows.locator('[data-desk-item="h1"]').click();
  const pane = page.locator('.dk-right .dkn-sp[data-desk-page="item"]');
  await expect(pane.locator(".dkh-m")).toHaveText("Parked: starts when you press Start");   // the header's quiet line since #865 (a1c241a979)
  // Start out as its main button, Drop this item in its ⋯ (#847).
  await expect(pane.locator('.dkh-acts .btn.primary[data-desk-act="start_now"]')).toHaveText("Start");
  await openMore(pane);
  await expect(pane.locator('.dk-moremenu [role="menuitem"]')).toHaveText(["Drop this item"]);
  await expect(pane.locator('[data-desk-act="park"]')).toHaveCount(0);
  // A queued item's page has Park too.
  await backToLead(page);
  // Parked is open, so Up next is folded: open it again (one at a time).
  await rows.locator('[data-desk-c-fold="next"]').click();
  await rows.locator('[data-desk-item="q7"]').click();
  await openMore(page.locator(".dk-right .dkh-acts"));
  await expect(page.locator('.dk-right .dkh-acts [data-desk-act="park"]')).toHaveText("Park");
  // A press parks it.
  await page.locator('.dk-right [data-desk-act="park"]').first().click();
  await cue.called("desk_item_act", { id: "q7", act: "park" });
});

test("an item's page has no row of Start and Park buttons, only a ⋯ that opens them; Esc, a click outside or a choice shuts it (#669)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.items.push({ id: "q8", project: "cue", kind: "task", title: "Tidy the header", state: "queued", created: Date.now() / 1000, updated: Date.now() / 1000, holder: null, from: "you" });
  });
  await page.locator('.dkn-items [data-desk-item="q8"]').click();
  const side = page.locator(".dk-right .dkh-acts");
  const more = side.locator(".dk-more");
  // Shut: the ⋯ alone, none of what's in it on show.
  await expect(more).toHaveCount(1);
  await expect(more).toHaveText("");
  await expect(more.locator("svg")).toHaveCount(1);
  await expect(more).toHaveAttribute("aria-label", "More");
  await expect(side.locator('[data-desk-act="start_now"], [data-desk-act="park"]')).toHaveCount(0);
  // Open: Start now, Pause and Park, as a menu, whole inside the window.
  await more.click();
  const menu = side.locator(".dk-moremenu");
  await expect(menu).toHaveAttribute("role", "menu");
  await expect(menu.locator('[role="menuitem"]')).toHaveText(["Start now", "Pause", "Park", "Drop this item"]);   // no session on it: Drop this item in its ⋯ too (#1147); Pause on it too (#1727)
  const box = await menu.boundingBox(), vp = page.viewportSize();
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(vp.height);
  expect(box.x + box.width).toBeLessThanOrEqual(vp.width);
  await expect(side.locator("[title]")).toHaveCount(0);
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-item-more.png` });
  // Esc shuts it; so does a click outside it.
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await more.click();
  await expect(menu).toHaveCount(1);
  await page.locator(".dk-right .dkh-t").click();
  await expect(menu).toHaveCount(0);
  await expect(more).toHaveAttribute("aria-expanded", "false");
  // A choice does what it says and shuts it.
  await more.click();
  await menu.locator('[data-desk-act="park"]').click();
  await cue.called("desk_item_act", { id: "q8", act: "park" });
  await expect(menu).toHaveCount(0);
});

test("a crew member's files and a session's turn: three then the rest, a click opening its diff (#313)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1095 });
  await cue.open("desk");
  await openDesk(page);
  // A crew member: its diff so far, as its Diff reads it, in its page's Files tab (desk-live, 53bb5b7296: no panel).
  await page.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" }));
  await page.locator('.dk-right .dkn-stab[data-desk-c-stab="files"]').click();
  const sec = page.locator(".dk-right .dkn-crew .dkn-sfiles");
  await expect(sec.locator(".ib-file code")).toHaveText(["ui/header.js", "ui/styles/header.css"]);
  await sec.locator(".ib-file").nth(1).click();
  await expect(page.locator(".dov-fh .dov-p")).toHaveText("ui/styles/header.css");
  await expect(page.locator(".dov-title")).toHaveText("search-centre");
  await page.keyboard.press("Escape");
  // A session: what its turn changed, in its chat's Files tab (desk/c.js, desk/files.js deskTurnDiff).
  const diff = "diff --git a/cache.ts b/cache.ts\n--- a/cache.ts\n+++ b/cache.ts\n@@ -1,2 +1,3 @@\n const key = sku;\n+const hit = cache.get(key);\n";
  await cue.override("diff_git", ({ op, against }, d) => (op === "toplevel" ? { code: 0, stdout: "/x\n" } : op === "diff" ? { code: 0, stdout: against === "abc123" ? d : "" } : { code: 0, stdout: "" }), diff);
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").turn_from = { root: "/x", commit: "abc123", untracked: [] }; });
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  await page.locator('.dk-right .dkn-stab[data-desk-c-stab="files"]').click();
  const turn = page.locator(".dk-right .dkn-sfiles .dk-pfiles");
  await expect(turn.locator("h4")).toHaveText("This turn · 1");   // the one Files tab's heading (f7f2492614)
  await turn.locator(".ib-file").click();
  await expect(page.locator(".dov-fh .dov-p")).toHaveText("cache.ts");
});

test("written about an item ready to check, it's sent back with your words: off Waiting on you, to its session", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d2"]').click();
  // The item page's box is the Board's chat box (25cdd738fe); Working is above Waiting on you (670449c234).
  await page.locator(".dk-right .foot:not(.held) .composer textarea").fill("The More menu is cut off");
  await page.locator(".dk-right .foot:not(.held) .composer textarea").press("Enter");
  // As Send back: to its holder, not the lead.
  await cue.called("desk_item_act", { id: "d2", act: "send_back", text: "The More menu is cut off" });
  expect(await cue.calls("desk_send")).toEqual([]);
  await expect(page.locator(".toast").last()).toContainText("Sent back");
  // The box emptied, the item's page still open.
  await expect(page.locator(".dk-right .foot:not(.held) .composer textarea")).toHaveValue("");
  await itemShown(page, "d2");
  // Off Ready to check: back with its holder, the lead, which is asking you something: nobody at it now, so last in
  // Working, quiet (#1586).
  await backToLead(page);
  await expect.poll(() => groupOf(page, "d2")).toBe("WORKING");
  await expect.poll(() => listOrder(page)).toEqual(["# ASKING YOU", "d1", "# WORKING", "d3", "d5", "d2", "# UP NEXT", "d4", "d6", "# DONE TODAY", "d7", "d8", "d9"]);
  await expect(page.locator('.dkn-items .dkn-row.quiet[data-desk-item="d2"]')).toHaveCount(1);
  await expect(page.locator('.dkn-items .dkn-gh[data-desk2b-group="working"] > span')).toHaveText("2 · 1 quiet");
  // One that doesn't go: the item stays open. (Its red line with why and Send again was on the deleted Thread.)
  await page.locator('[data-desk-item="d1"]').click();
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").state = "to_check"; });
  await cue.override("desk_item_act", () => { throw "its session has ended"; });
  await page.locator(".dk-right .foot:not(.held) .composer textarea").fill("Still loses focus");
  await page.locator(".dk-right .foot:not(.held) .composer textarea").press("Enter");
  await cue.called("desk_item_act", { id: "d1", act: "send_back", text: "Still loses focus" });
  await itemShown(page, "d1");
});

test("words you select stay selected when an update came while you dragged", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d6"]').click();
  const h1 = page.locator('.dk-right .dkn-sp[data-desk-page="item"] h1'), box = await h1.boundingBox();
  await page.mouse.move(box.x + 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 2, box.y + box.height / 2, { steps: 5 });
  const picked = await page.evaluate(() => String(getSelection()));
  expect(picked.length).toBeGreaterThan(3);
  // The redraw waits while you drag, and runs as you let go: what you selected is still selected after it.
  await cue.change((st) => { st.sessions[0].doing = "an update"; }, "an update mid-drag");
  await page.mouse.up();
  await expect.poll(() => page.evaluate(() => String(getSelection()))).toBe(picked);
});
