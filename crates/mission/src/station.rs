//! Hafen 1 für die Anzeigen: Name, Maße des Modells, Marke, Ring und Platz im
//! Bild. Die Bahn rechnet `sim::station`.

use crate::{
    hud,
    scene::{OrbitCamera, Placement, apparent, from_scene, to_scene},
};
use lang::t;
use sim::Vec3;

pub fn name() -> &'static str {
    t!("Hafen 1", "Harbor 1")
}

/// Hüllradius um den Schwerpunkt in m, mit dem Ring in jeder Stellung.
pub const RADIUS: f64 = 215.1;
/// Mitte des Wohnrings (Körpersystem); er dreht sich um die Achse +X.
pub const RING_CENTER: Vec3 = Vec3::new(27.916, -0.0054, -0.064);

/// Ein Andockplatz im Körpersystem der Station.
#[derive(Clone, Copy, Debug)]
pub struct Dock {
    /// Ort des Andockrings in m.
    pub position: Vec3,
    /// Anflugachse, von der Station weg.
    pub axis: Vec3,
    /// Richtung der Schiffsnase beim Festmachen.
    pub nose: Vec3,
}

/// Die Plätze 1 bis 4 am Turm; die Nase zeigt überall entlang der Ringachse.
pub const DOCKS: [Dock; 4] = [
    dock(Vec3::new(139.916, 41.0476, -0.064), Vec3::new(0.0, 1.0, 0.0)),
    dock(Vec3::new(139.916, -0.0054, 40.989), Vec3::new(0.0, 0.0, 1.0)),
    dock(Vec3::new(139.916, -41.0583, -0.064), Vec3::new(0.0, -1.0, 0.0)),
    dock(Vec3::new(139.916, -0.0054, -41.117), Vec3::new(0.0, 0.0, -1.0)),
];

const fn dock(position: Vec3, axis: Vec3) -> Dock {
    Dock { position, axis, nose: Vec3::new(1.0, 0.0, 0.0) }
}

/// Platz im ersten Bild: Tangens der Winkel neben und über der Bildmitte und
/// Abstand vom Auge in m. Rechts oder links vom Schiff, frei von der Kurslinse.
const START_SIDE: f64 = 0.42;
const START_ABOVE: f64 = 0.14;
const START_DISTANCE: f64 = 1300.0;

/// Versatz zum Schiff beim Flugstart (m, Ekliptik): beleuchtet im ersten Bild
/// ([`OrbitCamera::sunlit`]), auf der Seite, die weiter weg von der
/// Flugrichtung `thrust` liegt. `ship` ist der heliozentrische Ort.
pub fn start_offset(ship: Vec3, thrust: Vec3) -> Vec3 {
    let camera = OrbitCamera::sunlit(to_scene(-ship));
    let place = |side: f64| {
        let ray = Vec3::new(side * START_SIDE, START_ABOVE, -1.0).normalize();
        from_scene(camera.eye() + camera.rotation().rotate(ray * START_DISTANCE))
    };
    let ahead = |v: Vec3| v.normalize().dot(thrust);
    let (left, right) = (place(-1.0), place(1.0));
    if ahead(left) < ahead(right) { left } else { right }
}

/// Bis zu diesem Abstand steht die Marke im Bild, in m.
pub const MARK_RANGE: f64 = 1e8;
/// Bis zu diesem Abstand zeigt sie auch vom Rand her, wohin man drehen muss.
pub const ARROW_RANGE: f64 = 1e5;

/// Unter einer Million Meter feiner als bei den Planeten.
pub fn distance_text(metres: f64) -> String {
    if metres < 999.5 {
        format!("{metres:.0} m")
    } else if metres < 99_950.0 {
        format!("{} km", hud::grouped(metres / 1e3, 1))
    } else {
        hud::distance(metres)
    }
}

