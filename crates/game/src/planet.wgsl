// Himmelskörper: eine Sonnenrichtung je Körper, Licht linear und ohne Bevys
// Lampen. Tonemapping und Bloom folgen danach wie bei allem anderen.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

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

const PI = 3.14159265;
const EARTH = 1.0;
const SUN = 2.0;
const SATURN = 3.0;

fn saturate_color(c: vec3<f32>, amount: f32) -> vec3<f32> {
    let grey = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return mix(vec3(grey), c, amount);
}

// Lambert mit weichem Übergang an der Tag-Nacht-Grenze.
fn daylight(mu: f32, soft: f32) -> f32 {
    let x = clamp(mu + soft, 0.0, 2.0 * soft);
    return select(x * x / (4.0 * soft), mu, mu > soft);
}

// Feste Belichtung: Das Tonemapping drückt Weiß auf halbe Helligkeit. Die
// beleuchtete Seite wird deshalb angehoben, Helles (Wolken, Eis) stärker.
fn day_gain(c: vec3<f32>) -> f32 {
    let light = min(dot(c, vec3(0.2126, 0.7152, 0.0722)), 0.9);
    return 1.2 + 1.5 * light * light;
}

// Einfachstreuung in der Lufthülle, dieselbe Rechnung wie `mission::air`.
// Alles in Körperradien um den Mittelpunkt.

// Schritte je Hälfte des Sehstrahls (vor und hinter dem tiefsten Punkt).
const STEPS = 8;
// Anteil der optischen Tiefe für Sonnen- und Bodenlicht, statt der
// Mehrfachstreuung (`mission::air::RELIEF`).
const AUREOLE = 0.82;
const RELIEF = 0.45;
const RELIEF_HIGH = 0.15;

struct Air {
    light: vec3<f32>,
    through: vec3<f32>,
}

// exp(y²) erfc(y) für y >= 0, auf rund 1 %.
fn erfcx(y: f32) -> f32 {
    let a = 2.0 - (2.0 - 4.0 / PI) / (1.0 + 1.5 * y);
    return 2.0 / (sqrt(PI) * (y + sqrt(y * y + a)));
}

// Luftsäule von einem Punkt in Richtung `mu` (Kosinus zum Zenit), in senkrechten
// Säulen ab dem Boden. Näherung der Chapman-Funktion.
fn column(r: f32, mu: f32, h: f32) -> f32 {
    let here = exp(-(r - 1.0) / h) * sqrt(0.5 * PI * r / h) * erfcx(sqrt(0.5 * r / h) * abs(mu));
    if mu >= 0.0 {
        return here;
    }
    // Abwärts: zweimal ab dem tiefsten Punkt, weniger das Stück dahinter.
    let low = max(r * sqrt(max(1.0 - mu * mu, 0.0)), 1.0);
    return 2.0 * exp(-(low - 1.0) / h) * sqrt(0.5 * PI * low / h) - here;
}

// Weg in der Kugel mit Radius `outer` vom Abstand `r` in Richtung `mu`.
fn chord(r: f32, mu: f32, outer: f32) -> f32 {
    let half = sqrt(max(outer * outer - r * r * (1.0 - mu * mu), 0.0));
    return max(half - r * mu, 0.0) - max(-half - r * mu, 0.0);
}

// Ozonsäule für den Lichtweg (`mission::air::ozone_column`); Schicht von
// `ozone.w` bis `params.w`.
fn ozone_column(r: f32, mu: f32) -> f32 {
    let base = planet.ozone.w;
    let top = planet.params.w;
    if top <= base {
        return 0.0;
    }
    return (chord(r, mu, 1.0 + top) - chord(r, mu, 1.0 + base)) / (top - base);
}

// Ozondichte für den Sehstrahl: Dreieck über der Schicht mit Integral 1.
fn ozone_density(z: f32) -> f32 {
    let half = 0.5 * (planet.params.w - planet.ozone.w);
    if half <= 0.0 {
        return 0.0;
    }
    return max(1.0 - abs(z - planet.ozone.w - half) / half, 0.0) / half;
}

