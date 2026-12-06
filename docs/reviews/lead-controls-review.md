# The 13 controls the Desk lead says it lacks: add, change or drop

Written 5 December 2026 on item #1396. Builds on [why-fixes-repeat.md](why-fixes-repeat.md) and the rule that a
visible lead runs each Desk and only dispatches. Read for this: the lead's own instructions, the code that decides
what counts as "unpark", and the Away plan. None of the 13 was made to happen again here, so where a cause is not
known this page says so. Nothing in the repo changed except this file. No tests were run.

The question: would adding these make the Desk worse, or are they valid? Written for any project's Desk, not only
Cue's.

## In plain words

**Five are valid as asked, six are valid in a different shape, two should be dropped.** No control here is
dangerous if built in the shape below. Three would make things worse if built as worded: 2 and 5 let the lead move
what is yours to decide, and 10 lets work happen outside the item list.

Three tests were put to each one:

- **Does it keep the lead a dispatcher?** Order, routing and hand-offs are the lead's. What gets built, taste, push,
  release and delete are yours.
- **Can you see it?** Anything Cue or the lead does on its own must show on the Desk, on the item or the machine
  it touched.
- **Does it fix the cause, or one spot?** Four of the 13 (3, 4, 6, 11) are the same fault seen in four places: a
  line of the lead's was refused and nobody was told. Built one by one, that is habit 2 of why-fixes-repeat again.

## The verdicts

| # | Control | Verdict | Why, and the better shape |
|---|---|---|---|
| 1 | Away hides the lead's questions while you are writing | **Change** | Real gap: you are plainly there, and the answer to your own message is hidden. But Cue must not turn Away off for you, and must not pour out every held question. Shape: while Away is on, the lead's reply to a message you just wrote shows in full, question included. Everything else stays held, with one line under the reply: "Away is on · 3 questions waiting". |
| 2 | Unpark should accept any message that names the item | **Change** | As worded it makes things worse: "how is 1391 doing?" and "leave 1391 parked" name the item too. Parking is your say. Adding more words to the list is fixing one spot. Shape: when your message names a parked item and the lead thinks you want it back, it asks "Unpark #1391?" and your yes counts. One rule, no guessing. |
| 3 | LAND FIRST only works on an item already in the landing line | **Add** | Order is the lead's job, and the usual case is real: main is shut, the fix is still being worked on. Shape: LAND FIRST on an item not yet in the line marks it "lands next when it finishes", and the item says so. Still only for the fix that reopens main. |
| 4 | MERGE is refused once an item has started | **Drop** | The refusal is right. A started item has a session and work in it; merging would throw that away or hide it. What the lead needs already exists: route the second item to the first one's holder, so one session holds the whole problem. The refusal should say that. |
| 5 | No line to change an item's done-when | **Change** | Real gap: when you add to an item, its done-when stays old, so the check is against the wrong thing. But done-when is the "what", which is yours. A lead that can rewrite it alone can move the goalposts to match what was built. Shape: allowed only in a reply to your own message, from your words. The item keeps the old text, shows the change and has Undo. |
| 6 | A ROUTE of an item whose holder waits on a question failed silently | **Add**, as a rule | Not a new control, a fault. Make it one rule for every line: a line Cue does not carry out comes back to the lead in the same turn with the reason and what works instead. That covers 3, 4 and 11 as well. Why this route did nothing is not known yet; find that first. |
| 7 | New sessions kept going to a full, silent machine | **Add** | Real, and it wasted work. The risk is hidden automation, so make it loud: a machine that failed its last start or is low on disk is marked "not taking work" on the Desk with the reason, work goes to the next machine your settings allow, and if there is none it waits and says so. It comes back on its own once it answers. Cue never deletes anything to free space. |
| 8 | Machine health is not in the lead's updates | **Add**, inside 7 | Same problem as 7, so one item, one holder. Tell the lead once when a machine goes bad and once when it is back, not in every update. Show you the same thing on the Desk. |
| 9 | The lead cannot reply with nothing to a no-op notice | **Change** | The filler is real, but "let the lead say nothing" treats the wrong end. A notice that needs nothing should not ask for a reply at all: it waits and arrives with the next message that does. That also saves the cost of waking the lead. This is the same chat that was fixed too far each way this week, so the written rule for what shows in the lead's chat, with its test, comes first. |
| 10 | A note re-sent over and over to a session with no item, and no way to message such a session | **Drop** the control, **fix** the fault | The re-sending is a fault with no known cause: find it first. Messaging a session that holds no item is work outside the item list, which you cannot see or check. A lead only dispatches: if something needs doing, it is an item. |
| 11 | NOTE #new fails in the same reply | **Add** | A plain inconsistency: #new already works in ROUTE, WAY, PARK and FEATURE, and the lead is told a note with a route in the same reply goes to whoever takes the item. Shape: one place decides what #new means, for every line, with one test across all of them. |
| 12 | The lead reads a session's last reply from its files | **Change** | The lead digging in files is the lead doing work, it costs a lot, and it cannot work for a session on another machine. But it does it for one real reason: an item says "working" while its session sits waiting. Shape: in exactly that case Cue puts the session's last reply, cut short, in the lead's update. No general "read any session" control. |
| 13 | The lead reads full-run results from disk | **Change** | Same as 12. The lead needs three things to route a failure: which tests failed, which item each was traced to, or "not traced". Put those in the notice. Not the log: a lead with the log starts finding causes, which is a session's job. Leans on the full run blaming per test. |

## What would make things worse

- **Building the four refused-line cases one at a time** (3, 4, 6, 11). The fifth and sixth cases would show up next
  week. One rule, one test.
- **2 and 5 as worded.** Both let the lead act on a guess about what you meant, on things that are yours.
- **10 as worded.** A side channel to sessions with no item is the hidden work the visible lead replaced.
- **9 as a "say nothing" line with no rule behind it.** A lead that may go quiet will sometimes go quiet on
  something that mattered, and the fix for that would be the fourth turn of the same wheel.
- **7 done quietly.** Work that moves to another machine without the Desk saying so is worse than work that waits.

## An order

Five pieces of work, each with one holder. The first three are faults that lose work or hide it; the last two are
comfort.

1. **Every refused line is answered, and #new means one thing everywhere** (6, 11, with 3 and the wording for 4).
   Starts with finding why the route in 6 did nothing.
2. **Machines that cannot take work** (7 and 8).
3. **The note sent over and over** (the fault in 10). A "find the cause" item, nothing more until it is found.
4. **What the lead is told, so it stops reading files** (12 and 13), and **notices that need no reply** (9), after
   the chat rule is written down.
5. **Things that are yours, asked properly** (1, 2 and 5): the reply to your message shows during Away, a yes to
   "Unpark #n?" counts, and a done-when change from your words with Undo.

## What this did not check

- None of the 13 was reproduced. 6 and 10 have no known cause.
- Whether the full run already blames per test was not checked; 13 depends on it.
- How many of the lead's lines can be refused today was not counted, so the size of piece 1 is a guess.
