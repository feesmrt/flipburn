//! Lage als Einheitsquaternion (Körper -> Welt) und Ausrichtregler.
//!
//! Die Nase ist die Körperachse +X. Das Schiff hat ein gleichförmiges
//! Trägheitsmoment: Ein Drehmoment begrenzt nur die Winkelbeschleunigung,
//! Kreiselkräfte entfallen.

use crate::Vec3;
use std::f64::consts::PI;
use std::ops::Mul;

/// Nase des Schiffs im Körpersystem.
pub const NOSE: Vec3 = Vec3::new(1.0, 0.0, 0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Self::identity()
    }
}

impl Quat {
    pub const fn identity() -> Self {
        Self { w: 1.0, x: 0.0, y: 0.0, z: 0.0 }
    }

    /// Drehung um `axis` mit `angle` im Bogenmaß. Nullachse ergibt die Identität.
    pub fn from_axis_angle(axis: Vec3, angle: f64) -> Self {
        let a = axis.normalize();
        if a == Vec3::ZERO {
            return Self::identity();
        }
        let (s, c) = (0.5 * angle).sin_cos();
        Self { w: c, x: a.x * s, y: a.y * s, z: a.z * s }
    }

    /// Nase entlang `forward`, die Körperachse +Z möglichst nahe an `up_hint`.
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

    /// Aus den Bildern der Körperachsen (Spalten der Drehmatrix).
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

    pub fn normalize(self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        Self { w: self.w / n, x: self.x / n, y: self.y / n, z: self.z / n }
    }

    /// Inverse eines Einheitsquaternions.
    pub fn inverse(self) -> Self {
        Self { w: self.w, x: -self.x, y: -self.y, z: -self.z }
    }

    pub fn rotate(self, v: Vec3) -> Vec3 {
        let u = Vec3::new(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }

    /// Kleinster Drehwinkel zur Lage `other`.
    pub fn angle_to(self, other: Self) -> f64 {
        let d = self.inverse() * other;
        2.0 * Vec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())
    }
}

/// Erst `o`, dann `self`.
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

/// Winkel zwischen zwei Richtungen.
pub fn angle_between(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// Grenzen der Lageregelung in rad/s² und rad/s.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub accel: f64,
    pub rate: f64,
}

impl Default for Limits {
    /// 2 °/s² und 10 °/s: Eine Wende um 180° dauert rund 23 s.
    fn default() -> Self {
        Self { accel: 2.0 * PI / 180.0, rate: 10.0 * PI / 180.0 }
    }
}

/// Anteil der Beschleunigung, mit dem die Bremsrampe geplant wird.
const BRAKE_MARGIN: f64 = 0.9;

/// Ändert die Drehraten in Richtung `goal`, höchstens um `max_change`.
pub fn slew(rates: Vec3, goal: Vec3, max_change: f64) -> Vec3 {
    let d = goal - rates;
    let l = d.length();
    if l <= max_change { goal } else { rates + d * (max_change / l) }
}

/// Neue Körperdrehraten nach einem Regelschritt `h`, der die Nase zur
/// Weltrichtung `dir` dreht. Innerhalb des Schritts ändern sich die Raten linear.
pub fn steer(attitude: Quat, rates: Vec3, dir: Vec3, limits: Limits, h: f64) -> Vec3 {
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
        // 180°: jede Achse quer zur Nase taugt, am besten die laufende Drehung.
        let turning = Vec3::new(0.0, rates.y, rates.z);
        if turning.length() > 1e-9 { turning.normalize() } else { Vec3::Z }
    };
    // Größte Rate am Schrittende, aus der sich noch rechtzeitig bremsen lässt.
    let brake = BRAKE_MARGIN * limits.accel;
    let room = angle - 0.5 * h * rates.dot(axis);
    let stop = brake * ((0.25 * h * h + 2.0 * room.max(0.0) / brake).sqrt() - 0.5 * h);
    // Nahe am Ziel `room / h`: Die neue Rate ist Winkel/h minus die halbe alte.
    // Beide Eigenwerte dieser Schrittfolge sind null, nach zwei Schritten ruht
    // die Nase im Ziel, ohne zu schwingen. Weiter außen ist `stop` kleiner.
    let rate = stop.min(room.max(0.0) / h).min(limits.rate);
    slew(rates, axis * rate, limits.accel * h)
}

/// Dreht die Lage mit Körperraten, die in `h` von `from` nach `to` laufen.
pub fn integrate(attitude: Quat, from: Vec3, to: Vec3, h: f64) -> Quat {
    let mean = (from + to) * 0.5;
    (attitude * Quat::from_axis_angle(mean, mean.length() * h)).normalize()
}

/// Dauer einer Drehung um `angle` aus der Ruhe in die Ruhe, ohne Einschwingen.
pub fn turn_time(angle: f64, limits: Limits) -> f64 {
    if angle * limits.accel > limits.rate * limits.rate {
        angle / limits.rate + limits.rate / limits.accel
    } else {
        2.0 * (angle / limits.accel).sqrt()
    }
}

/// Geschätzte Restzeit einer Drehung um `angle`, wenn sich die Nase schon mit
/// `rate` aufs Ziel zu dreht: beschleunigen, höchstens mit der Höchstrate
/// weiter, bremsen. Aus der Ruhe gleich [`turn_time`].
pub fn time_left(angle: f64, rate: f64, limits: Limits) -> f64 {
    let (a, max) = (limits.accel, limits.rate);
    let now = rate.clamp(0.0, max);
    if now * now >= 2.0 * a * angle {
        return if now > 0.0 { 2.0 * angle / now } else { 0.0 };
    }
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
        /// Ab hier bleibt die Nase näher als 1° bzw. 0,1° am Ziel, in s.
        near: f64,
        settled: f64,
        max_rate: f64,
        rest_rate: f64,
    }

    /// Dreht aus `rates` um `angle` und misst 400 s lang.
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
            // Überschwingen: Winkel jenseits des Ziels in der Drehebene.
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
                    "h {h}: {deg}° -> unter 1° nach {:.1} s, unter 0,1° nach {:.1} s, \
                     Überschwingen {:.5}°, Ruherate {:.1e}",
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

    /// Schiefe Ziele und Taumeln bis zur Höchstrate: Die Nase findet immer ins
    /// Ziel und bleibt dort, die Raten gehen auf null.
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
        println!("aus beliebigem Taumeln ruhig nach höchstens {slowest:.1} s");
        assert!(slowest < turn_time(PI, limits) + 10.0);
    }

    #[test]
    fn time_left_matches_turn_time() {
        let limits = Limits::default();
        for deg in [0.0, 1.0, 45.0, 90.0, 180.0] {
            let angle = deg * DEG;
            assert!((time_left(angle, 0.0, limits) - turn_time(angle, limits)).abs() < 1e-9);
        }
        // Schon in Fahrt geht es schneller, im Bremsen bleibt die Rampe.
        assert!(time_left(45.0 * DEG, 5.0 * DEG, limits) < turn_time(45.0 * DEG, limits));
        assert!((time_left(25.0 * DEG, 10.0 * DEG, limits) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn stops_an_initial_tumble() {
        let r = turn(30.0 * DEG, Vec3::new(0.03, -0.02, 0.01), 1.0);
        println!("aus dem Taumeln ruhig nach {:.1} s, Ruherate {:.1e}", r.settled, r.rest_rate);
        assert!(r.settled < 100.0 && r.rest_rate < 1e-9);
    }
}
