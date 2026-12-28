//! Steuerdüsen: wo sie sitzen, welche zünden und wie ihr Strahl aussieht.
//!
//! Alle Orte und Richtungen im Körpersystem von `sim` (Nase +X, oben +Z,
//! Steuerbord -Y), der Schwerpunkt im Ursprung. Für die Szene bzw. das Modell
//! gilt [`crate::scene::to_scene`].

use sim::{Vec3, attitude::Limits, vessel::RCS_MANUAL};
use std::f64::consts::SQRT_2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thruster {
    /// Düsenmund in m.
    pub pos: Vec3,
    /// Richtung des Strahls, normiert; die Kraft wirkt entgegen.
    pub exhaust: Vec3,
}

pub const COUNT: usize = 32;

/// sin und cos von 45°.
const D: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Lage der Blöcke und ihrer Düsenmünder in m, wie in `tools/ship/duesen.py`.
/// `kestrel_glb.rs` prüft sie am Modell.
const STATION: f64 = 36.0;
const RADIUS: f64 = 10.0;
/// Abstand des Munds von der Blockmitte: seitlich, nach außen, längs.
const SIDE: f64 = 2.2;
const OUT: f64 = 2.2;
const END: f64 = 2.8;

/// Vier Düsen eines Blocks in der Richtung e = (0, `c`, `s`) von der Achse:
/// tangential in beide Umlaufrichtungen, radial nach außen, längs zum Ende hin.
/// `end` ist 1 am Bug und -1 am Heck.
const fn block(end: f64, c: f64, s: f64) -> [Thruster; 4] {
    // Ort und Richtung aus den Anteilen längs, entlang e und quer dazu.
    const fn at(x: f64, e: f64, q: f64, c: f64, s: f64) -> Vec3 {
        Vec3::new(x, e * c - q * s, e * s + q * c)
    }
    let x = end * STATION;
    [
        Thruster { pos: at(x, RADIUS, SIDE, c, s), exhaust: at(0.0, 0.0, 1.0, c, s) },
        Thruster { pos: at(x, RADIUS, -SIDE, c, s), exhaust: at(0.0, 0.0, -1.0, c, s) },
        Thruster { pos: at(x, RADIUS + OUT, 0.0, c, s), exhaust: at(0.0, 1.0, 0.0, c, s) },
        Thruster { pos: at(x + end * END, RADIUS, 0.0, c, s), exhaust: at(end, 0.0, 0.0, c, s) },
    ]
}

/// Je vier Blöcke am Bug und am Heck bei 45, 135, 225 und 315°.
pub const THRUSTERS: [Thruster; COUNT] = {
    let angles = [(D, D), (-D, D), (-D, -D), (D, -D)];
    let none = Thruster { pos: Vec3::ZERO, exhaust: Vec3::ZERO };
    let mut all = [none; COUNT];
    let mut i = 0;
    while i < COUNT {
        let (c, s) = angles[i / 4 % 4];
        all[i] = block(if i < COUNT / 2 { 1.0 } else { -1.0 }, c, s)[i % 4];
        i += 1;
    }
    all
};

/// Düsen mit mehr Längsanteil schieben nur vor und zurück, die übrigen quer.
const AXIAL: f64 = 0.9;
/// Schwächere Düsen bleiben aus, sonst flackern sie bei jeder winzigen
/// Korrektur des Autopiloten.
pub const DEAD_ZONE: f64 = 0.02;

