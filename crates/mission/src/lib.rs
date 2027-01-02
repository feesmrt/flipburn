//! The logic of the missions and the maths of the map and the 3D view, without any engine. `game`
//! and `cli` are thin layers on top of it, so everything here can be tested without Bevy.
//!
//! [`voyage`] is the flying game itself: a [`Flight`] from [`flight`] or a ship steered by hand,
//! its crash and its readings; [`power`] runs its solar arrays and battery, [`arrays`] places
//! their nodes; [`defence`] holds off loose rock; [`leg`] flies on from there; [`docking`] holds the rules for the way into a port. After the prologue
//! [`trade`] keeps money, goods and programs, and [`story`] tells what happened. [`map`],
//! [`scene`], [`layout`] and [`hud`] turn that into things to draw; [`menu`], [`help`],
//! [`settings`] and [`save`] are what surrounds it. [`sound`] tells what is to be heard of the
//! voyage.
//!
//! Quantities are SI and `f64` unless stated otherwise. Positions come from `sim` and are
//! heliocentric in the ecliptic frame J2000 ("ecliptic frame": x towards the vernal equinox, z
//! towards the ecliptic north pole). Body frames, the frame of the 3D scene and screen coordinates
//! are explained in the modules that use them.

#![warn(missing_docs)]

pub mod air;
mod around;
pub mod array_control;
pub mod arrays;
pub mod autopilot;
pub mod belt;
pub mod blast;
pub mod burn;
pub mod captain;
pub mod control;
pub mod defence;
pub mod destination;
pub mod docking;
pub mod fleet;
pub mod flight;
pub mod galaxy;
pub mod globe;
pub mod help;
pub mod hud;
pub mod layout;
pub mod leg;
pub mod lens;
pub mod light;
pub mod look;
pub mod map;
pub mod menu;
pub mod mining;
pub mod model;
pub mod modes;
pub mod noise;
pub mod orbit;
pub mod perf;
pub mod picker;
pub mod planner;
pub mod power;
pub mod preview;
pub mod rock;
pub mod save;
pub mod saving;
pub mod scan;
pub mod scene;
pub mod screen;
pub mod settings;
pub mod shipyard;
pub mod sky;
pub mod sky_map;
pub mod sound;
pub mod space;
pub mod station;
pub mod story;
pub mod texture;
pub mod thrusters;
pub mod trade;
pub mod traffic;
pub mod trail;
pub mod voyage;
pub mod warp;

pub use control::Focus;
pub use destination::{DESTINATIONS, Destination};
pub use flight::{Flight, FlightConfig, Phase, Warning, closest};
pub use planner::Planner;
pub use voyage::{Controls, Crash, Reading, Stage, Systems, Voyage};
