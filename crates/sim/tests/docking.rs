//! Docking: fine thrusters, braking relative to the dock, lining up, the relative state, contact,
//! the clamps, undocking and refuelling.

use sim::{
    Aim, Assist, Body, G0, ManualInput, Mode, Obstacle, Quat, ShipId, State, Station, Vec3, Vessel,
    attitude::Limits,
    autopilot::{Target, flip_and_burn},
    docking::{
        CONTACT_RADIUS, DOCK_ACCEL, DOCK_RATE, Docking, Fault, HATCH, PULL_IN, Port, Touch,
        UNDOCK_SPEED, turn_rate,
    },
    ship::{Ship, TANK},
    time::from_date,
    vessel::RCS_MANUAL,
};

const DEG: f64 = std::f64::consts::PI / 180.0;
const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

/// The four ports of Harbor 1, as in `mission::station`.
const PORTS: [Port; 4] = [
    port(Vec3::new(139.916, 41.0476, -0.064), Vec3::new(0.0, 1.0, 0.0)),
    port(Vec3::new(139.916, -0.0054, 40.989), Vec3::new(0.0, 0.0, 1.0)),
    port(Vec3::new(139.916, -41.0583, -0.064), Vec3::new(0.0, -1.0, 0.0)),
    port(Vec3::new(139.916, -0.0054, -41.117), Vec3::new(0.0, 0.0, -1.0)),
];

const fn port(position: Vec3, axis: Vec3) -> Port {
    Port { position, axis, nose: Vec3::new(1.0, 0.0, 0.0) }
}

/// A parking orbit of 42 164 km.
fn parking() -> State {
    let side = Vec3::new(1.0, 0.3, 0.0);
    Target::circular_orbit(Body::Earth, 42_164e3, side, Vec3::Z).state(from_date(2035, 9, 10))
}

fn station() -> Station {
    Station::new(parking(), Vec3::new(600.0, 700.0, -300.0))
}

fn docking(align: bool) -> Docking {
    Docking { station: station(), port: PORTS[0], align, ship: ShipId::Kestrel }
}

/// A docking ship that moves with `velocity` relative to the station.
fn ship(velocity: Vec3, align: bool) -> Vessel {
    let start = parking();
    let vel = station().state(start.t).vel + velocity;
    let mut v = Vessel::new(State { vel, ..start }, Ship::default(), 0.3 * G0);
    v.set_docking(Some(docking(align)));
    v
}

fn ticks(seconds: f64) -> u64 {
    (seconds * 64.0).round() as u64
}

/// Position and velocity relative to the station.
fn relative(v: &Vessel) -> (Vec3, Vec3) {
    let s = v.state();
    let at = station().state(s.t);
    (s.pos - at.pos, s.vel - at.vel)
}

fn held(translate: Vec3, full: bool, hold: bool) -> ManualInput {
    ManualInput { translate, full, hold, ..ManualInput::default() }
}

#[test]
fn fine_thrusters_push_with_a_tenth_of_the_force() {
    for (full, force) in [(false, DOCK_ACCEL), (true, RCS_MANUAL)] {
        let mut v = ship(Vec3::ZERO, false);
        v.set_input(held(X, full, false));
        v.advance_to(ticks(10.0));
        let speed = relative(&v).1.length();
        assert!((speed / (force * 10.0) - 1.0).abs() < 0.01, "{full}: {speed}");
    }
    assert!((RCS_MANUAL / DOCK_ACCEL - 10.0).abs() < 1e-12);
}

#[test]
fn without_a_key_it_comes_to_rest_at_the_dock() {
    let mut v = ship(Vec3::new(0.6, -0.8, 0.0), false);
    v.set_input(held(Vec3::ZERO, false, true));
    let from = relative(&v).0;
    // 1 m/s at 0.05 m/s² are gone after 20 s.
    v.advance_to(ticks(21.0));
    let (at, speed) = relative(&v);
    let distance = (at - from).length();
    println!("stops after {distance:.3} m, {:.2e} m/s", speed.length());
    assert!(distance < 10.0 * 1.05 && distance > 10.0 * 0.95, "{distance}");
    let (mut fastest, mut farthest) = (0.0_f64, 0.0_f64);
    for second in 22..=621 {
        v.advance_to(ticks(f64::from(second)));
        let (p, u) = relative(&v);
        fastest = fastest.max(u.length());
        farthest = farthest.max((p - at).length());
    }
    println!("over 600 s: at most {fastest:.2e} m/s and {farthest:.2e} m from the place");
    assert!(fastest < 1e-3 && farthest < 0.05, "{fastest} {farthest}");

    // Coasting from the same place, it would drift away.
    let mut free = v.clone();
    free.set_mode(Mode::Coast);
    let start = relative(&free).0;
    free.advance_to(ticks(1221.0));
    assert!((relative(&free).0 - start).length() > 0.5);
}

