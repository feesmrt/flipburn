//! Was zum Spielstand gehört, aber nicht zum Flug: Ansicht, Kamera und
//! Kartenausschnitt. Die Datei ist fremde Eingabe: Unsinn wird zur Vorgabe.

use crate::{
    Focus, MapView,
    flight::date_in_range,
    scene::{CameraMode, OrbitCamera},
    screen::ViewKind,
    view::{MAX_METRES_PER_PIXEL, MIN_METRES_PER_PIXEL},
};
use serde_json::{Value, json};
use sim::Body;

/// Weiter draußen ist nichts zu sehen, in m.
const FAR: f64 = 1e15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub view: ViewKind,
    pub orbit: OrbitCamera,
    pub camera: CameraMode,
    pub map: MapView,
    /// `None`: frei verschoben.
    pub focus: Option<Focus>,
}

/// Was in der Liste der Stände über den Flug steht. Den Text dazu gibt es erst
/// beim Anzeigen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// Stand der Uhr in s seit J2000.
    pub date: f64,
    pub destination: Body,
}

pub fn to_json(look: &Look, label: Label) -> Value {
    let Look { view, orbit, camera, map, focus } = *look;
    let focus = focus.map(|f| match f {
        Focus::Ship => "ship".to_string(),
        Focus::Body(body) => format!("{body:?}"),
    });
    json!({
        "view": if view == ViewKind::Map { "map" } else { "ship" },
        "camera": if camera == CameraMode::Cockpit { "cockpit" } else { "orbit" },
        "yaw": orbit.yaw,
        "pitch": orbit.pitch,
        "distance": orbit.distance,
        "center": [map.center.x, map.center.y, map.center.z],
        "scale": map.metres_per_pixel,
        "focus": focus,
        "date": label.date,
        "destination": format!("{:?}", label.destination),
    })
}

/// `None`, wenn die Angaben fehlen oder nicht taugen.
pub fn label(v: &Value) -> Option<Label> {
    let date = v["date"].as_f64().filter(|&t| date_in_range(t))?;
    let name = v["destination"].as_str()?;
    let destination = Body::ALL.into_iter().find(|b| format!("{b:?}") == name)?;
    Some(Label { date, destination })
}

pub fn read(v: &Value, fallback: Look) -> Look {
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
        _ => {}
    }
    look.orbit.yaw = number(&v["yaw"]).unwrap_or(look.orbit.yaw);
    look.orbit.pitch = number(&v["pitch"]).unwrap_or(look.orbit.pitch);
    look.orbit.distance = number(&v["distance"]).unwrap_or(look.orbit.distance);
    // Ohne Weg und ohne Schritt bleiben nur die Grenzen.
    look.orbit.drag(0.0, 0.0);
    look.orbit.zoom(0.0);
    let center: Vec<f64> = (0..3).filter_map(|i| number(&v["center"][i])).collect();
    if let [x, y, z] = center[..]
        && [x, y, z].iter().all(|c| c.abs() <= FAR)
    {
        (look.map.center.x, look.map.center.y, look.map.center.z) = (x, y, z);
    }
    if let Some(scale) = number(&v["scale"]).filter(|&s| s > 0.0) {
        look.map.metres_per_pixel = scale.clamp(MIN_METRES_PER_PIXEL, MAX_METRES_PER_PIXEL);
    }
    match &v["focus"] {
        Value::Null if v.get("focus").is_some() => look.focus = None,
        Value::String(name) if name == "ship" => look.focus = Some(Focus::Ship),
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
    use sim::Vec3;

    fn fallback() -> Look {
        Look {
            view: ViewKind::Ship,
            orbit: OrbitCamera::default(),
            camera: CameraMode::Orbit,
            map: MapView { center: Vec3::ZERO, metres_per_pixel: 1e6 },
            focus: Some(Focus::Body(Body::Sun)),
        }
    }

    #[test]
    fn a_look_comes_back() {
        let look = Look {
            view: ViewKind::Map,
            orbit: OrbitCamera { yaw: 2.5, pitch: -0.4, distance: 750.0 },
            camera: CameraMode::Cockpit,
            map: MapView { center: Vec3::new(1.5e11, -2e10, 3.0), metres_per_pixel: 5e8 },
            focus: None,
        };
        let flight = Label { date: 1.0e9, destination: Body::Mars };
        let json = to_json(&look, flight);
        assert_eq!(read(&json, fallback()), look);
        assert_eq!(label(&json), Some(flight));
        for focus in [Some(Focus::Ship), Some(Focus::Body(Body::Mars))] {
            let look = Look { focus, ..look };
            assert_eq!(read(&to_json(&look, flight), fallback()).focus, focus);
        }
    }

    #[test]
    fn nonsense_becomes_the_default_and_numbers_are_limited() {
        for v in [
            Value::Null,
            json!([1, 2]),
            json!({ "view": 3, "yaw": "x", "center": [1e99, 0, 0], "scale": -1, "focus": "Pluto" }),
        ] {
            assert_eq!(read(&v, fallback()), fallback(), "{v}");
        }
        let look = read(&json!({ "distance": 1e30, "pitch": 9.0, "scale": 1e99 }), fallback());
        assert_eq!(look.orbit.distance, crate::scene::MAX_DISTANCE);
        assert!(look.orbit.pitch < 1.6);
        assert_eq!(look.map.metres_per_pixel, MAX_METRES_PER_PIXEL);
    }
}
