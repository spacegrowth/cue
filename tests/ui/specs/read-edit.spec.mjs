// Read's page is a doc you type into (#1553, read_edit.js): what you type is written back to the file's markdown a
// moment later (ipc/docs.rs write_doc), the lines you didn't touch exactly as they were; code and tables edit as their
// text in the page; the page is never drawn afresh under you; a file changed on disk meanwhile isn't written over.
import { test, expect } from "./cue.mjs";

const DOC = ["# Trip plan", "", "We leave on Monday and", "drive up the coast.", "", "## Packing", "", "* Boots", "* Rain jacket", "",
  "```sh", "echo ready", "```", "", "| Day | Stop |", "|---|---|", "| 1 | Coast |", ""].join("\n");
const PATH = "/Users/me/notes/trip.md";

/** The doc open in Read, its saves answered with a new time each. */
async function openDoc(cue, page, text = DOC) {
  await cue.open("board-waiting");
  await page.evaluate(() => localStorage.removeItem("cue.readRecent"));
  await page.locator('[data-view="read"]').click();
  await cue.override("pick_file", (_, p) => p, PATH);
  // The file on disk keeps what was saved (Read reads it again every few seconds, #1839).
  await cue.override("read_doc", ({ path }, t) => ({ path, text: window.__disk ?? t, modified_ms: window.__diskMs ?? 1000 }), text);
  await cue.override("write_doc", ({ text: t }) => ({ modified_ms: (window.__disk = t, window.__diskMs = 2000 + (window.__saves = (window.__saves || 0) + 1)) }));
  await page.locator("[data-read-pick]").click();
  await expect(page.locator(".rde h4.dh1")).toHaveText("Trip plan");
}
/** The cursor at the end of `sel`'s words (in the page, or in a code block's own field). */
const caretAtEnd = (page, sel) => page.evaluate((s) => {
  const el = document.querySelector(s);
  el.closest("pre[contenteditable], .rde").focus();
  const r = document.createRange();
  r.selectNodeContents(el);
  r.collapse(false);
  getSelection().removeAllRanges();
  getSelection().addRange(r);
}, sel);
/** What the last save wrote. */
const saved = (cue) => cue.calls("write_doc").then((c) => c.at(-1)?.args.text);
const lines = (edit) => { const ls = DOC.split("\n"); edit(ls); return ls.join("\n"); };

test("typing in a heading, a paragraph, a list and a code block saves just those lines, and the page stays where it is", async ({ cue, page }) => {
  await openDoc(cue, page);
  await page.evaluate(() => { window.__page = document.querySelector(".rde"); });
  // A heading: its words, its ## kept.
  await caretAtEnd(page, ".rde h4.dh2");
  await page.keyboard.type(" list");
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls[5] = "## Packing list"; }));
  expect((await cue.calls("write_doc"))[0].args).toMatchObject({ path: PATH, expectMs: 1000 });
  // Saved, and the window redrawn as it is many times a second: the same page, the cursor where it was, typing goes on.
  await page.evaluate(() => renderMain());
  await page.keyboard.type("!");
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls[5] = "## Packing list!"; }));
  expect(await page.evaluate(() => document.querySelector(".rde") === window.__page && document.activeElement === window.__page)).toBe(true);
  await expect(page.locator(".rdv-toc [data-read-h]")).toHaveText(["Trip plan", "Packing list!"]);
  // A word in a wrapped paragraph: only its line changes; the line under it is as it was.
  await page.evaluate(() => {
    const p = document.querySelector(".rde p"), t = p.firstChild, at = t.nodeValue.indexOf("Monday");
    p.closest(".rde").focus();
    const r = document.createRange();
    r.setStart(t, at);
    r.setEnd(t, at + "Monday".length);
    getSelection().removeAllRanges();
    getSelection().addRange(r);
  });
  await page.keyboard.type("Tuesday");
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls[5] = "## Packing list!"; ls[2] = "We leave on Tuesday and"; }));
  // A list: Enter after an item makes the next one, with the list's own mark.
  await caretAtEnd(page, ".rde ul li:nth-child(2)");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Map");
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls[5] = "## Packing list!"; ls[2] = "We leave on Tuesday and"; ls.splice(9, 0, "* Map"); }));
  // A code block is its text: Enter is a new line in it, the fences stay.
  await caretAtEnd(page, ".rde .rde-code pre");
  await page.keyboard.press("Enter");
  await page.keyboard.type("echo go");
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls[5] = "## Packing list!"; ls[2] = "We leave on Tuesday and"; ls.splice(9, 0, "* Map"); ls.splice(13, 0, "echo go"); }));
  expect(await page.locator(".rde .rde-code pre").evaluate((e) => e.innerText)).toBe("echo ready\necho go");
  expect(await page.evaluate(() => document.querySelector(".rde") === window.__page)).toBe(true);
  // No hover text on the page.
  await expect(page.locator(".rde [title], .rde[title]")).toHaveCount(0);
});

