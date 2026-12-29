//! Licht auf dem Schiff außer der Sonne: Rückstrahlung naher Körper und der
//! eigene Abgasstrahl. Nur Zahlen; `game` setzt damit seine Lampen.
//!
//! Die Lampen treffen nur das Schiff: Planeten, Sterne und Strahl haben eigene
//! oder gar keine Beleuchtung.

use crate::{
    model::TAIL_X,
    scene::{render_light, to_scene},
};
use sim::{Body, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// Sphärische (Bond-)Albedo je Körper, nicht die geometrische. Quelle: Tabelle
/// in <https://en.wikipedia.org/wiki/Bond_albedo> (Abruf 28.12.2026), dort aus
/// NASA-Datenblättern und Messungen (Venus Haus 2016, Jupiter Li 2018, Saturn
/// Hanel 1983, Uranus und Neptun Pearl 1990/91). Die Werte sind auf 5 bis 10 %
/// sicher, ältere Datenblätter weichen bei Venus und Jupiter so weit ab.
///
/// Als Lambert-Kugel gerechnet hat ein Körper die geometrische Albedo 2/3 A.
/// Die gemessene weicht davon ab (Erde 0,43 statt 0,20, Mond 0,12 statt 0,07),
/// weil echte Oberflächen und Wolken nicht gleichmäßig streuen. In voller Phase
/// ist der Schein also bis zum Faktor 2 zu schwach oder (Mars) zu stark.
pub fn bond_albedo(body: Body) -> f64 {
    match body {
        Body::Sun => 0.0,
        Body::Mercury => 0.088,
        Body::Venus => 0.76,
        Body::Earth => 0.306,
        Body::Moon => 0.11,
        Body::Mars => 0.25,
        Body::Jupiter => 0.503,
        Body::Saturn => 0.342,
        Body::Uranus => 0.300,
        Body::Neptune => 0.290,
    }
}

/// Lineare Farbe des Scheins, hellster Kanal 1. Bewusst blasser als die
/// Scheibe, sonst wirkt das Schiff angestrichen.
pub fn shine_color(body: Body) -> [f32; 3] {
    match body {
        Body::Sun | Body::Moon | Body::Mercury => [1.0, 0.96, 0.92],
        Body::Venus => [1.0, 0.92, 0.76],
        Body::Earth => [0.62, 0.77, 1.0],
        Body::Mars => [1.0, 0.64, 0.44],
        Body::Jupiter => [1.0, 0.89, 0.76],
        Body::Saturn => [1.0, 0.89, 0.68],
        Body::Uranus => [0.74, 0.93, 1.0],
        Body::Neptune => [0.60, 0.74, 1.0],
    }
}

/// Phasenfunktion der Lambert-Kugel, 1 bei voller Phase. `angle` ist der Winkel
/// Sonne–Körper–Beobachter.
pub fn lambert_phase(angle: f64) -> f64 {
    let a = angle.clamp(0.0, PI);
    ((a.sin() + (PI - a) * a.cos()) / PI).max(0.0)
}

/// Beleuchtungsstärke durch eine Lambert-Kugel im Verhältnis zur Sonne am
/// Körper: `2/3 A (R/d)² Φ(a)`, mit der Fläche quer zum Körper.
///
/// Die Formel gilt aus der Ferne. Nah am Körper sieht man nur eine Kappe: Der
/// Abstand zählt mindestens als `R`, und der Phasenwinkel wird mit dem halben
/// Öffnungswinkel der Kappe gestreckt (fern unverändert, dicht über der
/// Nachtseite null). Das ist eine Näherung, keine Integration über die Kappe:
/// Gegen eine numerische Integration der Lambert-Kugel stimmt sie bei 50 R auf
/// 2 %, bei 3 R bis 20 % (Sichel 50 % zu hell) und ist dicht am Körper bis
/// rund 55 % zu schwach.
pub fn shine_ratio(albedo: f64, radius: f64, distance: f64, phase: f64) -> f64 {
    let d = distance.max(radius);
    let cap = (radius / d).acos();
    let stretched = phase * PI / (FRAC_PI_2 + cap);
    2.0 / 3.0 * albedo * (radius / d).powi(2) * lambert_phase(stretched)
}

/// Schwächere Scheine bleiben aus; im freien Raum sind es alle.
const SHINE_FLOOR: f64 = 3e-4;

/// Ein gerichtetes Licht von einem Körper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub body: Body,
    /// Richtung vom Schiff zum Körper (Szene, Einheitsvektor).
    pub toward: Vec3,
    pub color: [f32; 3],
    /// Stärke als Faktor auf die Sonne bei 1 AE, wie [`render_light`].
    pub strength: f64,
}

