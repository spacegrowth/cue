// A Board session's Files tab (ui/diff.js) is the Desk's Files view: its file count on the tab, the Desk's list
// (biggest first, three then "and N more files ›"), a click opening the file over the page with ↑ ↓ through this
// tab's files. Its four scopes stay, as a small choice over the list; a folder full of new files is one row in it.
import { test, expect, openDesk } from "./cue.mjs";

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
const tab = (page) => page.locator('.active-pane .stab[data-stab=":diff"]');

test("the tab is named Files with its count; the list is the Desk's, biggest first; a file opens over the page, ↑ ↓ step, Esc closes", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "diff=1" });
  await openCard(page, "n1");
  await expect(tab(page)).toHaveText("Files2");
  await expect(tab(page).locator(".stab-n")).toHaveText("2");
  await tab(page).click();
  const list = page.locator(".dv-body .dk-pfiles");
  await expect(list.locator("h4")).toHaveText("This session's edits · 2");
  // src/board.ts +3 −1 is bigger than src/fmt.ts +3.
  await expect(list.locator(".ib-file code")).toHaveText(["src/board.ts", "src/fmt.ts"]);
  await expect(list.locator(".ib-file").nth(1).locator(".ib-new")).toHaveText("new");
  await expect(list.locator(".ib-file").first().locator(".ib-nums")).toHaveText("+3 −1");
  await expect(page.locator(".dv-body details"), "no diffs stacked in the tab").toHaveCount(0);
  await list.locator(".ib-file").nth(1).click();
  const ov = page.locator(".dov");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("src/fmt.ts");
  await expect(ov.locator(".dov-sub")).toHaveText("This session's edits");
  await expect(ov.locator(".dov-f .dov-p")).toHaveText(["src/board.ts", "src/fmt.ts"]);
  await expect(ov.locator(".dov-list .dov-sh"), "the list's section over its files").toHaveText(["This session's edits · 2"]);
  await page.keyboard.press("ArrowUp");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("src/board.ts");
  await expect(ov.locator(".dov-lines .a", { hasText: "fmt(total)" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("src/fmt.ts");
  await page.keyboard.press("Escape");
  await expect(ov).toHaveCount(0);
  await expect(tab(page), "still on the tab").toHaveClass(/\bon\b/);
});

test("the scopes switch the list; past three files it says and N more, which opens the rest; a folder of new files is one row", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "diff=1" });
  // Uncommitted: four changed files of different sizes, and 25 new files under dist/.
  const file = (p, n) => `diff --git a/${p} b/${p}\n--- a/${p}\n+++ b/${p}\n@@ -1 +1,${n} @@\n${Array.from({ length: n }, (_, i) => `+line ${i}`).join("\n")}\n`;
  const diff = file("a.js", 1) + file("b.js", 5) + file("c.js", 2) + file("d.js", 9);
  const untracked = Array.from({ length: 25 }, (_, i) => `dist/out/${i}.js`).join("\n") + "\n";
  await cue.override("diff_git", ({ op, folder }, d) => op === "edited" ? { files: [], ms: 1 }
    : op === "toplevel" ? { code: 0, stdout: `${folder}\n` }
    : op === "diff" ? { code: 0, stdout: d.diff } : op === "untracked" ? { code: 0, stdout: d.untracked } : { code: 0, stdout: "" }, { diff, untracked });
  await openCard(page, "n1");
  await tab(page).click();
  // No edits with its edit tools: it falls to its folder, Uncommitted when there's no turn to read from.
  const seg = page.locator(".dv-seg");
  await expect(seg.locator("button")).toHaveText(["This session's edits", "This turn", "Whole session", "Uncommitted"]);
  await expect(page.locator(".dv-refresh")).toBeVisible();
  await expect(seg.locator("button.on")).toHaveText("Uncommitted");
  const list = page.locator(".dv-body .dk-pfiles");
  await expect(list.locator("h4")).toHaveText("Uncommitted · 4");
  await expect(list.locator("button.ib-file code")).toHaveText(["d.js", "b.js", "c.js"]);
  await expect(list.locator(".dv-bulk code")).toHaveText("dist/out/");
  await expect(list.locator(".dv-bulk .ib-new")).toHaveText("25 new files");
  await list.locator(".ib-link").click();
  await expect(page.locator(".dov-fh .dov-p"), "and 1 more opens the fourth").toHaveText("a.js");
  await expect(page.locator(".dov-f .dov-p")).toHaveText(["d.js", "b.js", "c.js", "a.js"]);
  await page.keyboard.press("Escape");
  // The session's own edits, picked: none, so the list goes.
  await seg.locator("button", { hasText: "This session's edits" }).click();
  await expect(seg.locator("button.on")).toHaveText("This session's edits");
  await expect(page.locator(".dv-body .ib-file")).toHaveCount(0);
  await expect(page.locator(".dv-body .dv-note")).toHaveText("It hasn't edited any files yet.");
  await seg.locator("button", { hasText: "Uncommitted" }).click();
  await expect(list.locator("button.ib-file code")).toHaveText(["d.js", "b.js", "c.js"]);
});