test("a table clicked is its text to edit in the page, drawn again when you leave it", async ({ cue, page }) => {
  await openDoc(cue, page);
  await page.locator(".rde .rde-tbl td", { hasText: "Coast" }).click();
  await expect(page.locator(".rde pre.rde-raw")).toHaveText("| Day | Stop |\n|---|---|\n| 1 | Coast |");
  await caretAtEnd(page, ".rde pre.rde-raw");
  await page.keyboard.press("Enter");
  await page.keyboard.type("| 2 | Hills |");
  await page.keyboard.press("Escape");
  await expect(page.locator(".rde .rde-tbl tbody tr")).toHaveCount(2);
  await expect.poll(() => saved(cue)).toBe(lines((ls) => { ls.splice(17, 0, "| 2 | Hills |"); }));
});

test("a file changed on disk while it's open shows by itself, the page where you had it (#1839)", async ({ cue, page }) => {
  const long = (end) => ["# Trip plan", "", ...Array.from({ length: 60 }, (_, i) => `Day ${i + 1} is a long drive up the coast.\n`), end].join("\n");
  await openDoc(cue, page, long("The end."));
  const sc = page.locator(".rdv-scroll");
  await sc.evaluate((el) => { el.scrollTop = 600; });
  // Changed on disk with Cue in front (no focus event): read again within a few seconds.
  await cue.override("read_doc", ({ path }, t) => ({ path, text: t, modified_ms: 9000 }), long("A new ending."));
  await page.clock.runFor(2500);
  await expect(page.locator(".rde")).toContainText("A new ending.");
  await expect(page.locator(".rde")).not.toContainText("The end.");
  expect(await sc.evaluate((el) => el.scrollTop)).toBe(600);
  // Unchanged since: the page isn't drawn again.
  const reads = (await cue.calls("read_doc")).length;
  await page.evaluate(() => { document.querySelector(".rde").dataset.mark = "same"; });
  await page.clock.runFor(4500);
  expect((await cue.calls("read_doc")).length).toBeGreaterThan(reads);
  await expect(page.locator(".rde[data-mark=same]")).toHaveCount(1);
});

test("a file changed on disk while you edit isn't written over: you're told, and choose", async ({ cue, page }) => {
  await openDoc(cue, page);
  // The save finds the file changed: nothing written, the line over the page says so.
  await cue.override("write_doc", () => { throw "changed on disk"; });
  await caretAtEnd(page, ".rde h4.dh1");
  await page.keyboard.type(" B");
  await expect(page.locator(".rde-conflict")).toContainText("This file changed on disk while you were editing it");
  await expect(page.locator(".rde h4.dh1")).toHaveText("Trip plan B");
  // Load the new version: the file as it is now.
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Trip plan\n\nSomeone else's words.", modified_ms: 3000 }));
  await page.locator("[data-rde-reload]").click();
  await expect(page.locator(".rde")).toContainText("Someone else's words.");
  await expect(page.locator(".rde-conflict")).toHaveCount(0);
  // Edits not saved yet when Cue comes forward and the file changed: told too; Save mine over it writes yours.
  await cue.override("write_doc", () => ({ modified_ms: 5000 }));
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Trip plan\n\nChanged again.", modified_ms: 4000 }));
  await page.evaluate(() => {
    const p = document.querySelector(".rde p");
    p.closest(".rde").focus();
    getSelection().selectAllChildren(p);
    getSelection().collapseToEnd();
    document.execCommand("insertText", false, " Mine.");
    window.dispatchEvent(new Event("focus"));
  });
  await expect(page.locator(".rde-conflict")).toBeVisible();
  await page.locator("[data-rde-keep-mine]").click();
  await expect(page.locator(".rde-conflict")).toHaveCount(0);
  const last = (await cue.calls("write_doc")).at(-1).args;
  expect(last).toMatchObject({ text: "# Trip plan\n\nSomeone else's words. Mine.", expectMs: null });
});
