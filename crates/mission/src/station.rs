//! The stations as the displays need them: which there are ([`Site`]) with name, ports and
//! dimensions of the model, the mark, the spin of the ring and the place of Harbor 1 in the first
//! picture. The orbits are computed by `sim::station`.
//!
//! Dimensions and docks are given in the body frame of the station in metres (of Harbor 1 the ring
//! axis lies along +X). `relative` and `eye` positions for drawing are in the axes of the 3D scene,
//! measured from the ship.

use crate::{
    flight::START_RADIUS,
    hud,
    scene::{OrbitCamera, Placement, apparent, from_scene, to_scene},
};
use lang::t;
use sim::{Body, Station, Vec3, docking::Port};

/// How far Depot 2 is ahead of the place where the autopilot arrives, along its orbit, in m.
pub const BESIDE: f64 = 3e3;

/// A station. There is one per body at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// Harbor 1 around the Earth.
    Harbor1,
    /// Depot 2 around Mars.
    Depot2,
    /// Ceres Port around Ceres.
    CeresPort,
    /// Vesta Post around Vesta.
    VestaPost,
}

impl Site {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Harbor1, Self::Depot2, Self::CeresPort, Self::VestaPost];

    /// The station's name in the current language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Harbor1 => t!("Hafen 1", "Harbor 1"),
            Self::Depot2 => t!("Depot 2", "Depot 2"),
            Self::CeresPort => t!("Ceres-Hafen", "Ceres Port"),
            Self::VestaPost => t!("Vesta-Kontor", "Vesta Post"),
        }
    }

    /// The body it orbits.
    pub fn body(self) -> Body {
        match self {
            Self::Harbor1 => Body::Earth,
            Self::Depot2 => Body::Mars,
            Self::CeresPort => Body::Ceres,
            Self::VestaPost => Body::Vesta,
        }
    }

    /// Radius of its orbit around the body in m.
    pub fn orbit_radius(self) -> f64 {
        match self {
            // Geostationary, where the first flight starts.
            Self::Harbor1 => START_RADIUS,
            Self::Depot2 => 20_428e3,
            // Far inside the sphere of influence, 3 radii and more from the middle.
            Self::CeresPort => 1_500e3,
            Self::VestaPost => 900e3,
        }
    }

    /// The station at this body.
    pub fn at(body: Body) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.body() == body)
    }

    /// Which station an orbit belongs to.
    pub fn of(station: &Station) -> Self {
        Self::at(station.body()).unwrap_or(Self::Harbor1)
    }

    /// The docking ports, numbered from 1 in this order.
    pub fn ports(self) -> &'static [Port] {
        match self {
            Self::Harbor1 => &HARBOR_DOCKS,
            Self::Depot2 => &DEPOT_DOCKS,
            Self::CeresPort => &CERES_DOCKS,
            Self::VestaPost => &VESTA_DOCKS,
        }
    }

    /// Where the ports were before the station got a model of its own, in the same order; empty
    /// where they never moved. Saves made with a ship docked there still load.
    pub(crate) fn former_ports(self) -> &'static [Port] {
        match self {
            // The belt stations had the model of Depot 2.
            Self::CeresPort | Self::VestaPost => &DEPOT_DOCKS,
            Self::Harbor1 | Self::Depot2 => &[],
        }
    }

    /// Radius of the bounding sphere around the centre of mass in m, with the ring in any
    /// position.
    pub fn radius(self) -> f64 {
        match self {
            Self::Harbor1 => 215.1,
            Self::Depot2 => 153.91,
            Self::CeresPort => 120.68,
            Self::VestaPost => 117.51,
        }
    }

    /// Centre of the ring (body frame, m), which turns about the axis +X; `None`: there is none.
    pub fn ring(self) -> Option<Vec3> {
        match self {
            Self::Harbor1 => Some(Vec3::new(27.916, -0.0054, -0.064)),
            Self::Depot2 | Self::CeresPort | Self::VestaPost => None,
        }
    }

    /// Name of the model file in the assets.
    pub fn file(self) -> &'static str {
        match self {
            Self::Harbor1 => "hafen1.glb",
            Self::Depot2 => "depot2.glb",
            Self::CeresPort => "ceres.glb",
            Self::VestaPost => "vesta.glb",
        }
    }
}

/// The ports 1 to 4 on the tower of Harbor 1; everywhere the nose points along the ring axis.
const HARBOR_DOCKS: [Port; 4] = [
    dock(Vec3::new(139.916, 41.0476, -0.064), Vec3::new(0.0, 1.0, 0.0)),
    dock(Vec3::new(139.916, -0.0054, 40.989), Vec3::new(0.0, 0.0, 1.0)),
    dock(Vec3::new(139.916, -41.0583, -0.064), Vec3::new(0.0, -1.0, 0.0)),
    dock(Vec3::new(139.916, -0.0054, -41.117), Vec3::new(0.0, 0.0, -1.0)),
];

