//! Texture handling shared by the models and the planet maps: decides which images need mipmaps and
//! installs the chain computed by `mission::texture`.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::TextureFormat,
};

/// Anisotropic filtering keeps seams and rims seen at a grazing angle sharp.
const ANISOTROPY: u16 = 16;

/// `true` for RGBA8 images without mipmaps, the input `mission::texture::mip_chain` expects.
pub fn needs_mips(image: &Image) -> bool {
    let rgba8 = matches!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    );
    rgba8 && image.texture_descriptor.mip_level_count == 1
}

/// Installs a finished mip chain (`data`, `levels` levels including the base), switches on
/// anisotropic filtering and releases the CPU copy after upload.
pub fn apply(image: &mut Image, data: Vec<u8>, levels: u32) {
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    let mut sampler = match &image.sampler {
        ImageSampler::Descriptor(sampler) => sampler.clone(),
        ImageSampler::Default => ImageSamplerDescriptor::linear(),
    };
    sampler.set_anisotropic_filter(ANISOTROPY);
    image.sampler = ImageSampler::Descriptor(sampler);
    // After the upload the main memory needs no copy any more.
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
}
