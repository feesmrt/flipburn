
// Fireball, smoke and dust of the explosion as one volume: the view ray is marched through the
// lobes of `mission::blast`, the noise comes from a 3D texture. Drawn on the back faces of a
// bounding sphere into its own image; `blast_show.wgsl` puts it into the scene.
//
// Lengths in m in scene axes relative to the ship, time in s since contact, colours linear and
// premultiplied (alpha = opacity). One pass: front-to-back accumulation with early exit.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

const LOBES = 24u;
// Maximum number of steps and their minimum length in m.
const STEPS = 32.0;
const SHORTEST = 3.0;
// Half width of the fringe up to which the noise can dent a lobe, as a factor of its radius.
const REACH = 1.45;

// Same layout as `Uniforms` in `blast.rs`.
struct Cloud {
    // Bounding sphere: centre, radius.
    bounds: vec4<f32>,
    // Direction to the Sun, time since contact.
    sun: vec4<f32>,
    // Ground normal, 1: ground present.
    ground: vec4<f32>,
    // Colour of the whirled up ground.
    dust: vec4<f32>,
    // Only for `blast_show.wgsl`.
    screen: vec4<f32>,
    // Centre, radius.
    lobes: array<vec4<f32>, 24>,
    // Heat, density, dust share, age.
    state: array<vec4<f32>, 24>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> cloud: Cloud;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var noise: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var noise_sampler: sampler;

// Glow by temperature: dark red, orange, yellow, white. Linear, above 1 it blooms.
fn fire(t: f32) -> vec3<f32> {
    var c = vec3(0.0);
    c = mix(c, vec3(0.16, 0.012, 0.002), smoothstep(0.1, 0.27, t));
    c = mix(c, vec3(0.85, 0.11, 0.008), smoothstep(0.27, 0.46, t));
    c = mix(c, vec3(2.2, 0.45, 0.02), smoothstep(0.46, 0.66, t));
    c = mix(c, vec3(4.2, 1.6, 0.14), smoothstep(0.66, 0.9, t));
    return mix(c, vec3(10.0, 7.0, 3.0), smoothstep(0.92, 1.2, t));
}

fn sample(p: vec3<f32>) -> vec3<f32> {
    return textureSampleLevel(noise, noise_sampler, p, 0.0).rgb;
}

// Ray parameters t where the ray cuts the sphere; empty: x > y.
fn hit(origin: vec3<f32>, ray: vec3<f32>, center: vec3<f32>, radius: f32) -> vec2<f32> {
    let to = origin - center;
    let b = dot(to, ray);
    let d = b * b - dot(to, to) + radius * radius;
    if d <= 0.0 {
        return vec2(1.0, -1.0);
    }
    return vec2(-b - sqrt(d), -b + sqrt(d));
}

// Collect the lobes the ray meets, bound the march (also by the ground), then accumulate glow and
// smoke step by step.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position;
    let ray = normalize(in.world_position.xyz - eye);

    // Only the lobes the ray hits.
    var used: array<u32, 24>;
    var count = 0u;
    var near = 1e9;
    var far = 0.0;
    for (var i = 0u; i < LOBES; i++) {
        if cloud.state[i].y <= 0.0 {
            continue;
        }
        let ball = cloud.lobes[i];
        let span = hit(eye, ray, ball.xyz, ball.w * REACH);
        if span.x > span.y || span.y <= 0.0 {
            continue;
        }
        near = min(near, max(span.x, 0.0));
        far = max(far, span.y);
        used[count] = i;
        count++;
    }
    // The cloud ends at the ground.
    if cloud.ground.w > 0.5 {
        let height = dot(eye, cloud.ground.xyz);
        let slope = dot(ray, cloud.ground.xyz);
        if slope < -1e-5 {
            far = min(far, -height / slope);
        } else if height < 0.0 {
            far = 0.0;
        }
    }
    if count == 0u || far <= near {
        discard;
    }

