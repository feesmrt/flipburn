
// Celestial bodies: one Sun direction per body, linear light without Bevy's lamps. Tonemapping and
// bloom follow afterwards as for everything else.
//
// Passes, selected by shader def: SURFACE (the disc, written with its own depth and
// alpha-to-coverage), ROCK (an asteroid of its own shape, the same way), AIR (rim of the atmosphere, additive) and RING (Saturn's ring,
// premultiplied). The vertex stage is Bevy's default; the meshes are only hulls.
//
// Units: scene positions in m; inside the atmosphere maths everything is in body radii around the
// centre. Vectors are in scene axes. `eye` holds the camera relative to the body, computed in f64
// on the CPU. Colours are linear radiance before tonemapping.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

// Same layout as `Uniforms` in `planets.rs`; the meaning of each vector is documented there.
struct Planet {
    center: vec4<f32>,
    sun: vec4<f32>,
    pole: vec4<f32>,
    flat_color: vec4<f32>,
    rayleigh: vec4<f32>,
    haze: vec4<f32>,
    absorb: vec4<f32>,
    phase: vec4<f32>,
    ozone: vec4<f32>,
    aureole: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
    eye: vec4<f32>,
    axis_x: vec4<f32>,
    axis_z: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> planet: Planet;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var map_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var night_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var cloud_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var water_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var normal_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var ring_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var ring_sampler: sampler;

// Body kinds in `extra.x`.
const PI = 3.14159265;
const EARTH = 1.0;
const SUN = 2.0;
const SATURN = 3.0;

// Moves a colour towards or away from its luminance (amount 1: unchanged).
fn saturate_color(c: vec3<f32>, amount: f32) -> vec3<f32> {
    let grey = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return mix(vec3(grey), c, amount);
}

// Lambert with a soft transition at the terminator: `mu` is the cosine to the Sun, `soft` the half
// width.
fn daylight(mu: f32, soft: f32) -> f32 {
    let x = clamp(mu + soft, 0.0, 2.0 * soft);
    return select(x * x / (4.0 * soft), mu, mu > soft);
}

// Fixed exposure: tonemapping presses white down to half brightness. The lit side is therefore
// raised, bright things (clouds, ice) more strongly.
fn day_gain(c: vec3<f32>) -> f32 {
    let light = min(dot(c, vec3(0.2126, 0.7152, 0.0722)), 0.9);
    return 1.2 + 1.5 * light * light;
}


// Single scattering in the atmosphere, the same computation as `mission::air`. All lengths in body
// radii around the centre.
//
// Steps per half of the view ray (before and after its lowest point).
const STEPS = 8;
// Share of the optical depth applied to sunlight and ground light, standing in for multiple
// scattering (`mission::air::RELIEF`). `AUREOLE` is the asymmetry of the halo around the Sun.
const AUREOLE = 0.82;
const RELIEF = 0.45;
const RELIEF_HIGH = 0.15;

// Result of the march: scattered light added and transmission of what lies behind.
struct Air {
    light: vec3<f32>,
    through: vec3<f32>,
}

// exp(y²) erfc(y) for y >= 0, to about 1 %.
fn erfcx(y: f32) -> f32 {
    let a = 2.0 - (2.0 - 4.0 / PI) / (1.0 + 1.5 * y);
    return 2.0 / (sqrt(PI) * (y + sqrt(y * y + a)));
}

// Air column from a point towards `mu` (cosine to the zenith), in vertical columns from the ground
// (`r` radius, `h` scale height). Approximation of the Chapman function.
fn column(r: f32, mu: f32, h: f32) -> f32 {
    let here = exp(-(r - 1.0) / h) * sqrt(0.5 * PI * r / h) * erfcx(sqrt(0.5 * r / h) * abs(mu));
    if mu >= 0.0 {
        return here;
    }
    // Downwards: twice from the lowest point, minus the piece behind it.
    let low = max(r * sqrt(max(1.0 - mu * mu, 0.0)), 1.0);
    // Downwards: twice from the lowest point, minus the piece behind it.
    return 2.0 * exp(-(low - 1.0) / h) * sqrt(0.5 * PI * low / h) - here;
}

// Path length inside the sphere of radius `outer` from distance `r` in direction `mu`.
fn chord(r: f32, mu: f32, outer: f32) -> f32 {
    let half = sqrt(max(outer * outer - r * r * (1.0 - mu * mu), 0.0));
    return max(half - r * mu, 0.0) - max(-half - r * mu, 0.0);
}

// Ozone column along the light path (`mission::air::ozone_column`); layer from `ozone.w` to
// `params.w`, normalised to a vertical column of 1.
fn ozone_column(r: f32, mu: f32) -> f32 {
    let base = planet.ozone.w;
    let top = planet.params.w;
    if top <= base {
        return 0.0;
    }
    return (chord(r, mu, 1.0 + top) - chord(r, mu, 1.0 + base)) / (top - base);
}

// Ozone density for the view ray: triangle over the layer with integral 1.
fn ozone_density(z: f32) -> f32 {
    let half = 0.5 * (planet.params.w - planet.ozone.w);
    if half <= 0.0 {
        return 0.0;
    }
    return max(1.0 - abs(z - planet.ozone.w - half) / half, 0.0) / half;
}

// Integrates one step of length `ds` at point `q`: extinction of gas, haze and ozone, sunlight
// reaching it, and the scattered source (phase functions `pr` Rayleigh, `pm` haze), solved
// analytically over the step.
fn step_air(
    air: ptr<function, Air>,
    q: vec3<f32>,
    ds: f32,
    pr: f32,
    pm: vec3<f32>,
) {
    let hr = planet.rayleigh.w;
    let hm = planet.haze.w;
    let r = max(length(q), 1.0);
    // Down to zero towards the top edge, otherwise the edge shows.
    let top = planet.absorb.w;
    // Down to zero towards the top edge, otherwise the edge shows.
    let taper = smoothstep(0.0, 0.5 * top, top - (r - 1.0));
    let gas = planet.rayleigh.rgb * (exp(-(r - 1.0) / hr) / hr * taper);
    let dust = exp(-(r - 1.0) / hm) / hm * taper;
    let ozone = planet.ozone.rgb * ozone_density(r - 1.0);
    let extinction = gas + (planet.haze.rgb + planet.absorb.rgb) * dust + ozone;
    let mu = dot(q, planet.sun.xyz) / max(length(q), 1e-6);
    // Soft shadow of the body, otherwise the steps show.
    let low = r * sqrt(max(1.0 - mu * mu, 0.0));
    // With the Sun on the horizon (`low` = `r`) continuously 1.
    let visible = select(smoothstep(1.0 - 2.0 * hr, 1.0, low), 1.0, mu >= 0.0);
    let depth = planet.rayleigh.rgb * column(r, mu, hr)
        + (planet.haze.rgb + planet.absorb.rgb) * column(r, mu, hm);
    // With a high Sun multiple scattering fills up almost everything.
    let share = mix(RELIEF, RELIEF_HIGH, smoothstep(0.0, 0.4, mu));
    // What was swallowed is not refilled by multiple scattering: ozone counts fully.
    let way = share * depth + planet.ozone.rgb * ozone_column(r, mu);
    let sunlight = exp(-way) * visible * planet.phase.w;
    let source = (gas * pr + dust * pm) * sunlight;
    let fade = planet.pole.w;
    let through = exp(-extinction * fade * ds);
    (*air).light += (*air).through * source / max(extinction, vec3(1e-6)) * (1.0 - through);
    (*air).through *= through;
}

// Light and transmission along the view ray `d` from the eye `eye`, the same for disc (`ground`)
// and rim. The steps are denser at the lowest point.
fn atmosphere(eye: vec3<f32>, d: vec3<f32>, ground: bool) -> Air {
    var air = Air(vec3(0.0), vec3(1.0));
    let top = planet.absorb.w;
    if top <= 0.0 || planet.pole.w <= 0.0 {
        return air;
    }
    // Computed from the lowest point, so f32 stays precise even from far away.
    let along = dot(eye, d);
    let closest = eye - d * along;
    let b = length(closest);
    let outer = 1.0 + top;
    let half = sqrt(max((outer - b) * (outer + b), 0.0));
    let start = max(-half, along);
    var end = half;
    if ground {
        end = -sqrt(max((1.0 - b) * (1.0 + b), 0.0));
    }

    let c = dot(d, planet.sun.xyz);
    let pr = 3.0 / (16.0 * PI) * (1.0 + c * c);
    let g = planet.phase.rgb;
    // Half a forward lobe, half uniform: a bright ring against the Sun, while dense haze still
    // glows with the Sun behind.
    let lobe = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, vec3(1.5));
    // Haze per colour including the brightening of dense cloud air (`extra.w`) and the halo
    // (Henyey-Greenstein).
    let halo = (1.0 - AUREOLE * AUREOLE) / pow(1.0 + AUREOLE * AUREOLE - 2.0 * AUREOLE * c, 1.5);
    let pm = (planet.haze.rgb * (0.5 + 0.5 * lobe) * planet.extra.w + planet.aureole.rgb * halo)
        / (4.0 * PI);

