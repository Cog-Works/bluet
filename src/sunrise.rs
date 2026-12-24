//! A dotted signal wave inspired by WCleaner's Sunrise. Render a curved sheet
//! of dots at 2x and blur the part seen through the device inspector.

use crate::theme::{GUTTER, INSPECTOR};
use gpui::{
    Animation, AnimationExt, AnyElement, Bounds, Corners, IntoElement, ParentElement, RenderImage,
    Styled, canvas, div, point, px, size,
};
use image::{Frame, Rgba, RgbaImage, imageops};
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const GLASS: u32 = (INSPECTOR + GUTTER) as u32;
const HEIGHT: u32 = 228;
const SCALE: u32 = 2;
const COMPACT: u32 = 344;
const REGULAR: u32 = 592;
const WIDE: u32 = 828;

fn smooth(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Work in premultiplied BGRA until after the blur so transparent pixels
// don't darken the edges of the frost.
fn dot(image: &mut RgbaImage, x: f32, y: f32, radius: f32, ink: [f32; 3], opacity: f32) {
    let x = x * SCALE as f32;
    let y = y * SCALE as f32;
    let radius = radius * SCALE as f32;
    let extent = radius + 0.5;
    for row in (y - extent) as u32..((y + extent).ceil() as u32).min(image.height()) {
        for col in (x - extent) as u32..((x + extent).ceil() as u32).min(image.width()) {
            let d = (col as f32 + 0.5 - x).hypot(row as f32 + 0.5 - y);
            let a = (extent - d).clamp(0., 1.) * opacity;
            let pixel = image.get_pixel_mut(col, row);
            for (channel, value) in pixel.0.iter_mut().zip([ink[0], ink[1], ink[2], 255.]) {
                *channel = (a * value + (1. - a) * f32::from(*channel)).round() as u8;
            }
        }
    }
}

fn signal(span: u32, glass: u32) -> RgbaImage {
    let mut image = RgbaImage::new((span + glass) * SCALE, HEIGHT * SCALE);
    let compact = span == COMPACT;
    for col in (2..span + glass).step_by(4) {
        let x = col as f32;
        let u = x / span as f32;
        let edge =
            smooth(0., 0.32, u) * smooth((span + glass) as f32, (span + glass) as f32 - 138., x);
        for row in -20..=20 {
            // Phase shifts across the sheet bunch its rows into luminous
            // folds. The spacing along the wave stays at four logical pixels.
            let v = row as f32 / 20.;
            let angle = TAU * u + 1.35 * v;
            let y = if compact { 146. } else { 119. }
                + (if compact { 22. } else { 37. }) * angle.cos()
                + 42. * v
                + 10. * (1.55 * TAU * u + 0.6 * v).sin();
            let body = 1. - v.abs().powf(1.4);
            let crest = (1. - (v + 0.16).abs()).max(0.).powi(4);
            let ink = [255., 103. + 100. * crest + 27. * v, 49. + 84. * crest];
            let copy = if compact {
                smooth(100., 147., y).max(smooth(110., 180., x))
            } else {
                smooth(46., 224., x).max(smooth(105., 158., y))
            };
            let action = smooth(154., 222., span as f32 - x).max(smooth(72., 126., y));
            let alpha = edge
                * body
                * (0.15 + 0.85 * copy)
                * (0.22 + 0.78 * action)
                * smooth(HEIGHT as f32, 180., y);
            dot(
                &mut image,
                x,
                y,
                0.53 + 0.62 * body + 0.32 * crest,
                ink,
                alpha,
            );
        }
    }
    image
}

fn artwork(span: u32, glass: u32) -> RgbaImage {
    let mut image = signal(span, glass);
    // Downsample before the 16-point blur. The same soft light gives a
    // faint bloom outside the glass and replaces the sharp dots inside it.
    let small = imageops::thumbnail(&image, image.width() / 4, image.height() / 4);
    let blurred = imageops::fast_blur(&small, 8.0);
    let frost = imageops::resize(
        &blurred,
        image.width(),
        image.height(),
        imageops::FilterType::Triangle,
    );
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let under_glass = x >= span * SCALE && y >= GUTTER as u32 * SCALE;
        let soft = frost.get_pixel(x, y);
        // Brighten diffused light to compensate for the dark glass tint.
        let light = if under_glass { 1.85 } else { 0.22 };
        let sharp = if under_glass {
            0.0
        } else {
            1.0 - light * f32::from(soft[3]) / 255.
        };
        let channel = |i: usize| sharp * f32::from(pixel[i]) + light * f32::from(soft[i]);
        let alpha = channel(3);
        if alpha >= 1.0 {
            let straight = |i| (channel(i) * 255. / alpha).round() as u8;
            *pixel = Rgba([straight(0), straight(1), straight(2), alpha.round() as u8]);
        } else {
            *pixel = Rgba([0; 4]);
        }
    }
    image
}

