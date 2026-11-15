//! Antialiased face numbers rasterised once from the bundled font.
use ab_glyph::{Font, FontRef, ScaleFont, point};
use bevy::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
/// The bundled bold font (DejaVu Sans, licence in `assets/`).
pub const FONT: &[u8] = include_bytes!("../assets/DejaVuSans-Bold.ttf");

pub fn atlas(sides: u32, cols: u32) -> Image {
    const TILE: u32 = 256;
    let width = cols * TILE;
    let background = if sides == 20 {
        [35, 65, 91]
    } else {
        [232, 220, 195]
    };
    let ink = if sides == 20 {
        [250, 241, 217]
    } else {
        [25, 31, 41]
    };
    let mut pixels = Vec::with_capacity((width * width * 4) as usize);
    for _ in 0..width * width {
        pixels.extend([background[0], background[1], background[2], 255]);
    }
    let font = FontRef::try_from_slice(FONT).expect("bundled font");
    for number in 1..=sides {
        let label = number.to_string();
        let scale = if sides == 4 || sides == 8 || sides == 20 {
            if number < 10 { 112. } else { 88. }
        } else if number < 10 {
            140.
        } else {
            112.
        };
        let scaled = font.as_scaled(scale);
        let mut pen = 0.;
        let mut outlines = Vec::new();
        for ch in label.chars() {
            let id = font.glyph_id(ch);
            let glyph = id.with_scale_and_position(scale, point(pen, 0.));
            pen += scaled.h_advance(id);
            outlines.extend(font.outline_glyph(glyph));
        }
        let min_x = outlines
            .iter()
            .map(|g| g.px_bounds().min.x)
            .fold(f32::INFINITY, f32::min);
        let min_y = outlines
            .iter()
            .map(|g| g.px_bounds().min.y)
            .fold(f32::INFINITY, f32::min);
        let max_x = outlines
            .iter()
            .map(|g| g.px_bounds().max.x)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = outlines
            .iter()
            .map(|g| g.px_bounds().max.y)
            .fold(f32::NEG_INFINITY, f32::max);
        let offset_x = (TILE as f32 - (max_x - min_x)) * 0.5 - min_x;
        let offset_y = (TILE as f32 - (max_y - min_y)) * 0.5 - min_y;
        let tile_x = (number - 1) % cols * TILE;
        let tile_y = (number - 1) / cols * TILE;
        for glyph in outlines {
            let bounds = glyph.px_bounds();
            glyph.draw(|x, y, coverage| {
                let x = (x as f32 + bounds.min.x + offset_x).round() as u32;
                let y = (y as f32 + bounds.min.y + offset_y).round() as u32;
                if x >= TILE || y >= TILE {
                    return;
                }
                let i = (((tile_y + y) * width + tile_x + x) * 4) as usize;
                for channel in 0..3 {
                    pixels[i + channel] = (background[channel] as f32 * (1. - coverage)
                        + ink[channel] as f32 * coverage)
                        .round() as u8;
                }
            });
        }
        if number == 6 || number == 9 {
            for y in 180..185 {
                for x in 105..151 {
                    let i = (((tile_y + y) * width + tile_x + x) * 4) as usize;
                    pixels[i..i + 3].copy_from_slice(&ink);
                }
            }
        }
    }
    Image::new(
        Extent3d {
            width,
            height: width,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
