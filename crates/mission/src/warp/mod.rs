//! The warp gate of the proof of concept (`cargo run -p game -- warp`): where the gates stand
//! ([`gates`]) and the whole jump as a pure function of the time since it began
//! ([`Jump::sample`]). `game` only draws what a [`Moment`] says, so nothing depends on the frame
//! rate.
//!
//! What is real and what is invented is told in `docs/src/physics/warp.md`.
//!
//! # Frames
//!
//! A gate is a place on a circular orbit with a fixed orientation. In its frame ("local") +x is
//! the way through, +y is up and +z is to the right, as in the model of the ship: a ship whose
//! attitude is that of the gate flies straight through it. Positions are in metres from the
//! middle of the gate. The camera of a moment is given in the same frame.
//!
//! A jump begins in the frame of the gate it leaves; from [`FALL_END`] on everything is in the
//! frame of the gate it arrives at. At that instant the sky in front is the black hole alone, so
//! the change is not seen.

pub mod jump;
pub mod lens;
pub mod rings;
pub mod sky;

use crate::{
    Voyage,
    scene::{from_scene, quat_to_scene, slerp, to_scene},
    station::Site,
};
use sim::{Body, Quat, State, Station, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

// The times of the sequence in seconds, all in one place for tuning.

/// End of the glide into the gate.
pub const APPROACH_END: f64 = 4.5;
/// End of the spin-up; the black hole is born.
pub const SPIN_END: f64 = 9.0;
/// The hole has its full size.
pub const GROWN: f64 = 12.2;
/// The fall along the horizon begins.
pub const FALL_START: f64 = 12.3;
/// The window to the destination begins to open; the frame changes to the gate of arrival.
pub const FALL_END: f64 = 17.0;
/// The window covers everything: arrived.
pub const THROAT_END: f64 = 20.5;
/// The hole behind the ship is gone, the rings stand, the player has the ship back.
pub const END: f64 = 25.0;

/// Seconds in which the camera of the player goes over into that of the sequence.
const TAKE_OVER: f64 = 3.0;

/// Simulated seconds the jump takes, as ticks of 1/64 s of the clock.
pub const TICKS: u64 = (END * 64.0) as u64;

/// Where the ship waits for the hole, local.
pub const STOP: Vec3 = Vec3::new(-50.0, 0.0, 0.0);
/// Where the black hole forms, local.
pub const HOLE: Vec3 = Vec3::new(62.0, 0.0, 0.0);
/// Schwarzschild radius of the hole in front of the ship, m.
pub const HOLE_RADIUS: f64 = 15.0;
/// Schwarzschild radius of the hole that closes behind the ship, m.
const CLOSING_RADIUS: f64 = 15.0;
/// Where the ship appears beyond the gate of arrival and where it comes to rest, m along x.
const EMERGE: f64 = 460.0;
const REST: f64 = 520.0;
/// Inner and outer radius of the disc in Schwarzschild radii; 3 is the innermost stable orbit.
pub const DISC: [f64; 2] = [3.0, 7.0];

/// Furthest from a gate from which a jump starts, m.
pub const REACH: f64 = 3000.0;
/// Closest to the plane of the rings from which it starts, m.
const CLEAR: f64 = 250.0;
/// The start of the glide before the gate at the start of the mode, m.
pub const START: f64 = 600.0;
/// Distance of each station from its gate along the way through, and to the side, m.
const STATION_AHEAD: f64 = 2500.0;
const STATION_ASIDE: f64 = 1100.0;

/// A warp gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// The circular orbit of its middle.
    pub orbit: Station,
    /// From its frame to the ecliptic, as the attitude of a ship flying through.
    pub attitude: Quat,
}

impl Gate {
    /// A local offset as an ecliptic vector.
    pub fn world(&self, local: Vec3) -> Vec3 {
        self.attitude.rotate(from_scene(local))
    }

    /// An ecliptic offset from the middle in the frame of the gate.
    pub fn local(&self, world: Vec3) -> Vec3 {
        to_scene(self.attitude.inverse().rotate(world))
    }