test("the overlay's list has the tab's sections: a heading over the session's own files and over each agent's, ↑ ↓ going across them", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "diff=1" });
  const d = (p, n) => `diff --git a/${p} b/${p}\n--- a/${p}\n+++ b/${p}\n@@ -1 +1,${n} @@\n${Array.from({ length: n }, (_, i) => `+x ${i}`).join("\n")}\n`;
  await cue.override("diff_git", ({ op, folder }, x) => op === "edited" ? { files: [
    { path: `${folder}/src/own.ts`, new: false, by: "", diff: x.own },
    { path: `${folder}/src/found.ts`, new: false, by: "Explore", diff: x.found },
  ], ms: 1 } : op === "toplevel" ? { code: 0, stdout: `${folder}\n` } : { code: 0, stdout: "" }, { own: d("src/own.ts", 2), found: d("src/found.ts", 4) });
  await openCard(page, "n1");
  await tab(page).click();
  await expect(page.locator(".dv-body .dk-pfiles h4")).toHaveText(["This session's edits · 1", "Edited by the Explore agent · 1"]);
  await page.locator(".dv-body .ib-file", { hasText: "src/own.ts" }).click();
  const ov = page.locator(".dov");
  await expect(ov.locator(".dov-list .dov-sh")).toHaveText(["This session's edits · 1", "Edited by the Explore agent · 1"]);
  await expect(ov.locator(".dov-list > :is(.dov-sh, .dov-f)")).toHaveText(["This session's edits · 1", /src\/own\.ts/, "Edited by the Explore agent · 1", /src\/found\.ts/]);
  await page.keyboard.press("ArrowDown");
  await expect(ov.locator(".dov-fh .dov-p"), "↓ crosses into the agent's section").toHaveText("src/found.ts");
});

test("on the Desk, a session's Files overlay has a heading for this turn and for each item it worked on", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1800, height: 1095 });
  await cue.open("desk");
  await openDesk(page);
  const diff = "diff --git a/cache.ts b/cache.ts\n--- a/cache.ts\n+++ b/cache.ts\n@@ -1,2 +1,3 @@\n const key = sku;\n+const hit = cache.get(key);\n";
  await cue.override("diff_git", ({ op, against }, d) => (op === "toplevel" ? { code: 0, stdout: "/x\n" } : op === "diff" ? { code: 0, stdout: against === "abc123" ? d : "" } : { code: 0, stdout: "" }), diff);
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "host").turn_from = { root: "/x", commit: "abc123", untracked: [] };
    st.desk.projects.flatMap((p) => p.items).find((i) => i.id === "d5").files = ["ui/queue.js"];
  });
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  await page.locator('.dk-right .dkn-stab[data-desk-c-stab="files"]').click();
  const pane = page.locator(".dk-right .dkn-sfiles");
  await expect(pane.locator("button.dk-fc", { hasText: "ui/queue.js" })).toHaveCount(1);
  await expect(pane.locator(".ib-file code")).toHaveText(["cache.ts"]);
  const heads = await pane.locator(".dk-psh").allTextContents();
  await pane.locator("button.dk-fc", { hasText: "ui/queue.js" }).click();
  const ov = page.locator(".dov");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("ui/queue.js");
  // The same sections as the tab, by the same words.
  await expect(ov.locator(".dov-list .dov-sh")).toHaveText(heads);
  expect(heads.length, "this turn and the item").toBe(2);
  await expect(ov.locator(".dov-list .dov-sh").first()).toHaveText("Changed this turn · 1");
  await expect(ov.locator(".dov-f .dov-p")).toHaveText(["cache.ts", "ui/queue.js"]);
  await page.keyboard.press("ArrowUp");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("cache.ts");
});

