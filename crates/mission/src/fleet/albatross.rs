//! The parts of the Albatross as `tools/fleet/albatross.json` measured them on the model
//! (`tests/fleet_models.rs` compares them).

// The numbers are those of the JSON file, which rounds them.
#![allow(clippy::approx_constant)]

use crate::{
    defence::mounts::Mount,
    thrusters::{self, Thruster},
};
use sim::{ShipId, Vec3};

/// The control thrusters, in the order of [`thrusters::blocks`].
#[rustfmt::skip]
pub(super) const THRUSTERS: [Thruster; thrusters::COUNT] = [
    Thruster { pos: Vec3::new(69.0, 8.53478, 12.11274), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(69.0, 12.11274, 8.53478), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(69.0, 12.11274, 12.11274), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(72.22, 10.32376, 10.32376), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(69.0, -12.11274, 8.53478), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(69.0, -8.53478, 12.11274), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(69.0, -12.11274, 12.11274), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(72.22, -10.32376, 10.32376), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(69.0, -8.53478, -12.11274), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(69.0, -12.11274, -8.53478), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(69.0, -12.11274, -12.11274), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(72.22, -10.32376, -10.32376), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(69.0, 12.11274, -8.53478), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(69.0, 8.53478, -12.11274), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(69.0, 12.11274, -12.11274), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(72.22, 10.32376, -10.32376), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-54.5, 8.53478, 12.11274), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-54.5, 12.11274, 8.53478), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-54.5, 12.11274, 12.11274), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-57.72, 10.32376, 10.32376), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-54.5, -12.11274, 8.53478), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-54.5, -8.53478, 12.11274), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-54.5, -12.11274, 12.11274), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-57.72, -10.32376, 10.32376), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-54.5, -8.53478, -12.11274), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-54.5, -12.11274, -8.53478), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-54.5, -12.11274, -12.11274), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-57.72, -10.32376, -10.32376), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-54.5, 12.11274, -8.53478), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-54.5, 8.53478, -12.11274), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-54.5, 12.11274, -12.11274), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-57.72, 10.32376, -10.32376), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
];

/// The guns.
pub(super) const MOUNTS: [Mount; 6] = [
    Mount {
        ship: ShipId::Albatross,
        name: "dorsal",
        position: Vec3::new(78.6, 0.0, 10.30254),
        up: Vec3::new(0.0, 0.0, 1.0),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Albatross,
        name: "ventral",
        position: Vec3::new(64.0, 0.0, -9.92),
        up: Vec3::new(0.0, 0.0, -1.0),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Albatross,
        name: "starboard",
        position: Vec3::new(79.0, -9.04202, 0.0),
        up: Vec3::new(0.0, -1.0, 0.0),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Albatross,
        name: "port",
        position: Vec3::new(79.0, 9.04202, 0.0),
        up: Vec3::new(0.0, 1.0, 0.0),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Albatross,
        name: "dorsal aft",
        position: Vec3::new(-57.0, 0.0, 10.0),
        up: Vec3::new(0.0, 0.0, 1.0),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Albatross,
        name: "ventral aft",
        position: Vec3::new(-57.0, 0.0, -10.0),
        up: Vec3::new(0.0, 0.0, -1.0),
        forward_limit: None,
        scale: 1.0,
    },
];
