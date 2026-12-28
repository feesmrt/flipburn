//! Umgebung für die Spiegelungen am Schiff, als Würfelkarte: derselbe Himmel
//! wie im Hintergrund ([`crate::sky`]) und dazu die Sonnenseite. Der Himmel steht
//! fest, nur die Sonnenseite wandert mit der Sonne.

use crate::{sky::Sky, texture::encode_srgb};
use sim::Vec3;

/// Schwaches, farbloses Grundlicht in jeder Richtung: Der Umriss der
/// Schattenseite bleibt so gerade noch zu sehen.
const FLOOR: [f64; 3] = [0.004, 0.004, 0.004];
/// Der Himmel spiegelt verstärkt, sonst bliebe vom Band nichts zu sehen.
const SKY_GAIN: f64 = 3.0;
/// Schmaler Schein um die Sonne, den blankes Metall spiegeln kann. Breiter
/// wäre er ein zweites Fülllicht.
const SUN_SIDE: [f64; 3] = [0.45, 0.40, 0.33];
const SUN_TIGHTNESS: i32 = 12;
/// Stufen je Einheit, auf die die Sonnenrichtung gerundet wird (etwa 1°).
const SUN_STEPS: f64 = 48.0;

/// Richtung zur Mitte eines Texels, `u` und `v` von -1 bis 1 (nach rechts und
/// unten), Flächen in der Reihenfolge der GPU: +X, -X, +Y, -Y, +Z, -Z.
pub fn face_direction(face: usize, u: f64, v: f64) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
}

/// Bevys Würfelkarten sind linkshändig: Die Z-Achse ist gespiegelt.
pub fn mirrored(d: Vec3) -> Vec3 {
    Vec3::new(d.x, d.y, -d.z)
}

/// Sonnenrichtung als Rasterpunkt. Ändert er sich, ist die Umgebung neu zu
/// rechnen; sie hängt allein davon ab, nicht vom Weg dorthin.
pub fn sun_step(toward_sun: Vec3) -> [i32; 3] {
    let d = toward_sun.normalize() * SUN_STEPS;
    [d.x, d.y, d.z].map(|x| x.round() as i32)
}

/// Der Himmel in grober Auflösung, je Texel aus 4 x 4 Proben gemittelt.
pub fn base(sky: &Sky, size: u32) -> Vec<[f64; 3]> {
    const SAMPLES: u32 = 4;
    let at = |i: u32| 2.0 * (f64::from(i) + 0.5) / f64::from(size * SAMPLES) - 1.0;
    let weight = 1.0 / f64::from(SAMPLES * SAMPLES);
    let mut base = Vec::with_capacity(6 * (size * size) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let mut color = [0.0; 3];
                for j in 0..SAMPLES {
                    for i in 0..SAMPLES {
                        let d = face_direction(face, at(x * SAMPLES + i), at(y * SAMPLES + j));
                        let c = sky.radiance(mirrored(d));
                        for k in 0..3 {
                            color[k] += weight * c[k];
                        }
                    }
                }
                base.push(color);
            }
        }
    }
    base
}

/// Lineare RGB-Helligkeit der Umgebung. `sky` ist der Himmel in dieser Richtung.
fn radiance(direction: Vec3, sky: [f64; 3], sun: Vec3) -> [f64; 3] {
    let side = direction.normalize().dot(sun).max(0.0).powi(SUN_TIGHTNESS);
    std::array::from_fn(|c| FLOOR[c] + SKY_GAIN * sky[c] + SUN_SIDE[c] * side)
}

