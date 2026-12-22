# Hands-free voice on the Mac: which way to pick

**Picked: B, say "Hey Cue" (20 Nov 2026).** Below is what each option changes, what it costs, and what building B involves.

## What happens today

Voice on the Mac is push-to-talk. You hold right ⇧ (or ⌥Space) anywhere, talk, and let go. Your words go to the chat that's open in Cue, or else to the session that moved last. The island at the notch, or the caption bar, reads the answer out. That session's replies are also read for the next 30 minutes.

But nothing listens after an answer. To reply, you reach for the key again, every turn.

## The three options

**A, talk back and forth (medium).** Double-tap right ⇧ to start a conversation with the open session. A 1.5 second pause sends what you said. After each answer the island shows "Your turn" with an 8 second bar and listens again. Silence, "that's all", or a tap on ⇧ ends it. Holding ⇧ still does one turn, as it does today. Most of the pieces already exist, so this is the safest of the three.

**B, say "Hey Cue" (large).** A switch in Settings → Voice, "Listen for Hey Cue", keeps the mic armed. While it's on, a mark in the menu bar and the Mac's own orange mic dot show it. "Hey Cue, ask four ninety-seven…" opens the island and picks that session by name, or the open chat if you don't name one. After the answer it listens for 6 seconds, so you can reply without saying the word again. This is truly hands-free, but the mic stays open.

**C, hands-free with the Desk (medium to large).** Double-tap right ⇧ to talk to the Desk's lead instead of one session, and the lead sends each part where it belongs. While this is on, every reply that comes back is read in turn ("From cue-497 …") with Reply, Next and Skip all, plus a 6 second "Reply?" that goes back to that session. Between replies, the notch shows how many sessions are still working.

## What building B involves

- **The switch.** "Listen for Hey Cue" goes in Settings → Voice and is off by default. It turns off by itself when the screen locks, and turns back on when you unlock.
- **Showing it's listening.** A mark in the menu bar is shown whenever the mic is armed, next to the Mac's own orange dot.
- **The wake word.** "Hey Cue" is heard on the Mac itself, either by a small on-device model or by Apple's speech recognition running all the time. Nothing leaves the Mac until the word is heard.
- **Picking the session.** Spoken names ("four ninety-seven", a session's title) are matched to sessions. If there's no name, the words go to the open chat, as with push-to-talk today.
- **Replying.** After an answer is read, the mic listens for 6 seconds with no wake word. It never listens while it's reading, so it doesn't hear itself.
- **Push-to-talk stays.** Holding right ⇧ or ⌥Space still works as it does today.

## What B costs

A large amount of work. The parts that need the most care are false wake-ups (from a video or a call), the battery use of listening all the time, and matching spoken session names. The island, the reading and the mic are already there.

## Built: option B (#538)

Settings → Voice → Listen for “Hey Cue” (under Talk to sessions). cue-voice keeps Apple's recognizer listening on
the Mac while it's on, the Mac is unlocked and nothing else is using the mic; a ring-and-dot mark in the menu bar
shows it (its menu: Stop Listening). After "Hey Cue", what you say ends after 1.5 s of quiet (6 s with nothing
said: back to waiting). Cue matches the session's name, folder or number at the start ("ask four ninety-seven…",
"cue-497, …", "tell 497 to…"), else the chat open in Cue. After a hands-free answer is read out, "Reply?" waits
6 s for a reply to the same session. Esc cancels either. Tests: VoiceCoreTests (wake word, on/off, end of speech,
the reply window) and talk_tests (picking by name, the switch).

## Replaced: the headset on the Desk lead's line (#1890, option A of #1888)

"Hey Cue" is gone from Settings → Voice, and Cue turns a saved one off when it starts. Hands-free is now a headset at
the right end of the "To the Desk lead" line over the lead's box (ui/chat/handsfree.js), shown only once Settings →
Voice → Hands-free with the Desk lead is on (off by default). On, it reads each reply of the lead aloud, then listens:
your words come into the box, and it keeps listening through any pauses. Ending what you say with "send it to Cue" sends
what came before it (without those words); then the reply is read and it listens again. "Send it to Cue" alone sends
nothing. A tap on the headset or a minute with nothing said ends it, with a "Hands-free ended" line in the chat. It
never listens while it reads. Holding right ⇧ stays as it was.

**Why "send it to Cue" and not a pause.** The first build sent after a 1.5 s pause; words were asked for instead, so
a pause to think never sends half a thought. If the mic stops by itself mid-sentence, it starts again after what it
has, and "send it to Cue" later sends it all.

