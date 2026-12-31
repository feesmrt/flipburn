//! Control thrusters (RCS): where they sit, which of them fire and what their puffs look like.
//!
//! All positions and directions are in the body frame of `sim` (nose +X, up +Z, starboard -Y), with
//! the centre of mass at the origin. For the scene and the model [`crate::scene::to_scene`]
//! applies.

use sim::{ShipId, Vec3, attitude::Limits};
use std::f64::consts::SQRT_2;

/// One nozzle of the control thrusters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thruster {
    /// Nozzle mouth in m.
    pub pos: Vec3,
    /// Direction of the jet, a unit vector; the force acts the opposite way.
    pub exhaust: Vec3,
}

/// Number of nozzles of the Kestrel: eight blocks of four.
pub const COUNT: usize = 32;

/// sin and cos of 45°.
const D: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Position of the blocks and their nozzle mouths in m, as in `tools/ship/thrusters.py`.
/// `kestrel_glb.rs` checks them on the model.
const STATION: f64 = 36.0;
const RADIUS: f64 = 10.0;
/// Distance of the mouth from the middle of the block: sideways, outwards, lengthwise.
const SIDE: f64 = 2.2;
const OUT: f64 = 2.2;
const END: f64 = 2.8;

/// The four nozzles of a block in the direction e = (0, `c`, `s`) from the axis: tangential in both
/// directions of rotation, radially outwards, lengthwise towards the end. `end` is 1 at the bow and
/// -1 at the stern. The block is `radius` from the axis, `station` fore or aft of the middle and
/// `scale` times the usual size.
const fn block(end: f64, c: f64, s: f64, station: f64, radius: f64, scale: f64) -> [Thruster; 4] {
    // Position and direction from the components along the axis, along e and across it.
    const fn at(x: f64, e: f64, q: f64, c: f64, s: f64) -> Vec3 {
        Vec3::new(x, e * c - q * s, e * s + q * c)
    }
    let x = end * station;
    let (side, out, along) = (SIDE * scale, OUT * scale, END * scale);
    [
        Thruster { pos: at(x, radius, side, c, s), exhaust: at(0.0, 0.0, 1.0, c, s) },
        Thruster { pos: at(x, radius, -side, c, s), exhaust: at(0.0, 0.0, -1.0, c, s) },
        Thruster { pos: at(x, radius + out, 0.0, c, s), exhaust: at(0.0, 1.0, 0.0, c, s) },
        Thruster { pos: at(x + end * along, radius, 0.0, c, s), exhaust: at(end, 0.0, 0.0, c, s) },
    ]
}

/// Four blocks each at bow and stern at 45, 135, 225 and 315°.
pub const fn blocks(station: f64, radius: f64, scale: f64) -> [Thruster; COUNT] {
    let angles = [(D, D), (-D, D), (-D, -D), (D, -D)];
    let none = Thruster { pos: Vec3::ZERO, exhaust: Vec3::ZERO };
    let mut all = [none; COUNT];
    let mut i = 0;
    while i < COUNT {
        let (c, s) = angles[i / 4 % 4];
        let end = if i < COUNT / 2 { 1.0 } else { -1.0 };
        all[i] = block(end, c, s, station, radius, scale)[i % 4];
        i += 1;
    }
    all
}

/// The nozzles of the Kestrel.
pub const THRUSTERS: [Thruster; COUNT] = blocks(STATION, RADIUS, 1.0);

/// Nozzles with a larger lengthwise share only push forwards and backwards, the others sideways.
const AXIAL: f64 = 0.9;
/// Weaker nozzles stay off, otherwise they flicker at every tiny correction of the autopilot.
pub const DEAD_ZONE: f64 = 0.02;

