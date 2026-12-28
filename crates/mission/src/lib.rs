//! Missionslogik und Kartenmathematik ohne Engine. `game` und `cli` sind nur
//! dünne Schichten darüber.

pub mod control;
pub mod flight;
pub mod hud;
pub mod model;
pub mod orbit;
pub mod planner;
pub mod scene;
pub mod screen;
pub mod trail;
pub mod view;
pub mod voyage;

pub use control::Focus;
pub use flight::{DESTINATIONS, Flight, FlightConfig, Phase, Warning, closest};
pub use orbit::orbit_points;
pub use planner::Planner;
pub use view::{MapView, circle_points, clip_segment};
pub use voyage::{Controls, Voyage};