**Why not "that's all".** The next build sent on "that's all", and it didn't send: "that's it", said naturally, wasn't
the phrase, and the match also missed the recognizer's own writing of it: a curly apostrophe (That’s all) or a question
mark or comma after it. "Send it to Cue" is hard to say by accident and is matched however the recognizer writes it:
any case, its punctuation and quotes around or after it, and Cue as Q, queue, cu, kew, que or Cue's. Only at the end
of what you said: "send it to Cue and also…" keeps listening. Your own full stop before it stays in what's sent.

**Sound playing meanwhile.** Music or a video is paused through Now Playing from the moment it's turned on until it
ends (as Listen does for one reply), not just while a reply is read, and Cue never listens while it reads, so its own
voice isn't heard. Sound that Now Playing can't pause isn't lowered.

**Why not the Mac's voice processing (echo cancellation, other apps lowered).** The first build ran the mic with it
(cue-listen --voice-processing). On a Mac it turns the mic's one channel into several (five on a MacBook's mic
array), and the recognizer heard nothing: on, hands-free never heard you. With AirPods for the mic and the Mac's
speakers it fails outright. Hands-free now listens exactly as the box's mic button does (cue-voice's when talking is
on, else cue-listen), which is known to work.

**Checking it with sound on** (needs a Mac with speakers; tests can't play sound): turn hands-free on in Settings →
Voice, start a video with talking in a browser tab and leave it playing, tap the headset, say "what's left", wait a
few seconds, then say "send it to Cue". Expect the video to pause, nothing to be sent during the wait, and "what's
left" to be sent to the lead after "send it to Cue"; its reply is read out, then the headset says Listening again. Tap the
headset: the video plays again. The UI test (tests/ui/specs/desk-handsfree.spec.mjs) covers the window's part: the
box's own mic started as its button starts it, a pause sending nothing, "send it to Cue" sending what came before it and
going on, the phrase found with the recognizer's punctuation, apostrophes and spellings, a mic that stops by itself, what's playing held for the whole time.

## The box is the one place your words are (#1914)

**What went wrong.** The mic kept its own copy of everything it had heard since it started (the box before it, then
each stretch of words), and on every new word wrote the box again from that copy. So a word you changed or took out
in the box came back with the next word heard, and a box you cleared filled up again. And a mic that is stopped still
sends its last words and its end a moment later: hands-free turned off and on again took those for the new mic's, so
the words from before came back, and the old mic's end closed the new one.

**How it works now.** Nothing heard is kept apart. Each update looks at the box as it is: unchanged since the mic
last wrote, the words it's still hearing are brought up to date in place; changed by you (typed, taken out, all
cleared), the box as you left it stands, and only words said from then on are added after it. The words the mic
already gave are yours to keep or not, and a whole text given again at the end doesn't bring them back. "Send it"
sends what the box says. Each start of the mic has a run of its own, stamped on every line its helper sends
(terminal/dictation.rs); the window takes only the run it started last, so a stopped mic's late words and end go
nowhere. The box's own mic button works the same way.

**Ending it.** A tap on the headset (or the speaker, to go over to read only) clears what it heard and hadn't sent:
the box is again as it was before those words (what you had typed before turning it on; empty once you changed the
heard words by hand). Turned on again, it starts with nothing from before. **A long gap:** after a minute with
nothing said or typed, hands-free ends and what it heard stays in the box, to send, change or clear by hand; typing
in the box counts as not being quiet.

## Read only: a speaker beside the headset (#1902, option B of #1901)

For listening without talking, such as with a video playing that hands-free would write down: a speaker just left of
the headset, shown with it. A tap turns on read only: each new reply of the lead to you is read aloud (the same
replies, and the same short lines, as hands-free reads), and the mic is never started. Waiting, the speaker is a
dashed "Read only" pill with a crossed-out mic; reading, an outlined "Reading 1/2" pill with bars, the sentence lit.
Music or a video pauses only while a reply is read and plays again after (as Listen does), not the whole time. You
can still type in the box. There's no minute's timeout: it stays on until a tap on the pill, which leaves a "Read only
ended" line in the chat. The headset while it's on goes over to talk and listen, and the speaker while hands-free is
on goes over to read only.

**Checking it with sound on:** start a video with talking, tap the speaker, and type a question to the lead. Expect
the video to keep playing while it waits, pause while the lead's reply is read, and play again after; the mic never
lights. The UI test covers the window's part (no mic started, what's playing held only for the reply, the end line).