#[test]
fn keys_leave_the_other_axes_braked() {
    let mut v = ship(Vec3::new(0.3, -0.2, 0.4), false);
    v.set_input(held(X, false, true));
    v.advance_to(ticks(30.0));
    let u = v.attitude().inverse().rotate(relative(&v).1);
    assert!(u.y.abs() < 1e-3 && u.z.abs() < 1e-3, "{u:?}");
    assert!(u.x > 1.0, "{u:?}");
}

#[test]
fn without_hold_it_drifts() {
    let start = Vec3::new(0.3, -0.2, 0.4);
    let mut v = ship(start, false);
    v.set_input(held(Vec3::ZERO, false, false));
    v.advance_to(ticks(20.0));
    assert_eq!(v.activity().rcs, Vec3::ZERO);
    assert!((relative(&v).1 - start).length() < 1e-3);
}

#[test]
fn the_main_engine_stays_off() {
    let fly = |throttle| {
        let mut v = ship(Vec3::new(1.0, 0.0, 0.0), false);
        v.set_input(ManualInput { throttle, hold: true, ..ManualInput::default() });
        assert_eq!(v.activity().main, 0.0);
        v.advance_to(ticks(60.0));
        (v.ship().propellant, v.state())
    };
    assert_eq!(fly(1.0), fly(0.0));
}

/// The rotation vector from `from` to `to` in the body frame of `from`.
fn rotation(from: Quat, to: Quat) -> Vec3 {
    let d = from.inverse() * to;
    let v = Vec3::new(d.x, d.y, d.z);
    let v = if d.w < 0.0 { -v } else { v };
    v.normalize() * (2.0 * v.length().atan2(d.w.abs()))
}

#[test]
fn align_reaches_the_docked_attitude() {
    let t = parking().t;
    let goal = docking(true).attitude(t);
    // Nose on the ring axis, -Y against the port axis.
    let st = station().attitude(t);
    assert!((goal.rotate(X) - st.rotate(PORTS[0].nose)).length() < 1e-12);
    assert!((goal.rotate(-Y) + st.rotate(PORTS[0].axis)).length() < 1e-12);

    // The 24 attitudes of a cube against the goal, several of them exactly 180° away.
    let axes = [X, -X, Y, -Y, Vec3::Z, -Vec3::Z];
    let mut starts = 0;
    let mut halves = 0;
    let (mut overshoot, mut slowest) = (0.0_f64, 0.0_f64);
    for x in axes {
        for z in axes.into_iter().filter(|z| z.dot(x) == 0.0) {
            let start = goal * Quat::look_along(x, z);
            starts += 1;
            halves += u32::from((start.angle_to(goal) - 180.0 * DEG).abs() < 1e-9);
            let mut v = ship(Vec3::ZERO, true);
            v.set_attitude(start);
            v.set_input(held(Vec3::ZERO, false, true));
            let mut axis = Vec3::ZERO;
            let mut done = 0.0;
            for step in 1..=2400 {
                v.advance_to(step * 8);
                assert!(v.rates().length() <= Limits::default().rate + 1e-9);
                if step == 1 {
                    axis = v.rates().normalize();
                }
                let left = rotation(v.attitude(), v.docking().unwrap().attitude(v.state().t));
                overshoot = overshoot.max(-left.dot(axis));
                if left.length() > 0.05 * DEG {
                    done = step as f64 / 8.0;
                }
            }
            assert!(v.attitude().angle_to(v.docking().unwrap().attitude(v.state().t)) < 0.05 * DEG);
            slowest = slowest.max(done);
        }
    }
    println!("overshoot {:.4}°, slowest alignment {slowest:.1} s", overshoot / DEG);
    assert_eq!(starts, 24);
    assert!(halves >= 6, "{halves}");
    assert!(overshoot < 0.1 * DEG);
    // Far from the port a half turn takes 23 s, as without docking.
    assert!(slowest < 25.0, "{slowest}");
}

/// Close to the port the ship turns slowly, further out faster, up to its own limit.
#[test]
fn the_rate_of_turn_falls_towards_the_port() {
    for (distance, degrees) in [(0.0, 1.0), (5.0, 1.0), (10.0, 2.0), (25.0, 5.0), (50.0, 10.0)] {
        assert!((turn_rate(distance) - degrees * DEG).abs() < 1e-12, "{distance} m");
    }
    // The hatch swings while the ship turns, so the distance is taken anew in every step; it is
    // rounded by a few µm this far from the Sun.
    let away = |v: &Vessel| hatch(v.state(), v.attitude(), Vec3::ZERO, PORTS[0]).0.length();
    for (along, tilt) in [(3.0, 20.0), (20.0, 90.0), (40.0, 180.0)] {
        for by_hand in [false, true] {
            let mut v = Approach { along, tilt, ..Approach::new(PORTS[0], 0.0) }.ship();
            v.set_docking(Some(docking(!by_hand)));
            let rotate = if by_hand { Vec3::Z } else { Vec3::ZERO };
            v.set_input(ManualInput { rotate, hold: true, ..ManualInput::default() });
            let mut fastest = 0.0_f64;
            for step in 1..=160 {
                let limit = turn_rate(away(&v) + 1e-4).max(v.rates().length() - 0.25 * DEG);
                v.advance_to(step * 8);
                assert!(v.rates().length() <= limit + 1e-9, "{along} m, {by_hand}, {step}");
                fastest = fastest.max(v.rates().length());
            }
            assert!(fastest >= DOCK_RATE - 1e-9, "{along} m, {by_hand}: {fastest}");
        }
    }
}