    let near = min(end, 0.0);
    if near > start {
        for (var i = STEPS - 1; i >= 0; i--) {
            let x = (f32(i) + 0.5) / f32(STEPS);
            let s = near - (near - start) * x * x;
            step_air(&air, closest + d * s, (near - start) * 2.0 * x / f32(STEPS), pr, pm);
        }
    }
    let far = max(start, 0.0);
    if end > far {
        for (var i = 0; i < STEPS; i++) {
            let x = (f32(i) + 0.5) / f32(STEPS);
            let s = far + (end - far) * x * x;
            step_air(&air, closest + d * s, (end - far) * 2.0 * x / f32(STEPS), pr, pm);
        }
    }
    return air;
}

// Colour of the light on the ground relative to the Sun in the zenith: warm at the terminator
// because of the long path. Only half, because the blue sky light (not computed here) compensates
// part of it.
fn sun_tint(mu: f32) -> vec3<f32> {
    if planet.absorb.w <= 0.0 {
        return vec3(1.0);
    }
    let m = max(mu, 0.0);
    let gas = planet.rayleigh.rgb * (column(1.0, m, planet.rayleigh.w) - 1.0);
    let dust = (planet.haze.rgb + planet.absorb.rgb) * (column(1.0, m, planet.haze.w) - 1.0);
    let ozone = planet.ozone.rgb * (ozone_column(1.0, m) - ozone_column(1.0, 1.0));
    return exp(-(RELIEF * (gas + dust) + ozone) * planet.pole.w);
}

