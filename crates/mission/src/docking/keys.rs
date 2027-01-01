//! The six thruster keys I J K L U O, the only source of what each of them does: input, the letters
//! on the rim of the docking disc, the arrows at the ship and the texts all use it.
//!
//! In docking mode and in fine control ([`Voyage::hatch_controls`]) they act like arrow keys, seen out of the hatch (nose on the left, +Z of the
//! ship up): I / K up / down, J / L left / right, O closer to the dock, U back. Otherwise, also in
//! the learning mode, I / K push forward / back, J / L left / right and U / O up / down. All
//! directions are in the body frame of the ship (nose +X, up +Z, hatch -Y).
//!
//! The arrows of the outside view ([`arrows`], [`shaft`]) show these directions at the ship.

use super::{Closing, behind, closing};
use crate::{
    Voyage,
    scene::{CameraMode, project_marker, to_scene},
    screen::ndc_to_pixel,
};
use sim::{
    Quat, Vec3,
    docking::{DOCK_ANGLE, DOCK_ASIDE, Relative},
};

/// A thruster key lights up when the offset along its direction exceeds this, in m,
const KEY_ASIDE: f64 = 0.35;
/// and this share of the whole offset in the disc: the main direction first.
const KEY_SHARE: f64 = 0.25;
/// Length of an arrow on the screen when seen from the side, as a share of the window height: it
/// grows and shrinks with the picture of the ship.
const ARROW: f64 = 0.13;
/// An arrow shorter than this on the screen points almost into the picture and is hidden.
const SHORTEST: f64 = 14.0;
/// Length of the two strokes of an arrow head in logical pixels.
const HEAD: f64 = 11.0;
/// The letter stands this far beyond the tip, in logical pixels.
const LETTER: f64 = 13.0;

/// One of the thruster keys, named by its place on a US keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrusterKey {
    /// Key I.
    I,
    /// Key J.
    J,
    /// Key K.
    K,
    /// Key L.
    L,
    /// Key U.
    U,
    /// Key O.
    O,
}

/// All six, in the order of [`Held`].
pub const KEYS: [ThrusterKey; 6] = [
    ThrusterKey::I,
    ThrusterKey::J,
    ThrusterKey::K,
    ThrusterKey::L,
    ThrusterKey::U,
    ThrusterKey::O,
];

/// The keys on the rim of the docking disc: left, right, top, bottom.
pub const RIM: [ThrusterKey; 4] = [ThrusterKey::J, ThrusterKey::L, ThrusterKey::I, ThrusterKey::K];

impl ThrusterKey {
    /// The letter on the key.
    pub fn letter(self) -> char {
        ['I', 'J', 'K', 'L', 'U', 'O'][self as usize]
    }

    /// Where the key pushes the ship: a unit vector of the body frame, in docking mode or outside
    /// of it.
    pub fn direction(self, docking: bool) -> Vec3 {
        let [x, y, z] = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::Z];
        match (self, docking) {
            (Self::I, false) => x,
            (Self::K, false) => -x,
            (Self::J, false) => y,
            (Self::L, false) => -y,
            (Self::U, false) => z,
            (Self::O, false) => -z,
            (Self::I, true) => z,
            (Self::K, true) => -z,
            (Self::J, true) => x,
            (Self::L, true) => -x,
            (Self::O, true) => -y,
            (Self::U, true) => y,
        }
    }
}

/// Which thruster keys are held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held([bool; 6]);

impl Held {
    /// The keys for which `down` says yes.
    pub fn of(down: impl Fn(ThrusterKey) -> bool) -> Self {
        Self(KEYS.map(down))
    }

    /// Whether this key is down.
    pub fn contains(self, key: ThrusterKey) -> bool {
        self.0[key as usize]
    }
}

/// The push of the held keys as a vector of the body frame, each axis -1 to 1; opposite keys
/// cancel.
pub fn translate(held: Held, docking: bool) -> Vec3 {
    let down = KEYS.into_iter().filter(|&k| held.contains(k));
    down.fold(Vec3::ZERO, |sum, k| sum + k.direction(docking))
}

