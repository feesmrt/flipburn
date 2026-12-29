//! Linien der Karte: Kurven im Raum zu glatten, verdeckten Linienzügen in
//! Bildpunkten, und daraus Dreiecke mit weichen Rändern.

use super::Eye;
use sim::Vec3;

/// So weit darf eine Sehne von der Kurve abweichen, in Pixeln.
const TOLERANCE: f64 = 0.2;
/// Tiefste Teilung eines Anfangsstücks.
const DEPTH: u32 = 22;
/// Rand um das Fenster, in dem noch geschnitten wird.
const MARGIN: f64 = 16.0;

/// Kugel, die Linien verdeckt.
#[derive(Clone, Copy, Debug)]
pub struct Occluder {
    pub center: Vec3,
    pub radius: f64,
}

/// Ob `p` vom Auge aus hinter oder in einer der Kugeln liegt.
pub fn covered(eye: Vec3, p: Vec3, occluders: &[Occluder]) -> bool {
    let d = p - eye;
    let len = d.dot(d);
    occluders.iter().any(|o| {
        let c = o.center - eye;
        let s = (c.dot(d) / len.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        (d * s - c).length() < o.radius
    })
}

/// Punkt eines Linienzugs mit dem Kurvenparameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub px: [f64; 2],
    pub u: f64,
}

#[derive(Clone, Copy)]
struct Sample {
    u: f64,
    /// Kamerakoordinaten.
    v: Vec3,
    p: Vec3,
}

struct Tracer<'a, F> {
    eye: &'a Eye,
    occluders: &'a [Occluder],
    /// Bildmitte und -radius jeder Kugel, falls vor der Kamera.
    discs: Vec<([f64; 2], f64)>,
    curve: F,
}

impl<F: Fn(f64) -> Vec3> Tracer<'_, F> {
    fn sample(&self, u: f64) -> Sample {
        let p = (self.curve)(u);
        Sample { u, p, v: self.eye.view(p) }
    }

    /// Ob zwischen `a` und `b` noch geteilt werden muss.
    fn split(&self, a: &Sample, m: &Sample, b: &Sample) -> bool {
        let near = self.eye.near;
        // Wie weit die Kurve von der Sehne abweicht, im Raum.
        let chord = b.p - a.p;
        let off = m.p - a.p;
        let along = (off.dot(chord) / chord.dot(chord).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        let sag = (off - chord * along).length();
        if a.v.z < near && m.v.z < near && b.v.z < near {
            // Ganz hinter der Kamera, sofern nichts nach vorn ausbeult.
            return a.v.z.max(m.v.z).max(b.v.z) + 2.0 * sag >= near;
        }
        if a.v.z < near || m.v.z < near || b.v.z < near {
            // Die Sehne ist lang gegen den Abstand: erst verfeinern.
            return chord.length() > 0.02 * self.eye.distance || sag > 1e-4 * self.eye.distance;
        }
        let (pa, pm, pb) = (self.eye.screen(a.v), self.eye.screen(m.v), self.eye.screen(b.v));
        let bend = segment_distance(pm, pa, pb);
        let pad = MARGIN + 2.0 * bend;
        let [w, h] = self.eye.window;
        let outside = (0..2).any(|i| {
            let size = [w, h][i];
            pa[i].max(pm[i]).max(pb[i]) < -pad || pa[i].min(pm[i]).min(pb[i]) > size + pad
        });
        if outside {
            return false;
        }
        if bend > TOLERANCE {
            return true;
        }
        // Eine Kugel, die die Sehne schneidet, braucht feinere Stücke.
        let length = (pa[0] - pb[0]).hypot(pa[1] - pb[1]);
        self.discs
            .iter()
            .any(|&(c, r)| length > 0.5 * r.max(4.0) && segment_distance(c, pa, pb) < r)
    }

    fn refine(&self, a: Sample, b: Sample, depth: u32, out: &mut Vec<Sample>) {
        if depth < DEPTH {
            let m = self.sample(0.5 * (a.u + b.u));
            if self.split(&a, &m, &b) {
                self.refine(a, m, depth + 1, out);
                self.refine(m, b, depth + 1, out);
                return;
            }
        }
        out.push(b);
    }

    /// Letzter sichtbarer Punkt zwischen einem sichtbaren und einem verdeckten.
    fn edge(&self, seen: Sample, hidden: Sample) -> Sample {
        let (mut a, mut b) = (seen, hidden);
        for _ in 0..24 {
            let m = self.sample(0.5 * (a.u + b.u));
            if covered(self.eye.pos, m.p, self.occluders) {
                b = m;
            } else {
                a = m;
            }
        }
        a
    }
}

