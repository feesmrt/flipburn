//! Engine-unabhängige Physik. Alle Größen in SI-Einheiten und `f64`.
//!
//! Koordinatensystem: heliozentrisch, Ekliptik J2000. Zeit: Sekunden seit
//! J2000 (2000-01-01 12:00). Der Unterschied zwischen UTC und TDB (~1 min)
//! wird ignoriert.

pub mod aim;
pub mod attitude;
pub mod autopilot;
pub mod clock;
pub mod ephemeris;
pub mod impact;
pub mod integrator;
pub mod rotation;
pub mod ship;
pub mod station;
pub mod time;
pub mod track;
pub mod vec3;
pub mod vessel;

pub use aim::{Aim, Assist};
pub use attitude::Quat;
pub use clock::{ClockSnapshot, SimClock};
pub use ephemeris::Body;
pub use impact::Impact;
pub use integrator::State;
pub use station::Station;
pub use track::Track;
pub use vec3::Vec3;
pub use vessel::{Helm, Insertion, ManualInput, Mode, Pilot, Vessel, VesselSnapshot};

/// Astronomische Einheit in m.
pub const AU: f64 = 1.495_978_707e11;
/// Standardfallbeschleunigung in m/s².
pub const G0: f64 = 9.806_65;
/// Lichtgeschwindigkeit in m/s.
pub const C: f64 = 299_792_458.0;
