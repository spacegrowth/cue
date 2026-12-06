// What runs (#1128, lands.js landsPlanPane, desk/lands_plan.rs): Desk settings list each step of the landing as the
// exact command run and where it comes from, say a deploy to production from a preview, when it's sent to GitHub and
// that nothing is released; a step running a script the repository doesn't have is said over every tab.
import { test, expect, openDesk } from "./cue.mjs";

const plan = {
  ways: [{ name: "Standard", own: true, default: true, check_note: "", steps: [
    { phase: "check", name: "Window loads", cmd: "test ! -e scripts/check-window.mjs || node scripts/check-window.mjs .", from: "Cue's usual for its own source", kind: "", missing: [] },
    { phase: "after", name: "Install", cmd: "./install.sh --app", from: "this Desk's settings", kind: "", missing: [{ path: "./install.sh", why: "runs ./install.sh, which this repository doesn't have" }] },
    { phase: "after", name: "Deploy", cmd: "vercel --prod", from: "this Desk's settings", kind: "production", missing: [] },
    { phase: "after", name: "Preview", cmd: "vercel", from: "this Desk's settings", kind: "preview", missing: [] },
  ] }],
  onto: "One commit onto main, named after the item.", push: "git push origin main, right after each item lands, without asking.", push_from: "this Desk's settings",
  release: "Never: landing doesn't tag, release or publish anything.", missing: 1, read: true,
};

test("What runs lists each step's command and source, deploy kinds, push and release; a missing script is said on every tab", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, plan) => { st.desk.projects.find((x) => x.project === "cue").lands_plan = plan; }, plan);
  await page.evaluate(() => landsChange(deskSelection(), "check"));
  const dlg = page.locator(".ld-dialog");
  // Over the question you're on: which step, which script, and that nothing lands till then.
  const warn = dlg.locator("[data-ld-missing]");
  await expect(warn).toContainText("The step Install runs ./install.sh, which this repository doesn't have.");
  await expect(warn).toContainText("No item lands until it's changed or the script is added.");
  await warn.getByRole("button", { name: "See what runs" }).click();
  await expect(dlg.locator(".ld-side-q.on")).toHaveAttribute("data-ld-q", "land");
  await expect(warn.getByRole("button", { name: "See what runs" })).toHaveCount(0);
  const runs = dlg.locator(".ld-run");
  await expect(runs).toHaveCount(4);
  await expect(runs.nth(0).locator(".ld-run-cmd")).toHaveText("test ! -e scripts/check-window.mjs || node scripts/check-window.mjs .");
  await expect(runs.nth(0)).toContainText("From Cue's usual for its own source");
  await expect(runs.nth(1).locator(".ld-run-miss")).toHaveText("Missing: runs ./install.sh, which this repository doesn't have");
  await expect(runs.nth(2).locator(".ld-run-kind")).toHaveText("Deploys to production");
  await expect(runs.nth(3).locator(".ld-run-kind")).toHaveText("Dev or preview deploy");
  await expect(dlg.locator('[data-ld-run="check"]')).toHaveCount(1);
  await expect(dlg.locator('[data-ld-run="after"]')).toHaveCount(3);
  await expect(dlg).toContainText("git push origin main, right after each item lands, without asking.");
  await expect(dlg.locator("[data-ld-release]")).toHaveText("Never: landing doesn't tag, release or publish anything.");
  await expect(dlg.locator("[title]")).toHaveCount(0);
  await cue.called("desk_lands_plan");
});

test("with every script there, no warning shows and What runs has the Desk's steps", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => landsChange(deskSelection(), "land"));
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator('[data-ld-sec="runs"]')).toContainText("Before it lands");
  await expect(dlg.locator("[data-ld-missing]")).toHaveCount(0);
});
