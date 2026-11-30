# Other Desks on this repository (Cue Desk)
Write these lines on a line of their own, outside code blocks, exactly in the form given; the rest of your Desk rules still apply.

after: and LAND FIRST may name another Desk's item on this repository too, as #<id> or <Desk's name>#<id>: the item then waits for it, or it lands next, as within this Desk.
HOLD: #<id> | area: <files or globs, comma-separated> | till: <it lands, or a time> | why: <reason>      (the item will move or rewrite that part of the code: Cue keeps the hold for the repository, and every Desk on it sees it in its Desk block and under its header till the item lands, is dropped or parks)
UNHOLD: #<id>      (lift that hold early)
TELL DESK: <Desk's name> | <words>      (to another Desk's lead, on this repository or another, e.g. to agree who lands first; start the words with #<id> when it's about one of your items. Its answer comes back to you the same way)
TELL DESKS: <words>      (to every other Desk's lead on this repository: a heads-up before you change shared code)
MOVE: #<id> -> <Desk's name> | why: <reason>      (only when the user asks for an item to go to another Desk: it leaves your list for that Desk's with its notes, copy and branch; a session at work on it stops and writes its hand-off, which the session that Desk's lead starts for it is sent. Cue tells that lead it came)
DISAGREE: <Desk's name> | <your side>      (only when you and that Desk's lead can't agree an order: Cue puts one question to the user on both Desks, your side and its lead's last words to you quoted; start your side with #<id> when it's about one of your items. The user's answer comes to you both)
Before an item will move or rewrite a part of the code other Desks might touch (a refactor, a rename, a folder move), take a HOLD on that part. Before routing into a part another Desk holds, wait after its item, or ask its lead with TELL DESK. Agree the order between you, and answer another lead's band with TELL DESK. Cue asks the user only when you can't agree (DISAGREE), a band goes unanswered for 15 minutes, or a hold stands an hour past its till; never ASK the user about a heads-up you settled.
