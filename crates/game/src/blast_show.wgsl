
// Puts the cloud from `blast.wgsl`, computed into a smaller image, into the scene at full
// resolution. The depth comes from the cores of the lobes, so that they occlude debris and ship
// sharply even with a coarse image.
//
// One pass on the same bounding sphere: upsample (averaged in old thin smoke), then write a depth.
// Output colour is premultiplied.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

const LOBES = 24u;
// Share of the radius that counts as opaque core.
const CORE = 0.7;

// Like in `blast.wgsl`.
struct Cloud {
    bounds: vec4<f32>,
    sun: vec4<f32>,
    ground: vec4<f32>,
    dust: vec4<f32>,
    // Used part of the small image (xy) and the largest coordinate in it (zw).
    screen: vec4<f32>,
    lobes: array<vec4<f32>, 24>,
    state: array<vec4<f32>, 24>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> cloud: Cloud;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var low: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var low_sampler: sampler;

struct Output {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// Samples the small image, clamped to its used part.
fn pick(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(low, low_sampler, clamp(uv, vec2(0.0), cloud.screen.zw), 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> Output {
    let uv = (in.position.xy - view.viewport.xy) / view.viewport.zw * cloud.screen.xy;
    var color = pick(uv);
    // In thin smoke the scatter pattern of the steps would remain: average over the neighbours. The
    // fireball before that stays sharp.
    let calm = smoothstep(2.2, 4.0, cloud.sun.w);
    if calm > 0.0 {
        let texel = 1.0 / vec2<f32>(textureDimensions(low));
        var sum = vec4(0.0);
        for (var y = -1.5; y < 2.0; y += 1.0) {
            for (var x = -1.5; x < 2.0; x += 1.0) {
                sum += pick(uv + vec2(x, y) * texel);
            }
        }
        color = mix(color, sum / 16.0, calm);
    }
    if color.a < 0.004 && max(color.r, max(color.g, color.b)) < 0.002 {
        discard;
    }
    let eye = view.world_position;
    let ray = normalize(in.world_position.xyz - eye);
    // The front core on the ray; otherwise the nearest point to the lobes.
    var core = 1e9;
    var near = 1e9;
    for (var i = 0u; i < LOBES; i++) {
        if cloud.state[i].y <= 0.05 {
            continue;
        }
        let ball = cloud.lobes[i];
        let to = eye - ball.xyz;
        let b = dot(to, ray);
        let d = b * b - dot(to, to) + ball.w * ball.w * CORE * CORE;
        if d > 0.0 && -b + sqrt(d) > 0.0 {
            core = min(core, max(-b - sqrt(d), 1.0));
        } else if -b > 0.0 && b * b - dot(to, to) + ball.w * ball.w * 2.0 > 0.0 {
            near = min(near, -b);
        }
    }
    var surface = select(core, near, core > 1e8);
    if surface > 1e8 {
        surface = max(dot(cloud.bounds.xyz - eye, ray), 1.0);
    }
    // Never behind the ground, otherwise it would cut the cloud off.
    if cloud.ground.w > 0.5 {
        let slope = dot(ray, cloud.ground.xyz);
        let height = dot(eye, cloud.ground.xyz);
        if slope < -1e-5 && height > 0.0 {
            surface = min(surface, 0.995 * -height / slope);
        }
    }
    let clip = view.clip_from_world * vec4(eye + ray * surface, 1.0);
    var out: Output;
    out.color = color;
    out.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    return out;
}