pub fn header(page: &'static str, reduce_motion: bool, has_inspector: bool) -> AnyElement {
    let sunrise = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            // A bounded set of natural-size textures avoids stretching the
            // dots or adding an atlas entry on every frame during resize.
            static SMALL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static MEDIUM: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static LARGE: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let width = f32::from(bounds.size.width);
            let glass = if has_inspector { GLASS } else { 0 };
            let (span, cache) = if !has_inspector {
                (WIDE, &LARGE)
            } else if width - (glass as f32) >= 740.0 {
                (REGULAR, &MEDIUM)
            } else {
                (COMPACT, &SMALL)
            };
            let texture = cache
                .get_or_init(|| Arc::new(RenderImage::new(vec![Frame::new(artwork(span, glass))])));
            let w = (span + glass) as f32;
            let origin = bounds.origin + point(px(width - w), px(0.));
            let frame = Bounds::new(origin, size(px(w), px(HEIGHT as f32)));
            window
                .paint_image(frame, Corners::default(), texture.clone(), 0, false)
                .ok();
        },
    )
    .size_full();
    let layer = div()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .w_full()
        .h(px(HEIGHT as f32))
        .child(sunrise);
    if reduce_motion {
        return layer.into_any_element();
    }
    layer
        .with_animation(
            page,
            Animation::new(Duration::from_millis(250)).with_easing(gpui::ease_in_out),
            |el, t| el.opacity(t),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_diffuses_the_wave_without_erasing_it() {
        let split = REGULAR * SCALE;
        let image = artwork(REGULAR, GLASS);
        // Adjacent dot centers and gaps have high contrast in open space.
        // Behind the inspector the same pattern should change gradually.
        let mut contrast = [0u8; 2];
        let mut light = [0u8; 2];
        for y in 40 * SCALE..image.height() {
            for x in 1..image.width() {
                if x == split {
                    continue;
                }
                let side = usize::from(x >= split);
                let a = image.get_pixel(x, y)[3];
                let b = image.get_pixel(x - 1, y)[3];
                contrast[side] = contrast[side].max(a.abs_diff(b));
                light[side] = light[side].max(a);
            }
        }
        assert!(contrast[0] > 100);
        assert!(contrast[1] < 10);
        assert!(light[1] > 30);
    }

    #[test]
    fn signal_is_bounded_and_fades_at_the_edges() {
        for (span, glass) in [(COMPACT, GLASS), (REGULAR, GLASS), (WIDE, 0)] {
            let image = signal(span, glass);
            assert_eq!(image.dimensions(), ((span + glass) * SCALE, HEIGHT * SCALE));
            assert!(image.pixels().any(|pixel| pixel[3] > 128));
            for (x, y, pixel) in image.enumerate_pixels() {
                if x == 0 || x == image.width() - 1 || y == 0 || y == image.height() - 1 {
                    assert_eq!(pixel[3], 0);
                }
                assert!(pixel.0[..3].iter().all(|&component| component <= pixel[3]));
            }
        }
    }
}
