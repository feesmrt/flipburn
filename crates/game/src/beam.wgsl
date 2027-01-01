// The tractor beam between the hatch and the piece it holds, drawn on the far side of a tube
// around it: a fine thread on the axis, three slowly twisting filaments, a faint sheath, wave
// fronts on the surface of the cone that run with the pull, and a few motes. Everything is
// solved along the view ray in closed form (no marching) and only adds light. Lengths in m; `x`
// runs from the hatch (0) to the piece.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

const SPACING: f32 = 6.0;
// Motes repeat after this length; the flow repeats after a multiple of it.
const CELL: f32 = 12.0;
const MOTES = 7;

struct Beam {
    // From the scene to the beam: x along it, origin at the hatch.
    local_from_world: mat4x4<f32>,
    // Length, radius at the hatch, radius at the piece, way the fronts have run.
    shape: vec4<f32>,
    // Strength 0 to 1, pull -1 to 1, time in s, angle of a pixel in rad.
    look: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> beam: Beam;

const TEAL = vec3<f32>(0.16, 0.62, 0.72);
const ICE = vec3<f32>(0.72, 0.94, 1.0);

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.547);
}

// A thin line of width `w` seen at distance `d`: never thinner than a pixel, then fainter.
fn line(d: f32, w: f32, px: f32) -> f32 {
    let wide = max(w, 0.8 * px);
    return exp(-d * d / (wide * wide)) * sqrt(w / wide);
}

fn radius(x: f32) -> f32 {
    return mix(beam.shape.y, beam.shape.z, clamp(x / beam.shape.x, 0.0, 1.0));
}

// Soft start at the hatch and soft end at the piece.
fn ends(x: f32) -> f32 {
    return smoothstep(0.0, 1.5, x) * (0.25 + 0.75 * smoothstep(0.0, 2.0, beam.shape.x - x));
}

// The wave fronts at `x`, 0 to 1: a soft front and a tail behind it, as seen in the direction of
// the flow.
fn crest(x: f32) -> f32 {
    var way = 1.0;
    if beam.look.y < 0.0 {
        way = -1.0;
    }
    let s = fract(way * (x + beam.shape.w) / SPACING + 0.1);
    let wave = smoothstep(0.0, 0.2, s) * (1.0 - smoothstep(0.2, 0.75, s));
    return wave * wave;
}

