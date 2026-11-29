# Skills instead of more agents, for Cue (#1005)

Written 2026-11-29 by Fable. This is a talk-through. Nothing was run and nothing in Cue was changed.

## The idea

The video's claim, as summed up, has four parts.

- One capable agent with a library of skills beats many agents. A skill is a small folder of instructions the
  agent opens only when the job calls for it.
- Build skills from real sessions, not from imagination.
- Don't hobble a newer model with long or outdated instructions.
- Sometimes try with no skills at all, to see what the model already does well.

## What I read

The Desk lead's rules, the crew lead's rules, the words a session gets when it is handed an item, the routing
rules doc and the priced token strategy doc.

Three things on the reading list were not there. The repo has no CLAUDE.md. There is no
docs/desk-session-reuse.md. No relay plugin is installed on this Mac. The skills folder in the home directory
holds only Anthropic's own skills, none of the project's own. The loop rules live in the add-on, so I did not read them.

## How Cue instructs its agents today

The Desk lead gets one long set of rules, about four thousand tokens, with around forty-five commands. It is
sent once, when the lead starts, not with every message. Each message then carries a short block: the list of
items, the sessions that can take work, and five sentences of routing guidance.

Every hosted Claude session gets the crew lead's rules, about six hundred tokens, also once at start.

Every session that is handed an item gets about four hundred tokens of item rules: how to say done, how to
record a decision, how to offer a pick, where designs go.

## Where the idea fits

**Working sessions are the best fit.** Nothing points a fresh session at what the project already knows. There
is no CLAUDE.md and no project skill, while the developer docs run to hundreds of pages' worth of how-to. So
every new session finds its own way: how to run the app, how to run one test, where the Desk's code lives. The
token doc priced that. An item in a fresh session cost a dollar seventy-four at the median. An item in a session
that had worked nearby cost sixty-four cents. Skills built from real sessions would close much of that gap.

**The item rules are hobbling in a small way.** Every item gets the forms for designs, picks and checks, even
an item like this one that only talks. Those forms could go only to items that can use them.

**The crew rules carry numbers tuned for an older model.** Steps of eighty thousand tokens, parts of twenty
minutes, at most two reviews. They are worth testing again on the current model, not assuming.

## Where it doesn't fit

**The lead's rules are not a per-message cost.** They sit in the system prompt and are cached. Moving them
into skills saves little money. What it would save is attention: most turns use about five of the forty-five
commands.

**The lead's commands are a protocol, not know-how.** Cue reads those lines. A lead that has not opened the
right skill writes a line Cue can't read, or never learns the command exists. Cue does tell it when a line is
refused, but each miss costs a turn. That makes this the riskiest thing to move.

**Many sessions in Cue are not the video's "many agents".** Desk sessions exist so work can run side by side
in separate copies of the code. They are not specialised roles. The video's point does apply to crews and review
rounds, which were about eighty-five dollars of a four hundred and sixty-four dollar day.

## What I recommend, in order

**First, project skills for working sessions.** Read a week of real session records and list what fresh
sessions spend their first turns finding out. Write three or four skills from that, each under a page, in the
repo's own skills folder so every copy and every machine gets them. My guess at the list, before reading the
records: running the app and seeing a change, running one screen test and updating its picture, running the
Rust tests the fast way, and where the Desk's code lives. Then compare what a fresh-session item costs before
and after.

This goes first because it is the cost the numbers point to, it can't break anything Cue reads, and it makes
the later steps cheaper. Once a fresh session starts well, the lead can prefer new sessions over waking big old
ones, and fewer crews are needed.

**Second, trim the item rules.** Send the designs, picks and check forms only to items that can use them.

**Third, show rare commands only when they apply.** Cue already knows the Desk's state. It can put a rare
command's form in the Desk block only when the Desk is in that situation: the hold command only when another
Desk shares the repository, the other-machine route only when there is another machine. Cue already does this
for new items.

**Last, and only maybe, split the lead's rules into skills.** Before that, run the "no skills" test: one Desk
for one day with a lead that has only the core commands, and count the lines Cue refuses against a normal day.
If the count is low, the split is safe. If it is high, leave the rules whole.

## What is not known

I have not read the session records, so the skill list is a guess. The cost figures are from the token doc of
17 November and are twelve days old. The loop rules were not read. Whether today's model still needs the crew
rules' numbers is untested.