/// Strength of each nozzle of the ship, 0 to 1, for the acceleration `rcs` (m/s²) and the angular
/// acceleration `turn` (rad/s²), both in the body frame. They are at full strength at the ship's
/// acceleration by hand and `limits.accel` per axis.
///
/// Sideways thrust and pitch/yaw are combined into one direction per end, so two nozzles of one end
/// never fire against each other. For sideways thrust the end with the longer lever is throttled,
/// so that no torque remains.
pub fn levels(ship: ShipId, rcs: Vec3, turn: Vec3, limits: Limits) -> Vec<f64> {
    let share = |x: f64, full: f64| if x.is_finite() { (x / full).clamp(-1.0, 1.0) } else { 0.0 };
    let part = |v: Vec3, full| Vec3::new(share(v.x, full), share(v.y, full), share(v.z, full));
    let (push, spin) = (part(rcs, ship.spec().rcs_manual), part(turn, limits.accel));
    let thrusters = crate::fleet::design(ship).thrusters;
    let lever = thrusters.iter().map(|t| t.pos.x.abs()).fold(f64::INFINITY, f64::min);
    let level = |t: &Thruster| {
        let force = -t.exhaust;
        let level = if force.x.abs() > AXIAL {
            force.x.signum() * push.x
        } else {
            // Sideways force that this end has to deliver: at the bow +Y turns about +Z and +Z
            // about -Y, at the stern the other way round.
            let (side, weight) = (t.pos.x.signum(), lever / t.pos.x.abs());
            let want =
                Vec3::new(0.0, push.y * weight + side * spin.z, push.z * weight - side * spin.y);
            // Roll: only the tangential nozzles have a torque about the nose.
            let roll = t.pos.cross(force).x / t.pos.y.hypot(t.pos.z);
            let roll = if roll.abs() > 0.5 { roll.signum() * spin.x } else { 0.0 };
            // At 45° a nozzle delivers 1/√2 along a transverse axis.
            force.dot(want) * SQRT_2 + roll
        };
        if level < DEAD_ZONE { 0.0 } else { level.min(1.0) }
    };
    thrusters.iter().map(level).collect()
}

/// Time constants of the display in s of real time: quickly on, off in a good 0.1 s.
const RISE_TIME: f64 = 0.01;
const FALL_TIME: f64 = 0.03;

/// Moves the shown strengths `shown` towards `target` after `real_dt` seconds. Exponential, hence
/// independent of the division into frames.
pub fn smooth(shown: &mut [f64], target: &[f64], real_dt: f64) {
    let dt = if real_dt.is_finite() { real_dt.max(0.0) } else { 0.0 };
    let clean = |x: f64| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
    for (now, &goal) in shown.iter_mut().zip(target) {
        let (from, to) = (clean(*now), clean(goal));
        let time = if to > from { RISE_TIME } else { FALL_TIME };
        let next = to + (from - to) * (-dt / time).exp();
        // The tail ends instead of getting smaller for ever.
        *now = if to == 0.0 && next < 1e-3 { 0.0 } else { next };
    }
}

