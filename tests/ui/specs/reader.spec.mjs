// A markdown file a reply names opens in Read (read.js), found from the session's folder by read_doc
// (ipc/docs.rs): Recent lists what you opened, Contents its headings, Listen reads it, ‹ <session> goes back.
// Sessions, as tiles, moved under Parked · Closed (All sessions →).
import { test, expect } from "./cue.mjs";

const REPLY = "Done. The plan is in `docs/rollout-plan.md`, and the hand-off is in HANDOFF.md.";
const DOC = "# Rollout plan\n\nThree stages.\n\n## Stage 1\n\nPaper accounts only.\n\n## Stage 2\n\nTen percent of live accounts.";

test("a .md path in a reply opens in Read", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => localStorage.removeItem("cue.readRecent"));
  await cue.override("read_doc", ({ path, cwd }, doc) => ({ path: path.startsWith("/") ? path : `${cwd}/${path}`, text: doc, modified_ms: 0 }), DOC);
  await cue.change((s, t) => { s.sessions.find((x) => x.session_id === "relay").thread.at(-1).text = t; }, REPLY);
  await page.locator('.nrow[data-big="n1"]').click();
  const link = page.locator('.active-pane a[data-path$="docs/rollout-plan.md"]');
  await expect(link).toHaveAttribute("data-sid", "relay");
  await link.click();
  const call = await cue.called("read_doc");
  expect(call.args.cwd).toBe("/Users/me/code/agent-relay");
  await expect(page.locator('[data-view="read"]')).toHaveClass(/on/);
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("rollout-plan.md");
  await expect(page.locator(".rdv .msg h4.dh1")).toHaveText("Rollout plan");
  await expect(page.locator(".rdv-toc [data-read-h]")).toHaveText(["Rollout plan", "Stage 1", "Stage 2"]);
  await expect(page.locator(".rdv-item.on .rdv-name")).toHaveText("rollout-plan.md");
  expect(await cue.calls("open_link")).toEqual([]);
  // Listen from the section picked in Contents: Stage 2's heading is where it starts.
  await page.locator('[data-read-h="2"]').click();
  await page.evaluate(() => { window.__spoken = []; speechSynthesis.speak = (u) => window.__spoken.push(u.text); speechSynthesis.cancel = () => {}; });
  await page.locator(".rdv-head [data-listen]").click();
  await expect.poll(() => page.evaluate(() => window.__spoken[0])).toBe("Stage 2");
  await page.locator("[data-listen-stop]").first().click();
  // Edited meanwhile: Cue coming forward reads it again.
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Rollout plan\n\nStage 2 moved to Monday.", modified_ms: 5 }));
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.locator(".rdv .msg")).toContainText("Stage 2 moved to Monday.");
  // ‹ agent-relay: back to its chat; the bare name links too, and both are in Recent.
  await page.locator("[data-read-back]").click();
  await page.locator('.active-pane a[data-path$="/HANDOFF.md"]').click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("HANDOFF.md");
  await expect(page.locator(".rdv-item .rdv-name")).toHaveText(["HANDOFF.md", "rollout-plan.md"]);
  // Opened again, from Recent or from a chat, a file stays where it is: Recent is in the order you first opened them.
  await page.locator('.rdv-list > .rdv-item [data-read-open]').nth(1).click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("rollout-plan.md");
  await expect(page.locator(".rdv-list > .rdv-item .rdv-name")).toHaveText(["HANDOFF.md", "rollout-plan.md"]);
  await page.locator('[data-view="board"]').click();
  await page.locator('[data-view="read"]').click();
  await expect(page.locator(".rdv-list > .rdv-item .rdv-name")).toHaveText(["HANDOFF.md", "rollout-plan.md"]);
  // Open hands the file to its app.
  await page.locator(".rdv-head [data-reader-open]").click();
  await cue.called("open_link", { url: "/Users/me/code/agent-relay/docs/rollout-plan.md" });
});