    /// The same gate looked through from the other side.
    pub fn turned(&self) -> Self {
        let half = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), PI);
        Self { attitude: self.attitude * half, ..*self }
    }

    /// The rotation from local coordinates to the axes of the 3D scene.
    pub fn scene_rotation(&self) -> Quat {
        quat_to_scene(self.attitude)
    }

    /// Where a ship is that rests at `local` beside the gate at time `t`.
    pub fn place(&self, t: f64, local: Vec3) -> State {
        let middle = self.orbit.state(t);
        State { pos: middle.pos + self.world(local), ..middle }
    }
}

/// A gate near the station at `site` at time `t0`, with the way through pointing past the planet:
/// the planet stands `yaw` degrees to the right, and the station `aside` metres to the right.
fn near(station: Station, t0: f64, yaw: f64, pitch: f64, aside: f64) -> Gate {
    let body = station.body().state(t0);
    let there = station.state(t0);
    let north = Vec3::new(0.0, 0.0, 1.0);
    let down = (body.pos - there.pos).normalize();
    let turned = Quat::from_axis_angle(north, yaw.to_radians()).rotate(down);
    let side = turned.cross(north).normalize();
    let way = Quat::from_axis_angle(side, pitch.to_radians()).rotate(turned);
    let attitude = Quat::look_along(way, north);
    let right = attitude.rotate(Vec3::new(0.0, -1.0, 0.0));
    let middle = there.pos - way * STATION_AHEAD - right * aside;
    let radial = middle - body.pos;
    let along = there.vel - body.vel;
    let orbit = Station::circular(station.body(), t0, radial.length(), radial, along);
    Gate { orbit, attitude }
}

/// The two gates of the journey: beside Harbor 1 and beside Depot 2.
pub fn gates(voyage: &Voyage) -> [Gate; 2] {
    // The first flight of the journey, so that the gates never move with the player.
    let t0 = voyage.origin.plan.start.t;
    [
        near(voyage.station(Site::Harbor1), t0, 12.0, 3.0, -STATION_ASIDE),
        near(voyage.station(Site::Depot2), t0, 27.0, 3.0, STATION_ASIDE),
    ]
}

/// The planet beside gate `i` of [`gates`].
pub fn planet(i: usize) -> Body {
    if i == 0 { Body::Earth } else { Body::Mars }
}

/// Why no jump starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No gate within [`REACH`].
    TooFar,
    /// Too near the rings to line up.
    TooNear,
}

/// One jump.
#[derive(Clone, Copy, Debug)]
pub struct Jump {
    /// The gate left, turned so that the ship is on its near side.
    pub from: Gate,
    /// The gate arrived at.
    pub to: Gate,
    /// Both gates as they stand, by their index; the rings turn in these frames.
    pub gates: [Gate; 2],
    /// Index of the gate left and of the gate arrived at.
    pub legs: [usize; 2],
    /// Time of the clock at the start, s.
    pub t0: f64,
    /// Where the ship starts, local to `from`.
    start: Vec3,
    /// Attitude of the ship at the start relative to the gate.
    turn: Quat,
    /// The camera of the player at the start: eye from the ship and rotation, local to `from`.
    camera: (Vec3, Quat),
}

/// The camera of a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Position relative to the ship, local.
    pub eye: Vec3,
    /// Takes -z to the direction of view, local.
    pub rotation: Quat,
}

/// What bends the light. Directions are relative to the camera (x right, y up, -z ahead).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lensing {
    /// Direction to the middle of the hole.
    pub hole: Vec3,
    /// Distance to it in Schwarzschild radii; very large: no bending.
    pub distance: f64,
    /// Schwarzschild radius for placing things behind the hole, m.
    pub radius: f64,
    /// Normal of the disc.
    pub disc_normal: Vec3,
    /// Brightness of the disc, 0 to 1.
    pub disc: f64,
    /// Window to the destination: the coordinate `l` of the wormhole and its opacity.
    pub window: Option<(f64, f64)>,
    /// How much of the light from around the hole is taken from the picture of the scene; the
    /// rest comes from the sky alone.
    pub own_screen: f64,
    /// Speed of the fall as a share of the speed of light, for the shift of colours.
    pub beta: f64,
    /// Factor of the brightness, the flicker of the fall.
    pub flicker: f64,
    /// Everything nearer to the camera than this is in front and not bent, m.
    pub front: f64,
}

