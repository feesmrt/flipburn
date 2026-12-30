//! Attitude as a unit quaternion (body to world) and the pointing controller.
//!
//! The nose is the body axis +X, +Z is the up axis of the ship. The ship has a
//! uniform moment of inertia: a torque only limits the angular acceleration,
//! and gyroscopic forces drop out, so rates and torques are handled directly as
//! rad/s and rad/s². Which jets or wheels produce the torque is not modelled.
//!
//! [`steer`] is a rest-to-rest controller for fixed time steps: accelerate, at
//! most up to a rate limit, and brake in time to come to rest on the target
//! without overshooting.

use crate::Vec3;
use std::f64::consts::PI;
use std::ops::Mul;

/// Nose of the ship in the body frame.
pub const NOSE: Vec3 = Vec3::new(1.0, 0.0, 0.0);

/// A rotation as a quaternion; the methods expect unit length. As an attitude
/// it turns body coordinates into world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    /// Scalar part, the cosine of half the rotation angle.
    pub w: f64,
    /// X component of the vector part: rotation axis times the sine of half the
    /// angle.
    pub x: f64,
    /// Y component of the vector part: rotation axis times the sine of half the
    /// angle.
    pub y: f64,
    /// Z component of the vector part: rotation axis times the sine of half the
    /// angle.
    pub z: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Self::identity()
    }
}

impl Quat {
    /// No rotation.
    pub const fn identity() -> Self {
        Self { w: 1.0, x: 0.0, y: 0.0, z: 0.0 }
    }

    /// Rotation around `axis` by `angle` in radians. A zero axis gives the
    /// identity.
    pub fn from_axis_angle(axis: Vec3, angle: f64) -> Self {
        let a = axis.normalize();
        if a == Vec3::ZERO {
            return Self::identity();
        }
        let (s, c) = (0.5 * angle).sin_cos();
        Self { w: c, x: a.x * s, y: a.y * s, z: a.z * s }
    }

    /// Nose along `forward`, the body axis +Z as close to `up_hint` as
    /// possible. If both are parallel, an arbitrary transverse axis is chosen;
    /// a zero `forward` gives the identity.
    pub fn look_along(forward: Vec3, up_hint: Vec3) -> Self {
        let x = forward.normalize();
        if x == Vec3::ZERO {
            return Self::identity();
        }
        let mut y = up_hint.cross(x);
        if y.length() <= 1e-9 * up_hint.length() {
            let other = if x.x.abs() < 0.9 { NOSE } else { Vec3::Z };
            y = other.cross(x);
        }
        let y = y.normalize();
        Self::from_basis(x, y, x.cross(y))
    }

    /// From the images of the body axes (columns of the rotation matrix). The
    /// branch with the largest diagonal term avoids dividing by almost zero.
    fn from_basis(x: Vec3, y: Vec3, z: Vec3) -> Self {
        let trace = x.x + y.y + z.z;
        let q = if trace > 0.0 {
            Self { w: 1.0 + trace, x: y.z - z.y, y: z.x - x.z, z: x.y - y.x }
        } else if x.x > y.y && x.x > z.z {
            Self { w: y.z - z.y, x: 1.0 + x.x - y.y - z.z, y: y.x + x.y, z: z.x + x.z }
        } else if y.y > z.z {
            Self { w: z.x - x.z, x: y.x + x.y, y: 1.0 + y.y - x.x - z.z, z: z.y + y.z }
        } else {
            Self { w: x.y - y.x, x: z.x + x.z, y: z.y + y.z, z: 1.0 + z.z - x.x - y.y }
        };
        q.normalize()
    }

    /// Scaled to unit length.
    pub fn normalize(self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        Self { w: self.w / n, x: self.x / n, y: self.y / n, z: self.z / n }
    }

    /// Inverse of a unit quaternion.
    pub fn inverse(self) -> Self {
        Self { w: self.w, x: -self.x, y: -self.y, z: -self.z }
    }

