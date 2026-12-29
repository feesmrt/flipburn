//! Missionslogik und Kartenmathematik ohne Engine. `game` und `cli` sind nur
//! dünne Schichten darüber.

pub mod air;
pub mod blast;
pub mod burn;
pub mod control;
pub mod flight;
pub mod galaxy;
pub mod globe;
pub mod hud;
pub mod layout;
pub mod lens;
pub mod light;
pub mod look;
pub mod menu;
pub mod model;
pub mod noise;
pub mod orbit;
pub mod perf;
pub mod planner;
pub mod save;
pub mod scan;
pub mod scene;
pub mod screen;
pub mod settings;
pub mod sky;
pub mod sky_map;
pub mod texture;
pub mod thrusters;
pub mod trail;
pub mod view;
pub mod voyage;

pub use control::Focus;
pub use flight::{DESTINATIONS, Flight, FlightConfig, Phase, Warning, closest};
pub use orbit::orbit_points;
pub use planner::Planner;
pub use view::{MapView, circle_points, clip_segment};
pub use voyage::{Controls, Crash, Reading, Systems, Voyage};
