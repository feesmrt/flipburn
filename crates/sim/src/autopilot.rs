//! „Flip and burn“: beschleunigen, wenden, abbremsen.
//!
//! Gesucht sind zwei Δv-Vektoren (Schub- und Bremsphase). Ihre Länge bestimmt
//! bei fester Beschleunigung die Brenndauer, ihre Richtung die Ausrichtung des
//! Schiffs. Das ergibt sechs Unbekannte für sechs Bedingungen: Position und
//! Geschwindigkeit relativ zum Ziel. Ein Newton-Verfahren löst das unter
//! voller Gravitation.

use crate::{
    Body, State, Vec3,
    attitude::{NOSE, angle_between, turn_time},
    ephemeris::gravity,
    integrator::{Tolerance, dopri5, dopri5_bounded},
    vessel::Vessel,
};

/// Gewünschter Endzustand relativ zu einem Körper.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub body: Body,
    pub offset: Vec3,
    pub velocity: Vec3,
}

impl Target {
    /// Punkt auf einer Kreisbahn mit Radius `r`. `radial` zeigt vom Körper zum
    /// Punkt, `normal` ist die Bahnnormale (darf nicht parallel dazu sein).
    pub fn circular_orbit(body: Body, r: f64, radial: Vec3, normal: Vec3) -> Self {
        let up = radial.normalize();
        Self {
            body,
            offset: up * r,
            velocity: normal.cross(up).normalize() * (body.mu() / r).sqrt(),
        }
    }

    pub fn state(&self, t: f64) -> State {
        let b = self.body.state(t);
        State { t, pos: b.pos + self.offset, vel: b.vel + self.velocity }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub start: State,
    /// Schubbeschleunigung in m/s².
    pub accel: f64,
    /// Dauer des Wendemanövers ohne Schub in s.
    pub flip_time: f64,
    pub boost: Vec3,
    pub brake: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidInput,
    /// Newton-Verfahren ist nicht konvergiert, z. B. bei zu wenig Schub.
    NoConvergence,
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "ungültige Eingabe",
            Self::NoConvergence => "keine Flugbahn gefunden",
        })
    }
}
impl std::error::Error for PlanError {}

impl Plan {
    pub fn delta_v(&self) -> f64 {
        self.boost.length() + self.brake.length()
    }
    pub fn duration(&self) -> f64 {
        self.delta_v() / self.accel + self.flip_time
    }
    /// Phasen als (Endzeit, Schubbeschleunigung).
    pub fn phases(&self) -> [(f64, Vec3); 3] {
        let t1 = self.start.t + self.boost.length() / self.accel;
        let t2 = t1 + self.flip_time;
        [
            (t1, self.boost.normalize() * self.accel),
            (t2, Vec3::ZERO),
            (t2 + self.brake.length() / self.accel, self.brake.normalize() * self.accel),
        ]
    }
    /// Schubbeschleunigung zur Zeit `t`.
    pub fn thrust(&self, t: f64) -> Vec3 {
        if t < self.start.t {
            return Vec3::ZERO;
        }
        self.phases().into_iter().find(|p| t < p.0).map_or(Vec3::ZERO, |p| p.1)
    }
    /// Verbrauchtes Δv bis zur Zeit `t`.
    pub fn delta_v_used(&self, t: f64) -> f64 {
        let burn = |from: f64, dv: Vec3| ((t - from) * self.accel).clamp(0.0, dv.length());
        burn(self.start.t, self.boost) + burn(self.phases()[1].0, self.brake)
    }
    /// Fliegt den Plan ab und liefert den Endzustand.
    pub fn fly(&self, mut on_step: impl FnMut(&State)) -> State {
        let mut s = self.start;
        for (end, thrust) in self.phases() {
            s = dopri5(s, end, Tolerance::default(), |t, p| gravity(t, p) + thrust, &mut on_step);
        }
        s
    }

    /// Wie [`Plan::fly`] mit höchstens `attempts` Schrittversuchen je Phase.
    pub(crate) fn fly_bounded(&self, attempts: u64, mut on_step: impl FnMut(&State)) -> bool {
        let mut s = self.start;
        for (end, thrust) in self.phases() {
            let acc = |t, p| gravity(t, p) + thrust;
            let tol = Tolerance::default();
            let Some(next) = dopri5_bounded(s, end, tol, attempts, acc, &mut on_step) else {
                return false;
            };
            s = next;
        }
        true
    }

    fn miss(&self, target: &Target) -> [f64; 6] {
        let end = self.fly(|_| {});
        let goal = target.state(end.t);
        let (p, v) = (end.pos - goal.pos, end.vel - goal.vel);
        [p.x, p.y, p.z, v.x, v.y, v.z]
    }