// Integer hash to [0, 1).
fn hash(p: vec2<u32>) -> f32 {
    var x = p.x * 1597334673u ^ p.y * 3812015801u;
    x = (x ^ (x >> 16u)) * 2246822519u;
    return f32(x >> 8u) / 16777216.0;
}

// Value noise on the map, closed in longitude (`cells` in latitude). Finer than a pixel it turns
// into the mean.
fn ripple(uv: vec2<f32>, cells: f32, width: f32) -> f32 {
    let x = uv * vec2(2.0 * cells, cells);
    let i = vec2<i32>(floor(x));
    let f = smoothstep(vec2(0.0), vec2(1.0), fract(x));
    let n = i32(2.0 * cells);
    let x0 = u32((i.x % n + n) % n);
    let x1 = u32(((i.x + 1) % n + n) % n);
    let y = u32(i.y + 1);
    let value = mix(
        mix(hash(vec2(x0, y)), hash(vec2(x1, y)), f.x),
        mix(hash(vec2(x0, y + 1u)), hash(vec2(x1, y + 1u)), f.x),
        f.y,
    );
    return mix(value, 0.5, smoothstep(0.35, 0.9, width * cells));
}

// Sun glint on rough water after the slope distribution of Cox and Munk: broad and faint, broken up
// into wind fields and waves. `n` normal, `s` Sun, `v` view direction.
fn sea_glint(uv: vec2<f32>, width: f32, n: vec3<f32>, s: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let h = normalize(s + v);
    let nh = max(dot(n, h), 0.05);
    let wind = ripple(uv, 40.0, width) + 0.6 * ripple(uv, 150.0, width) - 0.8;
    // A narrow core as a recognisable mirror image, a wide shimmer around it.
    let slope = 0.0075 * exp(0.9 * wind);
    let tan2 = 1.0 / (nh * nh) - 1.0;
    let lobe = 0.7 * exp(-tan2 / slope) / (PI * slope) + 0.3 * exp(-tan2 / 0.05) / (PI * 0.05);
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    let waves = ripple(uv, 500.0, width) + ripple(uv, 1700.0, width) - 1.0;
    let glint = planet.phase.w * fresnel * lobe / (4.0 * max(dot(n, v), 0.3));
    // Warm like the mirrored sunlight, otherwise it reads as cloud.
    return vec3(1.0, 0.88, 0.70) * min(0.4 * glint * max(1.0 + 0.5 * waves, 0.0), 0.5);
}

// Fine noise against steps in dark gradients (one bit in sRGB).
fn dither(position: vec2<f32>, c: vec3<f32>) -> vec3<f32> {
    let n = fract(52.9829189 * fract(dot(position, vec2(0.06711056, 0.00583715)))) - 0.5;
    return max(c + n * sqrt(max(c, vec3(0.0))) / 160.0, vec3(0.0));
}

// Light let through by the rings for a point of the planet surface (in radii).
fn ring_shadow(p: vec3<f32>, s: vec3<f32>) -> f32 {
    let n = planet.pole.xyz;
    let down = dot(s, n);
    let t = -dot(p, n) / select(down, 1e-4, abs(down) < 1e-4);
    let u = (length(p + s * t) - planet.extra.y) / (planet.extra.z - planet.extra.y);
    // Without branching, so that the mip level is chosen the same everywhere.
    let alpha = textureSample(ring_map, ring_sampler, vec2(u, 0.5)).a;
    let hit = t > 0.0 && u > 0.0 && u < 1.0;
    return 1.0 - select(0.0, 0.88 * alpha, hit) * planet.pole.w;
}

// Three numbers in [0, 1) for a cell of space.
fn hash3(p: vec3<i32>, seed: u32) -> vec3<f32> {
    let q = vec3<u32>(p + vec3(4096));
    let v = q * vec3(1597334673u, 3812015801u, 2798796415u) + vec3(seed * 2246822519u);
    var x = (v.x ^ v.y ^ v.z) * 1597334673u;
    var out = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        x = (x ^ (x >> 16u)) * 2246822519u;
        out[i] = f32(x >> 8u) / 16777216.0;
    }
    return out;
}

