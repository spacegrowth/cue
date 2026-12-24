// The rest of the board: parking and resuming, stars, the project switcher, search, and
// Settings switches. Each checks the call the window made and what it shows once Cue's state comes back.
import { test, expect, pick } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();

test.describe("parking", () => {
  test("⋯ → Park parks the open session and it moves under Parked", async ({ cue, page }) => {
    await cue.open("board-waiting");
    await openCard(page, "n1");
    await page.locator('.active-pane [data-more="relay"]').click();
    await page.locator('[data-park-session="relay"]').click();
    await cue.called("park_session", { sessionId: "relay" });
    await expect(page.locator('.nrow[data-big="n1"]')).toHaveCount(0);
    await page.locator('[data-shelf="parked"]').click();
    await expect(page.locator('.prow.parked[data-session="relay"]')).toBeVisible();
  });

  test("↺ resumes a parked session and it's live again", async ({ cue, page }) => {
    await cue.open("parked-ended");
    await page.locator('[data-shelf="parked"]').click();
    await page.locator('[data-wake="guide"]').click();
    await cue.called("resume_parked", { sessionId: "guide" });
    await expect(page.locator('.prow.parked[data-session="guide"]')).toHaveCount(0);
    expect(await page.evaluate(() => state.sessions.some((s) => s.session_id === "guide"))).toBe(true);
  });

  test("↺ on a closed session resumes it", async ({ cue, page }) => {
    await cue.open("parked-ended");
    await page.locator('[data-shelf="closed"]').click();
    await page.locator('[data-wake="lost1"]').click();
    await cue.called("resume_closed", { sessionId: "lost1" });
  });
});