/// The ports 1 and 2 of Depot 2, side by side along the truss.
const DEPOT_DOCKS: [Port; 2] = [
    dock(Vec3::new(-16.9797, -45.5826, 0.0798), Vec3::new(0.0, -1.0, 0.0)),
    dock(Vec3::new(101.0203, -45.5826, 0.0798), Vec3::new(0.0, -1.0, 0.0)),
];

/// The ports 1 and 2 of Ceres Port, at the two ends of its quay.
const CERES_DOCKS: [Port; 2] = [
    dock(Vec3::new(-60.5929, -53.6985, -0.4034), Vec3::new(0.0, -1.0, 0.0)),
    dock(Vec3::new(61.4071, -53.6985, -0.4034), Vec3::new(0.0, -1.0, 0.0)),
];

/// The ports 1 and 2 of Vesta Post, on its two long modules.
const VESTA_DOCKS: [Port; 2] = [
    dock(Vec3::new(-51.6264, -42.8148, -1.8651), Vec3::new(0.0, -1.0, 0.0)),
    dock(Vec3::new(68.3736, -43.7387, -1.8651), Vec3::new(0.0, -1.0, 0.0)),
];

const fn dock(position: Vec3, axis: Vec3) -> Port {
    Port { position, axis, nose: Vec3::new(1.0, 0.0, 0.0) }
}

/// Place in the first picture: tangents of the angles beside and above the middle of the picture,
/// and distance from the eye in m. Right or left of the ship, clear of the course lens.
const START_SIDE: f64 = 0.42;
const START_ABOVE: f64 = 0.14;
const START_DISTANCE: f64 = 1300.0;

/// Offset from the ship at the start of a flight (m, ecliptic): lit in the first picture
/// ([`OrbitCamera::sunlit`]), on the side that lies further away from the direction of flight
/// `thrust`. `ship` is the heliocentric position.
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

/// A station's model is loaded once the ship is this near, in m: long before it is larger than a
/// few pixels, and minutes before the autopilot is there.
const LOAD_RANGE: f64 = 5e6;

/// Whether the model of a station `distance` m from the ship is needed.
pub fn wants_model(distance: f64) -> bool {
    distance <= LOAD_RANGE
}

/// Up to this distance the mark is in the picture, in m.
pub const MARK_RANGE: f64 = 1e8;
/// Up to this distance it also shows from the edge which way to turn.
pub const ARROW_RANGE: f64 = 1e5;

/// Distance as text: metres below 1 km, one decimal of a kilometre below 100 km, beyond that as for
/// the planets.
pub fn distance_text(metres: f64) -> String {
    if metres < 999.5 {
        format!("{metres:.0} m")
    } else if metres < 99_950.0 {
        format!("{} km", hud::grouped(metres / 1e3, 1))
    } else {
        hud::distance(metres)
    }
}

/// Speed as text: two decimals of m/s below 10 m/s, whole m/s below 1 km/s, beyond that km/s.
pub fn speed_text(metres_per_second: f64) -> String {
    if metres_per_second < 9.995 {
        format!("{} m/s", hud::grouped(metres_per_second, 2))
    } else if metres_per_second < 999.5 {
        format!("{} m/s", hud::grouped(metres_per_second, 0))
    } else {
        hud::speed(metres_per_second)
    }
}

/// The caption of the mark; `scan`: the readings are unlocked.
pub fn mark_label(site: Site, distance: f64, scan: bool) -> String {
    let name = site.name();
    if scan { format!("{name} · {}", distance_text(distance)) } else { name.into() }
}

/// Where and how large the station appears. `relative` and `eye` in scene axes from the ship,
/// `radius` its bounding radius. `None` if it is smaller than a pixel (`pixel`: visual angle of one
/// pixel).
pub fn placement(relative: Vec3, radius: f64, eye: Vec3, pixel: f64) -> Option<Placement> {
    let distance = (relative - eye).length();
    (2.0 * radius >= pixel * distance).then(|| apparent(relative, radius, eye))
}

/// From this radius in the picture in pixels on it gets shadows of its own.
const SHADOW_PIXELS: f64 = 30.0;
/// Further away its shadows do not count, in m to the bounding radius.
const SHADOW_LIMIT: f64 = 3e3;

