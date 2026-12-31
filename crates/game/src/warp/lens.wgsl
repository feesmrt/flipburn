// The lens of the warp mode: a full screen pass over the picture of the scene, after the opaque and
// transparent passes and before bloom and tonemapping (linear HDR).
//
// The bending is not computed here: `mission::warp::lens` traces the rays of the black hole
// (Schwarzschild) and of the wormhole (Ellis) and this shader only looks the outgoing angle up in
// its tables, with the same spacing of the rows (`row_of`). Layout of a table: one row per angle,
// column 0 the outgoing polar angle, columns 1.. u = 1/r along the ray at PHI_MAX / (PHIS - 1)
// steps.
//
// Vectors of the lensing are in camera coordinates (x right, y up, -z ahead); the sky and the
// planets are looked up in scene axes.
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

const PI = 3.14159265;
const ALPHAS = 384.0;
const PHIS = 128.0;
const PHI_MAX = 9.42477796;
// Local objects further away than this are not expected behind the hole, m.
const NEAR_REACH = 2500.0;

struct Planet {
    // Direction from the camera and the angular radius (0: none).
    toward: vec4<f32>,
    // Direction to the Sun; w: 1 for the Earth with its clouds.
    sun: vec4<f32>,
    axis_x: vec4<f32>,
    pole: vec4<f32>,
    axis_z: vec4<f32>,
}

struct Warp {
    right: vec4<f32>,
    up: vec4<f32>,
    ahead: vec4<f32>,
    // tan of half the vertical field of view, aspect, near plane, time in s.
    lens: vec4<f32>,
    // Direction to the hole (camera), distance in Schwarzschild radii (0: no hole).
    hole: vec4<f32>,
    // Normal of the disc (camera), brightness of the disc.
    disc: vec4<f32>,
    // Schwarzschild radius in m, share of the screen around the hole, speed of the fall, flicker.
    misc: vec4<f32>,
    // Window: active, opacity, critical angle, l.
    window: vec4<f32>,
    // Front distance in m, critical angle of the hole, inner and outer radius of the disc.
    front: vec4<f32>,
    // From scene axes of this frame to those of the own and the far side.
    own_x: vec4<f32>,
    own_y: vec4<f32>,
    own_z: vec4<f32>,
    far_x: vec4<f32>,
    far_y: vec4<f32>,
    far_z: vec4<f32>,
    own_planet: Planet,
    far_planet: Planet,
}

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
@group(0) @binding(3) var<uniform> warp: Warp;
@group(0) @binding(4) var hole_table: texture_2d<f32>;
@group(0) @binding(5) var window_table: texture_2d<f32>;
@group(0) @binding(6) var sky: texture_cube<f32>;
@group(0) @binding(7) var own_map: texture_2d<f32>;
@group(0) @binding(8) var own_clouds: texture_2d<f32>;
@group(0) @binding(9) var far_map: texture_2d<f32>;
@group(0) @binding(10) var map_sampler: sampler;

// ---- tables --------------------------------------------------------------------------------

// The fractional row of the angle `alpha`, as `mission::warp::lens::row_of`.
fn row_of(alpha: f32, critical: f32) -> f32 {
    var x: f32;
    if alpha < critical {
        x = -sqrt(max((critical - alpha) / max(critical, 1e-6), 0.0));
    } else {
        x = sqrt(max((alpha - critical) / max(PI - critical, 1e-6), 0.0));
    }
    return (clamp(x, -1.0, 1.0) + 1.0) * 0.5 * (ALPHAS - 1.0);
}

fn out_angle(table: texture_2d<f32>, alpha: f32, critical: f32) -> f32 {
    // Never across the critical angle: the two sides do not belong together.
    let row = row_of(alpha, critical);
    let middle = (ALPHAS - 1.0) * 0.5;
    var i = floor(row);
    if alpha >= critical {
        i = clamp(i, ceil(middle), ALPHAS - 2.0);
    } else {
        i = clamp(i, 0.0, floor(middle) - 1.0);
    }
    let k = clamp(row - i, 0.0, 1.0);
    let a = textureLoad(table, vec2<i32>(0, i32(i)), 0).r;
    let b = textureLoad(table, vec2<i32>(0, i32(i) + 1), 0).r;
    return mix(a, b, k);
}

