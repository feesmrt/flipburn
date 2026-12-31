// The looks of space over the finished ship view, before bloom and tonemapping: the haze of the
// nebulae on the sky, a cool tint and the lens flares of the Sun and the engines. Positions on the
// picture are in units of half its height, x right and y up.

struct Space {
    // Camera axes in the scene; w: half the width, half the height (tangents), aspect.
    right: vec4<f32>,
    up: vec4<f32>,
    ahead: vec4<f32>,
    // Sun: place in the picture (ndc), strength, depth above which something covers it.
    sun: vec4<f32>,
    // Engines: the same.
    jet: vec4<f32>,
    // Tint of dark parts; w: strength of the haze.
    shadow: vec4<f32>,
    // Tint of bright parts; w: how far the newer haze has taken over.
    light: vec4<f32>,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
#ifdef MULTISAMPLED
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(1) var depth: texture_depth_2d;
#endif
@group(0) @binding(2) var<uniform> space: Space;
@group(0) @binding(3) var older: texture_cube<f32>;
@group(0) @binding(4) var newer: texture_cube<f32>;
@group(0) @binding(5) var smooth_sampler: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    // Share of the Sun and of the engines that nothing covers.
    @location(1) @interpolate(flat) open: vec2<f32>,
}

const TAPS = 24;

fn size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(depth));
}

// Share of a small disc around `ndc` where nothing nearer than `limit` was drawn. Outside the
// picture nothing is known and counts as open.
fn open_share(ndc: vec2<f32>, limit: f32) -> f32 {
    let pixels = vec2<f32>(size());
    let center = vec2(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y) * pixels;
    var open = 0.0;
    for (var i = 0; i < TAPS; i += 1) {
        // Evenly spread over the disc.
        let r = sqrt((f32(i) + 0.5) / f32(TAPS)) * 0.014 * pixels.y;
        let a = f32(i) * 2.39996;
        let at = vec2<i32>(floor(center + r * vec2(cos(a), sin(a))));
        if any(at < vec2(0)) || any(at >= size()) {
            open += 1.0;
        } else if textureLoad(depth, at, 0) <= limit {
            open += 1.0;
        }
    }
    return open / f32(TAPS);
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    var out: Corner;
    let uv = vec2(f32((index << 1u) & 2u), f32(index & 2u));
    out.position = vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    out.ndc = out.position.xy;
    out.open = vec2(0.0);
    if space.sun.z > 0.0 {
        out.open.x = open_share(space.sun.xy, space.sun.w);
    }
    if space.jet.z > 0.0 {
        out.open.y = open_share(space.jet.xy, space.jet.w);
    }
    return out;
}

// Share of the samples of this pixel where only the sky is.
fn sky_share(at: vec2<i32>) -> f32 {
#ifdef MULTISAMPLED
    let samples = i32(textureNumSamples(depth));
    var sky = 0.0;
    for (var i = 0; i < samples; i += 1) {
        sky += select(0.0, 1.0, textureLoad(depth, at, i) <= 0.0);
    }
    return sky / f32(samples);
#else
    return select(0.0, 1.0, textureLoad(depth, at, 0) <= 0.0);
#endif
}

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

// Four octaves, 0 to 1.
fn fbm(p: vec3<f32>) -> f32 {
    return 0.52 * noise(p) + 0.27 * noise(p * 2.1 + 3.1) + 0.14 * noise(p * 4.3 + 7.7)
        + 0.07 * noise(p * 8.9 + 1.3);
}

// The haze in the direction `d` of the scene: light and the share that gets through. The cube maps
// are coarse; fine wisps are added here, only where there is haze at all.
fn haze(d: vec3<f32>) -> vec4<f32> {
    let toward = vec3(d.x, d.y, -d.z);
    let a = textureSampleLevel(older, smooth_sampler, toward, 0.0);
    let b = textureSampleLevel(newer, smooth_sampler, toward, 0.0);
    var h = mix(a, b, space.light.w);
    if h.a < 0.999 {
        // Drawn out along the ecliptic, bent by itself, so that nothing repeats or loops.
        let p = d * vec3(3.5, 6.0, 3.5);
        let bend = vec3(noise(p), noise(p + 17.0), noise(p + 41.0)) - 0.5;
        let q = d * vec3(8.0, 15.0, 8.0) + bend * 3.8;
        let billow = fbm(q);
        // Ragged threads where finer noise crosses its middle, only in some places.
        let n = fbm(q * 2.3 + billow * 3.0);
        let thread = pow(max(1.0 - abs(2.4 * n - 1.2), 0.0), 6.0) * smoothstep(0.42, 0.72, noise(p * 1.7 + 5.0));
        let fine = 0.15 + 2.6 * billow * billow * billow + 0.35 * billow + 0.55 * thread;
        h = vec4(h.rgb * fine, h.a);
    }
    return h;
}

