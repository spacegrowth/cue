//! The network as a test says it is (reach.rs): nothing is ever sent. Every place is up until told otherwise, as a real
//! one that can't be looked at is (`Reach::Unknown`), so what an agent says of its own failure stands.

use crate::reach::{Net, Reach};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct FakeNet {
    places: Mutex<HashMap<String, Reach>>,
    here: Mutex<String>,
    looks: Mutex<Vec<(String, String)>>,
}

impl FakeNet {
    /// What a look from `machine` ("": this Mac) finds from now on.
    pub fn is(&self, machine: &str, reach: Reach) {
        crate::locking::lock(&self.places, "fake net").insert(machine.into(), reach);
    }

    /// This Mac on another network: its address there.
    pub fn moves_to(&self, address: &str) {
        *crate::locking::lock(&self.here, "fake net here") = address.into();
    }

    /// Each look, in order: (machine, agent).
    pub fn looks(&self) -> Vec<(String, String)> {
        crate::locking::lock(&self.looks, "fake net looks").clone()
    }
}

impl Net for FakeNet {
    fn look(&self, machine: &str, who: &str) -> Reach {
        crate::locking::lock(&self.looks, "fake net looks").push((machine.into(), who.into()));
        crate::locking::lock(&self.places, "fake net").get(machine).copied().unwrap_or(Reach::Unknown)
    }

    fn here(&self) -> String {
        crate::locking::lock(&self.here, "fake net here").clone()
    }
}