fn u_along(row: f32, phi: f32) -> f32 {
    let x = 1.0 + phi / PHI_MAX * (PHIS - 1.0);
    let i = min(floor(x), PHIS - 1.0);
    let j = min(floor(row), ALPHAS - 2.0);
    let k = x - i;
    let l = row - j;
    let a = textureLoad(hole_table, vec2<i32>(i32(i), i32(j)), 0).r;
    let b = textureLoad(hole_table, vec2<i32>(i32(i) + 1, i32(j)), 0).r;
    let c = textureLoad(hole_table, vec2<i32>(i32(i), i32(j) + 1), 0).r;
    let d = textureLoad(hole_table, vec2<i32>(i32(i) + 1, i32(j) + 1), 0).r;
    return mix(mix(a, b, k), mix(c, d, k), l);
}

// ---- what lies out there -------------------------------------------------------------------

fn to_scene(v: vec3<f32>) -> vec3<f32> {
    return warp.right.xyz * v.x + warp.up.xyz * v.y - warp.ahead.xyz * v.z;
}

fn to_camera(v: vec3<f32>) -> vec3<f32> {
    return vec3(dot(v, warp.right.xyz), dot(v, warp.up.xyz), -dot(v, warp.ahead.xyz));
}

fn planet_color(p: Planet, day: texture_2d<f32>, clouds: texture_2d<f32>, d: vec3<f32>,
                behind: vec3<f32>) -> vec3<f32> {
    let radius = p.toward.w;
    if radius <= 0.0 {
        return behind;
    }
    let along = dot(d, p.toward.xyz);
    let size = sin(radius);
    // Distance of the ray from the middle of the planet, in radii.
    let off = sqrt(max(1.0 - along * along, 0.0)) / size;
    let air = select(vec3(0.55, 0.32, 0.22), vec3(0.18, 0.38, 0.85), p.sun.w > 0.5);
    let edge = max(fwidth(off), 0.004);
    let facing = dot(normalize(d - p.toward.xyz * along + vec3(1e-6)), p.sun.xyz);
    var color = behind;
    if along > 0.0 && off < 1.03 {
        // A thin rim of air, brighter on the side of the Sun.
        color += air * smoothstep(1.035, 1.0, off) * smoothstep(0.97, 1.0, off)
            * clamp(0.35 + facing, 0.0, 1.0) * 0.6;
    }
    if along <= 0.0 || off >= 1.0 + edge {
        return color;
    }
    let t = along - sqrt(max(along * along - (1.0 - size * size), 0.0));
    let n = normalize((d * t - p.toward.xyz) / size);
    let local = vec3(dot(n, p.axis_x.xyz), dot(n, p.pole.xyz), dot(n, p.axis_z.xyz));
    let uv = vec2(0.5 + atan2(-local.z, local.x) / (2.0 * PI),
                  0.5 - asin(clamp(local.y, -1.0, 1.0)) / PI);
    var albedo = textureSampleLevel(day, map_sampler, uv, 1.5).rgb;
    let mu = dot(n, p.sun.xyz);
    var light = max(mu, 0.0);
    var lit = albedo * (0.01 + 2.1 * light);
    if p.sun.w > 0.5 {
        let cover = textureSampleLevel(clouds, map_sampler, uv, 1.5).r;
        lit = mix(lit, vec3(0.8, 0.82, 0.85) * (0.01 + 1.7 * light), smoothstep(0.02, 1.0, cover) * 0.95);
    }
    let limb = 1.0 - max(dot(n, -d), 0.0);
    lit = mix(lit, air * (0.15 + 1.2 * light), limb * limb * 0.75 * smoothstep(-0.15, 0.3, mu));
    return mix(color, lit, smoothstep(1.0 + edge, 1.0 - edge, off));
}

fn own_sky(d: vec3<f32>) -> vec3<f32> {
    let w = vec3(dot(d, warp.own_x.xyz), dot(d, warp.own_y.xyz), dot(d, warp.own_z.xyz));
    let color = textureSampleLevel(sky, smooth_sampler, vec3(w.x, w.y, -w.z), 0.0).rgb;
    return planet_color(warp.own_planet, own_map, own_clouds, w, color);
}

