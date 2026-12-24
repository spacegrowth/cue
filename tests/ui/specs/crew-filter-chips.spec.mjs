// #1937: a lead with many crew showed every reviewed member above the box, over the few at work, under "Hide 10", with
// its finished ones under a separate "4 done ›". Now the rows above the box have a line of chips (Working, Reviews,
// Done, All; Working by default) and a quiet Hide that folds it all to one line; the Agents tab has the same chips over
// its groups, and a group's "· N at work" counts only the ones at work, not the reviewed ones.
import { test, expect } from "./cue.mjs";

/** Lead "lead"'s crew: 7 reviewed (findings, "send fixes", one round in), 3 at work, 4 committed in the last hour. */
const crew = (cue) => cue.change((st) => {
  const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
  st.items = st.items.filter((i) => i.session_id !== "lead");
  const m = (name, state, o = {}) => ({ agent_id: `id-${name}`, call: `call-${name}`, name, state, started_ms: t - 30 * 60000, ended_ms: state === "working" ? 0 : t - 10 * 60000,
    files: ["src/x.rs"], summary: "", step: state === "working" ? "Reading the parser" : "", what: `the ${name} part`, asked: "Do your part.", ...o });
  const finding = (i) => ({ title: `Finding ${i}`, body: "Fix it.", severity: "medium" });
  s.team = [
    ...["smtp-client", "imap-sync", "dns-cache", "tls-setup", "auth-flow", "rate-limit", "log-rotate"].map((n) => m(n, "reviewed", { findings: [1, 2, 3].map(finding), recommendation: "send fixes", fix_rounds: 1, review: "Three things to fix." })),
    ...["parser", "lexer", "printer"].map((n) => m(n, "working")),
    ...["docs-a", "docs-b", "docs-c", "docs-d"].map((n) => m(n, "committed")),
  ];
});
const REVIEWED = ["smtp-client", "imap-sync", "dns-cache", "tls-setup", "auth-flow", "rate-limit", "log-rotate"];
const WORKING = ["parser", "lexer", "printer"], DONE = ["docs-a", "docs-b", "docs-c", "docs-d"];
const names = (box) => box.locator(".ag-row .bg-name");
const chip = (box, w) => box.locator(".ag-pick", { hasText: w });

test.beforeEach(async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue);
  await page.evaluate(() => openSession("lead"));
});

test("the box shows who's working by default, and a chip each for the rest", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  await expect(box.locator(".ag-pick")).toHaveText(["Working 3", "Reviews 7", "Done 4", "All 14"]);
  await expect(chip(box, "Working")).toHaveAttribute("aria-pressed", "true");
  await expect(box.locator('.ag-pick[aria-pressed="true"]')).toHaveCount(1);
  await expect(names(box)).toHaveText(WORKING);
  await expect(box.locator(".ag-hide")).toHaveText("Hide");
  await expect(box, "no separate done fold any more").not.toContainText("done ›");
  await chip(box, "Reviews").click();
  await expect(names(box)).toHaveText(REVIEWED);
  await expect(box.locator(".ag-row").first()).toContainText("3 findings · round 2");
  await chip(box, "Done").click();
  await expect(names(box)).toHaveText(DONE);
  await chip(box, "All").click();
  await expect(names(box), "ten at most on the box (#1953)").toHaveCount(10);
  await expect(chip(box, "All")).toHaveAttribute("aria-pressed", "true");
  for (const w of ["Working", "Reviews", "Done", "All"]) {
    await chip(box, w).click();
    await expect(box.locator("[title]"), `no hover text under ${w}`).toHaveCount(0);
  }
});

test("Hide folds the list to one line; a click opens it again on the same chip", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Reviews").click();
  await box.locator(".ag-hide").click();
  await expect(box.locator(".ag-pick")).toHaveCount(0);
  await expect(names(box)).toHaveCount(0);
  await expect(box.locator(".ag-fold")).toHaveText("Reviews 7 · 3 working · 4 done ›");
  await expect(box.locator(".ag-fold .ag-fold-on")).toHaveText("Reviews 7");
  await box.locator(".ag-fold").click();
  await expect(chip(box, "Reviews")).toHaveAttribute("aria-pressed", "true");
  await expect(names(box)).toHaveText(REVIEWED);
  await chip(box, "Working").click();
  await box.locator(".ag-hide").click();
  await expect(box.locator(".ag-fold")).toHaveText("Working 3 · 7 to review · 4 done ›");
});

