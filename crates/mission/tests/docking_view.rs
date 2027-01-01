//! What the pilot sees of the chosen dock: marks in the 3D view and the disc, hatch camera, rings,
//! target readout and the choice of a port.

use lang::Lang;
use mission::{
    Controls, Destination, Flight, FlightConfig, Voyage,
    docking::{self, keys, view},
    hud,
    scene::{CameraMode, OrbitCamera, from_scene, project_marker, to_scene},
    screen::Click,
    station::Site,
    voyage::SEVEN_HINT,
};
use serde_json::json;
use sim::{
    Aim, Body, Quat, ShipId, Vec3,
    attitude::NOSE,
    docking::Docking,
    docking::HATCH,
    time::{DAY, from_date},
};

fn voyage() -> Voyage {
    voyage_after(0)
}

/// A voyage that starts `days` days later.
fn voyage_after(days: u32) -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10) + f64::from(days) * DAY,
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::new(Flight::new(config).unwrap())
}

fn array(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Where the ship is put, in the frame of the station.
#[derive(Clone, Copy)]
struct At {
    site: Site,
    port: usize,
    /// Distance of the hatch in front of the port, m.
    along: f64,
    /// Offset of the hatch from the axis, m; only the part across the axis counts.
    aside: Vec3,
}

const START: At = At { site: Site::Harbor1, port: 0, along: 100.0, aside: Vec3::ZERO };

impl At {
    fn axis(self) -> Vec3 {
        self.site.ports()[self.port].axis
    }

    /// From the port to the hatch, station frame.
    fn hatch(self) -> Vec3 {
        let axis = self.axis();
        axis * self.along + self.aside - axis * self.aside.dot(axis)
    }

    /// A ship lined up with the port, at this place, with the velocity `velocity` of its centre
    /// against the station (station frame).
    fn moving(self, velocity: Vec3) -> Voyage {
        self.moving_in(voyage(), velocity)
    }

    /// The same in the voyage `v`.
    fn moving_in(self, mut v: Voyage, velocity: Vec3) -> Voyage {
        v.toggle_docking();
        let station = v.station(self.site);
        let port = self.site.ports()[self.port];
        let t = v.render_state().0.t;
        let turn = station.attitude(t);
        let attitude = Docking { station, port, align: false, ship: ShipId::Kestrel }.attitude(t);
        let pos = station.state(t).pos + turn.rotate(port.position + self.hatch())
            - attitude.rotate(HATCH.position);
        let mut json = v.to_json().unwrap();
        let ship = &mut json["vessel"];
        ship["pos"] = json!(array(pos));
        ship["vel"] = json!(array(station.state(t).vel + turn.rotate(velocity)));
        let Quat { w, x, y, z } = attitude;
        ship["attitude"] = json!([w, x, y, z]);
        ship["rates"] = json!([0.0, 0.0, 0.0]);
        ship["docking"] = json!({ "port": self.port, "align": false });
        if self.site != Site::Harbor1 {
            ship["docking"]["site"] = json!(format!("{:?}", self.site));
        }
        Voyage::from_json(&json).unwrap()
    }
}

/// The disc position of an offset in the body frame, computed here.
fn in_disc(v: Vec3) -> [f64; 2] {
    let flat = v.x.hypot(v.z);
    let radius = (flat / 500.0).min(1.0).powf(0.3);
    [-v.x / flat * radius, v.z / flat * radius]
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn all_ports() -> impl Iterator<Item = (Site, usize)> {
    Site::ALL.into_iter().flat_map(|s| (0..s.ports().len()).map(move |p| (s, p)))
}

fn places() -> impl Iterator<Item = At> {
    let asides =
        [Vec3::new(20.0, 0.0, 0.0), Vec3::new(-7.0, 11.0, 30.0), Vec3::new(0.0, -2.0, -90.0)];
    all_ports().flat_map(move |(site, port)| {
        asides.into_iter().zip([200.0, 30.0, 5.0]).map(move |(aside, along)| At {
            site,
            port,
            along,
            aside,
        })
    })
}

#[test]
fn a_straight_way_to_the_port_puts_prograde_on_it() {
    for at in places() {
        let velocity = at.hatch().normalize() * -0.8;
        let v = at.moving(velocity);
        let (_, r) = v.approach().unwrap();
        let marks = view::marks(&r);
        let prograde = marks.prograde.unwrap();
        assert!((prograde - marks.port).length() < 1e-3, "{prograde:?} {:?}", marks.port);
        let heading = view::heading(&r).unwrap();
        assert!(!heading.retrograde);
        assert!(apart(heading.pos, docking::cross(r.aside)) < 1e-3, "{heading:?}");
    }
}

/// Aimed 1 m beside the port: the marks are apart, by that metre and to that side.
#[test]
fn a_way_that_misses_shows_on_which_side() {
    for (site, port) in all_ports() {
        let at = At { site, port, along: 40.0, aside: Vec3::ZERO };
        // Across the axis of every port.
        let side = at.axis().cross(site.ports()[port].nose);
        let velocity = (side - at.hatch()).normalize() * 0.8;
        let v = at.moving(velocity);
        let (_, r) = v.approach().unwrap();
        let marks = view::marks(&r);
        let off = marks.prograde.unwrap() - marks.port;
        let (ship, attitude) = v.render_state();
        let turn = v.station(site).attitude(ship.t);
        let wanted = attitude.inverse().rotate(turn.rotate(side));
        assert!((off.length() - 1.0).abs() < 0.05, "{off:?}");
        assert!(off.normalize().dot(wanted.normalize()) > 0.99, "{off:?} {wanted:?}");
        let heading = view::heading(&r).unwrap();
        assert!(apart(heading.pos, in_disc(wanted)) < 1e-3, "{heading:?} {wanted:?}");
    }
}

/// Without the code's own geometry: the hatch carried on in a straight line, from the positions
/// of station and ship, and where that crosses the plane of the port.
#[test]
fn the_disc_mark_is_where_the_hatch_crosses_the_plane() {
    for at in places() {
        for velocity in
            [at.axis() * -0.5 + Vec3::new(0.1, -0.07, 0.09), at.axis() * 0.3 + Vec3::Z * 0.2]
        {
            let v = at.moving(velocity);
            let (ship, attitude) = v.render_state();
            let station = v.station(at.site);
            let turn = station.attitude(ship.t);
            let port = at.site.ports()[at.port];
            let there = station.state(ship.t);
            let hatch = ship.pos + attitude.rotate(HATCH.position);
            let point = there.pos + turn.rotate(port.position);
            let axis = turn.rotate(port.axis);
            let speed = ship.vel - there.vel;
            // (hatch + speed t - point) · axis = 0.
            let time = (point - hatch).dot(axis) / speed.dot(axis);
            let crossed = speed * time;
            let beside = crossed - axis * crossed.dot(axis);
            let heading = view::heading(&v.approach().unwrap().1).unwrap();
            let expected = in_disc(attitude.inverse().rotate(beside));
            assert!(apart(heading.pos, expected) < 2e-2, "{heading:?} {expected:?}");
            assert_eq!(heading.retrograde, time < 0.0);
        }
    }
}

#[test]
fn at_rest_and_turning_on_the_spot_there_are_no_marks() {
    for speed in [0.0, 0.019] {
        let v = START.moving(Vec3::Z * speed);
        let (_, r) = v.approach().unwrap();
        assert_eq!((view::marks(&r).prograde, view::heading(&r)), (None, None), "{speed}");
    }
    let (_, r) = START.moving(Vec3::Z * 0.021).approach().unwrap();
    assert!(view::marks(&r).prograde.is_some() && view::heading(&r).is_some());
    // The hatch swings when the ship turns, the centre does not move.
    let mut v = START.moving(Vec3::ZERO);
    v.toggle_pause();
    v.toggle_pause();
    let turn = Controls { rotate: Vec3::new(0.0, 0.0, 1.0), ..Controls::default() };
    v.control(Controls { rotate: Vec3::ZERO, ..turn }, 0.1);
    let mut json = v.to_json().unwrap();
    json["vessel"]["rates"] = json!([0.0, 0.0, 0.1]);
    let v = Voyage::from_json(&json).unwrap();
    let (_, r) = v.approach().unwrap();
    assert!(r.closing.hypot(r.drift) > 1.0, "{r:?}");
    assert_eq!((view::marks(&r).prograde, view::heading(&r)), (None, None));
}

#[test]
fn moving_away_shows_retrograde_and_sideways_the_rim() {
    let v = START.moving(START.axis() * 0.5 + Vec3::Z * 0.1);
    let (_, r) = v.approach().unwrap();
    assert!(view::heading(&r).unwrap().retrograde);
    let marks = view::marks(&r);
    let towards = |p: Vec3| (p - HATCH.position).dot(r.offset);
    assert!(towards(marks.retrograde.unwrap()) > 0.0 && towards(marks.prograde.unwrap()) < 0.0);

    let side = START.axis().cross(Site::Harbor1.ports()[0].nose);
    let (_, r) = START.moving(side * 0.5).approach().unwrap();
    let heading = view::heading(&r).unwrap();
    assert!(!heading.retrograde);
    assert!((heading.pos[0].hypot(heading.pos[1]) - 1.0).abs() < 1e-6, "{heading:?}");
}

/// Screen position (NDC) of a point of the body frame for the hatch camera.
fn seen(v: &Voyage, point: Vec3) -> [f64; 2] {
    let (_, attitude) = v.render_state();
    let pose = CameraMode::Hatch.pose(ShipId::Kestrel, &OrbitCamera::default(), attitude);
    let marker = project_marker(to_scene(attitude.rotate(point)) - pose.0, pose, 0.9, 16.0 / 9.0);
    assert!(marker.on_screen, "{point:?} {marker:?}");
    marker.ndc
}

#[test]
fn the_hatch_camera_looks_out_of_the_hatch() {
    let v = START.moving(Vec3::ZERO);
    let ahead = |x: f64, z: f64| HATCH.position + HATCH.axis * 20.0 + Vec3::new(x, 0.0, z);
    let middle = seen(&v, ahead(0.0, 0.0));
    assert!(middle[0].abs() < 1e-6 && middle[1].abs() < 1e-6, "{middle:?}");
    // The nose to the left and +Z up.
    let nose = seen(&v, ahead(NOSE.x, 0.0));
    assert!(nose[0] < -0.01 && nose[1].abs() < 1e-6, "{nose:?}");
    let up = seen(&v, ahead(0.0, 1.0));
    assert!(up[1] > 0.01 && up[0].abs() < 1e-6, "{up:?}");
    // Lined up in front of the port, the port is in the middle.
    let (_, r) = v.approach().unwrap();
    let port = seen(&v, view::marks(&r).port);
    assert!(port[0].abs() < 0.01 && port[1].abs() < 0.01, "{port:?}");
    // The eye is outside the hatch.
    let (_, attitude) = v.render_state();
    let eye = CameraMode::Hatch.pose(ShipId::Kestrel, &OrbitCamera::default(), attitude).0;
    let body = attitude.inverse().rotate(from_scene(eye));
    assert!((body - (HATCH.position + HATCH.axis * 0.5)).length() < 1e-9, "{body:?}");
}

/// Right before the port the eye draws back, so that the port stays in front of it.
#[test]
fn the_eye_stays_in_front_of_the_port() {
    assert_eq!((view::hatch_eye(200.0), view::hatch_eye(0.8)), (0.5, 0.5));
    for along in [0.7, 0.5, 0.3, 0.1] {
        let eye = view::hatch_eye(along);
        assert!(eye >= 0.05 && (eye < along || eye == 0.05), "{along} {eye}");
    }
}

/// The key on the rim of the disc and the side of the picture agree.
#[test]
fn what_is_on_the_side_of_a_key_appears_there() {
    let v = START.moving(Vec3::ZERO);
    let (_, attitude) = v.render_state();
    let station = v.station(Site::Harbor1);
    let t = v.render_state().0.t;
    // Move the ship so that the port is to the side of one key on the rim: J, L, I, K.
    for (key, offset) in [(0, NOSE), (1, -NOSE), (2, Vec3::Z), (3, -Vec3::Z)] {
        let aside = station.attitude(t).inverse().rotate(attitude.rotate(offset * -8.0));
        let moved = At { aside, ..START }.moving(Vec3::ZERO);
        let (_, r) = moved.approach().unwrap();
        let shown = docking::display(0, &r, 0.0, false, true);
        assert!(shown.keys[key], "{key} {:?}", shown.keys);
        let port = seen(&moved, view::marks(&r).port);
        let [axis, sign] = [[0.0, -1.0], [0.0, 1.0], [1.0, 1.0], [1.0, -1.0]][key];
        assert!(port[axis as usize] * sign > 0.05, "{key} {port:?}");
        assert!(shown.cross[axis as usize] * sign > 0.0, "{key} {:?}", shown.cross);
    }
}

#[test]
fn the_hatch_camera_is_only_for_the_way_in() {
    let stays = |v: &Voyage| view::allowed(CameraMode::Hatch, v);
    assert_eq!(view::toggle_hatch(CameraMode::Orbit), CameraMode::Hatch);
    assert_eq!(view::toggle_hatch(CameraMode::Hatch), CameraMode::Orbit);
    assert_eq!(stays(&voyage()), CameraMode::Orbit);
    let mut v = START.moving(Vec3::ZERO);
    assert_eq!(stays(&v), CameraMode::Hatch);
    // A loaded voyage in docking mode keeps it.
    let copy = Voyage::from_json(&v.to_json().unwrap()).unwrap();
    assert_eq!(stays(&copy), CameraMode::Hatch);
    v.toggle_docking();
    assert_eq!(stays(&v), CameraMode::Orbit);

    // Docking ends the way in.
    let mut v = At { along: 0.05, ..START }.moving(START.axis() * -0.2);
    for _ in 0..80 {
        v.advance(0.25);
    }
    assert!(v.docked() && v.approach().is_none() && v.docking().is_some());
    assert_eq!(stays(&v), CameraMode::Orbit);
    assert_eq!(view::allowed(CameraMode::Orbit, &v), CameraMode::Orbit);

    // So does a crash.
    let mut v = At { along: 3.0, ..START }.moving(START.axis() * -5.0);
    for _ in 0..20 {
        v.advance(0.25);
    }
    assert!(v.crash().is_some());
    assert_eq!(stays(&v), CameraMode::Orbit);
}

#[test]
fn rings_stand_between_the_hatch_and_the_port() {
    let rings = |along: f64, aside: Vec3| {
        let at = At { along, aside, ..START };
        let (_, r) = at.moving(Vec3::ZERO).approach().unwrap();
        (view::rings(&r).collect::<Vec<_>>(), r)
    };
    for (along, count) in [(500.0, 7), (30.0, 3), (3.0, 0), (-20.0, 0)] {
        let (all, r) = rings(along, Vec3::Z * 40.0);
        assert_eq!(all.len(), count, "{along}");
        for (ring, distance) in all.iter().zip(view::RINGS) {
            // On the axis of the port, `distance` in front of it.
            let from = ring.center - (HATCH.position + r.offset);
            assert!((from - r.axis * distance).length() < 1e-6, "{from:?}");
            assert!((ring.radius - (3.0 + 0.05 * distance)).abs() < 1e-9);
            assert!(ring.axis == r.axis && ring.brightness <= 1.0);
        }
        assert!(all.windows(2).all(|w| w[0].brightness > w[1].brightness));
    }
    // The funnel is 8 m wide at 100 m.
    let side = START.axis().cross(Site::Harbor1.ports()[0].nose);
    for (off, inside) in [(7.9, true), (8.1, false)] {
        let (all, _) = rings(100.0, side * off);
        assert!(all.iter().all(|r| r.inside == inside), "{off}");
    }
}

#[test]
fn a_click_on_a_mark_chooses_its_port() {
    let marks = [(0, [100.0, 100.0]), (2, [120.0, 100.0]), (3, [500.0, 80.0])];
    assert_eq!(view::pick(&marks, [103.0, 101.0]), Some(0));
    assert_eq!(view::pick(&marks, [112.0, 100.0]), Some(2));
    assert_eq!(view::pick(&marks, [500.0, 93.9]), Some(3));
    assert_eq!(view::pick(&marks, [500.0, 94.1]), None);
    assert_eq!(view::pick(&[], [0.0, 0.0]), None);

    let click = Click::at([100.0, 100.0]);
    assert_eq!(click.released([103.0, 102.0]), Some([103.0, 102.0]));
    assert_eq!(click.released([110.0, 100.0]), None);
    // Back where it started, it was still a drag.
    let mut drag = click;
    drag.moved([130.0, 100.0]);
    assert_eq!(drag.released([100.0, 100.0]), None);

    let mut v = START.moving(Vec3::ZERO);
    v.choose_dock(3);
    assert_eq!(v.approach().unwrap().0, 3);
    v.choose_dock(9);
    assert_eq!(v.approach().unwrap().0, 3);
    assert_eq!(view::ports(&v).len(), 4);
    assert!(view::ports(&voyage()).is_empty());
}

/// The ports as seen from the ship are those the docking state refers to.
#[test]
fn every_port_is_where_docking_has_it() {
    for site in Site::ALL {
        // Other ships use the docks too, and a taken one cannot be chosen.
        let free = (0..60).map(voyage_after).find(|v| v.ports_taken(site).is_empty());
        let mut v =
            At { site, ..START }.moving_in(free.expect("a day with every dock free"), Vec3::ZERO);
        for port in 0..site.ports().len() {
            v.choose_dock(port);
            let (_, r) = v.approach().unwrap();
            let attitude = v.render_state().1;
            let there = attitude.rotate(view::marks(&r).port);
            assert!((view::ports(&v)[port] - there).length() < 1e-3, "{site:?} {port}");
        }
    }
}

#[test]
fn only_7_aims_while_docking() {
    let mut v = voyage();
    v.toggle_manual();
    v.aim(Aim::Prograde);
    assert!(v.assist().is_some());
    v.toggle_docking();
    assert!(v.assist().is_none(), "switched off with the mode");
    for aim in [Aim::Prograde, Aim::Retrograde, Aim::Normal, Aim::AntiNormal, Aim::RadialOut] {
        v.aim(aim);
        assert_eq!((v.assist(), v.dock_aligned()), (None, false), "{aim:?}");
        assert_eq!(v.hint(), Some(SEVEN_HINT), "{aim:?}");
    }
    v.aim(Aim::Target);
    assert!(v.dock_aligned());
}

#[test]
fn the_readout_is_the_dock_on_the_way_in() {
    let side = START.axis().cross(Site::Harbor1.ports()[0].nose);
    let mut v = At { along: 28.0, ..START }.moving(side * 0.5);
    v.choose_dock(1);
    let i = hud::instruments(&v);
    assert_eq!(i.target.name, "Dock 2");
    assert_eq!(i.target.speed, "0,50 m/s");
    let (_, r) = v.approach().unwrap();
    assert_eq!(i.target.distance, i.docking.unwrap().distance);
    assert!(r.offset.length() > 20.0);
    lang::with(Lang::English, || assert_eq!(hud::instruments(&v).docking.unwrap().hatch, "HATCH"));
    v.toggle_docking();
    assert_eq!(hud::instruments(&v).target.name, "Mars");
}

/// The same key pushes differently in docking mode; the body vector reaches the ship.
#[test]
fn the_voyage_maps_the_thruster_keys() {
    let held = |key: keys::ThrusterKey| Controls {
        thrusters: keys::Held::of(|k| k == key),
        ..Controls::default()
    };
    let pushed = |v: &mut Voyage, key| {
        v.control(held(key), 0.0);
        v.vessel().input().translate
    };
    let mut v = voyage();
    v.toggle_manual();
    assert_eq!(pushed(&mut v, keys::ThrusterKey::J), Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(pushed(&mut v, keys::ThrusterKey::O), Vec3::new(0.0, 0.0, -1.0));
    v.toggle_docking();
    assert_eq!(pushed(&mut v, keys::ThrusterKey::J), Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(pushed(&mut v, keys::ThrusterKey::O), Vec3::new(0.0, -1.0, 0.0));
    v.toggle_docking();
    assert_eq!(pushed(&mut v, keys::ThrusterKey::I), Vec3::new(1.0, 0.0, 0.0));
}

/// The arrows exist only on the way in.
#[test]
fn arrows_only_on_the_way_in() {
    let none = keys::Held::default();
    assert!(keys::arrows(&voyage(), none).is_none());
    let v = START.moving(Vec3::ZERO);
    let held = keys::Held::of(|k| k == keys::ThrusterKey::I);
    let arrows = keys::arrows(&v, held).unwrap();
    for a in arrows {
        assert_eq!(a.direction, a.key.direction(true));
        assert_eq!(a.held, a.key == keys::ThrusterKey::I);
        // Lined up in the middle: only closer.
        assert_eq!(a.lit, a.key == keys::ThrusterKey::O, "{:?}", a.key);
    }
}