impl Lensing {
    /// No bending at all.
    pub const NONE: Self = Self {
        hole: Vec3::new(0.0, 0.0, -1.0),
        distance: f64::INFINITY,
        radius: 0.0,
        disc_normal: Vec3::new(0.0, 1.0, 0.0),
        disc: 0.0,
        window: None,
        own_screen: 1.0,
        beta: 0.0,
        flicker: 1.0,
        front: 0.0,
    };
}

/// Everything the picture needs at one instant of a jump.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Already in the frame of the gate of arrival.
    pub arrived: bool,
    /// Ship, local.
    pub ship: Vec3,
    /// Attitude of the ship relative to the gate.
    pub turn: Quat,
    /// The camera.
    pub camera: Camera,
    /// How far the rings of the gate left have flown apart and vanished, 0 to 1.
    pub dissolved: f64,
    /// Angle of each ring about its axis, radians.
    pub rings: [f64; 3],
    /// Their rates, rad/s.
    pub rates: [f64; 3],
    /// Brightness of the lights of the gate, 0 to 1.
    pub power: f64,
    /// Strength of the arcs towards the middle, 0 to 1.
    pub arcs: f64,
    /// The lens.
    pub lensing: Lensing,
    /// Share of the light of the destination, 0 to 1.
    pub light: f64,
    /// Push of the thrusters along the nose, -1 to 1.
    pub push: f64,
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Starts and ends with no speed and no acceleration.
fn smoother(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// A smooth curve through `keys` of time and values (Hermite with the slopes of the neighbours).
fn spline<const N: usize>(keys: &[(f64, [f64; N])], t: f64) -> [f64; N] {
    let n = keys.len();
    let t = t.clamp(keys[0].0, keys[n - 1].0);
    let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(n - 2);
    let (t0, p0) = keys[i];
    let (t1, p1) = keys[i + 1];
    let slope = |i: usize, c: usize| {
        if i == 0 || i == n - 1 {
            return 0.0;
        }
        let before = keys[i].1[c] - keys[i - 1].1[c];
        let after = keys[i + 1].1[c] - keys[i].1[c];
        // Flat at turning points, so that nothing overshoots.
        if before * after <= 0.0 {
            return 0.0;
        }
        (keys[i + 1].1[c] - keys[i - 1].1[c]) / (keys[i + 1].0 - keys[i - 1].0)
    };
    let h = t1 - t0;
    let s = (t - t0) / h;
    let (s2, s3) = (s * s, s * s * s);
    std::array::from_fn(|c| {
        (2.0 * s3 - 3.0 * s2 + 1.0) * p0[c]
            + (s3 - 2.0 * s2 + s) * h * slope(i, c)
            + (-2.0 * s3 + 3.0 * s2) * p1[c]
            + (s3 - s2) * h * slope(i + 1, c)
    })
}

/// Camera of the script: time, then the eye relative to the ship, the point looked at relative to
/// the ship, and the roll in degrees.
const CAMERA: [(f64, [f64; 7]); 15] = [
    (0.0, [-300.0, 85.0, -210.0, 70.0, 0.0, 0.0, 0.0]),
    (2.6, [-300.0, 85.0, -210.0, 70.0, 0.0, 0.0, 0.0]),
    (4.5, [-345.0, 100.0, -225.0, 60.0, 0.0, 0.0, 0.0]),
    (6.8, [-250.0, 170.0, -330.0, 35.0, 0.0, 0.0, 0.0]),
    (9.0, [-330.0, 165.0, -130.0, 90.0, 0.0, 0.0, 0.0]),
    (10.6, [-285.0, 140.0, -55.0, 112.0, -4.0, 0.0, 0.0]),
    (12.4, [-262.0, 100.0, -20.0, 112.0, 6.0, 0.0, 0.0]),
    (14.4, [-215.0, 52.0, 8.0, 100.0, 27.0, 0.0, 9.0]),
    (16.0, [-196.0, 44.0, -6.0, 100.0, 30.0, 0.0, 14.0]),
    (18.2, [-205.0, 40.0, 0.0, 100.0, 27.0, 0.0, 0.0]),
    (20.6, [-230.0, 34.0, 0.0, 100.0, 22.0, 0.0, 0.0]),
    (21.9, [-430.0, 140.0, -260.0, 0.0, 10.0, 0.0, 6.0]),
    (23.2, [-620.0, 175.0, -380.0, -60.0, 0.0, 0.0, 2.0]),
    (24.4, [-720.0, 165.0, -390.0, 0.0, 0.0, 0.0, 0.0]),
    (25.0, [-725.0, 165.0, -392.0, 0.0, 0.0, 0.0, 0.0]),
];

/// The scripted hole of the fall: time, then the distance in Schwarzschild radii and its place in
/// the picture (degrees to the right and up).
const FALL: [(f64, [f64; 3]); 7] = [
    (12.3, [10.0, 0.0, 0.0]),
    (13.7, [7.2, -14.0, -6.0]),
    (15.0, [5.4, -25.0, -7.0]),
    (16.0, [4.5, -22.0, -5.0]),
    (17.0, [3.2, -6.0, -2.0]),
    (18.2, [2.5, 0.0, 0.0]),
    (20.5, [2.4, 0.0, 0.0]),
];

/// The opening of the window: share of the time, then `asinh` of the coordinate `l` of the
/// wormhole. It starts as a speck, grows slowly while it can be watched, and ends far on the other
/// side.
const WINDOW: [(f64, [f64; 1]); 6] =
    [(0.0, [3.3]), (0.25, [2.1]), (0.5, [1.35]), (0.72, [0.6]), (0.86, [-0.7]), (1.0, [-4.4])];

/// Ring start times; all stop at [`RING_STOP`].
const RING_START: [f64; 3] = [APPROACH_END, APPROACH_END + 0.8, APPROACH_END + 1.6];
const RING_STOP: f64 = 22.6;
/// Whole turns of each ring, so that they stop in the plane across the way through.
const RING_TURNS: [f64; 3] = [25.0, -21.0, 17.0];
/// Seconds to full speed and to rest.
const RING_UP: f64 = 3.0;
const RING_DOWN: f64 = 2.4;
/// Angle of each ring at rest, radians: tilted against each other like a gimbal. The way through
/// stays free, and so do the ship in the middle and the planes of the rings.
pub const PARK: [f64; 3] = [0.68, -0.55, 0.30];
/// The axis of each ring, local.
pub const RING_AXES: [Vec3; 3] = [
    Vec3::new(0.0, 1.0, 0.0),
    Vec3::new(0.0, 0.0, 1.0),
    Vec3::new(0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2),
];

/// Angle and rate of ring `i` at time `t`: up to speed, on, and to rest.
pub fn ring(i: usize, t: f64) -> (f64, f64) {
    let length = RING_STOP - RING_START[i];
    let s = (t - RING_START[i]).clamp(0.0, length);
    // Integral of the smooth step, from 0 to x.
    let integral = |x: f64| x * x * x - 0.5 * x * x * x * x;
    let step = |x: f64| x * x * (3.0 - 2.0 * x);
    let cruise = length - RING_DOWN;
    let (travel, speed) = if s < RING_UP {
        (RING_UP * integral(s / RING_UP), step(s / RING_UP))
    } else if s < cruise {
        (0.5 * RING_UP + (s - RING_UP), 1.0)
    } else {
        let left = (length - s) / RING_DOWN;
        let total = length - 0.5 * (RING_UP + RING_DOWN);
        (total - RING_DOWN * integral(left), step(left))
    };
    let total = length - 0.5 * (RING_UP + RING_DOWN);
    let angle = TAU * RING_TURNS[i];
    (angle * travel / total, angle * speed / total)
}

/// Looks from `eye` to `target`, up stays up, then rolled.
fn look(eye: Vec3, target: Vec3, roll: f64) -> Quat {
    let d = (target - eye).normalize();
    let yaw = (-d.x).atan2(-d.z);
    let pitch = d.y.clamp(-1.0, 1.0).asin();
    Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), yaw)
        * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), pitch)
        * Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), roll)
}

