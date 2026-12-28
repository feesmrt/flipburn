//! Gemeinsames für die Texturen des Schiffs und der Planeten.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::TextureFormat,
};

/// Anisotrope Filterung hält streifend gesehene Fugen und Ränder scharf.
const ANISOTROPY: u16 = 16;

/// RGBA8 ohne Mipmaps, so wie `mission::texture::mip_chain` es braucht.
pub fn needs_mips(image: &Image) -> bool {
    let rgba8 = matches!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    );
    rgba8 && image.texture_descriptor.mip_level_count == 1
}

/// Setzt die fertige Mipmap-Kette ein.
pub fn apply(image: &mut Image, data: Vec<u8>, levels: u32) {
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    let mut sampler = match &image.sampler {
        ImageSampler::Descriptor(sampler) => sampler.clone(),
        ImageSampler::Default => ImageSamplerDescriptor::linear(),
    };
    sampler.set_anisotropic_filter(ANISOTROPY);
    image.sampler = ImageSampler::Descriptor(sampler);
    // Nach dem Hochladen braucht der Arbeitsspeicher keine Kopie mehr.
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
}