/// Stärke jeder Düse, 0 bis 1, für die Beschleunigung `rcs` (m/s²) und die
/// Winkelbeschleunigung `turn` (rad/s²), beide im Körpersystem. Voll sind sie
/// bei [`RCS_MANUAL`] bzw. `limits.accel` je Achse.
///
/// Querschub und Nicken/Gieren werden je Ende zu einer Richtung verrechnet, es
/// feuern also nie zwei Düsen eines Endes gegeneinander. Beim Querschub drosselt
/// das Ende mit dem längeren Hebel, damit kein Moment bleibt.
pub fn levels(rcs: Vec3, turn: Vec3, limits: Limits) -> [f64; COUNT] {
    let share = |x: f64, full: f64| if x.is_finite() { (x / full).clamp(-1.0, 1.0) } else { 0.0 };
    let part = |v: Vec3, full| Vec3::new(share(v.x, full), share(v.y, full), share(v.z, full));
    let (push, spin) = (part(rcs, RCS_MANUAL), part(turn, limits.accel));
    let lever = THRUSTERS.iter().map(|t| t.pos.x.abs()).fold(f64::INFINITY, f64::min);
    THRUSTERS.map(|t| {
        let force = -t.exhaust;
        let level = if force.x.abs() > AXIAL {
            force.x.signum() * push.x
        } else {
            // Querkraft, die dieses Ende liefern soll: Am Bug dreht +Y um +Z
            // und +Z um -Y, am Heck umgekehrt.
            let (side, weight) = (t.pos.x.signum(), lever / t.pos.x.abs());
            let want =
                Vec3::new(0.0, push.y * weight + side * spin.z, push.z * weight - side * spin.y);
            // Rollen: nur die tangentialen Düsen haben ein Moment um die Nase.
            let roll = t.pos.cross(force).x / t.pos.y.hypot(t.pos.z);
            let roll = if roll.abs() > 0.5 { roll.signum() * spin.x } else { 0.0 };
            // Bei 45° liefert eine Düse 1/√2 entlang einer Querachse.
            force.dot(want) * SQRT_2 + roll
        };
        if level < DEAD_ZONE { 0.0 } else { level.min(1.0) }
    })
}

/// Zeitkonstanten der Anzeige in s Echtzeit: schnell an, in gut 0,1 s aus.
const RISE_TIME: f64 = 0.01;
const FALL_TIME: f64 = 0.03;

/// Führt die gezeigten Stärken `shown` nach `real_dt` Sekunden an `target`
/// heran. Exponentiell, daher unabhängig von der Aufteilung in Bilder.
pub fn smooth(shown: &mut [f64; COUNT], target: &[f64; COUNT], real_dt: f64) {
    let dt = if real_dt.is_finite() { real_dt.max(0.0) } else { 0.0 };
    let clean = |x: f64| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
    for (now, &goal) in shown.iter_mut().zip(target) {
        let (from, to) = (clean(*now), clean(goal));
        let time = if to > from { RISE_TIME } else { FALL_TIME };
        let next = to + (from - to) * (-dt / time).exp();
        // Der Ausklang endet, statt ewig kleiner zu werden.
        *now = if to == 0.0 && next < 1e-3 { 0.0 } else { next };
    }
}