// Ein Schritt am Ort `q` mit Länge `ds`.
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
    // Zur Oberkante hin auf null, sonst zeichnet sie sich ab.
    let top = planet.absorb.w;
    let taper = smoothstep(0.0, 0.5 * top, top - (r - 1.0));
    let gas = planet.rayleigh.rgb * (exp(-(r - 1.0) / hr) / hr * taper);
    let dust = exp(-(r - 1.0) / hm) / hm * taper;
    let ozone = planet.ozone.rgb * ozone_density(r - 1.0);
    let extinction = gas + (planet.haze.rgb + planet.absorb.rgb) * dust + ozone;
    let mu = dot(q, planet.sun.xyz) / max(length(q), 1e-6);
    // Weicher Schatten des Körpers, sonst zeigen sich die Schritte.
    let low = r * sqrt(max(1.0 - mu * mu, 0.0));
    // Beim Stand im Horizont (`low` = `r`) stetig 1.
    let visible = select(smoothstep(1.0 - 2.0 * hr, 1.0, low), 1.0, mu >= 0.0);
    let depth = planet.rayleigh.rgb * column(r, mu, hr)
        + (planet.haze.rgb + planet.absorb.rgb) * column(r, mu, hm);
    // Bei hoher Sonne füllt die Mehrfachstreuung fast alles auf.
    let share = mix(RELIEF, RELIEF_HIGH, smoothstep(0.0, 0.4, mu));
    // Verschlucktes füllt keine Mehrfachstreuung auf: Ozon zählt ganz.
    let way = share * depth + planet.ozone.rgb * ozone_column(r, mu);
    let sunlight = exp(-way) * visible * planet.phase.w;
    let source = (gas * pr + dust * pm) * sunlight;
    let fade = planet.pole.w;
    let through = exp(-extinction * fade * ds);
    (*air).light += (*air).through * source / max(extinction, vec3(1e-6)) * (1.0 - through);
    (*air).through *= through;
}

// Licht und Durchlass entlang des Sehstrahls `d` vom Auge `eye`, für Scheibe
// (`ground`) und Saum gleich. Die Schritte liegen am tiefsten Punkt dichter.
fn atmosphere(eye: vec3<f32>, d: vec3<f32>, ground: bool) -> Air {
    var air = Air(vec3(0.0), vec3(1.0));
    let top = planet.absorb.w;
    if top <= 0.0 || planet.pole.w <= 0.0 {
        return air;
    }
    // Vom tiefsten Punkt aus gerechnet, so bleibt f32 auch von weit weg genau.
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
    // Halb Keule nach vorn, halb gleichmäßig: heller Ring gegen die Sonne, und
    // dichter Dunst leuchtet trotzdem auch mit ihr im Rücken.
    let lobe = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, vec3(1.5));
    // Dunst je Farbe samt Aufhellung dichter Wolkenluft (`extra.w`) und Hof.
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

// Farbe des Lichts am Boden gegenüber dem Sonnenstand im Zenit: an der
// Tag-Nacht-Grenze warm, durch den langen Weg. Nur zur Hälfte, weil das blaue
// Himmelslicht (hier nicht gerechnet) einen Teil ausgleicht.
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

fn hash(p: vec2<u32>) -> f32 {
    var x = p.x * 1597334673u ^ p.y * 3812015801u;
    x = (x ^ (x >> 16u)) * 2246822519u;
    return f32(x >> 8u) / 16777216.0;
}

// Werterauschen auf der Karte, in der Länge geschlossen. Feiner als ein Pixel
// wird es zum Mittelwert.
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

