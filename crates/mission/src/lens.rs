//! The course lens: a disc with the nose in the middle. The distance from the middle grows with the
//! angle to the nose, the rim is exactly behind the ship. Coordinates are in the unit disc, x to
//! the right (starboard, -Y of the body frame), y up (+Z); in the body frame the nose is +X.
//! Rolling turns the disc.
//!
//! [`marks`] gives the marks of all directions of [`sim::Aim`] for one frame; drawing them is left
//! to `game`.

use sim::{
    Aim, Assist, Beside, Body, Quat, State, Vec3,
    attitude::{NOSE, angle_between},
};
use std::f64::consts::PI;

/// Angles of the guide rings in degrees.
pub const RINGS: [f64; 3] = [10.0, 30.0, 90.0];
/// Below 1 it compresses the rim and spreads the middle.
const EXPONENT: f64 = 0.55;
/// A mark this close to exactly behind sits firmly at the bottom of the rim, instead of jumping
/// around the disc with every remainder.
const BEHIND: f64 = 0.1 * PI / 180.0;
/// Two marks closer than this cover each other.
pub const MARK_SIZE: f64 = 0.14;

/// Radius in the disc for an angle to the nose (radians).
pub fn radius(angle: f64) -> f64 {
    (angle.clamp(0.0, PI) / PI).powf(EXPONENT)
}

/// Angle between the nose and `dir` (ecliptic frame), in radians.
pub fn angle_to_nose(dir: Vec3, attitude: Quat) -> f64 {
    angle_between(attitude.rotate(NOSE), dir)
}

/// Position of the direction `dir` (ecliptic frame) in the disc; `attitude` turns body axes into
/// ecliptic ones.
pub fn project(dir: Vec3, attitude: Quat) -> [f64; 2] {
    let d = attitude.inverse().rotate(dir);
    let side = d.y.hypot(d.z);
    let angle = side.atan2(d.x);
    if angle > PI - BEHIND {
        return [0.0, -radius(angle)];
    }
    if side <= 0.0 {
        return [0.0, 0.0];
    }
    let r = radius(angle);
    [-d.y / side * r, d.z / side * r]
}

/// A mark. Symbol and colour follow from `aim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    /// Which direction the mark stands for.
    pub aim: Aim,
    /// Unit vector in the ecliptic frame; zero if invisible.
    pub direction: Vec3,
    /// False if the direction does not exist, and for "away from the target" as long as the aid for
    /// it is off.
    pub visible: bool,
    /// Position in the disc.
    pub pos: [f64; 2],
    /// Angle to the nose in radians.
    pub angle: f64,
    /// The aiming aid of this direction is switched on.
    pub active: bool,
    /// A mark further up covers this one. Marks are never shifted: the position is the direction.
    pub covered: bool,
}

/// From bottom to top; the active mark comes above even these.
const ORDER: [Aim; 8] = [
    Aim::RadialIn,
    Aim::RadialOut,
    Aim::AntiNormal,
    Aim::Normal,
    Aim::AntiTarget,
    Aim::Retrograde,
    Aim::Prograde,
    Aim::Target,
];

