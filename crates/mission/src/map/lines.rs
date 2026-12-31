//! Lines of the map: curves in space become smooth, occluded polylines in pixels, and from those
//! triangles with soft edges. [`trace`] does the first step, [`Shapes`] the second.
//!
//! Curves and [`Occluder`] spheres are in world axes in metres; results are pixels with the origin
//! top left, y down. Curves are subdivided only as finely as the picture needs.

use super::Eye;
use sim::Vec3;

/// How far a chord may deviate from the curve, in pixels.
const TOLERANCE: f64 = 0.2;
/// Deepest subdivision of an initial piece.
const DEPTH: u32 = 22;
/// Margin around the window within which lines are still cut.
const MARGIN: f64 = 16.0;

/// Sphere that hides lines.
#[derive(Clone, Copy, Debug)]
pub struct Occluder {
    /// Centre in world axes.
    pub center: Vec3,
    /// Radius in m.
    pub radius: f64,
}

/// Whether `p`, seen from the eye, lies behind or inside one of the spheres.
pub fn covered(eye: Vec3, p: Vec3, occluders: &[Occluder]) -> bool {
    let d = p - eye;
    let len = d.dot(d);
    occluders.iter().any(|o| {
        let c = o.center - eye;
        let s = (c.dot(d) / len.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        (d * s - c).length() < o.radius
    })
}

/// Point of a polyline with its curve parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Pixel position.
    pub px: [f64; 2],
    /// Parameter of the curve at this point.
    pub u: f64,
}

#[derive(Clone, Copy)]
struct Sample {
    u: f64,
    /// Camera coordinates.
    v: Vec3,
    p: Vec3,
}

struct Tracer<'a, F> {
    eye: &'a Eye,
    occluders: &'a [Occluder],
    /// Centre and radius on screen of each sphere, if in front of the camera.
    discs: Vec<([f64; 2], f64)>,
    curve: F,
}

impl<F: Fn(f64) -> Vec3> Tracer<'_, F> {
    fn sample(&self, u: f64) -> Sample {
        let p = (self.curve)(u);
        Sample { u, p, v: self.eye.view(p) }
    }

    /// Whether there is still subdividing to do between `a` and `b`.
    fn split(&self, a: &Sample, m: &Sample, b: &Sample) -> bool {
        let near = self.eye.near;
        // How far the curve deviates from the chord, in space.
        let chord = b.p - a.p;
        let off = m.p - a.p;
        let along = (off.dot(chord) / chord.dot(chord).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        let sag = (off - chord * along).length();
        if a.v.z < near && m.v.z < near && b.v.z < near {
            // Entirely behind the camera, provided nothing bulges forward.
            return a.v.z.max(m.v.z).max(b.v.z) + 2.0 * sag >= near;
        }
        if a.v.z < near || m.v.z < near || b.v.z < near {
            // The chord is long compared with the distance: refine first.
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
        // A sphere that cuts the chord needs finer pieces.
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

    /// Last visible point between a visible and a hidden one.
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

/// Distance of the point from the line segment in the plane.
pub fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let off = [p[0] - a[0], p[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    let k = ((off[0] * d[0] + off[1] * d[1]) / len.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (off[0] - d[0] * k).hypot(off[1] - d[1] * k)
}

/// Follows the curve over the increasing `knots` and returns the visible pieces in pixels. Between
/// the knots it subdivides as finely as the picture needs.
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

/// Cuts a piece to the plane in front of the camera and to the window.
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

/// Clips the segment `a`–`b` to the rectangle `±half_size` (Liang-Barsky). `None` if none of it is
/// visible.
pub fn clip_segment(a: [f64; 2], b: [f64; 2], half_size: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    if !a.iter().chain(&b).all(|v| v.is_finite()) {
        return None;
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for i in 0..2 {
        // For each edge, `p * u <= q` holds.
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

/// sRGB colour with opacity.
pub type Color = [f32; 4];

/// The colour with its opacity multiplied by `k`, clamped to 0..1.
pub fn faded([r, g, b, a]: Color, k: f64) -> Color {
    [r, g, b, a * k.clamp(0.0, 1.0) as f32]
}

/// Triangles in pixels, in drawing order.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    /// Vertex positions in pixels.
    pub positions: Vec<[f32; 2]>,
    /// One colour per vertex.
    pub colors: Vec<Color>,
    /// Three vertex indices per triangle.
    pub indices: Vec<u32>,
}

impl Shapes {
    /// Adds `other` on top.
    pub fn append(&mut self, other: &Self) {
        let first = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.colors.extend(&other.colors);
        self.indices.extend(other.indices.iter().map(|i| first + i));
    }

    fn vertex(&mut self, p: [f64; 2], color: Color) -> u32 {
        self.positions.push([p[0] as f32, p[1] as f32]);
        self.colors.push(color);
        self.positions.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Polyline with a colour per point; the edges fade out over 1 pixel.
    pub fn line(&mut self, points: &[[f64; 2]], width: f64, color: impl Fn(usize) -> Color) {
        // Equal neighbours would have no direction.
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
        // Very thin lines get paler instead of narrower.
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
                        // Mitre joint, limited at sharp corners.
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

    /// Dashed: `on` pixels of dash, `off` pixels of gap.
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

    /// Circular ring with the radius `radius`.
    pub fn ring(&mut self, center: [f64; 2], radius: f64, width: f64, color: Color) {
        self.line(&circle(center, radius), width, |_| color);
    }

    /// Filled disc; from the centre to the rim the colour goes from `inner` to `outer`.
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

    /// Filled disc with a soft edge.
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

    /// Filled convex polygon with a soft edge.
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

/// Closed circle; the number of corners grows with the radius.
pub fn circle(center: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    let n = (radius.max(0.0).sqrt() * 5.0).clamp(12.0, 1024.0) as usize;
    (0..=n).map(|i| circle_at(center, radius, i % n, n)).collect()
}

/// Splits a polyline into dashes; with each dash the index of its start.
fn dashes(points: &[[f64; 2]], on: f64, off: f64) -> Vec<(usize, Vec<[f64; 2]>)> {
    let mut out: Vec<(usize, Vec<[f64; 2]>)> = Vec::new();
    // Distance travelled within the current period.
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
        // From above: a circle stays a circle, the middle of every chord lies on it.
        let r = 1.5e11;
        for distance in [8e11, 4e11, 3e10, 1e8, 1e6] {
            // Looking at a point of the orbit.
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
            // The line goes through the focus point in the middle of the picture.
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
        // Circle in the ecliptic, seen from the side: hidden at the back, in front of the ball at
        // the front.
        let lines = trace(&eye, &ball, &KNOTS, circle_curve(2e8));
        let us: Vec<f64> = lines.iter().flatten().map(|p| p.u).collect();
        // u = 0.25 is at +y, that is, behind the ball; 0.75 is in front of it.
        assert!(!us.iter().any(|&u| (u - 0.25).abs() < 0.02));
        assert!(us.iter().any(|&u| (u - 0.75).abs() < 0.05));
        assert_eq!(lines.len(), 2);
        // The edges lie at the rim of the disc (the line of sight touches the sphere).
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
        // A straight line through the eye.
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
        // On the outside the edge is at half the width plus half a pixel.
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