    let time = cloud.sun.w;
    let steps = clamp(ceil((far - near) / SHORTEST), 8.0, STEPS);
    let step = (far - near) / steps;
    // Offset start against banding.
    let pixel = in.position.xy;
    let dither = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))));
    // Less in the coarse image, otherwise it turns into a visible grid.
    let amount = 0.6 * clamp(view.viewport.w / 1440.0, 0.25, 1.0);
    var t = near + step * (0.55 + amount * (dither - 0.5));

    var color = vec3(0.0);
    var through = 1.0;
    for (var s = 0.0; s < steps; s += 1.0) {
        let p = eye + ray * t;
        // Fine grain, common to all lobes. In old thin smoke it would turn into grit.
        let grain = (sample(p / 85.0 + vec3(0.0, -0.05 * time, 0.03 * time)).b - 0.5)
            * (1.0 - 0.7 * smoothstep(3.0, 6.0, time));
        var total = 0.0;
        var heat = 0.0;
        var dust = 0.0;
        var light = 0.0;
        var crease = 0.0;
        for (var k = 0u; k < count; k++) {
            let i = used[k];
            let ball = cloud.lobes[i];
            let rel = p - ball.xyz;
            let state = cloud.state[i];
            // Dust lies flat on the ground.
            let height = dot(rel, cloud.ground.xyz);
            let flat = rel + cloud.ground.xyz * height * 1.3 * state.z;
            let d = length(flat) / ball.w;
            if d >= REACH {
                continue;
            }
            // The pattern grows with the lobe and billows from inside out.
            let q = rel / ball.w * (0.47 - 0.035 * min(time, 6.0) * 0.5)
                - rel / max(length(rel), 1.0) * 0.045 * time
                + f32(i) * vec3(0.371, 0.617, 0.113);
            let n = sample(q);
            // With age the lobe frays: deeper holes, softer edge.
            let worn = smoothstep(0.5, 5.0, state.w);
            let rough = 1.0 + 0.6 * worn + 0.6 * state.z;
            let shape = 1.0 - d - 0.2 * worn - 0.15 * state.z
                + ((n.g - 0.52) * 0.95 + (n.r - 0.5) * 0.55 + grain * 0.45) * rough;
            // Small lobes (jets of flame) with a soft edge, otherwise they look cut out.
            let soft = 0.22 + 1.1 * worn + 0.55 * (1.0 - smoothstep(12.0, 30.0, ball.w));
            let dense = smoothstep(0.0, soft, shape) * state.y * (1.0 - 0.65 * worn);
            if dense <= 0.0 {
                continue;
            }
            total += dense;
            // Cooler outside and in the folds: dark veins between the billows.
            heat += dense * (state.x * (0.62 + 0.75 * clamp(shape, 0.0, 0.8))
                + ((n.r - 0.5) * 1.15 + (n.g - 0.5) * 0.95 + grain * 0.8)
                    * min(state.x * 2.0, 1.0));
            dust += dense * state.z;
            // Light: the side towards the Sun, and each billow on its own, otherwise the smoke
            // would look like a smooth ball. Only for smoke and near the front, elsewhere it is not
            // visible.
            var relief = 0.5;
            if state.x < 0.75 && through > 0.3 {
                let toward = sample(q + cloud.sun.xyz * 0.06);
                relief = clamp(0.5 + 2.8 * (n.g - toward.g) + 1.6 * (n.r - toward.r), 0.0, 1.3);
            }
            light += dense * relief
                * (0.6 + 0.4 * dot(rel / max(length(rel), 1.0), cloud.sun.xyz));
            crease += dense * n.g;
        }
        if total > 0.002 {
            heat /= total;
            dust /= total;
            light /= total;
            crease /= total;
            let sigma = min(total, 1.3) * mix(0.11, 0.035, dust);
            let part = 1.0 - exp(-sigma * step);
            // Smoke in sunlight, still lit red from inside.
            let lit = (0.1 + 1.3 * light * light) * (0.35 + 1.3 * crease);
            let smoke = mix(vec3(0.052, 0.045, 0.04), cloud.dust.rgb, dust) * lit;
            let glow = fire(heat) * (1.0 - 0.7 * dust);
            color += through * part * (smoke * (1.0 - smoothstep(0.3, 0.7, heat)) + glow);
            through *= 1.0 - part;
            if through < 0.04 {
                break;
            }
        }
        t += step;
    }
    if through > 0.995 {
        discard;
    }
    return vec4(color, 1.0 - through);
}
