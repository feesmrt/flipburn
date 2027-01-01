//! Saves made while Ceres Port and Vesta Post still used the model of Depot 2: a ship docked there
//! loads and sits at the port of the station's own model.
//!
//! `data/saves-depot-model.json` was written by that version (the Kestrel docked at Ceres Port,
//! the Albatross at Vesta Post); never regenerate it.

use mission::{Voyage, station::Site};
use serde_json::Value;
use sim::Vec3;

const SAVES: &str = include_str!("data/saves-depot-model.json");

/// The hatch of the docked ship in the frame of the station, m.
fn hatch(v: &Voyage, site: Site) -> Vec3 {
    let (ship, attitude) = v.render_state();
    let station = v.station(site);
    let at = ship.pos + attitude.rotate(v.ship_id().spec().hatch.position);
    station.attitude(ship.t).inverse().rotate(at - station.state(ship.t).pos)
}

#[test]
fn a_ship_docked_at_a_former_port_sits_at_the_new_one() {
    let saves: Value = serde_json::from_str(SAVES).unwrap();
    for (key, site) in [("ceres", Site::CeresPort), ("vesta", Site::VestaPost)] {
        let mut v = Voyage::from_json(&saves[key]).unwrap();
        assert!(v.docked() && v.dock_site() == Some(site), "{key}");
        let port = site.ports()[v.docking().unwrap().0];
        let check = |v: &Voyage| {
            let off = (hatch(v, site) - port.position).length();
            assert!(off < 0.05, "{key}: {off} m from the port");
        };
        check(&v);
        // It stays there, and the new save loads as it is.
        for _ in 0..100 {
            v.advance(0.25);
        }
        check(&v);
        let again = Voyage::from_json(&v.to_json().unwrap()).unwrap();
        check(&again);
    }
}

/// A ship that is at neither port is still an error.
#[test]
fn a_ship_somewhere_else_does_not_load() {
    let saves: Value = serde_json::from_str(SAVES).unwrap();
    for key in ["ceres", "vesta"] {
        let mut save = saves[key].clone();
        let x = &mut save["vessel"]["pos"][0];
        *x = (x.as_f64().unwrap() + 3.0).into();
        assert!(Voyage::from_json(&save).is_err(), "{key}");
    }
}