/// Whether `key` leads towards the dock in docking mode: sideways and up or down towards the
/// approach axis; O once the ship is lined up and centred and the closing speed is safe; U never.
pub fn lit(key: ThrusterKey, r: &Relative) -> bool {
    let aside = r.aside;
    let least = KEY_ASIDE.max(KEY_SHARE * aside.x.hypot(aside.z));
    match key {
        ThrusterKey::I | ThrusterKey::J | ThrusterKey::K | ThrusterKey::L => {
            aside.dot(key.direction(true)) > least
        }
        ThrusterKey::O => {
            r.turn.length() <= DOCK_ANGLE
                && aside.length() <= DOCK_ASIDE
                && !behind(r)
                && closing(r) == Closing::Safe
        }
        ThrusterKey::U => false,
    }
}

/// One arrow at the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    /// The key it stands for.
    pub key: ThrusterKey,
    /// Where the key pushes, body frame.
    pub direction: Vec3,
    /// Drawn bright: the key leads towards the dock ([`lit`]); in fine control, which has none,
    /// every arrow.
    pub lit: bool,
    /// The key is down.
    pub held: bool,
}

/// Whether the arrows can be switched on and off now: in the outside view on the way into a dock
/// or in fine control, where they exist.
pub fn switchable(voyage: &Voyage, mode: CameraMode) -> bool {
    mode == CameraMode::Orbit && voyage.hatch_view()
}

/// The six arrows; none unless on the way into a dock ([`Voyage::approach`]) or in fine control.
pub fn arrows(voyage: &Voyage, held: Held) -> Option<[Arrow; 6]> {
    let r = voyage.approach().map(|a| a.1);
    voyage.hatch_view().then(|| {
        KEYS.map(|key| Arrow {
            key,
            direction: key.direction(true),
            lit: r.is_none_or(|r| lit(key, &r)),
            held: held.contains(key),
        })
    })
}

/// An arrow as drawn from a camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaft {
    /// Start in the middle of the ship, scene, m.
    pub from: Vec3,
    /// Tip, scene, m.
    pub tip: Vec3,
    /// Ends of the two strokes of the head, scene, m.
    pub barbs: [Vec3; 2],
    /// Where the middle of the key letter stands, logical pixels.
    pub letter: [f64; 2],
}