test("the pick stays when the crew changes; an empty pick says so in one quiet line", async ({ cue, page }) => {
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Done").click();
  // A new member starts and one more review comes back: the pick doesn't move.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
    s.team.push({ agent_id: "id-new", call: "call-new", name: "new-one", state: "working", started_ms: t - 60000, ended_ms: 0, files: [], summary: "", step: "Starting", what: "more", asked: "More." });
    const p = s.team.find((m) => m.name === "parser");
    Object.assign(p, { state: "reviewed", ended_ms: t - 1000, findings: [{ title: "One", body: "Fix.", severity: "low" }], recommendation: "send fixes", fix_rounds: 1 });
  });
  await expect(box.locator(".ag-pick")).toHaveText(["Working 3", "Reviews 8", "Done 4", "All 15"]);
  await expect(chip(box, "Done")).toHaveAttribute("aria-pressed", "true");
  await expect(names(box)).toHaveText(DONE);
  // Nobody at work: Working says so.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").team.forEach((m) => { if (m.state === "working") { m.state = "committed"; m.ended_ms = Date.now() - 1000; } }); });
  await chip(box, "Working").click();
  await expect(chip(box, "Working")).toHaveText("Working 0");
  await expect(names(box)).toHaveCount(0);
  await expect(box.locator(".ag-none")).toHaveText("Nobody at work.");
});

test("one asking you shows under every chip, first, and leads the folded line", async ({ cue, page }) => {
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    Object.assign(s.team.find((m) => m.name === "lexer"), { needs: "Which branch should I use?" });
  });
  const box = page.locator(".active-pane .ag-board");
  const asking = box.locator(".ag-row.need .bg-name");
  await expect(asking).toHaveText(["lexer"]);
  for (const w of ["Working", "Reviews", "Done", "All"]) {
    await chip(box, w).click();
    await expect(asking, `asking under ${w}`).toHaveText(["lexer"]);
    await expect(names(box).first()).toHaveText("lexer");
  }
  await box.locator(".ag-hide").click();
  await expect(box.locator(".ag-fold .ag-nu")).toHaveText("1 needs you");
  await expect(box.locator(".ag-fold")).toHaveText(/^1 needs you · All 13 · /);
});

test("the Agents tab has the same chips, its own pick, and counts only the ones at work", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Reviews").click();
  await page.locator('.stab[data-bg-tab="agents"]').click();
  const tab = page.locator(".bg-slot .ag-list");
  await expect(tab.locator(".ag-pick")).toHaveText(["Working 3", "Reviews 7", "Done 4", "All 14"]);
  await expect(chip(tab, "Working"), "its own pick, not the box's").toHaveAttribute("aria-pressed", "true");
  await expect(tab.locator(".ag-counts")).toHaveCount(0);
  await expect(tab.locator('.ag-group[data-key="agg:crew"] .ag-gw')).toHaveText("· 3 at work");
  await expect(names(tab)).toHaveText(WORKING);
  await expect(tab, "no done fold under a chip").not.toContainText("done ›");
  await chip(tab, "Reviews").click();
  await expect(names(tab)).toHaveText(REVIEWED);
  await chip(tab, "Done").click();
  await expect(names(tab)).toHaveText(DONE);
  await chip(tab, "All").click();
  await expect(names(tab)).toHaveCount(14);
  await expect(page.locator(".active-pane .ag-board [title], .bg-slot .ag-list [title]")).toHaveCount(0);
});

test("the chips are buttons you can reach with the keyboard, and keep the focus as the list redraws", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  const reviews = chip(box, "Reviews");
  await expect(reviews).toHaveJSProperty("tagName", "BUTTON");
  await reviews.focus();
  await page.keyboard.press("Enter");
  await expect(chip(box, "Reviews")).toHaveAttribute("aria-pressed", "true");
  await expect(names(box)).toHaveText(REVIEWED);
  await expect(page.locator(":focus")).toHaveAttribute("data-ag-val", "reviews");
  await page.keyboard.press("Tab");
  await expect(page.locator(":focus")).toHaveAttribute("data-ag-val", "done");
  await page.keyboard.press("Space");
  await expect(names(box)).toHaveText(DONE);
  await expect(page.locator(":focus")).toHaveAttribute("data-ag-val", "done");
});

