// The Desk video: you say what's wrong in a line, the lead files it and gives it to a session, the session works it,
// it lands, and you check it. Cue's own window on made-up projects (world.mjs). Frames go to $FRAMES/desk; with
// SHOTS set, a still at each step goes there too.
import { test, openDesk } from "../../tests/ui/specs/cue.mjs";
import { film, stage, caption, poster, press, type, pause } from "./film.mjs";
import { shopWorld } from "./world.mjs";

const FRAMES = process.env.FRAMES || "/tmp/cue-site-videos";
const shot = async (page, name) => { if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/desk-${name}.png` }); };

/** Item `id` on the shopfront Desk changed by `patch`, and its session (`sid`) by `ses`. */
const step = (cue, id, patch, sid, ses) => cue.change((st, [id, patch, sid, ses]) => {
  const d = st.desk.projects[0];
  const it = d.items.find((i) => i.id === id);
  if (patch.finish) patch.finish.at = Date.now();   // the page's clock, not this script's
  if (it) Object.assign(it, patch, { updated: Math.floor(Date.now() / 1000) });
  const s = sid && st.sessions.find((x) => x.session_id === sid);
  if (s && ses) {
    const { say, you, ...rest } = ses;
    Object.assign(s, rest);
    if (rest.doing) s.doing_ms = Date.now();
    if (you) s.thread.push({ at_ms: Date.now(), role: "you", text: you });
    if (say) s.thread.push({ at_ms: Date.now(), role: "agent", text: say });
  }
}, [id, patch, sid, ses]);

test("the Desk", async ({ cue, page }) => {
  await cue.open("desk");
  // No made-up "Earlier message" pages above a chat: each chat is only what the world says.
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change(shopWorld, await page.evaluate(() => Date.now()));
  await openDesk(page, "shopfront");
  await stage(page);
  await pause(page, 600);
  const rec = await film(page, `${FRAMES}/desk`);

  // 1. The Desk: its lead's chat on the left, the items on the right.
  await caption(page, "The Desk: one lead runs your project's work");
  await pause(page, 3200);
  await shot(page, "1-start");

  // 2. You say what's wrong, in your words.
  await caption(page, "Say what's wrong, in your own words");
  const box = page.locator(".composer textarea:visible").first();
  await type(page, box, "The Pay button stays grey after I fill in the card number.");
  await press(page, page.locator(".composer .btn.send:visible").first());
  await shot(page, "2-sent");
  await pause(page, 1500);

  // 3. The lead files it and gives it to a free session.
  await cue.change((st) => {
    const now = Date.now(), s = Math.floor(now / 1000), d = st.desk.projects[0];
    d.items.unshift({ project: "shopfront", id: "14", kind: "bug", title: "Pay button stays grey after the card is filled in", state: "working", see: "Fill in a card on Checkout: Pay turns green as soon as the number, date and code are in.",
      done_when: "", after: null, after_why: "", latest: "reading the checkout form", ask: null, files: ["src/checkout/pay.ts"], done_at: null, from: "you",
      holder: { kind: "session", sid: "cart", name: "cart-fix" }, created: s, updated: s });
    const lead = st.sessions.find((x) => x.session_id === "lead");
    lead.state = "idle";
    lead.thread.push({ at_ms: now, role: "agent", text: "Added **#14 Pay button stays grey after the card is filled in** and gave it to **cart-fix**, which is free and knows checkout.\n\nIt doesn't touch search, so it runs alongside **#12**." });
    const cart = st.sessions.find((x) => x.session_id === "cart");
    Object.assign(cart, { state: "working", since_ms: now, doing: "Reading the checkout form", doing_ms: now, prompt: "#14 Pay button stays grey after the card is filled in" });
    cart.thread.push({ at_ms: now, role: "you", text: "#14 Pay button stays grey after the card is filled in." });
  });
  await caption(page, "The lead files it and hands it to a free session");
  await pause(page, 3800);
  await shot(page, "3-filed");
  await poster(page, "desk");

  // 4. The session works it; open the item to watch.
  await caption(page, "A session works on it. Watch, or get on with your day");
  const row = page.locator('.dkn-items [data-desk-item="14"] .dkn-tt');
  await press(page, row);
  await pause(page, 1200);
  await step(cue, "14", { latest: "step 1 of 2" }, "cart", { doing: "Found it", say: "Found it: Pay checks the card number's field before the browser fills it in, so it never sees the number." });
  await pause(page, 2600);
  await step(cue, "14", { latest: "step 2 of 2" }, "cart", { doing: "Running the tests", say: "Pay now checks the form each time a field changes. Added a test that fills the card the way a browser does. Running the tests." });
  await pause(page, 2800);
  await shot(page, "4-working");

  // 5. It lands: checked, then onto main.
  await step(cue, "14", { state: "finishing", finish: { step: "line" }, latest: "landing",
    landing: { desk: "shopfront", place: "repo", where: "copy", how: "squash", onto: "main", check: "steps", check_steps: ["npm test"], after_steps: [], after_when: "", push: "ask", words: "Checked with npm test, then onto main as one commit." } },
  "cart", { state: "idle", doing: "", say: "Done. 46 tests pass, the new one too." });
  await caption(page, "When it's done, Cue checks it and lands it on main");
  await pause(page, 3400);
  await shot(page, "5-landing");

  // 6. Your turn: try it, then Looks right.
  await step(cue, "14", { state: "to_check", commit: "c41d9a2", latest: "Done: Pay turns green once the card is filled in." });
  await caption(page, "Then it's yours to check: one click if it looks right");
  await pause(page, 2600);
  await shot(page, "6-check");
  await press(page, page.locator("button", { hasText: "Looks right" }).first());
  await caption(page, "Done. You said one line; the Desk did the rest");
  await pause(page, 3600);
  await shot(page, "7-done");
  await caption(page, "");
  await pause(page, 800);
  await rec.stop();
});