/// Abstand des Punkts zur Strecke in der Ebene.
pub fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let off = [p[0] - a[0], p[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    let k = ((off[0] * d[0] + off[1] * d[1]) / len.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (off[0] - d[0] * k).hypot(off[1] - d[1] * k)
}

/// Verfolgt die Kurve über die steigenden Stützstellen `knots` und liefert die
/// sichtbaren Stücke in Bildpunkten. Zwischen den Stützstellen wird so fein
/// geteilt, wie das Bild es braucht.
pub fn trace(
    eye: &Eye,
    occluders: &[Occluder],
    knots: &[f64],
    curve: impl Fn(f64) -> Vec3,
) -> Vec<Vec<Point>> {
    let discs = occluders
        .iter()
        .filter_map(|o| Some((eye.project(o.center)?, eye.radius(o.center, o.radius))))
        .collect();
    let tracer = Tracer { eye, occluders, discs, curve };
    let Some(&first) = knots.first() else { return Vec::new() };
    let mut samples = vec![tracer.sample(first)];
    for w in knots.windows(2) {
        let a = samples[samples.len() - 1];
        tracer.refine(a, tracer.sample(w[1]), 0, &mut samples);
    }

    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut open = false;
    let half = [0.5 * eye.window[0] + MARGIN, 0.5 * eye.window[1] + MARGIN];
    let middle = [0.5 * eye.window[0], 0.5 * eye.window[1]];
    let mut previous: Option<(Sample, bool)> = None;
    for s in samples {
        let hidden = covered(eye.pos, s.p, occluders);
        if let Some((a, was_hidden)) = previous {
            let segment = match (was_hidden, hidden) {
                (false, false) => Some((a, s)),
                (false, true) => Some((a, tracer.edge(a, s))),
                (true, false) => Some((tracer.edge(s, a), s)),
                (true, true) => None,
            };
            match segment.and_then(|(a, b)| clip(eye, a, b, middle, half)) {
                Some((p, q)) => {
                    let joins = open
                        && out
                            .last()
                            .and_then(|l| l.last())
                            .is_some_and(|l| (l.px[0] - p.px[0]).hypot(l.px[1] - p.px[1]) < 0.05);
                    if !joins {
                        out.push(vec![p]);
                    }
                    if let Some(line) = out.last_mut() {
                        line.push(q);
                    }
                    open = !hidden;
                }
                None => open = false,
            }
        }
        previous = Some((s, hidden));
    }
    out
}

/// Schneidet ein Stück auf die Ebene vor der Kamera und auf das Fenster.
fn clip(
    eye: &Eye,
    a: Sample,
    b: Sample,
    middle: [f64; 2],
    half: [f64; 2],
) -> Option<(Point, Point)> {
    let near = eye.near;
    if a.v.z < near && b.v.z < near {
        return None;
    }
    let cut = |from: Sample, to: Sample| {
        let k = (near - from.v.z) / (to.v.z - from.v.z);
        (from.v + (to.v - from.v) * k, from.u + (to.u - from.u) * k)
    };
    let (va, ua) = if a.v.z < near { cut(a, b) } else { (a.v, a.u) };
    let (vb, ub) = if b.v.z < near { cut(b, a) } else { (b.v, b.u) };
    let shift = |p: [f64; 2]| [p[0] - middle[0], p[1] - middle[1]];
    let (pa, pb) = (shift(eye.screen(va)), shift(eye.screen(vb)));
    let (ca, cb) = clip_segment(pa, pb, half)?;
    let length = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
    let at = |c: [f64; 2]| {
        let k = if length > 0.0 { (c[0] - pa[0]).hypot(c[1] - pa[1]) / length } else { 0.0 };
        Point { px: [c[0] + middle[0], c[1] + middle[1]], u: ua + (ub - ua) * k }
    };
    Some((at(ca), at(cb)))
}

/// Beschneidet die Strecke `a`–`b` auf das Rechteck `±half_size`
/// (Liang-Barsky). `None`, wenn nichts davon sichtbar ist.
pub fn clip_segment(a: [f64; 2], b: [f64; 2], half_size: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    if !a.iter().chain(&b).all(|v| v.is_finite()) {
        return None;
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for i in 0..2 {
        // Je Kante gilt `p * u <= q`.
        for (p, q) in [(-d[i], a[i] + half_size[i]), (d[i], half_size[i] - a[i])] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else if p < 0.0 {
                from = from.max(q / p);
            } else {
                to = to.min(q / p);
            }
        }
    }
    let at = |u: f64| std::array::from_fn(|i| (a[i] + d[i] * u).clamp(-half_size[i], half_size[i]));
    (from <= to).then(|| (at(from), at(to)))
}

/// Farbe in sRGB mit Deckung.
pub type Color = [f32; 4];

pub fn faded([r, g, b, a]: Color, k: f64) -> Color {
    [r, g, b, a * k.clamp(0.0, 1.0) as f32]
}

/// Dreiecke in Bildpunkten, in der Reihenfolge des Zeichnens.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    pub positions: Vec<[f32; 2]>,
    pub colors: Vec<Color>,
    pub indices: Vec<u32>,
}

impl Shapes {
    fn vertex(&mut self, p: [f64; 2], color: Color) -> u32 {
        self.positions.push([p[0] as f32, p[1] as f32]);
        self.colors.push(color);
        self.positions.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Linienzug mit Farbe je Punkt; die Ränder laufen über 1 Pixel aus.
    pub fn line(&mut self, points: &[[f64; 2]], width: f64, color: impl Fn(usize) -> Color) {
        // Gleiche Nachbarn hätten keine Richtung.
        let mut kept: Vec<(usize, [f64; 2])> = Vec::with_capacity(points.len());
        for (i, &p) in points.iter().enumerate() {
            if kept.last().is_none_or(|&(_, q)| (p[0] - q[0]).hypot(p[1] - q[1]) > 0.05) {
                kept.push((i, p));
            }
        }
        if kept.len() < 2 {
            return;
        }
        let normal = |a: [f64; 2], b: [f64; 2]| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0].hypot(d[1]);
            [-d[1] / l, d[0] / l]
        };
        // Sehr dünne Linien werden blasser statt schmaler.
        let core = (0.5 * width - 0.5).max(0.0);
        let thin = width.min(1.0);
        let mut last: Option<[u32; 4]> = None;
        for k in 0..kept.len() {
            let (i, p) = kept[k];
            let before = (k > 0).then(|| normal(kept[k - 1].1, p));
            let after = (k + 1 < kept.len()).then(|| normal(p, kept[k + 1].1));
            let (n, scale) = match (before, after) {
                (Some(a), Some(b)) => {
                    let m = [a[0] + b[0], a[1] + b[1]];
                    let l = m[0].hypot(m[1]);
                    if l < 1e-3 {
                        (b, 1.0)
                    } else {
                        let m = [m[0] / l, m[1] / l];
                        // Gehrung, an spitzen Ecken begrenzt.
                        (m, 1.0 / (m[0] * b[0] + m[1] * b[1]).max(0.5))
                    }
                }
                (Some(n), None) | (None, Some(n)) => (n, 1.0),
                (None, None) => return,
            };
            let c = color(i);
            let solid = faded(c, thin);
            let clear = faded(c, 0.0);
            let off = |d: f64| [p[0] + n[0] * d * scale, p[1] + n[1] * d * scale];
            let row = [
                self.vertex(off(core + 1.0), clear),
                self.vertex(off(core), solid),
                self.vertex(off(-core), solid),
                self.vertex(off(-core - 1.0), clear),
            ];
            if let Some(prev) = last {
                for j in 0..3 {
                    self.quad(prev[j], row[j], row[j + 1], prev[j + 1]);
                }
            }
            last = Some(row);
        }
    }

    /// Gestrichelt: `on` Pixel Strich, `off` Pixel Lücke.
    pub fn dashed(
        &mut self,
        points: &[[f64; 2]],
        width: f64,
        (on, off): (f64, f64),
        color: impl Fn(usize) -> Color,
    ) {
        for (start, piece) in dashes(points, on, off) {
            self.line(&piece, width, |_| color(start));
        }
    }

    /// Kreisring mit dem Radius `radius`.
    pub fn ring(&mut self, center: [f64; 2], radius: f64, width: f64, color: Color) {
        self.line(&circle(center, radius), width, |_| color);
    }

    /// Gefüllte Scheibe; vom Mittelpunkt zum Rand von `inner` nach `outer`.
    pub fn glow(&mut self, center: [f64; 2], radius: f64, inner: Color, outer: Color) {
        let points = circle(center, radius);
        let middle = self.vertex(center, inner);
        let first = self.positions.len() as u32;
        for &p in &points {
            self.vertex(p, outer);
        }
        for i in 0..points.len() as u32 - 1 {
            self.indices.extend([middle, first + i, first + i + 1]);
        }
    }

    pub fn disc(&mut self, center: [f64; 2], radius: f64, color: Color) {
        let inner = (radius - 0.5).max(0.0);
        self.glow(center, inner, color, color);
        let a = circle(center, inner);
        let n = a.len();
        let first = self.positions.len() as u32;
        for (i, &p) in a.iter().enumerate() {
            let q = circle_at(center, radius + 0.5, i % (n - 1), n - 1);
            self.vertex(p, color);
            self.vertex(q, faded(color, 0.0));
        }
        for i in 0..n as u32 - 1 {
            let k = first + 2 * i;
            self.quad(k, k + 1, k + 3, k + 2);
        }
    }

    /// Gefülltes konvexes Vieleck mit weichem Rand.
    pub fn polygon(&mut self, points: &[[f64; 2]], color: Color) {
        let first = self.positions.len() as u32;
        for &p in points {
            self.vertex(p, color);
        }
        for i in 1..points.len() as u32 - 1 {
            self.indices.extend([first, first + i, first + i + 1]);
        }
        let mut edge = points.to_vec();
        edge.extend(points.first());
        self.line(&edge, 1.0, |_| color);
    }
}

