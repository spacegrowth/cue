# Your own flows on a Desk: check before it lands, and a preview on each item

Written 2026-12-06 for #1479. A review and a recommendation only: nothing is built.

Read for it: the ways to land (`src-tauri/src/desk/ways.rs`, docs/flexible-landing.md, docs/plans/desk-ways.md), the
landing settings (`desk/lands.rs`, `desk/lands_words.rs`, docs/dev/desk-settings.md), the item states
(`desk/model.rs`, `desk/model/finish.rs`), how items on other machines land (`desk/hub/landing/remote_item.rs`,
`lands_on.rs`), how Cue links to a machine (`machines/mod.rs`), and the lead's chat of 5 December where new lists were
turned down.

## The short answer

- **Yes, ways to land can grow into your own flows**, with one addition: a way can say *where you come in*. Today
  every way has the same shape: steps, main, steps, then you. Let a way put your check before main instead, and
  "build here, try it, put it on the VM only after my Looks right" is a way you describe in a sentence.
- **The preview is a separate, smaller thing**, and it's what makes the check before landing worth having: without
  it there is nothing to try while the work is still on its own copy.
- **Lists stay fixed.** Neither case needs a new list. The reason they were turned down still holds, and is given
  below.
- Six steps, the first three give you both cases. About three days of work in all for those three.

## What a flow is today

Every item on every Desk goes through the same five stops:

1. A session works on it, on its own copy.
2. It says done. The way's **steps before** run on main plus the item. One fails, nothing lands.
3. It goes onto main.
4. The way's **steps after** run in the main folder (build, install, deploy), at once or in a batch.
5. It's with you to check. Looks right closes it, Send back reopens it.

A way changes what runs at 2 and 4. Nothing lets you change the order, and your check is always last, after main and
after the deploy. That is the gap you hit: by the time you look, it's already on the VM.

Three things today come close, and none fits:

- **Land by pull request.** The item is checked, then waits "In review" on its own copy until the pull request is
  merged. It's the same shape as what you asked for, but it needs GitHub, it's one choice for the whole Desk, and
  the yes is a merge there, not Looks right here.
- **"I commit it".** Nothing lands until you do it by hand. Only in the shared folder, and no steps run after.
- **Telling the session to ask before it says done.** What you were offered. It works only as long as the session
  remembers, and Cue shows the item as working, not as waiting for you.

## Case 1: a way that waits for your Looks right before it lands

### What you'd see

In Settings, each way gets one more question: **When do you check?** with two answers, *Once it's finished* (today)
and *Before it lands*.

An item on a "before it lands" way:

1. Says done. Its steps before run, as now.
2. Goes to your Check list, saying **"Ready to try · not on main yet"**, with its way's name. Its copy is kept and
   its session stays as it is. Open preview (case 2) is on it.
3. **Looks right**: it lands, then its steps after run (the deploy to the VM). Steps pass, it's done. There is no
   second check.
4. **Send back**: it goes back to the same session on the same copy, with your words.

So your example is one way, "Try first": steps before: build and test; you check: before it lands; steps after: the
deploy script. Docs and small fixes keep using a way that doesn't wait.

### What has to be decided

- **Main moves while it waits.** By the time you say Looks right, other items have landed. Cue brings the item up to
  the new main and runs the steps before again, as it does for any item that waited in line. Nearly always that's
  silent. If it clashes, the item goes back to its session and comes back to you saying "changed since you looked".
- **A step after fails once you've approved.** It's on main but not deployed. It goes back to its session with why,
  as a failed step after landing does today, and nothing is sent to GitHub when the Desk is set to send once the
  steps pass.
- **Waiting items hold their copies.** Five items waiting on you are five copies on disk and five things main is
  moving away from. The Desk should count them ("3 waiting to land") and they shouldn't use up the items-at-once
  limit, since nobody is working on them.
- **Items queued after one that waits** start when it lands. The Desk's "When you've checked it" choice already
  means the same thing here.
- **It belongs to the way, not the Desk.** The earlier rule was that ways differ only in their steps. This keeps to
  it in spirit: your check is a step, and the way says where it goes.

### Why this is the right shape for "own flows"

A flow is a short list made of three kinds of step: a command Cue runs, a stop for you, and (later) something a
session does. Ways already hold the first. Adding the stop, with a choice of where it sits, covers every flow you've
described so far. A flow with two stops (try it, deploy to staging, look again, deploy live) is the same idea used
twice, and is step 6 below, only if you need it.

What this deliberately leaves out: branching ("if the check fails, do something else"), ways built from other ways,
and a way that changes where items work. Each of those turns a setting into a program, and the item could no longer
say in one line what will happen to it.

## Case 2: Open preview on an item

### What you'd see

