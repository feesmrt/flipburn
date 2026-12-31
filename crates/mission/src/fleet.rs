//! The ships as the game needs them: names, model, places of nozzles, guns and arrays, camera
//! distances and sizes. What the physics needs is in [`sim::fleet`]; both are reached through the
//! same [`ShipId`].
//!
//! Lengths in m in the body frame (nose +X, up +Z, starboard -Y).

use crate::{
    defence::mounts::{self, Mount},
    thrusters::{self, Thruster},
};
use lang::Text;
use sim::{ShipId, Vec3};

mod albatross;
mod heron;
mod swift;

/// The mouth of one main engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nozzle {
    /// Middle of the mouth.
    pub mouth: Vec3,
    /// Outer radius of its rim.
    pub radius: f64,
}

/// The mouth radius of the Kestrel. Plume and engine light are drawn for it and scaled with it.
pub const NOZZLE_RADIUS: f64 = 7.5;

/// Where the parts of one solar array are and how it folds. Its azimuth and area are in
/// [`sim::fleet::Spec::arrays`], in the same order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrayLayout {
    /// Station of the mast along the ship.
    pub station: f64,
    /// Distance of the root node from the ship's axis.
    pub root: f64,
    /// Pairs of panels.
    pub panels: usize,
    /// Height of a panel along the blanket.
    pub height: f64,
    /// Gap between two panels.
    pub gap: f64,
    /// Angle left to the mast when out, degrees.
    pub fold_out: f64,
    /// First hinge above the underside of the box.
    pub first_hinge: f64,
    /// Hinge line of the lids above the underside of the box.
    pub door_y: f64,
    /// Distance of the hinge lines of the lids from the mast.
    pub door_z: f64,
    /// Opening of the lids, degrees.
    pub door_open: f64,
    /// How far a box sunk into the hull first rises out of its recess, m.
    pub lift: f64,
    /// The share of the folding the rising takes; below it the array cannot turn.
    pub lift_share: f64,
}

/// The electricity of one ship (see [`crate::power`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    /// What the ship uses, W.
    pub load: f64,
    /// What reactor or station charge the battery with, W.
    pub charge: f64,
    /// A full battery, J.
    pub capacity: f64,
}

/// Where the cameras are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cameras {
    /// Closest the outside camera comes to the middle of the ship.
    pub min_distance: f64,
    /// Distance at the start.
    pub start_distance: f64,
    /// Distance at the start of the docking view.
    pub dock_distance: f64,
    /// Seat of the pilot.
    pub cockpit: Vec3,
}

/// Looks and places of one ship.
#[derive(Debug)]
pub struct Design {
    /// Its name.
    pub name: Text,
    /// One sentence about it, for the choice of ship.
    pub sentence: Text,
    /// Model file in `assets`. Its arrays are the nodes `Array1`, `Array2`, ...
    pub model: &'static str,
    /// x of the tip of the nose.
    pub nose_x: f64,
    /// x of the stern.
    pub tail_x: f64,
    /// Half thickness of the hull: how high a wreck lies on the ground.
    pub half_width: f64,
    /// No corner of the ship, arrays open, lies further from the origin.
    pub radius: f64,
    /// Size of the explosion, 1 for the Kestrel.
    pub blast_size: f64,
    /// Cameras.
    pub cameras: Cameras,
    /// Nozzles of the control thrusters.
    pub thrusters: &'static [Thruster],
    /// Size of their puffs, 1 for the Kestrel.
    pub puff_size: f64,
    /// Main engines.
    pub nozzles: &'static [Nozzle],
    /// Guns, in the order used everywhere.
    pub mounts: &'static [Mount],
    /// A line of fire is followed this far; beyond it there is no ship.
    pub line_of_fire: f64,
    /// Solar arrays.
    pub arrays: &'static [ArrayLayout],
    /// Rocks of a swarm that are on their way aim this far at most fore or aft of the middle.
    pub swarm_aim: f64,
    /// Electricity on board.
    pub battery: Battery,
    /// Rounds on board.
    pub ammunition: u32,
    /// A strike takes this many times less of the hull than it takes of the Kestrel's.
    pub toughness: f64,
    /// The model of a ring that the station puts on its port for this ship's smaller hatch.
    pub adapter: Option<&'static str>,
}

const KESTREL_ARRAY: ArrayLayout = ArrayLayout {
    station: 1.0,
    root: 5.15,
    panels: 16,
    height: 1.9,
    gap: 0.09,
    fold_out: 16.0,
    first_hinge: 0.23,
    door_y: 1.96,
    door_z: 1.19,
    door_open: 110.0,
    lift: 0.0,
    lift_share: 0.0,
};