/// Shift turns faster by hand at the port, but not the automatic alignment, since it is also
/// held to brake.
#[test]
fn full_force_also_turns_faster_by_hand() {
    let near = Approach { along: 3.0, tilt: 60.0, ..Approach::new(PORTS[0], 0.0) };
    let mut v = near.ship();
    v.set_input(ManualInput { rotate: Vec3::Z, full: true, hold: true, ..ManualInput::default() });
    v.advance_to(ticks(2.0));
    assert!((v.rates().length() - 3.0 * DEG).abs() < 1e-9);

    let mut v = near.ship();
    v.set_docking(Some(docking(true)));
    v.set_input(held(Vec3::ZERO, true, true));
    v.advance_to(ticks(2.0));
    assert!(v.rates().length() < 2.0 * DEG, "{}", v.rates().length() / DEG);
}

#[test]
fn a_fast_turn_is_braked_gently() {
    for align in [false, true] {
        // Turning at 10°/s beside the port, too far aside to touch it.
        let rates = Vec3::Z * (10.0 * DEG);
        let mut v =
            Approach { along: 3.0, aside: 10.0, rates, ..Approach::new(PORTS[0], 0.0) }.ship();
        v.set_docking(Some(docking(align)));
        v.set_input(held(Vec3::ZERO, false, false));
        let limit = Limits::default().accel / 8.0;
        for step in 1..=400 {
            let before = v.rates();
            v.advance_to(step * 8);
            assert!((v.rates() - before).length() <= limit + 1e-9, "{align}");
        }
        assert!(v.rates().length() < 5.0 * DEG, "{align}: {}", v.rates().length() / DEG);
    }
}

#[test]
fn the_stick_ends_the_alignment() {
    let mut v = ship(Vec3::ZERO, true);
    v.set_input(ManualInput { rotate: Vec3::Z, ..ManualInput::default() });
    assert!(!v.docking().unwrap().align);

    let mut v = ship(Vec3::ZERO, true);
    v.set_assist(Some(Assist { aim: Aim::Prograde, body: Body::Earth, station: None }));
    assert!(!v.docking().unwrap().align);
}

type Matrix = [Vec3; 3];

/// The matrix with these columns, applied to `v`.
fn apply(m: Matrix, v: Vec3) -> Vec3 {
    m[0] * v.x + m[1] * v.y + m[2] * v.z
}

fn transposed(m: Matrix, v: Vec3) -> Vec3 {
    Vec3::new(m[0].dot(v), m[1].dot(v), m[2].dot(v))
}

#[test]
fn relative_state_matches_an_independent_calculation() {
    let st = station();
    let t = parking().t + 100.0;
    let at = st.state(t);
    // Station axes: +X north, +Z towards the Sun.
    let y = (-at.pos).cross(Vec3::Z).normalize();
    let frame: Matrix = [Vec3::Z, y, Vec3::Z.cross(y)];
    for port in PORTS {
        let d = Docking { station: st, port, align: false, ship: ShipId::Kestrel };
        let (nose, axis) = (apply(frame, port.nose), apply(frame, port.axis));
        let docked: Matrix = [nose, axis, nose.cross(axis)];
        for (angle, n) in [
            (0.0, Vec3::Z),
            (7.0, Vec3::Z),
            (30.0, Vec3::new(1.0, 2.0, -1.0).normalize()),
            (150.0, X),
        ] {
            // Rodrigues: each body axis turned by the angle about n, then docked.
            let (s, c) = f64::sin_cos(angle * DEG);
            let turned = |v: Vec3| v * c + n.cross(v) * s + n * (n.dot(v) * (1.0 - c));
            let body: Matrix = [X, Y, Vec3::Z].map(|v| apply(docked, turned(v)));
            let q = Quat::look_along(body[0], body[2]);
            // 12 m in front of the port, 3 m and -2 m beside it.
            let side = nose * 3.0 - nose.cross(axis) * 2.0;
            let hatch = apply(frame, port.position) + axis * 12.0 + side;
            let rates = Vec3::new(0.01, -0.02, 0.005);
            // Closing with 0.4 m/s, drifting along the nose with 0.1 m/s.
            let speed = -axis * 0.4 + nose * 0.1;
            let state = State {
                t,
                pos: at.pos + hatch - apply(body, HATCH.position),
                vel: at.vel + speed - apply(body, rates.cross(HATCH.position)),
            };
            let r = d.relative(state, q, rates);
            let offset = transposed(body, -(axis * 12.0 + side));
            assert!((r.offset - offset).length() < 1e-3, "{:?} {offset:?}", r.offset);
            assert!((r.along - 12.0).abs() < 1e-3, "{}", r.along);
            assert!((r.aside - transposed(body, -side)).length() < 1e-3);
            assert!((r.closing - 0.4).abs() < 1e-4, "{}", r.closing);
            assert!((r.drift - 0.1).abs() < 1e-4, "{}", r.drift);
            assert!((r.turn - n * (-angle * DEG)).length() < 1e-6, "{angle}: {:?}", r.turn);
        }
        // The hatch points out of the port when docked.
        let out = d.attitude(t).rotate(HATCH.axis);
        assert!((out + apply(frame, port.axis)).length() < 1e-9);
        assert_eq!(d.velocity(t), at.vel);
    }
}

