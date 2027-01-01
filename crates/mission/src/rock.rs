//! What `game/src/planet.wgsl` draws the four large asteroids from: the shape of [`sim::shape`] and
//! the looks of each ground, as the numbers of its uniform block. [`height`] is the reference for
//! the shader's `ground_height`; change both together.
//!
//! The directions of Occator and Rheasilvia are the real ones, the colours follow the descriptions
//! from Dawn and VLT/SPHERE (Ceres very dark grey, Vesta bright and yellowish with dark and light
//! patches, Pallas a little bluish with one bright spot in the south, Hygiea very dark and
//! brownish). All strengths are chosen by eye.

use sim::{
    Body, Vec3,
    shape::{RIM_WIDTH, STEEPEST, Shape},
};

/// Room for the basins and peaks in the shader.
pub const FEATURES: usize = 12;
/// Room for the bright and dark marks in the shader.
pub const MARKS: usize = 6;

/// The uniform block `Rock` of `planet.wgsl`, in its order. Directions are in the body frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RockData {
    /// Semi-axes in mean radii; lowest ground.
    pub axes: [f32; 4],
    /// Highest ground in mean radii, [`STEEPEST`], number of features, [`RIM_WIDTH`].
    pub bounds: [f32; 4],
    /// Two vectors per feature: centre and reach; depth, rim, peak, core.
    pub features: [[f32; 4]; 2 * FEATURES],
    /// Albedo (linear RGB) and strength of the mottling.
    pub tint: [f32; 4],
    /// Share of cells with a crater, depth of the craters, share of young ones, share with a dark
    /// floor.
    pub craters: [f32; 4],
    /// Strength of the troughs round the first feature, of the dark patches, number of marks, the
    /// most `h` rises ([`Shape::rise`]).
    pub extra: [f32; 4],
    /// Two vectors per mark: direction and radius; brightening, rays.
    pub marks: [[f32; 4]; 2 * MARKS],
}

/// A mark: latitude and east longitude in degrees, radius in km, change of the albedo (1 doubles
/// it) and strength of the rays round it.
struct Mark(f64, f64, f64, f32, f32);

struct Ground {
    albedo: [f32; 3],
    mottle: f32,
    craters: [f32; 4],
    troughs: f32,
    patches: f32,
    marks: &'static [Mark],
}

fn ground(body: Body) -> Option<Ground> {
    Some(match body {
        // Dark and subdued, with the salt of Occator and the bright flanks of Ahuna Mons.
        Body::Ceres => Ground {
            albedo: [0.175, 0.158, 0.14],
            mottle: 0.16,
            craters: [0.85, 0.55, 0.07, 0.0],
            troughs: 0.0,
            patches: 0.0,
            marks: &[
                Mark(19.8, 239.4, 11.0, 5.0, 0.0),
                Mark(20.4, 243.0, 7.0, 3.5, 0.0),
                Mark(19.8, 239.3, 46.0, 0.35, 0.25),
                Mark(-10.5, 316.2, 13.0, 0.9, 0.0),
                Mark(24.0, 20.0, 18.0, 0.8, 0.45),
            ],
        },
        // Bright and yellowish, patchy, with troughs round its middle.
        Body::Vesta => Ground {
            albedo: [0.45, 0.39, 0.285],
            mottle: 0.32,
            craters: [0.85, 0.9, 0.16, 0.22],
            troughs: 1.0,
            patches: 0.45,
            marks: &[
                Mark(-6.0, 20.0, 20.0, 0.75, 0.6),
                Mark(14.0, 205.0, 42.0, -0.45, 0.0),
                Mark(-18.0, 265.0, 55.0, -0.35, 0.0),
                Mark(30.0, 110.0, 14.0, 0.8, 0.35),
            ],
        },
        // Crowded with craters, a little blue, one bright spot in the south.
        Body::Pallas => Ground {
            albedo: [0.245, 0.262, 0.3],
            mottle: 0.12,
            craters: [1.0, 1.25, 0.14, 0.0],
            troughs: 0.0,
            patches: 0.0,
            marks: &[Mark(-36.0, 55.0, 30.0, 1.3, 0.25)],
        },
        // Very dark, brownish and smooth.
        Body::Hygiea => Ground {
            albedo: [0.125, 0.096, 0.07],
            mottle: 0.12,
            craters: [0.45, 0.45, 0.03, 0.0],
            troughs: 0.0,
            patches: 0.0,
            marks: &[],
        },
        _ => return None,
    })
}

