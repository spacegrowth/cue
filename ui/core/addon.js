// Cue UI core: the add-on's slots in the window (ui/core/state.js has the rest of the window's state).
/** What the optional add-on adds to the window (addon.js, empty without it; a build with the add-on serves its own in
 *  that file's place). It sets these; as here, the window has none of it. */
const addOn = {
  /** Its views in the header's switch, after Desk: { id, label() → the button's inside, html() → the view }; one with
   *  `first` goes before Board. One with `full` fills the window: no button in the switch, drawn without the top bar
   *  (the strip that drags the window stays); it's opened from the add-on's own button. */
  views: [],
  /** HTML drawn right after Cue's mark in the top bar. */
  markAfterHtml: () => "",
  /** A session's name as shown (the add-on may tidy it), and a mark drawn before it wherever its name is shown. */
  name: (sid, name) => name,
  nameMark: (sid) => "",
  /** A line on a session's card, under its title. */
  cardLine: (sid) => "",
  /** Its rows in Waiting, among the newest, and how many there are. */
  waiting: () => ({ html: "", count: 0 }),
  /** Its drawer under the Board's Sessions, with Desks, Starred and Recently answered (drawerHtml), or "". */
  boardDrawer: () => "",
  /** Its entries in the waiting chip's list, oldest first: { since, shown() → whether the window shows it now, open() }. */
  waitingChips: () => [],
  /** A notification clicked, `id` its key (a card's id, or one the add-on posted) and `sid` the card's session (null
   *  when it isn't a card): true when the add-on opened it in its own place, false to leave it to the window. */
  openNotice: (id, sid) => false,
  /** A card at the top of a session's chat. */
  chatTop: (sid) => "",
  /** The page of a Setup tab on a session's tab row, after Files (what its top card's loop runs with), or "" for none. */
  chatSetup: (sid) => "",
  /** A reply of session `sid` as drawn: its text (the add-on may take a block of its own out of it) and anything it
   *  draws after it (a card for that block); `at`: when the reply was written (ms, 0 when not known). */
  reply: (sid, text, at = 0) => ({ text, after: "" }),
  /** A reply's text with the add-on's own blocks taken out, for what reads or passes a reply on (Listen, Read, Send
   *  to…): no side effects, cheap. */
  plain: (text) => text,
  /** Items in a session's ⋯ menu. */
  chatMenu: (sid, s) => "",
  /** The Desk (desk.js) of `project`: its holders beside the leads and sessions, each a group in the list:
   *  [{ key, name, sub (what it is, a few words), items (Desk items it holds) }]. */
  deskHolders: (project) => [],
  /** The pane for one of its holders (from deskHolders) when its head is clicked: HTML under "‹ <lead's name>", or "" for
   *  its name alone. */
  deskPane: (holder) => "",
  /** A live session found with ⌘K while one of its views is shown: opened there, true; false to show its conversation
   *  in a pop-up over the view (sheets.js openFound). */
  openFound: (sid) => false,
  /** What ⌘K finds while one of its views is shown, above that view's sessions (sessions.js findHere): { title, rows:
   *  [{ html, open }], sessions, sids, place, ask }, or null for the Board's ⌘K. */
  findHere: (q) => null,
  /** The session (its id) whose chat one of its views shows now, or null: the shared chat (chat/thread.js shownChat,
   *  followSteps) loads its earlier messages and follows its steps there as it does on the Board and the Desk. */
  shownChatSid: () => null,
  /** Click rules as app/delegate.js walks them ((target, event) → true when taken), tried before the Board's own. */
  clicks: [],
  /** After each new state from Cue is in `state`, before the window draws it (app.js setState). */
  stateChanged: () => {},
  /** Back and Forward (app/goback.js): what's open in its view `view` that makes it a place of its own (the loop open,
   *  say), as something JSON can hold, or null for the view alone; and that place put back (`place` as place() gave
   *  it, or undefined), before the window draws. */
  place: (view) => null,
  goPlace: (view, place) => {},
  /** Once the window has its state (boot, app.js). */
  boot: () => {},
};
