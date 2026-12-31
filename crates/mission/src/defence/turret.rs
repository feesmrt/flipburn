//! One gun as it moves: where it looks, how its barrels spin and when it last fired.

use super::mounts::{ELEVATION, Mount};
use sim::debris::TICK;
use std::f64::consts::{PI, TAU};

/// How fast a gun turns and raises, in rad/s (120°/s).
pub const TRAVERSE: f64 = 2.0 * PI / 3.0;
/// Turns of the barrels at full speed, rad/s.
const SPIN: f64 = 6.0 * TAU;
/// Time to spin up and to run down, s.
const SPIN_UP: f64 = 0.2;
const SPIN_DOWN: f64 = 1.0;

/// The state of one gun. Yaw and elevation are those of [`Mount::direction`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turret {
    /// About the normal of the mounting surface, rad; the node `Turret` of the model.
    pub yaw: f64,
    /// Above the mounting surface, rad; the node `Cradle`.
    pub elevation: f64,
    /// Speed of the barrels, 0 to 1.
    pub spin: f64,
    /// Angle of the barrels about their axis, rad; the node `Barrels`.
    pub barrels: f64,
    /// Yaw and elevation it is turning to; `None` while stowed.
    pub wanted: Option<(f64, f64)>,
    /// Id of the rock it is assigned to.
    pub target: Option<u32>,
    /// It fired a round in the last tick: a muzzle flash.
    pub flash: bool,
    /// Yaw at which it rests ([`Mount::stow_yaw`]), rad.
    pub stow: f64,
    /// Rounds due and not yet fired.
    pub(crate) load: f64,
}

/// Along the hull, pointing aft.
const STOWED: (f64, f64) = (PI, 0.0);

impl Turret {
    /// A gun resting on `mount`.
    pub(crate) fn resting_on(mount: &Mount) -> Self {
        let yaw = mount.stow_yaw();
        Self { yaw, stow: yaw, ..Self::default() }
    }
}

impl Default for Turret {
    fn default() -> Self {
        Self {
            yaw: STOWED.0,
            elevation: STOWED.1,
            spin: 0.0,
            barrels: 0.0,
            wanted: None,
            target: None,
            flash: false,
            stow: STOWED.0,
            load: 0.5,
        }
    }
}

impl Turret {
    /// Where it looks, in the body frame.
    pub fn direction(&self, mount: &Mount) -> sim::Vec3 {
        mount.direction(self.yaw, self.elevation)
    }

    /// One tick of turning towards [`Turret::wanted`] (stowed without it) and of the barrels.
    /// Returns whether it now looks where it wants to.
    pub(crate) fn turn(&mut self, firing: bool) -> bool {
        let (yaw, elevation) = self.wanted.unwrap_or((self.stow, STOWED.1));
        let elevation = elevation.clamp(ELEVATION.0.to_radians(), ELEVATION.1.to_radians());
        let most = TRAVERSE * TICK;
        // The shorter way round.
        let by = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw = if by.abs() <= most { yaw } else { self.yaw + most.copysign(by) };
        self.yaw = (self.yaw + PI).rem_euclid(TAU) - PI;
        let up = elevation - self.elevation;
        self.elevation =
            if up.abs() <= most { elevation } else { self.elevation + most.copysign(up) };
        self.spin = if firing {
            (self.spin + TICK / SPIN_UP).min(1.0)
        } else {
            (self.spin - TICK / SPIN_DOWN).max(0.0)
        };
        self.barrels = (self.barrels + self.spin * SPIN * TICK).rem_euclid(TAU);
        by.abs() <= most && up.abs() <= most
    }

    /// Nothing moves and it is stowed.
    pub(crate) fn resting(&self) -> bool {
        self.wanted.is_none() && self.spin == 0.0 && {
            let mut stowed = *self;
            stowed.turn(false) && stowed.yaw == self.yaw && stowed.elevation == self.elevation
        }
    }
}
