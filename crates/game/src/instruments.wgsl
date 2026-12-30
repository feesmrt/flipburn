// HUD instruments from signed distance functions, sharp at any pixel density. UI material shader
// with one fragment pass; `head.x` selects lens, single symbol or soft backdrop.
//
// Units: design points, origin in the middle of the node, y down. Colours are given in sRGB and
// converted to linear; the accumulated colour is premultiplied and un-premultiplied at the end.
#import bevy_ui::ui_vertex_output::UiVertexOutput

// Same layout as `Params` in `instruments.rs`.
struct Params {
    // Kind (0 lens, 1 symbol, 2 backdrop, 3 docking display), half width, symbol, opacity.
    head: vec4<f32>,
    // Engine, throttle lever (< 0: none), delta-v, unused.
    arcs: vec4<f32>,
    // Radii of the rings at 10°, 30°, 90° and the rim.
    rings: vec4<f32>,
    // Position, symbol and opacity; symbol < 0: invisible. The active one has opacity 2.
    marks: array<vec4<f32>, 8>,
    // Docking display only. Cross: position, tolerance radius, 1 if good.
    cross: vec4<f32>,
    // Ring of the angle error: position, radius, 1 if good.
    ring: vec4<f32>,
    // Direction of the notch on the ring, unused.
    notch: vec4<f32>,
    // Mark of the motion: position, symbol (0 prograde, 1 retrograde, < 0: none), unused.
    heading: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: Params;

const PI: f32 = 3.14159265;
// Ends of the arcs, measured from the horizontal (40°).
const SPAN: f32 = 0.69813170;

// sRGB to linear (approximation without the linear toe).
fn lin(c: vec3<f32>) -> vec3<f32> {
    return pow((c + 0.055) / 1.055, vec3<f32>(2.4));
}
fn ice() -> vec3<f32> { return lin(vec3<f32>(0.863, 0.922, 0.949)); }
fn ground() -> vec3<f32> { return lin(vec3<f32>(0.027, 0.075, 0.102)); }
fn teal() -> vec3<f32> { return lin(vec3<f32>(0.310, 0.890, 0.757)); }
fn amber() -> vec3<f32> { return lin(vec3<f32>(1.0, 0.690, 0.341)); }
fn coral() -> vec3<f32> { return lin(vec3<f32>(1.0, 0.435, 0.569)); }
fn violet() -> vec3<f32> { return lin(vec3<f32>(0.561, 0.659, 1.0)); }

// Colour of a symbol kind: the order of `Aim::ALL`.
fn tint(kind: i32) -> vec3<f32> {
    switch kind {
        case 0: { return teal(); }
        case 1: { return amber(); }
        case 2, 3: { return coral(); }
        default: { return violet(); }
    }
}

// Units per pixel, for antialiasing.
var<private> aa: f32;
// Accumulated colour, premultiplied.
var<private> acc: vec4<f32>;

// Coverage of a signed distance, antialiased over one pixel.
fn cover(d: f32) -> f32 {
    return clamp(0.5 - d / aa, 0.0, 1.0);
}

// Paints a colour with alpha over what is there.
fn over(rgb: vec3<f32>, a: f32) {
    acc = vec4<f32>(rgb * a, a) + acc * (1.0 - a);
}

// Distance to the line segment from `a` to `b`.
fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

// Line of width `w`, never thinner than a pixel.
fn line(d: f32, w: f32) -> f32 {
    return cover(d - 0.5 * max(w, aa));
}

// Distance to the centre line of a symbol of size `s` (and, if filled, to its area): diamond,
// diamond with bar, corner brackets (with dot), chevrons up and down, circle, dashed circle.
fn outline(p: vec2<f32>, kind: i32, s: f32) -> f32 {
    let q = abs(p);
    switch kind {
        case 0, 1: {
            var d = abs(q.x + q.y - s) * 0.7071;
            if kind == 1 { d = min(d, segment(q, vec2<f32>(0.0), vec2<f32>(0.45 * s, 0.0))); }
            return d;
        }
        case 2, 3: {
            var d = min(segment(q, vec2<f32>(s, 0.4 * s), vec2<f32>(s, s)),
                        segment(q, vec2<f32>(s, s), vec2<f32>(0.4 * s, s)));
            if kind == 3 { d = min(d, segment(q, vec2<f32>(0.0), vec2<f32>(0.35 * s, 0.35 * s))); }
            return d;
        }
        case 4, 5: {
            let y = select(p.y, -p.y, kind == 5);
            return segment(vec2<f32>(q.x, y), vec2<f32>(0.0, -0.75 * s), vec2<f32>(s, 0.7 * s));
        }
        default: {
            let d = abs(length(p) - 0.85 * s);
            if kind == 6 { return d; }
            // Dashed: eight strokes, rounded at both ends.
            let step = PI / 4.0;
            let angle = atan2(p.y, p.x);
            let off = angle - (floor(angle / step) + 0.5) * step;
            let along = max(abs(off) - 0.24 * step, 0.0) * length(p);
            return length(vec2<f32>(d, along));
        }
    }
}

// Draws a symbol with dark outline so that covered ones and bright ground stand out.
fn symbol(p: vec2<f32>, kind: i32, s: f32, alpha: f32) {
    let color = tint(kind);
    let width = 0.25 * s;
    var d = outline(p, kind, s);
    let dotted = kind == 0 || kind == 2 || kind == 6;
    if dotted { d = min(d, max(length(p) - 0.12 * s, 0.0)); }
    over(ground(), cover(d - 0.5 * width - 0.22 * s) * 0.85 * alpha);
    if kind == 0 {
        over(color, cover((abs(p.x) + abs(p.y) - s) * 0.7071) * 0.12 * alpha);
    }
    over(color, line(d, width) * alpha);
    if dotted { over(color, cover(length(p) - 0.21 * s) * alpha); }
}

// Distance to an arc right of the centre with round ends; `a0` and `a1` are angles, positive
// downwards.
fn arc(p: vec2<f32>, radius: f32, a0: f32, a1: f32) -> f32 {
    let angle = atan2(p.y, p.x);
    if angle >= a0 && angle <= a1 { return abs(length(p) - radius); }
    let a = radius * vec2<f32>(cos(a0), sin(a0));
    let b = radius * vec2<f32>(cos(a1), sin(a1));
    return min(length(p - a), length(p - b));
}

// Scale from bottom to top, filled up to `share` (0 to 1).
fn gauge(p: vec2<f32>, radius: f32, share: f32, color: vec3<f32>) {
    let track = arc(p, radius, -SPAN, SPAN);
    over(ground(), cover(track - 4.5) * 0.8);
    over(ice(), line(track, 4.0) * 0.035);
    if share > 0.002 {
        let top = SPAN - 2.0 * SPAN * clamp(share, 0.0, 1.0);
        over(color, line(arc(p, radius, top, SPAN), 4.0));
    }
}

// Ground, rim and ticks of the disc.
fn disc(p: vec2<f32>) {
    let rim = u.rings.w;
    let r = length(p);
    over(ground(), cover(r - rim - 4.0) * 0.86);
    // Faint shimmer towards the rim.
    over(ice(), cover(r - rim - 4.0) * 0.008 * smoothstep(0.4, 1.0, r / rim));
    over(ice(), line(abs(r - rim - 4.0), 0.8) * 0.06);
    over(ice(), line(abs(r - rim), 0.8) * 0.045);
    // Ticks every 10°, every third one longer.
    let step = PI / 18.0;
    let angle = atan2(p.y, p.x);
    let index = round(angle / step);
    let across = abs(angle - index * step) * r;
    let long = abs(index - 3.0 * round(index / 3.0)) < 0.5;
    let inner = rim - select(2.5, 6.0, long);
    let along = max(max(inner - r, r - rim), 0.0);
    over(ice(), line(length(vec2<f32>(across, along)), 0.9) * select(0.1, 0.3, long));
}

// Left the engine (with a notch for the throttle lever), right delta-v.
fn gauges(p: vec2<f32>) {
    let left = vec2<f32>(-p.x, p.y);
    let radius = u.rings.w + 14.0;
    gauge(left, radius, u.arcs.x, amber());
    let dv = select(teal(), coral(), u.arcs.z < 0.1);
    gauge(p, radius, u.arcs.z, dv);
    if u.arcs.y >= 0.0 {
        let a = SPAN - 2.0 * SPAN * clamp(u.arcs.y, 0.0, 1.0);
        let dir = vec2<f32>(cos(a), sin(a));
        let notch = segment(left, dir * (radius - 6.0), dir * (radius + 6.0));
        over(ground(), cover(notch - 2.0) * 0.9);
        over(ice(), line(notch, 1.6));
    }
}

// The course lens: the disc with rings, dashed line to the active mark, nose, marks and the two
// gauges.
fn lens(p: vec2<f32>) {
    disc(p);
    let r = length(p);
    over(ice(), line(abs(r - u.rings.x), 0.8) * 0.085);
    over(ice(), line(abs(r - u.rings.y), 0.8) * 0.065);
    over(ice(), line(abs(r - u.rings.z), 1.2) * 0.19);

    // Dashed from the nose to the active mark.
    for (var i = 0; i < 8; i++) {
        let m = u.marks[i];
        if m.z < 0.0 || m.w < 1.5 { continue; }
        let reach = length(m.xy) - 13.0;
        if reach <= 14.0 { continue; }
        let dir = normalize(m.xy);
        let t = clamp(dot(p, dir), 14.0, reach);
        let dash = fract((t - 14.0) / 7.0) * 7.0;
        let gap = max(abs(dash - 1.8) - 1.8, 0.0);
        over(tint(i32(m.z)), line(length(vec2<f32>(length(p - dir * t), gap)), 1.4) * 0.9);
    }

    // Nose.
    let q = vec2<f32>(abs(p.x), p.y);
    var nose = segment(q, vec2<f32>(7.0, 0.0), vec2<f32>(19.0, 0.0));
    nose = min(nose, segment(p, vec2<f32>(0.0, -13.0), vec2<f32>(0.0, -7.0)));
    nose = min(nose, max(r - 0.8, 0.0));
    over(ground(), cover(nose - 2.6) * 0.7);
    over(ice(), line(nose, 2.2));

    for (var i = 0; i < 8; i++) {
        let m = u.marks[i];
        if m.z < 0.0 { continue; }
        let lit = m.w > 1.5;
        let at = p - m.xy;
        if lit {
            over(tint(i32(m.z)), 0.10 * clamp(1.0 - length(at) / 19.0, 0.0, 1.0));
        }
        symbol(at, i32(m.z), select(6.8, 8.6, lit), min(m.w, 1.0));
    }

    gauges(p);
}

// The docking display, seen out of the hatch: the hatch in the middle with the circle within which
// the cross is good, the cross of the approach axis, the ring of the angle with its notch and
// prograde or retrograde of the motion towards the dock.
fn docking(p: vec2<f32>) {
    disc(p);
    let q = abs(p);
    // Faint axes towards the four key letters.
    let axes = min(segment(q, vec2<f32>(u.cross.z + 4.0, 0.0), vec2<f32>(74.0, 0.0)),
                   segment(q, vec2<f32>(0.0, u.cross.z + 4.0), vec2<f32>(0.0, 74.0)));
    over(ice(), line(axes, 0.8) * 0.12);
    over(ice(), line(abs(length(p) - u.cross.z), 1.0) * 0.55);
    over(ice(), cover(length(p) - 1.6) * 0.8);

    let ring_color = select(ice(), teal(), u.ring.w > 0.5);
    let at = p - u.ring.xy;
    let circle = abs(length(at) - u.ring.z);
    let dir = u.notch.xy;
    let notch = segment(at, dir * (u.ring.z - 5.0), dir * (u.ring.z + 5.0));
    over(ground(), cover(min(circle, notch) - 2.4) * 0.6);
    over(ring_color, line(circle, 1.6));
    over(ring_color, line(notch, 3.6));

    let color = select(ice(), teal(), u.cross.w > 0.5);
    let c = p - u.cross.xy;
    let reach = length(u.cross.xy);
    // Dashed from the hatch to the cross: the way to fly.
    if u.cross.w < 0.5 && reach > u.cross.z + 14.0 {
        let along = u.cross.xy / reach;
        let t = clamp(dot(p, along), u.cross.z + 3.0, reach - 11.0);
        let dash = fract(t / 7.0) * 7.0;
        let gap = max(abs(dash - 1.8) - 1.8, 0.0);
        over(color, line(length(vec2<f32>(length(p - along * t), gap)), 1.4) * 0.7);
    }
    let a = abs(c);
    let cross = min(segment(a, vec2<f32>(3.0, 0.0), vec2<f32>(9.0, 0.0)),
                    segment(a, vec2<f32>(0.0, 3.0), vec2<f32>(0.0, 9.0)));
    over(ground(), cover(cross - 3.0) * 0.85);
    over(color, line(cross, 2.6));
    over(color, cover(length(c) - 1.5));

    // On top: it is larger than the cross, so on it both remain visible.
    if u.heading.z >= 0.0 {
        symbol(p - u.heading.xy, i32(u.heading.z), 11.0, 1.0);
    }

    gauges(p);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    acc = vec4<f32>(0.0);
    let mode = i32(u.head.x);
    // Soft dark ground behind text.
    if mode == 2 {
        // Soft dark ground behind text.
        let q = abs(in.uv - 0.5) * 2.0;
        let d = length(pow(q, vec2<f32>(2.0)));
        return vec4<f32>(vec3<f32>(0.0), u.head.w * (1.0 - smoothstep(0.35, 1.0, d)));
    }
    let p = (in.uv - 0.5) * 2.0 * u.head.y;
    aa = 2.0 * u.head.y / in.size.x;
    if mode == 0 {
        lens(p);
    } else if mode == 3 {
        docking(p);
    } else {
        symbol(p, i32(u.head.z), u.head.y * 0.66, u.head.w);
    }
    return vec4<f32>(acc.rgb / max(acc.a, 1e-5), acc.a);
}