test.describe("the board", () => {
  test.beforeEach(async ({ cue }) => { await cue.open("board-waiting"); });

  test("☆ stars a session, and it's listed under Starred", async ({ cue, page }) => {
    await page.locator('.nrow[data-big="n3"] [data-star="sec"]').click();
    await cue.called("set_starred", { sessionId: "sec", on: true });
    await expect(page.locator('.nrow[data-big="n3"] [data-star="sec"]')).toHaveAttribute("aria-pressed", "true");
  });

  test("the project switcher shows one project's sessions only", async ({ page }) => {
    await pick(page, "agent-relay");
    await expect(page.locator(".pj-open").first()).toContainText("agent-relay");
    await expect(page.locator(".sec-waiting .nrow")).toHaveCount(1);
    await expect(page.locator('.nrow[data-big="n1"]')).toBeVisible();
  });

  test("/ searches everything Cue logged, and a found session opens", async ({ cue, page }) => {
    await page.keyboard.press("/");
    const find = page.locator('[data-text="find-live"]');
    await expect(find).toBeFocused();
    await expect(find).toHaveValue("");
    await find.pressSequentially("coupon");
    await cue.called("search", { q: "coupon" });
    await expect(page.getByText("checkout-flow").first()).toBeVisible();
  });

  // The window is drawn whole on every change: a bar an element a stretch made a busy board's bars most of
  // each draw (core/helpers.js bar). Its stretches are one masked layer a kind, and the one still going.
  test("a session's bar is a few elements however many stretches it had", async ({ cue, page }) => {
    await cue.change((st) => {
      const s = st.sessions.find((x) => x.session_id === "relay"), t = Date.now() - 1_800_000;
      s.segments = Array.from({ length: 300 }, (_, k) => ({ kind: k % 2 ? "working" : "waiting", start_ms: t + k * 5_990, end_ms: t + (k + 1) * 5_990 }));
      s.segments.push({ kind: "waiting", start_ms: t + 300 * 5_990, end_ms: null });
    });
    await openCard(page, "n1");
    const bar = page.locator(".ap-bar .bar");
    await expect(bar.locator("i")).toHaveCount(3);
    await expect(bar.locator("i.live")).toHaveCount(1);
    const spans = (cls) => bar.locator(`i.layer.${cls}`).evaluate((el) => ((el.style.maskImage || el.style.webkitMaskImage).match(/#000|rgb\(0, 0, 0\)/g) || []).length);
    expect(await spans("w")).toBe(300);   // each stretch is two opaque stops
    expect(await spans("z")).toBe(300);
  });
});

test.describe("Settings", () => {
  test.beforeEach(async ({ cue, page }) => { await cue.open("board-waiting"); await page.keyboard.press(","); });

  test("a switch saves its setting", async ({ cue, page }) => {
    await page.locator('.sheet [data-set="notify.decisions"]').click();
    await cue.called("set_setting", { key: "notify.decisions", value: false });
    await expect(page.locator('.sheet [data-set="notify.decisions"]')).toHaveAttribute("aria-checked", "false");
  });

  test("Dark saves the appearance and the window turns dark", async ({ cue, page }) => {
    await page.locator('.sheet [data-set="appearance.mode"][data-val=\'"dark"\']').click();
    await cue.called("set_setting", { key: "appearance.mode", value: "dark" });
    await expect.poll(() => page.evaluate(() => document.documentElement.dataset.theme || document.documentElement.className)).toMatch(/dark/);
  });

  test("a tab's own setting saves under its key", async ({ cue, page }) => {
    await page.locator('[data-act="set-tab"][data-tab="insights"]').click();
    await page.locator('.sheet [data-set="tips.on"]').click();
    await cue.called("set_setting", { key: "tips.on", value: false });
  });

  test("Get beta builds is off at first, saves its setting and looks again on beta", async ({ cue, page }) => {
    const beta = page.locator('.sheet [data-set="updates.beta"]');
    await expect(beta).toHaveAttribute("aria-checked", "false");
    await expect(page.locator(".sheet")).toContainText("You have the latest version.");
    await beta.click();
    await cue.called("set_setting", { key: "updates.beta", value: true });
    await expect(beta).toHaveAttribute("aria-checked", "true");
    await expect(page.locator(".sheet")).toContainText("Cue 0.1.87 is out. A beta build.");
    expect(await cue.calls("update_check")).toHaveLength(2);
  });

  test("Get beta builds with no beta out says the answer is stable's", async ({ cue, page }) => {
    await cue.open("board-waiting", { flags: "nobeta=1" });
    await page.keyboard.press(",");
    await page.locator('.sheet [data-set="updates.beta"]').click();
    await expect(page.locator(".sheet")).toContainText("You have the latest version. No beta is out right now, so this is the version everyone gets.");
  });

  test("Esc closes Settings", async ({ page }) => {
    await expect(page.locator(".sheet")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.locator(".sheet")).toHaveCount(0);
  });
});

// A waiting stretch wide enough for its stripes: striped, each one outlined at both its ends (core/helpers.js barLayerStyle's
// `--ends` over the layer's own top and bottom), as drawn.
test("a wide waiting stretch is striped and outlined at both its ends", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "relay"), t = Date.now() - 1_800_000, m = 60_000;
    const at = (kind, a, b) => ({ kind, start_ms: t + a * m, end_ms: b == null ? null : t + b * m });
    s.segments = [at("working", 0, 4), at("waiting", 4, 11), at("working", 11, 14), at("waiting", 14, 24), at("working", 24, 26), at("waiting", 26, 26.3), at("working", 26.3, null)];
  });
  await openCard(page, "n1");
  const striped = page.locator(".ap-bar .bar i.layer.z:not(.thin)");
  await expect(striped).toHaveCount(1);
  await expect(page.locator(".ap-bar .bar i.layer.z.thin")).toHaveCount(1);
  // Two stretches, each end a 1 px line of two stops.
  expect(((await striped.evaluate((el) => el.style.getPropertyValue("--ends"))).match(/var\(--accent\)/g) || []).length).toBe(8);
  expect(await striped.evaluate((el) => getComputedStyle(el).backgroundImage), "the ends drawn over the stripes").toMatch(/^linear-gradient\(.*repeating-linear-gradient/);
  await page.mouse.move(0, 0);
  const r = compareShot("bar-wide-waiting", await page.locator(".ap-bar").screenshot({ animations: "disabled" }));
  expect(r.baseline, "baseline for bar-wide-waiting").not.toBe("missing");
  expect(r.differ, "bar-wide-waiting: pixels that differ from tests/ui/baseline/bar-wide-waiting.png").toBe(0);
});