pub fn speed_text(metres_per_second: f64) -> String {
    if metres_per_second < 9.995 {
        format!("{} m/s", hud::grouped(metres_per_second, 2))
    } else if metres_per_second < 999.5 {
        format!("{} m/s", hud::grouped(metres_per_second, 0))
    } else {
        hud::speed(metres_per_second)
    }
}

/// Die Beschriftung der Marke; `scan`: Messwerte sind freigeschaltet.
pub fn mark_label(distance: f64, scan: bool) -> String {
    if scan { format!("{} · {}", name(), distance_text(distance)) } else { name().into() }
}

/// Wo und wie groß die Station im Bild steht. `relative` und `eye` in
/// Szenenachsen vom Schiff aus, `radius` ihr Hüllradius. `None`, wenn sie
/// kleiner als ein Bildpunkt ist (`pixel`: Sehwinkel eines Pixels).
pub fn placement(relative: Vec3, radius: f64, eye: Vec3, pixel: f64) -> Option<Placement> {
    let distance = (relative - eye).length();
    (2.0 * radius >= pixel * distance).then(|| apparent(relative, radius, eye))
}

/// Ab diesem Bildradius in Pixeln bekommt sie eigene Schatten.
const SHADOW_PIXELS: f64 = 30.0;
/// Weiter weg zählen ihre Schatten nicht, in m bis zum Hüllradius.
const SHADOW_LIMIT: f64 = 3e3;

/// Ob sich Schatten auf der Station lohnen; `distance` vom Auge zur Mitte.
pub fn casts_shadows(distance: f64, pixel: f64) -> bool {
    distance - RADIUS <= SHADOW_LIMIT && RADIUS >= SHADOW_PIXELS * pixel * distance
}

