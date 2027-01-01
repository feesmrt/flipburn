//! What the pilot sees of the chosen dock while on the way in ([`Voyage::approach`]): the marks of
//! the port, prograde and retrograde in the 3D view ([`marks`]) and in the disc ([`heading`]), the
//! rings along the approach axis ([`rings`]), the hatch camera and the choice of a port with the
//! mouse ([`pick`]).
//!
//! "Body frame" is that of the ship, with the origin in its centre of mass. The speed everything
//! here uses is that of the centre ([`Relative::velocity`]), so that turning on the spot changes
//! nothing.

use super::{cross, in_disc};
use crate::{
    Voyage, hud,
    scene::{CameraMode, HATCH_EYE},
    station,
};
use sim::{Vec3, docking::Relative};

/// Below this speed relative to the station, in m/s, the ship counts as at rest.
pub const QUIET: f64 = 0.02;
/// Distances of the rings from the port along its axis, in m.
pub const RINGS: [f64; 7] = [5.0, 10.0, 20.0, 40.0, 80.0, 160.0, 320.0];
/// A click this close to a port mark chooses the port, in logical pixels.
pub const PICK: f64 = 14.0;
/// The eye of the hatch camera stays this far in front of the port, in m,
const EYE_SHORT: f64 = 0.3;
/// but never closer to the hatch than this.
const EYE_LEAST: f64 = 0.05;
/// Radius of the funnel right at the port, in m,
const FUNNEL: f64 = 3.0;
/// and how much it widens per metre of distance.
const WIDENING: f64 = 0.05;
/// At this distance from the port a ring is half as bright as right at it, in m.
const FADE: f64 = 150.0;

/// "Dock 2" for the port with index `port`, the same in both languages.
pub fn dock_name(port: usize) -> &'static str {
    ["Dock 1", "Dock 2", "Dock 3", "Dock 4"].get(port).copied().unwrap_or("Dock")
}

/// The label of the port's mark, "Dock 2 · 28 m".
pub fn dock_label(port: usize, r: &Relative) -> String {
    let metres = r.offset.length();
    let distance = if metres < 999.5 {
        format!("{} m", hud::decimal(metres, usize::from(metres < 9.95)))
    } else {
        station::distance_text(metres)
    };
    format!("{} · {distance}", dock_name(port))
}

/// The points of the 3D view, body frame in m. They are places and not directions: so prograde lies
/// on the port from every camera exactly when the straight way of the hatch meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marks {
    /// The chosen port.
    pub port: Vec3,
    /// As far from the hatch as the port, in the direction of motion; `None` at rest.
    pub prograde: Option<Vec3>,
    /// The same against the motion.
    pub retrograde: Option<Vec3>,
}

/// The marks of the 3D view for the state `r` of hatch and port.
pub fn marks(r: &Relative) -> Marks {
    let hatch = r.ship.spec().hatch.position;
    let speed = r.velocity.length();
    let ahead = (speed >= QUIET).then(|| r.velocity * (r.offset.length() / speed));
    Marks {
        port: hatch + r.offset,
        prograde: ahead.map(|a| hatch + a),
        retrograde: ahead.map(|a| hatch - a),
    }
}

/// The mark of the motion in the docking display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heading {
    /// Position in the disc, in the scale of the cross.
    pub pos: [f64; 2],
    /// The ship moves away from the port: the mark is where the way back passes.
    pub retrograde: bool,
}

/// Where the hatch passes the plane of the port, seen from the hatch and drawn like the cross: on
/// the cross means it meets the port. Without closing speed the mark sits at the rim in the
/// direction of the drift.
pub fn heading(r: &Relative) -> Option<Heading> {
    if r.velocity.length() < QUIET {
        return None;
    }
    let closing = -r.velocity.dot(r.axis);
    let side = r.velocity + r.axis * closing;
    if closing.abs() < QUIET {
        return Some(Heading { pos: in_disc(side, 1.0), retrograde: false });
    }
    // Time until the plane is reached; negative: it lies on the way back.
    let time = r.along / closing;
    Some(Heading { pos: cross(side * time), retrograde: time < 0.0 })
}

/// One ring on the axis of the port.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Middle, body frame in m.
    pub center: Vec3,
    /// The port axis, body frame.
    pub axis: Vec3,
    /// Radius in m.
    pub radius: f64,
    /// The hatch is inside the funnel.
    pub inside: bool,
    /// 1 right at the port, less further out.
    pub brightness: f64,
}

/// The rings between the hatch and the port; none behind the port.
pub fn rings(r: &Relative) -> impl Iterator<Item = Ring> {
    let inside = r.aside.length() <= FUNNEL + WIDENING * r.along;
    let r = *r;
    let hatch = r.ship.spec().hatch.position;
    RINGS.into_iter().filter(move |&d| d < r.along).map(move |d| Ring {
        center: hatch + r.offset + r.axis * d,
        axis: r.axis,
        radius: FUNNEL + WIDENING * d,
        inside,
        brightness: FADE / (FADE + d),
    })
}

/// Every port of the station, in the order of [`crate::station::Site::ports`], as a vector from the
/// centre of the ship in the ecliptic frame, m; empty unless docking.
pub fn ports(voyage: &Voyage) -> Vec<Vec3> {
    let Some(site) = voyage.dock_site() else { return Vec::new() };
    let ship = voyage.render_state().0;
    let station = voyage.station(site);
    // Relative to the body: heliocentric metres are coarse.
    let (center, _) = station.relative(ship.t);
    let from = ship.pos - site.body().state(ship.t).pos;
    let turn = station.attitude(ship.t);
    site.ports().iter().map(|p| center + turn.rotate(p.position) - from).collect()
}

/// How far outside the hatch the eye of its camera is, `along` m in front of the port. Right
/// before the port it draws back, otherwise it would pass through the port ahead of the hatch and
/// the port and its mark would be behind it.
pub fn hatch_eye(along: f64) -> f64 {
    (along - EYE_SHORT).clamp(EYE_LEAST, HATCH_EYE)
}

/// The camera after switching between outside and hatch.
pub fn toggle_hatch(mode: CameraMode) -> CameraMode {
    if mode == CameraMode::Hatch { CameraMode::Orbit } else { CameraMode::Hatch }
}

/// The camera that may still be used: the hatch camera only on the way in and in fine control
/// ([`Voyage::hatch_view`]), so docking, a crash, leaving the mode, a restart and loading lead
/// outside by themselves.
pub fn allowed(mode: CameraMode, voyage: &Voyage) -> CameraMode {
    if mode == CameraMode::Hatch && !voyage.hatch_view() { CameraMode::Orbit } else { mode }
}

/// The port whose mark is closest to the click at `at`, within [`PICK`]. `marks` holds port index
/// and place on the screen.
pub fn pick(marks: &[(usize, [f64; 2])], at: [f64; 2]) -> Option<usize> {
    let away = |m: &(usize, [f64; 2])| (m.1[0] - at[0]).hypot(m.1[1] - at[1]);
    let near = marks.iter().filter(|m| away(m) <= PICK);
    near.min_by(|a, b| away(a).total_cmp(&away(b))).map(|m| m.0)
}