/// The arrow along `direction` (body frame) seen by the camera `pose` in a window of `window`
/// logical pixels, about the same size on the screen at any camera distance; `zoom` is the size of
/// the HUD, which the head and the letter follow.
/// `None` if it points almost into the picture.
pub fn shaft(
    direction: Vec3,
    attitude: Quat,
    pose: (Vec3, Quat),
    fov_y: f64,
    window: [f64; 2],
    zoom: f64,
) -> Option<Shaft> {
    let (eye, rotation) = pose;
    // Metres per logical pixel at the distance of the ship.
    let pixel = 2.0 * eye.length() * (0.5 * fov_y).tan() / window[1].max(1.0);
    let along = to_scene(attitude.rotate(direction));
    let tip = along * (ARROW * window[1] * pixel);
    let at = |p: Vec3| {
        let m = project_marker(p - eye, pose, fov_y, window[0] / window[1].max(1.0));
        m.on_screen.then(|| ndc_to_pixel(m.ndc, window))
    };
    let ([ax, ay], [bx, by]) = (at(Vec3::ZERO)?, at(tip)?);
    let length = (bx - ax).hypot(by - ay);
    if length < SHORTEST * zoom {
        return None;
    }
    let out = LETTER * zoom / length;
    let letter = [bx + (bx - ax) * out, by + (by - ay) * out];
    // Across the shaft as the camera sees it.
    let across = along.cross(rotation.rotate(Vec3::Z));
    let across = across * (1.0 / across.length().max(1e-9));
    let head = HEAD * zoom.min(window[1] / 600.0) * pixel;
    let barbs = [1.0, -1.0].map(|side| tip - along * head + across * (0.6 * head * side));
    Some(Shaft { from: Vec3::ZERO, tip, barbs, letter })
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::Z;

    fn held(keys: &[ThrusterKey]) -> Held {
        Held::of(|k| keys.contains(&k))
    }

    #[test]
    fn keys_push_like_arrow_keys_while_docking() {
        // Nose +X is on the left of the disc, +Z up, the hatch looks to -Y.
        for (key, normal, docking) in [
            (ThrusterKey::I, X, Z),
            (ThrusterKey::K, -X, -Z),
            (ThrusterKey::J, Y, X),
            (ThrusterKey::L, -Y, -X),
            (ThrusterKey::O, -Z, -Y),
            (ThrusterKey::U, Z, Y),
        ] {
            assert_eq!(translate(held(&[key]), false), normal, "{key:?}");
            assert_eq!(translate(held(&[key]), true), docking, "{key:?}");
        }
        for docking in [false, true] {
            assert_eq!(translate(Held::default(), docking), Vec3::ZERO);
            // Opposite keys cancel.
            assert_eq!(translate(Held::of(|_| true), docking), Vec3::ZERO);
        }
        assert_eq!(
            translate(held(&[ThrusterKey::J, ThrusterKey::I, ThrusterKey::O]), true),
            X - Y + Z
        );
        assert_eq!(KEYS.map(ThrusterKey::letter), ['I', 'J', 'K', 'L', 'U', 'O']);
    }

    fn relative(aside: Vec3, turn: f64, along: f64, closing: f64) -> Relative {
        Relative {
            ship: sim::ShipId::Kestrel,
            offset: Vec3::ZERO,
            along,
            aside,
            velocity: Vec3::ZERO,
            closing,
            drift: 0.0,
            turn: Vec3::Z * turn,
            axis: Y,
        }
    }

    #[test]
    fn lit_keys_lead_to_the_dock() {
        let lit_keys = |r: &Relative| KEYS.into_iter().filter(|&k| lit(k, r)).collect::<Vec<_>>();
        assert_eq!(lit_keys(&relative(X * 8.0, 0.0, 100.0, 0.0)), [ThrusterKey::J]);
        assert_eq!(lit_keys(&relative(-Z * 8.0, 0.0, 100.0, 0.0)), [ThrusterKey::K]);
        assert_eq!(
            lit_keys(&relative(Z * 8.0 - X * 8.0, 0.0, 100.0, 0.0)),
            [ThrusterKey::I, ThrusterKey::L]
        );
        // Centred and lined up: closer, unless it is already too fast.
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.0, 100.0, 0.5)), [ThrusterKey::O]);
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.0, 5.0, 0.2)), [ThrusterKey::O]);
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.0, 5.0, 0.5)), []);
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.0, 10.0, 3.0)), []);
        // Tilted or behind the port: not closer.
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.5, 100.0, 0.0)), []);
        assert_eq!(lit_keys(&relative(Vec3::ZERO, 0.0, -20.0, 0.0)), []);
    }

    #[test]
    fn an_arrow_keeps_its_size_and_hides_when_it_points_into_the_picture() {
        use crate::scene::{DOCK_VIEW, OrbitCamera, ship_orbit_pose};
        let attitude = Quat::from_axis_angle(Vec3::new(1.0, -2.0, 0.5), 2.0);
        let window = [1600.0, 900.0];
        let screen = |v: Vec3, pose: (Vec3, Quat)| {
            let m = project_marker(v - pose.0, pose, 0.9, 16.0 / 9.0);
            ndc_to_pixel(m.ndc, window)
        };
        // The window height 900 gives arrows of 117 px seen from the side.
        for distance in [60.0, 150.0, 5000.0] {
            let pose = ship_orbit_pose(&OrbitCamera { distance, ..DOCK_VIEW }, attitude);
            for key in KEYS {
                let s = shaft(key.direction(true), attitude, pose, 0.9, window, 1.0).unwrap();
                let (a, b) = (screen(s.from, pose), screen(s.tip, pose));
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                assert!((40.0..170.0).contains(&length), "{key:?} {distance}: {length}");
                let beyond = (s.letter[0] - a[0]).hypot(s.letter[1] - a[1]);
                assert!((beyond - length - LETTER).abs() < 1e-6, "{key:?}");
            }
        }
        // Straight out of the hatch: up and down stay, closer and back have no length.
        let ahead = OrbitCamera { yaw: 0.0, pitch: 0.0, distance: 150.0 };
        let pose = ship_orbit_pose(&ahead, attitude);
        let shown =
            |k: ThrusterKey| shaft(k.direction(true), attitude, pose, 0.9, window, 1.0).is_some();
        assert_eq!(KEYS.map(shown), [true, true, true, true, false, false]);
    }
}