/// Die zwei stärksten Scheine zur Zeit `t` am Ort `ship` (Ekliptik, m), aus den
/// wahren Positionen.
///
/// Von beiden wird der drittstärkste (mindestens die Schwelle) abgezogen. So
/// ändert sich nichts sprunghaft, wenn die Rangfolge der Körper wechselt.
pub fn planetshine(ship: Vec3, t: f64) -> [Option<Shine>; 2] {
    let mut all: Vec<Shine> = Body::ALL
        .into_iter()
        .filter(|&body| body != Body::Sun)
        .map(|body| {
            let center = body.position(t);
            let to_ship = ship - center;
            let distance = to_ship.length();
            let cos = (-center).normalize().dot(to_ship.normalize());
            let phase = cos.clamp(-1.0, 1.0).acos();
            let ratio = shine_ratio(bond_albedo(body), body.radius(), distance, phase);
            Shine {
                body,
                toward: to_scene(-to_ship.normalize()),
                color: shine_color(body),
                strength: ratio * render_light(center),
            }
        })
        .collect();
    all.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let cut = all[2].strength.max(SHINE_FLOOR);
    std::array::from_fn(|i| {
        let strength = all[i].strength - cut;
        (strength > 0.0).then_some(Shine { strength, ..all[i] })
    })
}

/// Farbe des Triebwerkslichts, linear.
pub const ENGINE_COLOR: [f32; 3] = [0.36, 0.56, 1.0];
/// Beleuchtungsstärke 20 m vor einer Lampe bei vollem Schub, als Faktor auf die
/// Sonne bei 1 AE. Alle drei Lampen treffen sich nur auf der Achse.
const ENGINE_AT_20_M: f64 = 0.35;
/// So weit reicht eine Lampe in m: bis zum Schildrücken, nie bis zum Bug.
pub const ENGINE_RANGE: f64 = 45.0;
/// Lage der drei Lampen: knapp hinter dem Düsenmund und knapp außerhalb, damit
/// sie ins Innere der Düse und außen am Kegel vorbei auf den Schild sehen. Es
/// sind Scheinwerfer: je ein Schattenbild statt sechs wie bei Punktlichtern.
const ENGINE_BEHIND: f64 = 6.0;
const ENGINE_RADIUS: f64 = 9.5;

/// Ein Lampenort im Körpersystem der Szene (Nase +X), `index` 0 bis 2.
pub fn engine_position(index: u32) -> Vec3 {
    let angle = 2.0 * PI * (f64::from(index) + 0.25) / 3.0;
    let (s, c) = angle.sin_cos();
    Vec3::new(TAIL_X - ENGINE_BEHIND, ENGINE_RADIUS * c, ENGINE_RADIUS * s)
}

/// Ziel der Lampen auf der Achse (vor dem Düsenhals) und halber Öffnungswinkel
/// im Bogenmaß: Düsenrand und Schildrücken liegen darin.
pub const ENGINE_AIM: Vec3 = Vec3::new(TAIL_X + 10.0, 0.0, 0.0);
pub const ENGINE_ANGLE: f64 = 1.1;

/// Stärke jeder Lampe bei Schub 0 bis 1: Beleuchtungsstärke in 20 m als Faktor
/// auf die Sonne bei 1 AE. Folgt der abgestrahlten Leistung, also linear.
pub fn engine_strength(exhaust: f64) -> f64 {
    ENGINE_AT_20_M * exhaust.clamp(0.0, 1.0)
}

/// Ab dann steht nach dem Einschalten des Bordstroms die Anzeige, in s.
pub const HUD_AFTER: f64 = 0.9;