#[test]
fn steps_do_not_depend_on_the_frame_rate() {
    let fly = |stride: u64| {
        let mut v = ship(Vec3::new(0.5, -0.4, 0.2), true);
        v.set_input(held(X, false, true));
        let mut tick = 0;
        while tick < 4000 {
            tick = (tick + stride).min(4000);
            let before = format!("{:?}", v.snapshot());
            v.render_state(tick);
            assert_eq!(before, format!("{:?}", v.snapshot()));
            v.advance_to(tick);
        }
        format!("{:?}", v.snapshot())
    };
    let once = fly(4000);
    for stride in [1, 7, 64, 1000] {
        assert_eq!(fly(stride), once, "{stride}");
    }
}

#[test]
fn snapshot_continues_bit_for_bit() {
    let mut v = ship(Vec3::new(0.5, -0.4, 0.2), true);
    v.set_input(held(Vec3::ZERO, true, true));
    v.advance_to(ticks(3.0));
    let mut copy = Vessel::restore(v.snapshot(), 1000).unwrap();
    assert_eq!(copy.docking(), v.docking());
    assert!(copy.docking().unwrap().align);
    for second in 4..60 {
        v.advance_to(ticks(f64::from(second)));
        copy.advance_to(ticks(f64::from(second)));
        assert_eq!(format!("{:?}", v.snapshot()), format!("{:?}", copy.snapshot()));
    }
}

#[test]
fn other_modes_end_it() {
    let mut v = ship(Vec3::ZERO, false);
    v.set_docking(None);
    assert_eq!(v.mode(), Mode::Manual);
    v.set_assist(Some(Assist { aim: Aim::Prograde, body: Body::Earth, station: None }));
    v.set_docking(Some(docking(false)));
    assert_eq!((v.mode(), v.assist()), (Mode::Manual, None));
    v.set_mode(Mode::Manual);
    assert!(v.docking().is_some());
    for mode in [Mode::Coast, Mode::Autopilot, Mode::Orbit] {
        v.set_docking(Some(docking(false)));
        v.set_mode(mode);
        assert_eq!(v.docking(), None, "{mode:?}");
    }
    v.set_docking(Some(docking(false)));
    assert!(v.enter_orbit(Body::Earth));
    assert_eq!(v.docking(), None);

    v.set_docking(Some(docking(false)));
    let t = v.state().t;
    let side = (Body::Mars.position(t) - Body::Earth.position(t)).cross(Vec3::Z);
    let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
    let plan = flip_and_burn(v.state(), &target, v.plan_accel(), 120.0).unwrap();
    v.engage(plan, target);
    assert_eq!((v.docking(), v.mode()), (None, Mode::Autopilot));

    // Falling into the Earth.
    let t = parking().t;
    let earth = Body::Earth.state(t);
    let low = State {
        t,
        pos: earth.pos + X * (Body::Earth.radius() + 100.0),
        vel: earth.vel - X * 200.0,
    };
    let mut v = Vessel::new(low, Ship::default(), 0.3 * G0);
    v.set_docking(Some(docking(false)));
    v.advance_to(ticks(10.0));
    assert!(v.impact().is_some() && v.docking().is_none());
}

// Contact and the clamps. Places and speeds are built here, without `Docking::relative`.

/// The station frame at `t`: +X north, +Z towards the Sun.
fn frame(t: f64) -> Matrix {
    let y = (-station().state(t).pos).cross(Vec3::Z).normalize();
    [Vec3::Z, y, Vec3::Z.cross(y)]
}

/// The attitude of a ship docked at `port`: nose on the port's nose, -Y into the port.
fn docked_attitude(port: Port, t: f64) -> Quat {
    let (nose, axis) = (apply(frame(t), port.nose), apply(frame(t), port.axis));
    Quat::look_along(nose, nose.cross(axis))
}

/// How the hatch comes towards a port.
#[derive(Clone, Copy)]
struct Approach {
    port: Port,
    /// Distance in front of the port, m.
    along: f64,
    /// Offset along the nose direction of the port at the start, m.
    aside: f64,
    closing: f64,
    /// Speed along the nose direction of the port, m/s.
    drift: f64,
    /// Angle off the docked attitude, degrees.
    tilt: f64,
    rates: Vec3,
    propellant: f64,
}

impl Approach {
    fn new(port: Port, closing: f64) -> Self {
        // It meets the port in the middle of the first step of 1/8 s.
        Self {
            port,
            along: closing / 16.0,
            aside: 0.0,
            closing,
            drift: 0.0,
            tilt: 0.0,
            rates: Vec3::ZERO,
            propellant: TANK,
        }
    }