static KESTREL: Design = Design {
    name: Text::new("Kestrel", "Kestrel"),
    sentence: Text::new(
        "Der Alleskönner: genug Reichweite, genug Wendigkeit, vier Geschütze.",
        "The all-rounder: range enough, agile enough, four guns.",
    ),
    model: "kestrel.glb",
    nose_x: crate::model::NOSE_X,
    tail_x: crate::model::TAIL_X,
    half_width: 18.0,
    radius: crate::scene::SHIP_RADIUS,
    blast_size: 1.0,
    cameras: Cameras {
        min_distance: crate::scene::MIN_DISTANCE,
        start_distance: 300.0,
        dock_distance: 150.0,
        cockpit: Vec3::new(40.0, 0.0, 3.0),
    },
    thrusters: &thrusters::THRUSTERS,
    puff_size: 1.0,
    nozzles: &[Nozzle { mouth: Vec3::new(crate::model::TAIL_X, 0.0, 0.0), radius: NOZZLE_RADIUS }],
    mounts: &mounts::MOUNTS,
    line_of_fire: 90.0,
    arrays: &[KESTREL_ARRAY; 3],
    swarm_aim: 40.0,
    battery: Battery {
        load: crate::power::LOAD,
        charge: crate::power::CHARGE,
        capacity: crate::power::CAPACITY,
    },
    ammunition: crate::defence::AMMUNITION,
    toughness: 1.0,
    adapter: None,
};

/// The mouth of a main engine at `x`, `y`, `z`.
const fn nozzle(x: f64, y: f64, z: f64, radius: f64) -> Nozzle {
    Nozzle { mouth: Vec3::new(x, y, z), radius }
}

/// An array of one of the three other ships: all share the kit of the Kestrel.
#[allow(clippy::too_many_arguments)]
const fn layout(
    station: f64,
    root: f64,
    panels: usize,
    height: f64,
    door_y: f64,
    door_z: f64,
    lift: f64,
    lift_share: f64,
) -> ArrayLayout {
    ArrayLayout { station, root, panels, height, door_y, door_z, lift, lift_share, ..KESTREL_ARRAY }
}

static SWIFT: Design = Design {
    name: Text::new("Swift", "Swift"),
    sentence: Text::new(
        "Klein und flink, mit kurzer Reichweite: die Geschütze wirken nur nach vorn.",
        "Small and nimble with a short range: the guns only fire ahead.",
    ),
    model: "swift.glb",
    nose_x: 15.0,
    tail_x: -15.0,
    half_width: 3.48747,
    radius: 17.0,
    blast_size: 0.35,
    cameras: Cameras {
        min_distance: 22.0,
        start_distance: 90.0,
        dock_distance: 50.0,
        cockpit: Vec3::new(8.0, 0.0, 1.5),
    },
    thrusters: &swift::THRUSTERS,
    puff_size: 0.46,
    nozzles: &[nozzle(-15.0, -1.62, 0.0, 1.35), nozzle(-15.0, 1.62, 0.0, 1.35)],
    mounts: &swift::MOUNTS,
    line_of_fire: 25.0,
    arrays: &[layout(-4.4, 1.95, 8, 1.1, 1.26, 0.79, 1.4, 0.2); 2],
    swarm_aim: 10.0,
    battery: Battery { load: 6e3, charge: 40e3, capacity: 25.0 * 3.6e6 },
    ammunition: 3000,
    toughness: 0.75,
    adapter: Some("dock_adapter.glb"),
};

static HERON: Design = Design {
    name: Text::new("Heron", "Heron"),
    sentence: Text::new(
        "Das Forschungsschiff: fliegt am weitesten, dreht sich gemächlich.",
        "The research ship: it flies furthest and turns at leisure.",
    ),
    model: "heron.glb",
    nose_x: 72.30408,
    tail_x: -50.0,
    half_width: 15.9,
    radius: 74.0,
    blast_size: 1.25,
    cameras: Cameras {
        min_distance: 85.0,
        start_distance: 370.0,
        dock_distance: 190.0,
        cockpit: Vec3::new(45.0, 0.0, 3.0),
    },
    thrusters: &heron::THRUSTERS,
    puff_size: 0.9,
    nozzles: &[nozzle(-50.0, 0.0, 0.0, 5.8)],
    mounts: &heron::MOUNTS,
    line_of_fire: 85.0,
    arrays: &[layout(-14.5, 5.85, 24, 2.4, 2.7, 1.44, 0.0, 0.0); 2],
    swarm_aim: 40.0,
    battery: Battery { load: 45e3, charge: 300e3, capacity: 300.0 * 3.6e6 },
    ammunition: 3000,
    toughness: 1.1,
    adapter: None,
};