/// Ob die Strecke vom Auge zur Station durch eine Kugel führt.
pub fn behind(eye: Vec3, at: Vec3, center: Vec3, radius: f64) -> bool {
    let to = at - eye;
    let k = ((center - eye).dot(to) / to.dot(to).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (eye + to * k - center).length() < radius
}

/// Schneller dreht der Ring im Bild nie, als Vielfaches seiner wahren Rate:
/// Darüber überschlügen sich Speichen und Fenster von Bild zu Bild.
const RING_WARP: f64 = 10.0;

/// Der gezeigte Winkel des Rings. Bis [`RING_WARP`] ist es der wahre Verlauf,
/// darüber dreht er gebremst weiter.
#[derive(Clone, Copy, Debug, Default)]
pub struct RingSpin {
    /// Zeit und gezeigter Winkel des letzten Bilds.
    last: Option<(f64, f64)>,
}

impl RingSpin {
    /// `angle` ist der wahre Winkel zur Zeit `t`, `real_dt` die Echtzeit seit
    /// dem letzten Bild.
    pub fn show(&mut self, t: f64, angle: f64, real_dt: f64) -> f64 {
        use std::f64::consts::TAU;
        let shown = match self.last {
            // Zurück in der Zeit (Neustart, Laden): wieder der wahre Winkel.
            Some((then, shown)) if t >= then => {
                let rate = TAU / sim::station::RING_PERIOD;
                (shown + rate * (t - then).min(RING_WARP * real_dt.max(0.0))).rem_euclid(TAU)
            }
            _ => angle,
        };
        self.last = Some((t, shown));
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lang::Lang;
    use std::f64::consts::TAU;

    #[test]
    fn texts_in_both_languages() {
        assert_eq!(mark_label(1000.0, true), "Hafen 1 · 1,0 km");
        assert_eq!(mark_label(1000.0, false), "Hafen 1");
        assert_eq!(distance_text(812.4), "812 m");
        assert_eq!(distance_text(42_000e3), "42.000 km");
        assert_eq!(speed_text(0.058), "0,06 m/s");
        assert_eq!(speed_text(120.0), "120 m/s");
        assert_eq!(speed_text(3_075.0), "3,08 km/s");
        lang::with(Lang::English, || assert_eq!(mark_label(2500.0, true), "Harbor 1 · 2.5 km"));
    }

    /// Der Strahl des Starts darf nicht durch die Station führen.
    #[test]
    fn first_view_shows_it_and_the_way_out_is_free() {
        for k in 0..72 {
            for tilt in [-0.3_f64, 0.0, 0.3] {
                let a = f64::from(k) * TAU / 72.0;
                let ship = Vec3::new(1.5e11, 2e10, 0.0);
                let thrust = Vec3::new(a.cos() * tilt.cos(), a.sin() * tilt.cos(), tilt.sin());
                let offset = start_offset(ship, thrust * 3.0);
                assert!((900.0..1200.0).contains(&offset.length()), "{}", offset.length());
                let ahead = offset.dot(thrust).max(0.0);
                let miss = (offset - thrust * ahead).length();
                assert!(miss > RADIUS + crate::scene::SHIP_RADIUS, "{a} {tilt}: {miss}");
                // Ganz im Bild, auch bei 4:3, und abseits des Schiffs.
                let camera = OrbitCamera::sunlit(to_scene(-ship));
                let v = camera.rotation().inverse().rotate(to_scene(offset) - camera.eye());
                let (x, y) = (v.x / -v.z, v.y / -v.z);
                let reach = RADIUS / -v.z;
                let top = 0.45_f64.tan();
                assert!(x.abs() + reach < top * 4.0 / 3.0 && y + reach < top, "{x} {y}");
            }
        }
    }

    #[test]
    fn too_small_to_see_is_hidden() {
        let eye = Vec3::ZERO;
        let at = |d: f64| placement(Vec3::new(d, 0.0, 0.0), 300.0, eye, 1e-3);
        assert_eq!(at(1000.0).map(|p| (p.position.x, p.radius)), Some((1000.0, 300.0)));
        // Ein Bildpunkt bei 600 km.
        assert!(at(5.9e5).is_some() && at(6.1e5).is_none());
        // Weit weg herangeholt, bei gleichem Sehwinkel.
        let far = at(4e5).unwrap();
        assert!(far.position.x < 4e5);
        assert!((far.radius / far.position.x - 300.0 / 4e5).abs() < 1e-12);
        // Das Auge mitten in ihr.
        assert_eq!(at(10.0).map(|p| p.radius), Some(300.0));
    }

    #[test]
    fn shadows_only_while_near() {
        assert!(casts_shadows(10.0, 6.5e-4) && casts_shadows(1500.0, 6.5e-4));
        assert!(!casts_shadows(RADIUS + SHADOW_LIMIT + 1.0, 6.5e-4));
        assert!(!casts_shadows(2000.0, 0.01));
    }

    #[test]
    fn earth_covers_it() {
        let eye = Vec3::new(0.0, 0.0, 10.0);
        let at = Vec3::new(0.0, 0.0, -10.0);
        assert!(behind(eye, at, Vec3::ZERO, 1.0));
        assert!(!behind(eye, at, Vec3::new(5.0, 0.0, 0.0), 1.0));
        assert!(!behind(eye, at, Vec3::new(0.0, 0.0, -30.0), 1.0));
    }

    #[test]
    fn the_ring_never_spins_wildly() {
        let rate = TAU / 30.0;
        let mut spin = RingSpin::default();
        assert_eq!(spin.show(0.0, 1.0, 0.016), 1.0);
        // Echtzeit: der wahre Verlauf.
        let shown = spin.show(0.016, 1.0 + rate * 0.016, 0.016);
        assert!((shown - (1.0 + rate * 0.016)).abs() < 1e-12);
        // 1000x: höchstens das Zehnfache.
        let fast = spin.show(16.016, 0.0, 0.016);
        assert!((fast - shown - rate * 0.16).abs() < 1e-12);
        // Pause steht, zurück springt auf den wahren Winkel.
        assert_eq!(spin.show(16.016, 0.0, 0.016), fast);
        assert_eq!(spin.show(0.0, 2.0, 0.016), 2.0);
    }
}
