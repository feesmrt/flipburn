//! The sky the warp lens looks into where the picture of the scene does not reach: the cube map of
//! [`crate::sky::Sky`] with the stars of [`crate::scene::stars`] painted into it, at the places and
//! with about the size and brightness they have in the scene.

use crate::{
    scene::Star,
    sky::{Sky, rgb9e5},
    sky_map::mirrored,
};
use sim::Vec3;

/// Face and coordinates (-1 to 1) of the direction `d` of the scene, the inverse of
/// [`crate::sky_map::face_direction`] after [`mirrored`].
pub fn face_of(d: Vec3) -> (usize, f64, f64) {
    let t = mirrored(d);
    let (x, y, z) = (t.x.abs(), t.y.abs(), t.z.abs());
    if x >= y && x >= z {
        if t.x > 0.0 { (0, -t.z / x, -t.y / x) } else { (1, t.z / x, -t.y / x) }
    } else if y >= z {
        if t.y > 0.0 { (2, t.x / y, t.z / y) } else { (3, t.x / y, -t.z / y) }
    } else if t.z > 0.0 {
        (4, t.x / z, -t.y / z)
    } else {
        (5, -t.x / z, -t.y / z)
    }
}

fn unpack(p: u32) -> [f64; 3] {
    let scale = 2f64.powi((p >> 27) as i32 - 24);
    [p, p >> 9, p >> 18].map(|m| f64::from(m & 511) * scale)
}

/// Six faces of `size` x `size` texels as Rgb9e5, computed on `threads` threads. `pixel` is the
/// visual angle of a pixel of the picture, which sets the size of the stars.
pub fn cubemap(size: u32, threads: usize, stars: &[Star], pixel: f64, sky: &Sky) -> Vec<u8> {
    let mut data = sky.cubemap(size, threads);
    let n = size as usize;
    for star in stars {
        let (face, u, v) = face_of(star.direction);
        let middle = [(u + 1.0) * 0.5 * n as f64 - 0.5, (v + 1.0) * 0.5 * n as f64 - 0.5];
        // A texel in the middle of a face spans 2 / size radians.
        let radius = (pixel * (0.8 + 1.4 * star.brightness.powf(0.3)) * n as f64 / 2.0).max(1.0);
        let level = 10.0 * star.brightness.powf(0.6);
        let reach = radius.ceil() as isize;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (x, y) = (middle[0].round() as isize + dx, middle[1].round() as isize + dy);
                if x < 0 || y < 0 || x >= n as isize || y >= n as isize {
                    continue;
                }
                let away = (x as f64 - middle[0]).hypot(y as f64 - middle[1]);
                let share = (1.0 - away / (radius + 0.5)).max(0.0);
                if share == 0.0 {
                    continue;
                }
                let i = ((face * n + y as usize) * n + x as usize) * 4;
                let texel = &mut data[i..i + 4];
                let mut color =
                    unpack(u32::from_le_bytes([texel[0], texel[1], texel[2], texel[3]]));
                for c in 0..3 {
                    color[c] += level * f64::from(star.color[c]) * share;
                }
                texel.copy_from_slice(&rgb9e5(color).to_le_bytes());
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky_map::face_direction;

    #[test]
    fn faces_invert() {
        for face in 0..6 {
            for (u, v) in [(0.0, 0.0), (0.7, -0.3), (-0.9, 0.95)] {
                let d = mirrored(face_direction(face, u, v));
                let (f, x, y) = face_of(d);
                assert_eq!(f, face);
                assert!((x - u).abs() < 1e-12 && (y - v).abs() < 1e-12, "{face}: {x} {y}");
            }
        }
    }

    #[test]
    fn a_star_lands_where_it_is() {
        let d = Vec3::new(0.3, -0.5, 0.8).normalize();
        let star = Star { direction: d, brightness: 1.0, color: [1.0; 3] };
        let sky = Sky::new(1);
        let size = 64;
        let plain = sky.cubemap(size, 1);
        let with = cubemap(size, 1, &[star], 1e-3, &sky);
        let changed: Vec<usize> = (0..plain.len() / 4)
            .filter(|i| plain[i * 4..i * 4 + 4] != with[i * 4..i * 4 + 4])
            .collect();
        assert!(!changed.is_empty() && changed.len() < 30);
        let (face, u, v) = face_of(d);
        let at = |x: f64| ((x + 1.0) * 0.5 * f64::from(size)) as usize;
        assert!(changed.contains(&((face * 64 + at(v)) * 64 + at(u))), "{changed:?}");
    }
}
