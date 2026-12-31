// The jet of a main engine: glowing gas in a tube behind the nozzle, summed along the view ray.
//
// A hot core with the diamond pattern of a supersonic jet, a wider blue sheath with streaks that
// run aft, and a faint violet veil that spreads and fades. Everything only adds light. Lengths are
// in radii of the jet at its root; `s` runs aft along its axis.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

const STEPS = 28;

struct Jet {
    // From the scene to the jet: x along the nose, origin at the root, m.
    local_from_world: mat4x4<f32>,
    // Length and radius in m, power 0 to 1, time in s.
    shape: vec4<f32>,
    // Radius of the tube in jet radii (x).
    tube: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> jet: Jet;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let e = vec2(0.0, 1.0);
    let near = mix(mix(hash(i), hash(i + e.yxx), w.x), mix(hash(i + e.xyx), hash(i + e.yyx), w.x), w.y);
    let far = mix(mix(hash(i + e.xxy), hash(i + e.yxy), w.x), mix(hash(i + e.xyy), hash(i + 1.0), w.x), w.y);
    return mix(near, far, w.z);
}

// Light per length at the distance `s` aft and `p` beside the axis; `long` is the length.
fn glow(s: f32, p: vec2<f32>, long: f32) -> vec3<f32> {
    let u = s / long;
    let r = length(p);
    let power = jet.shape.z;
    let time = jet.shape.w;
    let fade = (1.0 - u) * (1.0 - u);

    // Diamonds: the core narrows and flares, bright where it is narrow, weaker with every cell.
    let cell = 1.9 + 0.7 * power;
    let phase = s / cell;
    let swing = abs(cos(3.14159 * phase));
    let decay = exp(-0.3 * phase);
    let thick = (0.13 + 0.3 * swing) * max(1.0 - 1.1 * u, 0.0) + 0.025;
    let knot = pow(1.0 - swing, 3.0) * decay;
    let core = exp(-2.2 * r * r / (thick * thick)) * exp(-2.6 * u) * (0.3 + 5.5 * knot);

    // Streaks: noise stretched along the axis, running aft.
    let flow = s * 0.55 - time * 14.0;
    let wide = 0.62 + 0.75 * sqrt(u);
    let q = p / wide;
    // Densest in a shell around the core, as in a real bell.
    let shell = exp(-5.0 * (r / wide - 0.45) * (r / wide - 0.45)) * exp(-1.6 * pow(r / wide, 4.0));
    let dense = shell * fade * exp(-1.8 * u);
    // The noise is the dear part: only where it shows.
    var streak = 0.5;
    if dense > 0.01 {
        streak = noise(vec3(q * 5.0, flow)) * 0.65 + noise(vec3(q * 11.0, flow * 2.1 + 7.0)) * 0.35;
    }
    let sheath = dense * (0.12 + 2.4 * streak * streak * streak);

    let far = r / (0.9 + 1.0 * u);
    let veil = exp(-2.6 * far * far) * fade * u * 1.6;

    return core * vec3(8.0, 10.5, 14.0)
        + sheath * vec3(0.4, 1.15, 3.2)
        + veil * vec3(0.2, 0.13, 0.5);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let radius = jet.shape.y;
    let long = jet.shape.x / radius;
    let eye = (jet.local_from_world * vec4(view.world_position, 1.0)).xyz / radius;
    let there = (jet.local_from_world * vec4(in.world_position.xyz, 1.0)).xyz / radius;
    let ray = normalize(there - eye);

    // The part of the ray inside the tube: between its two ends and inside its radius.
    let slope = select(ray.x, 1e-5, abs(ray.x) < 1e-5);
    let ends = vec2(-eye.x, -long - eye.x) / slope;
    var enter = max(min(ends.x, ends.y), 0.0);
    var leave = max(ends.x, ends.y);
    let a = dot(ray.yz, ray.yz);
    let b = dot(eye.yz, ray.yz);
    let c = dot(eye.yz, eye.yz) - jet.tube.x * jet.tube.x;
    if a > 1e-8 {
        let d = b * b - a * c;
        if d <= 0.0 {
            discard;
        }
        enter = max(enter, (-b - sqrt(d)) / a);
        leave = min(leave, (-b + sqrt(d)) / a);
    }
    if leave <= enter {
        discard;
    }

    let step = (leave - enter) / f32(STEPS);
    var light = vec3(0.0);
    for (var i = 0; i < STEPS; i += 1) {
        let p = eye + ray * (enter + (f32(i) + 0.5) * step);
        light += glow(clamp(-p.x, 0.0, long), p.yz, long);
    }
    // Looking along the jet the way through it is long: the gas shades itself, so it only grows
    // to a limit.
    light *= step * (0.45 + 0.55 * jet.shape.z);
    let brightest = max(light.x, max(light.y, light.z));
    light *= 1.0 / (1.0 + brightest / 16.0);
    // `AlphaMode::Add` blends premultiplied colours: without alpha nothing behind is darkened.
    return vec4(light, 0.0);
}
