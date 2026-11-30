//! At launch, the hosted sessions cue-host kept running while Cue was away are picked up off the window's thread:
//! with many it takes seconds (a round trip to cue-host and a read of each one's conversation), and while its
//! thread waits the window takes no click or key (#456). Until a session is, anything for it that reaches the hosted
//! port from another thread waits: a message sent meanwhile would start a second Claude on a conversation cue-host
//! still runs. Only for that session (#1109): with hundreds kept, some on machines a round trip away, the whole pickup
//! took most of a minute after each restart, and a message to the Desk's lead said Sending… all that time. The Desk
//! leads are picked up first.

use super::*;
use std::collections::HashSet;
use std::thread::ThreadId;

/// Whether the pickup runs, on which thread (that one goes on through the port: what it picks up can report, and be
/// sent to, on its own thread), and the sessions it hasn't picked up yet.
#[derive(Default)]
pub(crate) struct PickingUp(Mutex<Pickup>);

#[derive(Default)]
struct Pickup {
    on: bool,
    owner: Option<ThreadId>,
    left: HashSet<String>,
}

impl PickingUp {
    /// Until the pickup is over, on any thread but its own.
    pub(crate) fn wait(&self) {
        self.wait_until(|_| false);
    }

    /// Until session `sid` is picked up (or the pickup is over), on any thread but the pickup's own.
    pub(crate) fn wait_for(&self, sid: &str) {
        self.wait_until(|p| !p.left.contains(sid));
    }

    fn wait_until(&self, done: impl Fn(&Pickup) -> bool) {
        let me = std::thread::current().id();
        loop {
            let over = {
                let g = crate::locking::lock(&self.0, "hosted pickup");
                !g.on || g.owner == Some(me) || done(&g)
            };
            if over {
                return;
            }
            crate::clock::sleep_ms(5);
        }
    }

    /// The pickup starts: every session in `left` waits for its turn.
    fn start(&self, left: HashSet<String>) {
        let mut g = crate::locking::lock(&self.0, "hosted pickup");
        *g = Pickup { on: true, owner: None, left };
    }

    fn run_on(&self, owner: ThreadId) {
        crate::locking::lock(&self.0, "hosted pickup").owner = Some(owner);
    }

    /// Session `sid` is picked up (or there was nothing to pick up for it): what waits on it goes.
    pub(crate) fn picked(&self, sid: &str) {
        crate::locking::lock(&self.0, "hosted pickup").left.remove(sid);
    }

    fn over(&self) {
        let mut g = crate::locking::lock(&self.0, "hosted pickup");
        *g = Pickup::default();
    }
}

/// Session `.1` picked up when this goes, however its pickup went (hosted.rs reattach_hosted).
pub(crate) struct Picked<'a>(pub(crate) &'a PickingUp, pub(crate) &'a str);

impl Drop for Picked<'_> {
    fn drop(&mut self) {
        self.0.picked(self.1);
    }
}

/// The pickup over when it ends, however it ends (a panic in it must not leave every send waiting).
struct Over<'a>(&'a PickingUp);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.over();
    }
}

impl Hub {
    /// Launch: the hosted sessions cue-host kept running picked up (`reattach_hosted`) on a thread of their own,
    /// then `then` on it (what must come after them). Returns at once; from now until they are picked up, a send
    /// to a hosted session waits.
    pub(crate) fn reattach_hosted_then(self: &Arc<Self>, then: impl FnOnce(&Arc<Hub>) + Send + 'static) -> std::thread::JoinHandle<()> {
        let left = self.read(|st| st.sessions.all().into_iter().filter(|s| s.origin.hosted).map(|s| s.origin.session_id).collect());
        self.picking_up.start(left);
        let me = self.clone();
        std::thread::spawn(move || {
            {
                me.picking_up.run_on(std::thread::current().id());
                let _over = Over(&me.picking_up);
                me.reattach_hosted();
            }
            then(&me);
        })
    }
}
