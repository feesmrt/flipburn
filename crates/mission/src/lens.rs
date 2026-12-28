//! Die Kurslinse: eine Scheibe mit der Nase in der Mitte. Der Abstand von der
//! Mitte wächst mit dem Winkel zur Nase, der Rand ist genau hinter dem Schiff.
//! Koordinaten im Einheitskreis, x nach rechts (Steuerbord, -Y), y nach oben
//! (+Z). Rollen dreht die Scheibe.

use sim::{
    Aim, Body, Quat, State, Vec3,
    attitude::{NOSE, angle_between},
};
use std::f64::consts::PI;

/// Winkel der Hilfsringe in Grad.
pub const RINGS: [f64; 3] = [10.0, 30.0, 90.0];
/// Unter 1 staucht den Rand und spreizt die Mitte.
const EXPONENT: f64 = 0.55;
/// So nah an genau hinten liegt eine Marke fest unten am Rand, statt mit
/// jedem Rest um die Scheibe zu springen.
const BEHIND: f64 = 0.1 * PI / 180.0;
/// Näher beieinander überdecken sich zwei Marken.
pub const MARK_SIZE: f64 = 0.14;

/// Radius in der Scheibe zum Winkel zur Nase.
pub fn radius(angle: f64) -> f64 {
    (angle.clamp(0.0, PI) / PI).powf(EXPONENT)
}

/// Winkel zwischen Nase und `dir` (Welt).
pub fn angle_to_nose(dir: Vec3, attitude: Quat) -> f64 {
    angle_between(attitude.rotate(NOSE), dir)
}

/// Ort der Weltrichtung `dir` in der Scheibe.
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

/// Eine Marke. Zeichen und Farbe folgen aus `aim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub aim: Aim,
    /// Einheitsvektor in der Welt; null, wenn unsichtbar.
    pub direction: Vec3,
    /// Falsch, wenn es die Richtung nicht gibt, und für „vom Ziel weg“,
    /// solange die Hilfe dafür aus ist.
    pub visible: bool,
    /// Ort in der Scheibe.
    pub pos: [f64; 2],
    /// Winkel zur Nase im Bogenmaß.
    pub angle: f64,
    /// Die Ausrichthilfe dieser Richtung ist eingeschaltet.
    pub active: bool,
    /// Eine weiter oben liegende Marke überdeckt diese. Verschoben wird nie,
    /// der Ort ist die Richtung.
    pub covered: bool,
}

/// Von unten nach oben, die aktive Marke kommt noch darüber.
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

/// Alle Marken in Zeichenreihenfolge. `reference` ist der Bezugskörper,
/// `target` das Ziel.
pub fn marks(
    ship: State,
    attitude: Quat,
    reference: Body,
    target: Body,
    active: Option<Aim>,
) -> [Marker; 8] {
    let mut order = ORDER;
    order.sort_by_key(|&a| Some(a) == active);
    let mut marks = order.map(|aim| {
        let body = if aim.is_target() { target } else { reference };
        let on = Some(aim) == active;
        let direction = aim.direction(ship, body).filter(|_| on || aim != Aim::AntiTarget);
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
        assert!(close(at(q, Vec3::new(0.0, -1.0, 0.0)), [r, 0.0]), "Steuerbord rechts");
        assert!(close(at(q, Vec3::Z), [0.0, r]), "oben oben");
        // Rollen um 90° nach rechts (E, +X): Was oben war, steht links.
        let rolled = q * Quat::from_axis_angle(NOSE, 90.0 * DEG);
        assert!(close(project(q.rotate(Vec3::Z), rolled), [-r, 0.0]));
        // Nase hoch (S, -Y): Die Marke voraus wandert nach unten.
        let up = q * Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), -10.0 * DEG);
        assert!(project(q.rotate(NOSE), up)[1] < -0.1);
        // Nase nach links (A, +Z): Die Marke wandert nach rechts.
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
        let m = marks(ship, q, Body::Earth, Body::Mars, None);
        assert_eq!(m.map(|x| x.aim), ORDER);
        // Nahe der Mitte ist die Skala steil, Rundungsreste zählen dort mit.
        let [x, y] = get(&m, Aim::Prograde).pos;
        assert!(x.hypot(y) < 1e-6);
        assert!(close(get(&m, Aim::Retrograde).pos, [0.0, -1.0]));
        assert!(!get(&m, Aim::AntiTarget).visible && get(&m, Aim::Target).visible);
        assert!(m.iter().all(|x| !x.active) && !get(&m, Aim::Retrograde).covered);
        let m = marks(ship, q, Body::Earth, Body::Mars, Some(Aim::AntiTarget));
        assert!(m[7].aim == Aim::AntiTarget && m[7].active && m[7].visible);
        // Ziel und prograd decken sich: Das Ziel liegt oben.
        let toward = State { vel: earth.vel + (Body::Mars.position(t) - ship.pos) * 1e-7, ..ship };
        let m = marks(toward, q, Body::Earth, Body::Mars, None);
        assert!(get(&m, Aim::Prograde).covered && !get(&m, Aim::Target).covered);
        // Ohne Relativtempo bleiben das Ziel und die Senkrechte.
        let rest = State { vel: earth.vel, ..ship };
        let m = marks(rest, q, Body::Earth, Body::Mars, None);
        let shown: Vec<_> = m.iter().filter(|x| x.visible).map(|x| x.aim).collect();
        assert_eq!(shown, [Aim::RadialIn, Aim::RadialOut, Aim::Target]);
    }
}