test("a review whose findings you opened stays listed under Working, not counted there, and not twice under Reviews", async ({ cue, page }) => {
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").crew_commit = "wait"; });
  await page.evaluate(() => { mateFxOpen.set("lead", "lead|id-smtp-client"); renderMain(); });
  const box = page.locator(".active-pane .ag-board");
  await expect(chip(box, "Working")).toHaveText("Working 3");
  await expect(names(box)).toHaveText(["smtp-client", ...WORKING]);
  await expect(box.locator(".ag-fx")).toHaveCount(1);
  await chip(box, "Reviews").click();
  await expect(names(box)).toHaveText(REVIEWED);
  await chip(box, "All").click();
  await expect(names(box), "ten at most on the box (#1953)").toHaveCount(10);
  await expect(box.locator(".ag-all")).toHaveText("See all 14 in Agents ›");
  await expect(box.locator(".ag-row .bg-name", { hasText: "smtp-client" })).toHaveCount(1);
});

test("a chip closes an open › menu, the shown row's and another chat's alike; the list isn't stuck", async ({ cue, page }) => {
  const box = page.locator(".active-pane .ag-board");
  // parser's menu, open on its row under Working: Working again closes it, the row stays.
  await page.evaluate(() => { mateMenu = "lead|id-parser"; renderMain(); });
  await expect(box.locator(".ag-w", { hasText: "parser" }).locator(".mt-menu")).toHaveCount(1);
  await chip(box, "Working").click();
  await expect(box.locator(".mt-menu")).toHaveCount(0);
  expect(await page.evaluate(() => mateMenu)).toBeNull();
  await expect(names(box)).toHaveText(WORKING);
  // smtp-client's, under Reviews: Done closes it, and the list moves.
  await chip(box, "Reviews").click();
  await page.evaluate(() => { mateMenu = "lead|id-smtp-client"; renderMain(); });
  await expect(box.locator(".ag-w", { hasText: "smtp-client" }).locator(".mt-menu")).toHaveCount(1);
  await chip(box, "Done").click();
  await expect(box.locator(".mt-menu")).toHaveCount(0);
  expect(await page.evaluate(() => mateMenu)).toBeNull();
  await expect(names(box)).toHaveText(DONE);
  await chip(box, "Reviews").click();
  await expect(box.locator(".mt-menu"), "not open again when its row comes back").toHaveCount(0);
  // mateMenu is one global: one member's menu open at a time, whichever chat. team.js closes it on any click but its
  // name; a chip is no exception, so another chat's menu doesn't stay open unseen behind this chat's chips.
  await cue.change((st) => {
    const lead = st.sessions.find((x) => x.session_id === "lead");
    st.sessions.push({ ...JSON.parse(JSON.stringify(lead)), session_id: "lead2", name: "second lead" });
  });
  await page.evaluate(() => { mateMenu = "lead2|id-parser"; renderMain(); });
  await chip(box, "Working").click();
  expect(await page.evaluate(() => mateMenu)).toBeNull();
  await page.evaluate(() => openSession("lead2"));
  await expect(page.locator(".active-pane .ag-board .mt-menu")).toHaveCount(0);
  await expect(page.locator(".active-pane .ag-board .ag-row .bg-name")).toHaveText(WORKING);
});

test("Enter on a chip with a menu open: the menu closes and the focus stays on the picked chip", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Reviews").click();
  await page.evaluate(() => { mateMenu = "lead|id-smtp-client"; renderMain(); });
  await expect(box.locator(".mt-menu")).toHaveCount(1);
  await chip(box, "Reviews").focus();
  await page.keyboard.press("Enter");
  await expect(box.locator(".mt-menu")).toHaveCount(0);
  expect(await page.evaluate(() => mateMenu)).toBeNull();
  await expect(page.locator(":focus")).toHaveAttribute("data-ag-val", "reviews");
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await expect(page.locator(":focus"), "still there after every redraw").toHaveAttribute("data-ag-val", "reviews");
  // And moving on by keyboard from there, with a menu open again.
  await page.evaluate(() => { mateMenu = "lead|id-smtp-client"; renderMain(); });
  await chip(box, "Reviews").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(names(box)).toHaveText(DONE);
  await expect(page.locator(":focus")).toHaveAttribute("data-ag-val", "done");
});

