// The Loop video: a nightly loop runs the shop's checks, finds problems, tells the Desk; the lead files the worst one,
// a session fixes it, it lands and you check it. Cue's own window on made-up projects (world.mjs). Frames go to
// $FRAMES/loop; with SHOTS set, a still at each step goes there too.
import { test, openDesk } from "../../tests/ui/specs/cue.mjs";
import { film, stage, caption, poster, press, pause } from "./film.mjs";
import { shopWorld } from "./world.mjs";

const FRAMES = process.env.FRAMES || "/tmp/cue-site-videos";
const shot = async (page, name) => { if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/loop-${name}.png` }); };

/** The saved loops (Loops' list): the sweep, and two others that make it look like a Mac in use. */
const LOOPS = (now) => [
  { id: "lsweep", project: "shopfront", name: "Nightly bug sweep", summary: "Tries the shop the way a customer does and tells the Desk what's broken. It doesn't fix anything.",
    plan: ["Run the end-to-end tests", "Walk through search, cart and checkout", "Report each problem to the Desk"], goal: "Find problems in the shop; report them, don't fix them",
    done_when: "Every page was tried", check_cmd: "", report: true, max_rounds: 1, on_green: "wait", time_min: 30, spend_usd: 3,
    schedule: { every: "daily", at_min: 120, day: 0, at_ms: 0, paused: false }, cwd: "/work/shopfront", session_id: null, reviewer_model: null, created_ms: now - 9 * 86400000, updated_ms: now - 86400000, data: {} },
  { id: "lgreen", project: "orders-api", name: "Keep main green", summary: "Runs the tests on main each morning and fixes what broke.", goal: "Keep main's tests passing", done_when: "cargo test passes",
    check_cmd: "cargo test", max_rounds: 3, on_green: "commit", time_min: 30, spend_usd: 3, schedule: { every: "daily", at_min: 360, day: 0, at_ms: 0, paused: false },
    cwd: "/work/orders-api", session_id: null, reviewer_model: null, created_ms: now - 20 * 86400000, updated_ms: now - 2 * 86400000, data: {} },
  { id: "ldeps", project: "shopfront", name: "Weekly package check", summary: "Updates packages that are behind if the tests still pass.", goal: "Update outdated packages; keep the tests green", done_when: "npm test passes",
    check_cmd: "npm test", max_rounds: 2, on_green: "wait", time_min: 20, spend_usd: 2, schedule: { every: "weekly", at_min: 180, day: 1, at_ms: 0, paused: false },
    cwd: "/work/shopfront", session_id: null, reviewer_model: null, created_ms: now - 40 * 86400000, updated_ms: now - 6 * 86400000, data: {} },
];
const FOUND = [
  "high | The cart total ignores the coupon after you change the quantity | where: src/cart/total.ts, the total is worked out again without the coupon | fix: apply the coupon in the same place as the quantity",
  "medium | The order email shows the price before the discount | where: src/email/order.ts",
  "low | Search keeps the last query after you clear the box | where: src/search/box.ts",
];

/** The runs, as Cue sends them: the sweep's tonight (`found` so far, its `status`), and the others' last ones. */
const RUNS = (now, found, status) => {
  const run = (r) => ({ head: "", base: null, changes: null, commit: "", kept: "", resume_ms: null, why: "", step: "", branch: "", time_min: 30, spend_usd: 3, ended_ms: null, ...r });
  const done = (id, loop_id, project, cwd, check_cmd, at, said, extra = {}) => run({ id, loop_id, session_id: "", project, cwd, check_cmd, max_rounds: 3, on_green: "commit", status: "committed", round: 1,
    rounds: [{ n: 1, started_ms: at, checked_ms: at + 6 * 60000, pass: true, exit: 0, passed: 48, failed: 0, tail: "", check_ms: 41000, notes: "", said }], created_ms: at, updated_ms: at + 9 * 60000, ended_ms: at + 9 * 60000, ...extra });
  const t0 = now - 6 * 60000;
  return [
    run({ id: "rsweep", loop_id: "lsweep", session_id: "sweep", project: "shopfront", cwd: "/work/shopfront", goal: "Find problems in the shop; report them, don't fix them", report: true, check_cmd: "",
      status, round: 1, max_rounds: 1, step: status === "working" ? "walking through checkout" : "", clock_ms: 6 * 60000, spent_usd: 0.8,
      waiting_on: status === "working" && !found.length ? "npm run e2e" : "", waiting_ms: status === "working" && !found.length ? now - 2 * 60000 : 0,
      why: status === "reported" ? `Told the Desk lead: ${found.length} problems.` : "",
      rounds: [{ n: 1, started_ms: t0, checked_ms: null, pass: null, exit: null, passed: null, failed: null, tail: "", check_ms: 0, notes: "", found, ...(status === "reported" ? { said: "Swept the shop: three problems, below." } : {}) }],
      created_ms: t0, updated_ms: now, ended_ms: status === "reported" ? now : null }),
    done("rgreen", "lgreen", "orders-api", "/work/orders-api", "cargo test", now - 11 * 3600000, "Main was green: nothing to fix."),
    done("rdeps", "ldeps", "shopfront", "/work/shopfront", "npm test", now - 6 * 86400000, "Updated 3 packages; the tests pass.", { on_green: "wait" }),
  ];
};

test("a Loop", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const now = await page.evaluate(() => Date.now());
  await cue.override("loops_list", (a, src) => (0, eval)(src), `(${LOOPS.toString()})(${now})`);
  await cue.override("loop_runs", (a, src) => (0, eval)(src), `(${RUNS.toString()})(${now}, [], "working")`);
  await cue.change(shopWorld, now);
  await cue.change((st) => {
    const t = Date.now();
    st.sessions.push({ ...st.sessions[0], session_id: "sweep", name: "nightly-bug-sweep", since_ms: t - 6 * 60000, state: "working", doing: "Walking through checkout", doing_ms: t - 60000, hosted: true,
      thread: [
        { at_ms: t - 6 * 60000, role: "you", text: "Find problems in the shop; report them, don't fix them. Try it the way a customer does: search, cart, checkout." },
        { at_ms: t - 5 * 60000, role: "agent", text: "Started the shop on a test server. Running the end-to-end tests first, then I'll walk through it by hand." },
      ] });
  });
  await openDesk(page, "shopfront");
  await page.locator('[data-view="loops"]').click();
  // The runs as Cue sends them once they change (the window read them at start, before the override).
  await cue.emit("loop-runs", await page.evaluate((src) => (0, eval)(src), `(${RUNS.toString()})(Date.now(), [], "working")`));
  await page.locator('.lpv-row[data-lp-sel="lsweep"]').waitFor();
  await stage(page);
  await pause(page, 600);
  const rec = await film(page, `${FRAMES}/loop`);

  // 1. Loops: work that runs by itself, on a schedule.
  await caption(page, "Loops: work Cue runs for you, on a schedule");
  await pause(page, 2800);
  await shot(page, "1-list");
  await press(page, page.locator('.lpv-row[data-lp-sel="lsweep"]'));
  await caption(page, "The nightly bug sweep tries the shop like a customer would");
  await pause(page, 3000);
  await shot(page, "2-open");

  // 2. It finds problems, one at a time.
  await caption(page, "It writes down each problem it finds");
  for (let n = 1; n <= FOUND.length; n++) {
    await cue.emit("loop-runs", await page.evaluate((src) => (0, eval)(src), `(${RUNS.toString()})(Date.now(), ${JSON.stringify(FOUND.slice(0, n))}, "working")`));
    await pause(page, 1800);
  }
  await shot(page, "3-found");

  // 3. It tells the Desk.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "sweep");
    Object.assign(s, { state: "idle", doing: "" });
    s.thread.push({ at_ms: Date.now(), role: "agent", text: "Swept the shop: three problems. Told the Desk lead." });
  });
  await cue.emit("loop-runs", await page.evaluate((src) => (0, eval)(src), `(${RUNS.toString()})(Date.now(), ${JSON.stringify(FOUND)}, "reported")`));
  await caption(page, "When it's done, it hands what it found to the Desk");
  await pause(page, 3000);
  await shot(page, "4-reported");
  await poster(page, "loop");

  // 4. The Desk: the lead files them, the worst first, and gives it out.
  await cue.change((st) => {
    const now = Date.now(), s = Math.floor(now / 1000), d = st.desk.projects[0];
    const item = (id, kind, title, state, extra) => ({ project: "shopfront", id, kind, title, state, see: "", done_when: "", after: null, after_why: "", latest: "", ask: null, files: [], done_at: null,
      from: "shopfront-lead", holder: { kind: "lead", sid: "lead", name: "shopfront-lead" }, created: s, updated: s, from_loop: "rsweep", from_loop_name: "Nightly bug sweep", ...extra });
    d.items.unshift(
      item("15", "bug", "Cart total ignores the coupon after you change the quantity", "working", { holder: { kind: "session", sid: "cart", name: "cart-fix" }, latest: "reading the cart total", files: ["src/cart/total.ts"],
        see: "Add a coupon, then change a quantity in the cart: the total keeps the discount." }),
      item("16", "bug", "Order email shows the price before the discount", "queued", { after: "15", after_why: "both change how the discount is worked out" }),
      item("17", "bug", "Search keeps the last query after you clear the box", "queued", { after: "12", after_why: "both change search" }),
    );
    const lead = st.sessions.find((x) => x.session_id === "lead");
    lead.thread.push({ at_ms: now, role: "agent", text: "**Nightly bug sweep** found three problems. Filed them:\n\n**#15 Cart total ignores the coupon** is the worst: it went to **cart-fix**.\n\n**#16** waits after #15, since both change the discount; **#17** waits after search's #12." });
    const cart = st.sessions.find((x) => x.session_id === "cart");
    Object.assign(cart, { state: "working", since_ms: now, doing: "Reading the cart total", doing_ms: now });
    cart.thread.push({ at_ms: now, role: "you", text: "#15 Cart total ignores the coupon after you change the quantity." });
  });
  await press(page, page.locator('[data-view="desk"]'));
  await caption(page, "On the Desk, the lead files each one and hands out the worst first");
  await pause(page, 4200);
  await shot(page, "5-filed");

  // 5. A session fixes it; it lands; you check it.
  await press(page, page.locator('.dkn-items [data-desk-item="15"] .dkn-tt'));
  await caption(page, "A session fixes it");
  await cue.change((st) => {
    const c = st.sessions.find((x) => x.session_id === "cart");
    Object.assign(c, { doing: "Running the tests", doing_ms: Date.now() });
    c.thread.push({ at_ms: Date.now(), role: "agent", text: "Changing the quantity worked the total out again from the prices alone. The coupon now applies in the same place. Added a test for it; running the tests." });
  });
  await pause(page, 3200);
  await cue.change((st) => {
    const it = st.desk.projects[0].items.find((i) => i.id === "15");
    Object.assign(it, { state: "to_check", commit: "7e2a9d4", latest: "Done: the coupon stays after a quantity change.", updated: Math.floor(Date.now() / 1000) });
    const c = st.sessions.find((x) => x.session_id === "cart");
    Object.assign(c, { state: "idle", doing: "" });
    c.thread.push({ at_ms: Date.now(), role: "agent", text: "Done. 47 tests pass, the new one too. Checked with npm test and landed on main." });
  });
  await caption(page, "It's checked and landed; you try it and say Looks right");
  await pause(page, 3200);
  await shot(page, "6-check");
  await press(page, page.locator("button", { hasText: "Looks right" }).first());
  await caption(page, "Found overnight, fixed by morning");
  await pause(page, 3400);
  await shot(page, "7-done");
  await caption(page, "");
  await pause(page, 800);
  await rec.stop();
});