// Light of the wave fronts where the ray passes through the surface of the cone at `t`.
fn front(eye: vec3<f32>, ray: vec3<f32>, t: f32) -> f32 {
    let hit = eye + ray * t;
    let x = hit.x;
    if t <= 0.0 || x <= 0.0 || x >= beam.shape.x {
        return 0.0;
    }
    let n = hit.yz / max(length(hit.yz), 1e-4);
    let square = abs(dot(n, ray.yz));
    // Metres along the beam that one pixel covers there.
    let cover = beam.look.w * t * (1.0 + abs(ray.x) / max(square, 0.03));
    // Too fine to draw: the mean.
    let blur = clamp(3.0 * cover / SPACING - 0.2, 0.0, 1.0);
    let shown = mix(crest(x), 0.18, blur);
    // How far inside the silhouette the ray passes (1 through the middle, 0 at the rim): the
    // surface has no edge.
    let across = length(ray.yz);
    let inside = min(square / max(across, 0.02), 1.0);
    // Seen along the beam the rings stack up: fainter there, and none right before the eye.
    let axial = smoothstep(0.05, 0.45, across);
    let far = smoothstep(0.0, min(8.0, 0.8 * beam.shape.x), beam.shape.x - x);
    return shown * mix(inside * inside, 1.0, 1.0 - axial) * mix(0.35, 1.0, axial) * ends(x)
        // No ring in the plane of the piece: seen along the beam it would be a rim.
        * mix(far * far, 1.0, axial)
        * smoothstep(3.0, mix(30.0, 8.0, axial), t);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let long = beam.shape.x;
    let eye = (beam.local_from_world * vec4(view.world_position, 1.0)).xyz;
    let there = (beam.local_from_world * vec4(in.world_position.xyz, 1.0)).xyz;
    let ray = normalize(there - eye);

    // The part of the ray between the two ends of the beam.
    let slope = select(ray.x, 1e-5, abs(ray.x) < 1e-5);
    let cut = vec2(-eye.x, long - eye.x) / slope;
    let enter = max(min(cut.x, cut.y), 0.0);
    let leave = max(cut.x, cut.y);
    if leave <= enter {
        discard;
    }
    // The point closest to the axis. `across` is the sine of the angle to the axis.
    let a = max(dot(ray.yz, ray.yz), 1e-8);
    let across = sqrt(a);
    let closest = clamp(-dot(eye.yz, ray.yz) / a, enter, leave);
    let p = eye + ray * closest;
    let d = length(p.yz);
    let x = clamp(p.x, 0.0, long);
    let r = radius(x);
    let px = beam.look.w * closest;
    let pull = abs(beam.look.y);
    let time = beam.look.z;
    let near = smoothstep(0.5, 7.0, closest);

    // Thread and sheath. Seen along the beam they are brighter, but only up to a limit.
    let depth = min(1.0 / max(across, 0.2), 2.5);
    let thread = line(d, 0.055, px) * ends(x);
    let soft = d / max(0.65 * r, 1.5 * px);
    let sheath = exp(-soft * soft) * ends(x) * depth;
    // Pulses run along thread and sheath with the fronts; finer than a pixel they even out.
    let fine = clamp(3.0 * px / SPACING - 0.2, 0.0, 1.0);
    let pulse = mix(crest(x), 0.18, max(fine, 1.0 - smoothstep(0.06, 0.3, across)))
        * smoothstep(0.02, 0.2, pull);
    // Where the beam is only a few pixels thick, strong pulses would read as a dashed line.
    let thin = mix(1.0, 0.35, smoothstep(0.06, 0.3, px / r));
    var light = ICE * thread * (1.0 + 1.6 * pulse * thin) * min(depth, 1.5) * near + TEAL * sheath * (0.08 + 0.14 * pulse * thin) * near;

    // Filaments: helices round the axis. Looking along the beam they would only smear.
    let side = smoothstep(0.06, 0.3, across);
    if side > 0.0 {
        for (var i = 0; i < 3; i += 1) {
            var t = closest;
            var off = vec2(0.0);
            // Twice: the helix turns slowly, so this finds the nearest point well enough.
            for (var k = 0; k < 2; k += 1) {
                let at = clamp(eye.x + ray.x * t, 0.0, long);
                let turn = at * 0.55 + f32(i) * 2.0944 + time * 1.2566;
                // Out of the hatch, and in again onto the piece.
                let swell = smoothstep(0.0, 6.0, at) * (0.45 + 0.1 * sin(at * 0.21 + f32(i)))
                    * (1.0 - 0.6 * smoothstep(beam.shape.x - 7.0, beam.shape.x, at));
                off = vec2(cos(turn), sin(turn)) * radius(at) * swell;
                t = clamp(-dot(eye.yz - off, ray.yz) / a, enter, leave);
            }
            let q = eye + ray * t;
            let strand = line(length(q.yz - off), 0.035, beam.look.w * t) * ends(q.x);
            light += mix(TEAL, ICE, 0.35) * strand * (0.6 + 0.6 * pulse) * side * smoothstep(0.5, 7.0, t);
        }
    }

    // Wave fronts: where the ray enters and leaves the cone.
    let k = 0.92 * (beam.shape.z - beam.shape.y) / long;
    let base = 0.92 * beam.shape.y + k * eye.x;
    let qa = a - k * k * ray.x * ray.x;
    let qb = dot(eye.yz, ray.yz) - k * ray.x * base;
    let qc = dot(eye.yz, eye.yz) - base * base;
    let disc = qb * qb - qa * qc;
    if disc > 0.0 && abs(qa) > 1e-9 {
        let root = sqrt(disc);
        let waves = front(eye, ray, (-qb - root) / qa) + front(eye, ray, (-qb + root) / qa);
        light += mix(TEAL, ICE, 0.2) * waves * 0.75 * thin * smoothstep(0.02, 0.2, pull);
    }

    // Motes: one set per cell, drifting with the flow.
    for (var i = 0; i < MOTES; i += 1) {
        let n = f32(i) + 1.0;
        let start = fract((hash(n) * CELL - beam.shape.w) / CELL) * CELL;
        let cell = floor((x - start) / CELL + 0.5);
        let at = start + cell * CELL;
        if at <= 0.0 || at >= long {
            continue;
        }
        let turn = 6.2832 * hash(n + 0.37 + 0.11 * cell);
        let out = radius(at) * (0.15 + 0.7 * hash(n + 0.71 + 0.07 * cell));
        let mote = vec3(at, out * cos(turn), out * sin(turn)) - eye;
        let t = dot(mote, ray);
        if t <= enter || t >= leave {
            continue;
        }
        let size = max(0.022, 0.7 * beam.look.w * t);
        let miss = length(mote - ray * t) / size;
        light += ICE * exp(-miss * miss) * (0.022 / size) * 1.6 * ends(at) * smoothstep(5.0, 16.0, t);
    }

    light *= beam.look.x;
    // Where much adds up it only grows to a limit: never white all over.
    let brightest = max(light.x, max(light.y, light.z));
    light *= 1.0 / (1.0 + brightest / 3.0);
    // `AlphaMode::Add` blends premultiplied colours: without alpha nothing behind is darkened.
    return vec4(light, 0.0);
}