// A crew member's ask is answered on its row in the chat's agents list, not in the ask panel (world-team: hub asks).
test("a crew member's ask: its row under Needs you in the agents list, its question under it, Deny and Allow on the row; the box stays; no drawer", async ({ cue, page }) => {
  await cue.open("world-team");
  await page.locator('.nrow[data-big="n1793984390004"]').click();
  const list = page.locator(".ag-board");
  await expect(page.locator(".act-card"), "no ask panel of its own").toHaveCount(0);
  await expect(page.locator(".crew-tray"), "no crew drawer").toHaveCount(0);
  await expect(page.locator('textarea[data-text="s:lead"]'), "the lead's box stays").toBeVisible();
  await expect(list.locator(".ag-head"), "no head line: the Agents tab has the list").toHaveCount(0);
  // Handle it (the default): the reviews Cue settles itself are at work (Cue's), not Ready for you.
  await expect(list.locator(".ag-grp"), "no group headings").toHaveCount(0);
  await expect(list.locator(".ag-row").first(), "the one asking comes first").toHaveClass(/need/);
  const hub = list.locator(".ag-row.need");
  await expect(hub.locator(".bg-name")).toHaveText("hub");
  await expect(hub.locator(".bg-meta")).toHaveText("· crew · needs you");
  await expect(hub.locator(".ag-sl")).toContainText("cd src-tauri && cargo test --features ext");
  await expect(hub.locator(".ag-acts button")).toHaveText(["Deny", "Allow"]);
  await hub.locator('[data-act="allow"]').click();
  expect((await cue.called("respond", { id: "n1793984390004" })).args.decision.behavior).toBe("allow");
  await expect(list.locator(".ag-row.need")).toHaveCount(0);
});

test("a crew member's ask open while the lead asks too: the lead's own card stands under the chat, and its keys are that card's", async ({ cue, page }) => {
  await cue.open("world-team");
  await cue.change((st) => {
    const hub = st.items.find((i) => i.id === "n1793984390004");
    st.items.push({ ...hub, id: "own1", agent_id: "", agent_name: "", agent_pid: 0, tool_input: { command: "git push" }, created_ms: hub.created_ms + 1 });
  });
  await page.locator('.nrow[data-big="n1793984390004"]').click();
  await expect(page.locator(".act-card"), "the lead's own ask has its card").toContainText("git push");
  await expect(page.locator(".act-card [data-act='allow']")).toHaveAttribute("data-id", "own1");
  await expect(page.locator(".ag-board .ag-row.need"), "hub's ask stays on its row").toContainText("cargo test --features ext");
  await page.locator(".ap-chat").first().click({ position: { x: 20, y: 20 } });
  await page.keyboard.press("a");
  expect((await cue.called("respond", { id: "own1" })).args.decision.behavior).toBe("allow");
  expect(await cue.calls("respond"), "A answered the card shown, not hub's").toHaveLength(1);
  await expect(page.locator(".act-card")).toHaveCount(0);
  await expect(page.locator('textarea[data-text="s:lead"]'), "answered: the box is back, hub's ask still on its row").toBeVisible();
  await expect(page.locator(".ag-board .ag-row.need")).toHaveCount(1);
});

