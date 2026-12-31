//! The parts of the Heron as `tools/fleet/heron.json` measured them on the model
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
    Thruster { pos: Vec3::new(20.0, 4.53963, 7.33977), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(20.0, 7.33977, 4.53963), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(20.0, 7.33977, 7.33977), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(22.52, 5.9397, 5.9397), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(20.0, -7.33977, 4.53963), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(20.0, -4.53963, 7.33977), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(20.0, -7.33977, 7.33977), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(22.52, -5.9397, 5.9397), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(20.0, -4.53963, -7.33977), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(20.0, -7.33977, -4.53963), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(20.0, -7.33977, -7.33977), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(22.52, -5.9397, -5.9397), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(20.0, 7.33977, -4.53963), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(20.0, 4.53963, -7.33977), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(20.0, 7.33977, -7.33977), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(22.52, 5.9397, -5.9397), exhaust: Vec3::new(1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-23.0, 5.24673, 8.04688), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-23.0, 8.04688, 5.24673), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-23.0, 8.04688, 8.04688), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-25.52, 6.6468, 6.6468), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-23.0, -8.04688, 5.24673), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-23.0, -5.24673, 8.04688), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-23.0, -8.04688, 8.04688), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-25.52, -6.6468, 6.6468), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-23.0, -5.24673, -8.04688), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-23.0, -8.04688, -5.24673), exhaust: Vec3::new(0.0, -0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-23.0, -8.04688, -8.04688), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-25.52, -6.6468, -6.6468), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
    Thruster { pos: Vec3::new(-23.0, 8.04688, -5.24673), exhaust: Vec3::new(0.0, 0.70711, 0.70711) },
    Thruster { pos: Vec3::new(-23.0, 5.24673, -8.04688), exhaust: Vec3::new(0.0, -0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-23.0, 8.04688, -8.04688), exhaust: Vec3::new(0.0, 0.70711, -0.70711) },
    Thruster { pos: Vec3::new(-25.52, 6.6468, -6.6468), exhaust: Vec3::new(-1.0, 0.0, 0.0) },
];

/// The guns.
pub(super) const MOUNTS: [Mount; 2] = [
    Mount {
        ship: ShipId::Heron,
        name: "upper",
        position: Vec3::new(-6.0, 4.25203, 7.36474),
        up: Vec3::new(0.0, 0.5, 0.86603),
        forward_limit: None,
        scale: 1.0,
    },
    Mount {
        ship: ShipId::Heron,
        name: "lower",
        position: Vec3::new(-6.0, -4.25203, -7.36474),
        up: Vec3::new(0.0, -0.5, -0.86603),
        forward_limit: None,
        scale: 1.0,
    },
];