    /// The vector `v` turned by this rotation; as an attitude, from the body
    /// frame into the world.
    pub fn rotate(self, v: Vec3) -> Vec3 {
        let u = Vec3::new(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }

    /// Smallest angle of rotation to the attitude `other`, in radians from 0 to
    /// π.
    pub fn angle_to(self, other: Self) -> f64 {
        let d = self.inverse() * other;
        2.0 * Vec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())
    }
}

/// Hamilton product: `self * o` turns first by `o`, then by `self`.
impl Mul for Quat {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }
}

/// Angle between two directions in radians, 0 to π; the lengths do not matter.
pub fn angle_between(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// Limits of the attitude control.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Largest angular acceleration in rad/s².
    pub accel: f64,
    /// Largest rotation rate in rad/s.
    pub rate: f64,
}

impl Default for Limits {
    /// 2 °/s² and 10 °/s: a flip of 180° takes about 23 s.
    fn default() -> Self {
        Self { accel: 2.0 * PI / 180.0, rate: 10.0 * PI / 180.0 }
    }
}

/// Share of the acceleration with which the braking ramp is planned; the rest
/// is reserve.
const BRAKE_MARGIN: f64 = 0.9;
/// This close to 180° (rad) [`steer_to`] keeps the sense of the turn.
const HALF_TURN: f64 = 0.1;

/// Changes the rotation rates towards `goal`, by at most `max_change` (length
/// of the difference vector, rad/s).
pub fn slew(rates: Vec3, goal: Vec3, max_change: f64) -> Vec3 {
    let d = goal - rates;
    let l = d.length();
    if l <= max_change { goal } else { rates + d * (max_change / l) }
}

/// New body rotation rates (rad/s) after one control step of `h` seconds that
/// turns the nose towards the world direction `dir`. Within the step the rates
/// change linearly. A zero `dir` brakes the rotation. Rotation around the nose
/// is always braked.
pub fn steer(attitude: Quat, rates: Vec3, dir: Vec3, limits: Limits, h: f64) -> Vec3 {
    // Work in the body frame: the axis `NOSE × d` leads from the nose to the
    // target.
    let d = attitude.inverse().rotate(dir).normalize();
    if d == Vec3::ZERO {
        return slew(rates, Vec3::ZERO, limits.accel * h);
    }
    let cross = NOSE.cross(d);
    let angle = cross.length().atan2(d.x);
    let axis = if cross.length() > 1e-9 {
        cross.normalize()
    } else if d.x > 0.0 {
        Vec3::ZERO
    } else {
        // At 180° any axis across the nose will do, best that of the current
        // rotation.
        let turning = Vec3::new(0.0, rates.y, rates.z);
        if turning.length() > 1e-9 { turning.normalize() } else { Vec3::Z }
    };
    approach(rates, axis, angle, limits, h)
}

/// The rotation vector from the attitude `from` to `to` in the body frame of
/// `from`: its length is the angle in radians, 0 to π.
pub(crate) fn rotation_to(from: Quat, to: Quat) -> Vec3 {
    let d = from.inverse() * to;
    let v = Vec3::new(d.x, d.y, d.z);
    // Of the two quaternions of a rotation the one with the shorter way.
    let v = if d.w < 0.0 { -v } else { v };
    v.normalize() * (2.0 * v.length().atan2(d.w.abs()))
}

/// Like [`steer`], but towards the whole attitude `goal`: one turn about the
/// single axis that leads there, with the same profile.
pub fn steer_to(attitude: Quat, rates: Vec3, goal: Quat, limits: Limits, h: f64) -> Vec3 {
    let turn = rotation_to(attitude, goal);
    let (mut axis, mut angle) = (turn.normalize(), turn.length());
    // Close to 180° both senses are about as short: keep the one the ship
    // already turns in, otherwise it would flutter.
    if angle > PI - HALF_TURN && rates.dot(axis) < 0.0 {
        (axis, angle) = (-axis, 2.0 * PI - angle);
    }
    approach(rates, axis, angle, limits, h)
}