fn circle_at(center: [f64; 2], radius: f64, i: usize, n: usize) -> [f64; 2] {
    let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
    [center[0] + radius * c, center[1] + radius * s]
}

/// Geschlossener Kreis; die Zahl der Ecken wächst mit dem Radius.
pub fn circle(center: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    let n = (radius.max(0.0).sqrt() * 5.0).clamp(12.0, 1024.0) as usize;
    (0..=n).map(|i| circle_at(center, radius, i % n, n)).collect()
}

/// Zerlegt einen Linienzug in Striche; je Strich der Index seines Anfangs.
fn dashes(points: &[[f64; 2]], on: f64, off: f64) -> Vec<(usize, Vec<[f64; 2]>)> {
    let mut out: Vec<(usize, Vec<[f64; 2]>)> = Vec::new();
    // Weg innerhalb der laufenden Periode.
    let mut at = 0.0;
    let mut open = false;
    for (i, w) in points.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let point = |d: f64| {
            let k = d / length.max(f64::MIN_POSITIVE);
            [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
        };
        let mut done = 0.0;
        while done < length {
            let drawing = at < on;
            let left = if drawing { on - at } else { on + off - at };
            let step = left.min(length - done);
            if drawing {
                if !open {
                    out.push((i, vec![point(done)]));
                    open = true;
                }
                if let Some((_, piece)) = out.last_mut() {
                    piece.push(point(done + step));
                }
            }
            done += step;
            at += step;
            if at >= on - 1e-9 {
                open = false;
            }
            if at >= on + off - 1e-9 {
                at = 0.0;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{super::MapCam, super::Pose, *};

    const WINDOW: [f64; 2] = [1280.0, 720.0];

    fn eye(pitch: f64, distance: f64) -> Eye {
        MapCam::new(Pose { pitch, distance, ..Pose::default() }, None).eye(WINDOW, 0.0)
    }

    fn circle_curve(r: f64) -> impl Fn(f64) -> Vec3 {
        move |u| {
            let (s, c) = (std::f64::consts::TAU * u).sin_cos();
            Vec3::new(r * c, r * s, 0.0)
        }
    }

    const KNOTS: [f64; 9] = [0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0];

    #[test]
    fn curves_stay_round_at_any_zoom() {
        // Von oben: ein Kreis bleibt ein Kreis, jede Sehnenmitte liegt an ihm.
        let r = 1.5e11;
        for distance in [8e11, 4e11, 3e10, 1e8, 1e6] {
            // Blick auf einen Punkt der Bahn.
            let pose = Pose {
                pitch: super::super::MAX_PITCH,
                distance,
                point: Vec3::new(r, 0.0, 0.0),
                ..Pose::default()
            };
            let eye = MapCam::new(pose, None).eye(WINDOW, 0.0);
            let lines = trace(&eye, &[], &KNOTS, circle_curve(r));
            assert!(!lines.is_empty(), "{distance}");
            let points: usize = lines.iter().map(Vec::len).sum();
            assert!(points < 4000, "{distance}: {points}");
            for line in &lines {
                for w in line.windows(2) {
                    let mid = 0.5 * (w[0].u + w[1].u);
                    let exact = eye.screen(eye.view(circle_curve(r)(mid)));
                    let off = segment_distance(exact, w[0].px, w[1].px);
                    let inside =
                        (0.0..1280.0).contains(&exact[0]) && (0.0..720.0).contains(&exact[1]);
                    assert!(!inside || off < 0.6, "{distance}: {off}");
                }
            }
            // Die Linie geht durch den Fokuspunkt in der Bildmitte.
            let near = lines
                .iter()
                .flat_map(|l| l.windows(2))
                .map(|w| segment_distance([640.0, 360.0], w[0].px, w[1].px))
                .fold(f64::INFINITY, f64::min);
            assert!(near < 0.5, "{distance}: {near}");
        }
    }

    #[test]
    fn spheres_hide_what_is_behind_them() {
        let eye = eye(0.0, 1e9);
        let ball = [Occluder { center: Vec3::ZERO, radius: 1e8 }];
        // Kreis in der Ekliptik, von der Seite: hinten verdeckt, vorn davor.
        let lines = trace(&eye, &ball, &KNOTS, circle_curve(2e8));
        let us: Vec<f64> = lines.iter().flatten().map(|p| p.u).collect();
        // u = 0,25 liegt bei +y, also hinter der Kugel; 0,75 davor.
        assert!(!us.iter().any(|&u| (u - 0.25).abs() < 0.02));
        assert!(us.iter().any(|&u| (u - 0.75).abs() < 0.05));
        assert_eq!(lines.len(), 2);
        // Die Kanten liegen am Rand der Scheibe (Sehstrahl berührt die Kugel).
        let edge = eye.radius(Vec3::ZERO, 1e8);
        for line in &lines {
            for p in [line[0], *line.last().unwrap()] {
                let off = (p.px[0] - 640.0).hypot(p.px[1] - 360.0);
                if p.u > 0.05 && p.u < 0.45 {
                    assert!((off - edge).abs() < 1.0, "{off} {edge}");
                }
            }
        }
        assert!(covered(eye.pos, Vec3::ZERO, &ball));
        assert!(covered(eye.pos, Vec3::new(0.0, 3e8, 0.0), &ball));
        assert!(!covered(eye.pos, Vec3::new(0.0, -3e8, 0.0), &ball));
    }

    #[test]
    fn lines_behind_the_camera_end_cleanly() {
        let eye = eye(0.3, 1e9);
        // Eine Gerade durch das Auge hindurch.
        let lines = trace(&eye, &[], &[0.0, 1.0], |u| Vec3::new(1e7, (u - 0.5) * 1e11, 0.0));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].iter().all(|p| p.px[0].is_finite() && p.px[1].is_finite()));
        assert!(lines[0].iter().all(|p| (-20.0..1300.0).contains(&p.px[0])));
        assert!(trace(&eye, &[], &[], |_| Vec3::ZERO).is_empty());
    }

    #[test]
    fn clipping() {
        let clip = |a, b| clip_segment(a, b, [100.0, 50.0]);
        assert_eq!(clip([-1.0, 2.0], [3.0, 4.0]), Some(([-1.0, 2.0], [3.0, 4.0])));
        assert_eq!(clip([200.0, 0.0], [300.0, 0.0]), None);
        assert_eq!(clip([-500.0, 60.0], [500.0, 60.0]), None);
        assert_eq!(clip([90.0, 70.0], [130.0, 30.0]), None);
        assert_eq!(clip([-200.0, -100.0], [200.0, 100.0]), Some(([-100.0, -50.0], [100.0, 50.0])));
        assert_eq!(clip([-1e9, 10.0], [1e9, 10.0]), Some(([-100.0, 10.0], [100.0, 10.0])));
        assert_eq!(clip([0.0, 0.0], [0.0, 1e12]), Some(([0.0, 0.0], [0.0, 50.0])));
        assert_eq!(clip([1.0, 1.0], [1.0, 1.0]), Some(([1.0, 1.0], [1.0, 1.0])));
        assert_eq!(clip([f64::NAN, 0.0], [1.0, 1.0]), None);
    }

    #[test]
    fn strokes_and_dashes() {
        let mut shapes = Shapes::default();
        shapes.line(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], 3.0, |_| [1.0; 4]);
        assert_eq!(shapes.positions.len(), 12);
        assert_eq!(shapes.indices.len(), 36);
        // Außen liegt der Rand bei halber Breite plus halbem Pixel.
        assert_eq!(shapes.positions[0], [0.0, 2.0]);
        assert_eq!(shapes.colors[0][3], 0.0);
        assert!(shapes.indices.iter().all(|&i| (i as usize) < shapes.positions.len()));
        shapes.line(&[[0.0, 0.0], [0.0, 0.0]], 3.0, |_| [1.0; 4]);
        assert_eq!(shapes.positions.len(), 12);

        let pieces = dashes(&[[0.0, 0.0], [25.0, 0.0], [40.0, 0.0]], 6.0, 4.0);
        let spans: Vec<(f64, f64)> =
            pieces.iter().map(|(_, p)| (p[0][0], p[p.len() - 1][0])).collect();
        assert_eq!(spans, [(0.0, 6.0), (10.0, 16.0), (20.0, 26.0), (30.0, 36.0)]);
        let c = circle([1.0, 2.0], 400.0);
        assert_eq!(c.first(), c.last());
    }
}
