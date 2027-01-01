# Why an idle session took no message, and was started again for it

Desk item #2162. Records read, nothing changed: this Mac's `sends.log` and `hooks.log`, `pmset -g log`, and the four
sessions' own transcripts. Claude Code 2.1.358 was timed in an empty folder, with no message reaching its service.

## Result

**The sessions weren't stuck. They were still starting.** Claude Code runs every start hook (a script set up to run
first: yours, the project's or a plugin's) before it reads anything. Until the last one is done it answers nothing, not
even Cue's own setup request. Cue asked "do you read your input?", heard nothing for 20 s, and closed it. The new process
began the same start hooks from the beginning.

All four restarts on this Mac were brand-new sessions. In each, the transcript's first line comes after Cue's decision:

| Asked | Started again | Its first line of its own | The Mac |
| --- | --- | --- | --- |
| 12-29 17:12:48 | 17:13:08.9 | 17:13:10.9, in the **old** process, 2 s too late to save it | Awake, load 29 to 45 a few minutes later |
| 12-31 13:41:22 | 13:41:42.9 | 13:42:13.7, in the new one | Awake; its load then isn't recorded |
| 01-01 03:12:08 | 03:12:58 | 03:13:45 | Dozing (asleep 03:12:27 to 03:12:47), load about 65 |
| 01-01 03:30:34 | 03:31:00 | 04:20:35 | Dozing (going to sleep 03:30:57) |

In the last one the log names the hook: a plugin's start hook, cancelled after 1,032 s.

### What holds up an answer, measured

| While | Setup request answered | Cue's question answered |
| --- | --- | --- |
| Nothing special | 0.2 s | at once |
| A start hook of 25 s | 25.2 s | not until 25.2 s, then all of them together |
| An MCP server that never connects | 0.2 s | at once; the server reads "pending", then "failed" at 30 s |
| A prompt hook of 20 s | 0.2 s | at once |
| Resuming an 81 MB conversation file | 0.3 s | at once (it answers; whether it had read the whole file isn't shown) |

So of the causes suspected, only the start hook does it. An MCP server turned on from Cue's list while the session runs
does too, for up to 30 s, and #2070 covers that one.

## Each case

| Case | Cause? | Test |
| --- | --- | --- |
| Start hook slow, on this Mac and on a machine | **Yes, all four** | `a_new_session_whose_start_hook_is_slow…`, and `up_tests.rs` against a real host process |
| Mac asleep or dozing in the 20 s | Made two of them slower. The 20 s already stood still in real sleep; the minute awake between two sleeps counted | `a_mac_that_sleeps_while_its_answer…` |
| Busy Mac | Makes a start slower. One that is up answers late (7 to 14 s seen) and was left alone | `one_slow_but_answering…` (#2039) |
| Long chat, MCP servers, prompt hooks | No, as measured above | none to fail |
| Sign-in or network not answering | No: it reads its input all the same | `a_session_whose_service_doesnt_answer…` passed before the fix too |
| Waiting for its connection (#2126) | Reads as "working" with no turn, so its messages were never looked at | `one_waiting_for_its_connection…` |
| Restarted, comes up, goes quiet again | Nothing looked at it again: "Starting it" for good | `one_that_comes_up_and_goes_quiet…` |
| The same words sent three times | One restart made them go in five times | `the_same_words_sent_three_times…` |
| The agent ends before reading | Started again each time it ended | `an_agent_that_keeps_ending…` |

Each `still_starting.rs` test named failed before the fix, except the sign-in one. `one_slow_but_answering…` is #2039's own.

**Why it came back after a restart.** The start hooks run again at every start, so the next wait is as long. Nothing
remembered that a message had had its restart: another was allowed 5 minutes later, and after each exit.

## Did cue-host lose or hold anything?

No, as far as the records go. All seven messages to these sessions were received and delivered (`received=`,
`delivered=` in `sends.log`), and each is in its session's transcript. The host passed them on; the process hadn't begun
to read. In `up_tests.rs` a real host keeps two messages through a slow start, and through Cue itself being started
again, and each is read once.

On 12-29 both messages were read **twice**, by the old process as it was being closed and again by the new one. That was
the restart's doing, not the host's.

## What changed

- A process that hasn't answered yet is starting, however long it takes (`hosted/up.rs`, read from its own lines, so also
  after Cue is started again). It's never asked, never called "not reading", never started again.
- While this Mac or the session's machine is asleep, or has been awake under 2 minutes, silence doesn't count.
- A message gets one restart by itself. After that it says "Not answering", with Start it again and Cancel.
- Past 30 s of starting, the message says what it waits for, with the same two buttons.
- The chat never says "Waiting on you" while a message of yours is on its way.
- What the process last printed (the kind of line, never its words), the end of its error output and the load go in
  `sends.log` when it goes quiet. That file stays on the Mac.

## v0.2.10 and main

- v0.2.10 has the same fault as main had: both start a slow starter again. Its code for this differs from main's only in
  #2070 (an MCP server being switched from Cue's list), which v0.2.10 lacks.
- A Board session and a Desk lead go through the same code. What differs is the folder, and so its start hooks, and that
  a lead is seldom brand new.

## Not settled

- **The session in the photos.** It's on another machine, and its log wasn't read. A slow start fits what was seen (taken
  in the end, normal since, one session and not the others), but that isn't proof.
- **Why 12-29's messages weren't recognised as read.** Cue checks the closed process's log for that, and the check finds
  them in the log as it is now. Most likely the lines weren't there yet. Cue now looks once more, after the new process
  has started.
- **Order on 01-01 03:30.** A note reached that session before the item it was about. They went to Cue in that order
  within the same moment; nothing here swapped them.