/// One step of the turn by `angle` about the body axis `axis`, rest to rest.
fn approach(rates: Vec3, axis: Vec3, angle: f64, limits: Limits, h: f64) -> Vec3 {
    // Largest rate at the end of the step from which one can still brake in
    // time. With linearly changing rates the step turns by h·(w0 + w1)/2;
    // `room` is the angle left if w1 were zero. The rest has to be enough for
    // braking afterwards, room - h·w1/2 >= w1²/(2·brake); solving for w1 gives
    // `stop`.
    let brake = BRAKE_MARGIN * limits.accel;
    let room = angle - 0.5 * h * rates.dot(axis);
    let stop = brake * ((0.25 * h * h + 2.0 * room.max(0.0) / brake).sqrt() - 0.5 * h);
    // Close to the target `room / h` wins: the new rate is angle/h minus half
    // the old one. Both eigenvalues of this sequence of steps are zero, so
    // after two steps the nose rests on the target without oscillating.
    // Further out `stop` is smaller.
    let rate = stop.min(room.max(0.0) / h).min(limits.rate);
    slew(rates, axis * rate, limits.accel * h)
}

/// The attitude after `h` seconds in which the body rates (rad/s) run linearly
/// from `from` to `to`: one rotation with the mean rate.
pub fn integrate(attitude: Quat, from: Vec3, to: Vec3, h: f64) -> Quat {
    let mean = (from + to) * 0.5;
    (attitude * Quat::from_axis_angle(mean, mean.length() * h)).normalize()
}

/// Duration in s of a turn by `angle` (radians) from rest to rest, without
/// settling: a triangular rate profile, or a trapezoidal one if the rate limit
/// is reached.
pub fn turn_time(angle: f64, limits: Limits) -> f64 {
    if angle * limits.accel > limits.rate * limits.rate {
        angle / limits.rate + limits.rate / limits.accel
    } else {
        2.0 * (angle / limits.accel).sqrt()
    }
}