static ALBATROSS: Design = Design {
    name: Text::new("Albatross", "Albatross"),
    sentence: Text::new(
        "Der Frachter: groß, zäh und träge, mit sechs Geschützen.",
        "The freighter: big, tough and sluggish, with six guns.",
    ),
    model: "albatross.glb",
    nose_x: 89.93,
    tail_x: -90.0,
    half_width: 16.9,
    radius: 93.0,
    blast_size: 1.8,
    cameras: Cameras {
        min_distance: 100.0,
        start_distance: 480.0,
        dock_distance: 270.0,
        cockpit: Vec3::new(75.0, 0.0, 10.0),
    },
    thrusters: &albatross::THRUSTERS,
    puff_size: 1.15,
    nozzles: &[
        nozzle(-90.0, -6.3, -6.3, 5.1),
        nozzle(-90.0, -6.3, 6.3, 5.1),
        nozzle(-90.0, 6.3, -6.3, 5.1),
        nozzle(-90.0, 6.3, 6.3, 5.1),
    ],
    mounts: &albatross::MOUNTS,
    line_of_fire: 175.0,
    arrays: &[layout(-5.8, 10.5, 20, 2.4, 2.34, 1.44, 0.0, 0.0); 4],
    swarm_aim: 70.0,
    battery: Battery { load: 60e3, charge: 400e3, capacity: 240.0 * 3.6e6 },
    ammunition: 9000,
    toughness: 1.8,
    adapter: None,
};

/// The design of a ship.
pub fn design(ship: ShipId) -> &'static Design {
    match ship {
        ShipId::Swift => &SWIFT,
        ShipId::Kestrel => &KESTREL,
        ShipId::Heron => &HERON,
        ShipId::Albatross => &ALBATROSS,
        #[cfg(feature = "test-ship")]
        ShipId::Probe => &probe::DESIGN,
    }
}

/// The test ship: other counts and places, no model of its own.
#[cfg(feature = "test-ship")]
mod probe {
    use super::*;

    const fn mount(
        name: &'static str,
        position: Vec3,
        up: Vec3,
        forward_limit: Option<f64>,
    ) -> Mount {
        Mount { ship: ShipId::Probe, name, position, up, forward_limit, scale: 1.0 }
    }

    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const DOWN: Vec3 = Vec3::new(0.0, 0.0, -1.0);
    const MOUNTS: [Mount; 6] = [
        mount("port", Vec3::new(30.0, 12.05, 0.0), Y, None),
        mount("starboard", Vec3::new(-30.0, -12.05, 0.0), Vec3::new(0.0, -1.0, 0.0), None),
        mount("dorsal", Vec3::new(40.0, 0.0, 12.05), Vec3::Z, Some(100.0)),
        mount("dorsal aft", Vec3::new(-40.0, 0.0, 12.05), Vec3::Z, None),
        mount("ventral", Vec3::new(40.0, 0.0, -12.05), DOWN, None),
        mount("ventral aft", Vec3::new(-40.0, 0.0, -12.05), DOWN, None),
    ];

    const ARRAY: ArrayLayout = ArrayLayout {
        station: -10.0,
        root: 13.0,
        panels: 24,
        height: 2.4,
        gap: 0.1,
        fold_out: 16.0,
        first_hinge: 0.4,
        door_y: 2.5,
        door_z: 1.5,
        door_open: 110.0,
        lift: 0.0,
        lift_share: 0.0,
    };

    const THRUSTERS: [Thruster; thrusters::COUNT] = thrusters::blocks(70.0, 16.0, 1.5);

    pub(super) static DESIGN: Design = Design {
        name: Text::new("Sonde", "Probe"),
        sentence: Text::new("Nur für Tests.", "For tests alone."),
        model: "kestrel.glb",
        nose_x: 90.0,
        tail_x: -90.0,
        half_width: 26.0,
        radius: 105.0,
        blast_size: 1.8,
        cameras: Cameras {
            min_distance: 110.0,
            start_distance: 500.0,
            dock_distance: 270.0,
            cockpit: Vec3::new(75.0, 0.0, 4.0),
        },
        thrusters: &THRUSTERS,
        puff_size: 1.5,
        nozzles: &[
            nozzle(-90.0, 6.0, 6.0, 4.0),
            nozzle(-90.0, -6.0, 6.0, 4.0),
            nozzle(-90.0, 6.0, -6.0, 4.0),
            nozzle(-90.0, -6.0, -6.0, 4.0),
        ],
        mounts: &MOUNTS,
        line_of_fire: 200.0,
        arrays: &[ARRAY; 2],
        swarm_aim: 70.0,
        battery: Battery {
            load: crate::power::LOAD,
            charge: crate::power::CHARGE,
            capacity: crate::power::CAPACITY,
        },
        ammunition: crate::defence::AMMUNITION,
        toughness: 1.0,
        adapter: None,
    };
}
