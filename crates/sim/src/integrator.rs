//! Numerical integration of the equations of motion. The caller supplies the
//! acceleration as a function of time and position, in m/s²; velocity-dependent
//! forces cannot be expressed.
//!
//! There are two integrators for two jobs:
//! * [`leapfrog`]: one kick-drift-kick step (velocity Verlet). It is
//!   symplectic, so with a fixed step the energy error of an unpowered orbit
//!   stays bounded instead of growing. The flight of the ship uses it in fixed
//!   control steps.
//! * [`dopri5`]: the embedded Runge-Kutta pair of Dormand and Prince, order
//!   5(4), with adaptive step size. It plans flights and computes paths ahead,
//!   where a step of hours in deep space and of seconds close to a planet is
//!   wanted.

use crate::Vec3;

/// State of motion of a point, usually heliocentric ecliptic J2000.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Time in seconds since J2000.
    pub t: f64,
    /// Position in m.
    pub pos: Vec3,
    /// Velocity in m/s.
    pub vel: Vec3,
}

/// Rounds `h` such that `t + h` is exactly representable.
///
/// 35 years after J2000 an `f64` resolves time only to 0.24 µs. Without this
/// correction `State::t` and the time actually integrated drift apart with
/// every step; at 400 km/s this adds up to kilometres within a few days.
fn representable_step(t: f64, h: f64) -> f64 {
    (t + h) - t
}

/// One kick-drift-kick step of length `h` in s; a negative `h` steps backwards.
/// `h` is rounded to the time resolution; powers of two such as 1/64 s stay
/// exact.
pub fn leapfrog(s: State, h: f64, acc: impl Fn(f64, Vec3) -> Vec3) -> State {
    let h = representable_step(s.t, h);
    let half = s.vel + acc(s.t, s.pos) * (0.5 * h);
    let pos = s.pos + half * h;
    let t = s.t + h;
    State { t, pos, vel: half + acc(t, pos) * (0.5 * h) }
}

/// Admissible local error of one [`dopri5`] step, estimated from the difference
/// of the 5th and 4th order solutions.
#[derive(Clone, Copy, Debug)]
pub struct Tolerance {
    /// Position error in m.
    pub pos: f64,
    /// Velocity error in m/s.
    pub vel: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self { pos: 1e-2, vel: 1e-5 }
    }
}

// Butcher tableau of Dormand-Prince 5(4): the times of the stages.
const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
// Weights of the earlier stages in each stage.
const A: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
    [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
    [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
];
/// Difference between the solutions of 5th and 4th order, the error estimate.
const E: [f64; 7] = [
    71.0 / 57600.0,
    0.0,
    -71.0 / 16695.0,
    71.0 / 1920.0,
    -17253.0 / 339200.0,
    22.0 / 525.0,
    -1.0 / 40.0,
];

/// Integrates adaptively from `s` exactly up to `t_end` and returns the state
/// there; for `t_end <= s.t` that is `s`. `on_step` is called after every
/// accepted step. The acceleration must be continuous within the interval: put
/// changes of thrust on interval boundaries.
pub fn dopri5(
    s: State,
    t_end: f64,
    tol: Tolerance,
    acc: impl Fn(f64, Vec3) -> Vec3,
    on_step: impl FnMut(&State),
) -> State {
    // No computation needs that many attempts.
    dopri5_bounded(s, t_end, tol, u64::MAX, acc, on_step).unwrap_or(s)
}

/// Like [`dopri5`], but gives up with `None` after `attempts` step attempts,
/// rejected ones included. For input from files, which could otherwise compute
/// forever.
pub fn dopri5_bounded(
    mut s: State,
    t_end: f64,
    tol: Tolerance,
    mut attempts: u64,
    acc: impl Fn(f64, Vec3) -> Vec3,
    mut on_step: impl FnMut(&State),
) -> Option<State> {
    // Steps do not shrink below 1 ms; a step of that size is accepted whatever
    // its error.
    const MIN_STEP: f64 = 1e-3;
    let mut h: f64 = 10.0;
    while s.t < t_end {
        attempts = attempts.checked_sub(1)?;
        let last = s.t + h >= t_end;
        let step = if last { t_end - s.t } else { representable_step(s.t, h) };

        // Stages: position derivative `kp` (a velocity) and velocity derivative
        // `kv` (an acceleration).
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
            // The last stage is at the same time the solution of 5th order.
            next = State { t: s.t + step, pos: p, vel: v };
        }

        // The larger of the two errors relative to its tolerance; at most 1
        // accepts.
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
        // Next step from the error, which scales with h⁵, with a safety factor
        // of 0.9 and growth limited to a factor of 0.2 to 5.
        h = (step * (0.9 * err.max(1e-10).powf(-0.2)).clamp(0.2, 5.0)).max(MIN_STEP);
    }
    Some(s)
}