/// Size (length, radius at the end) of the puff of a nozzle in m, at full strength about 12° half
/// opening angle as in `tools/ship/check.py`. `None`: no puff. The length grows with the square
/// root, so that the weak pulses of the autopilot are visible too.
pub fn puff_shape(level: f64) -> Option<(f64, f64)> {
    let e = level.clamp(0.0, 1.0);
    (e > 0.0).then(|| (7.0 * e.sqrt(), 0.5 + e.sqrt()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::to_scene;
    use sim::{
        attitude::NOSE,
        vessel::{RCS_ACCEL, RCS_MANUAL},
    };

    const X: Vec3 = NOSE;
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::Z;

    fn limits() -> Limits {
        Limits::default()
    }

    /// Sum of force and torque of all nozzles.
    fn total(levels: &[f64]) -> (Vec3, Vec3) {
        let mut sum = (Vec3::ZERO, Vec3::ZERO);
        for (t, &l) in THRUSTERS.iter().zip(levels) {
            sum.0 += -t.exhaust * l;
            sum.1 += t.pos.cross(-t.exhaust) * l;
        }
        sum
    }

    fn fired(levels: &[f64]) -> impl Iterator<Item = (Thruster, f64)> + '_ {
        THRUSTERS.into_iter().zip(levels.iter().copied()).filter(|p| p.1 > 0.0)
    }

    /// `v` points along `dir`, without noticeable transverse parts.
    fn along(v: Vec3, dir: Vec3) -> bool {
        v.dot(dir) > 1.0 && (v - dir * v.dot(dir)).length() < 1e-9
    }

    #[test]
    fn table_is_symmetric_and_unit_length() {
        for t in THRUSTERS {
            assert!((t.exhaust.length() - 1.0).abs() < 1e-12);
            // Every nozzle has its mirror image.
            for m in [Vec3::new(1.0, -1.0, 1.0), Vec3::new(1.0, 1.0, -1.0)] {
                let flip = |v: Vec3| Vec3::new(v.x * m.x, v.y * m.y, v.z * m.z);
                assert!(THRUSTERS.iter().any(|o| {
                    (o.pos - flip(t.pos)).length() < 1e-9
                        && (o.exhaust - flip(t.exhaust)).length() < 1e-9
                }));
            }
        }
        let bow = THRUSTERS.iter().filter(|t| t.pos.x > 0.0).count();
        assert_eq!(bow, COUNT / 2);
    }

    /// The model has up +Y and starboard +Z, `sim` up +Z and starboard -Y.
    #[test]
    fn axes_match_the_model() {
        assert_eq!(to_scene(Z), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(to_scene(-Y), Vec3::new(0.0, 0.0, 1.0));
        // Thrust upwards: the firing is downwards, -Y in the scene.
        let up = levels(ShipId::Kestrel, Z * RCS_MANUAL, Vec3::ZERO, limits());
        assert!(fired(&up).all(|(t, _)| to_scene(t.exhaust).y < -0.7));
    }

    #[test]
    fn every_translation_pushes_without_turning() {
        for axis in [X, -X, Y, -Y, Z, -Z] {
            let l = levels(ShipId::Kestrel, axis * RCS_MANUAL, Vec3::ZERO, limits());
            let (force, moment) = total(&l);
            assert!(along(force, axis), "{axis:?}: {force:?}");
            assert!(moment.length() < 1e-9, "{axis:?}: {moment:?}");
            assert!(fired(&l).all(|(t, _)| t.exhaust.dot(axis) < 0.0));
            assert!(l.iter().any(|&x| x > 0.999));
        }
    }

    #[test]
    fn every_rotation_turns_without_pushing() {
        for axis in [X, -X, Y, -Y, Z, -Z] {
            let l = levels(ShipId::Kestrel, Vec3::ZERO, axis * limits().accel, limits());
            let (force, moment) = total(&l);
            assert!(along(moment, axis), "{axis:?}: {moment:?}");
            assert!(force.length() < 1e-9, "{axis:?}: {force:?}");
            assert!(fired(&l).all(|(t, _)| t.pos.cross(-t.exhaust).dot(axis) > 0.0));
            assert!(l.iter().any(|&x| x > 0.999));
        }
    }

    #[test]
    fn yaw_fires_bow_and_stern_on_opposite_sides() {
        // Yaw to the left (+Z): bow to the left (+Y), stern to the right.
        let l = levels(ShipId::Kestrel, Vec3::ZERO, Z * limits().accel, limits());
        let ends = [1.0, -1.0].map(|end| {
            let mut sum = Vec3::ZERO;
            for (t, level) in fired(&l).filter(|p| p.0.pos.x.signum() == end) {
                sum += t.exhaust * level;
            }
            sum
        });
        assert!(along(ends[0], -Y) && along(ends[1], Y), "{ends:?}");
    }

    #[test]
    fn braking_fires_the_opposite_side() {
        for axis in [X, Y, Z] {
            let go = levels(ShipId::Kestrel, axis * RCS_MANUAL, Vec3::ZERO, limits());
            let stop = levels(ShipId::Kestrel, -axis * RCS_MANUAL, Vec3::ZERO, limits());
            assert!(go.iter().zip(&stop).all(|(&a, &b)| a == 0.0 || b == 0.0), "{axis:?}");
            assert!((total(&go).0 + total(&stop).0).length() < 1e-9);
        }
    }

    #[test]
    fn mixed_demands_keep_their_directions() {
        let (push, spin) = (Vec3::new(0.2, -0.3, 0.1), Vec3::new(-0.3, 0.2, 0.4));
        let l = levels(ShipId::Kestrel, push * RCS_MANUAL, spin * limits().accel, limits());
        let (force, moment) = total(&l);
        assert!(force.x * push.x > 0.0 && force.y * push.y > 0.0 && force.z * push.z > 0.0);
        assert!(moment.x * spin.x > 0.0 && moment.y * spin.y > 0.0 && moment.z * spin.z > 0.0);
        assert!(l.iter().all(|x| (0.0..=1.0).contains(x)));
    }

    #[test]
    fn rest_and_noise_stay_dark_but_the_autopilot_shows() {
        let dark = [0.0; COUNT];
        assert_eq!(levels(ShipId::Kestrel, Vec3::ZERO, Vec3::ZERO, limits()), dark);
        assert_eq!(levels(ShipId::Kestrel, Y * 1e-4, Z * 1e-5, limits()), dark);
        let nan = Vec3::new(f64::NAN, f64::INFINITY, 0.0);
        assert_eq!(levels(ShipId::Kestrel, nan, nan, limits()), dark);
        let auto = levels(ShipId::Kestrel, Y * RCS_ACCEL, Vec3::ZERO, limits());
        assert!(auto.iter().any(|&x| x > 0.05));
    }

    #[test]
    fn smoothing_is_independent_of_the_frame_rate() {
        let on = levels(ShipId::Kestrel, Vec3::ZERO, Z * limits().accel, limits());
        let off = vec![0.0; COUNT];
        let run = |frames: u32| {
            let mut shown = off.clone();
            let mut seen = Vec::new();
            for (target, seconds) in [(&on, 0.05), (&off, 0.05), (&on, 0.02)] {
                for _ in 0..frames {
                    smooth(&mut shown, target, seconds / f64::from(frames));
                }
                seen.push(shown.clone());
            }
            seen
        };
        let reference = run(1);
        for frames in [2, 7, 144] {
            for (a, b) in run(frames).iter().zip(&reference) {
                assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12));
            }
        }
        // On quickly, fully off after 0.15 s.
        let mut shown = off.clone();
        smooth(&mut shown, &on, 0.03);
        assert!(shown.iter().zip(on).all(|(a, b)| (a - b).abs() < 0.06));
        smooth(&mut shown, &off, 0.1);
        assert!(shown.iter().all(|&x| x < 0.04));
        smooth(&mut shown, &off, 0.15);
        assert_eq!(shown, off);
    }

    #[test]
    fn smoothing_never_produces_nan() {
        let mut shown = [f64::NAN; COUNT];
        for dt in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e9] {
            smooth(&mut shown, &[f64::NAN; COUNT], dt);
            smooth(&mut shown, &[1.0; COUNT], dt);
            assert!(shown.iter().all(|x| (0.0..=1.0).contains(x)), "{dt}");
        }
    }

    #[test]
    fn puffs_grow_with_the_level() {
        assert_eq!(puff_shape(0.0), None);
        let (short, thin) = puff_shape(0.1).unwrap();
        let (long, wide) = puff_shape(1.0).unwrap();
        assert!(short < long && thin < wide && long == 7.0);
        assert_eq!(puff_shape(3.0), puff_shape(1.0));
    }
}