// How work goes out to a hosted lead's team (ui/team_send.js; world-team: lead "lead", its teammate hub asking).
test.describe("a hosted lead's crew: the Crew switch, /crew, a task dropped on the lead", () => {
  const TEAM_ASK = "n1793984390004";
  test.beforeEach(async ({ cue, page }) => {
    await cue.open("world-team");
    await openCard(page, TEAM_ASK);
    await page.locator('.ag-board .ag-row.need [data-act="allow"]').click();
    // The answer's state has come back (its draw lands now, not partway through a test's measuring).
    await page.waitForFunction((id) => !state.items.some((i) => i.id === id), TEAM_ASK);
  });
  /** Ask me: every review waits under Ready with its buttons (on Handle it, the default, Cue handles them itself). */
  const askMe = (cue) => cue.change((st) => { st.sessions.find((s) => s.session_id === "lead").crew_commit = "wait"; });
  // The lead's card under Sessions is drawn once its ask is answered (as team-handout waits for it).
  const drop = async (page, text) => (await page.locator(".working[data-session='lead']").waitFor(), page.evaluate((text) => {
    const dt = new DataTransfer();
    dt.setData("text/plain", text);
    const el = document.querySelector(".working[data-session='lead']");
    for (const type of ["dragover", "drop"]) el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }));
  }, text));

  test("Crew settings ▾ in the lead's head opens its three settings, each going to the lead; it's in ⋯ too", async ({ cue, page }) => {
    const chip = page.locator('.ap-head [data-crew-menu="head:lead"]');
    await page.locator('.stab[data-bg-tab="agents"]').click();
    await expect(page.locator(".ag-group [data-crew-menu]"), "not on the Agents tab's Crew line: in the head").toHaveCount(0);
    await expect(chip).toHaveText("Crew settings ▾");
    await expect(page.locator(".foot .team-sw, .foot [data-crew-menu]"), "nothing of the crew's on the box").toHaveCount(0);
    await chip.click();
    await page.locator('[data-team-sw="lead"][data-team-mode="off"]').click();
    expect((await cue.called("team_mode", { sessionId: "lead" })).args.mode).toBe("off");
    await expect(page.locator(".team-sw button.on").first()).toHaveText("Never");
    await expect(page.locator(".team-sw").nth(1).locator("button.on"), "Review: only if it changed files, the default").toHaveText("Only if it changed files");
    // Its four choices stay on one line, none cut off (the longest: "Only if it changed files").
    const fit = await page.locator(".team-sw").nth(1).evaluate((el) => ({ rows: new Set([...el.children].map((b) => b.offsetTop)).size, cut: [...el.children].some((b) => b.scrollWidth > b.clientWidth + 1) }));
    expect(fit, "one row, nothing cut").toEqual({ rows: 1, cut: false });
    if (process.env.SHOT_DIR) await page.locator(".crew-menu").screenshot({ path: `${process.env.SHOT_DIR}/crew-menu.png` });
    await page.locator('[data-crew-review="lead"][data-crew-mode="commit"]').click();
    await cue.called("crew_review", { sessionId: "lead", mode: "commit" });
    await expect(page.locator(".team-sw").nth(1).locator("button.on")).toHaveText("Never, just commit");
    await expect(page.locator(".crew-foot")).toContainText("committed to its branch as it finishes, with no review");
    await page.locator('[data-crew-commit="lead"][data-crew-mode="wait"]').click();
    expect((await cue.called("crew_commit", { sessionId: "lead" })).args.mode).toBe("wait");
    await expect(chip, "the chip names the settings, not the mode").toHaveText("Crew settings ▾");
    const menu = await page.locator(".crew-menu").boundingBox(), head = await chip.boundingBox();
    expect(menu.y, "it opens downward, under the Crew line").toBeGreaterThanOrEqual(head.y + head.height);
    await page.keyboard.press("Escape");
    await expect(page.locator(".crew-menu")).toHaveCount(0);
  });

  test("the agents list: a reviewed member's row opens its findings in place, one at a time, its buttons there, under the Reviews chip; › opens its own view", async ({ cue, page }) => {
    const list = page.locator(".ag-board");
    const handoff = list.locator(".ag-w", { hasText: "handoff" });
    // The reviewed ones are under Reviews (#1937: Working is the default).
    await list.locator(".ag-pick", { hasText: "Reviews" }).click();
    // Handle it (the default): Cue settles a review itself, so its row says what Cue does next, with no button of yours.
    await expect(handoff.locator(".bg-meta")).toHaveText("· crew · reviewed · Cue sends its fixes back");
    await expect(handoff.locator('[data-mt-act="fixes"], [data-mt-act="commit"]')).toHaveCount(0);
    // Ask me: each review waits on you, with its one button.
    await askMe(cue);
    await expect(handoff.locator(".bg-meta")).toHaveText("· crew · 2 findings · round 1");
    await expect(handoff.locator(".ag-acts [data-mt-act]"), "no button on the row: its findings have them").toHaveCount(0);
    await expect(handoff.locator(".ag-fx-lk"), "Review at its end, no second ›").toHaveText("Review");
    await expect(handoff.locator(".stx-chev")).toHaveCount(0);
    // docs's review says commit and lists only a note: a note needs no change, so Commit.
    const docs = list.locator(".ag-w", { hasText: "docs" });
    await expect(docs.locator(".bg-meta")).toHaveText("· crew · 1 note");
    await expect(docs.locator(".ag-acts [data-mt-act]")).toHaveCount(0);
    await expect(list.locator(".ag-w", { hasText: "skill" }), "done: not listed here").toHaveCount(0);
    await handoff.locator(".bg-name").click();
    await expect(handoff.locator(".mt-fx li")).toHaveCount(2);
    await expect(handoff.locator(".mt-fx li").first().locator("code")).toHaveText("hub/handoff.rs:40");
    await expect(handoff.locator(".mt-fx em").first()).toHaveText("should fix");
    await expect(handoff.locator(".ag-fx-acts button")).toHaveText(["Send fixes", "Commit", "Set aside"]);
    await docs.locator(".bg-name").click();
    await expect(handoff.locator(".ag-fx"), "one open at a time").toHaveCount(0);
    await expect(docs.locator(".mt-fx li")).toHaveCount(1);
    await docs.locator('.ag-fx-acts [data-mt-act="aside"]').click();
    expect((await cue.called("team_action", { action: "aside" })).args).toMatchObject({ sessionId: "lead", agent: "id-docs" });
    await expect(list.locator(".ag-w", { hasText: "skill" }), "done ones are the Agents tab's, not this list's").toHaveCount(0);
    // › goes where every agent's goes: its own view (what it was asked heads its chat), Diff and Stop at its foot.
    await cue.override("session_steps", ({ sessionId }, now) => {
      if (sessionId !== "lead") return { version: 0, turns: [] };
      const mate = (id, running) => ({ id, desc: id.slice(3), kind: "general-purpose", model: "", teammate: true, name: id.slice(3), step: "", started_ms: now - 9 * 60000, finished_ms: running ? 0 : now - 60000, last_ms: now - 60000, tokens: 0, running, more: 0, items: [{ t: "say", text: "On it.", at_ms: now - 8 * 60000 }] });
      return { version: 9, turns: [], helpers: [mate("id-rows", true), mate("id-handoff", false)] };
    }, Date.now());
    await expect(list.locator("[data-mt-more]"), "no menu on a started member's row").toHaveCount(0);
    await list.locator(".ag-pick", { hasText: "All" }).click();
    const rows = list.locator(".ag-w", { hasText: /^rows/ });
    await rows.locator(".ag-chev").click();
    await expect(page.locator(".ag-view-name")).toHaveText("rows");
    await page.locator('.bg-view-foot [data-mt-act="stop"]').click();
    expect((await cue.called("team_action", { action: "stop" })).args).toMatchObject({ sessionId: "lead" });
    await page.locator(".bg-view-head [data-helper-back]").click();
    await handoff.locator(".ag-chev").click();
    await expect(page.locator(".ag-view-name")).toHaveText("handoff");
    // What it changed is its Files tab, not a Diff button (#1149).
    await expect(page.locator('.bg-view-foot [data-mt-act="diff"]')).toHaveCount(0);
    await expect(page.locator('.ag-stabs [data-ag-tab="files"]')).toHaveCount(1);
    await page.locator(".bg-view-head [data-helper-back]").click();
    // Send fixes is in its findings, not on its row.
    await handoff.locator(".bg-name").click();
    await handoff.locator('.ag-fx-acts [data-mt-act="fixes"]').click();
    expect((await cue.called("team_action", { action: "fixes" })).args).toMatchObject({ sessionId: "lead", agent: "id-handoff" });
  });

  test("the Agents tab: the filter's chips (Working picked), the crew under its own line with its kind word, its done ones under the Done chip", async ({ page }) => {
    await page.locator('.stab[data-bg-tab="agents"]').click();
    const tab = page.locator(".bg-slot .ag-list");
    // The filter's chips over its groups (#1937), Working picked: no done ones until Done or All.
    await expect(tab.locator('.ag-pick[aria-pressed="true"]')).toHaveText(/^Working \d+$/);
    await tab.locator(".ag-pick", { hasText: "Reviews" }).click();
    await expect(tab.locator('.ag-group[data-key="agg:crew"] .ag-gn')).toHaveText("Crew");
    await expect(tab.locator(".ag-row", { hasText: "handoff" }).locator(".bg-meta")).toContainText("· crew ·");
    await expect(tab.locator(".ag-row", { hasText: "skill" }), "done: folded").toHaveCount(0);
    await tab.locator(".ag-pick", { hasText: "Done" }).click();
    await expect(tab.locator(".ag-row", { hasText: "skill" }).locator(".bg-meta")).toContainText("· crew ·");
    await expect(tab.locator(".ag-row:not(.ag-two) .bg-tail"), "one line a row: no latest step on it").toHaveCount(0);
  });

  // Since 4a46bf0b98 (#872) Cue's messages to a session are in its Activity tab, not its Chat: the request is there.
  test("Cue's review request is Cue's bubble in Activity, the review folded inside it, no card of its own", async ({ page }) => {
    await expect(page.locator(".cv-you:not(.cue-you)", { hasText: "Review your teammate" })).toHaveCount(0);
    await expect(page.locator(".cv-review, [data-crew-open]"), "no review cards").toHaveCount(0);
    await expect(page.locator(".ap-chat .cue-you"), "not in the chat").toHaveCount(0);
    await page.locator('.stab[data-bg-tab="activity"]').click();
    const asked = page.locator(".bg-slot .cue-you", { hasText: "Asked for handoff's review" });
    await expect(asked).toHaveCount(1);
    await expect(asked.locator(".mg-h")).toHaveText(/^Cue.*Crew$/);
    await expect(asked.locator(".mg-st")).toHaveText(/^\S+ ago$/);
    await expect(asked.locator(".mg-full")).toHaveCount(0);
    await asked.locator("[data-ask-open]").first().click();
    await expect(asked.locator("[data-ask-open]").first()).toHaveText("− What Cue sent");
    await expect(asked.locator(".mg-full", { hasText: "Review your teammate handoff's work" })).toHaveCount(1);
    await expect(asked.locator('[data-ask-open$=":review"]')).toHaveText(/^\+ handoff reviewed: /);
    await expect(page.locator(".cv-agent", { hasText: "Recommendation" }), "the review isn't a message of its own").toHaveCount(0);
  });

  test("a crew member's Diff opens its files over the page, as the Desk lists them, and you stay where you were (#976)", async ({ cue, page }) => {
    const agents = page.locator(".ag-board");
    await expect(agents.locator('.ag-w[data-key="ag:lead|id-hub"]')).toHaveCount(1);
    await expect(page.locator('[data-mt-act="diff"][data-mt-agent="id-hub"]'), "hub has no files Cue knows: no Diff").toHaveCount(0);
    // skill is done: not in the list above the box; the Agents tab has it, its Diff on its row.
    await expect(agents.locator('.ag-w[data-key="ag:lead|id-skill"]')).toHaveCount(0);
    await page.locator('.stab[data-bg-tab="agents"]').click();
    await page.locator('.bg-slot .ag-pick', { hasText: "Done" }).click();
    const tab = await page.locator(".stab.on").textContent();
    await page.locator(".bg-slot .ag-row", { hasText: "skill" }).locator('.ag-acts [data-mt-act="diff"]').click();
    expect((await cue.called("team_action", { action: "diff" })).args.agent).toBe("id-skill");
    const dov = page.locator(".dov");
    await expect(dov.locator(".dov-title")).toHaveText("skill");
    await expect(dov.locator(".dov-sub")).toHaveText("Diff so far");
    await expect(dov.locator(".dov-f .dov-p")).toHaveText(["skills/team/SKILL.md", "skills/team/review.md"]);
    // An added line ("a", as the overlay draws it: diff.js dvLines; ".add" matched nothing, as fa646d7cbe found).
    await expect(dov.locator(".dov-lines .a").first()).toBeVisible();
    await dov.locator(".dov-f").nth(1).click();
    await expect(dov.locator(".dov-fh .dov-p")).toHaveText("skills/team/review.md");
    // Never the Files tab under it: the tab you were on stays.
    await expect(page.locator(".stab.on")).toHaveText(tab);
    await page.keyboard.press("Escape");
    await expect(page.locator(".dov")).toHaveCount(0);
    await expect(page.locator(".stab.on")).toHaveText(tab);
  });

  test("what Cue will send the lead once it's free waits on the member's row, never in the chat; Skip takes a review off the queue", async ({ cue, page }) => {
    await cue.change((st) => {
      const lead = st.sessions.find((s) => s.session_id === "lead");
      lead.team.find((t) => t.name === "skill").state = "queued";
      Object.assign(lead.team.find((t) => t.name === "docs"), { commit_wait_ms: Date.now() - 60000, files: [] });
      st.review_queue = { lead: [{ exec: "team:lead:id-skill", name: "skill" }] };
    });
    const list = page.locator(".ag-board");
    await expect(page.locator(".cue-you", { hasText: /Will ask|asks its lead/ }), "nothing of it in the chat").toHaveCount(0);
    const skill = list.locator('.ag-w[data-key="ag:lead|id-skill"]');
    await expect(skill.locator(".bg-meta")).toHaveText(/review waits for the lead$/);
    const docs = list.locator('.ag-w[data-key="ag:lead|id-docs"]');
    await expect(docs.locator(".bg-meta")).toHaveText(/Cue asks its lead to commit it when it's free$/);
    await expect(list.locator(".ag-sl"), "one line per row").toHaveCount(0);
    await expect(docs.locator("button:not(.ag-chev)"), "nothing for you to press (› is its menu)").toHaveCount(0);
    await skill.locator('[data-act="unqueue-review"]').click();
    expect((await cue.called("unqueue_review")).args.exec).toBe("team:lead:id-skill");
  });

  test("/crew is one of the lead's commands, in Cue", async ({ page }) => {
    await page.locator('textarea[data-text="s:lead"]').fill("/cre");
    await expect(page.locator('.cmd-row[data-cmd-name="crew"]')).toContainText("in Cue");
  });

  test("a task that names a file a teammate changes says so, and Send anyway hands it out", async ({ cue, page }) => {
    await drop(page, "Fix ui/team.js and ui/board.js");
    await expect(page.locator(".ho .ho-f")).toHaveCount(2);
    await expect(page.locator(".ho .ho-by")).toHaveText("rows is changing it");
    await page.locator("[data-ho-go]", { hasText: "Send anyway" }).click();
    expect((await cue.called("team_hand_out", { sessionId: "lead" })).args.text).toBe("Fix ui/team.js and ui/board.js");
    await expect(page.locator(".ho")).toHaveCount(0);
  });

  test("a task with nothing taken is Hand out; Cancel drops it", async ({ cue, page }) => {
    await drop(page, "Add a line to notes/c.txt");
    await expect(page.locator("[data-ho-go]")).toHaveText("Hand out");
    await page.locator("[data-ho-cancel]").click();
    await expect(page.locator(".ho")).toHaveCount(0);
    expect(await cue.calls("team_hand_out")).toHaveLength(0);
  });
});