test("files it edited that are committed now are a section of their own, each opening what the session changed in it; one changed back is a plain line", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "diff=1" });
  const d = (p, n) => `diff --git a/${p} b/${p}\n--- a/${p}\n+++ b/${p}\n@@ -1 +1,${n} @@\n${Array.from({ length: n }, (_, i) => `+x ${i}`).join("\n")}\n`;
  // own.ts still has changes; done.ts and small.ts are committed (the whole session's diff has them); back.ts has none at all.
  await cue.override("diff_git", ({ op, folder, against }, x) => op === "edited" ? { files: [
    { path: `${folder}/src/own.ts`, new: false, by: "", diff: x.own },
    { path: `${folder}/src/small.ts`, new: false, by: "", diff: "", note: "no uncommitted changes" },
    { path: `${folder}/src/done.ts`, new: false, by: "", diff: "", note: "no uncommitted changes" },
    { path: `${folder}/src/back.ts`, new: false, by: "", diff: "", note: "no uncommitted changes" },
  ], ms: 1 } : op === "toplevel" ? { code: 0, stdout: `${folder}\n` }
    : op === "diff" ? { code: 0, stdout: against === "s0" ? x.whole : "" } : { code: 0, stdout: "" },
  { own: d("src/own.ts", 1), whole: d("src/own.ts", 1) + d("src/small.ts", 2) + d("src/done.ts", 6) });
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").session_from = { root: "/Users/me/code/agent-relay", commit: "s0", untracked: [] }; });
  await openCard(page, "n1");
  await tab(page).click();
  const body = page.locator(".dv-body");
  await expect(body.locator(".dk-pfiles h4")).toHaveText(["This session's edits · 1", "Already committed · 2"]);
  const done = body.locator(".dk-pfiles", { hasText: "Already committed" });
  await expect(done.locator(".ib-file code"), "biggest first").toHaveText(["src/done.ts", "src/small.ts"]);
  await expect(done.locator(".ib-file").first().locator(".ib-nums")).toHaveText("+6 −0");
  await expect(body.locator(".dv-quiet-h")).toHaveText(["Edited, then changed back"]);
  await expect(body.locator(".dv-quiet-r code")).toHaveText(["src/back.ts"]);
  await body.locator(".dv-quiet-r", { hasText: "src/back.ts" }).click();
  expect((await cue.called("peek_file")).args.path, "a plain name opens the file as it is now").toMatch(/\/src\/back\.ts$/);
  await expect(page.locator(".fv .dov-title")).toHaveText("back.ts");
  await page.keyboard.press("Escape");
  await expect(tab(page).locator(".stab-n"), "the tab counts what's not committed").toHaveText("1");
  await done.locator(".ib-file").first().click();
  const ov = page.locator(".dov");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("src/done.ts");
  await expect(ov.locator(".dov-lines .a")).toHaveCount(6);
  await expect(ov.locator(".dov-list .dov-sh")).toHaveText(["This session's edits · 1", "Already committed · 2"]);
  await page.keyboard.press("ArrowDown");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("src/small.ts");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await expect(ov.locator(".dov-fh .dov-p"), "↑ goes back into the session's edits").toHaveText("src/own.ts");
});

test("a committed file is matched by its full path in the session's repo, and by its new name when it was renamed", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "diff=1" });
  const d = (a, b, n) => `diff --git a/${a} b/${b}\n--- a/${a}\n+++ b/${b}\n@@ -1 +1,${n} @@\n${Array.from({ length: n }, (_, i) => `+x ${i}`).join("\n")}\n`;
  // new.ts was renamed from old.ts and committed; README.md in another repo has the same relative path as one in this repo's diff.
  await cue.override("diff_git", ({ op, folder, against }, x) => op === "edited" ? { files: [
    { path: `${folder}/src/own.ts`, new: false, by: "", diff: x.own },
    { path: `${folder}/src/new.ts`, new: false, by: "", diff: "", note: "no uncommitted changes" },
    { path: `/elsewhere/other/README.md`, new: false, by: "", diff: "", note: "no uncommitted changes" },
  ], ms: 1 } : op === "toplevel" ? { code: 0, stdout: `${folder}\n` }
    : op === "diff" ? { code: 0, stdout: against === "s0" ? x.whole : "" } : { code: 0, stdout: "" },
  { own: d("src/own.ts", "src/own.ts", 1), whole: d("src/old.ts", "src/new.ts", 3) + d("README.md", "README.md", 5) });
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").session_from = { root: "/Users/me/code/agent-relay", commit: "s0", untracked: [] }; });
  await openCard(page, "n1");
  await tab(page).click();
  const body = page.locator(".dv-body");
  const done = body.locator(".dk-pfiles", { hasText: "Already committed" });
  await expect(done.locator(".ib-file code"), "the renamed one, by its new name").toHaveText(["src/new.ts"]);
  await expect(done.locator(".ib-nums")).toHaveText("+3 −0");
  await expect(body.locator(".dv-quiet-h"), "another repo's file isn't this repo's README").toHaveText(["Also edited, nothing uncommitted now"]);
  await expect(body.locator(".dv-quiet-r code")).toHaveText(["/elsewhere/other/README.md"]);
});

test("on the Desk, a session with no turn to read and one item's files: a click opens that item's file among them", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1800, height: 1095 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const host = st.sessions.find((x) => x.session_id === "host");
    delete host.turn_from; host.changes = { files: [] };
    st.desk.projects.flatMap((p) => p.items).find((i) => i.id === "d5").files = ["ui/queue.js", "ui/list.js"];
  });
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  await page.locator('.dk-right .dkn-stab[data-desk-c-stab="files"]').click();
  const pane = page.locator(".dk-right .dkn-sfiles");
  await expect(pane.locator("button.dk-fc")).toHaveCount(2);
  await pane.locator("button.dk-fc", { hasText: "ui/list.js" }).click();
  const ov = page.locator(".dov");
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("ui/list.js");
  await expect(ov.locator(".dov-f .dov-p")).toHaveText(["ui/queue.js", "ui/list.js"]);
  await expect(ov.locator(".dov-list .dov-sh")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await pane.locator("button.dk-fc", { hasText: "ui/queue.js" }).click();
  await expect(ov.locator(".dov-fh .dov-p")).toHaveText("ui/queue.js");
});
