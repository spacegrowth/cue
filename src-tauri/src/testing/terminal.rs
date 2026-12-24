//! A terminal per session that records every key Cue sends it and answers as the test says (`Takes`, and
//! what its screen shows). Typing into a session whose agent takes it fires that agent's prompt hook, as
//! Claude Code would, through the World (`on_prompt`).

use crate::model::Origin;
use crate::terminal::dialog::Dialog;
use crate::terminal::keys::Keys;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What the agent in a pane does with a typed message.
#[derive(Clone, Default)]
pub enum Takes {
    /// Takes it: its prompt hook fires.
    #[default]
    Prompt,
    /// Typed, and nothing ever says it was taken.
    Nothing,
    /// The terminal refuses it (the pane's gone): typing fails with this.
    Refuses(String),
    /// Typing doesn't return until `release` (a tmux server not answering), then takes it.
    Hangs(Arc<AtomicBool>),
    /// Typing takes this long by the World's clock (a tmux trip answering late), then takes it.
    Slow(u64),
    /// The paste lands but its Enter doesn't take: the text sits in its box (seen there) until the
    /// `n`th Enter pressed after it, which submits it (its prompt hook fires).
    AtEnter(u32),
}

/// One thing Cue did to a session's terminal.
#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Typed(String),
    Enter,
    Escape,
    Number(usize),
}

/// How a session's pane behaves, and what its screen shows.
#[derive(Clone, Default)]
pub struct Pane {
    pub takes: Takes,
    /// Whether a typed message is seen still in its box (None: its screen can't be read).
    pub in_box: Option<bool>,
    pub dialog: Option<Dialog>,
    /// A number pressed only moves the dialog's cursor to it; Enter picks it.
    pub picks_at_enter: bool,
    /// What a pick leaves on its screen: the next dialog, if any.
    pub then: Option<Dialog>,
    pub gone: Option<bool>,
    /// Esc refused with this (the pane went between two keys).
    pub no_escape: Option<String>,
    /// What its screen shows (None: its pane is gone).
    pub screen: Option<String>,
}

type OnPrompt = Box<dyn Fn(&Origin, &str) + Send + Sync>;

#[derive(Default)]
pub struct FakeTerminal {
    panes: Mutex<HashMap<String, Pane>>,
    /// What Cue did, by session, in order.
    keys: Mutex<Vec<(String, Key)>>,
    on_prompt: Mutex<Option<Arc<OnPrompt>>>,
    /// Typings held up in a hung pane right now.
    hung: std::sync::atomic::AtomicUsize,
    /// Typings in progress right now, and the most at once (two pastes into one box would make it 2).
    typing: std::sync::atomic::AtomicUsize,
    most_at_once: std::sync::atomic::AtomicUsize,
    /// How late every trip to it answers (`lags`).
    lag_ms: std::sync::atomic::AtomicU64,
}

impl FakeTerminal {
    /// What an agent that takes a message does: its prompt hook (the World sends it through the socket's path).
    pub fn on_prompt(&self, f: impl Fn(&Origin, &str) + Send + Sync + 'static) {
        *crate::locking::lock(&self.on_prompt, "fake terminal hook") = Some(Arc::new(Box::new(f)));
    }

    /// Every trip to it answers `ms` late from now on, as a slow tmux server does (CUE_CHAOS_TMUX_DELAY_MS
    /// in the soak): a real wait, on the caller's thread, as a tmux command's is.
    pub fn lags(&self, ms: u64) {
        self.lag_ms.store(ms, Ordering::SeqCst);
    }

    fn lag(&self) {
        let ms = self.lag_ms.load(Ordering::SeqCst);
        if ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }

    /// Change how session `sid`'s pane behaves.
    pub fn pane(&self, sid: &str, f: impl FnOnce(&mut Pane)) {
        f(crate::locking::lock(&self.panes, "fake panes").entry(sid.to_string()).or_default());
    }

    /// Everything Cue did to session `sid`'s terminal, in order.
    pub fn keys(&self, sid: &str) -> Vec<Key> {
        crate::locking::lock(&self.keys, "fake keys").iter().filter(|(s, _)| s == sid).map(|(_, k)| k.clone()).collect()
    }

    /// What was typed into session `sid`, in order.
    pub fn typed(&self, sid: &str) -> Vec<String> {
        self.keys(sid).into_iter().filter_map(|k| if let Key::Typed(t) = k { Some(t) } else { None }).collect()
    }