/// Direction in the frame of the camera at `right` and `up` radians from the middle.
fn direction(right: f64, up: f64) -> Vec3 {
    Vec3::new(right.sin() * up.cos(), up.sin(), -right.cos() * up.cos())
}

impl Jump {
    /// A jump from the gate the ship is at. `t0` is the time of the clock, `ship` and `attitude`
    /// its state, `eye` and `rotation` the camera relative to the ship in the axes of the 3D scene.
    pub fn new(
        gates: [Gate; 2],
        t0: f64,
        ship: Vec3,
        attitude: Quat,
        eye: Vec3,
        rotation: Quat,
    ) -> Result<Self, Refusal> {
        let away = |i: usize| (ship - gates[i].orbit.state(t0).pos).length();
        let i = usize::from(away(1) < away(0));
        if away(i) > REACH {
            return Err(Refusal::TooFar);
        }
        let mut from = gates[i];
        let mut start = from.local(ship - from.orbit.state(t0).pos);
        if start.x.abs() < CLEAR {
            return Err(Refusal::TooNear);
        }
        if start.x > 0.0 {
            from = from.turned();
            start = from.local(ship - from.orbit.state(t0).pos);
        }
        let scene = from.scene_rotation().inverse();
        Ok(Self {
            from,
            to: gates[1 - i],
            gates,
            legs: [i, 1 - i],
            t0,
            start,
            turn: scene * quat_to_scene(attitude),
            camera: (scene.rotate(eye), scene * rotation),
        })
    }