// A soft disc with a slightly brighter rim: a reflection between the lenses.
fn ghost(p: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 {
    let r = length(p - center) / radius;
    return (1.0 - smoothstep(0.86, 1.0, r)) * (0.35 + 0.65 * r * r * r);
}

fn sun_flare(p: vec2<f32>, s: vec2<f32>) -> vec3<f32> {
    let d = p - s;
    let r = length(d);
    let glow = 0.55 * exp(-r * 16.0) + 0.09 * exp(-r * 3.6);
    // Fine rays, fixed to the picture.
    // Not at the very middle: atan2(0, 0) is not defined everywhere.
    let angle = atan2(d.y, select(d.x, 1e-4, r < 1e-4));
    let rays = pow(abs(cos(angle * 3.0 + 0.4)), 90.0) * exp(-r * 13.0) * 0.20;
    // The long horizontal streak of an anamorphic lens.
    let streak = exp(-abs(d.y) * 230.0) * exp(-abs(d.x) * 2.4) * 0.42
        + exp(-abs(d.y) * 46.0) * exp(-abs(d.x) * 3.8) * 0.08;
    var light = (glow + rays) * vec3(0.72, 0.84, 1.0) + streak * vec3(0.30, 0.55, 1.0);
    // Ghosts on the line through the middle of the picture, on the other side mostly.
    light += ghost(p, s * -0.28, 0.035) * vec3(0.030, 0.075, 0.12);
    light += ghost(p, s * -0.55, 0.11) * vec3(0.010, 0.022, 0.046);
    light += ghost(p, s * -0.86, 0.055) * vec3(0.022, 0.066, 0.078);
    light += ghost(p, s * -1.35, 0.19) * vec3(0.006, 0.009, 0.024);
    light += ghost(p, s * 0.45, 0.022) * vec3(0.050, 0.070, 0.13);
    // A faint ring around the middle, opposite the Sun.
    let ring = length(p) - 0.62;
    let side = max(dot(p / max(length(p), 1e-4), -s / max(length(s), 1e-4)), 0.0);
    light += exp(-ring * ring * 1800.0) * pow(side, 10.0) * smoothstep(0.05, 0.4, length(s))
        * vec3(0.012, 0.028, 0.045);
    return light;
}

fn jet_flare(p: vec2<f32>, s: vec2<f32>) -> vec3<f32> {
    let d = p - s;
    let r = length(d);
    let glow = 0.20 * exp(-r * 14.0) + 0.035 * exp(-r * 4.0);
    let streak = exp(-abs(d.y) * 230.0) * exp(-abs(d.x) * 3.0) * 0.45;
    return glow * vec3(0.45, 0.65, 1.0) + streak * vec3(0.25, 0.5, 1.0)
        + ghost(p, s * -0.5, 0.05) * vec3(0.008, 0.022, 0.040)
        + ghost(p, s * -1.1, 0.09) * vec3(0.006, 0.012, 0.030);
}

@fragment
fn fragment(in: Corner) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.position.xy);
    let source = textureLoad(scene, at, 0);
    var color = source.rgb;
    if space.shadow.w > 0.0 {
        let sky = sky_share(at) * space.shadow.w;
        if sky > 0.0 {
            let ray = normalize(space.ahead.xyz
                + space.right.xyz * (in.ndc.x * space.right.w)
                + space.up.xyz * (in.ndc.y * space.up.w));
            let h = haze(ray);
            color = mix(color, color * h.a + h.rgb, sky);
        }
    }
    // Cool: dark parts more than bright ones. Black stays black.
    let lum = max(dot(color, vec3(0.2126, 0.7152, 0.0722)), 0.0);
    color *= mix(space.shadow.rgb, space.light.rgb, smoothstep(0.02, 0.7, lum));
    let aspect = space.ahead.w;
    let p = in.ndc * vec2(aspect, 1.0);
    if in.open.x > 0.0 {
        color += sun_flare(p, space.sun.xy * vec2(aspect, 1.0)) * (space.sun.z * in.open.x);
    }
    if in.open.y > 0.0 {
        color += jet_flare(p, space.jet.xy * vec2(aspect, 1.0)) * (space.jet.z * in.open.y);
    }
    return vec4(color, source.a);
}