test("Sessions, as tiles, open from under Parked · Closed", async ({ cue, page }) => {
  await cue.open("parked-ended");
  await expect(page.locator('[data-view="sessions"]')).toHaveCount(0);
  await page.locator('[data-shelf="parked"]').click();
  await page.locator('.sec-parked [data-lv="all"]').click();
  await expect(page.locator(".sv-search")).toBeVisible();
});

test("New docs: the newest .md files in this Mac's sessions' repos, in Read's New docs tab beside Recent", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => { localStorage.removeItem("cue.readRecent"); localStorage.removeItem("cue.readTab"); readTab = "recent"; });
  await cue.override("recent_docs", () => [{ path: "/Users/me/code/agent-relay/docs/plan.md", top: "/Users/me/code/agent-relay", created_ms: Date.now() - 7200000, modified_ms: Date.now() }]);
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Plan\n\nIt.", modified_ms: 0 }));
  await page.locator('[data-view="read"]').click();
  // Recent shows first; New docs is the other tab.
  await expect(page.locator('[data-read-tab="recent"]')).toHaveClass(/on/);
  await expect(page.locator(".rdv-new")).toHaveCount(0);
  await page.locator('[data-read-tab="new"]').click();
  const item = page.locator(".rdv-new [data-read-new]");
  await expect(item.locator(".rdv-sub")).toHaveText("agent-relay · 2h ago");
  // Only folders on this Mac are searched, at most 15 docs.
  const call = await cue.called("recent_docs");
  expect(call.args.folders).toContain("/Users/me/code/agent-relay");
  expect(call.args.limit).toBe(15);
  await item.click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("plan.md");
  // Marked where you picked it only: in New docs, not in Recent too (it's in Recent now, unmarked).
  await expect(page.locator(".rdv-new .rdv-item.on")).toHaveCount(1);
  await page.locator('[data-read-tab="recent"]').click();
  await expect(page.locator(".rdv-list > .rdv-item.on")).toHaveCount(0);
  await page.locator(".rdv-list > .rdv-item [data-read-open]").first().click();
  await expect(page.locator(".rdv-list > .rdv-item.on")).toHaveCount(1);
  await page.locator('[data-read-tab="new"]').click();
  await expect(page.locator(".rdv-new .rdv-item.on")).toHaveCount(0);
});

test("Read's Recent keeps your 15 latest files; what's stored is cut to 15 too", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => { localStorage.removeItem("cue.readTab"); readTab = "recent"; readRecent = []; });
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Doc", modified_ms: 0 }));
  for (let i = 0; i < 17; i++) await page.evaluate((n) => readRemember(`/x/doc${n}.md`, null), i);
  await page.locator('[data-view="read"]').click();
  await expect(page.locator(".rdv-list > .rdv-item")).toHaveCount(15);
  await expect(page.locator(".rdv-list > .rdv-item .rdv-name").first()).toHaveText("doc16.md");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("cue.readRecent")).length)).toBe(15);
});