fn far_sky(d: vec3<f32>) -> vec3<f32> {
    let w = vec3(dot(d, warp.far_x.xyz), dot(d, warp.far_y.xyz), dot(d, warp.far_z.xyz));
    let color = textureSampleLevel(sky, smooth_sampler, vec3(w.x, w.y, -w.z), 0.0).rgb;
    return planet_color(warp.far_planet, far_map, far_map, w, color);
}

// ---- the picture of the scene --------------------------------------------------------------

// Where a point or direction in camera coordinates is in the picture; w: 0 behind or far outside.
fn project(p: vec3<f32>) -> vec3<f32> {
    if p.z >= -1e-4 {
        return vec3(0.0, 0.0, 0.0);
    }
    let ndc = vec2(p.x / (-p.z * warp.lens.x * warp.lens.y), p.y / (-p.z * warp.lens.x));
    let uv = vec2(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y);
    let inside = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    return vec3(uv, smoothstep(0.0, 0.04, inside));
}

// Distance along the view ray of what was drawn at `uv`; huge for sky, stars and glows.
fn distance_at(uv: vec2<f32>, d: vec3<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let at = vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0));
    let z = textureLoad(depth, at, 0);
    if z <= 0.0 {
        return 1e12;
    }
    return warp.lens.z / z / max(-d.z, 0.1);
}

fn picture(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(screen, smooth_sampler, uv, 0.0).rgb;
}

// ---- noise ---------------------------------------------------------------------------------

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Value noise that repeats every `period` in x.
fn noise(p: vec2<f32>, period: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let x0 = i.x - floor(i.x / period) * period;
    let x1 = (i.x + 1.0) - floor((i.x + 1.0) / period) * period;
    return mix(mix(hash(vec2(x0, i.y)), hash(vec2(x1, i.y)), s.x),
               mix(hash(vec2(x0, i.y + 1.0)), hash(vec2(x1, i.y + 1.0)), s.x), s.y);
}

// ---- the disc ------------------------------------------------------------------------------

// Light and cover of the disc where the ray meets it at radius `r`; `p` is the point, `back` the
// direction from there towards the viewer.
fn disc_light(p: vec3<f32>, r: f32, back: vec3<f32>) -> vec4<f32> {
    let inner = warp.front.z;
    let outer = warp.front.w;
    let n = warp.disc.xyz;
    var side = cross(n, vec3(0.0, 0.0, 1.0));
    side = normalize(side + vec3(1e-5, 0.0, 0.0));
    let other = cross(n, side);
    let angle = atan2(dot(p, other), dot(p, side));
    // Kepler: the inner parts run faster.
    let turned = angle / (2.0 * PI) - warp.lens.w * 0.55 * pow(inner / r, 1.5);
    let streaks = noise(vec2(turned * 9.0, r * 5.0), 9.0) * 0.55
        + noise(vec2(turned * 23.0, r * 13.0), 23.0) * 0.3
        + noise(vec2(turned * 61.0, r * 3.0), 61.0) * 0.15;
    let edge = smoothstep(inner, inner * 1.12, r) * smoothstep(outer, outer * 0.62, r);
    // Relativistic beaming of the matter coming towards the viewer.
    let speed = sqrt(0.5 / max(r - 1.0, 1.0));
    let motion = normalize(cross(n, p));
    let beam = sqrt(1.0 - speed * speed) / (1.0 - speed * dot(motion, back));
    let heat = clamp(pow(inner / r, 1.6) * (0.55 + 0.9 * streaks) * mix(1.0, beam, 0.8), 0.0, 1.6);
    var color = mix(vec3(0.55, 0.11, 0.02), vec3(1.0, 0.50, 0.14), smoothstep(0.1, 0.55, heat));
    color = mix(color, vec3(1.0, 0.93, 0.82), smoothstep(0.55, 1.15, heat));
    let power = 2.6 * pow(inner / r, 2.0) * (0.25 + 1.5 * streaks * streaks) * pow(beam, 2.5);
    let cover = clamp(edge * (0.35 + 0.9 * streaks) * warp.disc.w, 0.0, 0.92);
    return vec4(color * power * warp.disc.w * edge, cover);
}

// ---- the pass ------------------------------------------------------------------------------

// Share of the samples of a pixel that show something in front of the hole, such as the near part
// of a ring: at an edge between 0 and 1.
fn covered(uv: vec2<f32>, d: vec3<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let at = vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0));
    var count = 0.0;
    for (var i = 0; i < 4; i++) {
        let z = textureLoad(depth, at, i);
        if z > 0.0 && warp.lens.z / z / max(-d.z, 0.1) < warp.front.x {
            count += 0.25;
        }
    }
    return count;
}

