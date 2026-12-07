//! Colour in sRGB, as ImageIO draws it on the Mac: a file's ICC profile is converted to sRGB with
//! moxcms (BSD-3-Clause or Apache-2.0, in Rust). A file without one, or with one that does not
//! parse or does not fit its pixels, is taken as sRGB, as browsers take it.

use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

/// RGB samples in the colour space of `icc`, as 8-bit RGBA in sRGB, opaque.
pub(crate) fn rgb_to_srgb(rgb: &[u8], icc: Option<&[u8]>) -> Vec<u8> {
    let rgb = converted(rgb, icc, DataColorSpace::Rgb, Layout::Rgb).unwrap_or_else(|| rgb.to_vec());
    rgb.as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect()
}

/// RGBA samples in the colour space of `icc`, as 8-bit RGBA in sRGB, the alpha untouched.
pub(crate) fn rgba_to_srgb(rgba: Vec<u8>, icc: Option<&[u8]>) -> Vec<u8> {
    converted(&rgba, icc, DataColorSpace::Rgb, Layout::Rgba).unwrap_or(rgba)
}

/// Grey samples in the colour space of `icc`, as 8-bit RGBA in sRGB, opaque. Without a grey
/// profile, the grey is sRGB's.
pub(crate) fn grey_to_srgb(grey: &[u8], icc: Option<&[u8]>) -> Vec<u8> {
    if let Some(rgb) = converted_to(grey, icc, DataColorSpace::Gray, Layout::Gray, Layout::Rgb) {
        return rgb_to_srgb(&rgb, None);
    }
    grey.iter().flat_map(|&v| [v, v, v, 255]).collect()
}

fn converted(
    samples: &[u8],
    icc: Option<&[u8]>,
    space: DataColorSpace,
    layout: Layout,
) -> Option<Vec<u8>> {
    converted_to(samples, icc, space, layout, layout)
}

/// `samples` turned from the profile `icc` into sRGB; `None` when there is nothing to turn.
fn converted_to(
    samples: &[u8],
    icc: Option<&[u8]>,
    space: DataColorSpace,
    from: Layout,
    to: Layout,
) -> Option<Vec<u8>> {
    let profile = ColorProfile::new_from_slice(icc?).ok()?;
    if profile.color_space != space {
        return None;
    }
    let srgb = ColorProfile::new_srgb();
    let transform = profile
        .create_transform_8bit(from, &srgb, to, TransformOptions::default())
        .ok()?;
    let pixels = samples.len() / from.channels();
    let mut out = vec![0u8; pixels * to.channels()];
    transform.transform(samples, &mut out).ok()?;
    Some(out)
}