    fn nudge(&self, i: usize, d: f64) -> Self {
        let mut plan = *self;
        let v = if i < 3 { &mut plan.boost } else { &mut plan.brake };
        match i % 3 {
            0 => v.x += d,
            1 => v.y += d,
            _ => v.z += d,
        }
        plan
    }
}

/// Plant einen Flug von `start` nach `target` mit konstanter Beschleunigung.
///
/// Unter etwa 0,1 g konvergiert das Verfahren nicht für jedes Startdatum.
/// Die Bahn wird nicht auf Kollisionen geprüft.
pub fn flip_and_burn(
    start: State,
    target: &Target,
    accel: f64,
    flip_time: f64,
) -> Result<Plan, PlanError> {
    if !(accel.is_finite() && accel > 0.0 && flip_time.is_finite() && flip_time >= 0.0) {
        return Err(PlanError::InvalidInput);
    }
    // Volle Newton-Schritte sind meist schneller; gedämpft klappt es auch,
    // wenn eine Näherungsbahn dicht am Zielkörper vorbeiführt.
    let solve_from = |guess| refine(guess, target, false).or_else(|_| refine(guess, target, true));
    bang_bang_guess(start, target, accel, flip_time)
        .map_or(Err(PlanError::NoConvergence), solve_from)
        .or_else(|_| solve_from(symmetric_guess(start, target, accel, flip_time)))
}

/// Anteil von `max_accel`, mit dem neu geplant wird; der Rest ist Reserve für
/// die Regelung.
pub const PLAN_MARGIN: f64 = 0.95;
/// Ausweichstufen für [`replan`]: Führt die Anflugrichtung durch den
/// Zielkörper, dreht sanfteres Beschleunigen sie oft daneben.
const FALLBACK_MARGINS: [f64; 3] = [PLAN_MARGIN, 0.8, 0.6];
/// Wendezeit neuer Pläne in s.
pub const REPLAN_FLIP_TIME: f64 = 120.0;
/// Zeit zum Einschwingen nach einer Drehung in s.
const SETTLE_TIME: f64 = 15.0;

/// Plant aus der laufenden Bewegung neu. Der Plan beginnt erst, wenn das
/// Schiff die neue Schubrichtung erreicht haben kann; bis dahin fliegt es
/// antriebslos.
pub fn replan(vessel: &Vessel, target: &Target) -> Result<Plan, PlanError> {
    let limits = vessel.limits();
    let now = vessel.state();
    let nose = vessel.attitude().rotate(NOSE);
    // Laufende Drehung abbremsen und das dabei Verdrehte zurückholen.
    let stop = 2.0 * vessel.rates().length() / limits.accel;
    let mut delay = stop + SETTLE_TIME;
    let mut round = 0;
    loop {
        let start = dopri5(now, now.t + delay, Tolerance::default(), gravity, |_| {});
        let mut result = Err(PlanError::NoConvergence);
        for margin in FALLBACK_MARGINS {
            let accel = margin * vessel.max_accel();
            result = result.or_else(|_| flip_and_burn(start, target, accel, REPLAN_FLIP_TIME));
            if result.is_ok() {
                break;
            }
        }
        let plan = result?;
        let need = stop + turn_time(angle_between(nose, plan.boost), limits) + SETTLE_TIME;
        round += 1;
        if need <= delay || round == 4 {
            return Ok(plan);
        }
        delay = need + 5.0;
    }
}

/// Newton-Verfahren mit numerischer Jacobi-Matrix.
fn refine(mut plan: Plan, target: &Target, damped: bool) -> Result<Plan, PlanError> {
    for _ in 0..60 {
        let miss = plan.miss(target);
        let (p, v) = split(miss);
        if !(p.is_finite() && v.is_finite()) {
            return Err(PlanError::NoConvergence);
        }
        // 10 m und 1 cm/s genügen; den Rest erledigt später die Regelung.
        if p < 10.0 && v < 0.01 {
            return Ok(plan);
        }
        const D: f64 = 1.0;
        let mut m = [[0.0; 7]; 6];
        for col in 0..6 {
            let shifted = plan.nudge(col, D).miss(target);
            for (row, line) in m.iter_mut().enumerate() {
                line[col] = (shifted[row] - miss[row]) / D;
            }
        }
        for row in 0..6 {
            m[row][6] = -miss[row];
            // Zeilen auf vergleichbare Größe bringen.
            let scale = m[row][..6].iter().fold(0.0_f64, |a, x| a.max(x.abs()));
            m[row].iter_mut().for_each(|x| *x /= scale);
        }
        let step = solve(m).ok_or(PlanError::NoConvergence)?;
        // Nahe am Ziel ist das Schwerefeld stark nichtlinear. Deshalb den
        // Schritt halbieren, bis er die Abweichung wirklich verkleinert.
        let norm = step.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut damping = (0.5 * plan.delta_v() / norm).min(1.0);
        let current = merit(miss);
        plan = loop {
            let trial = step.iter().enumerate().fold(plan, |q, (i, d)| q.nudge(i, d * damping));
            if !damped || merit(trial.miss(target)) < current {
                break trial;
            }
            damping *= 0.5;
            if damping < 1e-4 {
                return Err(PlanError::NoConvergence);
            }
        };
    }
    Err(PlanError::NoConvergence)
}