/// Whether shadows on a station of bounding radius `radius` are worth it; `distance` from the eye
/// to the centre.
pub fn casts_shadows(distance: f64, radius: f64, pixel: f64) -> bool {
    distance - radius <= SHADOW_LIMIT && radius >= SHADOW_PIXELS * pixel * distance
}

/// Whether the line from the eye to the station leads through a sphere.
pub fn behind(eye: Vec3, at: Vec3, center: Vec3, radius: f64) -> bool {
    let to = at - eye;
    let k = ((center - eye).dot(to) / to.dot(to).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (eye + to * k - center).length() < radius
}

/// The ring never turns faster in the picture than this multiple of its true rate: above it spokes
/// and windows would strobe from frame to frame.
const RING_WARP: f64 = 10.0;

/// The shown angle of the ring. Up to `RING_WARP` it is the true course, above that it turns on
/// at the limited rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct RingSpin {
    /// Time and shown angle of the last frame.
    last: Option<(f64, f64)>,
}

impl RingSpin {
    /// `angle` is the true angle at time `t`, `real_dt` the real time since the last frame.
    pub fn show(&mut self, t: f64, angle: f64, real_dt: f64) -> f64 {
        use std::f64::consts::TAU;
        let shown = match self.last {
            // Back in time (restart, loading): the true angle again.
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
        assert_eq!(mark_label(Site::Harbor1, 1000.0, true), "Hafen 1 · 1,0 km");
        assert_eq!(mark_label(Site::Harbor1, 1000.0, false), "Hafen 1");
        assert_eq!(mark_label(Site::Depot2, 1000.0, false), "Depot 2");
        assert_eq!(distance_text(812.4), "812 m");
        assert_eq!(distance_text(42_000e3), "42.000 km");
        assert_eq!(speed_text(0.058), "0,06 m/s");
        assert_eq!(speed_text(120.0), "120 m/s");
        assert_eq!(speed_text(3_075.0), "3,08 km/s");
        lang::with(Lang::English, || {
            assert_eq!(mark_label(Site::Harbor1, 2500.0, true), "Harbor 1 · 2.5 km");
            assert_eq!(mark_label(Site::Depot2, 2500.0, true), "Depot 2 · 2.5 km");
        });
    }

    /// The thrust ray at the start must not lead through the station.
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
                assert!(
                    miss > Site::Harbor1.radius() + crate::scene::SHIP_RADIUS,
                    "{a} {tilt}: {miss}"
                );
                // Entirely in the picture, also at 4:3, and clear of the ship.
                let camera = OrbitCamera::sunlit(to_scene(-ship));
                let v = camera.rotation().inverse().rotate(to_scene(offset) - camera.eye());
                let (x, y) = (v.x / -v.z, v.y / -v.z);
                let reach = Site::Harbor1.radius() / -v.z;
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
        // One pixel at 600 km.
        assert!(at(5.9e5).is_some() && at(6.1e5).is_none());
        // Brought closer when far away, at the same visual angle.
        let far = at(4e5).unwrap();
        assert!(far.position.x < 4e5);
        assert!((far.radius / far.position.x - 300.0 / 4e5).abs() < 1e-12);
        // The eye in the middle of it.
        assert_eq!(at(10.0).map(|p| p.radius), Some(300.0));
    }

    #[test]
    fn shadows_only_while_near() {
        let r = Site::Harbor1.radius();
        assert!(casts_shadows(10.0, r, 6.5e-4) && casts_shadows(1500.0, r, 6.5e-4));
        assert!(!casts_shadows(r + SHADOW_LIMIT + 1.0, r, 6.5e-4));
        assert!(!casts_shadows(2000.0, r, 0.01));
    }

    /// Loaded before it can be seen as more than a few pixels, at 4K and the narrowest view.
    #[test]
    fn the_model_is_loaded_in_time() {
        assert!(wants_model(0.0) && wants_model(LOAD_RANGE) && !wants_model(LOAD_RANGE * 1.01));
        for site in Site::ALL {
            let pixels = 2.0 * site.radius() / LOAD_RANGE / (0.9 / 2160.0);
            assert!(pixels < 1.0, "{site:?}: {pixels}");
        }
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
        // Real time: the true course.
        let shown = spin.show(0.016, 1.0 + rate * 0.016, 0.016);
        assert!((shown - (1.0 + rate * 0.016)).abs() < 1e-12);
        // 1000x: at most tenfold.
        let fast = spin.show(16.016, 0.0, 0.016);
        assert!((fast - shown - rate * 0.16).abs() < 1e-12);
        // Pause stands still, going back jumps to the true angle.
        assert_eq!(spin.show(16.016, 0.0, 0.016), fast);
        assert_eq!(spin.show(0.0, 2.0, 0.016), 2.0);
    }
}