    /// With this offset at the moment the hatch reaches the plane of the port.
    fn meeting(mut self, aside: f64, drift: f64) -> Self {
        (self.drift, self.aside) = (drift, aside - drift * self.along / self.closing);
        self
    }

    fn ship(self) -> Vessel {
        let t = parking().t;
        let at = station().state(t);
        let (nose, axis) = (apply(frame(t), self.port.nose), apply(frame(t), self.port.axis));
        let n = Vec3::new(1.0, 2.0, -1.0).normalize();
        let q = docked_attitude(self.port, t) * Quat::from_axis_angle(n, self.tilt * DEG);
        let hatch = apply(frame(t), self.port.position) + axis * self.along + nose * self.aside;
        let pos = at.pos + (hatch - q.rotate(HATCH.position));
        let vel = at.vel - axis * self.closing + nose * self.drift
            - q.rotate(self.rates.cross(HATCH.position));
        let ship = Ship { propellant: self.propellant, ..Ship::default() };
        let mut v = Vessel::new(State { t, pos, vel }, ship, 0.3 * G0);
        v.set_docking(Some(Docking {
            station: station(),
            port: self.port,
            align: false,
            ship: ShipId::Kestrel,
        }));
        v.set_attitude(q);
        let mut s = v.snapshot();
        s.rates = self.rates;
        Vessel::restore(s, 1000).unwrap()
    }
}

/// Hatch minus port and the velocity of the hatch relative to the station, both in the world.
fn hatch(state: State, q: Quat, rates: Vec3, port: Port) -> (Vec3, Vec3) {
    let at = station().state(state.t);
    let to = (state.pos - at.pos) + q.rotate(HATCH.position) - apply(frame(state.t), port.position);
    (to, state.vel - at.vel + q.rotate(rates.cross(HATCH.position)))
}

/// Distance of the hatch in front of the port and beside its axis.
fn place(v: &Vessel, port: Port) -> (f64, f64) {
    let (to, _) = hatch(v.state(), v.attitude(), v.rates(), port);
    let axis = apply(frame(v.state().t), port.axis);
    (to.dot(axis), (to - axis * to.dot(axis)).length())
}

/// Caught at `port` and pulled all the way in, after 8 s.
fn docked_at(approach: Approach) -> Vessel {
    let mut v = approach.ship();
    v.set_input(held(Vec3::ZERO, false, true));
    v.advance_to(ticks(8.0));
    assert!(v.secured(), "{:?}", v.touch());
    v
}

#[test]
fn every_row_of_the_table_at_every_port() {
    let bump = |f| Some(Touch::Bump(f));
    let docked = Some(Touch::Docked);
    // closing, aside, drift, tilt
    let table = [
        ([0.299, 0.499, 0.099, 4.99], docked),
        ([0.299, 0.0, 0.0, 0.0], docked),
        ([0.301, 0.0, 0.0, 0.0], bump(Fault::Fast)),
        ([0.2, 0.499, 0.0, 0.0], docked),
        ([0.2, 0.501, 0.0, 0.0], bump(Fault::Aside)),
        ([0.2, -0.501, 0.0, 0.0], bump(Fault::Aside)),
        ([0.2, 0.0, 0.099, 0.0], docked),
        ([0.2, 0.0, 0.101, 0.0], bump(Fault::Drift)),
        ([0.2, 0.0, 0.0, 4.99], docked),
        ([0.2, 0.0, 0.0, 5.01], bump(Fault::Tilted)),
        // The first fault that applies.
        ([0.5, 1.0, 0.5, 20.0], bump(Fault::Fast)),
        ([0.2, 1.0, 0.5, 20.0], bump(Fault::Aside)),
        ([0.2, 0.0, 0.5, 20.0], bump(Fault::Drift)),
        // Crash: the whole speed of the hatch.
        ([1.999, 0.0, 0.0, 0.0], bump(Fault::Fast)),
        ([2.001, 0.0, 0.0, 0.0], Some(Touch::Crash)),
        ([1.2, 0.0, 1.599, 0.0], bump(Fault::Fast)),
        ([1.2, 0.0, 1.601, 0.0], Some(Touch::Crash)),
        // Beside the port.
        ([0.2, CONTACT_RADIUS - 0.01, 0.0, 0.0], bump(Fault::Aside)),
        ([0.2, CONTACT_RADIUS + 0.01, 0.0, 0.0], None),
    ];
    for (i, port) in PORTS.into_iter().enumerate() {
        for ([closing, aside, drift, tilt], expected) in table {
            let a = Approach { tilt, ..Approach::new(port, closing) }.meeting(aside, drift);
            let mut v = a.ship();
            v.advance_to(8);
            let what = format!("port {i}: {closing} {aside} {drift} {tilt}");
            assert_eq!(v.touch(), expected.map(|t| (8, t)), "{what}");
            assert_eq!(v.docked().is_some(), expected == docked, "{what}");
            assert_eq!(v.impact().is_some(), expected == Some(Touch::Crash), "{what}");
        }
    }
}

