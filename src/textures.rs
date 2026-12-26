//! Loads the generated PBR textures and builds full mip chains for them
//! (Bevy does not), so ground and foliage stay clean at a distance.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// sRGB colour, alpha is plain data.
    Color,
    /// sRGB colour, alpha is a cut-out: keep its coverage in smaller mips.
    Cutout,
    /// Linear data.
    Data,
}

pub struct Pixels {
    pub size: u32,
    pub rgba: Vec<u8>,
}

pub fn read(path: &Path) -> Pixels {
    let img = image::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgba8();
    assert_eq!(img.width(), img.height(), "{} must be square", path.display());
    Pixels { size: img.width(), rgba: img.into_raw() }
}

fn to_linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f32) -> u8 {
    let v = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0 + 0.5) as u8
}

fn coverage(level: &[u8], scale: f32) -> f32 {
    level.chunks_exact(4).filter(|p| p[3] as f32 * scale >= 127.5).count() as f32 / (level.len() / 4) as f32
}

/// The image followed by all its smaller mip levels.
pub fn mip_chain(px: &Pixels, kind: Kind) -> Vec<u8> {
    let lut: Vec<f32> = (0..=255u8).map(to_linear).collect();
    let mut out = px.rgba.clone();
    let mut level = px.rgba.clone();
    let mut n = px.size as usize;
    let target = coverage(&level, 1.0);
    while n > 1 {
        let half = n / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                let at = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| ((y * 2 + dy) * n + x * 2 + dx) * 4);
                for c in 0..4 {
                    if c < 3 && kind != Kind::Data {
                        next.push(to_srgb(at.iter().map(|i| lut[level[i + c] as usize]).sum::<f32>() / 4.0));
                    } else {
                        next.push((at.iter().map(|i| level[i + c] as u32).sum::<u32>() / 4) as u8);
                    }
                }
            }
        }
        if kind == Kind::Cutout {
            let (mut lo, mut hi) = (0.5f32, 6.0f32);
            for _ in 0..9 {
                let mid = (lo + hi) / 2.0;
                if coverage(&next, mid) < target { lo = mid } else { hi = mid }
            }
            next.chunks_exact_mut(4).for_each(|p| p[3] = (p[3] as f32 * hi).ceil().min(255.0) as u8);
        }
        out.extend_from_slice(&next);
        level = next;
        n = half;
    }
    out
}

/// Build one texture (or an array, one layer per chain) from finished mip chains.
pub fn texture(size: u32, chains: &[Vec<u8>], kind: Kind) -> Image {
    let format = if kind == Kind::Data { TextureFormat::Rgba8Unorm } else { TextureFormat::Rgba8UnormSrgb };
    let mut img = Image::new_uninit(
        Extent3d { width: size, height: size, depth_or_array_layers: chains.len() as u32 },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = Some(chains.concat());
    img.texture_descriptor.mip_level_count = size.ilog2() + 1;
    if chains.len() > 1 {
        img.texture_view_descriptor =
            Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    }
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img
}

/// Our packed maps hold normal xy, roughness and occlusion. StandardMaterial
/// wants a normal map and an occlusion/roughness/metal map (metal comes from
/// the colour map's alpha).
pub fn unpack(albedo: &Pixels, packed: &Pixels) -> (Pixels, Pixels) {
    let (mut normal, mut orm) = (Vec::with_capacity(packed.rgba.len()), Vec::with_capacity(packed.rgba.len()));
    for (a, p) in albedo.rgba.chunks_exact(4).zip(packed.rgba.chunks_exact(4)) {
        let x = p[0] as f32 / 127.5 - 1.0;
        let y = p[1] as f32 / 127.5 - 1.0;
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        normal.extend_from_slice(&[p[0], p[1], ((z * 0.5 + 0.5) * 255.0) as u8, 255]);
        orm.extend_from_slice(&[p[3], p[2], a[3], 255]);
    }
    (Pixels { size: packed.size, rgba: normal }, Pixels { size: packed.size, rgba: orm })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_reach_one_pixel_and_keep_coverage() {
        // A cut-out covering a quarter of the texture in thin stripes.
        let rgba = (0..64 * 64).flat_map(|i| [200, 100, 50, if i % 4 == 0 { 255 } else { 0 }]).collect();
        let px = Pixels { size: 64, rgba };
        let chain = mip_chain(&px, Kind::Cutout);
        assert_eq!(chain.len(), (0..7).map(|l| (64usize >> l).pow(2) * 4).sum::<usize>());
        let second = &chain[64 * 64 * 4..][..32 * 32 * 4];
        assert!(coverage(second, 1.0) >= 0.25);
        assert_eq!(second[0], 200);
    }
}
