//! Gradient noise in three dimensions. Evaluated on the unit sphere it gives a sky with neither
//! seams at the edges of the cube map nor distortion at the poles. The results are the same on
//! every machine.

use sim::Vec3;

/// Integer hash of a lattice cell, the same on all machines.
pub fn hash(x: i64, y: i64, z: i64, seed: u64) -> u64 {
    let mut h = seed
        ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ (z as u64).wrapping_mul(0x1656_67b1_9e37_79f9);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// Gradient noise, roughly -1 to 1, continuous with a continuous derivative.
pub fn noise(p: Vec3, seed: u64) -> f64 {
    let base = [p.x.floor(), p.y.floor(), p.z.floor()];
    let f = [p.x - base[0], p.y - base[1], p.z - base[2]];
    let [ix, iy, iz] = base.map(|v| v as i64);
    let fade = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let corner = |dx: i64, dy: i64, dz: i64| {
        let h = hash(ix + dx, iy + dy, iz + dz, seed);
        // One of the twelve directions towards the edges of a cube.
        let (x, y, z) = (f[0] - dx as f64, f[1] - dy as f64, f[2] - dz as f64);
        let (a, b) = match (h >> 2) % 3 {
            0 => (x, y),
            1 => (y, z),
            _ => (z, x),
        };
        (if h & 1 == 0 { a } else { -a }) + (if h & 2 == 0 { b } else { -b })
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let plane = |dz| {
        mix(
            mix(corner(0, 0, dz), corner(1, 0, dz), fade[0]),
            mix(corner(0, 1, dz), corner(1, 1, dz), fade[0]),
            fade[1],
        )
    };
    mix(plane(0), plane(1), fade[2])
}

/// Sum of several octaves of [`noise`], each with about half the strength (0.55) and double the
/// fineness (2.03) of the one before; roughly -1 to 1.
pub fn fbm(p: Vec3, octaves: u32, seed: u64) -> f64 {
    let (mut sum, mut total, mut weight, mut scale) = (0.0, 0.0, 1.0, 1.0);
    for i in 0..octaves {
        sum += weight * noise(p * scale, seed.wrapping_add(u64::from(i)));
        total += weight;
        weight *= 0.55;
        scale *= 2.03;
    }
    sum / total
}

/// Branching ridges, 0 to 1; fine branches only sit on coarse ones.
pub fn ridged(p: Vec3, octaves: u32, seed: u64) -> f64 {
    let (mut sum, mut total, mut weight, mut scale, mut parent) = (0.0, 0.0, 1.0, 1.0, 1.0);
    for i in 0..octaves {
        let n = noise(p * scale, seed.wrapping_add(u64::from(i)));
        let ridge = (1.0 - n.abs()).max(0.0).powi(3);
        sum += weight * ridge * parent;
        total += weight;
        parent = (1.6 * ridge).min(1.0);
        weight *= 0.6;
        scale *= 2.11;
    }
    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_bounded_continuous_and_seeded() {
        let mut spread = 0.0_f64;
        for i in 0..2000 {
            let t = f64::from(i) * 0.137;
            let p = Vec3::new(t.sin() * 9.0, (t * 0.7).cos() * 7.0, t * 0.11 - 4.0);
            let n = noise(p, 1);
            assert!(n.abs() <= 1.5, "{n}");
            assert!((noise(p + Vec3::new(1e-7, 1e-7, 1e-7), 1) - n).abs() < 1e-5);
            assert!(fbm(p, 4, 1).abs() <= 1.5);
            assert!((0.0..=1.0).contains(&ridged(p, 5, 1)));
            spread = spread.max((noise(p, 2) - n).abs());
        }
        assert!(spread > 0.3);
    }
}