/// Helligkeit der Bordlichter `t` Sekunden nach dem Einschalten, 0 bis 1: ein
/// kurzes Flackern, weich und ohne harte Blitze.
pub fn power_up(t: f64) -> f64 {
    // Stützpunkte (Zeit, Helligkeit), dazwischen linear.
    const CURVE: [(f64, f64); 7] =
        [(0.0, 0.0), (0.25, 0.4), (0.4, 0.15), (0.65, 0.65), (0.8, 0.4), (1.1, 0.85), (1.6, 1.0)];
    let mut from = CURVE[0];
    for to in CURVE {
        if t < to.0 {
            let share = ((t - from.0) / (to.0 - from.0).max(1e-9)).clamp(0.0, 1.0);
            return from.1 + (to.1 - from.1) * share;
        }
        from = to;
    }
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::viewpoint;
    use sim::{AU, time::from_date};

    #[test]
    fn lambert_phase_at_full_half_and_new() {
        assert!((lambert_phase(0.0) - 1.0).abs() < 1e-12);
        assert!((lambert_phase(FRAC_PI_2) - 1.0 / PI).abs() < 1e-12);
        assert!(lambert_phase(PI).abs() < 1e-12);
    }

    #[test]
    fn shine_far_away_follows_the_formula() {
        let (a, r) = (0.3, 6.4e6);
        let d = 1e4 * r;
        let at = |phase| shine_ratio(a, r, d, phase);
        let full = 2.0 / 3.0 * a * (r / d).powi(2);
        assert!((at(0.0) / full - 1.0).abs() < 1e-9);
        assert!((at(FRAC_PI_2) / full - 1.0 / PI).abs() < 1e-3);
        assert!(at(PI).abs() < 1e-18);
        // Doppelter Abstand, ein Viertel.
        assert!((shine_ratio(a, r, 2.0 * d, 1.0) / at(1.0) - 0.25).abs() < 1e-3);
    }

    #[test]
    fn shine_stays_bounded_near_and_inside() {
        let r = 6.4e6;
        let surface = shine_ratio(0.3, r, r, 0.0);
        assert!((surface - 0.2).abs() < 1e-12);
        assert_eq!(shine_ratio(0.3, r, 0.5 * r, 0.0), surface);
        assert_eq!(shine_ratio(0.3, r, 0.0, 0.0), surface);
        // Dicht über der Nachtseite kommt nichts an.
        assert!(shine_ratio(0.3, r, 1.001 * r, 2.0) < 1e-9);
    }

    #[test]
    fn earth_nearby_lights_the_ship_from_its_side() {
        let t = from_date(2035, 6, 21);
        let ship = viewpoint(Body::Earth, t, 1.3, 0.2, 0.0);
        let [first, _] = planetshine(ship, t);
        let shine = first.unwrap();
        assert_eq!(shine.body, Body::Earth);
        // Erwartet: 2/3 * 0,306 / 1,3², wegen der Phase etwas weniger.
        assert!(shine.strength > 0.09 && shine.strength < 0.121, "{}", shine.strength);
        let down = to_scene(Body::Earth.position(t) - ship).normalize();
        assert!((shine.toward - down).length() < 1e-9);
    }

    #[test]
    fn open_space_has_no_shine() {
        let t = from_date(2035, 9, 10);
        assert_eq!(planetshine(Vec3::new(2.0 * AU, 0.0, 0.3 * AU), t), [None, None]);
    }

    #[test]
    fn shine_changes_without_jumps() {
        // Flug von der Erde zum Mond: Die Rangfolge wechselt unterwegs.
        let t = from_date(2035, 6, 21);
        let (earth, moon) = (Body::Earth.position(t), Body::Moon.position(t));
        let line = (moon - earth).normalize();
        let (from, to) = (
            earth + line * (1.5 * Body::Earth.radius()),
            moon - line * (1.5 * Body::Moon.radius()),
        );
        // Größter Schritt der Summe und jedes Lichts allein bei `n` Teilen.
        let largest = |n: u32| {
            let at = |k: u32| {
                let pos = from + (to - from) * (f64::from(k) / f64::from(n));
                let shine = planetshine(pos, t);
                [0, 1].map(|i| shine[i].map_or(0.0, |s| s.strength))
            };
            (1..=n).fold(0.0_f64, |max, k| {
                let (a, b) = (at(k - 1), at(k));
                max.max((a[0] + a[1] - b[0] - b[1]).abs()).max((a[1] - b[1]).abs())
            })
        };
        // Stetig: Viermal feinere Schritte machen den größten viel kleiner.
        // Ein Sprung beim Rangwechsel bliebe gleich groß.
        let (coarse, fine) = (largest(20_000), largest(80_000));
        assert!(coarse > 0.0 && fine < 0.3 * coarse, "{coarse} {fine}");
    }

    #[test]
    fn engine_lamps_follow_the_throttle() {
        assert_eq!(engine_strength(0.0), 0.0);
        assert_eq!(engine_strength(0.5) * 2.0, engine_strength(1.0));
        assert_eq!(engine_strength(3.0), engine_strength(1.0));
        for i in 0..3 {
            let p = engine_position(i);
            assert!(p.x < TAIL_X);
            assert!((p.y.hypot(p.z) - ENGINE_RADIUS).abs() < 1e-9);
            // Mündungsrand und Schildrand liegen im Kegel.
            let axis = (ENGINE_AIM - p).normalize();
            for target in [Vec3::new(TAIL_X, 7.5, 0.0), Vec3::new(TAIL_X + 15.0, 11.3, 0.0)] {
                for flip in [-1.0, 1.0] {
                    let target = Vec3::new(target.x, flip * target.y, 0.0);
                    let cos = axis.dot((target - p).normalize());
                    assert!(cos > ENGINE_ANGLE.cos(), "{i} {target:?} {cos}");
                }
            }
            // Die Reichweite endet weit vor dem Bug.
            assert!(p.x + ENGINE_RANGE < 0.0);
        }
    }

    #[test]
    fn lights_come_on_gently() {
        assert_eq!((power_up(-1.0), power_up(0.0), power_up(5.0)), (0.0, 0.0, 1.0));
        // Auch bei 60 Bildern je Sekunde nie mehr als ein Zehntel je Bild.
        for i in 0..120 {
            let (a, b) = (power_up(f64::from(i) / 60.0), power_up(f64::from(i + 1) / 60.0));
            assert!((a - b).abs() < 0.1 && (0.0..=1.0).contains(&b), "{i}: {a} {b}");
        }
    }
}