/// Sechs Flächen mit `size` x `size` Pixeln, RGBA8 in sRGB. `base` stammt aus
/// [`base`] mit derselben Größe oder ist leer, solange der Himmel noch rechnet.
pub fn cubemap(size: u32, base: &[[f64; 3]], sun: [i32; 3]) -> Vec<u8> {
    let at = |i: u32| 2.0 * (f64::from(i) + 0.5) / f64::from(size) - 1.0;
    let sun = Vec3::new(sun[0].into(), sun[1].into(), sun[2].into()).normalize();
    let mut data = Vec::with_capacity(6 * (size * size * 4) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let d = mirrored(face_direction(face, at(x), at(y)));
                let sky = base.get(data.len() / 4).copied().unwrap_or_default();
                data.extend(radiance(d, sky, sun).map(|c| encode_srgb(c as f32)));
                data.push(255);
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::SEED;

    #[test]
    fn faces_follow_the_gpu_order() {
        for face in 0..6 {
            let d = face_direction(face, 0.0, 0.0);
            let axis = [d.x, d.y, d.z][face / 2];
            assert_eq!(axis, if face % 2 == 0 { 1.0 } else { -1.0 });
            assert_eq!(d.length(), 1.0);
            // Die Auswahlregel der GPU liefert u und v zurück.
            let (u, v) = (0.25, -0.5);
            let d = face_direction(face, u, v);
            let (sc, tc) = match face {
                0 => (-d.z, -d.y),
                1 => (d.z, -d.y),
                2 => (d.x, d.z),
                3 => (d.x, -d.z),
                4 => (d.x, -d.y),
                _ => (-d.x, -d.y),
            };
            let major = [d.x, d.y, d.z][face / 2].abs();
            assert!((sc / major - u).abs() < 1e-12 && (tc / major - v).abs() < 1e-12);
        }
    }

    #[test]
    fn surroundings_are_dim_with_a_brighter_sun_side() {
        let sky = Sky::new(SEED);
        let sun = Vec3::new(1.0, 0.0, 0.0);
        let sum = |d: Vec3, sun: Vec3| {
            let seen = sky.radiance(d);
            radiance(d, seen, sun).iter().sum::<f64>()
        };
        assert!(sum(sun, sun) > 3.0 * sum(-sun, sun));
        for face in 0..6 {
            for (u, v) in [(0.0, 0.0), (0.7, -0.7), (-1.0, 1.0)] {
                let d = face_direction(face, u, v).normalize();
                let c = radiance(d, sky.radiance(d), sun);
                assert!(c.iter().all(|&x| x > 0.0 && x <= 1.0), "{c:?}");
            }
        }
    }

    #[test]
    fn sun_side_stands_toward_the_sun_and_the_sky_stays() {
        let sky = base(&Sky::new(SEED), 16);
        for dir in [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(-3.0, 0.1, -4.0)]
        {
            let step = sun_step(dir);
            let data = cubemap(16, &sky, step);
            let dark = cubemap(16, &sky, sun_step(-dir));
            // Hellstes Texel: in Richtung Sonne (gespiegelte Z-Achse).
            let best = (0..6 * 256)
                .max_by_key(|i| data[4 * i..4 * i + 3].iter().map(|&x| u32::from(x)).sum::<u32>());
            let i = best.unwrap();
            let at = |x: usize| 2.0 * (x as f64 + 0.5) / 16.0 - 1.0;
            let d = mirrored(face_direction(i / 256, at(i % 16), at(i / 16 % 16)));
            assert!(d.normalize().dot(dir.normalize()) > 0.95, "{dir:?} {d:?}");
            assert!(data != dark);
        }
    }

    #[test]
    fn surroundings_follow_the_sky() {
        let sky = Sky::new(SEED);
        let with = base(&sky, 16);
        let sun = sun_step(Vec3::new(1.0, 0.0, 0.0));
        let (lit, plain) = (cubemap(16, &with, sun), cubemap(16, &[], sun));
        assert_eq!((lit.len(), plain.len()), (6 * 16 * 16 * 4, 6 * 16 * 16 * 4));
        assert!(lit.chunks(4).all(|p| p[3] == 255));
        // Nirgends dunkler als ohne Himmel, zur Milchstraße hin heller.
        assert!(lit.iter().zip(&plain).all(|(a, b)| a >= b));
        assert!(lit.iter().zip(&plain).any(|(a, b)| *a > b.saturating_add(20)));
    }

    #[test]
    fn sun_steps_are_fine_and_stable() {
        let a = Vec3::new(1.0, 0.0, 0.0);
        assert_eq!(sun_step(a), sun_step(a * 5.0));
        assert_eq!(sun_step(a), sun_step(Vec3::new(1.0, 0.002, 0.0)));
        assert_ne!(sun_step(a), sun_step(Vec3::new(1.0, 0.05, 0.0)));
    }
}
