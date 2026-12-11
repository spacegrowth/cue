# The website's two videos: the Desk and a Loop

Two short videos of Cue's own window for the website, in `site/media/`:

| File | What | Length | Size |
|---|---|---|---|
| `desk.mp4`, still `desk-poster.jpg` | You say what's wrong; the lead files it and hands it out; a session works it; it lands; you check it | 39 s | 3.1 MB |
| `loop.mp4`, still `loop-poster.jpg` | A nightly loop tries the shop, finds problems, tells the Desk; the worst is fixed, lands and is checked | 37 s | 2.8 MB |

H.264 (High), 1512×944, 30 frames a second, no sound. A caption line under the window says what's happening, so
they read with the sound off. To put one on the site:

```html
<video src="media/desk.mp4" poster="media/desk-poster.jpg" width="1512" height="944" autoplay muted loop playsinline></video>
```

## How they're made

The window is Cue's own (`ui/`, every screen as the app draws it) on the UI tests' fake bridge, in Playwright's
Chromium, on a made-up world (`scripts/site-videos/world.mjs`): a web shop called **shopfront** and its API
**orders-api**, sessions called shop-lead, search-speed, cart-fix and nightly-bug-sweep, folders under `/work`.
Nothing comes from a real Cue, its data folder or anyone's projects, machines or names. The steps are clicks and typing
on the real window (a drawn pointer shows where), with the world moved on between them the way Cue's hub moves it.

Recorded again with one command (about two minutes):

    scripts/site-videos/make.sh

`desk.rec.mjs` and `loop.rec.mjs` are the two scripts below; `film.mjs` keeps the frames, draws the pointer and the
captions; `encode.swift` makes the mp4 from the frames with the Mac's own encoder.

Before they went in, every frame was read with the Mac's text recognition and searched for names of people, machines,
home folders and private words: nothing.

## The screenshots

`site/shots/` is taken the same way (`shots.rec.mjs`, part of `make.sh`), every one from a 1512×945 window (a 14" MacBook's
default), at twice the size: desk, try-first and loops (light and dark), board and board-dark, machines and machines-dark,
insights, setup, diff (a file opened over the window), and steps and agents (one session's card). The Board's shots start
from the UI tests' own world, and every name in it passes through `rename.mjs` on its way to the window, so the shots say
shopfront, orders-api, payments and so on; the Desk's start from the videos' shop (`world.mjs`).

Not under 1500 wide (#1632): below that the Desk's and Loops' left bar folds to a strip of dots with its names cut
("Get th…", "Rena…") and the Desk's columns squeeze their titles. The shots were once taken at 1360×860 and showed just
that. On the site a whole window is shown up to 1320px wide, one to a row (the videos too), never in half a column.
voice-island.png and voice-captions.png are left as they were: the Mac draws those, not the window.

## Script: the Desk (39 s)

Times are about where each step falls; a recording runs a second or two either way.

| When | On screen | Caption |
|---|---|---|
| 0–3 s | The shopfront Desk: the lead's chat on the left, one item at work, one up next, three done today | The Desk: one lead runs your project's work |
| 3–9 s | You type "The Pay button stays grey after I fill in the card number." into the lead's box, and Send | Say what's wrong, in your own words |
| 9–13 s | The lead answers: it added #14 and gave it to cart-fix; #14 shows under Working | The lead files it and hands it to a free session |
| 13–22 s | You open #14: cart-fix's chat. It finds the cause, changes the form, runs the tests | A session works on it. Watch, or get on with your day |
| 22–26 s | "How it lands: checked with npm test, then onto main as one commit" | When it's done, Cue checks it and lands it on main |
| 26–31 s | Ready to check, with what to try; you click Looks right | Then it's yours to check: one click if it looks right |
| 31–36 s | #14 is closed and listed under Done today | Done. You said one line; the Desk did the rest |

## Script: a Loop (37 s)

| When | On screen | Caption |
|---|---|---|
| 0–3 s | Loops: Nightly bug sweep running, Keep main green and Weekly package check scheduled | Loops: work Cue runs for you, on a schedule |
| 3–7 s | You open Nightly bug sweep: its chat, and This loop's Now (waiting on the end-to-end tests) | The nightly bug sweep tries the shop like a customer would |
| 7–13 s | Three problems appear one by one under "found so far": high, medium, low | It writes down each problem it finds |
| 13–16 s | It ends: "Told the Desk lead: 3 problems", with what it found | When it's done, it hands what it found to the Desk |
| 16–21 s | The Desk: the lead filed #15, #16, #17, each "from loop: Nightly bug sweep"; #15, the worst, went to cart-fix | On the Desk, the lead files each one and hands out the worst first |
| 21–25 s | #15's page: cart-fix finds the cause and runs the tests | A session fixes it |
| 25–32 s | Ready to check; you click Looks right | It's checked and landed; you try it and say Looks right |
| 32–36 s | #15 under Done today | Found overnight, fixed by morning |