fn vec4(v: Vec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

/// The block for `body`; `None` for the bodies that are spheres.
pub fn data(body: Body) -> Option<RockData> {
    let (shape, look) = (Shape::of(body)?, ground(body)?);
    let mut features = [[0.0; 4]; 2 * FEATURES];
    for (slot, f) in features.as_chunks_mut::<2>().0.iter_mut().zip(&shape.features) {
        slot[0] = vec4(f.centre, f.reach);
        slot[1] = [f.depth as f32, f.rim as f32, f.peak as f32, f.core as f32];
    }
    let mut marks = [[0.0; 4]; 2 * MARKS];
    for (slot, &Mark(lat, lon, km, gain, rays)) in
        marks.as_chunks_mut::<2>().0.iter_mut().zip(look.marks)
    {
        let (lat, lon) = (lat.to_radians(), lon.to_radians());
        let n = Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
        slot[0] = vec4(n, km * 1e3 / body.radius());
        slot[1] = [gain, rays, 0.0, 0.0];
    }
    let [r, g, b] = look.albedo;
    Some(RockData {
        axes: vec4(shape.axes, shape.lowest),
        bounds: [
            shape.highest as f32,
            STEEPEST as f32,
            shape.features.len() as f32,
            RIM_WIDTH as f32,
        ],
        features,
        tint: [r, g, b, look.mottle],
        craters: look.craters,
        extra: [look.troughs, look.patches, look.marks.len() as f32, shape.rise as f32],
        marks,
    })
}

/// Height of the point `p` (body frame, mean radii) over the ground, along its direction from the
/// centre: the computation of the shader, in `f32` from the numbers it gets.
pub fn height(rock: &RockData, p: [f32; 3]) -> f32 {
    let q: [f32; 3] = std::array::from_fn(|i| p[i] / rock.axes[i]);
    let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
    let mut h = 0.0;
    for f in rock.features.as_chunks::<2>().0.iter().take(rock.bounds[2] as usize) {
        let d: [f32; 3] = std::array::from_fn(|i| q[i] / length - f[0][i]);
        let x = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / f[0][3];
        if x < 2.0 {
            let [depth, rim, peak, core] = f[1];
            let bowl = (1.0 - x * x).max(0.0);
            let edge = (x - 1.0) / rock.bounds[3];
            let middle = x / core;
            h +=
                -depth * bowl * bowl + rim * (-edge * edge).exp() + peak * (-middle * middle).exp();
        }
    }
    let out = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    out * (1.0 - (1.0 + h) / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_numbers_give_the_ground_of_sim() {
        for body in Body::SMALL {
            let (rock, shape) = (data(body).unwrap(), Shape::of(body).unwrap());
            assert!(shape.features.len() <= FEATURES);
            assert!(ground(body).unwrap().marks.len() <= MARKS);
            for i in 0..5_000 {
                let z = 1.0 - (f64::from(i) + 0.5) / 2_500.0;
                let (s, c) = (f64::from(i) * 2.399_963).sin_cos();
                let r = (1.0 - z * z).sqrt();
                let n = Vec3::new(r * c, r * s, z);
                let p = n * shape.radius(n);
                let off = height(&rock, [p.x as f32, p.y as f32, p.z as f32]);
                // 2·10⁻⁶ radii: 1 m on Ceres.
                assert!(off.abs() < 2e-6, "{body:?} {n:?}: {off}");
                let above = n * (shape.radius(n) + 0.01);
                let off = height(&rock, [above.x as f32, above.y as f32, above.z as f32]);
                assert!((off - 0.01).abs() < 2e-5, "{body:?}: {off}");
            }
        }
        assert!(data(Body::Moon).is_none());
    }

    /// The formula stands in the shader once more: it must be the one tested here.
    #[test]
    fn the_shader_has_the_same_formula() {
        let shader = include_str!("../../game/src/planet.wgsl");
        for line in [
            "let bowl = max(1.0 - x * x, 0.0);",
            "let edge = (x - 1.0) / rock.bounds.w;",
            "let middle = x / form.w;",
            "h += -form.x * bowl * bowl + form.y * exp(-edge * edge) + form.z * exp(-middle * middle);",
            "return length(p) * (1.0 - (1.0 + h) / l);",
        ] {
            assert!(shader.contains(line), "{line}");
        }
    }
}
