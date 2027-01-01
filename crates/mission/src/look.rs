//! What belongs to a saved game but not to the flight: view, camera and map camera, plus the data
//! shown in the list of saves. It is read from and written to JSON. The file is foreign input:
//! nonsense becomes the default, numbers are kept within their limits. Camera distances are in
//! metres, angles in radians, map points heliocentric ecliptic.

use crate::station::Site;
use crate::{
    Destination, Focus,
    flight::date_in_range,
    map::Pose,
    scene::{CameraMode, OrbitCamera},
    screen::ViewKind,
};
use serde_json::{Value, json};
use sim::{Body, Vec3};

/// Further out there is nothing to see, in m.
const FAR: f64 = 1e15;

/// The view settings of a saved game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Ship view or map.
    pub view: ViewKind,
    /// Orbit camera of the ship view.
    pub orbit: OrbitCamera,
    /// Camera mode of the ship view.
    pub camera: CameraMode,
    /// Camera of the 3D map.
    pub map: Pose,
    /// `None`: the fixed point of the map camera.
    pub focus: Option<Focus>,
}

/// What the list of saves says about the flight. The text for it is only made when it is displayed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// Time of the clock in s since J2000.
    pub date: f64,
    /// Destination of the flight.
    pub destination: Destination,
}

/// The `look` and the `label` as one JSON object.
pub fn to_json(look: &Look, label: Label) -> Value {
    let Look { view, orbit, camera, map, focus } = *look;
    // Another ship is not kept: saves before them know no word for it.
    let focus = focus.filter(|f| !matches!(f, Focus::Traffic(_))).map(|f| match f {
        Focus::Ship => "ship".to_string(),
        // Harbor 1 keeps the name it had when it was the only one.
        Focus::Station(Site::Harbor1) => "station".to_string(),
        Focus::Station(Site::Depot2) => "depot".to_string(),
        Focus::Station(Site::CeresPort) => "ceres_port".to_string(),
        Focus::Station(Site::VestaPost) => "vesta_post".to_string(),
        Focus::Body(body) => format!("{body:?}"),
        Focus::Traffic(_) => String::new(),
    });
    let mut out = json!({
        "view": if view == ViewKind::Map { "map" } else { "ship" },
        "camera": match camera {
            CameraMode::Orbit => "orbit",
            CameraMode::Cockpit => "cockpit",
            CameraMode::Hatch => "hatch",
        },
        "yaw": orbit.yaw,
        "pitch": orbit.pitch,
        "distance": orbit.distance,
        "center": [map.point.x, map.point.y, map.point.z],
        "map": { "yaw": map.yaw, "pitch": map.pitch, "distance": map.distance },
        "focus": focus,
        "date": label.date,
    });
    write_destination(&mut out, label.destination);
    out
}

/// Writes the destination into `out`: the name of the planet, as older saves have it, and `planet`
/// where the planet itself is meant although it has a station.
pub(crate) fn write_destination(out: &mut Value, destination: Destination) {
    out["destination"] = json!(format!("{:?}", destination.body()));
    if let Destination::Field(_) = destination {
        out["field"] = json!(true);
    } else if destination != Destination::usual(destination.body()) {
        out["planet"] = json!(true);
    }
}

/// What [`write_destination`] wrote: without `planet` the station where there is one. `None` for a
/// body that does not exist or a damaged mark.
pub(crate) fn read_destination(v: &Value) -> Option<Destination> {
    let name = v["destination"].as_str()?;
    let body = Body::ALL.into_iter().find(|b| format!("{b:?}") == name)?;
    if let Some(mark) = v.get("field") {
        let field = crate::mining::FieldSite::at(body)?;
        return mark.as_bool().filter(|&f| f).map(|_| Destination::Field(field));
    }
    match v.get("planet") {
        None => Some(Destination::usual(body)),
        Some(mark) => mark.as_bool().map(|planet| {
            if planet { Destination::Planet(body) } else { Destination::usual(body) }
        }),
    }
}

/// `None` if the data is missing or unusable.
pub fn label(v: &Value) -> Option<Label> {
    let date = v["date"].as_f64().filter(|&t| date_in_range(t))?;
    let destination = read_destination(v)?;
    Some(Label { date, destination })
}