/// Maße (Länge, Radius am Ende) des Strahls einer Düse in m, voll rund 12°
/// halber Öffnungswinkel wie in `tools/ship/check.py`. `None`: kein Strahl.
/// Die Länge wächst mit der Wurzel, damit auch die schwachen Stöße des
/// Autopiloten sichtbar sind.
pub fn puff_shape(level: f64) -> Option<(f64, f64)> {
    let e = level.clamp(0.0, 1.0);
    (e > 0.0).then(|| (7.0 * e.sqrt(), 0.5 + e.sqrt()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::to_scene;
    use sim::{attitude::NOSE, vessel::RCS_ACCEL};

    const X: Vec3 = NOSE;
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::Z;

    fn limits() -> Limits {
        Limits::default()
    }

    /// Summe aus Kraft und Moment aller Düsen.
    fn total(levels: &[f64; COUNT]) -> (Vec3, Vec3) {
        let mut sum = (Vec3::ZERO, Vec3::ZERO);
        for (t, &l) in THRUSTERS.iter().zip(levels) {
            sum.0 += -t.exhaust * l;
            sum.1 += t.pos.cross(-t.exhaust) * l;
        }
        sum
    }

    fn fired(levels: &[f64; COUNT]) -> impl Iterator<Item = (Thruster, f64)> + '_ {
        THRUSTERS.into_iter().zip(*levels).filter(|p| p.1 > 0.0)
    }

    /// `v` zeigt entlang `dir`, ohne merkliche Querteile.
    fn along(v: Vec3, dir: Vec3) -> bool {
        v.dot(dir) > 1.0 && (v - dir * v.dot(dir)).length() < 1e-9
    }

    #[test]
    fn table_is_symmetric_and_unit_length() {
        for t in THRUSTERS {
            assert!((t.exhaust.length() - 1.0).abs() < 1e-12);
            // Zu jeder Düse gibt es die gespiegelte.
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

    /// Das Modell hat oben +Y und Steuerbord +Z, `sim` oben +Z und Steuerbord -Y.
    #[test]
    fn axes_match_the_model() {
        assert_eq!(to_scene(Z), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(to_scene(-Y), Vec3::new(0.0, 0.0, 1.0));
        // Schub nach oben: Gefeuert wird nach unten, in der Szene nach -Y.
        let up = levels(Z * RCS_MANUAL, Vec3::ZERO, limits());
        assert!(fired(&up).all(|(t, _)| to_scene(t.exhaust).y < -0.7));
    }

    #[test]
    fn every_translation_pushes_without_turning() {
        for axis in [X, -X, Y, -Y, Z, -Z] {
            let l = levels(axis * RCS_MANUAL, Vec3::ZERO, limits());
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
            let l = levels(Vec3::ZERO, axis * limits().accel, limits());
            let (force, moment) = total(&l);
            assert!(along(moment, axis), "{axis:?}: {moment:?}");
            assert!(force.length() < 1e-9, "{axis:?}: {force:?}");
            assert!(fired(&l).all(|(t, _)| t.pos.cross(-t.exhaust).dot(axis) > 0.0));
            assert!(l.iter().any(|&x| x > 0.999));
        }
    }

    #[test]
    fn yaw_fires_bow_and_stern_on_opposite_sides() {
        // Gieren nach links (+Z): Bug nach links (+Y), Heck nach rechts.
        let l = levels(Vec3::ZERO, Z * limits().accel, limits());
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
            let go = levels(axis * RCS_MANUAL, Vec3::ZERO, limits());
            let stop = levels(-axis * RCS_MANUAL, Vec3::ZERO, limits());
            assert!(go.iter().zip(stop).all(|(&a, b)| a == 0.0 || b == 0.0), "{axis:?}");
            assert!((total(&go).0 + total(&stop).0).length() < 1e-9);
        }
    }

    #[test]
    fn mixed_demands_keep_their_directions() {
        let (push, spin) = (Vec3::new(0.2, -0.3, 0.1), Vec3::new(-0.3, 0.2, 0.4));
        let l = levels(push * RCS_MANUAL, spin * limits().accel, limits());
        let (force, moment) = total(&l);
        assert!(force.x * push.x > 0.0 && force.y * push.y > 0.0 && force.z * push.z > 0.0);
        assert!(moment.x * spin.x > 0.0 && moment.y * spin.y > 0.0 && moment.z * spin.z > 0.0);
        assert!(l.iter().all(|x| (0.0..=1.0).contains(x)));
    }

    #[test]
    fn rest_and_noise_stay_dark_but_the_autopilot_shows() {
        let dark = [0.0; COUNT];
        assert_eq!(levels(Vec3::ZERO, Vec3::ZERO, limits()), dark);
        assert_eq!(levels(Y * 1e-4, Z * 1e-5, limits()), dark);
        let nan = Vec3::new(f64::NAN, f64::INFINITY, 0.0);
        assert_eq!(levels(nan, nan, limits()), dark);
        let auto = levels(Y * RCS_ACCEL, Vec3::ZERO, limits());
        assert!(auto.iter().any(|&x| x > 0.05));
    }

    #[test]
    fn smoothing_is_independent_of_the_frame_rate() {
        let on = levels(Vec3::ZERO, Z * limits().accel, limits());
        let off = [0.0; COUNT];
        let run = |frames: u32| {
            let mut shown = off;
            let mut seen = Vec::new();
            for (target, seconds) in [(&on, 0.05), (&off, 0.05), (&on, 0.02)] {
                for _ in 0..frames {
                    smooth(&mut shown, target, seconds / f64::from(frames));
                }
                seen.push(shown);
            }
            seen
        };
        let reference = run(1);
        for frames in [2, 7, 144] {
            for (a, b) in run(frames).iter().zip(&reference) {
                assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12));
            }
        }
        // Schnell an, nach 0,15 s ganz aus.
        let mut shown = off;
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
