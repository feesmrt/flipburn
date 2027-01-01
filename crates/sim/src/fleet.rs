//! The ships: what the physics needs to know about each of them. Which ship is flown is a
//! [`ShipId`], carried by [`crate::ship::Ship`]; its [`Spec`] is fixed data. Looks and places of
//! parts are in `mission::fleet`.
//!
//! Lengths in m in the body frame (nose +X, up +Z, starboard -Y).
//!
//! The feature `test-ship` adds a second ship, `Probe`, with other counts and sizes. It exists for
//! tests alone, so that no code comes to assume the Kestrel.

use crate::{
    C, Vec3,
    attitude::Limits,
    docking::{DOCK_ACCEL, DOCK_RATE_FULL, HATCH, HATCH_AXIS, Hatch},
    hull::{self, Hull},
    ship::TANK,
    solar::Array,
    vessel::{RCS_ACCEL, RCS_MANUAL},
};
use std::f64::consts::PI;

/// Which ship.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShipId {
    /// The small and agile one, about 30 m long.
    Swift,
    /// The all-rounder, about 100 m long.
    #[default]
    Kestrel,
    /// The research ship, about 120 m long.
    Heron,
    /// The freighter, about 180 m long.
    Albatross,
    /// Only for tests: 180 m, two arrays, another hatch.
    #[cfg(feature = "test-ship")]
    Probe,
}

impl ShipId {
    /// Every ship there is, from the smallest to the largest.
    pub const ALL: &'static [ShipId] = &[
        ShipId::Swift,
        ShipId::Kestrel,
        ShipId::Heron,
        ShipId::Albatross,
        #[cfg(feature = "test-ship")]
        ShipId::Probe,
    ];

    /// The word in saves.
    pub fn code(self) -> &'static str {
        match self {
            Self::Swift => "swift",
            Self::Kestrel => "kestrel",
            Self::Heron => "heron",
            Self::Albatross => "albatross",
            #[cfg(feature = "test-ship")]
            Self::Probe => "probe",
        }
    }

    /// The ship of that word.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.code() == code)
    }

    /// Its description.
    pub fn spec(self) -> &'static Spec {
        match self {
            Self::Swift => &SWIFT,
            Self::Kestrel => &KESTREL,
            Self::Heron => &HERON,
            Self::Albatross => &ALBATROSS,
            #[cfg(feature = "test-ship")]
            Self::Probe => &probe::SPEC,
        }
    }
}

/// The physical description of a ship.
#[derive(Debug)]
pub struct Spec {
    /// Mass without propellant, kg.
    pub dry_mass: f64,
    /// Propellant in a full tank, kg.
    pub tank: f64,
    /// Most cargo the hold takes, kg.
    pub hold: f64,
    /// Exhaust velocity of the drive, m/s.
    pub exhaust_velocity: f64,
    /// Least and largest thrust of the main engine that can be chosen, in g.
    pub thrust_g: (f64, f64),
    /// How fast it turns.
    pub limits: Limits,
    /// Acceleration by the thrusters in the autopilot, m/s².
    pub rcs_accel: f64,
    /// Acceleration by the thrusters by hand and at full force, m/s².
    pub rcs_manual: f64,
    /// Acceleration of the fine thrusters while docking, m/s².
    pub dock_accel: f64,
    /// Largest rotation rate right at a port by hand with full force, rad/s.
    pub dock_rate_full: f64,
    /// The airlock. Its axis is [`crate::docking::HATCH_AXIS`] on every ship.
    pub hatch: Hatch,
    /// What a rock can strike and a gun must not fire through, arrays folded.
    pub hull: &'static Hull,
    /// The solar arrays.
    pub arrays: &'static [Array],
}

static KESTREL: Spec = Spec {
    dry_mass: 500e3,
    tank: TANK,
    hold: 60e3,
    exhaust_velocity: 0.015 * C,
    thrust_g: (0.05, 5.0),
    limits: Limits { accel: 2.0 * PI / 180.0, rate: 10.0 * PI / 180.0 },
    rcs_accel: RCS_ACCEL,
    rcs_manual: RCS_MANUAL,
    dock_accel: DOCK_ACCEL,
    dock_rate_full: DOCK_RATE_FULL,
    hatch: HATCH,
    hull: &hull::KESTREL,
    arrays: &[
        Array { azimuth: 90.0, area: 233.0 },
        Array { azimuth: 210.0, area: 233.0 },
        Array { azimuth: 330.0, area: 233.0 },
    ],
};

