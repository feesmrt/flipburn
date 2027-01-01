// The two glows of the tractor beam, drawn on the near side of a ball: the shimmer that hugs the
// piece it holds and lights its edge, and the small source at the hatch. Only adds light.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct Halo {
    // Middle in the scene and radius of the ball, m.
    ball: vec4<f32>,
    // Radius of the piece (0: the source at the hatch), strength 0 to 1, time in s, angle of a
    // pixel in rad.
    look: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> halo: Halo;

const TEAL = vec3<f32>(0.16, 0.62, 0.72);
const ICE = vec3<f32>(0.72, 0.94, 1.0);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ray = normalize(in.world_position.xyz - view.world_position);
    let to_middle = halo.ball.xyz - view.world_position;
    let t = max(dot(to_middle, ray), 0.0);
    let miss = ray * t - to_middle;
    let b = length(miss);
    let px = halo.look.w * t;
    let time = halo.look.z;
    var light: vec3<f32>;
    if halo.look.x > 0.0 {
        let r = max(halo.look.x, 2.0 * px);
        // Slow ripples that wander round the edge; the time repeats after 600 s.
        let n = miss / max(b, 1e-4);
        let ripple = sin(dot(n, vec3(7.0, 3.0, 5.0)) + time * 3.1416)
            * sin(dot(n, vec3(-4.0, 8.0, 2.0)) - time * 2.0944);
        let edge = (b - 1.05 * r) / (0.22 * r + 0.8 * px);
        let rim = exp(-edge * edge) * (0.75 + 0.45 * ripple);
        let aura = exp(-b * b / (3.0 * r * r));
        light = mix(TEAL, ICE, 0.3) * rim * 0.55 + TEAL * aura * 0.09;
    } else {
        let core = max(0.13, 1.1 * px);
        let glow = max(0.45, 3.5 * px);
        light = ICE * exp(-b * b / (core * core)) * 3.2 * sqrt(0.13 / core)
            + TEAL * exp(-b * b / (glow * glow)) * 0.5;
    }
    // Nothing at the rim of the ball, and nothing right before the eye.
    light *= (1.0 - smoothstep(0.65, 0.98, b / halo.ball.w)) * smoothstep(0.4, 3.0, t);
    return vec4(light * halo.look.y, 0.0);
}