// Whether `uv` or a neighbour shows something in front: its smoothed colour may hold some of it,
// and taken from there it would draw thin outlines around the thing.
fn spoilt(uv: vec2<f32>, d: vec3<f32>) -> bool {
    let px = 1.5 / vec2<f32>(textureDimensions(depth));
    return covered(uv, d) > 0.0 || covered(uv + vec2(px.x, 0.0), d) > 0.0
        || covered(uv - vec2(px.x, 0.0), d) > 0.0 || covered(uv + vec2(0.0, px.y), d) > 0.0
        || covered(uv - vec2(0.0, px.y), d) > 0.0;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let base = textureSampleLevel(screen, smooth_sampler, in.uv, 0.0);
    let ndc = vec2(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let d = normalize(vec3(ndc.x * warp.lens.x * warp.lens.y, ndc.y * warp.lens.x, -1.0));
    let h = warp.hole.xyz;
    let r = warp.hole.w;
    let alpha = acos(clamp(dot(d, h), -1.0, 1.0));
    let width = max(fwidth(alpha), 5e-4);
    if r <= 0.0 {
        return base;
    }
    let cover = covered(in.uv, d);
    if cover >= 1.0 {
        return base;
    }
    // The plane of the ray.
    let e1 = -h;
    var e2 = d - h * dot(d, h);
    e2 = e2 / max(length(e2), 1e-6);

    // Around the black hole.
    let critical = warp.front.y;
    let phi = out_angle(hole_table, alpha, critical);
    let out = e1 * cos(phi) + e2 * sin(phi);
    // How far the bent ray turns from the straight one.
    let bend = phi - (PI - alpha);
    let impact = r * sin(alpha) / sqrt(max(1.0 - 1.0 / r, 0.05));
    let free = smoothstep(critical - width, critical + width, alpha);

    var color = vec3(0.0);
    let shown = warp.misc.y;
    if free > 0.0 {
        var seen = vec3(0.0);
        var from_picture = 0.0;
        if shown > 0.0 {
            // A thing of the scene just behind the hole, such as the far part of a ring.
            let beside = e1 * sin(phi) - e2 * cos(phi);
            let near = h * r * warp.misc.x + beside * impact * warp.misc.x + out * 170.0;
            let q = project(near);
            var found = false;
            if q.z > 0.0 && abs(bend) < 1.3 {
                let ray = normalize(near);
                let away = distance_at(q.xy, ray);
                if away > warp.front.x && away < NEAR_REACH && !spoilt(q.xy, ray) {
                    seen = picture(q.xy);
                    from_picture = q.z;
                    found = true;
                }
            }
            if !found {
                let p = project(out);
                if p.z > 0.0 && !spoilt(p.xy, out) {
                    seen = picture(p.xy);
                    from_picture = p.z;
                }
            }
        }
        from_picture *= shown;
        var around = vec3(0.0);
        if from_picture < 1.0 {
            around = own_sky(to_scene(out));
        }
        color = mix(around, seen, from_picture) * free;
    }

    // The thin ring of light around the shadow, where rays circle before they leave.
    let ring_at = critical + 1.5 * width;
    let thin = exp(-pow((alpha - ring_at) / (1.3 * width + 0.0016), 2.0));
    let grow = smoothstep(0.004, 0.05, critical);
    color += vec3(1.0, 0.82, 0.6) * thin * 0.75 * grow;

    // Falling: what lies ahead turns blue and bright, what lies behind red and dim.
    let beta = warp.misc.z;
    if beta > 0.001 {
        let shift = sqrt(1.0 - beta * beta) / (1.0 - beta * -d.z);
        let tint = mix(vec3(1.0), select(vec3(1.25, 0.82, 0.62), vec3(0.72, 0.92, 1.35), shift > 1.0),
                       clamp(abs(shift - 1.0) * 2.2, 0.0, 1.0));
        color *= tint * clamp(shift * shift, 0.35, 2.2);
    }
    // The stars stand out more while falling (a little more than physics gives).
    color *= warp.misc.w * (1.0 + 2.2 * beta);

    // The disc, seen along the bent ray, above and below the shadow.
    if warp.disc.w > 0.0 {
        let row = row_of(alpha, critical);
        let plane = cross(e1, e2);
        var line = cross(warp.disc.xyz, plane);
        line = line / max(length(line), 1e-5);
        var first = atan2(dot(line, e2), dot(line, e1));
        if first < 0.0 {
            first += PI;
        }
        var light = vec3(0.0);
        var through = 1.0;
        for (var j = 0; j < 3; j++) {
            let at = first + f32(j) * PI;
            if at >= PHI_MAX {
                break;
            }
            let u = u_along(row, at);
            if u <= 1.0 / warp.front.w || u >= 1.0 / warp.front.z {
                continue;
            }
            let radius = 1.0 / u;
            let p = (e1 * cos(at) + e2 * sin(at)) * radius;
            let back = normalize(-d);
            let hit = disc_light(p, radius, back);
            light += through * hit.rgb;
            through *= 1.0 - hit.a;
        }
        color = color * through + light;
    }

    // The window to the far side, through the throat.
    if warp.window.x > 0.5 {
        let edge = warp.window.z;
        let opacity = warp.window.y;
        let psi = out_angle(window_table, alpha, edge);
        let beyond = -e1 * cos(psi) + e2 * sin(psi);
        let inside = smoothstep(edge + width, edge - width, alpha);
        let l = warp.window.w;
        // How much of the throat is still around the window.
        let tube = opacity * smoothstep(-8.0, 3.0, l);
        if inside > 0.0 {
            var far = vec3(0.0);
            let p = project(beyond);
            var from_picture = 0.0;
            if shown < 1.0 && p.z > 0.0 && !spoilt(p.xy, beyond) {
                far = picture(p.xy);
                from_picture = p.z * (1.0 - shown);
            }
            if from_picture < 1.0 {
                far = mix(far_sky(to_scene(beyond)), far, from_picture);
            }
            // The other sky shines a little through the throat.
            color = mix(color, far * (1.0 + 1.6 * tube) * mix(1.0, warp.misc.w, tube), inside * opacity);
        }
        // The walls of the throat: the light of both ends drawn out into threads which run past,
        // wound slowly round the way.
        if tube > 0.0 && alpha > edge {
            let depth_in = log(max(alpha, 1e-3) / max(edge, 1e-3));
            let around = atan2(e2.y, e2.x) / (2.0 * PI) + depth_in * 0.09 + warp.lens.w * 0.012;
            let flow = depth_in * 2.2 - warp.lens.w * 1.5;
            let fine = pow(noise(vec2(around * 170.0 + 3.0, flow * 2.4), 170.0), 9.0) * 6.0;
            let strands = pow(noise(vec2(around * 67.0, flow * 1.2), 67.0), 6.0) * 2.6;
            let veils = pow(noise(vec2(around * 13.0, flow * 0.7), 13.0), 3.0);
            // Rings of brighter gas which come towards the viewer.
            let bands = pow(noise(vec2(around * 6.0, flow * 3.2), 6.0), 5.0);
            let fade = exp(-depth_in * 0.75) * smoothstep(0.0, 0.1, depth_in);
            let warm = smoothstep(0.47, 0.6, noise(vec2(around * 9.0, flow * 0.3), 9.0));
            let tint = mix(vec3(0.12, 0.42, 1.0), vec3(1.0, 0.46, 0.07), warm);
            let hot = mix(vec3(0.7, 0.9, 1.25), vec3(1.25, 0.95, 0.6), warm);
            let light = tint * (strands + veils * 0.07 + bands * 0.55) + hot * fine * 0.5;
            color = color * (1.0 - 0.7 * tube * fade) + light * fade * tube * warp.misc.w;
        }
        // The rim of the window, its colours a little apart.
        let thick = 0.0028 + 0.006 * edge;
        let apart = vec3(alpha - edge * 1.006, alpha - edge, alpha - edge * 0.994) / thick;
        let rim = exp(-apart * apart);
        let halo = exp(-pow((alpha - edge) / (thick * 6.0), 2.0));
        color += (rim * vec3(1.6, 1.7, 1.9) + halo * vec3(0.08, 0.16, 0.3))
            * tube * smoothstep(0.02, 0.1, edge);
    }
    return vec4(mix(color, base.rgb, cover), base.a);
}