#[test]
fn the_capture_is_continuous_and_ends_exactly_docked() {
    for port in PORTS {
        let a = Approach { along: 0.29 * 0.3, tilt: 4.9, ..Approach::new(port, 0.29) };
        let mut v = a.meeting(0.49, 0.09).ship();
        // Place and attitude relative to the station and the docked attitude.
        let seen = |v: &Vessel, tick| {
            let (s, q) = v.render_state(tick);
            let at = station().state(s.t);
            let f = frame(s.t);
            (transposed(f, s.pos - at.pos), docked_attitude(port, s.t).inverse() * q)
        };
        let mut last = seen(&v, 0);
        let (mut far, mut turned) = (0.0_f64, 0.0_f64);
        for tick in 1..=40 + PULL_IN + 64 {
            v.advance_to(tick);
            let now = seen(&v, tick);
            far = far.max((now.0 - last.0).length());
            turned = turned.max(now.1.angle_to(last.1));
            last = now;
        }
        println!("largest step per tick: {:.4} m, {:.4}°", far, turned / DEG);
        assert!(far < 0.05 && turned < 0.2 * DEG, "{far} {turned}");
        let d = v.docked().unwrap();
        assert!(v.secured());
        assert!((d.offset.length() - 0.49).abs() < 0.05, "{:?}", d.offset);
        assert!((d.turn.length() - 4.9 * DEG).abs() < 0.01 * DEG);
        let (s, q) = (v.state(), v.attitude());
        assert!(q.angle_to(docked_attitude(port, s.t)) < 1e-7);
        let (to, speed) = hatch(s, q, v.rates(), port);
        println!("at rest {:.2e} m from the port", to.length());
        assert!(to.length() < 1e-3 && speed.length() < 1e-9 && v.rates() == Vec3::ZERO);
    }
}

#[test]
fn docked_for_ten_days_it_stays_at_the_port() {
    let port = PORTS[1];
    let mut v = docked_at(Approach { tilt: 3.0, ..Approach::new(port, 0.2) });
    let propellant = v.ship().propellant;
    let mut worst = 0.0_f64;
    for hour in 1..=240 {
        v.advance_to(ticks(8.0 + 3600.0 * f64::from(hour)));
        let (to, speed) = hatch(v.state(), v.attitude(), v.rates(), port);
        worst = worst.max(to.length());
        assert!(speed.length() < 1e-9, "{hour}");
    }
    println!("over 10 days at most {worst:.2e} m from the port");
    assert!(worst < 1e-3, "{worst}");
    assert!(v.secured() && v.ship().propellant == propellant);
    assert_eq!(v.activity(), Default::default());
}

#[test]
fn a_bump_throws_the_ship_back() {
    for port in PORTS {
        // closing, tilt, expected speed away from the port
        for (closing, tilt, away) in [(1.0, 0.0, 0.4), (0.5, 0.0, 0.2), (0.1, 20.0, 0.1)] {
            let mut v = Approach { tilt, ..Approach::new(port, closing) }.ship();
            v.advance_to(8);
            assert!(matches!(v.touch(), Some((8, Touch::Bump(_)))), "{:?}", v.touch());
            let axis = apply(frame(v.state().t), port.axis);
            let (_, speed) = hatch(v.state(), v.attitude(), v.rates(), port);
            assert!((speed.dot(axis) - away).abs() < 1e-4, "{closing}: {}", speed.dot(axis));
            let along = place(&v, port).0;
            assert!((along - 1e-3).abs() < 1e-4, "{along}");
            assert_eq!(v.rates(), Vec3::ZERO);
        }
    }
}

#[test]
fn pushing_on_never_gets_through() {
    for turning in [false, true] {
        let port = PORTS[2];
        let mut v = Approach::new(port, 0.2).meeting(1.0, 0.0).ship();
        let mut bumps = 0;
        let mut last = 0;
        for step in 1..=480_u64 {
            let mut input = held(Vec3::new(0.0, -1.0, 0.0), true, true);
            if turning {
                // To and fro at 1°/s; faster, the hatch would swing past the rim of the port.
                // A tiny stick keeps the rate, none would brake it.
                let way = if (step / 32) % 2 == 0 { 1.0 } else { -1.0 };
                let more = way * v.rates().z < 0.999 * DOCK_RATE;
                input.rotate = Vec3::Z * way * if more { 1.0 } else { 1e-9 };
            }
            v.set_input(input);
            v.advance_to(step * 8);
            assert!(v.impact().is_none() && v.docked().is_none(), "{step}");
            let (along, aside) = place(&v, port);
            assert!(along > 0.0, "{turning} {step}: {along} {aside}");
            assert!(aside < CONTACT_RADIUS, "{turning} {step}: {aside}");
            if let Some((tick, _)) = v.touch()
                && tick != last
            {
                (bumps, last) = (bumps + 1, tick);
            }
        }
        println!("turning {turning}: {bumps} bumps in 60 s");
        assert!(bumps > 20, "{bumps}");
    }
}