/// Reads a look from JSON; everything missing or unusable is taken from `fallback`. `closest`
/// is the least camera distance of the ship.
pub fn read(v: &Value, fallback: Look, closest: f64) -> Look {
    let mut look = fallback;
    let number = |value: &Value| value.as_f64().filter(|x| x.is_finite());
    match v["view"].as_str() {
        Some("map") => look.view = ViewKind::Map,
        Some("ship") => look.view = ViewKind::Ship,
        _ => {}
    }
    match v["camera"].as_str() {
        Some("cockpit") => look.camera = CameraMode::Cockpit,
        Some("orbit") => look.camera = CameraMode::Orbit,
        Some("hatch") => look.camera = CameraMode::Hatch,
        _ => {}
    }
    look.orbit.yaw = number(&v["yaw"]).unwrap_or(look.orbit.yaw);
    look.orbit.pitch = number(&v["pitch"]).unwrap_or(look.orbit.pitch);
    look.orbit.distance = number(&v["distance"]).unwrap_or(look.orbit.distance);
    // Without movement and without a step only the limits apply.
    look.orbit.drag(0.0, 0.0);
    look.orbit.zoom(0.0, closest);
    let center: Vec<f64> = (0..3).filter_map(|i| number(&v["center"][i])).collect();
    if let [x, y, z] = center[..]
        && [x, y, z].iter().all(|c| c.abs() <= FAR)
    {
        look.map.point = Vec3::new(x, y, z);
    }
    let map = &v["map"];
    if map.is_object() {
        look.map.yaw = number(&map["yaw"]).unwrap_or(look.map.yaw);
        look.map.pitch = number(&map["pitch"]).unwrap_or(look.map.pitch);
        look.map.distance = number(&map["distance"]).unwrap_or(look.map.distance);
    } else if let Some(scale) = number(&v["scale"]).filter(|&s| s > 0.0) {
        // Saves that hold the section of a flat map.
        look.map = Pose::from_flat(look.map.point, scale);
    }
    look.map = look.map.limited();
    match &v["focus"] {
        Value::Null if v.get("focus").is_some() => look.focus = None,
        Value::String(name) if name == "ship" => look.focus = Some(Focus::Ship),
        Value::String(name) if name == "station" => {
            look.focus = Some(Focus::Station(Site::Harbor1));
        }
        Value::String(name) if name == "depot" => look.focus = Some(Focus::Station(Site::Depot2)),
        Value::String(name) if name == "ceres_port" => {
            look.focus = Some(Focus::Station(Site::CeresPort));
        }
        Value::String(name) if name == "vesta_post" => {
            look.focus = Some(Focus::Station(Site::VestaPost));
        }
        Value::String(name) => {
            if let Some(body) = Body::ALL.into_iter().find(|b| format!("{b:?}") == *name) {
                look.focus = Some(Focus::Body(body));
            }
        }
        _ => {}
    }
    look
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MAX_DISTANCE;

    fn fallback() -> Look {
        Look {
            view: ViewKind::Ship,
            orbit: OrbitCamera::default(),
            camera: CameraMode::Orbit,
            map: Pose::default(),
            focus: Some(Focus::Body(Body::Sun)),
        }
    }

    #[test]
    fn a_look_comes_back() {
        let look = Look {
            view: ViewKind::Map,
            orbit: OrbitCamera { yaw: 2.5, pitch: -0.4, distance: 750.0 },
            camera: CameraMode::Cockpit,
            map: Pose {
                yaw: 1.0,
                pitch: -0.2,
                distance: 5e9,
                point: Vec3::new(1.5e11, -2e10, 3.0),
            },
            focus: None,
        };
        let flight = Label { date: 1.0e9, destination: Destination::usual(Body::Mars) };
        let json = to_json(&look, flight);
        assert_eq!(read(&json, fallback(), crate::scene::MIN_DISTANCE), look);
        assert_eq!(label(&json), Some(flight));
        let stations = Site::ALL.map(|s| Some(Focus::Station(s)));
        for focus in [Some(Focus::Ship), stations[0], stations[1], Some(Focus::Body(Body::Mars))] {
            let look = Look { focus, ..look };
            assert_eq!(
                read(&to_json(&look, flight), fallback(), crate::scene::MIN_DISTANCE).focus,
                focus
            );
        }
        for camera in [CameraMode::Orbit, CameraMode::Cockpit, CameraMode::Hatch] {
            let look = Look { camera, ..look };
            assert_eq!(read(&to_json(&look, flight), fallback(), crate::scene::MIN_DISTANCE), look);
        }
    }

    #[test]
    fn nonsense_becomes_the_default_and_numbers_are_limited() {
        for v in [
            Value::Null,
            json!([1, 2]),
            json!({ "view": 3, "yaw": "x", "center": [1e99, 0, 0], "scale": -1, "focus": "Pluto" }),
        ] {
            assert_eq!(read(&v, fallback(), crate::scene::MIN_DISTANCE), fallback(), "{v}");
        }
        let look = read(
            &json!({ "distance": 1e30, "pitch": 9.0, "scale": 1e99 }),
            fallback(),
            crate::scene::MIN_DISTANCE,
        );
        assert_eq!(look.orbit.distance, crate::scene::MAX_DISTANCE);
        assert!(look.orbit.pitch < 1.6);
        assert_eq!(look.map.distance, MAX_DISTANCE);
        let look = read(
            &json!({ "map": { "distance": 1.0, "pitch": 9.0 } }),
            fallback(),
            crate::scene::MIN_DISTANCE,
        );
        assert_eq!(look.map.distance, crate::map::MIN_DISTANCE);
        assert!(look.map.pitch < 1.6);
    }

    /// A save of the flat map loads: section and focus remain.
    #[test]
    fn a_flat_view_still_loads() {
        let old = json!({
            "view": "map", "camera": "orbit", "yaw": 0.5, "pitch": 0.2, "distance": 300.0,
            "center": [1.5e11, -2e10, 3.0], "scale": 5e8, "focus": null,
            "date": 1.0e9, "destination": "Mars",
        });
        let look = read(&old, fallback(), crate::scene::MIN_DISTANCE);
        assert_eq!((look.view, look.focus), (ViewKind::Map, None));
        assert_eq!(look.map.point, Vec3::new(1.5e11, -2e10, 3.0));
        // At 720 lines the section reached 360 pixels upwards.
        let half = look.map.distance * (0.5 * crate::map::FOV_Y).tan();
        assert!((half - 360.0 * 5e8).abs() < 1.0, "{half}");
        assert!(label(&old).is_some());
        let focused =
            read(&json!({ "scale": 1e3, "focus": "Mars" }), fallback(), crate::scene::MIN_DISTANCE);
        assert_eq!(focused.focus, Some(Focus::Body(Body::Mars)));
    }
}