// Sonnenglanz auf rauem Wasser nach der Neigungsverteilung von Cox und Munk:
// breit und schwach, von Windfeldern und Wellen aufgelöst.
fn sea_glint(uv: vec2<f32>, width: f32, n: vec3<f32>, s: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let h = normalize(s + v);
    let nh = max(dot(n, h), 0.05);
    let wind = ripple(uv, 40.0, width) + 0.6 * ripple(uv, 150.0, width) - 0.8;
    // Enger Kern als erkennbares Spiegelbild, weiter Schimmer darum.
    let slope = 0.0075 * exp(0.9 * wind);
    let tan2 = 1.0 / (nh * nh) - 1.0;
    let lobe = 0.7 * exp(-tan2 / slope) / (PI * slope) + 0.3 * exp(-tan2 / 0.05) / (PI * 0.05);
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    let waves = ripple(uv, 500.0, width) + ripple(uv, 1700.0, width) - 1.0;
    let glint = planet.phase.w * fresnel * lobe / (4.0 * max(dot(n, v), 0.3));
    // Warm wie das gespiegelte Sonnenlicht, sonst liest er sich als Wolke.
    return vec3(1.0, 0.88, 0.70) * min(0.4 * glint * max(1.0 + 0.5 * waves, 0.0), 0.5);
}

// Feines Rauschen gegen Stufen in dunklen Verläufen (ein Bit in sRGB).
fn dither(position: vec2<f32>, c: vec3<f32>) -> vec3<f32> {
    let n = fract(52.9829189 * fract(dot(position, vec2(0.06711056, 0.00583715)))) - 0.5;
    return max(c + n * sqrt(max(c, vec3(0.0))) / 160.0, vec3(0.0));
}

// Lichtdurchlass der Ringe für einen Punkt der Planetenoberfläche (in Radien).
fn ring_shadow(p: vec3<f32>, s: vec3<f32>) -> f32 {
    let n = planet.pole.xyz;
    let down = dot(s, n);
    let t = -dot(p, n) / select(down, 1e-4, abs(down) < 1e-4);
    let u = (length(p + s * t) - planet.extra.y) / (planet.extra.z - planet.extra.y);
    // Ohne Verzweigung, damit die Mip-Stufe überall gleich gewählt wird.
    let alpha = textureSample(ring_map, ring_sampler, vec2(u, 0.5)).a;
    let hit = t > 0.0 && u > 0.0 && u < 1.0;
    return 1.0 - select(0.0, 0.88 * alpha, hit) * planet.pole.w;
}

// Der Sehstrahl gegen die Kugel mit Radius 1, das Auge in der Höhe `eye.w`
// über ihr. `disc` > 0: Treffer nach `t` Radien, sonst ist `t` der nächste
// Punkt. So ohne Auslöschung auch 100 m über dem Boden.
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
        // Vom Körper weg: kein Treffer, stetig zum Rand.
        return Ground(min(disc, -c), 0.0);
    }
    return Ground(disc, select(-b, c / (sqrt(max(disc, 0.0)) - b), disc > 0.0));
}

// Das Auge vom Mittelpunkt aus in Körperradien.
fn eye_position() -> vec3<f32> {
    return planet.eye.xyz * (1.0 + planet.eye.w);
}