#[test]
fn a_fast_ship_never_passes_unnoticed() {
    for (speed, along) in [(2.1, 1.0), (20.0, 30.0), (2000.0, 100.0), (2000.0, 3000.0)] {
        for port in PORTS {
            let mut v = Approach { along, ..Approach::new(port, speed) }.ship();
            let start = v.state().t;
            v.advance_to(ticks(60.0));
            let hit = v.impact().expect("passed through");
            assert!((hit.t - start - along / speed).abs() < 0.01, "{}", hit.t - start);
            assert!((hit.velocity.length() - speed).abs() < 1e-3);
            assert_eq!((hit.normal, v.docking(), v.docked()), (Vec3::ZERO, None, None));
            let Obstacle::Station { at, .. } = hit.obstacle else { panic!("{:?}", hit.obstacle) };
            // The wreck stays with the station.
            for minutes in [1.0, 30.0] {
                v.advance_to(ticks(60.0 * minutes));
                let t = v.state().t;
                let rest = transposed(frame(t), v.state().pos - station().state(t).pos);
                assert!((rest - at).length() < 1e-3, "{rest:?} {at:?}");
                assert_eq!(v.state().vel, station().state(t).vel);
            }
        }
    }
}

#[test]
fn passing_beside_and_from_behind_is_no_contact() {
    for port in PORTS {
        let beside = Approach::new(port, 1.0).meeting(7.0, 0.0);
        let behind = Approach { along: -0.5, ..Approach::new(port, -0.5) };
        for a in [beside, behind] {
            let mut v = a.ship();
            v.advance_to(ticks(20.0));
            assert_eq!((v.touch(), v.impact()), (None, None));
            assert_eq!(place(&v, port).0 < 0.0, a.closing > 0.0);
        }
    }
}

#[test]
fn undocking_comes_to_rest_ten_metres_out() {
    for port in PORTS {
        let mut v = docked_at(Approach::new(port, 0.2));
        v.undock();
        assert!(v.docked().is_none() && v.docking().is_some());
        let axis = apply(frame(v.state().t), port.axis);
        let (_, speed) = hatch(v.state(), v.attitude(), v.rates(), port);
        assert!((speed - axis * UNDOCK_SPEED).length() < 1e-9);
        v.advance_to(ticks(200.0));
        let (along, aside) = place(&v, port);
        let (_, speed) = hatch(v.state(), v.attitude(), v.rates(), port);
        println!("after undocking: {along:.3} m out, {:.2e} m/s", speed.length());
        assert!((10.0..11.0).contains(&along) && aside < 0.05, "{along} {aside}");
        assert!(speed.length() < 1e-3 && v.touch().unwrap().1 == Touch::Docked);
    }
}

#[test]
fn a_thruster_key_ends_the_way_out() {
    let port = PORTS[0];
    let mut v = docked_at(Approach::new(port, 0.2));
    v.undock();
    v.set_input(held(X, false, true));
    v.advance_to(ticks(9.0));
    v.set_input(held(Vec3::ZERO, false, true));
    assert!(!v.snapshot().leaving);
    v.advance_to(ticks(100.0));
    let (along, _) = place(&v, port);
    let (_, speed) = hatch(v.state(), v.attitude(), v.rates(), port);
    println!("with a key: {along:.3} m out");
    assert!((0.2..2.0).contains(&along) && speed.length() < 1e-3, "{along}");
}

#[test]
fn the_clamps_hold_until_asked() {
    let port = PORTS[0];
    let mut v = Approach::new(port, 0.2).ship();
    v.advance_to(8);
    assert!(v.docked().is_some() && !v.secured());
    // Still pulling in: neither refuelling nor undocking.
    v.set_refuelling(true);
    v.undock();
    assert!(v.docked().is_some() && !v.refuelling());
    v.advance_to(8 + PULL_IN - 8);
    assert!(!v.secured());
    v.advance_to(8 + PULL_IN);
    assert!(v.secured());
    // The port cannot change, keys and aids do nothing.
    v.set_docking(Some(Docking {
        station: station(),
        port: PORTS[1],
        align: true,
        ship: ShipId::Kestrel,
    }));
    assert_eq!(v.docking().unwrap().port, port);
    let attitude = |v: &Vessel| docked_attitude(port, v.state().t).angle_to(v.attitude());
    v.set_input(ManualInput { rotate: Vec3::Z, ..held(X, true, true) });
    v.advance_to(ticks(20.0));
    assert!(v.secured() && attitude(&v) < 1e-7 && v.ship().propellant == TANK);

    let docked = v;
    type End = fn(&mut Vessel);
    let ends: [End; 4] = [
        |v| v.set_mode(Mode::Coast),
        |v| v.set_docking(None),
        |v| assert!(v.enter_orbit(Body::Earth)),
        |v| {
            let t = v.state().t;
            let side = (Body::Mars.position(t) - Body::Earth.position(t)).cross(Vec3::Z);
            let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
            let plan = flip_and_burn(v.state(), &target, v.plan_accel(), 120.0).unwrap();
            v.engage(plan, target);
        },
    ];
    for end in ends {
        let mut v = docked.clone();
        v.set_refuelling(true);
        end(&mut v);
        assert_eq!((v.docking(), v.docked(), v.refuelling()), (None, None, false));
    }
}

