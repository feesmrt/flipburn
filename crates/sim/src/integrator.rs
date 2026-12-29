//! Zwei Integratoren für unterschiedliche Aufgaben:
//! * [`leapfrog`]: symplektisch, fester Schritt, driftfrei für antriebslose Orbits.
//! * [`dopri5`]: adaptiv (Dormand-Prince 5(4)), für Schub und Zeitraffer.

use crate::Vec3;

/// Bewegungszustand: Zeit, Position, Geschwindigkeit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub t: f64,
    pub pos: Vec3,
    pub vel: Vec3,
}

/// Rundet `h` so, dass `t + h` exakt darstellbar ist.
///
/// 35 Jahre nach J2000 löst `f64` die Zeit nur noch auf 0,24 µs auf. Ohne diese
/// Korrektur laufen `State::t` und die integrierte Zeit mit jedem Schritt
/// auseinander; bei 400 km/s ergibt das nach einigen Tagen Kilometer.
fn representable_step(t: f64, h: f64) -> f64 {
    (t + h) - t
}

/// Ein Kick-Drift-Kick-Schritt. `h` wird auf die Zeitauflösung gerundet;
/// Zweierpotenzen wie 1/64 s bleiben exakt.
pub fn leapfrog(s: State, h: f64, acc: impl Fn(f64, Vec3) -> Vec3) -> State {
    let h = representable_step(s.t, h);
    let half = s.vel + acc(s.t, s.pos) * (0.5 * h);
    let pos = s.pos + half * h;
    let t = s.t + h;
    State { t, pos, vel: half + acc(t, pos) * (0.5 * h) }
}

/// Zulässiger lokaler Fehler pro Schritt.
#[derive(Clone, Copy, Debug)]
pub struct Tolerance {
    pub pos: f64,
    pub vel: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self { pos: 1e-2, vel: 1e-5 }
    }
}

const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
const A: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
    [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
    [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
];
/// Differenz zwischen Lösung 5. und 4. Ordnung.
const E: [f64; 7] = [
    71.0 / 57600.0,
    0.0,
    -71.0 / 16695.0,
    71.0 / 1920.0,
    -17253.0 / 339200.0,
    22.0 / 525.0,
    -1.0 / 40.0,
];

/// Integriert adaptiv genau bis `t_end`. `on_step` wird nach jedem
/// angenommenen Schritt aufgerufen. Die Beschleunigung muss im Intervall
/// stetig sein: Schubwechsel deshalb immer an Intervallgrenzen legen.
pub fn dopri5(
    s: State,
    t_end: f64,
    tol: Tolerance,
    acc: impl Fn(f64, Vec3) -> Vec3,
    on_step: impl FnMut(&State),
) -> State {
    // So viele Versuche braucht keine Rechnung.
    dopri5_bounded(s, t_end, tol, u64::MAX, acc, on_step).unwrap_or(s)
}

/// Wie [`dopri5`], gibt aber nach `attempts` Schrittversuchen auf. Für
/// Eingaben aus Dateien, die sonst endlos rechnen könnten.
pub fn dopri5_bounded(
    mut s: State,
    t_end: f64,
    tol: Tolerance,
    mut attempts: u64,
    acc: impl Fn(f64, Vec3) -> Vec3,
    mut on_step: impl FnMut(&State),
) -> Option<State> {
    const MIN_STEP: f64 = 1e-3;
    let mut h: f64 = 10.0;
    while s.t < t_end {
        attempts = attempts.checked_sub(1)?;
        let last = s.t + h >= t_end;
        let step = if last { t_end - s.t } else { representable_step(s.t, h) };

        let mut kp = [Vec3::ZERO; 7];
        let mut kv = [Vec3::ZERO; 7];
        let mut next = s;
        for i in 0..7 {
            let (mut p, mut v) = (s.pos, s.vel);
            for j in 0..i {
                p += kp[j] * (step * A[i][j]);
                v += kv[j] * (step * A[i][j]);
            }
            kp[i] = v;
            kv[i] = acc(s.t + C[i] * step, p);
            // Die letzte Stufe ist zugleich die Lösung 5. Ordnung.
            next = State { t: s.t + step, pos: p, vel: v };
        }

        let (mut ep, mut ev) = (Vec3::ZERO, Vec3::ZERO);
        for i in 0..7 {
            ep += kp[i] * (step * E[i]);
            ev += kv[i] * (step * E[i]);
        }
        let err = (ep.length() / tol.pos).max(ev.length() / tol.vel);

        if err <= 1.0 || step <= MIN_STEP {
            s = next;
            if last {
                s.t = t_end;
            }
            on_step(&s);
        }
        h = (step * (0.9 * err.max(1e-10).powf(-0.2)).clamp(0.2, 5.0)).max(MIN_STEP);
    }
    Some(s)
}