    /// The state of the ship when the player takes over, and its attitude.
    pub fn end(&self) -> (State, Quat) {
        let t = self.t0 + TICKS as f64 / 64.0;
        (self.to.place(t, Vec3::new(REST, 0.0, 0.0)), self.to.attitude)
    }

    /// The gate whose frame holds at time `t` of the jump.
    pub fn gate(&self, t: f64) -> Gate {
        if t < FALL_END { self.from } else { self.to }
    }

    /// Ship and its push at time `t`.
    fn ship(&self, t: f64) -> (Vec3, f64) {
        if t >= FALL_END {
            let k = smoother((t - THROAT_END) / (END - THROAT_END));
            return (Vec3::new(lerp(EMERGE, REST, k), 0.0, 0.0), 0.0);
        }
        let s = smoother(t / APPROACH_END);
        let c2 = Vec3::new(-330.0, 0.0, 0.0);
        let c1 = self.start + (c2 - self.start) * (1.0 / 3.0);
        let u = 1.0 - s;
        let p = self.start * (u * u * u)
            + c1 * (3.0 * u * u * s)
            + c2 * (3.0 * u * s * s)
            + STOP * (s * s * s);
        let x = t / APPROACH_END;
        let push = if x < 1.0 { (TAU * x).sin() } else { 0.0 };
        (p, push)
    }

