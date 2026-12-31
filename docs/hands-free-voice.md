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
Voice → Hands-free with the Desk lead (since #2091 "Hands-free and Read only", on every chat) is on (off by default then; on by default since #2104). On, it reads each reply of the lead aloud, then listens:
your words come into the box, and it keeps listening through any pauses. Ending what you say with "send it to Cue" sends
what came before it (without those words); then the reply is read and it listens again. "Send it to Cue" alone sends
nothing. Only a tap on the headset ends it, with a "Hands-free ended" line in the chat; a silence never does (#1935). It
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
heard words by hand). Turned on again, it starts with nothing from before. **A long gap:** hands-free keeps
listening, however long nothing is said (#1935; until then a minute of quiet ended it). Only my voice keeps a TV or
other people out meanwhile. Ended any other way (the mic stopping), what it heard stays in the box, to send, change
or clear by hand.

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

## Permission prompts read aloud and answered by voice (#1918)

While the headset is on (not read only), every prompt waiting on you is read aloud in a few plain words, then it
listens for your answer (ui/chat/handsfree_asks.js). That covers prompts from any session, Claude Code, Pi or Codex, a crew
member's too, and the steps Ask me before held while you were away. Prompts are read one at a time, oldest first,
and before the lead's next reply. A prompt that comes while you're mid-sentence (words in the box) waits until
you've sent. Prompts already waiting when you tap the headset are read too.

- **"allow"** answers that one prompt as its Allow button does (Approve plan, for a plan). You can add "it", "yes" or
  "please" around it, and nothing else: "allow it after the tests" or "yes" alone is not an allow. Nothing is ever
  allowed without a clear "allow".
- **"deny"**, **"no"** or **"don't allow"** answers it as Deny (Keep planning, No) does.
- **Anything else, or nothing for 10 seconds,** leaves it on screen for you. Each prompt is read once.

Then it says "Allowed.", "Denied." or "Left on screen." and goes on: the next prompt, else the lead's reply, else it
listens for you. What you say to a prompt never goes into the box. If you answer a prompt on screen while it
waits for your voice, the mic stops and nothing more is sent. "Always…" and "↪" (tell it what to do instead) are
only on screen.

What it says for each kind (from tests/ui/specs/desk-handsfree-asks.spec.mjs, one spec each):

| Prompt | Read as |
|---|---|
| Claude Code, a command with its reason | "Bug 16 wants to run the tests. Allow?" |
| Claude Code, a command with no reason | "… wants to run node build. Allow?" (its first part, no flags, a path by its last part) |
| Edit, MultiEdit / Write / NotebookEdit | "… wants to edit listen." / "… wants to write plan." / "… wants to edit the notebook look." |
| Read / Glob, Grep | "… wants to read hosts." / "… wants to look through files." |
| WebFetch / WebSearch | "… wants to open a web page on example.com." / "… wants to search the web for …" |
| Task (an agent) / Skill | "… wants to start an agent to find the flaky test." / "… wants to use the … skill." |
| An MCP server's tool | "… wants to use create issue from linear." |
| ExitPlanMode | "… has a plan ready: Split the parser. Allow?" |
| Any other tool | "… wants to use TodoWrite." |
| Pi: bash, edit, write, an extension's tool | as Claude Code's ("Bug 12 wants to run git push origin 12.", "… wants to use web search.") |
| Codex: a command / one that reaches the internet | "Bug 14 wants to install the packages." / "… wants to reach the internet to run curl example.com." |
| Codex: a file change / more access | "… wants to edit a and 2 more files." / "… wants more access: Write to the cache folder." |
| A crew member's ask | "Bug 16's parser-tests wants to run the parser tests." |
| Ask me before (a push to main, a release, a delete) | "… wants to run git push origin main. This can't be undone. Allow?" |
| A step Ask me before held while you were away | "Bug 20 wants to release. This can't be undone. Allow?" |
| A prompt in a session's terminal | "Bug 16 asks something in its terminal. Answer it there." (no answer is listened for) |

Questions (AskUserQuestion, a form) aren't permission prompts and aren't read.

**Checking it with sound on:** turn on hands-free, tap the headset, and have a session ask to run a command. Expect it
to be read, the headset to say "Allow?", and "allow" to run it, with "Allowed." said back. Saying anything else
leaves the card on screen.

## It knows when you've finished talking (#1921)

With hands-free on, you can just stop talking when you're done: what the box says is sent about a second later. A
pause to think mid-sentence doesn't send, and the send phrase still sends at once. Settings → Voice → Hands-free →
**Send when I've finished** turns it off (on by default); off, only the send phrase sends, as before.

**The model.** [Smart Turn v3.2](https://github.com/pipecat-ai/smart-turn) by Daily (pipecat-ai), open source under
BSD-2-Clause: a Whisper Tiny encoder with a small classifier, about 8M parameters (8 MB as int8 ONNX, 32 MB in full).
It hears the sound of the turn (its tone and rhythm, not the words) and says how sure it is that you've finished.
Cue runs its CoreML build ([aufklarer/Smart-Turn-v3.2-CoreML](https://huggingface.co/aufklarer/Smart-Turn-v3.2-CoreML),
the same weights and license, 16.7 MB, the sound features built in), which needs no new library: macOS runs it on the
Neural Engine in a few milliseconds. It's downloaded the first time hands-free listens, from one fixed revision, each
file checked against its SHA-256 (voice/Sources/VoiceCore/Turn.swift), into Application Support/dev.spacegrowth.cue/
models/smart-turn-v3.2, with its license. Nothing you say leaves the Mac.

**How it works.** The headset starts the mic as `cue-voice listen --turns` (Dictate.swift; Apple silicon only, talking
on or not; on an Intel Mac only the phrase sends). It watches the sound's level against the room's own (the quietest
of the last 4 s): 0.6 s of quiet after talking is a pause, and the turn's last 8 s go to the model. It tells the window
`{"turn": {"done": true | false}}` (null while the model isn't downloaded yet), and `{"turn": {"talking": true}}` when
you go on (chat/handsfree_turns.js):

- **Finished** (above 0.5): sent 0.4 s later, once the recognizer's last words are in, with the send phrase left out
  if you said it too.
- **Not finished**, or no model yet: it waits, and sends only after 4 s more of quiet (about 4.6 s in all), so a
  long think still ends in a send.
- **Talking again**, or typing in the box, cancels either. A pause before anything was heard sends nothing.
- **"Hold on"** at the end of what you say holds through the pause after it, however long: nothing is sent while you
  think, and the headset says Holding. "Hold on" leaves the box (and doesn't come back with the recognizer's next
  words). Once you talk again it's as usual: sent when you stop, finished, or on the send phrase. Only as the last
  words for a moment, so "hold on to the old copy" said straight on is just words.

**Tests.** voice/Tests/VoiceCoreTests/TurnTests.swift plays recorded samples (the Mac's voice, 16 kHz, in Samples/)
through the pause watch and the real model: "What's left on the board for today?" is finished (0.99), "So I was
thinking we could, um" isn't (0.01), "Run the tests again. Send it." is finished (0.64). It downloads the model into
the temp folder when Cue hasn't, and is skipped offline. tests/ui/specs/desk-handsfree-turns.spec.mjs plays the
helper's lines for those to the window: no send mid-sentence, a send at the end, talking again cancelling, the long
quiet, the phrase at once, and the setting off.

**Checking it with sound on:** tap the headset, say "what's left on the board", and stop. Expect it to be sent about a
second later. Then say "I was thinking we could" and stop for two seconds: nothing is sent; finish with "ship it
today" and stop: all of it is sent.

## Only my voice (#1923)

Hands-free can write down only you, not a TV or someone talking nearby. Settings → Voice → Hands-free → **Only my
voice** → **Learn my voice**: read the line it shows aloud once ("Cue, read me what's left on the board today, then run
the tests again and tell me when they pass."). After that the row is a switch, on; turning it off goes back to writing
down whoever it hears. **Learn again** redoes it, **Forget my voice** deletes the print. Until you learn your voice
it's off, whatever the switch says, so nothing changes for anyone who never sets it up.

**How it works.** Learn my voice runs `cue-voice enroll` (voice/print.rs, from the window's `voice_enroll`): its lines
come to the window as "voice-enroll" events (chat/handsfree_voice.js): `{"status": "loading"}` while the speaker model
loads (about 30 MB, downloaded the first time), "Getting ready…"; `{"listening": true, "seconds": 8}`, "Read the line
aloud now" with a level meter and a countdown; then `{"enrolled": true}`, the toast "Learned your voice", or
`{"error": "…"}`, said in the row with Try again. Cancel closes its stdin and nothing is saved. The print is
`voiceprint.json` in Cue's data folder, next to voice.json; it never leaves the Mac. Settings reads `voice.enrolled`
(the file is there) and `voice.only_me` (on till turned off), and hands-free starts its mic with `only_me` when both
are true: `cue-voice listen --turns --only-me` (or `--only-me` alone with "Send when I've finished" off), which passes
on only speech in your voice. Apple silicon only, like the rest of cue-voice; elsewhere Learn my voice says so.

**Tests.** src-tauri/src/voice/talk_tests.rs runs a stand-in `cue-voice enroll` (its lines handed on, learned, an
error, Forget) and checks `--only-me` is passed; src-tauri/src/testing/tests/settings.rs checks the defaults (on, not
enrolled) and that a print there reads as enrolled. tests/ui/specs/desk-handsfree-voice.spec.mjs plays the enroll
lines to the window (Learn my voice, getting ready, the line with its level and countdown, the switch on; an error
with Try again and Cancel; Forget) and checks what hands-free's mic is started with: `only_me` when learned and on, not
when it's off or nothing is learned.

**Checking it with sound on:** Learn my voice, read the line, and see the switch. Turn hands-free on with a video
playing aloud nearby: the video's words don't come into the box, yours do.

### A news channel still got through (#1925)

**Why.** A TV news reader talks in short phrases with a pause after each, and each phrase is judged on its own.
The bar for a short one was too low: 0.4 at 2 s or less. Played to the real model, the Mac's own voice saying "What's
left on the board for today?" (1.9 s) scored 0.44 against the learned voice, and another man's 1–2 s pieces reached
0.45, up to one piece in five. With dozens of phrases a minute, some were typed, and Smart Turn then heard them as a
finished turn and sent them. Long talking was never the problem: another voice's 4 s and more scores 0.2–0.45 against
a bar of 0.65. Three smaller holes made it worse:
- Each time hands-free listens, the mic's helper starts again and loads the speaker model. While it loaded, every
  stretch was kept without being judged.
- A stretch too short to judge (under a third of a second) went the way the one before it did, so a TV's odd word
  right after yours got in.
- The recognizer is a moment behind the sound, so words of a dropped stretch that came late went in with what you
  said next.

Not the cause: the window (it sends only what the box says, and a dropped stretch puts nothing there), the send
phrase, enrolment (it learns from 8 s of reading), or a missing `--only-me`.

**Fix.** A short phrase must now reach 0.5, rising to 0.65 at 4 s (Voiceprint.threshold). Your own short phrases score
0.5–0.9. A word alone under a second sometimes scores lower and is dropped, so a lone "allow" may need saying again.
Each stretch now waits for the model to load (YourWords' `waiting`; a model that can't load keeps everything, as with
no print). A stretch too short to judge is dropped. When talking starts again, the late words of a dropped stretch go
with it (YourWords.talkingAgain).

**Tests.** SpeakerTests.testATVAndAnotherVoiceAreNeverKept plays two other voices and the Mac's own voice, whole
and in 1, 1.5 and 2 s pieces, both clean and as a TV across the room sounds (Samples.swift onTV: a small speaker, the
room's echo). None of it is kept, so nothing is typed. Then your sentence and your short phrase still are. There are
tests too for the late words, the wait for the model and the too-short stretch.
desk-handsfree-voice.spec.mjs plays the helper's lines for the TV's dropped stretches to the window (nothing typed or
sent), then yours (sent).

**Still through after that fix.** Two TV snippets reached the lead after the fix was installed: "70 $79" and "Here
of Ukraine came back again and the way of refining concerns and we did have this reported Russian". The check judged
the right sound, but the words didn't come from that sound. Apple's recognizer runs on the mic and writes down
everything it hears. That includes a TV across the room that is too quiet against the room to count as talking, so
it never became a stretch and was never judged. Words were kept by when they came: everything written since the last
stretch went in with the next stretch that was kept. So the TV's sentences heard between your stretches came in
with your next one, or with a cough of yours.

**Fix.** A kept stretch's words are now written from that stretch's own sound (cue-voice StretchWords). Parakeet does
it when it's picked and loaded, padded to a second and more; otherwise Apple's recognizer runs on that sound alone.
Only when neither can be had are the mic's words used, as before. A stretch still waiting for the speaker model after
20 s is dropped, not kept. The voice log (voice.log in Cue's data folder) now has a line for each stretch, kept or
dropped, with its length and score but never its words. So the next time something gets through, it shows whether the
check passed it. Test: SpeakerTests.testATVsWordsBetweenYourStretchesNeverComeWithYours.

**Anywhere else.** Only the Mac app has a voice-print check, so nothing else has this cause. One built elsewhere should start from these bars and the wait for the model.

### The check never ran at all (#1925, third time)

**Why.** Another person's voice in the room got through after both fixes were installed, and voice.log had no "only me:" line,
ever, though every judged stretch writes one. The installed cue-voice was the new one (its StretchWords code is in
the binary), so the helper wasn't stale. The switch never reached it: the window started the mic with
`invoke("dictate_start", { only_me: true })`, but Tauri reads a command's arguments by their camelCase names
(`onlyMe`), drops any other key without a word, and the Rust side got `None`, so false. cue-voice was started
without `--only-me` since #1923 and wrote down everyone: a TV, other people, anyone. The earlier "not the cause: a missing
`--only-me`" above was wrong; the UI spec checked the window's call for `only_me`, so it passed with the bug.

**Fix.** The window sends `onlyMe` (chat/compose.js). tests/ui/commands.test.js now reads each command's arguments
from the Rust source and fails when the window sends one spelled snake_case, the way this was. The spec checks `onlyMe`.

**Similar voices.** Nothing here was ever judged, so how another nearby voice scores against yours isn't known yet. Now
that the check runs, each stretch's score is in voice.log; a similar voice that passes the bar would show there
as a kept line with a score near it, and the bar can be set from those numbers.

### Words show as you speak (#1986)

**Why they didn't.** With Only my voice on, cue-voice kept the recognizer's words to itself and sent them only once
the stretch of talking they came from had ended (0.6 s of quiet), been judged yours, and been written down again from
its own sound (#1925). So the box stayed empty the whole time you talked. It was so since #1923, and seen once the
check began to run (#1925's third fix).

**How it works now.** While a stretch goes on, cue-voice also sends what the recognizer hears in it as `{"live": "…"}`,
word by word (YourWords.live, Dictate.swift). The window shows those words in the box, lighter, after its own
(chat/handsfree_voice.js). At the pause the stretch is judged as before:

- **Yours:** the words written from its own sound go in the box, in place of the lighter ones (`{"text": "…", "live":
  ""}`, one line). They may differ a little, as they're written again.
- **Someone else's:** the lighter words go (`{"live": ""}`), and nothing goes in the box.

The lighter words are only shown. They're kept on the mic's own state, never in the box's draft, so nothing sends,
reads or saves them; what's sent is always the checked words. A TV close enough to count as talking does show for a
moment, then goes. A TV too quiet for that shows only if it talks while you do. While hands-free waits for "allow" or
"deny", nothing is shown.

**If your own words show, then go,** your voice isn't being recognized as yours: Settings → Voice → Hands-free → Learn
again, at the Mac and the mic you talk to, with nothing else playing. voice.log has each stretch's score.

**Tests.** SpeakerTests.testLiveWordsShowTillTheStretchIsJudged (shown, replaced, gone for another voice, never
kept) and testAStretchIsGoingTillItsPause; desk-handsfree-voice.spec.mjs for the window (lighter, never in the draft
or sent, replaced, gone, the box's height).

### Your own words dropped: learning takes only one clear voice (#1988)

**What was seen.** On one Mac the check refused every stretch it scored, -0.05 to 0.33 against a bar of 0.5, the
person whose voice was learned included: their words showed, then went, and nothing was sent.

**What it isn't.** The scoring. On the recorded samples the same voice still scores 0.85 when 40 dB quieter, 0.58 under
noise as loud as it, 0.79 or more at every length from 1.5 s, and 0.89 or more through the live path whatever size the
mic's buffers are.

**What gives scores like that.** A voice learned with something else talking. Learn my voice took any 8 s with 3 s of
talking in it. With a TV 10 dB louder than the reader, the print was the TV's: the reader then scored 0.30 and the TV
0.89, and Cue still said "Learned your voice".

**Fix.** Learn my voice now makes two checks (VoiceCore/Learning.swift), and saves nothing when either fails:

- **Before you read,** it listens to the room for a moment ("Checking that nothing else is talking…"). Talking in it
  stops the learning: a TV louder than you is one clear voice itself, so only this finds it.
- **After you read,** pieces of the reading 2 s long must all sound like the same person (0.45). One voice alone gave
  0.48 or more; two people in turn 0.1 to 0.2.

A voice learned before this isn't checked again: use Learn again, with nothing else playing. The bar for a stretch is
unchanged. voice.log now names the microphone when a voice is learned and each time Only my voice starts listening.

**"0.0s kept(nil)" in voice.log** was the mic stopping with nobody talking: an empty stretch, which keeps no words and
no sound. It isn't logged any more, so a kept line with no score now means only that the speaker model couldn't be had
or failed, and hands-free then keeps everyone's words, as with no voice learned.

**Tests.** LearningTests: the cause (learned under a louder TV, your own voice is dropped), one clear voice learned, a
mixed one refused, talking before you read noticed, a quiet room, a fan and a knock let through,
and an empty stretch keeping nothing.

### The second message didn't go (#2057)

**What was seen.** You talked once and it went; sometimes the next message didn't, and voice.log showed nothing for it.

**The main cause: Only my voice wasn't ready, and what you said was dropped.** Each time it listens, a fresh cue-voice
loads three models: the voice check, the end of a turn, and Parakeet (450 MB). They loaded side by side. When macOS
hasn't got Parakeet prepared (after Cue is installed, or once macOS clears its caches because the disk is nearly full),
preparing it takes over 20 s and holds up the two small ones. What you said waited 20 s for the voice check and was then
dropped, with a score of 0.0 in voice.log. And as each helper quit before Parakeet was done, the next one started over.
With recorded speech and nothing prepared, 4 messages of 4 were dropped.

The helper was also slow to go: told to stop, it first worked out a last text that hands-free never read, and the next
listening waits for it to quit. The headset said Listening with no mic on, for up to half a minute.

**Fix (cue-voice).** The voice check loads first, then the end of a turn, then Parakeet; until Parakeet is there, Apple's
recognizer writes the words, and where that isn't allowed the words wait for Parakeet. A stretch waits up to 90 s for
the voice check. A hands-free helper quits as soon as it's
told to. From nothing prepared, the voice check was ready in about 6 s and the first message was kept.

**Also found, in the window (chat/handsfree.js), each with a test that failed before:**

- A reply arriving while you talked was read at once: the mic went off mid-sentence and your words were lost. With Only
  my voice on, nothing is in the box until you pause, so Cue took you for silent. Now it waits for you (hfMidTurn).
- Words that came just after the pause was judged weren't sent until you talked again (a short "Yes, do it").
- A turn the lead ended with nothing to read could leave the headset on Waiting: Cue only looked again when something
  redrew the window. It now also looks every second.
- The box's own mic used between turns left hands-free waiting for an end it never hears of.
- A mic told to stop could go on for 20 s and more writing its last text (after a permission prompt, or with both
  hands-free switches off), and the next listening waited for it. It now waits a second at most.
- With another page of Cue open (Read), your message wasn't sent and hands-free ended.

**Not a cause.** The send phrase, on or off; ten turns in a row in the window with nothing else going on; Only my voice
judging the same recorded voice (kept every time over ten turns). The bar for your voice is unchanged.

**The log.** voice.log now has each turn by number: listening, heard you, you stopped (finished or not), sent, or why
not; and how long the voice check took to load. Cue writes only names from a fixed list (voice/turn_log.rs), so nothing
you say can be in it. Before, only Only my voice's helper wrote there, so a turn with no helper listening left no line.

**Tests.** desk-handsfree-rounds.spec.mjs: ten turns with Only my voice, ten on the send phrase, and each cause above.
desk-handsfree-recorded.spec.mjs: ten turns of recorded speech through the real cue-voice (CUE_VOICE_SOUND in place of
the mic, its own home folder); it needs cue-voice built and the models here, so it runs only when asked, as its head
says.

### Your own voice left out, and learning it stopped in a quiet room (#2059)

**What was seen.** With Only my voice on, long stretches were dropped at 0.16 to 0.21, then minutes later short ones were
kept at 0.54 and 0.64, where the same voice print had given 0.86 to 0.91 three days before. Learn my voice stopped three
times with "someone was talking" and no TV on.

**Not the cause.** macOS's own audio log for those minutes: the same built-in microphone and the same 44.1 kHz in both
runs, and nothing coming out of the Mac while the long stretches were heard (so not Cue reading aloud). The scoring was
the same code before and after the new helper was installed.

**Three faults found, the first two in hearing you, the third in learning:**

- **The voice print was never checked.** It was learned before #1988's check that only one voice is in the reading. One
  learned with someone else in it scores its owner low from then on (0.36 to 0.53 on the recordings). Its 0.86
  to 0.91 were in the first minute after learning, and that is what such a print does: learned with an unlike voice
  talking too, it gave 0.82 while they went on and 0.55 for its owner alone. (With a voice more like the owner's it lost
  nothing.) Whether this print was learned so isn't known, but 0.54 and 0.64 fit it. A print now says it was checked;
  for one that doesn't, Settings → Voice says to learn it again.
- **The mic's rate changed the score.** With a Bluetooth speaker on, macOS gives the mic at 44.1 kHz, not 48. Turned into
  the model's 16 kHz by whole samples, that came out uneven: learned at 48 and heard at 44.1, the recorded voice fell from
  0.90 to 0.86, and other people rose from 0.31 to as much as 0.46. Each sample's part is now counted, and both rates
  score within 0.01 of each other.
- **Two clicks counted as talking.** The room check before you read counted a stretch with the gaps in it, so two trackpad
  clicks 0.3 s apart passed for 0.5 s of talking, and the click that starts the learning is right there. It now counts how
  long it's really loud. That also catches a TV the old count missed when it went quiet at the end.

The line to read was also on screen during that check, so it was easily read too early. It now shows only when it's
time, and talking heard before then doesn't stop the learning: it waits up to 12 s for 2.5 s of quiet. A TV never gives
that, so it's still refused. The limits for a stretch, for one clear voice and for talking in the room are unchanged.

**What this can't say.** The log has scores, not sound, so whose voice the 0.16 to 0.21 was isn't known from it. None of
the causes above, tried on recordings, takes a clean print of the same voice down that far.

**Never without a reason.** Once 6 s of one steady voice has been left out, with none of yours between, a line under the
box says so, with a button to learn your voice again. voice.log now says why each stretch was kept or dropped (not your
voice, too short, the check not ready), its score, the score it needed, its level and the mic's rate, and why a learning
waited or stopped. Numbers only, never a word said.

**Seen in the real helper,** on recorded sound with a home folder of its own: with clicks in a quiet room, and with the
line read too early, the helper from before stopped with "someone was talking before the line was read"; the new one
learned both times. A TV all along is refused by both. The 28 Dec log can't tell which of the two it was: macOS noted
a loud sound in the first second of the third try, and nothing playing on the Mac.

**Tests.** HeardTests (clicks, reading early, a TV checked every 0.6 s, both rates, a bad print told, learned again you're
kept and others aren't, the log's reasons),
desk-handsfree-voice.spec.mjs for the window.

## In every chat, not just the lead's (#2091)

The headset and the Read only speaker now sit over every chat's box in the main window, at the same place: the right
end of the slim line on the box's top edge that says who gets your message. Settings → Voice → Hands-free and Read only
turns them on (on by default since #2104, a choice already saved kept; they do nothing until pressed; its line now
says they're on each chat's box). The lead's chat is as it was.

**Which chats, and what was tied to the lead.** Before, everything assumed the lead: the headset was drawn only in the
lead's band (box/markup.js leadLineHtml); the replies read were the lead's chat's (hfReplies, through deskChatRows);
turning it on without a lead said "No Desk lead to talk to"; its end said "the lead ended"; the note went with every
hands-free send (box/send.js asks handsFreeNoted); this file and the Settings line spoke only of the lead. Now
ui/chat/handsfree_chats.js says which chat a box is, by its key, and handsfree.js works on that chat:

| Chat | Its box's line | Whose replies are read | Where words go |
|---|---|---|---|
| The Desk lead's (Desk, B2 card) | the moss "To the Desk lead" band | the lead's answers to you, as before | the lead, with the note |
| A Desk session's, a session's own chat on the Desk | grey "To <session>" band | that session's answers to you | that session, with the note |
| An item's page | grey "To <holder> · #131" band | its holder's (the lead's when it goes to the lead) | as the page's Send sends it, with the note |
| A crew member's | grey "To <lead> · Lead" band | the crew member's own words, and its last words when done | its lead, "About <name>: …", no note |
| A Board session's, a loop's | a grey "To <session>" band, drawn only while Settings has it on | that session's answers to you | that session, with the note |
| A quiet session (started before Cue was connected) | a grey line alone under its chat | its transcript's replies | none: the speaker alone |
| An item nobody holds yet | its band, no buttons | nobody answers | — |

A reply to a message only Cue sent is in Activity, so it isn't read, in any chat. Codex's and Pi's replies, and
sessions on other machines, come through the same thread and are read the same way.

**One chat at a time.** Turning it on in another chat moves it there: the first chat gets a "Hands-free ended · moved
to <chat>" line. The headset and the speaker of one chat still take over from each other quietly.

**It stays with its chat.** As you go to other pages it carries on: what it hears goes only into its own chat's box
(never the box on screen, never a draft you half typed elsewhere), and its sends go from there. A small sign in the top
bar names the chat (an icon and its name; in a narrow window the icon alone, its name in its label): a press opens that
chat where you turned it on, × ends it with the line in that chat. A Desk box remembers where it sends while its page
is closed, so it still sends and still follows its item.

**Ends and follows, never silently.** Its session ending or the chat closing ends it with "… ended · its session ended"
in that chat, and the same as a toast when you're elsewhere. An item taken by another session (or a Desk handed to a new
lead) is followed: "Hands-free went with #131 to <session>" in the old chat, "… followed #131 here" in the new, and only
the new session's replies are read from then on. A crew member that leaves its lead's crew ends it.

**The note.** HF_NOTE ("I said this aloud…") goes only to a session that answers it and whose reply is read: not with a
"/" command or a "!" line, and not through a crew member's lead, who passes the words on.

**Narrow windows.** The grey band keeps its words with … and the pair at its end; when the band is under 300px the pills
drop their words and keep their icon and bars. The new buttons have no hover text; the lead's speaker keeps its own.

**Unchanged:** the send phrase, "send when I've finished", "hold on", Only my voice, permission prompts read and
answered by voice, pausing a video, Listen's stop square and the highlight work in each chat as with the lead (the
highlight follows a reply in a chat that draws it with Listen's marks; a crew member's chat draws its words otherwise,
so nothing is lit there). A quiet session's transcript is read only while Cue is reading it, which is while its chat is
open.

**For the add-on's screens:** a chat there gets the same by drawing its box with boxHtml (look "composer") under a key
whose session BOX_OWNERS gives (its `sid`), and its own Send through BOX_OWNERS `owns`/`send` so a send works with the
page closed; a `pre` band, or none and the grey one is drawn; and `addOn.place`/`goPlace` for its page, so the top bar's
sign opens it. Replies come from that session's thread, so nothing more is needed unless its chat shows something else
(then hfChatOf needs a kind for it).

**Tests.** tests/ui/specs/desk-handsfree-chats.spec.mjs: each kind of chat (the pair at its line's right end, no hover
text), a loop's, an item nobody holds and a quiet session, a Board session's send and reading (Cue's own turns left
out, read once), Codex and Pi, one chat at a time, staying with its chat across pages (its box only, the sign opens and
ends it), the note, a session ending, an item followed, a narrow window. They failed on the code before this change.
