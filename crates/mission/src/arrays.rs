//! The transforms of the nodes of the solar arrays in a ship's model, for a fold share and a turn
//! about each mast: the formula of `tools/ship/fold.py`, which writes `tools/ship/arrays.json`
//! to check this module against. The measures of each ship are its [`ArrayLayout`]s. All values are glTF node coordinates (+Y up) relative to the
//! parent node.

use crate::fleet::{ArrayLayout, design};
use sim::{Quat, ShipId, Vec3};
use std::f64::consts::FRAC_PI_2;

/// Part of the fold share in which the lids open.
pub const DOOR_SHARE: f64 = 0.15;

/// A moving node of one array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `Array{n}`: the box, turns about its mast.
    Root,
    /// The lid on the +Z side.
    DoorA,
    /// The lid on the -Z side.
    DoorB,
    /// The lattice mast.
    Mast,
    /// The end bar on the mast head.
    Bar,
    /// A pair of panels, 1 (root) to the last (tip).
    Panel(usize),
}

impl Part {
    /// Array (from 0) and part of the node called `name`, if it is one of the ship's.
    pub fn of(ship: ShipId, name: &str) -> Option<(usize, Self)> {
        let arrays = design(ship).arrays;
        let rest = name.strip_prefix("Array")?;
        let digit = rest.chars().next()?.to_digit(10)?;
        let array = usize::try_from(digit).ok()?.checked_sub(1)?;
        let layout = arrays.get(array)?;
        let part = match &rest[1..] {
            "" => Self::Root,
            "DoorA" => Self::DoorA,
            "DoorB" => Self::DoorB,
            "Mast" => Self::Mast,
            "Bar" => Self::Bar,
            panel => {
                let k: usize = panel.strip_prefix("Panel")?.parse().ok()?;
                Self::Panel((1..=layout.panels).contains(&k).then_some(k)?)
            }
        };
        Some((array, part))
    }
}

/// Placement of a node under its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Translation in m.
    pub at: Vec3,
    /// Rotation.
    pub turn: Quat,
    /// Scale.
    pub scale: Vec3,
}

fn about_x(angle: f64) -> Quat {
    Quat { w: (angle / 2.0).cos(), x: (angle / 2.0).sin(), y: 0.0, z: 0.0 }
}

/// Height of a panel pair above its lower hinge and pitch of the panels at the share `u` of the
/// mast.
fn pitch(layout: &ArrayLayout, u: f64) -> (f64, f64) {
    let rise = layout.height * u * layout.fold_out.to_radians().cos();
    (rise, rise + layout.gap)
}

/// What the fold share `share` means for an array with a sunk box (`tools/fleet/lift.py`): how
/// far the box has risen, m, the share left for the folding itself, and the turn, which a box
/// still in its recess does not have.
pub fn rise_out(layout: &ArrayLayout, share: f64, turn: f64) -> (f64, f64, f64) {
    if layout.lift_share <= 0.0 {
        return (0.0, share, turn);
    }
    let lift = layout.lift * (share / layout.lift_share).clamp(0.0, 1.0);
    let rest = ((share - layout.lift_share) / (1.0 - layout.lift_share)).clamp(0.0, 1.0);
    (lift, rest, if share < layout.lift_share { 0.0 } else { turn })
}

/// The placement of `part` of `array` (from 0) of the ship at the fold share `share` (0 stowed,
/// 1 out), turned by `turn` radians about the mast.
pub fn pose(ship: ShipId, array: usize, part: Part, share: f64, turn: f64) -> Pose {
    let layout = &design(ship).arrays[array];
    // A sunk box first rises out of its recess; only then the lids open and the mast runs out.
    let (lift, share, turn) = rise_out(layout, share, turn);
    let door = (share / DOOR_SHARE).clamp(0.0, 1.0);
    let u = ((share - DOOR_SHARE) / (1.0 - DOOR_SHARE)).clamp(0.0, 1.0);
    let fold = (u * layout.fold_out.to_radians().cos()).acos();
    let (rise, p) = pitch(layout, u);
    let mut pose = Pose {
        at: Vec3::ZERO,
        turn: Quat { w: 1.0, x: 0.0, y: 0.0, z: 0.0 },
        scale: Vec3::new(1.0, 1.0, 1.0),
    };
    let up = |y: f64| Vec3::new(0.0, y, 0.0);
    match part {
        Part::Root => {
            let a = ship.spec().arrays[array].azimuth.to_radians();
            let root = layout.root + lift;
            pose.at = Vec3::new(layout.station, root * a.sin(), -root * a.cos());
            let spin = Quat { w: (turn / 2.0).cos(), x: 0.0, y: (turn / 2.0).sin(), z: 0.0 };
            pose.turn = about_x(a - FRAC_PI_2) * spin;
        }
        Part::DoorA | Part::DoorB => {
            let side = if part == Part::DoorA { 1.0 } else { -1.0 };
            pose.at = Vec3::new(0.0, layout.door_y, side * layout.door_z);
            pose.turn = about_x(side * layout.door_open.to_radians() * door);
        }
        Part::Mast => {
            pose.at = up(layout.first_hinge);
            pose.scale = Vec3::new(1.0, p / pitch(layout, 1.0).1, 1.0);
        }
        Part::Bar => pose.at = up(layout.first_hinge + layout.panels as f64 * p),
        Part::Panel(k) => {
            pose.at = up(layout.first_hinge + (k - 1) as f64 * p + rise / 2.0);
            pose.turn = about_x(if k % 2 == 1 { fold } else { -fold });
        }
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_the_nodes() {
        assert_eq!(Part::of(ShipId::Kestrel, "Array1"), Some((0, Part::Root)));
        assert_eq!(Part::of(ShipId::Kestrel, "Array3Panel16"), Some((2, Part::Panel(16))));
        assert_eq!(Part::of(ShipId::Kestrel, "Array2DoorB"), Some((1, Part::DoorB)));
        for other in ["Array4", "Array1Panel17", "Array1Panel00", "Array", "hub", "Array1Wire"] {
            assert_eq!(Part::of(ShipId::Kestrel, other), None, "{other}");
        }
    }
}
