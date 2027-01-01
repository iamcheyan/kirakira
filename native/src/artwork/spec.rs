//! Image specs shared by the software and Android image loaders.
use crate::ui::{Metrics, Palette, Panel, THEMES};

pub const FOCUS_BIAS: f32 = 0.64;
pub const SURFACE_PX: usize = 256;
pub const BLUR_SIZE: (i32, i32) = (224, 126);
pub const HERO_MAX_PX: i32 = 1536;
pub const FILE_FOCUS_MIN_PX: u16 = 1024;

pub fn focus_sample_size(w: i32, h: i32) -> Option<(i32, i32)> {
    const WIDTH: i32 = 96;
    (w > 128 && w as f32 > h as f32 * 0.96).then(|| (WIDTH, (h * WIDTH / w).max(1)))
}

pub fn backdrop(width: i32, height: i32, theme: &str) -> (Panel, &'static Palette) {
    let panel = Panel::new(
        Metrics {
            width,
            height,
            ..Default::default()
        },
        false,
    );
    let palette = THEMES.iter().find(|p| p.id == theme).unwrap_or(&THEMES[0]);
    (panel, palette)
}

pub fn glyph(name: &str) -> String {
    format!("glyphs/{name}.webp")
}

pub fn portrait(name: &str) -> String {
    format!("systems/{name}.webp")
}

/// Reports whether an icon leaves its corners empty, as round ones do.
/// Sampling 8% in tolerates the corners of an ordinary rounded square.
pub fn cut_corners(pixels: &[i32], size: usize) -> bool {
    let near = size * 2 / 25;
    let far = size - 1 - near;
    [(near, near), (far, near), (near, far), (far, far)]
        .iter()
        .any(|&(x, y)| (pixels[y * size + x] as u32) >> 24 < 128)
}

#[cfg(test)]
#[test]
fn only_icons_with_empty_corners_are_reseated() {
    let size = 100;
    let icon = |radius: f32| -> Vec<i32> {
        (0..size * size)
            .map(|i| {
                let over = |v: usize| ((v as f32 - 49.5).abs() - 50. + radius).max(0.);
                let inside = over(i % size).hypot(over(i / size)) <= radius;
                if inside { -1 } else { 0 }
            })
            .collect()
    };
    assert!(cut_corners(&icon(50.), size));
    assert!(!cut_corners(&icon(20.), size));
    assert!(!cut_corners(&icon(0.), size));
}