/// All marks in drawing order. `reference` is the reference body, `target` the destination;
/// with something `beside` prograde and retrograde refer to it instead of the orbit; `beacon` is
/// what the target marks point at instead of it (a station, or a place of a field).
pub fn marks(
    ship: State,
    attitude: Quat,
    reference: Body,
    beside: Option<Beside>,
    target: Body,
    active: Option<Aim>,
    beacon: Option<Beside>,
) -> [Marker; 8] {
    let mut order = ORDER;
    order.sort_by_key(|&a| Some(a) == active);
    let mut marks = order.map(|aim| {
        let body = if aim.is_target() { target } else { reference };
        let on = Some(aim) == active;
        let direction = match beacon.filter(|_| aim.is_target()) {
            Some(Beside::Spot(spot)) => aim.towards(ship, spot),
            Some(Beside::Station(station)) => {
                Assist { aim, body, station: Some(station) }.direction(ship)
            }
            None => aim.direction_beside(ship, body, beside),
        };
        let direction = direction.filter(|_| on || aim != Aim::AntiTarget);
        let dir = direction.unwrap_or_default();
        Marker {
            aim,
            direction: dir,
            visible: direction.is_some(),
            pos: if direction.is_some() { project(dir, attitude) } else { [0.0, 0.0] },
            angle: if direction.is_some() { angle_to_nose(dir, attitude) } else { 0.0 },
            active: on,
            covered: false,
        }
    });
    for i in 0..marks.len() {
        let [x, y] = marks[i].pos;
        marks[i].covered = marks[i].visible
            && marks[i + 1..]
                .iter()
                .any(|m| m.visible && (m.pos[0] - x).hypot(m.pos[1] - y) < MARK_SIZE);
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::time::from_date;

    const DEG: f64 = PI / 180.0;

    fn at(attitude: Quat, body: Vec3) -> [f64; 2] {
        project(attitude.rotate(body), attitude)
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9
    }

    #[test]
    fn disk_follows_the_ship_axes() {
        let q = Quat::look_along(Vec3::new(1.0, 2.0, 0.5), Vec3::Z);
        let r = radius(90.0 * DEG);
        assert!((r - 0.5_f64.powf(0.55)).abs() < 1e-12);
        assert!(close(at(q, NOSE), [0.0, 0.0]));
        assert!(close(at(q, Vec3::new(0.0, -1.0, 0.0)), [r, 0.0]), "starboard is on the right");
        assert!(close(at(q, Vec3::Z), [0.0, r]), "up is up");
        // Roll 90 degrees to the right (E, +X): what was above is now on the left.
        let rolled = q * Quat::from_axis_angle(NOSE, 90.0 * DEG);
        assert!(close(project(q.rotate(Vec3::Z), rolled), [-r, 0.0]));
        // Nose up (S, -Y): the mark ahead moves down.
        let up = q * Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), -10.0 * DEG);
        assert!(project(q.rotate(NOSE), up)[1] < -0.1);
        // Nose to the left (A, +Z): the mark moves to the right.
        let left = q * Quat::from_axis_angle(Vec3::Z, 10.0 * DEG);
        assert!(project(q.rotate(NOSE), left)[0] > 0.1);
    }

    #[test]
    fn stable_ahead_and_behind() {
        let q = Quat::identity();
        for tiny in [0.0, 1e-12, -1e-12] {
            assert!(at(q, Vec3::new(1.0, tiny, -tiny))[0].abs() < 1e-5);
            assert!(close(
                at(q, Vec3::new(-1.0, tiny, tiny)),
                [0.0, -radius(PI - 1.5 * tiny.abs())]
            ));
        }
        assert!(close(at(q, -NOSE), [0.0, -1.0]));
        for i in 0..=1800 {
            let (s, c) = (f64::from(i) * 0.1 * DEG).sin_cos();
            let p = at(q, Vec3::new(c, s, 0.0));
            assert!(p.iter().all(|x| x.is_finite()) && p[0].hypot(p[1]) <= 1.0 + 1e-12);
        }
    }

    #[test]
    fn marks_cover_all_directions_with_the_active_one_on_top() {
        let t = from_date(2035, 9, 10);
        let earth = Body::Earth.state(t);
        let ship = State {
            t,
            pos: earth.pos + Vec3::new(7e6, 0.0, 0.0),
            vel: earth.vel + Vec3::new(0.0, 7.5e3, 0.0),
        };
        let q = Quat::look_along(ship.vel - earth.vel, Vec3::Z);
        let get = |m: &[Marker; 8], aim| *m.iter().find(|x| x.aim == aim).unwrap();
        let m = marks(ship, q, Body::Earth, None, Body::Mars, None, None);
        assert_eq!(m.map(|x| x.aim), ORDER);
        // Near the middle the scale is steep, rounding remainders count there.
        let [x, y] = get(&m, Aim::Prograde).pos;
        assert!(x.hypot(y) < 1e-6);
        assert!(close(get(&m, Aim::Retrograde).pos, [0.0, -1.0]));
        assert!(!get(&m, Aim::AntiTarget).visible && get(&m, Aim::Target).visible);
        assert!(m.iter().all(|x| !x.active) && !get(&m, Aim::Retrograde).covered);
        let m = marks(ship, q, Body::Earth, None, Body::Mars, Some(Aim::AntiTarget), None);
        assert!(m[7].aim == Aim::AntiTarget && m[7].active && m[7].visible);
        // Target and prograde coincide: the target lies on top.
        let toward = State { vel: earth.vel + (Body::Mars.position(t) - ship.pos) * 1e-7, ..ship };
        let m = marks(toward, q, Body::Earth, None, Body::Mars, None, None);
        assert!(get(&m, Aim::Prograde).covered && !get(&m, Aim::Target).covered);
        // Without relative speed the target and the vertical directions remain.
        let rest = State { vel: earth.vel, ..ship };
        let m = marks(rest, q, Body::Earth, None, Body::Mars, None, None);
        let shown: Vec<_> = m.iter().filter(|x| x.visible).map(|x| x.aim).collect();
        assert_eq!(shown, [Aim::RadialIn, Aim::RadialOut, Aim::Target]);
    }
}