const DEG: f64 = PI / 180.0;

// Hatch and arrays of the three ships below as `tools/fleet/*.json` measured them on the models;
// `mission/tests/fleet_models.rs` compares them.

static SWIFT: Spec = Spec {
    dry_mass: 40e3,
    tank: 14e3,
    hold: 5e3,
    exhaust_velocity: 0.015 * C,
    thrust_g: (0.05, 9.0),
    limits: Limits { accel: 8.0 * DEG, rate: 30.0 * DEG },
    rcs_accel: 0.1,
    rcs_manual: 1.0,
    dock_accel: 0.08,
    dock_rate_full: 8.0 * DEG,
    hatch: Hatch { position: Vec3::new(-2.1, -3.55, 0.0), axis: HATCH_AXIS },
    hull: &hull::SWIFT,
    arrays: &[Array { azimuth: 90.0, area: 23.68549 }, Array { azimuth: 270.0, area: 23.68549 }],
};

static HERON: Spec = Spec {
    dry_mass: 600e3,
    tank: 600e3,
    hold: 250e3,
    exhaust_velocity: 0.015 * C,
    thrust_g: (0.05, 0.6),
    limits: Limits { accel: 1.2 * DEG, rate: 6.0 * DEG },
    rcs_accel: 0.045,
    rcs_manual: 0.4,
    dock_accel: 0.045,
    dock_rate_full: 2.5 * DEG,
    hatch: Hatch { position: Vec3::new(15.0, -11.0, 0.0), axis: HATCH_AXIS },
    hull: &hull::HERON,
    arrays: &[Array { azimuth: 90.0, area: 513.82129 }, Array { azimuth: 270.0, area: 513.82129 }],
};

static ALBATROSS: Spec = Spec {
    dry_mass: 2500e3,
    tank: 900e3,
    hold: 1_500e3,
    exhaust_velocity: 0.015 * C,
    thrust_g: (0.05, 0.4),
    limits: Limits { accel: 0.7 * DEG, rate: 4.0 * DEG },
    rcs_accel: 0.04,
    rcs_manual: 0.3,
    dock_accel: 0.04,
    dock_rate_full: 2.0 * DEG,
    hatch: Hatch { position: Vec3::new(-5.8, -14.0, 0.0), axis: HATCH_AXIS },
    hull: &hull::ALBATROSS,
    arrays: &[
        Array { azimuth: 45.0, area: 382.04385 },
        Array { azimuth: 135.0, area: 382.04385 },
        Array { azimuth: 225.0, area: 382.04385 },
        Array { azimuth: 315.0, area: 382.04385 },
    ],
};

/// The test ship.
#[cfg(feature = "test-ship")]
mod probe {
    use super::*;
    use crate::hull::Slice;

    const SLICES: [Slice; 3] =
        [(-90.0, -60.0, [14.0; 8]), (-60.0, 60.0, [12.0; 8]), (60.0, 90.0, [7.0; 8])];
    static HULL: Hull = Hull::new(&SLICES, 92.0);

    pub(super) static SPEC: Spec = Spec {
        dry_mass: 1.5e6,
        tank: 600e3,
        hold: 100e3,
        exhaust_velocity: 0.015 * C,
        thrust_g: (0.02, 0.6),
        limits: Limits { accel: 0.8 * PI / 180.0, rate: 5.0 * PI / 180.0 },
        rcs_accel: 0.04,
        rcs_manual: 0.4,
        dock_accel: 0.04,
        dock_rate_full: 2.0 * PI / 180.0,
        hatch: Hatch { position: Vec3::new(10.0, -16.0, 1.0), axis: HATCH_AXIS },
        hull: &HULL,
        arrays: &[Array { azimuth: 90.0, area: 500.0 }, Array { azimuth: 270.0, area: 500.0 }],
    };
}