test("a restart opens where you were: Desk and Read come back, not the Board", async ({ cue, page }) => {
  await cue.open("world-team");
  for (const v of ["desk", "read"]) {
    await page.locator(`#app .switch-view [data-view="${v}"]`).click();
    await expect(page.locator(`#app .switch-view [data-view="${v}"]`)).toHaveClass(/\bon\b/);
    await page.reload();
    await expect(page.locator(`#app .switch-view [data-view="${v}"]`), `${v} after a restart`).toHaveClass(/\bon\b/);
  }
});

// #259: a card's leading marks each in a color of their own, in both themes: the Desk's
// session or crew mark (accent), never the name's color. Since cbf06d50d7 a Desk's sessions have no cards on the Board
// at all (the out-of-usage one's on the ground went too): the mark shows on the Board only on a starred Desk
// session's row in the Starred drawer (board-desk-cards.spec.mjs), so the color is checked there.
for (const scheme of ["light", "dark"]) {
  test(`a card's Desk mark has a color of its own (${scheme})`, async ({ cue, page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await cue.open("desk");
    await cue.change((st, T) => { for (const sid of ["host", "site"]) st.sessions.find((s) => s.session_id === sid).starred_ms = T; }, Date.now());
    await page.evaluate(() => { try { localStorage.setItem("cue.drawer", "starred"); } catch {} });
    await page.locator('#app .switch-view [data-view="board"]').click();
    await expect(page.locator(".sec-starred [data-session] .dk-name-ic")).toHaveCount(2);
    const marks = await page.evaluate(() => [...document.querySelectorAll(".sec-starred [data-session] .tl-top")].map((h) => {
      const c = (e) => getComputedStyle(e).color;
      return { mark: c(h.querySelector(".dk-name-ic")), name: c(h.querySelector(".tl-name")), dots: h.querySelectorAll(".pdot").length };
    }));
    expect(marks.length).toBe(2);
    const accent = await page.evaluate(() => { const e = document.createElement("i"); e.style.color = "var(--accent)"; document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c; });
    for (const m of marks) {
      expect(m.mark).toBe(accent);
      expect(m.mark, "not the name's color").not.toBe(m.name);
      expect(m.dots).toBe(0);   // no project dot before the name (#848)
    }
  });
}

test("a session's card under Sessions ends with its size · cache, no bar (#423, #592)", async ({ cue, page }) => {
  await cue.open("board-waiting");
  const card = page.locator(".working[data-session]").first();
  const sid = await card.getAttribute("data-session");
  await cue.change((st, id) => { st.insight = { ...(st.insight || {}), [id]: { tokens: 126000, until_ms: Date.now() + 52 * 60000 - 2000 } }; }, sid);
  const line = page.locator(`.working[data-session="${sid}"] .dk-size`);
  await expect(line).toHaveText("126k · cache 52m");
  await expect(line.locator(".dk-meter")).toHaveCount(0);
});

test.describe("Settings → Privacy", () => {
  test("your names and emails save as a list, one per line or comma-separated, and load back (#595)", async ({ cue, page }) => {
    await cue.open("board-waiting");
    await page.keyboard.press(",");
    const box = page.locator(".sheet [data-owner-names]");
    await expect(box).toHaveValue("");
    await box.fill("Pat Example\npat@example.com, Pat E.\n\n");
    await box.blur();
    await cue.called("set_setting", { key: "owner.names", value: ["Pat Example", "pat@example.com", "Pat E."] });
    await page.keyboard.press("Escape");
    await page.keyboard.press(",");
    await expect(page.locator(".sheet [data-owner-names]")).toHaveValue("Pat Example\npat@example.com\nPat E.");
    await expect(page.locator(".sheet [title]")).toHaveCount(0);
  });

  test("what Cue finds by itself shows read-only under the field, which stays for extras (#595)", async ({ cue, page }) => {
    await cue.open("board-waiting");
    await cue.override("push_words_found", () => ({ mine: ["Pat Example", "pat@example.com"], projects: ["acme-secret"] }));
    await page.keyboard.press(",");
    const line = page.locator(".sheet [data-found-words]");
    await expect(line).toHaveText("Cue also keeps out: Pat Example, pat@example.com; in public projects, acme-secret");
    await cue.called("push_words_found");
    await expect(line.locator("input, textarea")).toHaveCount(0);
    await expect(page.locator(".sheet [data-owner-names]")).toHaveValue("");
    await expect(page.locator(".sheet [title]")).toHaveCount(0);
  });

  test("with nothing found, no line shows (#595)", async ({ cue, page }) => {
    await cue.open("board-waiting");
    await page.keyboard.press(",");
    await expect(page.locator(".sheet [data-owner-names]")).toBeVisible();
    await expect(page.locator(".sheet [data-found-words]")).toHaveCount(0);
  });
});