    /// Everything at time `t` of the jump, from 0 to [`END`].
    pub fn sample(&self, t: f64) -> Moment {
        let t = t.clamp(0.0, END);
        let arrived = t >= FALL_END;
        let (ship, push) = self.ship(t);
        let turn = if arrived {
            Quat::identity()
        } else {
            // A slow roll while falling.
            let roll = 0.09
                * smooth(FALL_START, 14.0, t)
                * ((t - FALL_START) * 1.3).sin()
                * smooth(FALL_END, 15.5, t);
            slerp(self.turn, Quat::identity(), smoother(t / (0.75 * APPROACH_END)))
                * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), roll)
        };
        let camera = self.camera(t);

        let mut rings = [0.0; 3];
        let mut rates = [0.0; 3];
        for i in 0..3 {
            (rings[i], rates[i]) = ring(i, t);
            rings[i] += PARK[i];
        }
        let power = lerp(
            0.25,
            1.0,
            smooth(APPROACH_END - 0.5, APPROACH_END + 3.0, t) * smooth(END - 0.6, 21.0, t),
        );
        let arcs = smooth(6.0, 9.6, t) * smooth(13.4, 12.2, t) * f64::from(u8::from(!arrived))
            + 0.6 * smooth(THROAT_END, 21.0, t) * smooth(22.6, 21.4, t);

        Moment {
            arrived,
            ship,
            turn,
            camera,
            dissolved: if arrived { 0.0 } else { smooth(12.9, 14.7, t) },
            rings,
            rates,
            power,
            arcs,
            lensing: self.lensing(t, ship, camera),
            light: smooth(FALL_END, THROAT_END, t),
            push,
        }
    }

    fn camera(&self, t: f64) -> Camera {
        let k = spline(&CAMERA, t);
        let mut eye = Vec3::new(k[0], k[1], k[2]);
        let target = Vec3::new(k[3], k[4], k[5]);
        // A shiver while falling, smooth and small.
        let shake = smooth(FALL_START, 15.0, t) * smooth(19.0, 16.5, t);
        eye += Vec3::new(0.0, (t * 23.0).sin(), (t * 31.0).sin()) * (0.45 * shake);
        let mut rotation = look(eye, target, k[6].to_radians());
        // Out of the camera of the player, around the ship.
        let into = smoother(t / TAKE_OVER);
        if into < 1.0 {
            let (from, turned) = self.camera;
            let (a, b) = (from.length(), eye.length());
            let distance = a * (b / a.max(1.0)).powf(into);
            let (from, to) = (from.normalize(), eye.normalize());
            let cross = from.cross(to);
            let axis = if cross.length() < 1e-9 { Vec3::new(0.0, 1.0, 0.0) } else { cross };
            let angle = from.dot(to).clamp(-1.0, 1.0).acos();
            eye = Quat::from_axis_angle(axis.normalize(), angle * into).rotate(from) * distance;
            rotation = slerp(turned, rotation, into);
        }
        Camera { eye, rotation }
    }

    fn lensing(&self, t: f64, ship: Vec3, camera: Camera) -> Lensing {
        let into_camera = camera.rotation.inverse();
        let eye = ship + camera.eye;
        let beta = 0.38 * smooth(12.8, 15.2, t) * smooth(19.6, 17.0, t);
        let flicker =
            1.0 + 0.07 * (TAU * 2.1 * t).sin() * smooth(13.0, 14.5, t) * smooth(19.5, 17.5, t);
        if t >= THROAT_END {
            // The hole closing behind the ship, where it really is: the middle of the gate.
            let radius = CLOSING_RADIUS
                * smooth(THROAT_END, THROAT_END + 0.9, t)
                * smooth(24.75, 23.0, t).powf(1.3);
            if radius < 0.05 {
                return Lensing::NONE;
            }
            let to = -eye;
            return Lensing {
                hole: into_camera.rotate(to.normalize()),
                distance: (to.length() / radius).max(lens::NEAREST),
                radius,
                disc_normal: into_camera.rotate(Vec3::new(0.12, 1.0, 0.1).normalize()),
                disc: 0.9 * smooth(THROAT_END, 21.4, t) * smooth(24.6, 23.3, t),
                front: to.length(),
                ..Lensing::NONE
            };
        }
        if t < SPIN_END {
            return Lensing::NONE;
        }
        let grown = smooth(SPIN_END, GROWN, t);
        let radius = HOLE_RADIUS * (0.04 + 0.96 * grown.powf(1.7)) * smooth(SPIN_END, 9.4, t);
        if radius < 0.01 {
            return Lensing::NONE;
        }
        // The hole where it is.
        let to = HOLE - eye;
        let real = into_camera.rotate(to.normalize());
        let real_distance = (to.length() / radius).max(lens::NEAREST);
        let normal = into_camera.rotate(Vec3::new(-0.13, 1.0, 0.09).normalize());
        // The hole of the fall, placed in the picture.
        let ride = smoother((t - FALL_START) / 2.0);
        let [r, right, up] = spline(&FALL, t);
        let scripted = direction(right.to_radians(), up.to_radians());
        let hole = (real * (1.0 - ride) + scripted * ride).normalize();
        let distance = (lerp(real_distance.ln(), r.ln(), ride)).exp();
        let tilted = Vec3::new(-0.26, 0.93, 0.26).normalize();
        let disc_normal = (normal * (1.0 - ride) + tilted * ride).normalize();
        let window = (t >= FALL_END).then(|| {
            let u = (t - FALL_END) / (THROAT_END - FALL_END);
            let [at] = spline(&WINDOW, u);
            (at.sinh(), smooth(0.0, 0.2, u))
        });
        let behind_ship = camera.eye.length() + 75.0;
        Lensing {
            hole,
            distance,
            radius,
            disc_normal,
            disc: smooth(9.6, 11.8, t) * smooth(19.6, 17.8, t),
            window,
            own_screen: smooth(FALL_END, FALL_END - 0.9, t),
            beta,
            flicker,
            front: lerp(to.length(), behind_ship, smooth(FALL_START, 13.6, t)),
        }
    }
}

#[cfg(test)]
mod tests;
