//! Engine-independent physics of the flight through the solar system: where the
//! planets are, how a ship with a strong continuous drive moves, turns and
//! plans its way, and what it hits. All quantities are SI and `f64`.
//!
//! Coordinates are heliocentric in the ecliptic of J2000: the Sun rests at the
//! origin, +Z points to the north of the ecliptic, +X to the vernal equinox.
//! Time is in seconds since J2000 (2000-01-01 12:00). The difference between
//! UTC and TDB (about 1 min) is ignored.
//!
//! [`ephemeris`] gives the bodies and their gravity, [`rotation`] how they are
//! turned, [`shape`] how the large asteroids are formed. [`integrator`] advances a state, [`autopilot`] plans a flight that
//! accelerates, flips and brakes, [`track`] keeps the planned path. [`vessel`]
//! flies the ship in fixed control steps with the help of [`attitude`], [`aim`]
//! and [`ship`], [`preview`] looks ahead without flying, [`fleet`] describes
//! the ships, [`solar`] is the light on its arrays, and [`impact`] finds where
//! it strikes a body. [`debris`] is loose rock close to the ship and the rounds
//! fired at it, [`hull`] the shapes of a ship they can strike. [`station`] is a
//! space station on its orbit and [`docking`] the way to its ports, contact and
//! the docked state. [`clock`] counts simulation time in whole ticks. The
//! result of a flight depends on the simulation time only, never on frame rate
//! or time warp.
//!
//! Left out are relativity, atmospheric drag, landing, the flattening of the
//! planets and the mutual motion of anything but the ship: planets move on
//! prescribed paths.

#![warn(missing_docs)]

pub mod aim;
pub mod attitude;
pub mod autopilot;
pub mod clock;
pub mod debris;
pub mod docking;
pub mod ephemeris;
pub mod fleet;
pub mod hull;
pub mod impact;
pub mod integrator;
pub mod mining;
pub mod preview;
pub mod rotation;
pub mod shape;
pub mod ship;
pub mod solar;
pub mod station;
pub mod time;
pub mod track;
pub mod vec3;
pub mod vessel;

pub use aim::{Aim, Anchor, Assist, Beside, Choice, Local, Near, Path, Spot};
pub use attitude::Quat;
pub use clock::{ClockSnapshot, SimClock};
pub use docking::Docking;
pub use ephemeris::Body;
pub use fleet::ShipId;
pub use impact::{Impact, Obstacle};
pub use integrator::State;
pub use station::Station;
pub use track::Track;
pub use vec3::Vec3;
pub use vessel::{Helm, Insertion, Keeping, ManualInput, Mode, Pilot, Vessel, VesselSnapshot};

/// Astronomical unit in m.
pub const AU: f64 = 1.495_978_707e11;
/// Standard gravity in m/s², the unit "g" of thrust settings.
pub const G0: f64 = 9.806_65;
/// Speed of light in m/s.
pub const C: f64 = 299_792_458.0;