/// Gewichtete Abweichung: 1 m/s zählt so viel wie 10 km.
fn merit(m: [f64; 6]) -> f64 {
    let (p, v) = split(m);
    p + 1e4 * v
}

fn split(m: [f64; 6]) -> (f64, f64) {
    (Vec3::new(m[0], m[1], m[2]).length(), Vec3::new(m[3], m[4], m[5]).length())
}

/// Startwert ohne Gravitation für beliebige Anfangsgeschwindigkeit.
///
/// Mit `b1 + b2 = Δv(T)`, `t1 = |b1|/a`, `t2 = |b2|/a` und
/// `T = t1 + Wende + t2` folgt aus der Position
/// `b1 = (2d - Δv·t2) / (T + Wende)` mit `d = Ziel(T) - p0 - v0·T`.
/// `|Δv - b1| = a·t2` ist dann quadratisch in `t2`; die Gesamtzeit `T` wird
/// durch Intervallhalbierung gesucht.
fn bang_bang_guess(start: State, target: &Target, accel: f64, flip_time: f64) -> Option<Plan> {
    // Überschuss der Brenn- und Wendezeit über `total`, dazu die Schubphase.
    let eval = |total: f64| {
        let goal = target.state(start.t + total);
        let dv = goal.vel - start.vel;
        let d = goal.pos - start.pos - start.vel * total;
        let k = total + flip_time;
        let a = dv * k - d * 2.0;
        let c = (accel * k).powi(2) - dv.dot(dv);
        if c <= 0.0 {
            return (f64::INFINITY, Vec3::ZERO, dv);
        }
        let b = a.dot(dv);
        let t2 = (b + (b * b + c * a.dot(a)).sqrt()) / c;
        let boost = (d * 2.0 - dv * t2) * (1.0 / k);
        (boost.length() / accel + t2 + flip_time - total, boost, dv)
    };
    let (mut low, mut high) = (flip_time, flip_time + 1.0);
    while eval(high).0 > 0.0 {
        (low, high) = (high, high * 1.1 + 1.0);
        if high > 1e9 {
            return None;
        }
    }
    for _ in 0..50 {
        let mid = 0.5 * (low + high);
        if eval(mid).0 > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let (_, boost, dv) = eval(high);
    Some(Plan { start, accel, flip_time, boost, brake: dv - boost })
}

/// Ersatz-Startwert für fast ruhende Starts: Fixpunktiteration über
/// `t = 2·√(d(t)/a)`.
fn symmetric_guess(start: State, target: &Target, accel: f64, flip_time: f64) -> Plan {
    let mut burn = 0.0;
    let mut dir = Vec3::ZERO;
    let mut dv = Vec3::ZERO;
    for _ in 0..50 {
        let total = burn + flip_time;
        let goal = target.state(start.t + total);
        dv = goal.vel - start.vel;
        let d = goal.pos - start.pos - (start.vel + goal.vel) * (0.5 * total);
        dir = d.normalize();
        burn = 2.0 * (d.length() / accel).sqrt();
    }
    let half = dir * (0.5 * burn * accel);
    Plan { start, accel, flip_time, boost: half + dv * 0.5, brake: -half + dv * 0.5 }
}

/// Gauß-Elimination mit Spaltenpivotisierung.
fn solve(mut m: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for c in 0..6 {
        let pivot = (c..6).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
        m.swap(c, pivot);
        if m[c][c].abs() < 1e-14 || !m[c][c].is_finite() {
            return None;
        }
        let pivot_row = m[c];
        for row in m.iter_mut().skip(c + 1) {
            let f = row[c] / pivot_row[c];
            row.iter_mut().zip(pivot_row).for_each(|(x, p)| *x -= f * p);
        }
    }
    let mut x = [0.0; 6];
    for r in (0..6).rev() {
        let sum: f64 = (r + 1..6).map(|c| m[r][c] * x[c]).sum();
        x[r] = (m[r][6] - sum) / m[r][r];
    }
    Some(x)
}
