// Checkboxes, radios and switches take the theme's accent (#1086, base.css `input[type=checkbox]`), never the system
// blue: Read's and the chat's "Skip code & tables" box, "Then the next reply", and any other box, in light and dark,
// in Cue's own Moss and in another Color.
import { test, expect } from "./cue.mjs";

/** Each control's computed accent-color next to the --accent where it sits, both read back through a probe. */
const accents = (page) => page.evaluate(() => {
  const host = document.querySelector(".active-pane") || document.body;
  const box = document.createElement("div");
  box.innerHTML = `<label class="ls-then rdv-plain"><input type="checkbox" data-t="skip" checked/>Skip code &amp; tables</label>
    <label class="ls-then"><input type="checkbox" data-t="then" checked/>Then the next reply</label>
    <input type="radio" data-t="radio" checked/><input type="checkbox" switch data-t="switch" checked/><input type="checkbox" data-t="plain" checked/>`;
  host.append(box);
  const probe = document.createElement("i");
  probe.style.color = "var(--accent)";
  box.append(probe);
  const want = getComputedStyle(probe).color;
  const out = [...box.querySelectorAll("input")].map((i) => ({ t: i.dataset.t, got: getComputedStyle(i).accentColor, want }));
  box.remove();
  return out;
});

for (const mode of ["light", "dark"]) {
  for (const color of ["moss", "a Color"]) {
    test(`checkboxes and switches take the accent: ${mode}, ${color}`, async ({ cue, page }) => {
      await cue.open("board-waiting");
      await cue.change((s, mode) => { s.settings = { ...s.settings, appearance: { ...s.settings.appearance, mode } }; }, mode);
      await expect(page.locator("html")).toHaveAttribute("data-theme", mode);
      if (color !== "moss") await page.evaluate(() => { const r = document.documentElement; r.classList.add("proj-theme"); r.style.setProperty("--ph", "301"); r.style.setProperty("--pk", "0.063"); });
      await page.locator('.working[data-session="alerts"]').first().click();
      const seen = await accents(page);
      expect(seen.length).toBe(5);
      for (const s of seen) {
        expect(s.got, `${s.t}: not auto (the system blue)`).not.toBe("auto");
        expect(s.got, `${s.t}: the accent`).toBe(s.want);
      }
    });
  }
}