test("a chip never pulls focus: a mouse click leaves it where it was, and focus moved on right after stays put", async ({ page }) => {
  const box = page.locator(".active-pane .ag-board");
  // A click on a chip that didn't have focus: the list switches, nothing gets focus from it.
  await page.evaluate(() => document.activeElement?.blur());
  await page.evaluate(() => document.querySelector('.active-pane .ag-board [data-ag-val="reviews"]').dispatchEvent(new MouseEvent("click", { bubbles: true })));
  await expect(names(box)).toHaveText(REVIEWED);
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  expect(await page.evaluate(() => !!document.activeElement?.closest?.("[data-ag-pick]")), "no chip took focus").toBe(false);
  // Enter on a chip with a menu open, then focus moved to Hide in the same turn: Hide keeps it.
  await page.evaluate(() => { mateMenu = "lead|id-smtp-client"; renderMain(); });
  await chip(box, "Reviews").focus();
  await page.evaluate(() => {
    const c = document.querySelector('.active-pane .ag-board [data-ag-val="done"]');
    c.focus();
    c.click();
    document.querySelector(".active-pane .ag-board .ag-hide").focus();
  });
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await expect(page.locator(":focus")).toHaveClass(/ag-hide/);
  expect(await page.evaluate(() => mateMenu)).toBeNull();
});

test("a chip pressed just before switching chats: no error, and focus doesn't jump into the other chat's chips", async ({ cue, page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "lead"); st.sessions.push({ ...JSON.parse(JSON.stringify(s)), session_id: "lead2" }); });
  await page.evaluate(() => {
    const c = document.querySelector('.active-pane .ag-board [data-ag-val="reviews"]');
    c.focus();
    c.click();
    openSession("lead2");
  });
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await expect(page.locator(".active-pane .ag-board [aria-pressed=true]")).toHaveText(/^Working/);
  expect(await page.evaluate(() => document.activeElement?.closest?.("[data-ag-pick]")?.dataset.agPick || ""), "no lead2 chip took focus").not.toBe("lead2|box");
  expect(errors).toEqual([]);
});

test("one waiting on you and one Cue settles are both reviews, in one count", async ({ cue, page }) => {
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    // log-rotate's clean work: Cue commits it to its branch by itself (Handle it, the default).
    Object.assign(s.team.find((m) => m.name === "log-rotate"), { findings: [], recommendation: "commit", fix_rounds: 0 });
  });
  const groups = await page.evaluate(() => ["smtp-client", "log-rotate"].map((n) => mateGroup("lead", sessionOf("lead").team.find((m) => m.name === n))));
  expect(groups, "one waits on you, one Cue settles").toEqual(["ready", "cue"]);
  const box = page.locator(".active-pane .ag-board");
  await expect(box.locator(".ag-pick")).toHaveText(["Working 3", "Reviews 7", "Done 4", "All 14"]);
  await chip(box, "Reviews").click();
  await expect(names(box)).toHaveText(REVIEWED);
  await expect(box.locator(".ag-w", { hasText: "log-rotate" }).locator(".bg-meta")).toContainText("reviewed · Cue commits it");
  await page.locator('.stab[data-bg-tab="agents"]').click();
  const tab = page.locator(".bg-slot .ag-list");
  await expect(chip(tab, "Reviews")).toHaveText("Reviews 7");
  await expect(tab.locator('.ag-group[data-key="agg:crew"] .ag-gw')).toHaveText("· 3 at work");
});

test("the Agents tab lists one asking you under every chip, says so in red, and doesn't count it", async ({ cue, page }) => {
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "lead").team.find((m) => m.name === "lexer"), { needs: "Which branch?" }); });
  await page.locator('.stab[data-bg-tab="agents"]').click();
  const tab = page.locator(".bg-slot .ag-list");
  await expect(tab.locator(".ag-picks .ag-nu")).toHaveText("1 asks you");
  await expect(tab.locator(".ag-pick")).toHaveText(["Working 2", "Reviews 7", "Done 4", "All 13"]);
  for (const w of ["Working", "Reviews", "Done", "All"]) {
    await chip(tab, w).click();
    await expect(tab.locator(".ag-row.need .bg-name"), `asking under ${w}`).toHaveText(["lexer"]);
    await expect(names(tab).first()).toHaveText("lexer");
    await expect(tab.locator("[title]"), `no hover text under ${w}`).toHaveCount(0);
  }
});

