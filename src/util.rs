//! Small helpers shared across the application, plus SVG app icon rendering.

pub use odea_core::util::*;

/// Render the application mark with the established alpha rounding.
pub fn app_icon_rgba(size: usize) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../packaging/icons/odea.svg"),
        &Default::default(),
    )
    .expect("bundled SVG");
    let mut bitmap =
        resvg::tiny_skia::Pixmap::new(size as u32, size as u32).expect("icon dimensions");
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut bitmap.as_mut(),
    );
    bitmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            crate::color::Srgba::from_rgba_premultiplied(p[0], p[1], p[2], p[3])
                .to_srgba_unmultiplied()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgba: &[u8], size: usize, x: usize, y: usize) -> [u8; 4] {
        let index = (y * size + x) * 4;
        [
            rgba[index],
            rgba[index + 1],
            rgba[index + 2],
            rgba[index + 3],
        ]
    }

    #[test]
    fn odea_icons_keep_transparency_and_brand_colors() {
        for size in [16, 24, 32, 64, 128, 256] {
            let icon = app_icon_rgba(size);
            assert_eq!(icon.len(), size * size * 4);
            assert_eq!(pixel(&icon, size, 0, 0)[3], 0);
            let pixels = icon.as_chunks::<4>().0;
            assert!(
                pixels.iter().any(|p| {
                    p[3] == 255 && p[0] > 230 && (50..=110).contains(&p[1]) && p[2] < 60
                }),
                "Odea orange tile at {size}"
            );
            assert!(
                pixels
                    .iter()
                    .any(|p| p[3] > 200 && p[0] < 70 && p[1] < 70 && p[2] < 70),
                "dial mark at {size}"
            );
            assert!(
                pixels
                    .iter()
                    .any(|p| p[3] == 255 && p[0] > 230 && p[1] > 230 && p[2] > 220),
                "light dial hand at {size}"
            );
            assert!(
                !pixels.iter().any(|p| {
                    p[3] > 200
                        && i16::from(p[2]) > i16::from(p[0]) + 20
                        && i16::from(p[2]) > i16::from(p[1]) + 20
                }),
                "retired vinyl palette at {size}"
            );
        }
        assert!(app_icon_rgba(0).is_empty());
    }
}
