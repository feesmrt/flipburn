//! Where guns sit on a hull and what each of them can see. The numbers of the Kestrel are those of
//! `tools/pdc/mounts.json` (a test compares them), in the body frame of the ship: nose +X, up +Z,
//! starboard -Y, metres.

use crate::fleet::design;
use sim::{Quat, ShipId, Vec3, attitude::NOSE};

/// Height of the trunnion, about which the barrels rise, above the mounting surface, m.
pub const PIVOT_HEIGHT: f64 = 1.75;
/// From the trunnion to the muzzle, m.
pub const MUZZLE: f64 = 4.3;
/// Lowest and highest elevation of the barrels above the mounting surface, in degrees.
pub const ELEVATION: (f64, f64) = (-10.0, 85.0);
/// Room a line of fire keeps from the shapes of the hull, m: covers the spread and the turning of
/// the ship while a round is still close.
const MARGIN: f64 = 0.4;

/// One place for a gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mount {
    /// The ship it is on.
    pub ship: ShipId,
    /// Name as in `mounts.json`.
    pub name: &'static str,
    /// Middle of the base on the hull.
    pub position: Vec3,
    /// Unit normal of the mounting surface.
    pub up: Vec3,
    /// The gun only fires within this angle of the nose, degrees; `None`: wherever its elevation
    /// and the hull allow.
    pub forward_limit: Option<f64>,
    /// Size of the gun, 1 for those of the Kestrel: the model, the height of the trunnion and the
    /// length of the barrels scale with it.
    pub scale: f64,
}

/// The four guns of the Kestrel, in the order used everywhere.
pub const MOUNTS: [Mount; 4] = [
    Mount {
        ship: ShipId::Kestrel,
        forward_limit: None,
        scale: 1.0,
        name: "port",
        position: Vec3::new(20.9998, 9.8137, 0.0006),
        up: Vec3::new(-0.0124, 0.9991, 0.0405),
    },
    Mount {
        ship: ShipId::Kestrel,
        forward_limit: None,
        scale: 1.0,
        name: "starboard",
        position: Vec3::new(18.9959, -7.447, -0.0031),
        up: Vec3::new(-0.0565, -0.9975, -0.043),
    },
    Mount {
        ship: ShipId::Kestrel,
        forward_limit: None,
        scale: 1.0,
        name: "dorsal",
        position: Vec3::new(-23.996, 0.0, 10.5973),
        up: Vec3::new(0.034, 0.0, 0.9994),
    },
    Mount {
        ship: ShipId::Kestrel,
        forward_limit: None,
        scale: 1.0,
        name: "ventral",
        position: Vec3::new(21.0003, 0.0001, -5.8925),
        up: Vec3::new(0.0074, 0.0026, -1.0),
    },
];

impl Mount {
    fn normal(&self) -> Vec3 {
        self.up.normalize()
    }

    /// The yaw at which the gun rests, rad: along the hull, aft unless it only fires ahead.
    pub fn stow_yaw(&self) -> f64 {
        if self.forward_limit.is_some() { 0.0 } else { std::f64::consts::PI }
    }

    /// Where the yaw is zero: the nose of the ship, laid into the mounting surface.
    pub fn forward(&self) -> Vec3 {
        let up = self.normal();
        (NOSE - up * NOSE.dot(up)).normalize()
    }

    /// Attitude of the gun model in the body frame: its X axis along [`Mount::forward`], its Z
    /// axis along the normal. The game gives the node `Base` this rotation and [`Mount::position`].
    pub fn frame(&self) -> Quat {
        Quat::look_along(self.forward(), self.normal())
    }

    /// The point the barrels rise about.
    pub fn pivot(&self) -> Vec3 {
        self.position + self.normal() * (PIVOT_HEIGHT * self.scale)
    }

    /// From the trunnion to the muzzle, m.
    pub fn muzzle(&self) -> f64 {
        MUZZLE * self.scale
    }

    /// The direction (body frame) for a yaw about the normal and an elevation, in radians.
    pub fn direction(&self, yaw: f64, elevation: f64) -> Vec3 {
        let (up, forward) = (self.normal(), self.forward());
        let (sy, cy) = yaw.sin_cos();
        let (se, ce) = elevation.sin_cos();
        (forward * cy + up.cross(forward) * sy) * ce + up * se
    }

    /// Yaw and elevation in radians of a direction in the body frame.
    pub fn angles(&self, direction: Vec3) -> (f64, f64) {
        let (up, forward) = (self.normal(), self.forward());
        let d = direction.normalize();
        let flat = d - up * d.dot(up);
        (d.dot(up.cross(forward)).atan2(d.dot(forward)), d.dot(up).atan2(flat.length()))
    }

    /// Whether a gun here can fire in this direction (body frame, unit): within the elevation and
    /// without the own ship in the way.
    pub fn reaches(&self, direction: Vec3) -> bool {
        let elevation = direction.dot(self.normal()).clamp(-1.0, 1.0).asin().to_degrees();
        let pivot = self.pivot();
        let ahead = self
            .forward_limit
            .is_none_or(|limit| direction.dot(NOSE).clamp(-1.0, 1.0).acos().to_degrees() <= limit);
        let line = design(self.ship).line_of_fire;
        (ELEVATION.0..=ELEVATION.1).contains(&elevation)
            && ahead
            && self.ship.spec().hull.sweep(pivot, pivot + direction * line, MARGIN).is_none()
    }
}