test("Starred in Read (#1033): ☆ on the open doc stars it, Starred beside Recent lists it newest first and opens it, ★ or × unstars it", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => { ["cue.readRecent", "cue.readTab", "cue.readStars"].forEach((k) => localStorage.removeItem(k)); readTab = "recent"; readRecent = []; readStars = []; readDoc = null; });
  await cue.override("read_doc", ({ path }) => ({ path, text: `# ${path}\n\nIt.`, modified_ms: 0 }));
  await page.evaluate(() => { readRemember("/x/a.md", null); readRemember("/x/b.md", null); });
  await page.locator('[data-view="read"]').click();
  // Starred sits between Recent and New docs; empty, it says how to star.
  await expect(page.locator(".rdv-tabs .seg button")).toHaveText(["Recent", "Starred", "New docs"]);
  await page.locator('[data-read-tab="starred"]').click();
  await expect(page.locator(".rdv-starred .quiet-line")).toContainText("Docs you star show here");
  await page.locator('[data-read-tab="recent"]').click();
  // Star a.md, then b.md: newest starred first.
  for (const name of ["a.md", "b.md"]) {
    await page.locator(".rdv-list > .rdv-item [data-read-open]", { hasText: name }).click();
    await expect(page.locator(".rdv-head .rd-file")).toHaveText(name);
    const star = page.locator(".rdv-head [data-read-star]");
    await expect(star).toHaveAttribute("aria-pressed", "false");
    await expect(star).not.toHaveAttribute("title", /./);
    await star.click();
    await expect(star).toHaveAttribute("aria-pressed", "true");
    await expect(star).toHaveText("★");
  }
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("cue.readStars")).map((r) => r.path))).toEqual(["/x/b.md", "/x/a.md"]);
  await page.locator('[data-read-tab="starred"]').click();
  await expect(page.locator(".rdv-starred .rdv-name")).toHaveText(["b.md", "a.md"]);
  // Opening one works as Recent's does, and it's marked in Starred.
  await page.locator(".rdv-starred [data-read-star-open]", { hasText: "a.md" }).click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("a.md");
  await expect(page.locator(".rdv-starred .rdv-item.on .rdv-name")).toHaveText("a.md");
  // ★ on the open doc unstars it; × in the list unstars the other.
  await page.locator(".rdv-head [data-read-star]").click();
  await expect(page.locator(".rdv-head [data-read-star]")).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator(".rdv-starred .rdv-name")).toHaveText(["b.md"]);
  await page.locator(".rdv-starred [data-read-unstar]").click();
  await expect(page.locator(".rdv-starred .rdv-item")).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("cue.readStars"))).toBe("[]");
  // The tab you were on is kept.
  expect(await page.evaluate(() => localStorage.getItem("cue.readTab"))).toBe("starred");
});

test("Listen in Read skips code, tables, paths and § references (Skip code & tables, on by default)", async ({ cue, page }) => {
  const DOC = "# Plan\n\nThe client lives in `src-tauri/src/hosted/` and talks to `claude` (§4.1).\n\n```\ncargo test\n```\n\n| Case | Today |\n| --- | --- |\n| Bash | card |\n\nRun it with `--resume` after a restart.";
  await cue.open("board-waiting");
  await page.evaluate(() => { localStorage.removeItem("cue.listenPlain"); listenPlain = true; });
  await cue.override("read_doc", ({ path }, d) => ({ path, text: d, modified_ms: 0 }), DOC);
  await page.evaluate(() => readOpen("/x/plan.md"));
  await expect(page.locator("[data-listen-plain]")).toBeChecked();
  await page.evaluate(() => { window.__spoken = []; speechSynthesis.speak = (u) => { window.__spoken.push(u.text); setTimeout(() => u.onend?.(), 0); }; speechSynthesis.cancel = () => {}; });
  await page.locator(".rdv-head [data-listen]").click();
  await expect.poll(() => page.evaluate(() => window.__spoken.length)).toBe(3);
  expect(await page.evaluate(() => window.__spoken)).toEqual(["Plan", "The client lives in hosted and talks to claude.", "Run it with after a restart."]);
});

