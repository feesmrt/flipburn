//! The built-in docking helper flies round every station to every port without any ship touching
//! a part of the station, from starts behind it, beside it and at other ports. Checked against the
//! vertices of the station models and the hull of the ship.

mod common;
// The reader serves the tests of the models too, which use more of it.
#[allow(dead_code)]
#[path = "common/station_model.rs"]
mod station_model;

use mission::{
    docking::{
        pilot::{self, Part},
        program::{inputs, view},
    },
    scene::from_scene,
    station::Site,
};
use sim::{
    G0, Mode, ShipId, State, Station, Vec3, Vessel,
    docking::{Docking, Touch},
    ship::Ship,
    time::from_date,
};
use station_model::read;
use std::collections::HashMap;

/// Side of a cell of the vertex grid, m.
const CELL: f64 = 20.0;

/// The vertices of a station in its frame, in cells.
struct Cloud(HashMap<[i32; 3], Vec<Vec3>>);

fn cell(p: Vec3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|x| (x / CELL).floor() as i32)
}

impl Cloud {
    fn of(site: Site) -> Self {
        let model = read(site.file(), if site.ring().is_some() { "hub.ring" } else { "no ring" });
        let mut cells: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
        let mut kept = HashMap::new();
        for &(p, turning) in &model.points {
            let p = from_scene(p);
            // The ring at every angle it can have.
            let turns = if turning { 72 } else { 1 };
            for k in 0..turns {
                let p = match site.ring() {
                    Some(centre) if turning => {
                        let (s, c) = (f64::from(k) * 5f64.to_radians()).sin_cos();
                        let o = p - centre;
                        centre + Vec3::new(o.x, o.y * c - o.z * s, o.y * s + o.z * c)
                    }
                    _ => p,
                };
                // One vertex for every half metre is plenty.
                kept.entry([p.x, p.y, p.z].map(|x| (2.0 * x).round() as i64)).or_insert(p);
            }
        }
        for p in kept.into_values() {
            cells.entry(cell(p)).or_default().push(p);
        }
        Self(cells)
    }

    /// A vertex inside the hull of the ship, if any.
    fn inside(&self, docking: &Docking, vessel: &Vessel) -> Option<Vec3> {
        let (centre, _) = pilot::place(docking, vessel);
        let turn = docking.station.attitude(vessel.state().t).inverse() * vessel.attitude();
        let back = turn.inverse();
        let hull = &docking.ship.spec().hull;
        let reach = hull.reach();
        let low = cell(centre - Vec3::new(reach, reach, reach));
        let high = cell(centre + Vec3::new(reach, reach, reach));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    let points = self.0.get(&[x, y, z]).map_or(&[][..], Vec::as_slice);
                    for &p in points {
                        let off = p - centre;
                        if off.length() <= reach && hull.contains(back.rotate(off)) {
                            // The collar of the port itself reaches into the hull of a
                            // docked ship, up to 5 m from the middle of the port.
                            if (p - docking.port.position).length() > 5.5 {
                                return Some(p);
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

/// A ship resting at `centre` in the station frame, turned well away from the docked attitude.
fn ship_at(site: Site, port: usize, ship: ShipId, centre: Vec3) -> (Vessel, Docking) {
    let t = from_date(2035, 9, 10);
    let station = Station::circular(
        site.body(),
        t,
        site.orbit_radius(),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    );
    let docking = Docking { station, port: site.ports()[port], align: true, ship };
    let frame = station.attitude(t);
    let home = station.state(t);
    let state = State { t, pos: home.pos + frame.rotate(centre), vel: home.vel };
    let mut vessel = Vessel::new(state, Ship::new(ship), 0.3 * G0);
    vessel.set_attitude(docking.attitude(t));
    vessel.set_mode(Mode::Manual);
    vessel.set_docking(Some(docking));
    (vessel, docking)
}

/// Flies the approach and the last metres; the seconds it took.
fn dock(cloud: &Cloud, vessel: &mut Vessel, mut docking: Docking, case: &str) -> f64 {
    let mut part = Some(Part::Round);
    let mut steps = 0u32;
    loop {
        if let Some(now) = part {
            match pilot::approach(&docking, vessel, now) {
                Some((input, next)) => {
                    vessel.set_input(input);
                    part = Some(next);
                }
                None => part = None,
            }
        }
        if part.is_none() {
            let seen = view(&docking, vessel, None, 0.0);
            let order = pilot::last_metres(&seen);
            vessel.set_input(inputs(order, &docking, vessel));
        }
        docking = vessel.docking().unwrap_or(docking);
        vessel.advance_to(vessel.ticks() + vessel.step_ticks());
        steps += 1;
        match vessel.touch().map(|t| t.1) {
            Some(Touch::Docked) => return f64::from(steps) / 8.0,
            Some(other) => panic!("{case}: {other:?}"),
            None => {}
        }
        assert!(vessel.impact().is_none(), "{case}: impact");
        // At 10 m/s the ship moves 5 m in half a second, less than it is thick.
        if steps.is_multiple_of(4)
            && let Some(p) = cloud.inside(&docking, vessel)
        {
            let (centre, _) = pilot::place(&docking, vessel);
            panic!("{case}: touches the station at {p:?}, ship at {centre:?}, {part:?}");
        }
        assert!(steps < 8 * 1800, "{case}: not docked, at {:?}", pilot::place(&docking, vessel).0);
    }
}

fn all_ports(site: Site) {
    let cloud = Cloud::of(site);
    let mut longest = 0.0f64;
    for &ship in ShipId::ALL {
        for (number, port) in site.ports().iter().enumerate() {
            let (_, probe) = ship_at(site, number, ship, Vec3::ZERO);
            let far = pilot::clear_radius(&probe) + 150.0;
            let mut starts = vec![
                port.axis * -far,
                port.axis * far,
                port.nose * far,
                port.nose * -far,
                port.nose.cross(port.axis) * far,
                port.nose.cross(port.axis) * -far,
                // A little way off beside the station, and 3 km behind it as a flight ends.
                (port.nose - port.axis).normalize() * (far - 100.0),
                Vec3::new(-3000.0, 0.0, 0.0),
            ];
            // From just outside every other port.
            for (other, _) in site.ports().iter().enumerate() {
                let (_, d) = ship_at(site, other, ship, Vec3::ZERO);
                starts.push(pilot::docked_centre(&d) + d.port.axis * 25.0);
            }
            for (i, &start) in starts.iter().enumerate() {
                let case = format!("{site:?} port {number} {ship:?} start {i} {start:?}");
                let (mut vessel, docking) = ship_at(site, number, ship, start);
                longest = longest.max(dock(&cloud, &mut vessel, docking, &case));
            }
        }
    }
    println!("{site:?}: longest {longest} s");
}

#[test]
fn harbor_1() {
    all_ports(Site::Harbor1);
}

#[test]
fn depot_2() {
    all_ports(Site::Depot2);
}

#[test]
fn ceres_port() {
    all_ports(Site::CeresPort);
}

#[test]
fn vesta_post() {
    all_ports(Site::VestaPost);
}
