//! Smaller copies of the map pictures. The badges and pieces are drawn at a
//! fraction of their size; without these the graphics card skips most of
//! their pixels and the outlines break up.
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

/// Pictures shown much smaller than they are.
const FOLDERS: [&str; 2] = ["ui/places", "ui/pawns"];

pub(crate) struct MipmapPlugin;
impl Plugin for MipmapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, shrink_loaded);
    }
}

fn shrink_loaded(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    for event in events.read() {
        if let AssetEvent::Added { id } = event
            && server
                .get_path(*id)
                .is_some_and(|path| FOLDERS.iter().any(|folder| path.path().starts_with(folder)))
            && let Some(mut image) = images.get_mut(*id)
        {
            add_mipmaps(&mut image);
        }
    }
}

/// Appends every half size down to one pixel. Other formats stay as they are.
pub(crate) fn add_mipmaps(image: &mut Image) {
    let format = image.texture_descriptor.format;
    if image.texture_descriptor.mip_level_count != 1
        || !matches!(format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
    {
        return;
    }
    let mut size = [image.width() as usize, image.height() as usize];
    let Some(data) = &mut image.data else { return };
    if data.len() != size[0] * size[1] * 4 {
        return;
    }
    let mut from = 0;
    let mut levels = 1;
    while size != [1, 1] {
        let smaller = size.map(|n| (n / 2).max(1));
        let level = halve(&data[from..], size, smaller);
        from = data.len();
        data.extend(level);
        size = smaller;
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
}

/// Averages 2x2 blocks. Clear pixels lend no colour to their neighbours.
fn halve(pixels: &[u8], [width, height]: [usize; 2], smaller: [usize; 2]) -> Vec<u8> {
    let mut out = Vec::with_capacity(smaller[0] * smaller[1] * 4);
    for y in 0..smaller[1] {
        for x in 0..smaller[0] {
            let (mut color, mut alpha) = ([0u32; 3], 0u32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y * 2 + dy).min(height - 1) * width + (x * 2 + dx).min(width - 1)) * 4;
                let a = u32::from(pixels[at + 3]);
                alpha += a;
                for c in 0..3 {
                    color[c] += u32::from(pixels[at + c]) * a;
                }
            }
            out.extend(color.map(|c| (c + alpha / 2).checked_div(alpha).unwrap_or(0) as u8));
            out.push(((alpha + 2) / 4) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    #[test]
    fn every_size_down_to_one_pixel_and_no_colour_from_clear_pixels() {
        let red = [200, 0, 0, 255];
        let clear = [0, 255, 0, 0];
        let data = [red, clear, clear, red, clear, clear].concat();
        let size = Extent3d { width: 3, height: 2, depth_or_array_layers: 1 };
        let mut image = Image::new(
            size,
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        add_mipmaps(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), (3 * 2 + 1) * 4);
        assert_eq!(data[24..], [200, 0, 0, 128]);
        // Only once.
        add_mipmaps(&mut image);
        assert_eq!(image.data.unwrap().len(), 28);
    }
}