#[test]
fn refuelling_adds_the_rate_and_ends_exactly_full() {
    let empty = Approach { propellant: 1e3, ..Approach::new(PORTS[3], 0.2) };
    let mut v = docked_at(empty);
    // Less what braking took before the capture.
    let before = v.ship().propellant;
    assert!((before - 1e3).abs() < 0.1);
    v.set_refuelling(true);
    assert!(v.refuelling());
    v.advance_to(ticks(18.0));
    let filled = v.ship().propellant;
    assert!((filled - before - 50e3).abs() < 1e-6, "{filled}");
    v.set_refuelling(false);
    v.advance_to(ticks(28.0));
    assert_eq!(v.ship().propellant, filled);
    v.set_refuelling(true);
    // The other 199 t take 39.8 s.
    v.advance_to(ticks(67.75));
    assert!(v.refuelling() && v.ship().propellant < TANK);
    v.advance_to(ticks(67.875));
    assert_eq!((v.refuelling(), v.ship().propellant), (false, TANK));
    v.set_refuelling(true);
    assert!(!v.refuelling());
}

#[test]
fn an_empty_tank_still_docks_refuels_and_undocks() {
    let mut v = docked_at(Approach { propellant: 0.0, ..Approach::new(PORTS[0], 0.2) });
    let mut away = v.clone();
    away.undock();
    away.advance_to(ticks(68.0));
    // Nothing can stop it.
    let (_, speed) = hatch(away.state(), away.attitude(), away.rates(), PORTS[0]);
    assert!((speed.length() - UNDOCK_SPEED).abs() < 1e-3, "{speed:?}");
    v.set_refuelling(true);
    v.advance_to(ticks(58.0));
    assert_eq!(v.ship().propellant, TANK);
}

/// Something the player does at a tick.
type Action = (u64, fn(&mut Vessel));

/// The flights of the contact tests with what happens in them.
fn scripts() -> Vec<(Vessel, Vec<Action>)> {
    let caught = Approach {
        along: 0.29 * 0.3,
        tilt: 4.0,
        propellant: 200e3,
        ..Approach::new(PORTS[0], 0.29)
    };
    let mut dock = caught.meeting(0.3, 0.05).ship();
    dock.set_input(held(Vec3::ZERO, false, true));
    let actions: Vec<Action> = vec![
        (640, |v| v.set_refuelling(true)),
        (1600, |v| v.undock()),
        (2400, |v| v.set_input(held(X, false, true))),
        (2500, |v| v.set_input(held(Vec3::ZERO, false, true))),
    ];
    let mut bump = Approach { along: 0.7, ..Approach::new(PORTS[1], 1.0) }.ship();
    bump.set_input(held(Vec3::new(0.0, -1.0, 0.0), true, true));
    let crash = Approach { along: 30.0, ..Approach::new(PORTS[2], 9.0) }.ship();
    vec![(dock, actions), (bump, vec![]), (crash, vec![])]
}

/// Flies to `end` in strides, doing each action at its tick.
fn play(v: &mut Vessel, actions: &[Action], end: u64, stride: u64) {
    let mut tick = v.ticks();
    while tick < end {
        for (at, act) in actions {
            if *at == tick {
                act(v);
            }
        }
        let next = actions.iter().map(|a| a.0).filter(|&at| at > tick).min().unwrap_or(end);
        tick = (tick + stride).min(next).min(end);
        let before = format!("{:?}", v.snapshot());
        v.render_state(tick);
        assert_eq!(before, format!("{:?}", v.snapshot()));
        v.advance_to(tick);
    }
}

fn all(v: &Vessel) -> String {
    format!("{:?} {:?} {:?}", v.snapshot(), v.touch(), v.impact())
}

#[test]
fn contact_and_clamps_do_not_depend_on_the_frame_rate() {
    for (i, (start, actions)) in scripts().into_iter().enumerate() {
        let fly = |stride| {
            let mut v = start.clone();
            play(&mut v, &actions, 4000, stride);
            all(&v)
        };
        let once = fly(1);
        for stride in [7, 64, 1000] {
            assert_eq!(fly(stride), once, "{i}: {stride}");
        }
    }
}

#[test]
fn a_snapshot_continues_bit_for_bit_in_every_state() {
    // In the pull-in, docked, refuelling, leaving, resting and after a bump.
    for (i, at) in [(0, 64), (0, 512), (0, 1280), (0, 1608), (0, 2000), (0, 3200), (1, 640)] {
        let (start, actions) = scripts().swap_remove(i);
        let mut v = start;
        play(&mut v, &actions, at, 8);
        let mut copy = Vessel::restore(v.snapshot(), 1000).unwrap();
        let snapshot = |v: &Vessel| format!("{:?}", v.snapshot());
        assert_eq!(snapshot(&copy), snapshot(&v), "{at}");
        for end in [at + 8, at + 640, 4000] {
            play(&mut v, &actions, end, 8);
            play(&mut copy, &actions, end, 8);
            assert_eq!(snapshot(&copy), snapshot(&v), "{at} -> {end}");
        }
    }
}
