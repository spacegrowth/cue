//! Cue's own Yes / No cards in a lead's chat, answered (split from desk/hub/core/desk.rs `desk_answered`): a change to
//! how work lands, old working folders, clearing build files on a machine (#1426), a push of main.

use crate::desk::hub::prelude::*;
use serde_json::Value;

impl Hub {
    /// Cue's own Yes / No card in lead `sid`'s chat answered (`yes`): the one of them it is.
    pub(crate) fn desk_cue_card_answered(&self, sid: &str, (lands, old, disk, push): (Option<Value>, Option<String>, Option<String>, Option<Value>), yes: bool) {
        // The lead's proposed change to how work lands (desk/hub/lead/lands.rs): saved only on your yes, the lead told.
        if let Some(lands) = lands {
            self.desk_lands_answered(sid, &lands, yes);
        // Cue's own question, put in the lead's chat (desk/hub/landing/copies.rs): answered here, nothing sent to the lead.
        } else if let Some(desk) = old {
            self.desk_old_copies_answered(desk, yes);
        // Clearing build files on a machine (desk/hub/landing/disk.rs): the same.
        } else if let Some(machine) = disk {
            self.desk_disk_answered(machine, yes);
        // Cue's push of main (desk/hub/landing/push_main.rs): pushed only on your yes, a held start sent either way.
        } else if let Some(push) = push {
            self.desk_push_answered(push, yes);
        }
    }
}