/// Estimated time left of a turn by `angle` if the nose already turns towards
/// the target with `rate`: accelerate, go on with at most the maximum rate,
/// brake. From rest it equals [`turn_time`]. A negative rate counts as zero.
pub fn time_left(angle: f64, rate: f64, limits: Limits) -> f64 {
    let (a, max) = (limits.accel, limits.rate);
    let now = rate.clamp(0.0, max);
    // Already too fast to stop with full acceleration: brake evenly from here.
    if now * now >= 2.0 * a * angle {
        return if now > 0.0 { 2.0 * angle / now } else { 0.0 };
    }
    // Peak rate of a triangular profile that starts at `now`.
    let peak = (a * angle + 0.5 * now * now).sqrt();
    if peak <= max {
        (2.0 * peak - now) / a
    } else {
        let ramps = (2.0 * max * max - now * now) / (2.0 * a);
        (2.0 * max - now) / a + (angle - ramps) / max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEG: f64 = PI / 180.0;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-12
    }

    #[test]
    fn quaternion_basics() {
        let q = Quat::from_axis_angle(Vec3::Z, 90.0 * DEG);
        assert!(close(q.rotate(NOSE), Vec3::new(0.0, 1.0, 0.0)));
        assert!(close(
            q.inverse().rotate(q.rotate(Vec3::new(1.0, 2.0, 3.0))),
            Vec3::new(1.0, 2.0, 3.0)
        ));
        assert!((q.angle_to(Quat::identity()) - 90.0 * DEG).abs() < 1e-12);
        for f in [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::Z,
            -Vec3::Z,
            Vec3::new(-0.3, 0.7, -0.2),
        ] {
            let q = Quat::look_along(f, Vec3::Z);
            assert!(close(q.rotate(NOSE), f.normalize()), "{f:?}");
            assert!(q.rotate(Vec3::Z).z >= -1e-12);
        }
    }

    struct Run {
        overshoot: f64,
        /// From this time on the nose stays closer than 1° or 0.1° to the
        /// target, in s.
        near: f64,
        settled: f64,
        max_rate: f64,
        rest_rate: f64,
    }

    /// Turns by `angle` starting with `rates` and measures for 400 s.
    fn turn(angle: f64, rates: Vec3, h: f64) -> Run {
        let limits = Limits::default();
        let dir = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let (mut q, mut w) = (Quat::identity(), rates);
        let mut r = Run { overshoot: 0.0, near: 0.0, settled: 0.0, max_rate: 0.0, rest_rate: 0.0 };
        let steps = (400.0 / h) as u32;
        for i in 1..=steps {
            let next = steer(q, w, dir, limits, h);
            assert!((next - w).length() <= limits.accel * h * (1.0 + 1e-9));
            q = integrate(q, w, next, h);
            w = next;
            let t = f64::from(i) * h;
            let nose = q.rotate(NOSE);
            // Overshoot: angle beyond the target in the plane of the turn.
            let beyond = nose.y.atan2(nose.x).rem_euclid(2.0 * PI) - angle;
            let beyond = if beyond > PI { beyond - 2.0 * PI } else { beyond };
            r.overshoot = r.overshoot.max(beyond);
            if angle_between(nose, dir) > DEG {
                r.near = t;
            }
            if angle_between(nose, dir) > 0.1 * DEG {
                r.settled = t;
            }
            r.max_rate = r.max_rate.max(w.length());
            if t > 300.0 {
                r.rest_rate = r.rest_rate.max(w.length());
            }
        }
        r
    }

    #[test]
    fn pointing_controller() {
        let limits = Limits::default();
        for h in [1.0, 0.125] {
            for deg in [0.05, 1.0, 10.0, 45.0, 90.0, 135.0, 179.0, 180.0] {
                let r = turn(deg * DEG, Vec3::ZERO, h);
                println!(
                    "h {h}: {deg}° -> below 1° after {:.1} s, below 0.1° after {:.1} s, \
                     overshoot {:.5}°, rest rate {:.1e}",
                    r.near,
                    r.settled,
                    r.overshoot / DEG,
                    r.rest_rate
                );
                assert!(r.overshoot < 0.1 * DEG);
                assert!(r.settled < turn_time(deg * DEG, limits) + 2.0);
                assert!(r.max_rate <= limits.rate * (1.0 + 1e-9));
                assert!(r.rest_rate < 1e-9);
            }
        }
        assert!((turn_time(PI, limits) - 23.0).abs() < 1e-9);
    }

    /// Oblique targets and tumbling up to the maximum rate: the nose always
    /// finds the target and stays there, the rates go to zero.
    #[test]
    fn settles_from_any_tumble() {
        let limits = Limits::default();
        let mut seed = 1_u64;
        let mut random = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let mut slowest = 0.0_f64;
        for h in [1.0, 0.125] {
            for _ in 0..500 {
                let dir = Vec3::new(random(), random(), random()).normalize();
                let tumble =
                    Vec3::new(random(), random(), random()) * (limits.rate / 3.0_f64.sqrt());
                let (mut q, mut w) = (Quat::identity(), tumble);
                let mut settled = 0.0;
                for i in 1..=(120.0 / h) as u32 {
                    let next = steer(q, w, dir, limits, h);
                    q = integrate(q, w, next, h);
                    w = next;
                    if angle_between(q.rotate(NOSE), dir) > 0.1 * DEG || w.length() > 0.1 * DEG {
                        settled = f64::from(i) * h;
                    }
                }
                slowest = slowest.max(settled);
            }
        }
        println!("at rest from any tumble after at most {slowest:.1} s");
        assert!(slowest < turn_time(PI, limits) + 10.0);
    }

    #[test]
    fn time_left_matches_turn_time() {
        let limits = Limits::default();
        for deg in [0.0, 1.0, 45.0, 90.0, 180.0] {
            let angle = deg * DEG;
            assert!((time_left(angle, 0.0, limits) - turn_time(angle, limits)).abs() < 1e-9);
        }
        // Already turning it is faster, while braking the ramp remains.
        assert!(time_left(45.0 * DEG, 5.0 * DEG, limits) < turn_time(45.0 * DEG, limits));
        assert!((time_left(25.0 * DEG, 10.0 * DEG, limits) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn stops_an_initial_tumble() {
        let r = turn(30.0 * DEG, Vec3::new(0.03, -0.02, 0.01), 1.0);
        println!("at rest from the tumble after {:.1} s, rest rate {:.1e}", r.settled, r.rest_rate);
        assert!(r.settled < 100.0 && r.rest_rate < 1e-9);
    }
}