test("each chat keeps its own pick", async ({ cue, page }) => {
  await cue.change((st) => {
    const lead = st.sessions.find((x) => x.session_id === "lead");
    st.sessions.push({ ...JSON.parse(JSON.stringify(lead)), session_id: "lead2", name: "second lead" });
  });
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Reviews").click();
  await page.evaluate(() => openSession("lead2"));
  await expect(page.locator(".active-pane .ag-board .ag-pick", { hasText: "Working" })).toHaveAttribute("aria-pressed", "true");
  await page.locator(".active-pane .ag-board .ag-pick", { hasText: "Done" }).click();
  await page.evaluate(() => openSession("lead"));
  await expect(page.locator(".active-pane .ag-board .ag-pick", { hasText: "Reviews" })).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".active-pane .ag-board .ag-row .bg-name")).toHaveText(REVIEWED);
  await page.evaluate(() => openSession("lead2"));
  await expect(page.locator(".active-pane .ag-board .ag-pick", { hasText: "Done" })).toHaveAttribute("aria-pressed", "true");
});

test("an empty pick says so: no reviews waiting, nothing done in the last hour, and the tab's nothing done yet", async ({ cue, page }) => {
  const box = page.locator(".active-pane .ag-board");
  await chip(box, "Reviews").click();
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").team.forEach((m) => { if (m.state === "reviewed") { m.state = "committed"; m.ended_ms = Date.now() - 1000; } }); });
  await expect(chip(box, "Reviews"), "the picked chip stays, at 0").toHaveText("Reviews 0");
  await expect(box.locator(".ag-none")).toHaveText("No reviews waiting.");
  await chip(box, "Done").click();
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").team.forEach((m) => { if (m.state === "committed") m.ended_ms = Date.now() - 2 * 3600000; }); });
  await expect(chip(box, "Done")).toHaveText("Done 0");
  await expect(box.locator(".ag-none")).toHaveText("Nothing done in the last hour.");
  await page.locator('.stab[data-bg-tab="agents"]').click();
  const tab = page.locator(".bg-slot .ag-list");
  await chip(tab, "Done").click();
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.team = s.team.filter((m) => m.state === "working"); });
  await expect(chip(tab, "Done")).toHaveText("Done 0");
  await expect(tab.locator(".ag-none")).toHaveText("Nothing done yet.");
});

test("one crew member that just finished, alone on the box: no chips, its own 1 done ›", async ({ cue, page }) => {
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.team = s.team.filter((m) => m.name === "docs-a"); });
  const box = page.locator(".active-pane .ag-board");
  await expect(box.locator(".ag-pick")).toHaveCount(0);
  await expect(box.locator(".ag-hide")).toHaveCount(0);
  await expect(names(box)).toHaveCount(0);
  await expect(box.locator(".ag-fold")).toHaveText("1 done ›");
  await box.locator(".ag-fold").click();
  await expect(names(box)).toHaveText(["docs-a"]);
  await expect(box.locator(".ag-fold")).toHaveText("Hide 1 done");
});

test("the mini window's chat has the same chips, and they work there", async ({ cue, page }) => {
  await cue.openMini("world-team", "notch");
  await crew(cue);
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  const box = page.locator(".m-chat .ag-board");
  await expect(box.locator(".ag-pick")).toHaveText(["Working 3", "Reviews 7", "Done 4", "All 14"]);
  await expect(names(box)).toHaveText(WORKING);
  await chip(box, "Reviews").click();
  await expect(chip(box, "Reviews")).toHaveAttribute("aria-pressed", "true");
  await expect(names(box)).toHaveText(REVIEWED);
  await box.locator(".ag-hide").click();
  await expect(box.locator(".ag-fold")).toHaveText("Reviews 7 · 3 working · 4 done ›");
});
