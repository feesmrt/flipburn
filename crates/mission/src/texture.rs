//! Mipmaps of the ship textures as pure computation. Without them the fine seams flicker; Bevy
//! creates none for PNG and JPEG. Also the small edits of texture data before upload. Data is
//! RGBA8, row by row.

/// Content of an RGBA8 texture; it determines how to average.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureKind {
    /// sRGB-encoded (colour and emission): average in linear light.
    Color,
    /// Tangent-space normals: average the vectors and renormalise.
    Normal,
    /// Linear values (occlusion, roughness, metal).
    Linear,
}

/// All levels one after the other, the largest first, and their number. `None` if the data does not
/// fit the dimensions.
pub fn mip_chain(
    level0: &[u8],
    width: u32,
    height: u32,
    kind: TextureKind,
) -> Option<(Vec<u8>, u32)> {
    let bytes = width as usize * height as usize * 4;
    if bytes == 0 || level0.len() != bytes {
        return None;
    }
    let srgb = Srgb::new();
    let levels = width.max(height).ilog2() + 1;
    let mut chain = Vec::with_capacity(bytes + bytes / 3 + 16);
    chain.extend_from_slice(level0);
    let (mut start, mut w, mut h) = (0, width as usize, height as usize);
    for _ in 1..levels {
        let next = chain.len();
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        for y in 0..nh {
            for x in 0..nw {
                // With odd dimensions the last row or column is dropped.
                let (x0, x1) = (2 * x, (2 * x + 1).min(w - 1));
                let (y0, y1) = (2 * y, (2 * y + 1).min(h - 1));
                let four = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| {
                    let i = start + (y * w + x) * 4;
                    [chain[i], chain[i + 1], chain[i + 2], chain[i + 3]]
                });
                chain.extend(average(&four, kind, &srgb));
            }
        }
        (start, w, h) = (next, nw, nh);
    }
    Some((chain, levels))
}

/// Tables for the conversion; without them it would be 100 million powers.
struct Srgb {
    linear: [f32; 256],
    encoded: Vec<u8>,
}

impl Srgb {
    const STEPS: f32 = 65535.0;

    fn new() -> Self {
        let linear = std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        let encoded =
            (0..=Self::STEPS as u32).map(|i| encode_srgb(i as f32 / Self::STEPS)).collect();
        Self { linear, encoded }
    }
}

/// Linear value from 0 to 1 as an sRGB byte.
pub fn encode_srgb(linear: f32) -> u8 {
    let x = linear.clamp(0.0, 1.0);
    let c = if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}

/// The mean of four pixels according to the kind of texture.
fn average(four: &[[u8; 4]; 4], kind: TextureKind, srgb: &Srgb) -> [u8; 4] {
    let mean = |c: usize| ((four.iter().map(|p| u32::from(p[c])).sum::<u32>() + 2) / 4) as u8;
    let mut out = [mean(0), mean(1), mean(2), mean(3)];
    match kind {
        TextureKind::Linear => {}
        TextureKind::Color => {
            for c in 0..3 {
                let sum: f32 = four.iter().map(|p| srgb.linear[usize::from(p[c])]).sum();
                out[c] = srgb.encoded[(0.25 * sum * Srgb::STEPS + 0.5) as usize];
            }
        }
        TextureKind::Normal => {
            let n: [f32; 3] = std::array::from_fn(|c| {
                four.iter().map(|p| f32::from(p[c]) / 127.5 - 1.0).sum::<f32>()
            });
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let n = if length > 0.05 { n.map(|x| x / length) } else { [0.0, 0.0, 1.0] };
            for c in 0..3 {
                out[c] = ((n[c] + 1.0) * 127.5).round() as u8;
            }
        }
    }
    out
}

/// Keeps only the first `channels` channels of each pixel of an RGBA8 chain and frees the rest of
/// the memory. For maps of which the shader reads only these.
pub fn keep_channels(data: &mut Vec<u8>, channels: usize) {
    let channels = channels.clamp(1, 4);
    let pixels = data.len() / 4;
    for i in 1..pixels {
        data.copy_within(4 * i..4 * i + channels, channels * i);
    }
    data.truncate(channels * pixels);
    data.shrink_to_fit();
}

