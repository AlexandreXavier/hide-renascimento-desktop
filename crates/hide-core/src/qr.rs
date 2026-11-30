//! The QR of «O meu código», drawn here rather than by the system so that the engine stays
//! portable (issue #1, «QR»): dark on white with its quiet zone, as any camera reads it.

use qrcode::{Color, EcLevel, QrCode};

use crate::image::{PixelImage, Size};
use crate::png;

/// The white border around the code, in modules, that readers expect.
const QUIET_ZONE: usize = 4;

/// The QR code of `text` as a PNG, `scale` pixels per module, with the iPhone's correction level
/// (M). `None` when the text does not fit in a QR code or `scale` is 0.
pub fn qr_png(text: &str, scale: usize) -> Option<Vec<u8>> {
    if scale == 0 {
        return None;
    }
    let code = QrCode::with_error_correction_level(text, EcLevel::M).ok()?;
    let modules = code.width();
    let colors = code.to_colors();
    let side = (modules + 2 * QUIET_ZONE) * scale;
    let mut rgba = vec![255u8; side * side * 4];
    for (index, color) in colors.iter().enumerate() {
        if *color != Color::Dark {
            continue;
        }
        let (column, row) = (index % modules + QUIET_ZONE, index / modules + QUIET_ZONE);
        for y in row * scale..(row + 1) * scale {
            for x in column * scale..(column + 1) * scale {
                let at = (y * side + x) * 4;
                rgba[at..at + 3].fill(0);
            }
        }
    }
    let image = PixelImage {
        size: Size {
            width: side,
            height: side,
        },
        rgba,
    };
    Some(png::data(&image))
}