A session that has something you can open in a browser starts it on its copy and says so in its reply, one line with
the item and the port. The item's page gets an **Open preview** button next to Looks right and Send back, and its row
says "preview". The button opens your browser on this Mac. It works the same wherever the session runs.

### How it works

- **On this Mac**: the button opens that port directly.
- **On another machine**: Cue already keeps one private link open to each machine for everything it does there. It
  carries the port over that same link to this Mac. No new sign-in, nothing opened to the network on either side,
  nothing public. Only this Mac can open it.
- Cue tries to use the same port number on this Mac, so links and sign-in pages inside the app still point to the
  right place. If that number is taken here, it picks another and says so.
- Before showing the button, and again on each click, Cue checks something is really answering on that port. If
  not: **"Preview stopped"** with *Ask it to start again*, which sends the session a message.
- The preview ends when the item lands, is done or is dropped, and after a Cue restart it comes back on the next
  click.

### What to know

- **The session keeps the app running.** A step can't: steps are stopped after 15 minutes. So sessions are told in
  their brief: if it can be opened in a browser, run it on a free port and say the preview line. Step 5 lets a Desk
  save its own "how to start a preview" so Cue can do it without the session.
- **Two copies of one app want the same port.** Each session must pick a free one. Apps with a fixed port in their
  settings will need that made changeable, once per project.
- **Apps with two parts** (a page and a server behind it) need both ports carried. Allow up to three per item.
- **Sign-in through an outside service** often won't work on a preview address. That's a limit of the app, not of
  the preview; say it on the button's help the first time.
- **Only ports a Desk session named for its own item** are ever carried, and only while that item is open.
- A preview is of the item's copy. Once it lands the copy is gone, so on today's ways the preview is for looking
  while it's being worked on. On a "before it lands" way it's the thing you check.

## Why new lists were turned down, and whether that still holds

On 5 December you asked for a way to make new lists. The lead's answer, in short: keep the lists fixed and put the
freedom in the flow. Its reasons: you only ever see a few lists; if lists could be made up, every Desk would look
different; and you had been lost that same day by one extra state (Paused). This was said in the lead's chat only.
There is no written review of it, and nothing in the git history or the routing rules.

It still holds, and these two cases are a fair test of it:

- **A list answers "who has to act": you, Cue, a session, or nobody.** That set is closed. An item waiting for your
  Looks right before main is waiting on *you*, so it belongs in Check, with words that say where it stands. A new
  "Ready to try" list would be a second place to look for things that need you.
- **A list Cue doesn't understand does nothing.** Cue would not know what moves an item into a made-up list or out
  of it. Someone would have to move it by hand, which is the request you'd be making for every flow.
- **What you wanted from lists is what a way gives:** a named stage you can see on the item. The way's name on the
  row and the words under it ("Try first · ready to try · not on main yet") are that.

One honest cost: Check will hold two kinds of item, "on main, check it" and "not on main yet, try it". If that gets
confusing, give them a plain label each inside Check, the way "Waiting to install" already sits as its own group. A
label inside a list, never a new list.

## Recommended plan

Sizes: S under an hour, M a few hours, L most of a day. Each is its own item, in this order.

1. **Every item shows its way on its row** (S). Step 1 of docs/plans/desk-ways.md, not built yet. A way that waits
   for you must be visible before it exists.
2. **A way can wait for your Looks right before it lands** (L). The "When do you check?" question on each way; the
   item waits in Check on its copy after its steps pass; Looks right lands it and runs the steps after; Send back
   returns it to its session; brought up to main and checked again when main moved; the count on the Desk; the lead
   can propose it in plain words, saved on your yes. Each choice gets its rows in the settings combinations table,
   as the rule in docs/dev/desk-settings.md asks. This is most of the cost and all of the risk: it touches landing.
3. **Open preview, on this Mac and from any machine** (L, or two M halves: this Mac first, then other machines).
   The session's preview line, the button on the item's page and row, the check that something answers, carrying the
   port over the machine's link, "Preview stopped", closing it when the item is done.

   After 1 to 3, both of your cases work.

4. **A Desk can say how to start its preview** (M, later). One saved command, so Cue starts the preview on an
   item's copy itself and a session doesn't have to keep it alive.
5. **Cue picks the way by the files an item changed** (M, later). Steps 3 and 4 of docs/plans/desk-ways.md. Not
   needed for these cases, but it's what stops you picking "Try first" by hand on every screen change.
6. **A second stop, between the steps after** (M, only if you ask). For "deploy to staging, I look, then live".

Not recommended at any point: new lists, a way that changes where items work, and conditions beyond "these files".

## What I'd watch for

- Step 2 is the one that can break landing. It should reuse the wait a pull request item already does (checked, on
  its copy, waiting for a yes) and not add a second kind of waiting.
- If most items end up on a "before it lands" way, your Check list becomes the queue for everything. That's a sign
  to use it only for screen changes, which step 5 can do by itself.