/// Bare metal is smoother than in the file by this share.
const POLISH: f64 = 0.35;

/// Separates metal and paint more clearly: in an ORM map (blue metal, green roughness, RGBA8) the
/// roughness is lowered with the metal share. Paint (metal near 0) stays matt.
pub fn polish_metal(orm: &mut [u8]) {
    for pixel in orm.as_chunks_mut::<4>().0 {
        let metal = f64::from(pixel[2]) / 255.0;
        pixel[1] = (f64::from(pixel[1]) * (1.0 - POLISH * metal)).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(kind: TextureKind, pixels: [[u8; 4]; 4]) -> [u8; 4] {
        let (data, levels) = mip_chain(&pixels.concat(), 2, 2, kind).unwrap();
        assert_eq!((levels, data.len()), (2, 20));
        data[16..].try_into().unwrap()
    }

    #[test]
    fn color_is_averaged_in_linear_light() {
        let [black, white] = [[0, 0, 0, 0], [255, 255, 255, 255]];
        // Half the amount of light is sRGB 188, not 128; alpha stays linear.
        let p = last(TextureKind::Color, [black, white, white, black]);
        assert_eq!(p, [188, 188, 188, 128]);
        assert_eq!(last(TextureKind::Linear, [black, white, white, black]), [128; 4]);
    }

    #[test]
    fn every_srgb_value_survives_averaging() {
        for v in 0..=255 {
            assert_eq!(last(TextureKind::Color, [[v; 4]; 4]), [v; 4]);
            assert_eq!(last(TextureKind::Linear, [[v; 4]; 4]), [v; 4]);
        }
    }

    #[test]
    fn normals_stay_unit_vectors() {
        // Two surfaces tilted 45° to the left and right: straight ahead, and with full length (B =
        // 255 instead of 218).
        let [left, right] = [[37, 128, 218, 255], [218, 128, 218, 255]];
        let p = last(TextureKind::Normal, [left, right, left, right]);
        assert!(p[0].abs_diff(128) <= 1 && p[1].abs_diff(128) <= 1 && p[2] >= 254, "{p:?}");
        // If the vectors cancel, the surface stays smooth.
        let p = last(
            TextureKind::Normal,
            [[255, 128, 128, 255], [0, 127, 127, 255]].repeat(2).try_into().unwrap(),
        );
        assert!(p[2] >= 254, "{p:?}");
    }

    #[test]
    fn chain_goes_down_to_one_pixel() {
        // 5 x 2: 5x2, 2x1, 1x1.
        let data: Vec<u8> = (0..40).map(|i| if i % 4 == 0 { i } else { 9 }).collect();
        let (chain, levels) = mip_chain(&data, 5, 2, TextureKind::Linear).unwrap();
        assert_eq!((levels, chain.len()), (3, 40 + 8 + 4));
        assert_eq!(chain[..40], data);
        // First pixel of the second level: mean of 0, 4, 20 and 24.
        assert_eq!(chain[40], 12);
        assert_eq!(mip_chain(&data, 4, 2, TextureKind::Linear), None);
        assert_eq!(mip_chain(&[], 0, 0, TextureKind::Linear), None);
    }

    #[test]
    fn channels_are_cut_without_changing_values() {
        let rgba: Vec<u8> = (0..12).collect();
        for (channels, expected) in
            [(1, vec![0, 4, 8]), (2, vec![0, 1, 4, 5, 8, 9]), (4, rgba.clone())]
        {
            let mut data = rgba.clone();
            keep_channels(&mut data, channels);
            assert_eq!(data, expected);
        }
    }

    #[test]
    fn only_metal_gets_polished() {
        let mut orm = vec![200, 100, 0, 255, 200, 100, 255, 255];
        polish_metal(&mut orm);
        assert_eq!(orm, [200, 100, 0, 255, 200, 65, 255, 255]);
    }
}
