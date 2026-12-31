//! The parts of the Swift as `tools/fleet/swift.json` measured them on the model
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
    Thruster { pos: Vec3::new(9.6, 0.6925, 1.81525), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(9.6, 2.12369, 0.38407), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(9.6, 2.12369, 1.81525), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(10.888, 1.40809, 1.09966), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(9.6, -2.12369, 0.38407), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(9.6, -0.6925, 1.81525), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(9.6, -2.12369, 1.81525), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(10.888, -1.40809, 1.09966), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(9.6, -0.6925, -2.25161), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(9.6, -2.12369, -0.82043), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(9.6, -2.12369, -2.25161), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(10.888, -1.40809, -1.53602), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(9.6, 2.12369, -0.82043), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(9.6, 0.6925, -2.25161), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(9.6, 2.12369, -2.25161), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(10.888, 1.40809, -1.53602), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-7.4, 1.85787, 2.70408), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-7.4, 3.28906, 1.27289), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-7.4, 3.28906, 2.70408), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-8.688, 2.57347, 1.98849), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-7.4, -3.28906, 1.27289), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-7.4, -1.85787, 2.70408), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-7.4, -3.28906, 2.70408), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-8.688, -2.57347, 1.98849), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-7.4, -1.85787, -2.70408), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-7.4, -3.28906, -1.27289), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-7.4, -3.28906, -2.70408), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-8.688, -2.57347, -1.98849), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-7.4, 3.28906, -1.27289), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-7.4, 1.85787, -2.70408), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-7.4, 3.28906, -2.70408), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-8.688, 2.57347, -1.98849), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
];

/// The guns.
pub(super) const MOUNTS: [Mount; 2] = [
    Mount {
        ship: ShipId::Swift,
        name: "port",
        position: Vec3::new(6.3, 2.82888, 1.63325),
        up: Vec3::new(0.0, 0.86603, 0.5),
        forward_limit: Some(90.0),
        scale: 0.52,
    },
    Mount {
        ship: ShipId::Swift,
        name: "starboard",
        position: Vec3::new(6.3, -2.82157, -1.62903),
        up: Vec3::new(0.0, -0.86603, -0.5),
        forward_limit: Some(90.0),
        scale: 0.52,
    },
];