test("Listen in Read scrolls the file along to the sentence it reads", async ({ cue, page }) => {
  const DOC = "# Long\n\n" + Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1} has a sentence in it.`).join("\n\n");
  await cue.open("board-waiting");
  await cue.override("read_doc", ({ path }, d) => ({ path, text: d, modified_ms: 0 }), DOC);
  await page.evaluate(() => readOpen("/x/long.md"));
  await page.evaluate(() => { speechSynthesis.speak = () => {}; speechSynthesis.cancel = () => {}; });
  await page.locator(".rdv-head [data-listen]").click();
  // Skip ahead 40 sentences: the page follows.
  for (let i = 0; i < 40; i++) await page.locator('[data-listen-skip="1"]').click();
  await expect.poll(() => page.evaluate(() => document.querySelector(".rdv-scroll").scrollTop)).toBeGreaterThan(400);
});

test("Read keeps its place when Cue redraws (a session's update), and a file you open starts at its top", async ({ cue, page }) => {
  const DOC = "# Long\n\n" + Array.from({ length: 80 }, (_, i) => `Paragraph ${i + 1}.`).join("\n\n");
  await cue.open("board-waiting");
  await cue.override("read_doc", ({ path }, d) => ({ path, text: d, modified_ms: 0 }), DOC);
  await page.evaluate(() => readOpen("/x/long.md"));
  await page.evaluate(() => { document.querySelector(".rdv-scroll").scrollTop = 1500; });
  await cue.change(() => {});
  await page.evaluate(() => renderMain());
  expect(await page.evaluate(() => document.querySelector(".rdv-scroll").scrollTop)).toBe(1500);
  await page.evaluate(() => readOpen("/x/other.md"));
  expect(await page.evaluate(() => document.querySelector(".rdv-scroll").scrollTop)).toBe(0);
});

test("Read always has ‹ <session> chat, back to the chat you came from", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Doc", modified_ms: 0 }));
  await cue.override("recent_docs", () => [{ path: "/Users/me/code/agent-relay/docs/mine.md", top: "/Users/me/code/agent-relay", created_ms: 0, modified_ms: 0 }]);
  await page.locator('.nrow[data-big="n1"]').click();
  await page.locator('[data-view="read"]').click();
  await page.locator('[data-read-tab="new"]').click();
  await page.locator(".rdv-new [data-read-new]").click();
  await expect(page.locator("[data-read-back]")).toHaveText(/agent-relay chat/);
  await page.locator("[data-read-back]").click();
  await expect(page.locator('[data-view="board"]')).toHaveClass(/on/);
});

test("Listen on a chat reply skips code and tables too, and marks each sentence it reads", async ({ cue, page }) => {
  const REPLY = "Here is the fix for the reader, with the command that tests it.\n\n```\ncargo test --lib docs\n```\n\n| File | Change |\n| --- | --- |\n| docs.rs | new |\n\nIt is in `src-tauri/src/ipc/docs.rs` now.";
  await cue.open("board-waiting");
  await page.evaluate(() => { localStorage.removeItem("cue.listenPlain"); listenPlain = true; });
  await cue.change((s, t) => { s.sessions.find((x) => x.session_id === "relay").thread.at(-1).text = t; }, REPLY);
  await page.locator('.nrow[data-big="n1"]').click();
  // Each sentence held until the test lets it end, so the mark can be read on it.
  await page.evaluate(() => { window.__spoken = []; window.__end = null; speechSynthesis.speak = (u) => { window.__spoken.push(u.text); window.__end = () => u.onend?.(); }; speechSynthesis.cancel = () => {}; });
  const chip = page.locator(".active-pane .cv-agent", { hasText: "Here is the fix" }).locator("[data-listen]");
  // Listen is the ▶ alone (no length); while it reads, ‖ and named Pause, and a press pauses it; its width doesn't change.
  await expect(chip).toHaveText("");
  await expect(chip).toHaveAttribute("aria-label", "Listen");
  const width = async () => (await chip.boundingBox()).width;
  const rest = await width();
  await chip.click();
  await expect(chip).toHaveAttribute("aria-label", "Pause");
  expect(await width()).toBe(rest);
  const marked = () => page.evaluate(() => { const h = CSS.highlights.get("cue-say"); return h ? [...h].map((r) => r.toString()).join("") : ""; });
  await expect.poll(() => page.evaluate(() => window.__spoken.length)).toBe(1);
  expect(await marked()).toBe("Here is the fix for the reader, with the command that tests it.");
  await page.evaluate(() => window.__end());
  // The code block and the table are passed over: the next sentence read, and marked, is the last one.
  await expect.poll(() => page.evaluate(() => window.__spoken.length)).toBe(2);
  expect(await page.evaluate(() => window.__spoken)).toEqual(["Here is the fix for the reader, with the command that tests it.", "It is in docs now."]);
  expect(await marked()).toBe("It is in src-tauri/src/ipc/docs.rs now.");
  await chip.click();
  await expect(chip).toHaveAttribute("aria-label", "Resume");
  expect(await width()).toBe(rest);
});

test("Listening in the chat, the line above the box has Skip code & tables, as the reader does", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => { localStorage.removeItem("cue.listenPlain"); listenPlain = true; speechSynthesis.speak = () => {}; speechSynthesis.cancel = () => {}; });
  await page.locator('.nrow[data-big="n1"]').click();
  await page.locator(".active-pane .cv-agent").last().locator("[data-listen]").click();
  const skip = page.locator(".ls-line [data-listen-plain]");
  await expect(skip).toBeChecked();
  await skip.click();
  await expect(page.locator(".ls-line [data-listen-plain]")).not.toBeChecked();
  expect(await page.evaluate(() => localStorage.getItem("cue.listenPlain"))).toBe("0");
});

test("Open file… in Read: the file picked on the Mac shows in Read, whatever it is", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => localStorage.removeItem("cue.readRecent"));
  await page.locator('[data-view="read"]').click();
  // Cancelled: nothing opens.
  await page.locator("[data-read-pick]").click();
  await cue.called("pick_file");
  await expect(page.locator(".rdv-head")).toHaveCount(0);
  // A markdown file, drawn as one a reply names is, with its headings and Listen.
  await cue.override("pick_file", () => "/Users/me/notes/trip.md");
  await cue.override("read_doc", ({ path }) => ({ path, text: "# Trip\n\nPack light.\n\n## Day 1\n\nThe coast.", modified_ms: 0 }));
  await page.locator("[data-read-pick]").click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("trip.md");
  await expect(page.locator(".rdv .msg h4.dh1")).toHaveText("Trip");
  await expect(page.locator(".rdv-toc [data-read-h]")).toHaveText(["Trip", "Day 1"]);
  await expect(page.locator(".rdv-item.on .rdv-name")).toHaveText("trip.md");
  // Any other text file, as it is, read through the file viewer's reader; Listen reads it too.
  await cue.override("pick_file", () => "/Users/me/notes/list.txt");
  await cue.override("peek_file", ({ path }) => ({ path, kind: "text", text: "eggs\nmilk\n\n# not a heading", size: 30, modified_ms: 0 }));
  await page.locator("[data-read-pick]").click();
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("list.txt");
  await expect(page.locator(".rdv .rdv-text p")).toHaveText(["eggs\nmilk", "# not a heading"]);
  await expect(page.locator(".rdv .msg h4")).toHaveCount(0);
  await expect(page.locator(".rdv-head [data-listen]")).toBeVisible();
  // Not text: a line saying so, Open still there; no Listen.
  await cue.override("pick_file", () => "/Users/me/notes/archive.zip");
  await cue.override("peek_file", ({ path }) => ({ path, kind: "other", text: null, size: 4096, modified_ms: 0 }));
  await page.locator("[data-read-pick]").click();
  await expect(page.locator(".rdv .rdv-cant")).toHaveText("Cue can't show archive.zip here: it isn't text. Open shows it in its app.");
  await expect(page.locator(".rdv-head [data-listen]")).toHaveCount(0);
  await expect(page.locator(".rdv-head [data-reader-open]")).toBeVisible();
  // All three in Recent, newest on top.
  await expect(page.locator(".rdv-list > .rdv-item .rdv-name")).toHaveText(["archive.zip", "list.txt", "trip.md"]);
});

test("Ask in Read (#1016): the session that wrote the doc answers beside it, selected words go as a quote, Fresh instead hands the doc to a new session", async ({ cue, page }) => {
  const PATH = "/Users/me/code/agent-relay/docs/rollout-plan.md";
  await cue.open("board-waiting");
  await page.evaluate(() => ["cue.readRecent", "cue.readAsks", "cue.readSide"].forEach((k) => localStorage.removeItem(k)));
  await cue.override("read_doc", ({ path, cwd }, doc) => ({ path: path.startsWith("/") ? path : `${cwd}/${path}`, text: doc, modified_ms: 0 }), DOC);
  await cue.override("doc_writer", () => "relay");
  await cue.change((s, t) => { s.sessions.find((x) => x.session_id === "relay").thread.at(-1).text = t; }, REPLY);
  await page.locator('.nrow[data-big="n1"]').click();
  await page.locator('.active-pane a[data-path$="docs/rollout-plan.md"]').click();
  // Contents | Ask on the right, Contents first: Read's headings as before.
  await expect(page.locator(".rdv-stabs button.on")).toHaveText("Contents");
  await expect(page.locator(".rdv-toc [data-read-h]")).toHaveText(["Rollout plan", "Stage 1", "Stage 2"]);
  await page.locator('[data-read-side="ask"]').click();
  const asked = await cue.called("doc_writer");
  expect(asked.args.path).toBe(PATH);
  expect(asked.args.sids[0]).toBe("relay");
  await expect(page.locator(".rda-who")).toContainText("agent-relay wrote this");
  // Its chat shows in Ask, and a quick phrase goes to it naming the doc; your message reads as you asked it.
  await expect(page.locator(".rda-chat")).toContainText("The plan is in");
  await page.locator('.rda-foot [data-phrase="Summarize it"]').click();
  const sent = await cue.called("send_to_session", { sessionId: "relay" });
  expect(sent.args.text).toBe(`About the doc ${PATH}:\n\nSummarize it`);
  await expect(page.locator(".rda-chat .rda-you").last()).toHaveText(/^Summarize it/);
  // Words selected in the doc: right-click, Ask about this, and they go with the question as a quote.
  await page.evaluate(() => {
    const p = [...document.querySelectorAll(".rdv-scroll .msg p")].find((x) => x.textContent.includes("Paper accounts"));
    const r = document.createRange();
    r.selectNodeContents(p);
    getSelection().removeAllRanges();
    getSelection().addRange(r);
    p.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 200, clientY: 200 }));
  });
  await page.locator(".msg-menu [data-rd-ask]").click();
  await expect(page.locator(".rda-quote")).toContainText("Paper accounts only.");
  await page.locator(".rda-foot textarea").fill("why paper first?");
  await page.locator(".rda-foot textarea").press("Enter");
  await expect.poll(async () => (await cue.calls("send_to_session")).at(-1)?.args.text).toBe(`About the doc ${PATH}, where it says:\n> Paper accounts only.\n\nwhy paper first?`);
  await expect(page.locator(".rda-quote")).toHaveCount(0);
  await expect(page.locator(".rda-chat .rda-you .rda-qin").last()).toContainText("Paper accounts only.");
  // Fresh instead: the first question starts a session in the doc's folder, given the doc; later ones go to it.
  await cue.override("new_session", () => ({ session_id: "relay", detail: "Started claude" }));
  await page.locator('[data-read-ask-mode="fresh"]').click();
  await expect(page.locator(".rda-who")).toContainText("A new session reads the doc");
  await page.locator(".rda-foot textarea").fill("what's in stage 2?");
  await page.locator(".rda-foot [data-read-ask-send]").click();
  const fresh = await cue.called("new_session");
  expect(fresh.args.cwd).toBe("/Users/me/code/agent-relay");
  expect(fresh.args.message.startsWith(`Read the doc ${PATH}. `)).toBe(true);
  expect(fresh.args.message.endsWith("\n\nwhat's in stage 2?")).toBe(true);
  await expect(page.locator(".rda-who")).toContainText("was given this doc");
  // And back to the session that wrote it.
  await page.locator('[data-read-ask-mode="writer"]').click();
  await expect(page.locator(".rda-who")).toContainText("agent-relay wrote this");
});
