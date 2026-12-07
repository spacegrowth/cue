// What the video recordings share: frames kept as the page draws them (Chromium's screencast), a pointer that moves to
// what's clicked, typing at a person's pace, and a caption line at the foot of the window.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";

/** Starts keeping frames of `page` in `dir` (emptied first); `stop()` ends it and writes `frames.txt`. */
export async function film(page, dir) {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const cdp = await page.context().newCDPSession(page);
  const list = [];
  let t0 = null, n = 0;
  cdp.on("Page.screencastFrame", async ({ data, metadata, sessionId }) => {
    t0 ??= metadata.timestamp;
    const name = `f${String(++n).padStart(5, "0")}.jpg`;
    writeFileSync(`${dir}/${name}`, Buffer.from(data, "base64"));
    list.push(`${name} ${(metadata.timestamp - t0).toFixed(3)}`);
    await cdp.send("Page.screencastFrameAck", { sessionId }).catch(() => {});
  });
  // At the page's own pixels (1.5 a point), not the screencast's default of one a point.
  const { w, h, dpr } = await page.evaluate(() => ({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio }));
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 92, everyNthFrame: 1, maxWidth: Math.round(w * dpr), maxHeight: Math.round(h * dpr) });
  return {
    async stop() {
      await cdp.send("Page.stopScreencast");
      writeFileSync(`${dir}/frames.txt`, list.join("\n") + "\n");
      return list.length;
    },
  };
}

const POINTER = `<svg xmlns="http://www.w3.org/2000/svg" width="22" height="22" viewBox="0 0 24 24"><path d="M4 2l15 11.5-6.6.9 3.9 7.4-2.9 1.4-3.8-7.5L4 20z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg>`;

/** The pointer and the caption line, drawn over the window (they take no clicks). */
export async function stage(page) {
  await page.evaluate((svg) => {
    const css = document.createElement("style");
    css.textContent = `
      #film-pointer { position: fixed; z-index: 2147483647; left: 640px; top: 460px; pointer-events: none;
        transition: left .7s cubic-bezier(.4,0,.2,1), top .7s cubic-bezier(.4,0,.2,1); filter: drop-shadow(0 1px 2px rgba(0,0,0,.35)); }
      #film-pointer i { position: absolute; left: -11px; top: -11px; width: 26px; height: 26px; border-radius: 50%;
        background: rgba(255,255,255,.55); transform: scale(0); opacity: 0; }
      #film-pointer.press i { animation: film-press .45s ease-out; }
      @keyframes film-press { 0% { transform: scale(.3); opacity: .9; } 100% { transform: scale(1.4); opacity: 0; } }
      .app { padding-bottom: 62px !important; }
      .toast { bottom: 70px !important; }
      #film-cap { position: fixed; z-index: 2147483646; left: 50%; bottom: 10px; transform: translate(-50%, 8px); opacity: 0;
        pointer-events: none; transition: opacity .35s, transform .35s; background: rgba(20,22,16,.88); color: #fff;
        font: 600 17px/1.3 -apple-system, "SF Pro Text", "Helvetica Neue", Arial, sans-serif; padding: 10px 18px;
        border-radius: 12px; max-width: 760px; text-align: center; box-shadow: 0 6px 24px rgba(0,0,0,.25); }
      #film-cap.on { opacity: 1; transform: translate(-50%, 0); }`;
    document.head.append(css);
    const p = document.createElement("div");
    p.id = "film-pointer";
    p.innerHTML = `<i></i>${svg}`;
    const c = document.createElement("div");
    c.id = "film-cap";
    document.body.append(p, c);
  }, POINTER);
}

const pause = (page, ms) => page.waitForTimeout(ms);
export { pause };

/** The caption line says `text` ("" hides it). */
export async function caption(page, text) {
  await page.evaluate((t) => {
    const c = document.getElementById("film-cap");
    if (!t) { c.classList.remove("on"); return; }
    const swap = () => { c.textContent = t; c.classList.add("on"); };
    if (c.classList.contains("on")) { c.classList.remove("on"); setTimeout(swap, 350); } else swap();
  }, text);
}

/** The pointer moved over `loc` (to `at`, a fraction of its box, its middle by default). */
export async function point(page, loc, at = [0.5, 0.5]) {
  await loc.scrollIntoViewIfNeeded();
  const b = await loc.boundingBox();
  await page.evaluate(([x, y]) => { const p = document.getElementById("film-pointer"); p.style.left = `${x}px`; p.style.top = `${y}px`; }, [b.x + b.width * at[0], b.y + b.height * at[1]]);
  await pause(page, 800);
}

/** `loc` clicked as a person does: the pointer goes there, presses, and the click lands. */
export async function press(page, loc, at) {
  await point(page, loc, at);
  await page.evaluate(() => { const p = document.getElementById("film-pointer"); p.classList.remove("press"); void p.offsetWidth; p.classList.add("press"); });
  await pause(page, 150);
  await loc.click();
  await pause(page, 350);
}

/** `text` typed into `loc` at a person's pace. */
export async function type(page, loc, text) {
  await press(page, loc);
  await page.keyboard.type(text, { delay: 38 });
  await pause(page, 400);
}

/** The still the site shows before the video plays: the window as it is now, without the pointer and caption, to
 *  $POSTERS/<name>-poster.jpg (nothing when POSTERS isn't set). */
export async function poster(page, name) {
  if (!process.env.POSTERS) return;
  await page.screenshot({ path: `${process.env.POSTERS}/${name}-poster.jpg`, type: "jpeg", quality: 82, style: "#film-cap, #film-pointer { display: none !important; }" });
}