    /// Wait (for real, a few seconds at most) until a typing is held up in a hung pane.
    pub fn wait_hung(&self) {
        let t0 = std::time::Instant::now();
        while self.hung.load(Ordering::SeqCst) == 0 {
            assert!(t0.elapsed().as_secs() < 5, "nothing is typing into a hung pane");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// How many Enters Cue pressed in session `sid`'s terminal on their own (the retries after a paste).
    pub fn enters(&self, sid: &str) -> usize {
        self.keys(sid).iter().filter(|k| **k == Key::Enter).count()
    }

    /// The most typings that were ever in progress at once, across every pane.
    pub fn most_at_once(&self) -> usize {
        self.most_at_once.load(Ordering::SeqCst)
    }

    fn of(&self, o: &Origin) -> Pane {
        crate::locking::lock(&self.panes, "fake panes").get(&o.session_id).cloned().unwrap_or_default()
    }

    fn note(&self, o: &Origin, k: Key) {
        crate::locking::lock(&self.keys, "fake keys").push((o.session_id.clone(), k));
    }

    fn prompt_hook(&self, o: &Origin, text: &str) {
        let hook = crate::locking::lock(&self.on_prompt, "fake terminal hook").clone();
        if let Some(hook) = hook {
            hook(o, text.trim());
        }
    }
}

/// How long a hung pane waits to be released before the test is told it never was.
const HANG_MS: u64 = 20_000;

impl Keys for FakeTerminal {
    fn type_into(&self, o: &Origin, text: &str) -> Result<String, String> {
        self.lag();
        let now = self.typing.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(now, Ordering::SeqCst);
        let r = self.type_now(o, text);
        self.typing.fetch_sub(1, Ordering::SeqCst);
        r
    }

    fn press_enter(&self, o: &Origin) -> Result<(), String> {
        self.lag();
        self.note(o, Key::Enter);
        if self.of(o).picks_at_enter {
            self.pane(&o.session_id, |p| p.dialog = p.then.take());
        }
        if let Takes::AtEnter(n) = self.of(o).takes {
            if self.enters(&o.session_id) == n as usize {
                self.pane(&o.session_id, |p| p.in_box = Some(false));
                let last = self.typed(&o.session_id).pop().unwrap_or_default();
                self.prompt_hook(o, &last);
            }
        }
        Ok(())
    }

    fn press_escape(&self, o: &Origin) -> Result<String, String> {
        self.lag();
        if let Some(why) = self.of(o).no_escape {
            return Err(why);
        }
        self.note(o, Key::Escape);
        Ok(format!("fake pane {}", o.session_id))
    }

    fn press_number(&self, o: &Origin, n: usize) -> Result<(), String> {
        self.lag();
        self.note(o, Key::Number(n));
        self.pane(&o.session_id, |p| match &mut p.dialog {
            Some(d) if p.picks_at_enter => d.selected = n - 1,
            _ => p.dialog = p.then.take(),
        });
        Ok(())
    }

    fn text_in_box(&self, o: &Origin, _text: &str) -> Option<bool> {
        self.lag();
        self.of(o).in_box
    }

    fn box_empty(&self, o: &Origin) -> Option<bool> {
        self.lag();
        self.of(o).screen.and_then(|s| crate::terminal::focus::box_empty(&s))
    }

    fn dialog_on(&self, o: &Origin) -> Option<Dialog> {
        self.lag();
        self.of(o).dialog
    }

    fn agent_gone(&self, o: &Origin) -> Option<bool> {
        self.lag();
        self.of(o).gone
    }

}

impl FakeTerminal {
    /// One typing, as the pane is told to take it.
    fn type_now(&self, o: &Origin, text: &str) -> Result<String, String> {
        let pane = self.of(o);
        match pane.takes {
            Takes::Refuses(why) => return Err(why),
            Takes::Hangs(release) => {
                self.hung.fetch_add(1, Ordering::SeqCst);
                let t0 = std::time::Instant::now();
                while !release.load(Ordering::SeqCst) {
                    assert!(t0.elapsed().as_millis() < HANG_MS as u128, "a hung pane was never released");
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                self.hung.fetch_sub(1, Ordering::SeqCst);
            }
            Takes::Slow(ms) => crate::clock::sleep_ms(ms),
            Takes::Prompt | Takes::Nothing | Takes::AtEnter(_) => {}
        }
        self.note(o, Key::Typed(text.to_string()));
        match self.of(o).takes {
            Takes::Prompt | Takes::Hangs(_) | Takes::Slow(_) => self.prompt_hook(o, text),
            Takes::AtEnter(_) => self.pane(&o.session_id, |p| p.in_box = Some(true)),
            Takes::Nothing | Takes::Refuses(_) => {}
        }
        Ok(format!("fake pane {}", o.session_id))
    }
}