// Value noise in space, 0 to 1.
fn noise3(x: vec3<f32>, seed: u32) -> f32 {
    let i = vec3<i32>(floor(x));
    let f = smoothstep(vec3(0.0), vec3(1.0), fract(x));
    var sum = 0.0;
    for (var k = 0; k < 8; k++) {
        let c = vec3(k & 1, (k >> 1) & 1, (k >> 2) & 1);
        let w = select(vec3(1.0) - f, f, c == vec3(1));
        sum += w.x * w.y * w.z * hash3(i + c, seed).x;
    }
    return sum;
}

// The view ray against the sphere of radius 1, the eye at height `eye.w` above it. `disc` > 0: hit
// after `t` radii, otherwise `t` is the nearest point. This form avoids cancellation even 100 m
// above the ground.
struct Ground {
    disc: f32,
    t: f32,
}

fn ground_hit(d: vec3<f32>) -> Ground {
    let h = planet.eye.w;
    let b = (1.0 + h) * dot(planet.eye.xyz, d);
    let c = h * (2.0 + h);
    let disc = b * b - c;
    if b >= 0.0 {
        // Away from the body: no hit, continuous towards the rim.
        return Ground(min(disc, -c), 0.0);
    }
    return Ground(disc, select(-b, c / (sqrt(max(disc, 0.0)) - b), disc > 0.0));
}

// The eye from the centre in body radii.
fn eye_position() -> vec3<f32> {
    return planet.eye.xyz * (1.0 + planet.eye.w);
}