#ifdef SURFACE
struct Surface {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Ableitung der Länge ohne den Sprung am Rand der Karte.
fn wrapped(a: f32, b: f32) -> f32 {
    return select(a, b, abs(b) < abs(a));
}

@fragment
fn fragment(in: VertexOutput) -> Surface {
    let kind = planet.extra.x;
    let fade = planet.pole.w;
    let s = planet.sun.xyz;
    let d = normalize(in.world_position.xyz - view.world_position);
    let v = -d;
    let night = planet.sun.w;

    // Ort, Normale und Kartenkoordinate aus dem Schnittpunkt.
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
    // Wolken 0,3 % über dem Boden werfen ihren Schatten sonnenabgewandt.
    let mu_flat = dot(normal, s);
    let lift = 0.003 / max(mu_flat, 0.15);
    let cos_lat = max(length(east_raw), 0.05);
    let offset = vec2(dot(s, east) / (2.0 * PI * cos_lat), -dot(s, north) / PI) * lift;
    let above = textureSampleGrad(cloud_map, map_sampler, uv + offset, ddx, ddy).r;
    let ring_light = ring_shadow(normal, s);
    // Erst nach allen Ableitungen: Neben der Kugel ist nichts.
    if coverage <= 0.0 {
        discard;
    }
    let footprint = abs(ddx) + abs(ddy);
    let width = max(2.0 * footprint.x, footprint.y);

    if kind == SUN {
        // Nur ein Hauch Struktur, die Scheibe bleibt gleißend.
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
            // Relief nur dezent. Grün der Karte zeigt nach Süden.
            let bumped = normalize(normal + 0.5 * (relief.x * east - relief.y * north));
            mu = dot(bumped, s);
        }
        let lit = daylight(mu, soft);
        // Gasplaneten werden zum Rand dunkler, so läuft die Scheibe in den Saum.
        var shade = lit * pow(max(dot(normal, v), 1e-3), planet.params.z);
        if kind == SATURN {
            shade *= ring_light;
        }
        // Die Nachtseite der Erde ist dunkler, dort sollen die Lichter wirken.
        let floor_light = select(night, 0.25 * night, kind == EARTH);
        let warm = sun_tint(mu_flat);
        var mapped = albedo * (floor_light + (1.0 - floor_light) * day_gain(albedo) * shade * warm);
        if kind == EARTH {
            let cover = smoothstep(0.02, 1.0, cloud);
            let sunlit = daylight(mu_flat, soft);
            mapped *= 1.0 - 0.4 * above * smoothstep(0.0, 0.3, mu_flat);
            // Glanz nur auf freiem Wasser.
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

    // Die Luft davor, auch über den Wolken.
    let air = atmosphere(eye_position(), d, true);
    color = color * pow(air.through, vec3(RELIEF)) + air.light;
    return Surface(vec4(dither(in.position.xy, color), coverage), depth);
}
#endif

#ifdef AIR
// Saum außerhalb der Scheibe. Vormultipliziert: Streulicht dazu, das Dahinter
// um den mittleren Durchlass geschwächt.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    // Ob der Strahl am Boden endet, entscheidet dieselbe Rechnung wie dort.
    let air = atmosphere(eye_position(), d, ground_hit(d).disc > 0.0);
    let hidden = 1.0 - dot(air.through, vec3(0.2126, 0.7152, 0.0722));
    return vec4(dither(in.position.xy, air.light), hidden);
}
#endif

#ifdef RING
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ring = textureSample(ring_map, ring_sampler, in.uv);
    let s = planet.sun.xyz;
    let n = planet.pole.xyz;
    let q = (in.world_position.xyz - planet.center.xyz) / planet.center.w;
    // Schatten der Kugel: hinter ihr und näher als ein Radius an der Achse.
    let along = dot(q, s);
    let beside = length(q - s * along);
    let shadow = select(1.0, smoothstep(0.99, 1.01, beside), along < 0.0);
    let v = normalize(view.world_position - in.world_position.xyz);
    let same_side = dot(s, n) * dot(v, n) > 0.0;
    // Flacher Sonnenstand beleuchtet schwächer.
    let height = 0.55 + 0.45 * sqrt(abs(dot(s, n)));
    // Von der Schattenseite scheint Licht nur durch die dünnen Teile.
    let through = 0.12 + 0.45 * (1.0 - ring.a);
    let lit = height * select(through, 1.0, same_side);
    let night = planet.sun.w;
    let color = saturate_color(ring.rgb, planet.params.x) * 2.4 * (night + (1.0 - night) * lit * shadow);
    let alpha = ring.a * planet.pole.w;
    return vec4(dither(in.position.xy, color) * alpha, alpha);
}
#endif