#ifdef ROCK
// The asteroids: an ellipsoid with basins and peaks (`sim::shape`, numbers from `mission::rock`),
// craters and colours computed here. Everything in the body frame of `sim` and in mean radii.
struct Rock {
    axes: vec4<f32>,
    bounds: vec4<f32>,
    features: array<vec4<f32>, 24>,
    tint: vec4<f32>,
    craters: vec4<f32>,
    extra: vec4<f32>,
    marks: array<vec4<f32>, 12>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(9) var<uniform> rock: Rock;

// Most steps of the march to the ground and towards the Sun.
const GROUND_STEPS = 128;
const SHADOW_STEPS = 24;

// Height of `p` over the ground along its direction from the centre (`mission::rock::height`).
fn ground_height(p: vec3<f32>) -> f32 {
    let q = p / rock.axes.xyz;
    let l = length(q);
    let u = q / l;
    var h = 0.0;
    for (var i = 0; i < i32(rock.bounds.z); i++) {
        let place = rock.features[2 * i];
        let x = length(u - place.xyz) / place.w;
        if x < 2.0 {
            let form = rock.features[2 * i + 1];
            let bowl = max(1.0 - x * x, 0.0);
            let edge = (x - 1.0) / rock.bounds.w;
            let middle = x / form.w;
            h += -form.x * bowl * bowl + form.y * exp(-edge * edge) + form.z * exp(-middle * middle);
        }
    }
    return length(p) * (1.0 - (1.0 + h) / l);
}

// Outward normal of the ground from four heights `e` around `p`.
fn ground_normal(p: vec3<f32>, e: f32) -> vec3<f32> {
    let k = vec2(1.0, -1.0);
    return normalize(
        k.xyy * ground_height(p + k.xyy * e) + k.yyx * ground_height(p + k.yyx * e)
            + k.yxy * ground_height(p + k.yxy * e) + k.xxx * ground_height(p + k.xxx * e),
    );
}

struct Hit {
    // Distance along the ray in radii, and how much of the pixel the body covers.
    t: f32,
    cover: f32,
}

// The ray from `o` along `d` to the ground; `angle` is that of a pixel. Steps of the height over
// the steepest slope cannot pass through the ground. A ray that misses by less than a pixel covers
// part of it.
fn march(o: vec3<f32>, d: vec3<f32>, angle: f32) -> Hit {
    // Only inside the ellipsoid that holds all of the ground (a sphere after dividing by the
    // axes), a pixel wider for the smooth rim.
    let q = o / rock.axes.xyz;
    let r = d / rock.axes.xyz;
    let outer = 1.0 + rock.extra.w + length(o) * angle / min(rock.axes.x, rock.axes.z);
    let a = dot(r, r);
    let along = dot(q, r) / a;
    let beside = q - r * along;
    let far2 = dot(beside, beside);
    if far2 >= outer * outer {
        return Hit(0.0, 0.0);
    }
    let half = sqrt((outer * outer - far2) / a);
    var t = max(-along - half, 0.0);
    var end = -along + half;
    if end <= 0.0 {
        return Hit(0.0, 0.0);
    }
    var above = t;
    var nearest = 1e9;
    var nearest_t = t;
    for (var i = 0; i < GROUND_STEPS; i++) {
        let f = ground_height(o + d * t);
        let px = max(t * angle, 1e-7);
        if f <= 0.0 {
            var low = above;
            var high = t;
            for (var k = 0; k < 10; k++) {
                let mid = 0.5 * (low + high);
                if ground_height(o + d * mid) > 0.0 {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            return Hit(high, 1.0);
        }
        if f < max(0.1 * px, 4e-7) {
            return Hit(t, 1.0);
        }
        if f / px < nearest {
            nearest = f / px;
            nearest_t = t;
        }
        above = t;
        t += max(f / rock.bounds.y, 0.6 * px);
        if t > end {
            return Hit(nearest_t, clamp(1.0 - nearest, 0.0, 1.0));
        }
    }
    // Out of steps while creeping along the ground towards the horizon: what is close counts.
    if nearest < 1.5 {
        return Hit(nearest_t, 1.0);
    }
    return Hit(nearest_t, clamp(1.0 - nearest, 0.0, 1.0));
}

// Share of the Sun (direction `s`) that the ground around leaves at `p`: the shadows of the basins,
// peaks and the body itself.
fn sunlit_share(p: vec3<f32>, s: vec3<f32>) -> f32 {
    var t = 0.006;
    var share = 1.0;
    for (var i = 0; i < SHADOW_STEPS; i++) {
        let q = p + s * t;
        if dot(q, q) > rock.bounds.x * rock.bounds.x {
            break;
        }
        let f = ground_height(q);
        share = min(share, clamp(0.5 + 20.0 * f / t, 0.0, 1.0));
        if share <= 0.0 {
            break;
        }
        t += max(f / rock.bounds.y, 0.012);
    }
    return share;
}

// Slope of the ground (body frame) and factor on the albedo from craters, troughs and marks.
struct Detail {
    slope: vec3<f32>,
    albedo: f32,
}

// Craters in six sizes, at most one per cell of a grid in space, each drawn on the ground through
// it. Their age decides how sharp, deep and bright they are; later and smaller ones cover what was
// there. Sizes finer than `pixel` (in radii) fade out.
fn add_craters(detail: ptr<function, Detail>, p: vec3<f32>, up: vec3<f32>, seed: u32, pixel: f32) {
    var cells = 1.5;
    for (var octave = 0u; octave < 7u; octave++) {
        let weight = smoothstep(4.0, 11.0, 1.0 / (cells * max(pixel, 1e-7)));
        if weight > 0.0 {
            let x = p * cells;
            let low = vec3<i32>(floor(x - 0.5));
            for (var k = 0; k < 8; k++) {
                let cell = low + vec3(k & 1, (k >> 1) & 1, (k >> 2) & 1);
                // Too far wherever in the cell its middle lies: spare the numbers.
                let gap = max(abs(x - vec3<f32>(cell) - 0.5) - 0.3, vec3(0.0));
                let reach2 = dot(gap, gap);
                if reach2 > 0.29 {
                    continue;
                }
                let size = hash3(cell, seed + 7u * octave + 13u);
                // Small craters are far more common than large ones.
                let radius = 0.085 + 0.215 * size.x * size.x;
                if size.y >= rock.craters.x || reach2 > 2.25 * radius * radius + 0.09 {
                    continue;
                }
                let h = hash3(cell, seed + 7u * octave + 11u);
                let offset = x - (vec3<f32>(cell) + 0.2 + 0.6 * h);
                let off = dot(offset, up);
                let flat_offset = offset - up * off;
                let far = length(flat_offset);
                if far > 1.5 * radius || abs(off) > 0.3 || far < 1e-5 {
                    continue;
                }
                let age = hash3(cell, seed + 7u * octave + 17u);
                let out = flat_offset / far;
                // Not quite round.
                let lumps = dot(out, h.yzx - 0.5) * dot(out, age.zxy - 0.5);
                let t = far / radius * (1.0 + 0.3 * dot(out, age - 0.5) + 0.8 * lumps);
                let on = weight * (1.0 - smoothstep(0.18, 0.3, abs(off)));
                let young = step(age.x, rock.craters.z);
                let worn = mix(0.3 + 0.7 * age.y * age.y, 1.35, young);
                let width = mix(0.32, 0.16, young);
                let edge = (t - 1.0) / width;
                let lip = exp(-edge * edge);
                // Old floors are filled and flat.
                let flat_floor = mix(0.55 * (1.0 - age.y), 0.0, young);
                let bowl = select(0.0, 2.0 * max(t - flat_floor, 0.0) / (1.0 - flat_floor), t < 1.0);
                let steep = (bowl - 0.45 * edge * lip / width) * 0.9 * worn * rock.craters.y * mix(0.6, 1.0, min(f32(octave) / 2.0, 1.0));
                let inside = 1.0 - smoothstep(0.8, 1.15, t);
                // What was there is dug away.
                (*detail).slope *= 1.0 - inside * on * mix(0.35, 0.9, young) * step(0.4, age.y);
                (*detail).slope += out * steep * on;
                // Young ones throw out bright ground in streaks.
                let streak = 0.5 + 0.5 * sin(9.0 * atan2(dot(out, h.zxy - 0.5), dot(out, h.yzx - 0.5)) + 20.0 * h.x);
                let apron = young * (1.0 - smoothstep(1.0, 1.5, t)) * smoothstep(0.8, 1.05, t);
                (*detail).albedo += on * (young * 0.35 * lip + apron * 0.3 * streak + 0.03 * lip
                    - 0.06 * inside * worn);
                (*detail).albedo -= on * inside * step(age.z, rock.craters.w) * 0.22;
            }
        }
        cells *= 2.3;
    }
}

// Long troughs round the middle of the first basin, as on Vesta: narrow grooves, broken here and
// there.
fn add_troughs(detail: ptr<function, Detail>, u: vec3<f32>, seed: u32, pixel: f32) {
    let axis = rock.features[0].xyz;
    let c = clamp(dot(u, axis), -1.0, 1.0);
    let wander = 0.09 * (noise3(u * 3.0, seed + 31u) - 0.5) + 0.03 * (noise3(u * 14.0, seed + 32u) - 0.5);
    let angle = acos(c) + wander;
    // Towards growing angle from the axis.
    let away = (u * c - axis) / max(sqrt(1.0 - c * c), 1e-4);
    // Ridges that spiral out from the middle of the basin.
    let reach = rock.features[0].w;
    let inside = (1.0 - smoothstep(0.75, 0.95, angle / reach)) * smoothstep(0.2, 0.35, angle / reach);
    if inside > 0.0 {
        let side = normalize(cross(axis, vec3(0.0, 0.0, 1.0) + axis.zxy * 0.3));
        let phi = atan2(dot(u, cross(axis, side)), dot(u, side));
        let ripple_at = 13.0 * phi + 9.0 * angle + 5.0 * noise3(u * 6.0, seed + 33u);
        let around = normalize(cross(axis, u));
        let seen = inside * smoothstep(1.0, 3.0, 0.1 / max(pixel, 1e-7));
        (*detail).slope += around * (0.09 * cos(ripple_at) * seen);
        (*detail).albedo += 0.025 * sin(ripple_at) * seen;
    }
    for (var i = 0u; i < 5u; i++) {
        let place = array<f32, 5>(1.50, 1.62, 1.71, 1.86, 2.02)[i];
        let width = array<f32, 5>(0.018, 0.028, 0.012, 0.021, 0.014)[i];
        let x = (angle - place) / width;
        if abs(x) < 2.5 {
            let open = smoothstep(0.3, 0.55, noise3(u * 2.2, seed + 40u + i));
            let seen = smoothstep(1.0, 3.0, width / max(pixel, 1e-7)) * open * rock.extra.x;
            let dip = exp(-x * x);
            (*detail).slope += away * (2.0 * x * dip * 0.55) * seen;
            (*detail).albedo -= 0.05 * dip * seen;
        }
    }
}

// Bright and dark marks: salt, fresh ejecta with rays, dark ground.
fn mark_albedo(u: vec3<f32>, seed: u32) -> f32 {
    var factor = 1.0;
    for (var i = 0; i < i32(rock.extra.z); i++) {
        let place = rock.marks[2 * i];
        let look = rock.marks[2 * i + 1];
        let ragged = 1.0 + 1.1 * (noise3(u * 2.5 / place.w, seed + 50u) - 0.5);
        let x = length(u - place.xyz) / place.w * ragged;
        if x < 8.0 {
            factor *= 1.0 + look.x * exp(-x * x * x * x);
            if look.y > 0.0 && x > 0.5 {
                let side = normalize(cross(place.xyz, vec3(0.3, 0.5, 0.8)));
                let angle = atan2(dot(u, cross(place.xyz, side)), dot(u, side));
                let ring = vec3(cos(angle), sin(angle), 0.0) * 7.0;
                let ray = smoothstep(0.52, 0.8, noise3(ring, seed + 60u + u32(i)));
                factor *= 1.0 + look.y * ray * exp(-x / 3.0) * (1.0 - smoothstep(5.0, 8.0, x));
            }
        }
    }
    return factor;
}

// Scene axes to the body frame of `sim` and back: the map axes are x, z and -y of it.
fn to_body(v: vec3<f32>) -> vec3<f32> {
    return vec3(
        dot(v, planet.axis_x.xyz),
        -dot(v, planet.axis_z.xyz),
        dot(v, planet.pole.xyz),
    );
}

struct Surface {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment(in: VertexOutput) -> Surface {
    let d = normalize(in.world_position.xyz - view.world_position);
    // Angle of a pixel; taken before any branch.
    let angle = length(fwidth(d)) * 0.7;
    let o = to_body(eye_position());
    let ray = to_body(d);
    let hit = march(o, ray, angle);
    if hit.cover <= 0.0 {
        discard;
    }
    let clip = view.clip_from_world
        * vec4(view.world_position + d * hit.t * planet.center.w, 1.0);
    let p = o + ray * hit.t;
    let s = to_body(planet.sun.xyz);
    let px = hit.t * angle;
    let normal = ground_normal(p, max(px, 3e-4));
    // Foreshortening makes a pixel longer on the ground.
    let pixel = px / max(abs(dot(normal, ray)), 0.25);
    let u = normalize(p / rock.axes.xyz);
    let seed = u32(planet.extra.y);

    var detail = Detail(vec3(0.0), 1.0);
    let broad = noise3(p * 2.1, seed) - 0.5;
    let fine = noise3(p * 8.0, seed + 1u) - 0.5;
    detail.albedo += rock.tint.w * (1.6 * broad + 0.9 * fine);
    // Dark and light patches with ragged edges.
    let dark = noise3(p * 2.7, seed + 2u) + 0.45 * noise3(p * 8.0, seed + 3u)
        + 0.25 * noise3(p * 23.0, seed + 9u);
    detail.albedo += rock.extra.y * (0.3 * smoothstep(0.75, 0.45, dark) - smoothstep(0.78, 1.2, dark));
    // Grain that only shows close up.
    var cells = 60.0;
    for (var i = 0u; i < 3u; i++) {
        let weight = smoothstep(2.0, 6.0, 1.0 / (cells * max(pixel, 1e-7)));
        detail.albedo += weight * 0.14 * (noise3(p * cells, seed + 4u + i) - 0.5);
        cells *= 7.0;
    }
    add_craters(&detail, p, normal, seed, pixel);
    if rock.extra.x > 0.0 {
        add_troughs(&detail, u, seed, pixel);
    }

    // The slope lies along the ground.
    let along = detail.slope - normal * dot(detail.slope, normal);
    let bumped = normalize(normal - along);
    let mu = dot(normal, s);
    var lit = daylight(dot(bumped, s), 0.02) * smoothstep(-0.03, 0.12, mu);
    // Under a high Sun nothing casts a shadow.
    if lit > 0.0 && mu < 0.7 {
        lit *= sunlit_share(p + normal * max(0.0015, px), s);
    }
    let albedo = rock.tint.rgb * max(detail.albedo, 0.3) * mark_albedo(u, seed);
    let night = planet.sun.w;
    let flat_lit = night + (1.0 - night) * daylight(mu, 0.08);
    let shaded = albedo * (night + (1.0 - night) * day_gain(albedo) * lit);
    let color = mix(planet.flat_color.rgb * flat_lit, shaded, planet.pole.w);
    return Surface(vec4(dither(in.position.xy, color), hit.cover), clip.z / clip.w);
}
#endif

#ifdef SURFACE
struct Surface {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Derivative of the longitude without the jump at the edge of the map.
fn wrapped(a: f32, b: f32) -> f32 {
    return select(a, b, abs(b) < abs(a));
}

// Surface pass: intersect the sphere analytically (the mesh facets lie below the radius), derive
// normal and map coordinate, shade, then put the atmosphere in front.
@fragment
fn fragment(in: VertexOutput) -> Surface {
    let kind = planet.extra.x;
    let fade = planet.pole.w;
    let s = planet.sun.xyz;
    let d = normalize(in.world_position.xyz - view.world_position);
    let v = -d;
    let night = planet.sun.w;

    // Place, normal and map coordinate from the intersection point.
    let ground = ground_hit(d);
    let normal = normalize(eye_position() + d * ground.t);
    let coverage = clamp(0.5 + ground.disc / max(fwidth(ground.disc), 1e-20), 0.0, 1.0);
    let clip = view.clip_from_world
        * vec4(view.world_position + d * ground.t * planet.center.w, 1.0);
    let depth = clip.z / clip.w;

    let pole = planet.pole.xyz;
    let local = vec3(dot(normal, planet.axis_x.xyz), dot(normal, pole), dot(normal, planet.axis_z.xyz));
    let uv = vec2(
        0.5 + atan2(-local.z, local.x) / (2.0 * PI),
        0.5 - asin(clamp(local.y, -1.0, 1.0)) / PI,
    );
    let turned = fract(uv.x + 0.5);
    let ddx = vec2(wrapped(dpdx(uv.x), dpdx(turned)), dpdx(uv.y));
    let ddy = vec2(wrapped(dpdy(uv.x), dpdy(turned)), dpdy(uv.y));
    let east_raw = cross(pole, normal);
    let east = east_raw / max(length(east_raw), 1e-4);
    let north = cross(normal, east);

    let base = textureSampleGrad(map, map_sampler, uv, ddx, ddy).rgb;
    let night_texel = textureSampleGrad(night_map, map_sampler, uv, ddx, ddy).rgb;
    let water = textureSampleGrad(water_map, map_sampler, uv, ddx, ddy).r;
    let relief = textureSampleGrad(normal_map, map_sampler, uv, ddx, ddy).xy * 2.0 - 1.0;
    let cloud = textureSampleGrad(cloud_map, map_sampler, uv, ddx, ddy).r;
    // Clouds 0.3 % above the ground cast their shadow away from the Sun.
    let mu_flat = dot(normal, s);
    let lift = 0.003 / max(mu_flat, 0.15);
    let cos_lat = max(length(east_raw), 0.05);
    let offset = vec2(dot(s, east) / (2.0 * PI * cos_lat), -dot(s, north) / PI) * lift;
    let above = textureSampleGrad(cloud_map, map_sampler, uv + offset, ddx, ddy).r;
    let ring_light = ring_shadow(normal, s);
    // Size of a pixel on the sphere in radii.
    let pixel = length(fwidth(local));
    // Only after all derivatives: next to the sphere there is nothing.
    if coverage <= 0.0 {
        discard;
    }
    let footprint = abs(ddx) + abs(ddy);
    let width = max(2.0 * footprint.x, footprint.y);

    if kind == SUN {
        // Only a hint of structure, the disc stays glaring.
        let grain = dot(base, vec3(0.333));
        let texture = mix(1.0, 0.55 + 1.3 * grain, fade);
        return Surface(vec4(planet.flat_color.rgb * texture, coverage), depth);
    }

    var color = planet.flat_color.rgb * (night + (1.0 - night) * daylight(mu_flat, 0.08));
    if fade > 0.0 {
        var albedo = saturate_color(base, planet.params.x) * planet.params.y;
        var mu = mu_flat;
        let soft = select(0.04, 0.1, planet.absorb.w > 0.0);
        if kind == EARTH {
            // Relief only subtly. The green channel of the map points south.
            let bumped = normalize(normal + 0.5 * (relief.x * east - relief.y * north));
            mu = dot(bumped, s);
        }
        let lit = daylight(mu, soft);
        // Gas planets darken towards the edge, so the disc runs into the rim.
        var shade = lit * pow(max(dot(normal, v), 1e-3), planet.params.z);
        if kind == SATURN {
            shade *= ring_light;
        }
        // The night side of the Earth is darker so that the city lights show.
        let floor_light = select(night, 0.25 * night, kind == EARTH);
        let warm = sun_tint(mu_flat);
        var mapped = albedo * (floor_light + (1.0 - floor_light) * day_gain(albedo) * shade * warm);
        if kind == EARTH {
            let cover = smoothstep(0.02, 1.0, cloud);
            let sunlit = daylight(mu_flat, soft);
            mapped *= 1.0 - 0.4 * above * smoothstep(0.0, 0.3, mu_flat);
            // Glint only on open water.
            let open = 1.0 - smoothstep(0.02, 0.35, cloud);
            mapped += sea_glint(uv, width, normal, s, v)
                * warm * water * open * smoothstep(0.0, 0.15, mu_flat);
            let cloud_color = vec3(0.82, 0.83, 0.85);
            let white = cloud_color
                * (0.15 * night + (1.0 - 0.15 * night) * day_gain(cloud_color) * sunlit * warm);
            mapped = mix(mapped, white, cover * 0.95);
            let dark = 1.0 - smoothstep(-0.12, 0.08, mu_flat);
            let lamps = max(night_texel - vec3(0.012), vec3(0.0));
            mapped += lamps * vec3(1.5, 1.25, 0.9) * dark * (1.0 - 0.85 * cover);
        }
        color = mix(color, mapped, fade);
    }

    // The air in front, also above the clouds.
    let air = atmosphere(eye_position(), d, true);
    color = color * pow(air.through, vec3(RELIEF)) + air.light;
    return Surface(vec4(dither(in.position.xy, color), coverage), depth);
}
#endif

#ifdef AIR
// Rim outside the disc. Premultiplied: scattered light added, what lies behind weakened by the mean
// transmission.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    // Whether the ray ends on the ground is decided by the same computation as there.
    let air = atmosphere(eye_position(), d, ground_hit(d).disc > 0.0);
    let hidden = 1.0 - dot(air.through, vec3(0.2126, 0.7152, 0.0722));
    return vec4(dither(in.position.xy, air.light), hidden);
}
#endif

#ifdef RING
// Ring pass: colour and alpha from the radial ring texture, with the shadow of the planet and light
// from the lit or shaded side.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ring = textureSample(ring_map, ring_sampler, in.uv);
    let s = planet.sun.xyz;
    let n = planet.pole.xyz;
    let q = (in.world_position.xyz - planet.center.xyz) / planet.center.w;
    // Shadow of the sphere: behind it and closer than one radius to the axis.
    let along = dot(q, s);
    let beside = length(q - s * along);
    let shadow = select(1.0, smoothstep(0.99, 1.01, beside), along < 0.0);
    let v = normalize(view.world_position - in.world_position.xyz);
    let same_side = dot(s, n) * dot(v, n) > 0.0;
    // A low Sun lights more weakly.
    let height = 0.55 + 0.45 * sqrt(abs(dot(s, n)));
    // From the shaded side light only shines through the thin parts.
    let through = 0.12 + 0.45 * (1.0 - ring.a);
    let lit = height * select(through, 1.0, same_side);
    let night = planet.sun.w;
    let color = saturate_color(ring.rgb, planet.params.x) * 2.4 * (night + (1.0 - night) * lit * shadow);
    let alpha = ring.a * planet.pole.w;
    return vec4(dither(in.position.xy, color) * alpha, alpha);
}
#endif
